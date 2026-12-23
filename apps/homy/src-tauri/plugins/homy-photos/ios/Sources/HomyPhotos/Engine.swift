import Foundation
import HomyPhotosCore
import Photos
import UniformTypeIdentifiers

/// How a backup run stands, for the app's progress panel.
struct BackupStatus: Encodable {
    var running = false
    /// `idle`, `scanning`, `uploading` or `done`.
    var phase = "idle"
    var total = 0
    var done = 0
    var failed = 0
    var lastRun: String?
    var lastError: String?
}

/// Backs up the enabled folders: lists what changed, asks Homy what it has, sends the rest in
/// resumable chunks. One run at a time.
final class Engine {
    static let shared = Engine()

    private let lock = NSLock()
    private var _status = BackupStatus()
    private var task: Task<Void, Never>?

    var status: BackupStatus {
        lock.lock()
        defer { lock.unlock() }
        return _status
    }

    private func update(_ f: (inout BackupStatus) -> Void) {
        lock.lock()
        f(&_status)
        lock.unlock()
    }

    /// Start a run unless one is going. `force` (the member tapped Back up now) ignores Wi-Fi only.
    @discardableResult
    func start(force: Bool) -> Task<Void, Never>? {
        lock.lock()
        defer { lock.unlock() }
        if _status.running { return task }
        guard let config = Store.loadConfig(),
              PHPhotoLibrary.authorizationStatus(for: .readWrite) == .authorized
                || PHPhotoLibrary.authorizationStatus(for: .readWrite) == .limited
        else { return nil }
        _status = BackupStatus(running: true, phase: "scanning", lastRun: _status.lastRun)
        task = Task.detached(priority: .utility) { [weak self] in
            await self?.run(config: config, force: force)
        }
        return task
    }

    func cancel() {
        task?.cancel()
    }

    private func run(config: BackupConfig, force: Bool) async {
        let api = Api(config: config, expensiveNetwork: force || !config.wifiOnly)
        var cache = Store.loadCache()
        var failed = 0
        do {
            let settings = try await api.device()
            let folders = try await api.folders()
            let assets = Library.assets(in: folders.filter(\.enabled).map(\.folder_id))
            let work = Plan.work(assets: assets, folders: folders, settings: settings, cache: cache)
            update { $0.total = work.count; $0.phase = "uploading" }
            await api.report(pending: work.count, failed: 0, synced: false)

            var i = 0
            while i < work.count {
                try Task.checkCancellation()
                let batch = Array(work[i..<min(i + Plan.batchSize, work.count)])
                i += batch.count
                // Export and hash what changed since it was last hashed.
                var files: [String: Library.Exported] = [:]
                var hashes: [(String, String, String)] = []
                for item in batch {
                    if let c = cache[item.key], c.modified == item.asset.modified, let sha = c.sha256 {
                        hashes.append((item.asset.localId, item.version, sha))
                        continue
                    }
                    do {
                        let f = try await Library.export(item)
                        files[item.key] = f
                        let sha = try Plan.sha256(of: f.url)
                        cache[item.key] = CacheEntry(modified: item.asset.modified, sha256: sha)
                        hashes.append((item.asset.localId, item.version, sha))
                    } catch {
                        failed += 1
                    }
                }
                let states = try await api.check(hashes)
                for item in batch {
                    guard let sha = cache[item.key]?.sha256, let state = states[item.key] else {
                        continue
                    }
                    if Plan.isDone(state) {
                        cache[item.key]?.done = true
                    } else {
                        do {
                            let f: Library.Exported
                            if let e = files[item.key] { f = e } else { f = try await Library.export(item) }
                            files[item.key] = f
                            try await send(item, file: f, sha256: sha, api: api, cache: &cache)
                            cache[item.key]?.done = true
                            cache[item.key]?.upload = nil
                        } catch is CancellationError {
                            throw CancellationError()
                        } catch {
                            failed += 1
                            update { $0.lastError = "\(error)" }
                        }
                    }
                    update { $0.done += 1; $0.failed = failed }
                }
                for f in files.values { try? FileManager.default.removeItem(at: f.url) }
                Store.saveCache(cache)
                await api.report(pending: work.count - i, failed: failed, synced: false)
            }
            await api.report(pending: 0, failed: failed, synced: true)
            update { $0.phase = "done" }
        } catch {
            Store.saveCache(cache)
            update { $0.lastError = "\(error)"; $0.phase = "idle" }
        }
        let now = ISO8601DateFormatter().string(from: Date())
        update { $0.running = false; $0.lastRun = now }
    }

