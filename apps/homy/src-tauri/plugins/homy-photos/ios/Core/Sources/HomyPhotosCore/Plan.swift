import CryptoKit
import Foundation

/// How a phone sends edited photos (the device setting `edited`).
public enum EditedVersions: String, Codable {
    case original, edited, both
}

/// The device's backup settings, as Homy stores them.
public struct BackupSettings: Codable, Equatable {
    public var wifi_only: Bool
    public var charging_only: Bool
    public var edited: EditedVersions
    public var smart_sort: Bool
    public var videos: Bool

    public init(
        wifi_only: Bool = true, charging_only: Bool = false, edited: EditedVersions = .edited,
        smart_sort: Bool = true, videos: Bool = true
    ) {
        self.wifi_only = wifi_only
        self.charging_only = charging_only
        self.edited = edited
        self.smart_sort = smart_sort
        self.videos = videos
    }
}

/// A phone folder's rule, as Homy stores it.
public struct FolderRule: Codable, Equatable {
    public var folder_id: String
    public var name: String
    public var enabled: Bool

    public init(folder_id: String, name: String, enabled: Bool) {
        self.folder_id = folder_id
        self.name = name
        self.enabled = enabled
    }
}

/// What the sync needs to know of a photo in the library.
public struct AssetInfo: Equatable {
    public var localId: String
    public var folderIds: [String]
    public var modified: Date
    public var created: Date?
    public var isVideo: Bool
    public var isLive: Bool
    public var isScreenshot: Bool
    public var isEdited: Bool

    public init(
        localId: String, folderIds: [String], modified: Date, created: Date? = nil,
        isVideo: Bool = false, isLive: Bool = false, isScreenshot: Bool = false,
        isEdited: Bool = false
    ) {
        self.localId = localId
        self.folderIds = folderIds
        self.modified = modified
        self.created = created
        self.isVideo = isVideo
        self.isLive = isLive
        self.isScreenshot = isScreenshot
        self.isEdited = isEdited
    }
}

/// One file to back up: a version (`original`, `edited` or `motion`) of an asset.
public struct WorkItem: Equatable {
    public var asset: AssetInfo
    public var version: String
    /// The enabled folder whose rule applies.
    public var folderId: String
    /// `photo` or `screenshot`, for smart sorting.
    public var sort: String

    public var key: String { Plan.key(asset.localId, version) }
}

/// What the phone remembers of a version it handled.
public struct CacheEntry: Codable, Equatable {
    public var modified: Date
    public var sha256: String?
    /// Homy has it (or it was deleted there): nothing more to do until it changes.
    public var done: Bool
    /// An upload in progress, to resume.
    public var upload: String?

    public init(modified: Date, sha256: String? = nil, done: Bool = false, upload: String? = nil) {
        self.modified = modified
        self.sha256 = sha256
        self.done = done
        self.upload = upload
    }
}

public enum Plan {
    /// The size of each chunk sent.
    public static let chunkSize = 8 * 1024 * 1024
    /// How many assets one check asks about.
    public static let batchSize = 200

    public static func key(_ localId: String, _ version: String) -> String {
        "\(localId)|\(version)"
    }

    /// The versions of an asset to send. A Live Photo's video goes after its still.
    public static func versions(_ a: AssetInfo, edited: EditedVersions) -> [String] {
        var out: [String]
        switch (edited, a.isEdited) {
        case (.edited, true): out = ["edited"]
        case (.both, true): out = ["original", "edited"]
        default: out = ["original"]
        }
        if a.isLive && !a.isVideo { out.append("motion") }
        return out
    }

    /// The work to do, in the order of the enabled folders, each asset once (in the first enabled
    /// folder that holds it), skipping versions already done and unchanged since.
    public static func work(
        assets: [AssetInfo], folders: [FolderRule], settings: BackupSettings,
        cache: [String: CacheEntry]
    ) -> [WorkItem] {
        let enabled = folders.filter(\.enabled).map(\.folder_id)
        var seen = Set<String>()
        var out: [WorkItem] = []
        for folder in enabled {
            for a in assets where a.folderIds.contains(folder) && !seen.contains(a.localId) {
                seen.insert(a.localId)
                if a.isVideo && !settings.videos { continue }
                for v in versions(a, edited: settings.edited) {
                    let item = WorkItem(
                        asset: a, version: v, folderId: folder,
                        sort: a.isScreenshot ? "screenshot" : "photo")
                    if let c = cache[item.key], c.done, c.modified == a.modified { continue }
                    out.append(item)
                }
            }
        }
        return out
    }

    /// The chunks of a file of `size` bytes from `offset`: (start, length).
    public static func chunks(size: Int, from offset: Int = 0, chunk: Int = chunkSize) -> [(Int, Int)] {
        stride(from: offset, to: size, by: chunk).map { ($0, min(chunk, size - $0)) }
    }

    /// Whether the check's answer means there is nothing to send.
    public static func isDone(_ status: String) -> Bool {
        ["backed_up", "duplicate", "deleted"].contains(status)
    }

    /// The SHA-256 of a file, read in pieces, in lowercase hex.
    public static func sha256(of url: URL) throws -> String {
        let handle = try FileHandle(forReadingFrom: url)
        defer { try? handle.close() }
        var hasher = SHA256()
        while true {
            let data = try handle.read(upToCount: 1024 * 1024) ?? Data()
            if data.isEmpty { break }
            hasher.update(data: data)
        }
        return hasher.finalize().map { String(format: "%02x", $0) }.joined()
    }
}
