import Foundation
import HomyPhotosCore
import Security

/// Where the phone backs up to. Kept in the Keychain (readable after the first unlock, so
/// background backups work), never in the web view's storage.
struct BackupConfig: Codable {
    var serverUrl: String
    var token: String
    var deviceId: String
    var wifiOnly: Bool
    var chargingOnly: Bool
}

enum Store {
    private static let service = "ch.homy.photos"

    static func loadConfig() -> BackupConfig? {
        let query: [String: Any] = [
            kSecClass as String: kSecClassGenericPassword,
            kSecAttrService as String: service,
            kSecAttrAccount as String: "config",
            kSecReturnData as String: true,
            kSecMatchLimit as String: kSecMatchLimitOne,
        ]
        var out: AnyObject?
        guard SecItemCopyMatching(query as CFDictionary, &out) == errSecSuccess,
              let data = out as? Data
        else { return nil }
        return try? JSONDecoder().decode(BackupConfig.self, from: data)
    }

    static func saveConfig(_ config: BackupConfig?) {
        let base: [String: Any] = [
            kSecClass as String: kSecClassGenericPassword,
            kSecAttrService as String: service,
            kSecAttrAccount as String: "config",
        ]
        SecItemDelete(base as CFDictionary)
        guard let config, let data = try? JSONEncoder().encode(config) else { return }
        var add = base
        add[kSecValueData as String] = data
        add[kSecAttrAccessible as String] = kSecAttrAccessibleAfterFirstUnlockThisDeviceOnly
        SecItemAdd(add as CFDictionary, nil)
    }

    /// The device this phone last backed up as, kept when backup is turned off.
    static var lastDeviceId: String? {
        get { UserDefaults.standard.string(forKey: "homy-photos.lastDevice") }
        set { UserDefaults.standard.set(newValue, forKey: "homy-photos.lastDevice") }
    }

    private static var dir: URL {
        let base = FileManager.default.urls(for: .applicationSupportDirectory, in: .userDomainMask)[0]
        let d = base.appendingPathComponent("homy-photos", isDirectory: true)
        try? FileManager.default.createDirectory(at: d, withIntermediateDirectories: true)
        return d
    }

    static var tempDir: URL {
        let d = FileManager.default.temporaryDirectory.appendingPathComponent("homy-photos")
        try? FileManager.default.createDirectory(at: d, withIntermediateDirectories: true)
        return d
    }

    static func loadCache() -> [String: CacheEntry] {
        guard let data = try? Data(contentsOf: dir.appendingPathComponent("cache.json")) else {
            return [:]
        }
        return (try? JSONDecoder().decode([String: CacheEntry].self, from: data)) ?? [:]
    }

    static func saveCache(_ cache: [String: CacheEntry]) {
        guard let data = try? JSONEncoder().encode(cache) else { return }
        try? data.write(to: dir.appendingPathComponent("cache.json"), options: .atomic)
    }

    static func clearCache() {
        try? FileManager.default.removeItem(at: dir.appendingPathComponent("cache.json"))
    }
}