    /// Send one version through a resumable upload (resuming one left from an earlier run).
    private func send(
        _ item: WorkItem, file: Library.Exported, sha256: String, api: Api,
        cache: inout [String: CacheEntry]
    ) async throws {
        let size = (try FileManager.default.attributesOfItem(atPath: file.url.path)[.size] as? Int) ?? 0
        var id = cache[item.key]?.upload
        var offset = 0
        if let existing = id, let at = try await api.uploadOffset(existing) {
            offset = at
        } else {
            id = try await api.openUpload(
                filename: file.filename, mime: file.mime, size: size, sha256: sha256)
            cache[item.key]?.upload = id
            Store.saveCache(cache)
        }
        guard let id else { return }
        // A large rest goes through the background session: iOS goes on sending it while the app
        // is suspended, and a later run finds the upload complete. What a failed transfer leaves
        // is sent in chunks below.
        if size - offset > Plan.chunkSize {
            offset = try await sendInBackground(id, file: file.url, offset: offset, api: api)
        }
        let handle = try FileHandle(forReadingFrom: file.url)
        defer { try? handle.close() }
        var attempts = 0
        while offset < size {
            try Task.checkCancellation()
            try handle.seek(toOffset: UInt64(offset))
            let data = try handle.read(upToCount: min(Plan.chunkSize, size - offset)) ?? Data()
            do {
                offset = try await api.sendChunk(id, offset: offset, data: data)
                attempts = 0
            } catch let e as URLError where attempts < 3 {
                attempts += 1
                _ = e
                try await Task.sleep(nanoseconds: UInt64(attempts) * 2_000_000_000)
                offset = try await api.uploadOffset(id) ?? 0
            }
        }
        var body: [String: Any] = [
            "upload_id": id, "local_id": item.asset.localId, "version": item.version,
            "folder_id": item.folderId, "sort": item.sort,
        ]
        if let created = item.asset.created {
            body["taken_at"] = ISO8601DateFormatter().string(from: created)
        }
        if item.version == "motion" { body["motion_of"] = item.asset.localId }
        try await api.addAsset(body)
    }
}

extension Engine {
    /// Send the rest of an upload through the background session, or wait for the transfer an
    /// earlier run started. Returns where the upload stands afterwards.
    fileprivate func sendInBackground(_ id: String, file: URL, offset: Int, api: Api) async throws
        -> Int
    {
        let bg = BackgroundUploads.shared
        let task: URLSessionTask
        if let going = await bg.running(upload: id) {
            task = going
        } else {
            let rest = BackgroundUploads.dir.appendingPathComponent(UUID().uuidString)
            try Self.copy(file, from: offset, to: rest)
            task = bg.start(api.restRequest(id, offset: offset), file: rest, upload: id)
        }
        do {
            _ = try await bg.wait(task)
        } catch is CancellationError {
            // The run stops; the transfer goes on without it.
            throw CancellationError()
        } catch {
            // A transfer that failed: the chunks take over from where it got to.
        }
        guard let at = try await api.uploadOffset(id) else {
            throw ApiError(status: 404, message: "upload expired")
        }
        return at
    }

    /// Copy a file's bytes from `offset` into a new file.
    fileprivate static func copy(_ file: URL, from offset: Int, to dest: URL) throws {
        FileManager.default.createFile(atPath: dest.path, contents: nil)
        let input = try FileHandle(forReadingFrom: file)
        defer { try? input.close() }
        let output = try FileHandle(forWritingTo: dest)
        defer { try? output.close() }
        try input.seek(toOffset: UInt64(offset))
        while let data = try input.read(upToCount: Plan.chunkSize), !data.isEmpty {
            try output.write(contentsOf: data)
        }
    }
}

/// The photo library, through PhotoKit.
enum Library {
    struct Folder: Encodable {
        let id: String
        let name: String
        let count: Int
        /// `library`, `smart` or `album`.
        let kind: String
    }

    struct Exported {
        let url: URL
        let filename: String
        let mime: String?
    }

