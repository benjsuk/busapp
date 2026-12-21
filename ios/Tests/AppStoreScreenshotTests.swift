import XCTest

final class AppStoreScreenshotTests: XCTestCase {
    private func capture(_ name: String) throws {
        Thread.sleep(forTimeInterval: 1) // Let card transitions settle before taking store artwork.
        let image = XCUIScreen.main.screenshot()
        let attachment = XCTAttachment(screenshot: image)
        attachment.name = name
        attachment.lifetime = .keepAlways
        add(attachment)
        let folder = FileManager.default.urls(for: .documentDirectory, in: .userDomainMask)[0].appendingPathComponent("app-store")
        try FileManager.default.createDirectory(at: folder, withIntermediateDirectories: true)
        try image.pngRepresentation.write(to: folder.appendingPathComponent(name + ".png"))
    }

    func testCaptureReleaseScreens() throws {
        continueAfterFailure = false
        let app = XCUIApplication()
        app.launchArguments = [] // Real app and feeds; no simulated vehicles or mocked UI.
        app.launch()
        let web = app.webViews.firstMatch
        XCTAssertTrue(web.waitForExistence(timeout: 40))
        XCTAssertTrue(web.buttons["Plan"].waitForExistence(timeout: 45))
        // Wait for real map data before capturing the map.
        let loaded = web.staticTexts.matching(NSPredicate(format: "label CONTAINS 'stops' AND label CONTAINS 'buses'")).firstMatch
        XCTAssertTrue(loaded.waitForExistence(timeout: 40), "Live map did not finish loading")
        Thread.sleep(forTimeInterval: 4) // Allow real map tiles to finish after feed data.
        try capture("01-map")

        web.buttons["Plan"].tap()
        XCTAssertTrue(web.staticTexts["Plan a journey"].waitForExistence(timeout: 10))
        try capture("02-plan")
        // WebKit exposes aria-pressed controls as toggles on iOS, not Buttons.
        let arrive = web.descendants(matching: .any).matching(NSPredicate(format: "label == 'Arrive by'")).firstMatch
        if arrive.waitForExistence(timeout: 5) {
            arrive.tap()
            let later = web.buttons.matching(NSPredicate(format: "label CONTAINS 'Mon' OR label CONTAINS 'Tue' OR label CONTAINS 'Wed' OR label CONTAINS 'Thu' OR label CONTAINS 'Fri' OR label CONTAINS 'Sat' OR label CONTAINS 'Sun'")).firstMatch
            if later.waitForExistence(timeout: 5) {
                later.tap()
                if app.staticTexts["Arrival deadline"].waitForExistence(timeout: 5) {try capture("03-arrive-by")}
            }
        }
        // Relaunch gives a clean UI even if the native picker remains presented.
        app.terminate(); app.launch()
        XCTAssertTrue(web.buttons["Settings"].waitForExistence(timeout: 40))
        web.buttons["Settings"].tap()
        XCTAssertTrue(web.staticTexts["Accent colour"].waitForExistence(timeout: 10))
        try capture("04-personalise")
    }
}
