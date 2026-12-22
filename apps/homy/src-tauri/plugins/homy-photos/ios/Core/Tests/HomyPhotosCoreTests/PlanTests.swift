import Foundation
import XCTest

@testable import HomyPhotosCore

final class PlanTests: XCTestCase {
    let t0 = Date(timeIntervalSince1970: 1_700_000_000)

    func asset(_ id: String, _ folders: [String], edited: Bool = false, live: Bool = false,
               video: Bool = false, screenshot: Bool = false) -> AssetInfo {
        AssetInfo(localId: id, folderIds: folders, modified: t0, isVideo: video, isLive: live,
                  isScreenshot: screenshot, isEdited: edited)
    }

    func testVersionsFollowTheEditedSetting() {
        let a = asset("a", [], edited: true, live: true)
        XCTAssertEqual(Plan.versions(a, edited: .edited), ["edited", "motion"])
        XCTAssertEqual(Plan.versions(a, edited: .both), ["original", "edited", "motion"])
        XCTAssertEqual(Plan.versions(a, edited: .original), ["original", "motion"])
        XCTAssertEqual(Plan.versions(asset("b", []), edited: .both), ["original"])
    }

    func testWorkTakesEachAssetOnceInFolderOrder() {
        let folders = [
            FolderRule(folder_id: "trips", name: "Trips", enabled: true),
            FolderRule(folder_id: "all", name: "Recents", enabled: true),
            FolderRule(folder_id: "off", name: "Hidden", enabled: false),
        ]
        let assets = [
            asset("1", ["all", "trips"]), asset("2", ["all"]), asset("3", ["off"]),
            asset("4", ["all"], screenshot: true), asset("5", ["all"], video: true),
        ]
        var s = BackupSettings()
        let work = Plan.work(assets: assets, folders: folders, settings: s, cache: [:])
        XCTAssertEqual(work.map(\.asset.localId), ["1", "2", "4", "5"])
        XCTAssertEqual(work[0].folderId, "trips")
        XCTAssertEqual(work[2].sort, "screenshot")
        s.videos = false
        let noVideos = Plan.work(assets: assets, folders: folders, settings: s, cache: [:])
        XCTAssertEqual(noVideos.map(\.asset.localId), ["1", "2", "4"])
    }

    func testDoneAndUnchangedIsSkipped() {
        let folders = [FolderRule(folder_id: "all", name: "Recents", enabled: true)]
        let a = asset("1", ["all"])
        let done = [Plan.key("1", "original"): CacheEntry(modified: t0, sha256: "x", done: true)]
        XCTAssertTrue(Plan.work(assets: [a], folders: folders, settings: .init(), cache: done).isEmpty)
        let changed = [Plan.key("1", "original"):
            CacheEntry(modified: t0.addingTimeInterval(-60), sha256: "x", done: true)]
        XCTAssertEqual(
            Plan.work(assets: [a], folders: folders, settings: .init(), cache: changed).count, 1)
    }

    func testChunksCoverTheFileFromAnOffset() {
        let c = Plan.chunks(size: 20, from: 4, chunk: 8)
        XCTAssertEqual(c.map(\.0), [4, 12])
        XCTAssertEqual(c.map(\.1), [8, 8])
        XCTAssertEqual(Plan.chunks(size: 21, chunk: 8).last!.1, 5)
        XCTAssertTrue(Plan.chunks(size: 8, from: 8, chunk: 8).isEmpty)
    }

    func testStatusesThatNeedNoUpload() {
        XCTAssertTrue(Plan.isDone("duplicate"))
        XCTAssertTrue(Plan.isDone("deleted"))
        XCTAssertFalse(Plan.isDone("changed"))
        XCTAssertFalse(Plan.isDone("new"))
    }

    func testSha256OfAFile() throws {
        let url = FileManager.default.temporaryDirectory.appendingPathComponent(UUID().uuidString)
        try Data("abc".utf8).write(to: url)
        defer { try? FileManager.default.removeItem(at: url) }
        XCTAssertEqual(
            try Plan.sha256(of: url),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad")
    }

    func testSettingsDecodeFromHomy() throws {
        let json = #"{"wifi_only":false,"charging_only":true,"edited":"both","smart_sort":true,"videos":false}"#
        let s = try JSONDecoder().decode(BackupSettings.self, from: Data(json.utf8))
        XCTAssertEqual(s.edited, .both)
        XCTAssertFalse(s.videos)
    }
}
