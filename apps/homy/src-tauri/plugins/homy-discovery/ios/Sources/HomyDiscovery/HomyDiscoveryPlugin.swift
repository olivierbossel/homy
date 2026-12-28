import Foundation
import Network
import SwiftRs
import Tauri
import UIKit
import WebKit

struct FoundServer: Encodable {
    let id: String
    let name: String
    let version: String
    let urls: [String]
}

struct FoundReply: Encodable {
    let servers: [FoundServer]
}

struct ProbeArgs: Decodable {
    let url: String
}

/// Finds the Homy servers of the home network and checks that one answers. Commands: `find`, `probe`.
class HomyDiscoveryPlugin: Plugin {
    private let queue = DispatchQueue(label: "ch.homy.discovery")

    /// The page keeps clear of the notch and the home bar by itself (`viewport-fit=cover`). iOS
    /// would do it a second time: a page too short, and a white band under it.
    @objc public override func load(webview: WKWebView) {
        webview.scrollView.contentInsetAdjustmentBehavior = .never
    }

    /// Bonjour through `NWBrowser`: no multicast entitlement, but `NSBonjourServices` in Info.plist.
    /// The first call asks the member for the local network; refused, the list is empty.
    @objc public func find(_ invoke: Invoke) {
        let browser = NWBrowser(
            for: .bonjourWithTXTRecord(type: "_homy._tcp", domain: nil), using: NWParameters())
        browser.start(queue: queue)
        queue.asyncAfter(deadline: .now() + 1.5) {
            let servers = browser.browseResults.compactMap(Self.read).sorted { $0.name < $1.name }
            browser.cancel()
            // One server on Wi-Fi and cable is found twice.
            var seen = Set<String>()
            invoke.resolve(FoundReply(servers: servers.filter { seen.insert($0.id).inserted }))
        }
    }

    /// The server says its port, and its host name comes from its id (homy-api's discovery.rs):
    /// nothing more to look up.
    private static func read(_ result: NWBrowser.Result) -> FoundServer? {
        guard case .bonjour(let txt) = result.metadata,
            let id = txt["id"], let name = txt["name"], let port = txt["port"].flatMap(UInt16.init)
        else { return nil }
        return FoundServer(
            id: id, name: name, version: txt["version"] ?? "",
            urls: ["http://homy-\(id.prefix(12)).local:\(port)"])
    }

    @objc public func probe(_ invoke: Invoke) throws {
        let args = try invoke.parseArgs(ProbeArgs.self)
        guard let url = URL(string: args.url + "/api/health") else {
            invoke.resolve(["kind": "unreachable"])
            return
        }
        let config = URLSessionConfiguration.ephemeral
        config.timeoutIntervalForRequest = 6
        URLSession(configuration: config).dataTask(with: url) { data, response, error in
            guard let http = response as? HTTPURLResponse else {
                invoke.resolve(["kind": Self.why(error)])
                return
            }
            let body = data.flatMap { try? JSONSerialization.jsonObject(with: $0) as? JsonObject }
            invoke.resolve(["kind": "answer", "status": http.statusCode, "body": body ?? NSNull()])
        }.resume()
    }

    private static func why(_ error: Error?) -> String {
        switch (error as? URLError)?.code {
        case .serverCertificateUntrusted, .serverCertificateHasBadDate,
            .serverCertificateHasUnknownRoot, .serverCertificateNotYetValid, .secureConnectionFailed:
            return "certificate"
        default:
            return "unreachable"
        }
    }
}

@_cdecl("init_plugin_homy_discovery")
func initPlugin() -> Plugin {
    return HomyDiscoveryPlugin()
}
