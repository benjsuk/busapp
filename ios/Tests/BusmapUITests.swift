import XCTest

final class BusmapUITests: XCTestCase {
    private func capture(_ name:String,_ app:XCUIApplication){
        let image=XCTAttachment(screenshot:app.screenshot());image.name=name;image.lifetime = .keepAlways;add(image)
    }
    func testMapDetailsAndPlanning() throws {
        let app = XCUIApplication()
        app.launch()
        let list = app.buttons["List"]
        XCTAssertTrue(list.waitForExistence(timeout: 20))
        XCTAssertTrue(app.buttons["Find my location"].exists)
        // Allow the first live stop response to populate the nearby list.
        capture("map",app)
        list.tap()
        let nearby = app.buttons.matching(NSPredicate(format: "label CONTAINS[c] %@", "Inverness")).firstMatch
        if !nearby.waitForExistence(timeout: 10) {
            app.buttons["Map"].tap()
            list.tap()
        }
        XCTAssertTrue(nearby.waitForExistence(timeout: 15))
        nearby.tap()
        let expand = app.buttons["Expand details to full screen"]
        XCTAssertTrue(expand.waitForExistence(timeout: 10))
        capture("details",app)
        expand.tap()
        XCTAssertTrue(app.buttons["Collapse details"].waitForExistence(timeout: 5))
        app.buttons["Collapse details"].tap()
        app.buttons["Close"].tap()

        app.buttons["Plan"].tap()
        XCTAssertTrue(app.staticTexts["Plan a journey"].waitForExistence(timeout: 5))
        capture("plan",app)
        app.buttons["Leave later"].tap()
        XCTAssertTrue(app.staticTexts["Departure time"].waitForExistence(timeout: 5))
        XCTAssertTrue(app.buttons["Leave now"].exists)
        app.buttons["Leave now"].tap()
        XCTAssertTrue(app.staticTexts["Plan a journey"].waitForExistence(timeout: 5))
        app.buttons["Arrive by"].tap()
        let deadline=app.buttons["Journey time"]
        XCTAssertTrue(deadline.waitForExistence(timeout:5))
        deadline.tap()
        XCTAssertTrue(app.staticTexts["Arrival deadline"].waitForExistence(timeout:5))
        XCTAssertTrue(app.datePickers.firstMatch.exists || app.pickerWheels.count>0)
        capture("arrival-deadline",app)
        app.buttons["Confirm arrival deadline"].tap()
        XCTAssertTrue(app.staticTexts["Plan a journey"].waitForExistence(timeout:5))
        app.buttons["Settings"].tap()
        capture("settings",app)
    }
}
