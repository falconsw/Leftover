import Foundation

/// Read-only reports. No redirects or saved HTTP credentials for admin keys.
enum UsageAPI {
    private static let session: URLSession = {
        let config = URLSessionConfiguration.ephemeral
        config.urlCredentialStorage = nil
        config.httpCookieStorage = nil
        config.urlCache = nil
        config.timeoutIntervalForRequest = 15
        return URLSession(configuration: config, delegate: ReportRedirectPolicy(), delegateQueue: nil)
    }()

    static func request(_ source: UsageSource, key: String, start: Date, end: Date,
                        tokens: Bool = false, page: String? = nil) throws -> URLRequest {
        let iso = ISO8601DateFormatter()
        let base: String
        var params: [String: String]
        switch source {
        case .openRouter:
            base = "https://openrouter.ai/api/v1/key"
            params = [:]
        case .warp:
            base = "https://app.warp.dev/api/v1/enterprises/analytics/summary"
            params = ["start_date": iso.string(from: start), "end_date": iso.string(from: end)]
        case .openAI:
            base = "https://api.openai.com/v1/organization/" + (tokens ? "usage/completions" : "costs")
            params = ["start_time": String(Int(start.timeIntervalSince1970)),
                      "end_time": String(Int(end.timeIntervalSince1970)), "bucket_width": "1d", "limit": "31"]
        case .anthropic:
            base = "https://api.anthropic.com/v1/organizations/analytics/" + (tokens ? "usage" : "cost")
            params = ["starting_at": iso.string(from: start), "ending_at": iso.string(from: end)]
        default: throw URLError(.unsupportedURL)
        }
        if let page { params["page"] = page }
        var parts = URLComponents(string: base)!
        if !params.isEmpty { parts.queryItems = params.map { URLQueryItem(name: $0.key, value: $0.value) } }
        guard let url = parts.url, !key.isEmpty, !key.contains(where: { $0.isWhitespace }) else {
            throw UsageProviderError.needsAuth
        }
        var request = URLRequest(url: url)
        if source == .anthropic {
            request.setValue(key, forHTTPHeaderField: "x-api-key")
            request.setValue("2026-10-21", forHTTPHeaderField: "anthropic-version")
            request.setValue("analytics-usage-cost-2026-08-24", forHTTPHeaderField: "anthropic-beta")
        } else {
            request.setValue("Bearer " + key, forHTTPHeaderField: "Authorization")
        }
        return request
    }

    static func fetch(_ source: UsageSource, key: String, start: Date, end: Date,
                      load: (URLRequest) async throws -> Data = download) async throws -> MeterReport {
        func data(tokens: Bool = false, page: String? = nil) async throws -> Data {
            try await load(request(source, key: key, start: start, end: end, tokens: tokens, page: page))
        }
        if source == .openRouter { return try router(await data()) }
        if source == .warp { return try warp(await data()) }

        func total(tokens: Bool) async throws -> Double {
            var sum = 0.0
            var cursor: String?
            var seen = Set<String>()
            repeat {
                let page = try JSONDecoder().decode(Page.self, from: await data(tokens: tokens, page: cursor))
                for row in page.data {
                    if source == .openAI {
                        guard let results = row.results else { throw invalid }
                        for result in results {
                            if tokens {
                                guard let input = result.input_tokens, let output = result.output_tokens,
                                      input >= 0, output >= 0 else { throw invalid }
                                sum += input + output
                            } else {
                                guard let amount = result.amount, amount.currency.lowercased() == "usd" else { throw invalid }
                                sum += amount.value
                            }
                        }
                    } else if tokens {
                        guard let count = row.usage?.total_tokens, count >= 0 else { throw invalid }
                        sum += count
                    } else {
                        guard let cost = row.cost, cost.currency.lowercased() == "usd",
                              let cents = Double(cost.amount), cents.isFinite else { throw invalid }
                        sum += cents / 100
                    }
                }
                cursor = page.has_more ? page.next_page : nil
                if page.has_more {
                    guard let cursor, !cursor.isEmpty, seen.insert(cursor).inserted, seen.count < 100 else { throw invalid }
                }
            } while cursor != nil
            guard sum.isFinite else { throw invalid }
            return sum
        }

        let cost = try await total(tokens: false)
        let tokens = try await total(tokens: true)
        let label = source == .openAI ? L10n.t("Completion tokens") : L10n.t("API tokens")
        return MeterReport(amount: cost, label: L10n.t("Monthly organization spend · UTC"),
                           extra: [LimitWindow(id: "tokens", label: label,
                                               detail: MeterReport.format(tokens, unit: L10n.t("tokens")))])
    }

