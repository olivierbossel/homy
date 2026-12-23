import BackgroundTasks
import Foundation
import Photos
import SwiftRs
import Tauri
import UIKit
import WebKit

struct ConfigureArgs: Decodable {
    let serverUrl: String?
    let token: String?
    let deviceId: String?
    let wifiOnly: Bool?
    let chargingOnly: Bool?
}

struct SyncArgs: Decodable {
    let force: Bool?
}

struct FreeArgs: Decodable {
    let localIds: [String]
}

struct FoldersReply: Encodable {
    let folders: [Library.Folder]
}

struct StatusReply: Encodable {
    let permission: String
    let configured: Bool
    let deviceId: String?
    let backup: BackupStatus
}

/// Phone backup on iOS and iPadOS. Commands: `info`, `status`, `permission`, `folders`,
/// `configure`, `sync`, `free`.
class HomyPhotosPlugin: Plugin, PHPhotoLibraryChangeObserver {
    static let taskId = "ch.homy.app.photo-backup"
    private var debounce: DispatchWorkItem?

    override init() {
        super.init()
        // Large files go on uploading while the app is suspended; reconnect to those transfers.
        BackgroundUploads.handleRelaunches()
        _ = BackgroundUploads.shared.session
        // Background tasks must be registered while the app launches.
        BGTaskScheduler.shared.register(forTaskWithIdentifier: Self.taskId, using: nil) { task in
            Self.handle(task as! BGProcessingTask)
        }
        NotificationCenter.default.addObserver(
            forName: UIApplication.didBecomeActiveNotification, object: nil, queue: .main
        ) { _ in Engine.shared.start(force: false) }
        NotificationCenter.default.addObserver(
            forName: UIApplication.didEnterBackgroundNotification, object: nil, queue: .main
        ) { _ in Self.schedule() }
        if Self.permission() == "granted" || Self.permission() == "limited" {
            PHPhotoLibrary.shared().register(self)
        }
    }

    // MARK: background

    static func schedule() {
        guard let config = Store.loadConfig() else {
            BGTaskScheduler.shared.cancel(taskRequestWithIdentifier: taskId)
            return
        }
        let req = BGProcessingTaskRequest(identifier: taskId)
        req.requiresNetworkConnectivity = true
        req.requiresExternalPower = config.chargingOnly
        req.earliestBeginDate = Date(timeIntervalSinceNow: 15 * 60)
        try? BGTaskScheduler.shared.submit(req)
    }

    static func handle(_ task: BGProcessingTask) {
        schedule()
        guard let run = Engine.shared.start(force: false) else {
            task.setTaskCompleted(success: true)
            return
        }
        task.expirationHandler = { Engine.shared.cancel() }
        Task {
            await run.value
            task.setTaskCompleted(success: Engine.shared.status.lastError == nil)
        }
    }

    func photoLibraryDidChange(_ changeInstance: PHChange) {
        // New photos: back up a little later, once the burst of changes settles.
        DispatchQueue.main.async {
            self.debounce?.cancel()
            let work = DispatchWorkItem { Engine.shared.start(force: false) }
            self.debounce = work
            DispatchQueue.main.asyncAfter(deadline: .now() + 30, execute: work)
        }
    }

    // MARK: commands

    static func permission() -> String {
        switch PHPhotoLibrary.authorizationStatus(for: .readWrite) {
        case .authorized: return "granted"
        case .limited: return "limited"
        case .denied, .restricted: return "denied"
        default: return "prompt"
        }
    }

    @objc public func info(_ invoke: Invoke) {
        let version = Bundle.main.infoDictionary?["CFBundleShortVersionString"] as? String ?? ""
        invoke.resolve([
            "name": UIDevice.current.name, "model": UIDevice.current.model,
            "platform": "ios", "appVersion": version,
        ])
    }

    @objc public func status(_ invoke: Invoke) {
        let config = Store.loadConfig()
        invoke.resolve(StatusReply(
            permission: Self.permission(), configured: config != nil,
            deviceId: config?.deviceId ?? Store.lastDeviceId, backup: Engine.shared.status))
    }

    @objc public func permission(_ invoke: Invoke) {
        PHPhotoLibrary.requestAuthorization(for: .readWrite) { _ in
            let p = Self.permission()
            if p == "granted" || p == "limited" { PHPhotoLibrary.shared().register(self) }
            invoke.resolve(["permission": p])
        }
    }

    @objc public func folders(_ invoke: Invoke) {
        DispatchQueue.global(qos: .userInitiated).async {
            invoke.resolve(FoldersReply(folders: Library.folders()))
        }
    }

    /// Where to back up to, or stop (all fields empty): the session token, server and device.
    @objc public func configure(_ invoke: Invoke) throws {
        let a = try invoke.parseArgs(ConfigureArgs.self)
        if let url = a.serverUrl, let token = a.token, let device = a.deviceId {
            if (Store.loadConfig()?.deviceId ?? Store.lastDeviceId) != device { Store.clearCache() }
            Store.lastDeviceId = device
            Store.saveConfig(BackupConfig(
                serverUrl: url, token: token, deviceId: device,
                wifiOnly: a.wifiOnly ?? true, chargingOnly: a.chargingOnly ?? false))
            Self.schedule()
        } else {
            // Off: the phone keeps which device it is (and what it sent), to pick up again later.
            Engine.shared.cancel()
            Store.saveConfig(nil)
            Self.schedule()
        }
        invoke.resolve()
    }

    @objc public func sync(_ invoke: Invoke) throws {
        let a = try invoke.parseArgs(SyncArgs.self)
        let started = Engine.shared.start(force: a.force ?? true) != nil
        invoke.resolve(["started": started])
    }

    @objc public func free(_ invoke: Invoke) throws {
        let a = try invoke.parseArgs(FreeArgs.self)
        Task {
            do {
                let deleted = try await Library.delete(a.localIds)
                invoke.resolve(["deleted": deleted])
            } catch {
                // Cancelled by the member, or not allowed.
                invoke.resolve(["deleted": [String]()])
            }
        }
    }
}

@_cdecl("init_plugin_homy_photos")
func initPlugin() -> Plugin {
    return HomyPhotosPlugin()
}
