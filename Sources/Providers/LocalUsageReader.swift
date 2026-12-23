import Foundation

enum LocalUsageReader {
    private static let files = FileManager.default

    static func read(_ source: UsageSource, month: DateInterval, now: Date,
                     home: URL = FileManager.default.homeDirectoryForCurrentUser,
                     environment: [String: String] = ProcessInfo.processInfo.environment) throws -> MeterReport {
        let support = home.appendingPathComponent("Library/Application Support")
        switch source {
        case .jetBrains:
            let candidates = ["JetBrains", "Google"].flatMap { folder in
                children(support.appendingPathComponent(folder)).filter {
                    folder == "JetBrains" || $0.lastPathComponent.hasPrefix("AndroidStudio")
                }.map { $0.appendingPathComponent("options/AIAssistantQuotaManager2.xml") }
            }
            let dated = candidates.compactMap { url -> (URL, Date)? in
                guard let date = try? url.resourceValues(forKeys: [.contentModificationDateKey]).contentModificationDate else { return nil }
                return (url, date)
            }
            guard let (url, date) = dated.max(by: { $0.1 < $1.1 }) else { throw missing(source) }
            var result = try jetBrains(Data(contentsOf: url))
            result.extra.append(LimitWindow(id: "updated", label: L10n.t("IDE report"),
                                            detail: date.formatted(date: .abbreviated, time: .shortened)))
            return result
        case .cline:
            let paths = ["Code", "Code - Insiders", "Cursor", "VSCodium"].map {
                support.appendingPathComponent($0 + "/User/globalStorage/saoudrizwan.claude-dev/state/taskHistory.json")
            } + [home.appendingPathComponent(".cline/data/state/taskHistory.json")]
            let reports = try paths.filter { files.fileExists(atPath: $0.path) }.map { try Data(contentsOf: $0) }
            return try cline(reports, month: month, now: now)
        case .vibe:
            let root = environment["VIBE_HOME"].flatMap { $0.hasPrefix("/") ? URL(fileURLWithPath: $0) : nil }
                ?? home.appendingPathComponent(".vibe")
            let sessions = root.appendingPathComponent("logs/session")
            let folders = children(sessions) + children(sessions.appendingPathComponent("unified"))
            let metadata = folders.map { $0.appendingPathComponent("meta.json") }.filter {
                files.fileExists(atPath: $0.path)
            }
            return try vibe(metadata, month: month, now: now)
        default: throw missing(source)
        }
    }

    private static func children(_ url: URL) -> [URL] {
        (try? files.contentsOfDirectory(at: url, includingPropertiesForKeys: nil, options: .skipsHiddenFiles)) ?? []
    }

    private static func missing(_ source: UsageSource) -> UsageProviderError {
        .nothingMetered(source.guidance)
    }

    static func jetBrains(_ data: Data) throws -> MeterReport {
        let parser = XMLParser(data: data)
        let delegate = QuotaAttributes()
        parser.shouldResolveExternalEntities = false
        parser.delegate = delegate
        guard parser.parse(), let quota = delegate.quota,
              let max = number(quota["maximum"]), max > 0,
              let current = number(quota["current"]), current >= 0 else { throw missing(.jetBrains) }
        return MeterReport(amount: current, label: L10n.t("Shared IDE quota"), limit: max,
                           reset: delegate.next.flatMap(parseDate))
    }

    private static func number(_ value: Any?) -> Double? {
        let result: Double?
        if let n = value as? NSNumber, CFGetTypeID(n) != CFBooleanGetTypeID() { result = n.doubleValue }
        else { result = (value as? String).flatMap(Double.init) }
        return result?.isFinite == true ? result : nil
    }

    private final class QuotaAttributes: NSObject, XMLParserDelegate {
        var quota: [String: Any]?
        var next: String?
        func parser(_ parser: XMLParser, didStartElement elementName: String, namespaceURI: String?,
                    qualifiedName qName: String?, attributes attrs: [String: String]) {
            func object(_ key: String) -> [String: Any]? {
                guard let text = attrs[key] ?? (attrs["name"] == key ? attrs["value"] : nil) else { return nil }
                return try? JSONSerialization.jsonObject(with: Data(text.utf8)) as? [String: Any]
            }
            if let info = object("quotaInfo") { quota = info }
            if let refill = object("nextRefill") { next = refill["next"] as? String }
        }
    }

    static func cline(_ reports: [Data], month: DateInterval, now: Date) throws -> MeterReport {
        struct TaskRecord: Decodable {
            let id: String
            let ts: Double
            let tokensIn: Double?
            let tokensOut: Double?
            let totalCost: Double?
        }
        var tasks = [String: TaskRecord]()
        for data in reports {
            for task in try JSONDecoder().decode([TaskRecord].self, from: data) {
                if let previous = tasks[task.id], previous.ts >= task.ts { continue }
                tasks[task.id] = task
            }
        }
        guard !tasks.isEmpty else { throw missing(.cline) }
        let current = tasks.values.filter { $0.ts >= month.start.timeIntervalSince1970 * 1000 && $0.ts <= now.timeIntervalSince1970 * 1000 }
        var tokens = 0.0
        for task in current {
            guard let input = task.tokensIn, let output = task.tokensOut, input >= 0, output >= 0 else { throw missing(.cline) }
            tokens += input + output
        }
        var result = MeterReport(amount: tokens, label: L10n.t("Monthly task tokens"), local: true)
        let costs = current.compactMap(\.totalCost)
        if costs.count == current.count && !costs.isEmpty {
            result.extra.append(LimitWindow(id: "cost", label: L10n.t("Recorded task cost"),
                                            detail: MeterReport.format(costs.reduce(0, +), unit: "USD")))
        }
        return result
    }

    private static func parseDate(_ value: String) -> Date? {
        let fractional = ISO8601DateFormatter()
        fractional.formatOptions = [.withInternetDateTime, .withFractionalSeconds]
        return fractional.date(from: value) ?? ISO8601DateFormatter().date(from: value)
    }

    private static func vibe(_ metadata: [URL], month: DateInterval, now: Date) throws -> MeterReport {
        struct Session: Decodable {
            struct Stats: Decodable {
                let session_prompt_tokens: Double
                let session_completion_tokens: Double
            }
            let session_id: String
            let start_time: String
            let stats: Stats
        }
        guard !metadata.isEmpty else { throw missing(.vibe) }
        var counts = [String: Double]()
        for file in metadata {
            // A session file last written before the month cannot have started this month.
            if let modified = try? file.resourceValues(forKeys: [.contentModificationDateKey]).contentModificationDate,
               modified < month.start { continue }
            try Task.checkCancellation()
            let session = try JSONDecoder().decode(Session.self, from: Data(contentsOf: file))
            guard let date = parseDate(session.start_time) else { throw missing(.vibe) }
            guard date >= month.start, date <= now else { continue }
            let count = session.stats.session_prompt_tokens + session.stats.session_completion_tokens
            counts[session.session_id] = max(counts[session.session_id] ?? 0, count)
        }
        return MeterReport(amount: counts.values.reduce(0, +), label: L10n.t("Monthly session tokens"), local: true)
    }
}
