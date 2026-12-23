import SwiftUI
import Combine

/// What the menu bar panel draws: the readings, the agents at work and the
/// display choices that shape them.
@MainActor
final class PanelModel: ObservableObject {
    @Published var failures: [String: ReadingFailure] = [:]
    @Published var needsRenewal: Set<String> = []
    @Published var hiddenDepleted: Set<String> = []

    var menuProviders: [ProviderSnapshot] {
        let visible = snapshots.filter { $0.kind == .usage }
        let existing = Set(visible.map(\.id)).union(hiddenDepleted)
        let absent = failures.values.map(\.snapshot).filter { !existing.contains($0.id) }
        return visible + absent.sorted { $0.id < $1.id }
    }

    @Published var snapshots: [ProviderSnapshot] = []
    /// Per runtime, so Ollama's relay switching off clears its own readings
    /// and nobody else's.
    private var performances: [String: [String: LocalModelPerformance]] = [:]
    /// Per runtime for the same reason: each runtime's metrics replace their
    /// own ledger wholesale, so a single slot let the last one to report
    /// erase the others'.
    private var ledgers: [String: LocalTokenLedger] = [:]
    private var localMetricsEnabled = false

    /// The Ollama relay's own id; its readings are keyed by model name.
    static let ollamaSource = "ollama-local"

    @Published var thinkingModels: [String: Date] = [:]
    /// What each local model instance is doing, keyed by cell id. Cell ids are
    /// namespaced per provider, so runtimes never collide.
    @Published var localActivities: [String: LocalModelActivity] = [:]
    /// Live agent sessions, keyed by the provider they belong to.
    @Published var sessions: [String: [AgentSession]] = [:]
    /// Ticked on refresh so the "Resets in N min" copy stays honest.
    @Published var now: Date = Date()
    /// Providers with a fetch in flight, driven by the store.
    @Published var refreshing: Set<String> = []

    @Published var resetTimeFormat: ResetTimeFormat = .automatic
    @Published var accentColor: AccentColorChoice = .system
    @Published var weeklyRing: WeeklyRing = .off
    @Published var weeklyRingDashed: Bool = false
    @Published var watchLimit: Double = 0.50
    @Published var criticalLimit: Double = 0.70
    @Published var colorTransitionStyle: ColorTransitionStyle = .hardStep
    @Published var deepSeekPricingEnabled = true
    @Published var deepSeekPricingSchedule = DeepSeekPricing.Schedule.current

    private var cancellables = Set<AnyCancellable>()

    init() {
        // Language change leaves snapshots untouched; tick `now` so copy
        // already on screen is redrawn against the new catalog.
        NotificationCenter.default.publisher(for: L10n.didChange)
            .sink { [weak self] _ in
                MainActor.assumeIsolated { self?.now = Date() }
            }
            .store(in: &cancellables)
    }

    /// Keep a pinned account selected even when the latest attempt returned no quota.
    func menuBarSelection(preferredID: String?) -> ProviderSnapshot? {
        let providers = menuProviders
        return providers.first { $0.id == preferredID }
            ?? providers.max { ($0.usedFraction ?? -1) < ($1.usedFraction ?? -1) }
    }

    func setLocalMetricsEnabled(_ enabled: Bool) {
        localMetricsEnabled = enabled
        if !enabled { performances[Self.ollamaSource] = nil; thinkingModels = [:] }
        snapshots = snapshots.map(decorated)
    }

    func updateSnapshots(_ providerSnapshots: [ProviderSnapshot]) {
        snapshots = ProviderOrder.cells(from: providerSnapshots, keeping: snapshots)
            .map(decorated).map(Costs.decorate)
    }

    func updatePerformances(_ measurements: [String: LocalModelPerformance],
                            source: String = PanelModel.ollamaSource) {
        performances[source] = measurements
        snapshots = snapshots.map(decorated)
    }

    /// Logged tokens per cell, read against `now` as it is drawn so "today"
    /// rolls over at midnight without a new line being written.
    func updateLedger(_ ledger: LocalTokenLedger, source: String = LMStudioMetrics.providerID) {
        ledgers[source] = ledger
        snapshots = snapshots.map(decorated)
    }