    static func folders() -> [Folder] {
        var out: [Folder] = []
        let smart: [PHAssetCollectionSubtype] = [
            .smartAlbumUserLibrary, .smartAlbumFavorites, .smartAlbumScreenshots,
            .smartAlbumSelfPortraits, .smartAlbumVideos, .smartAlbumLivePhotos,
        ]
        for subtype in smart {
            PHAssetCollection.fetchAssetCollections(with: .smartAlbum, subtype: subtype, options: nil)
                .enumerateObjects { c, _, _ in
                    out.append(Folder(
                        id: c.localIdentifier, name: c.localizedTitle ?? "Photos",
                        count: PHAsset.fetchAssets(in: c, options: nil).count,
                        kind: subtype == .smartAlbumUserLibrary ? "library" : "smart"))
                }
        }
        PHAssetCollection.fetchAssetCollections(with: .album, subtype: .albumRegular, options: nil)
            .enumerateObjects { c, _, _ in
                out.append(Folder(
                    id: c.localIdentifier, name: c.localizedTitle ?? "Album",
                    count: PHAsset.fetchAssets(in: c, options: nil).count, kind: "album"))
            }
        return out
    }

    static func assets(in folderIds: [String]) -> [AssetInfo] {
        var byId: [String: AssetInfo] = [:]
        var order: [String] = []
        let collections = PHAssetCollection.fetchAssetCollections(
            withLocalIdentifiers: folderIds, options: nil)
        collections.enumerateObjects { c, _, _ in
            let opts = PHFetchOptions()
            opts.sortDescriptors = [NSSortDescriptor(key: "creationDate", ascending: true)]
            PHAsset.fetchAssets(in: c, options: opts).enumerateObjects { a, _, _ in
                if byId[a.localIdentifier] != nil {
                    byId[a.localIdentifier]?.folderIds.append(c.localIdentifier)
                    return
                }
                guard a.mediaType == .image || a.mediaType == .video else { return }
                order.append(a.localIdentifier)
                byId[a.localIdentifier] = AssetInfo(
                    localId: a.localIdentifier, folderIds: [c.localIdentifier],
                    modified: a.modificationDate ?? a.creationDate ?? Date(timeIntervalSince1970: 0),
                    created: a.creationDate, isVideo: a.mediaType == .video,
                    isLive: a.mediaSubtypes.contains(.photoLive),
                    isScreenshot: a.mediaSubtypes.contains(.photoScreenshot),
                    isEdited: a.hasAdjustments)
            }
        }
        return order.compactMap { byId[$0] }
    }

    /// The resource of an asset for a version.
    private static func resource(_ asset: PHAsset, version: String) -> PHAssetResource? {
        let all = PHAssetResource.assetResources(for: asset)
        let wanted: [PHAssetResourceType]
        switch version {
        case "edited": wanted = [.fullSizePhoto, .fullSizeVideo]
        case "motion": wanted = [.pairedVideo, .fullSizePairedVideo]
        default: wanted = [.photo, .video]
        }
        for t in wanted { if let r = all.first(where: { $0.type == t }) { return r } }
        return version == "original" ? all.first : nil
    }

    /// Copy a version to a temporary file, downloading it from iCloud when needed.
    static func export(_ item: WorkItem) async throws -> Exported {
        guard let asset = PHAsset.fetchAssets(withLocalIdentifiers: [item.asset.localId], options: nil)
                .firstObject,
              let res = resource(asset, version: item.version)
        else { throw ApiError(status: 0, message: "asset not found") }
        let url = Store.tempDir.appendingPathComponent(UUID().uuidString)
        let opts = PHAssetResourceRequestOptions()
        opts.isNetworkAccessAllowed = true
        try await withCheckedThrowingContinuation { (c: CheckedContinuation<Void, Error>) in
            PHAssetResourceManager.default().writeData(for: res, toFile: url, options: opts) { err in
                if let err { c.resume(throwing: err) } else { c.resume() }
            }
        }
        var name = res.originalFilename
        if item.version == "edited" {
            let ext = (name as NSString).pathExtension
            name = (name as NSString).deletingPathExtension + "-edited" + (ext.isEmpty ? "" : ".\(ext)")
        }
        let mime = UTType(res.uniformTypeIdentifier)?.preferredMIMEType
        return Exported(url: url, filename: name, mime: mime)
    }

    /// Delete assets from the phone; iOS asks the member to confirm. Returns the ids deleted.
    static func delete(_ localIds: [String]) async throws -> [String] {
        let assets = PHAsset.fetchAssets(withLocalIdentifiers: localIds, options: nil)
        var ids: [String] = []
        assets.enumerateObjects { a, _, _ in ids.append(a.localIdentifier) }
        if ids.isEmpty { return [] }
        try await PHPhotoLibrary.shared().performChanges {
            PHAssetChangeRequest.deleteAssets(assets)
        }
        return ids
    }
}
