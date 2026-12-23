import XCTest
@testable import Leftover

final class AdditionalUsageTests: XCTestCase {
    private let start = Date(timeIntervalSince1970: 1796083200)
    private var end: Date { start.addingTimeInterval(86400) }

    @MainActor
    func testSourcesAreOptInIncludingMigration() throws {
        let ids = UsageSource.allCases.map(\.rawValue)
        XCTAssertEqual(Set(ids).count, 7)
        for legacy in [true, false] {
            let name = UUID().uuidString
            let defaults = try XCTUnwrap(UserDefaults(suiteName: name))
            defer { defaults.removePersistentDomain(forName: name) }
            if legacy { defaults.set(["cursor"], forKey: "hiddenProviders") }
            let prefs = Preferences(defaults: defaults)
            prefs.reconcile(discoveredIDs: ids + ["claude", "codex"])
            XCTAssertTrue(prefs.connectedProviders.isDisjoint(with: ids))
            prefs.setConnected(true, for: "anthropic-api")
            XCTAssertTrue(prefs.isConnected("anthropic-api"))
        }
    }

    func testRouterUsesKeyCapAndShowsSpendWithoutCap() throws {
        let capped = try UsageAPI.router(Data(#"{"data":{"usage_monthly":4,"usage_daily":1,"usage_weekly":2,"limit":10,"limit_remaining":7}}"#.utf8))
        let snapshot = capped.snapshot(source: .openRouter, budget: 100, monthEnd: end)
        XCTAssertEqual(snapshot.usedFraction, 0.3)
        XCTAssertEqual(snapshot.windows.count, 4)
        let free = try UsageAPI.router(Data(#"{"data":{"usage_monthly":4,"limit":null}}"#.utf8))
        XCTAssertEqual(free.snapshot(source: .openRouter, budget: 0, monthEnd: end).meterText, "$4")
        XCTAssertEqual(free.snapshot(source: .openRouter, budget: 20, monthEnd: end).usedFraction, 0.2)
        XCTAssertThrowsError(try UsageAPI.router(Data("{}".utf8)))
    }

    func testWarpTeamSummary() throws {
        let report = try UsageAPI.warp(Data(#"{"data":{"local":{"total_credits_spent":10.1},"cloud":{"total_credits_spent":2.4}}}"#.utf8))
        XCTAssertEqual(report.amount, 12.5)
        XCTAssertThrowsError(try UsageAPI.warp(Data(#"{"data":{}}"#.utf8)))
    }

    func testOpenAIReportsFollowPagesAndSeparateTokens() async throws {
        let result = try await UsageAPI.fetch(.openAI, key: "test", start: start, end: end) { request in
            XCTAssertEqual(request.url?.host, "api.openai.com")
            XCTAssertEqual(request.value(forHTTPHeaderField: "Authorization"), "Bearer test")
            if request.url?.path.hasSuffix("/completions") == true {
                return Data(#"{"has_more":false,"data":[{"results":[{"input_tokens":123,"output_tokens":45}]}]}"#.utf8)
            }
            if request.url?.query?.contains("page=next") == true {
                return Data(#"{"has_more":false,"data":[{"results":[{"amount":{"value":1,"currency":"usd"}}]}]}"#.utf8)
            }
            return Data(#"{"has_more":true,"next_page":"next","data":[{"results":[{"amount":{"value":0.25,"currency":"usd"}}]}]}"#.utf8)
        }
        XCTAssertEqual(result.amount, 1.25)
        XCTAssertTrue(result.extra.first?.detail?.contains("168") == true)
    }

    func testAnthropicConvertsCentsAndKeepsAdminKeyOutOfURL() async throws {
        let result = try await UsageAPI.fetch(.anthropic, key: "fixture-only", start: start, end: end) { request in
            XCTAssertEqual(request.url?.host, "api.anthropic.com")
            XCTAssertFalse(request.url!.absoluteString.contains("fixture-only"))
            XCTAssertEqual(request.value(forHTTPHeaderField: "x-api-key"), "fixture-only")
            XCTAssertNil(request.value(forHTTPHeaderField: "Authorization"))
            if request.url?.path.hasSuffix("/usage") == true {
                return Data(#"{"has_more":false,"data":[{"usage":{"total_tokens":321}}]}"#.utf8)
            }
            return Data(#"{"has_more":false,"data":[{"cost":{"currency":"USD","amount":"1234.5"}}]}"#.utf8)
        }
        XCTAssertEqual(result.amount, 12.345, accuracy: 0.00001)
        XCTAssertTrue(result.extra.first?.detail?.contains("321") == true)
    }

    func testJetBrainsEncodedQuota() throws {
        let xml = #"<application><component quotaInfo="{&quot;current&quot;:2,&quot;maximum&quot;:10}" nextRefill="{&quot;next&quot;:&quot;2027-01-01T00:00:00Z&quot;}"/></application>"#
        let report = try LocalUsageReader.jetBrains(Data(xml.utf8))
        XCTAssertEqual(report.snapshot(source: .jetBrains, budget: 0, monthEnd: end).usedFraction, 0.2)
        XCTAssertNotNil(report.reset)
        XCTAssertThrowsError(try LocalUsageReader.jetBrains(Data("<empty/>".utf8)))
    }

    func testClineDeduplicatesTaskHistoryAndRespectsDates() throws {
        let history = Data(#"[{"id":"a","ts":1796083201000,"tokensIn":20,"tokensOut":4,"totalCost":0.2},{"id":"b","ts":1000,"tokensIn":200,"tokensOut":100}]"#.utf8)
        let report = try LocalUsageReader.cline([history,history], month: DateInterval(start: start, end: end), now: end)
        XCTAssertEqual(report.amount, 24)
        XCTAssertEqual(report.extra.count, 1)
        XCTAssertThrowsError(try LocalUsageReader.cline([], month: DateInterval(start: start, end: end), now: end))
    }

    func testVibeReadsOnlyMetaAndAvoidsCountingCopiedSessionTwice() throws {
        let home = FileManager.default.temporaryDirectory.appendingPathComponent(UUID().uuidString)
        defer { try? FileManager.default.removeItem(at: home) }
        for folder in ["a","unified/a"] {
            let dir = home.appendingPathComponent(".vibe/logs/session/" + folder)
            try FileManager.default.createDirectory(at: dir, withIntermediateDirectories: true)
            let json = #"{"session_id":"a","start_time":"2026-12-01T01:00:00Z","stats":{"session_prompt_tokens":90,"session_completion_tokens":10,"session_cached_tokens":50}}"#
            let file = dir.appendingPathComponent("meta.json")
            try Data(json.utf8).write(to: file)
            try FileManager.default.setAttributes([.modificationDate: end], ofItemAtPath: file.path)
        }
        let result = try LocalUsageReader.read(.vibe, month: DateInterval(start: start, end: end), now: end, home: home, environment: [:])
        XCTAssertEqual(result.amount, 100)
    }
}

extension AdditionalUsageTests {
    @MainActor
    func testUncappedTotalsAreValidPanelReadings() throws {
        let report = MeterReport(amount: 1284500, label: "Tokens", local: true)
        let snapshot = report.snapshot(source: .vibe, budget: 0, monthEnd: end)
        XCTAssertNil(snapshot.usedFraction)
        XCTAssertNotNil(snapshot.meterText)
        XCTAssertNil(PanelModel().readingIssue(for: snapshot))
        let budgeted = report.snapshot(source: .vibe, budget: 2000000, monthEnd: end)
        XCTAssertNil(budgeted.meterText)
        XCTAssertEqual(budgeted.usedFraction, 0.64225)
        XCTAssertEqual(budgeted.headline?.resetsAt, end)
    }

    func testRemoteSourcesUseOnlyTheirOwnReportURLs() throws {
        for (source, host) in [(UsageSource.openRouter, "openrouter.ai"), (.warp, "app.warp.dev"),
                               (.openAI, "api.openai.com"), (.anthropic, "api.anthropic.com")] {
            let request = try UsageAPI.request(source, key: "test-only", start: start, end: end)
            XCTAssertEqual(request.url?.scheme, "https")
            XCTAssertEqual(request.url?.host, host)
            XCTAssertFalse(request.url!.absoluteString.contains("test-only"))
            XCTAssertEqual(request.httpMethod, "GET")
        }
        for source in UsageSource.allCases where !source.requiresKey {
            XCTAssertThrowsError(try UsageAPI.request(source, key: "test-only", start: start, end: end))
        }
    }
}
