import Foundation
import ObjectiveC
import UIKit

/// The rest of a large file goes through a background URLSession, so iOS keeps sending it while
/// the app is suspended or closed. Each transfer is one `PUT /api/uploads/{id}/rest` of a file
/// holding the bytes from the upload's offset. When it ends, the next backup run finds the upload
/// complete and registers the asset (see `Engine.send`), so nothing has to run when it finishes.
final class BackgroundUploads: NSObject, URLSessionTaskDelegate {
    static let shared = BackgroundUploads()
    static let identifier = "ch.homy.app.photo-backup.uploads"

    private let lock = NSLock()
    /// Who waits for a transfer, by task.
    private var waiting: [Int: CheckedContinuation<Int, Error>] = [:]
    /// Transfers that ended before anyone waited: their HTTP status, or the error.
    private var ended: [Int: Result<Int, Error>] = [:]
    /// What iOS gave to call once the events of a relaunch are handled.
    var finishEvents: (() -> Void)?

    private(set) lazy var session: URLSession = {
        let c = URLSessionConfiguration.background(withIdentifier: Self.identifier)
        c.sessionSendsLaunchEvents = true
        c.isDiscretionary = false
        c.timeoutIntervalForResource = 7 * 24 * 3600
        return URLSession(configuration: c, delegate: self, delegateQueue: nil)
    }()

    /// Where the bytes of a transfer wait until it ends.
    static var dir: URL {
        let d = Store.tempDir.appendingPathComponent("transfers", isDirectory: true)
        try? FileManager.default.createDirectory(at: d, withIntermediateDirectories: true)
        return d
    }

    /// The transfer still going for an upload, from this run or an earlier one.
    func running(upload id: String) async -> URLSessionTask? {
        let tasks = await session.allTasks
        return tasks.first {
            Self.upload(of: $0) == id && ($0.state == .running || $0.state == .suspended)
        }
    }

    /// Start sending `file` (the bytes from `offset`) to the upload. The file is deleted when the
    /// transfer ends.
    func start(_ request: URLRequest, file: URL, upload id: String) -> URLSessionTask {
        let task = session.uploadTask(with: request, fromFile: file)
        task.taskDescription = "\(id)\n\(file.path)"
        task.resume()
        return task
    }

    /// Wait for a transfer to end: its HTTP status. Cancelling the wait leaves the transfer going.
    func wait(_ task: URLSessionTask) async throws -> Int {
        let key = task.taskIdentifier
        return try await withTaskCancellationHandler {
            try await withCheckedThrowingContinuation { (c: CheckedContinuation<Int, Error>) in
                lock.lock()
                if let r = ended.removeValue(forKey: key) {
                    lock.unlock()
                    c.resume(with: r)
                    return
                }
                waiting[key] = c
                lock.unlock()
            }
        } onCancel: {
            lock.lock()
            let c = waiting.removeValue(forKey: key)
            lock.unlock()
            c?.resume(throwing: CancellationError())
        }
    }

    func urlSession(_ session: URLSession, task: URLSessionTask, didCompleteWithError error: Error?) {
        if let path = task.taskDescription?.split(separator: "\n").last {
            try? FileManager.default.removeItem(atPath: String(path))
        }
        let result: Result<Int, Error> = error.map { .failure($0) }
            ?? .success((task.response as? HTTPURLResponse)?.statusCode ?? 0)
        lock.lock()
        let c = waiting.removeValue(forKey: task.taskIdentifier)
        if c == nil { ended[task.taskIdentifier] = result }
        lock.unlock()
        c?.resume(with: result)
    }

    func urlSessionDidFinishEvents(forBackgroundURLSession session: URLSession) {
        DispatchQueue.main.async {
            self.finishEvents?()
            self.finishEvents = nil
        }
    }

    private static func upload(of task: URLSessionTask) -> String? {
        task.taskDescription?.split(separator: "\n").first.map(String.init)
    }

    /// iOS relaunches the app in the background when transfers end and calls
    /// `application(_:handleEventsForBackgroundURLSession:completionHandler:)` on its delegate.
    /// The app's delegate is Tauri's, so the method is added to it here unless it has one.
    static func handleRelaunches() {
        guard let delegate = UIApplication.shared.delegate else { return }
        let cls: AnyClass = type(of: delegate)
        let sel = #selector(
            UIApplicationDelegate.application(_:handleEventsForBackgroundURLSession:completionHandler:))
        if class_getInstanceMethod(cls, sel) != nil { return }
        let block: @convention(block) (AnyObject, UIApplication, String, @escaping () -> Void) -> Void =
            { _, _, id, done in
                guard id == identifier else {
                    done()
                    return
                }
                shared.finishEvents = done
                _ = shared.session
            }
        class_addMethod(cls, sel, imp_implementationWithBlock(block), "v@:@@@?")
    }
}