    private func decorated(_ snapshot: ProviderSnapshot) -> ProviderSnapshot {
        guard let model = snapshot.localModel else { return snapshot }
        var snapshot = snapshot
        let shows = localMetricsEnabled || snapshot.localRuntimeMeasuresSpeed
        snapshot.showsLocalPerformance = shows
        snapshot.localPerformance = shows
            ? performances[snapshot.providerID]?[Self.performanceKey(for: snapshot, model: model)] : nil
        snapshot.localLedger = ledgers[snapshot.providerID]?.summary(for: snapshot.id, now: now)
        snapshot.localContextFraction = snapshot.localLedger?.contextFraction(contextLength: model.contextLength)
        return snapshot
    }

    /// Ollama's relay knows a model by the name a client used, with Ollama's
    /// implicit `:latest`; everything else reports by cell id.
    static func performanceKey(for snapshot: ProviderSnapshot, model: LocalRuntimeReading.Model) -> String {
        snapshot.providerID == ollamaSource ? OllamaThinkingStream.modelKey(model.name) : snapshot.id
    }

    func isRefreshing(_ snapshot: ProviderSnapshot) -> Bool {
        refreshing.contains(snapshot.providerID)
    }

    /// A provider with no activity source gets none, rather than borrowing
    /// somebody else's.
    func activity(for snapshot: ProviderSnapshot) -> ActivitySummary? {
        guard let model = snapshot.localModel else { return activity(for: snapshot.providerID) }
        if let local = localActivities[snapshot.id] {
            return ActivitySummary(sessions: [AgentSession(id: snapshot.id, name: local.label,
                detail: snapshot.displayName, state: .busy, waitingFor: nil, since: local.since)],
                queued: local.queued, note: local.note)
        }
        guard let since = thinkingModels[OllamaThinkingStream.modelKey(model.name)] else { return nil }
        return ActivitySummary(sessions: [AgentSession(id: snapshot.id, name: L10n.t("Thinking"),
            detail: snapshot.displayName, state: .busy, waitingFor: nil, since: since)])
    }

    func activity(for providerID: String) -> ActivitySummary? {
        ActivitySummary(sessions: sessions[providerID] ?? [])
    }
}

struct ReadingIssue {
    enum Action { case refresh, authorize, login }
    let message: String
    let action: Action
}

extension PanelModel {
    func readingIssue(for snapshot: ProviderSnapshot) -> ReadingIssue? {
        let failure = failures[snapshot.id]
        let latest = failure?.snapshot ?? snapshot
        if latest.status == .needsAuth, let source = UsageSource(rawValue: snapshot.id) {
            return ReadingIssue(message: source.hasKey ? L10n.t("Check the key and its reporting permissions.") : source.guidance,
                                action: .login)
        }
        if latest.status == .accessDenied {
            return ReadingIssue(message: L10n.t("macOS blocked access to the saved login."), action: .authorize)
        }
        if needsRenewal.contains(snapshot.id) || failure?.reason == .expired {
            return ReadingIssue(message: L10n.t("Your session expired. Sign in again."), action: .login)
        }
        if failure?.reason == .limited {
            return ReadingIssue(message: L10n.t("Too many requests. Try again later."), action: .refresh)
        }
        if failure?.reason == .timeout {
            return ReadingIssue(message: L10n.t("The request timed out."), action: .refresh)
        }
        switch latest.status {
        case .needsAuth, .signedOutByOwner:
            return ReadingIssue(message: latest.statusMessage ?? L10n.t("Sign in again."), action: .login)
        case .error, .unsupported:
            return latest.statusMessage.map { ReadingIssue(message: $0, action: .refresh) }
        default:
            if snapshot.hasReading && snapshot.usedFraction == nil && snapshot.meterText == nil {
                return ReadingIssue(message: L10n.t("The main limit was missing from the response."), action: .refresh)
            }
            if snapshot.status.isStale && snapshot.hasReading {
                return ReadingIssue(message: L10n.t("Showing the last successful reading."), action: .refresh)
            }
            return snapshot.statusMessage.map { ReadingIssue(message: $0, action: .refresh) }
        }
    }
}
