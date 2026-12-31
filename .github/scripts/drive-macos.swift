// Moves the pointer, clicks, and scrolls on a Mac, and lists the windows. drive-macos.yml uses it.
import AppKit
import CoreGraphics
import Foundation

let arguments = Array(CommandLine.arguments.dropFirst())
let source = CGEventSource(stateID: .hidSystemState)

func fail(_ message: String) -> Never {
    FileHandle.standardError.write((message + "\n").data(using: .utf8)!)
    exit(1)
}

func number(_ index: Int) -> Double {
    guard index < arguments.count, let value = Double(arguments[index]) else {
        fail("Argument \(index) must be a number.")
    }
    return value
}

func point(_ index: Int) -> CGPoint {
    CGPoint(x: number(index), y: number(index + 1))
}

func pause(_ milliseconds: UInt32) {
    usleep(milliseconds * 1000)
}

func mouse(_ type: CGEventType, _ place: CGPoint, _ button: CGMouseButton = .left, count: Int64 = 1) {
    let event = CGEvent(mouseEventSource: source, mouseType: type, mouseCursorPosition: place, mouseButton: button)
    event?.setIntegerValueField(.mouseEventClickState, value: count)
    event?.post(tap: .cghidEventTap)
}

func move(to place: CGPoint) {
    mouse(.mouseMoved, place)
    pause(60)
}

switch arguments.first {
case "displays":
    for screen in NSScreen.screens {
        print("frame \(screen.frame) visible \(screen.visibleFrame) scale \(screen.backingScaleFactor)")
    }
case "windows":
    let options: CGWindowListOption = [.optionOnScreenOnly, .excludeDesktopElements]
    let windows = CGWindowListCopyWindowInfo(options, kCGNullWindowID) as? [[String: Any]] ?? []
    for window in windows {
        let owner = window[kCGWindowOwnerName as String] as? String ?? ""
        let name = window[kCGWindowName as String] as? String ?? ""
        let layer = window[kCGWindowLayer as String] as? Int ?? 0
        let id = window[kCGWindowNumber as String] as? Int ?? 0
        let bounds = window[kCGWindowBounds as String] as? [String: Double] ?? [:]
        let place = ["X", "Y", "Width", "Height"].map { String(Int(bounds[$0] ?? 0)) }.joined(separator: " ")
        print("\(id)|\(owner)|\(name)|layer \(layer)|\(place)")
    }
case "move":
    move(to: point(1))
case "click", "right-click":
    let place = point(1)
    let isRight = arguments[0] == "right-click"
    let count = arguments.count > 3 ? Int64(number(3)) : 1
    move(to: place)
    for click in 1...count {
        mouse(isRight ? .rightMouseDown : .leftMouseDown, place, isRight ? .right : .left, count: click)
        pause(40)
        mouse(isRight ? .rightMouseUp : .leftMouseUp, place, isRight ? .right : .left, count: click)
        pause(60)
    }
case "drag":
    let (start, end) = (point(1), point(3))
    let steps = arguments.count > 5 ? Int(number(5)) : 30
    move(to: start)
    mouse(.leftMouseDown, start)
    pause(80)
    for step in 1...steps {
        let part = Double(step) / Double(steps)
        let place = CGPoint(x: start.x + (end.x - start.x) * part, y: start.y + (end.y - start.y) * part)
        mouse(.leftMouseDragged, place)
        pause(16)
    }
    mouse(.leftMouseUp, end)
case "scroll":
    let place = point(1)
    let (distance, steps) = (number(3), arguments.count > 4 ? Int(number(4)) : 20)
    move(to: place)
    for _ in 1...steps {
        let turn = Int32(distance / Double(steps))
        let event = CGEvent(scrollWheelEvent2Source: source, units: .pixel, wheelCount: 1, wheel1: turn, wheel2: 0, wheel3: 0)
        event?.post(tap: .cghidEventTap)
        pause(16)
    }
default:
    fail("Usage: drive displays | windows | move X Y | click X Y [COUNT] | right-click X Y | drag X Y X Y [STEPS] | scroll X Y DISTANCE [STEPS]")
}