    private static func download(_ request: URLRequest) async throws -> Data {
        let (data, response) = try await session.data(for: request)
        let http = response as? HTTPURLResponse
        switch http?.statusCode ?? 0 {
        case 200: return data
        case 401, 403: throw UsageProviderError.needsAuth
        case 429: throw UsageProviderError.rateLimited(retryAfter: http?.value(forHTTPHeaderField: "Retry-After").flatMap(Double.init) ?? 60)
        case let status: throw UsageProviderError.badResponse(status: status)
        }
    }

    private static var invalid: UsageProviderError { .apiError(L10n.t("Incomplete usage report")) }

    private struct Page: Decodable {
        let has_more: Bool
        let next_page: String?
        let data: [Row]
        struct Row: Decodable {
            let results: [Result]?
            let cost: Cost?
            let usage: Usage?
        }
        struct Result: Decodable {
            let amount: Amount?
            let input_tokens: Double?
            let output_tokens: Double?
        }
        struct Amount: Decodable { let value: Double; let currency: String }
        struct Cost: Decodable { let amount: String; let currency: String }
        struct Usage: Decodable { let total_tokens: Double }
    }

    static func router(_ data: Data) throws -> MeterReport {
        struct Response: Decodable {
            let data: Key
            struct Key: Decodable {
                let usage_monthly: Double
                let usage_daily: Double?
                let usage_weekly: Double?
                let limit: Double?
                let limit_remaining: Double?
            }
        }
        let key = try JSONDecoder().decode(Response.self, from: data).data
        guard key.usage_monthly >= 0 else { throw invalid }
        var report = MeterReport(amount: key.usage_monthly, label: L10n.t("Monthly key spend"))
        if let limit = key.limit, let left = key.limit_remaining, limit > 0 {
            guard left >= 0, left <= limit else { throw invalid }
            report = MeterReport(amount: limit - left, label: L10n.t("Key limit"), limit: limit)
            report.extra.append(LimitWindow(id: "month", label: L10n.t("Monthly key spend"),
                                            detail: MeterReport.format(key.usage_monthly, unit: "USD")))
        }
        if let day = key.usage_daily {
            report.extra.append(LimitWindow(id: "day", label: L10n.t("Today"), detail: MeterReport.format(day, unit: "USD")))
        }
        if let week = key.usage_weekly {
            report.extra.append(LimitWindow(id: "week", label: L10n.t("This week"), detail: MeterReport.format(week, unit: "USD")))
        }
        return report
    }

    static func warp(_ data: Data) throws -> MeterReport {
        struct Response: Decodable {
            struct Summary: Decodable { let local: Run?; let cloud: Run? }
            struct Run: Decodable { let total_credits_spent: Double }
            let data: Summary
        }
        let summary = try JSONDecoder().decode(Response.self, from: data).data
        let values = [summary.local, summary.cloud].compactMap { $0?.total_credits_spent }
        guard !values.isEmpty, values.allSatisfy({ $0 >= 0 }) else { throw invalid }
        return MeterReport(amount: values.reduce(0, +), label: L10n.t("Monthly team usage · UTC"))
    }
}

private final class ReportRedirectPolicy: NSObject, URLSessionTaskDelegate {
    func urlSession(_ session: URLSession, task: URLSessionTask, willPerformHTTPRedirection response: HTTPURLResponse,
                    newRequest request: URLRequest, completionHandler: @escaping (URLRequest?) -> Void) {
        completionHandler(nil)
    }
}
