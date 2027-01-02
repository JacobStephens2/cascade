import AppKit

/// P plays and pauses in every Cascade window, as on the web. A menu item
/// holds one shortcut, and Toggle Playback gives that to Space.
@MainActor
enum PlaybackKey {
    private static var monitor: Any?

    static func listen(_ toggle: @escaping () -> Void) {
        guard monitor == nil else { return }
        monitor = NSEvent.addLocalMonitorForEvents(matching: .keyDown) { event in
            guard event.charactersIgnoringModifiers?.lowercased() == "p",
                  event.modifierFlags.isDisjoint(with: [.command, .control, .option]),
                  // A text field being edited puts a text view in charge.
                  !(event.window?.firstResponder is NSText)
            else { return event }
            if !event.isARepeat { toggle() }
            return nil
        }
    }
}
