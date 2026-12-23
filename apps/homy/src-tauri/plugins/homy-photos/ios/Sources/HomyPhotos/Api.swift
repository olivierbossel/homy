import Foundation
import HomyPhotosCore

struct ApiError: Error, CustomStringConvertible {
    let status: Int
    let message: String
    var description: String { "\(status): \(message)" }
}

/// The few Homy endpoints Phone backup uses.
final class Api {
    let config: BackupConfig
    let session: URLSession

    init(config: BackupConfig, expensiveNetwork: Bool) {
        self.config = config
        let c = URLSessionConfiguration.default
        c.allowsExpensiveNetworkAccess = expensiveNetwork
        c.allowsConstrainedNetworkAccess = expensiveNetwork
        c.timeoutIntervalForRequest = 120
        session = URLSession(configuration: c)
    }

    private func url(_ path: String) -> URL {
        var base = config.serverUrl
        while base.hasSuffix("/") { base.removeLast() }
        return URL(string: base + path)!
    }

    @discardableResult
    func send(
        _ method: String, _ path: String, json: Any? = nil, body: Data? = nil,
        headers: [String: String] = [:], accept: [Int] = [200, 201, 204]
    ) async throws -> (Int, Any?) {
        var req = URLRequest(url: url(path))
        req.httpMethod = method
        req.setValue("Bearer \(config.token)", forHTTPHeaderField: "Authorization")
        for (k, v) in headers { req.setValue(v, forHTTPHeaderField: k) }
        if let json {
            req.setValue("application/json", forHTTPHeaderField: "Content-Type")
            req.httpBody = try JSONSerialization.data(withJSONObject: json)
        } else if let body {
            req.setValue("application/octet-stream", forHTTPHeaderField: "Content-Type")
            req.httpBody = body
        }
        let (data, resp) = try await session.data(for: req)
        let status = (resp as? HTTPURLResponse)?.statusCode ?? 0
        let parsed = data.isEmpty ? nil : try? JSONSerialization.jsonObject(with: data)
        guard accept.contains(status) else {
            let msg = ((parsed as? [String: Any])?["error"] as? [String: Any])?["message"] as? String
            throw ApiError(status: status, message: msg ?? "request failed")
        }
        return (status, parsed)
    }

    func device() async throws -> BackupSettings {
        let (_, json) = try await send("GET", "/api/devices/\(config.deviceId)")
        let settings = (json as? [String: Any])?["settings"] ?? [:]
        let data = try JSONSerialization.data(withJSONObject: settings)
        return (try? JSONDecoder().decode(BackupSettings.self, from: data)) ?? BackupSettings()
    }

    func folders() async throws -> [FolderRule] {
        let (_, json) = try await send("GET", "/api/devices/\(config.deviceId)/folders")
        let data = try JSONSerialization.data(withJSONObject: json ?? [])
        return try JSONDecoder().decode([FolderRule].self, from: data)
    }

    /// Statuses by `localId|version`.
    func check(_ items: [(String, String, String)]) async throws -> [String: String] {
        let assets = items.map { ["local_id": $0.0, "version": $0.1, "sha256": $0.2] }
        let (_, json) = try await send(
            "POST", "/api/devices/\(config.deviceId)/assets/check", json: ["assets": assets])
        var out: [String: String] = [:]
        for i in ((json as? [String: Any])?["items"] as? [[String: Any]]) ?? [] {
            if let id = i["local_id"] as? String, let v = i["version"] as? String,
               let s = i["status"] as? String
            {
                out[Plan.key(id, v)] = s
            }
        }
        return out
    }

    func openUpload(filename: String, mime: String?, size: Int, sha256: String) async throws
        -> String
    {
        var body: [String: Any] = ["filename": filename, "size": size, "sha256": sha256]
        if let mime { body["mime"] = mime }
        let (_, json) = try await send("POST", "/api/uploads", json: body)
        return (json as? [String: Any])?["id"] as? String ?? ""
    }

    /// Where an upload stands, or nil when it is gone.
    func uploadOffset(_ id: String) async throws -> Int? {
        let (status, json) = try await send("GET", "/api/uploads/\(id)", accept: [200, 404])
        if status == 404 { return nil }
        return (json as? [String: Any])?["offset"] as? Int
    }

    /// Send a chunk; on a wrong offset, the offset the server is at.
    func sendChunk(_ id: String, offset: Int, data: Data) async throws -> Int {
        let (status, json) = try await send(
            "PATCH", "/api/uploads/\(id)", body: data,
            headers: ["Upload-Offset": String(offset)], accept: [200, 409])
        if status == 409 {
            guard let at = try await uploadOffset(id) else {
                throw ApiError(status: 404, message: "upload expired")
            }
            return at
        }
        return (json as? [String: Any])?["offset"] as? Int ?? offset + data.count
    }

    /// The request that sends the rest of an upload, from `offset`, in one go (background session).
    func restRequest(_ id: String, offset: Int) -> URLRequest {
        var req = URLRequest(url: url("/api/uploads/\(id)/rest"))
        req.httpMethod = "PUT"
        req.setValue("Bearer \(config.token)", forHTTPHeaderField: "Authorization")
        req.setValue("application/octet-stream", forHTTPHeaderField: "Content-Type")
        req.setValue(String(offset), forHTTPHeaderField: "Upload-Offset")
        req.allowsExpensiveNetworkAccess = session.configuration.allowsExpensiveNetworkAccess
        req.allowsConstrainedNetworkAccess = session.configuration.allowsConstrainedNetworkAccess
        return req
    }

    func addAsset(_ body: [String: Any]) async throws {
        try await send("POST", "/api/devices/\(config.deviceId)/assets", json: body)
    }

    func report(pending: Int, failed: Int, synced: Bool) async {
        _ = try? await send(
            "PATCH", "/api/devices/\(config.deviceId)",
            json: ["pending": pending, "failed": failed, "synced": synced])
    }
}
