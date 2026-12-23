import Foundation
import Security

enum UsageSource: String, CaseIterable, Sendable {
    case openRouter = "openrouter"
    case jetBrains = "jetbrains-ai"
    case warp, cline
    case openAI = "openai-api"
    case anthropic = "anthropic-api"
    case vibe = "mistral-vibe"

    var title: String {
        switch self {
        case .openRouter: return "OpenRouter"
        case .jetBrains: return "JetBrains AI / Junie"
        case .warp: return "Warp"
        case .cline: return "Cline"
        case .openAI: return "OpenAI API"
        case .anthropic: return "Anthropic API"
        case .vibe: return "Mistral Vibe"
        }
    }

    var glyph: ProviderGlyph {
        switch self {
        case .openRouter: return .openRouter
        case .jetBrains: return .jetBrains
        case .warp: return .warp
        case .cline: return .cline
        case .openAI: return .openai
        case .anthropic: return .claude
        case .vibe: return .mistral
        }
    }

    var requiresKey: Bool {
        switch self {
        case .openRouter, .warp, .openAI, .anthropic: return true
        default: return false
        }
    }

    var guidance: String {
        switch self {
        case .openRouter: return L10n.t("Use a standard OpenRouter key to track its spending and any key limit.")
        case .openAI: return L10n.t("Use an OpenAI organization admin key for monthly costs and completion tokens. ChatGPT subscriptions are separate.")
        case .anthropic: return L10n.t("Use a Claude Console organization admin key for monthly costs before credits and token usage.")
        case .warp: return L10n.t("Warp Enterprise requires a team admin’s personal API key and Enterprise Usage Reporting enabled.")
        case .jetBrains: return L10n.t("Open AI Assistant or Junie in your IDE to update its local quota. The newest IDE report is used.")
        case .cline: return L10n.t("Run a Cline task in VS Code or Cursor. This month’s local task totals are grouped by task timestamp.")
        case .vibe: return L10n.t("Run Mistral Vibe with session logging enabled. Counts tokens from sessions started this month on this Mac.")
        }
    }

    var unit: String {
        switch self {
        case .jetBrains, .warp: return L10n.t("credits")
        case .cline, .vibe: return L10n.t("tokens")
        default: return "USD"
        }
    }

    var keyService: String { "com.falconsw.leftover.usage." + rawValue }
    var budgetKey: String { "usageBudget." + rawValue }
    var hasKey: Bool { requiresKey && KeychainItem.newest(service: keyService, account: "leftover") != nil }

    func saveKey(_ value: String) -> Bool {
        KeychainItem.store(service: keyService, account: "leftover", value: value)
    }

    func removeKey() -> Bool {
        KeychainItem.delete(service: keyService, account: "leftover")
    }
}

struct MeterReport {
    let amount: Double
    let label: String
    var limit: Double?
    var reset: Date?
    var extra: [LimitWindow] = []
    var local = false

    static func format(_ value: Double, unit: String) -> String {
        let digits = unit == "USD" ? 4 : 2
        let text = value.formatted(.number.locale(L10n.locale).precision(.fractionLength(0...digits)))
        return unit == "USD" ? "$" + text : text + " " + unit
    }

    func snapshot(source: UsageSource, budget: Double, monthEnd: Date) -> ProviderSnapshot {
        let custom = limit == nil && budget.isFinite && budget > 0 && source != .jetBrains
        let cap = custom ? budget : limit
        let fraction = cap.flatMap { $0 > 0 ? min(max(amount / $0, 0), 1) : nil }
        let value = Self.format(amount, unit: source.unit)
        let compact = amount.formatted(.number.locale(L10n.locale).notation(.compactName)
            .precision(.significantDigits(1...3)))
        let short = abs(amount) < 1000 ? value : (source.unit == "USD" ? "$" + compact : compact)
        let detail = cap.map { value + " / " + Self.format($0, unit: source.unit) } ?? value
        let main = LimitWindow(id: "usage", label: custom ? L10n.t("Monthly budget") : label,
                               usedFraction: fraction, usedText: short, detail: source == .jetBrains ? nil : detail,
                               resetsAt: custom ? monthEnd : reset)
        return ProviderSnapshot(id: source.rawValue, displayName: source.title, glyph: source.glyph,
                                fidelity: local || custom ? .derived : .official, status: .ok,
                                windows: [main] + extra, headlineID: main.id,
                                plan: custom ? label : nil)
    }
}

actor AdditionalUsageProvider: UsageProvider {
    nonisolated let source: UsageSource
    nonisolated var id: String { source.rawValue }
    nonisolated var displayName: String { source.title }
    nonisolated var glyph: ProviderGlyph { source.glyph }
    nonisolated var signInRoute: SignInRoute { .guidance(source.guidance) }

    private nonisolated let prompt = PromptPermission()
    private var retryAfter = Date.distantPast

    nonisolated func forgetCachedCredential() { prompt.grant() }

    private func readKey() throws -> String {
        let result = KeychainSecret.read(query: [
            kSecClass: kSecClassGenericPassword,
            kSecAttrService: source.keyService,
            kSecAttrAccount: "leftover",
            kSecReturnData: true,
            kSecMatchLimit: kSecMatchLimitOne
        ], interactive: prompt.take(), rescue: nil)
        if result.status == errSecItemNotFound { throw UsageProviderError.needsAuth }
        guard result.status == errSecSuccess, let data = result.data,
              let value = String(data: data, encoding: .utf8), !value.isEmpty else {
            throw UsageProviderError.accessDenied
        }
        return value
    }

    init(_ source: UsageSource) { self.source = source }

    func fetchSnapshot() async throws -> ProviderSnapshot {
        let now = Date()
        var calendar = Calendar(identifier: .gregorian)
        if source.requiresKey { calendar.timeZone = TimeZone(secondsFromGMT: 0)! }
        let month = calendar.dateInterval(of: .month, for: now)!
        let report: MeterReport
        if source.requiresKey {
            guard now >= retryAfter else { throw UsageProviderError.rateLimited(retryAfter: retryAfter.timeIntervalSince(now)) }
            let key = try readKey()
            do {
                report = try await UsageAPI.fetch(source, key: key, start: month.start, end: now)
            } catch UsageProviderError.rateLimited(let delay) {
                retryAfter = now.addingTimeInterval(max(60, delay))
                throw UsageProviderError.rateLimited(retryAfter: delay)
            }
        } else {
            report = try LocalUsageReader.read(source, month: month, now: now)
        }
        return report.snapshot(source: source, budget: UserDefaults.standard.double(forKey: source.budgetKey),
                               monthEnd: month.end)
    }

    func signOut() async {
        if source.requiresKey { _ = source.removeKey() }
    }
}

extension ProviderSnapshot {
    /// A monetary or token total is useful even without a spending cap.
    var meterText: String? {
        guard usedFraction == nil, let source = UsageSource(rawValue: id),
              let value = headline?.usedText else { return nil }
        let suffix = " " + source.unit
        return value.hasSuffix(suffix) ? String(value.dropLast(suffix.count)) : value
    }
}
