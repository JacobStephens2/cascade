import SwiftUI

/// Ways to start a timer; while one runs, only the way to stop it.
struct TimerControls: View {
    private enum Mode { case focus, sleep }

    @Environment(AppStore.self) private var store
    @State private var showCustom = false
    @State private var mode = Mode.focus
    /// `nil` until the user changes it, so the field shows the core's pre-fill
    /// for the chosen mode.
    @State private var chosenMinutes: Int?

    private var options: TimerOptions { store.snapshot.timerOptions }

    private var minutes: Int {
        chosenMinutes ?? (mode == .focus ? options.customFocusMinutes : options.customSleepMinutes)
    }

    var body: some View {
        if store.snapshot.timer.isActive {
            Button("Cancel timer") { store.dispatch(.cancelTimer) }
                .buttonStyle(.ghostChip)
        } else {
            VStack(alignment: .leading, spacing: 18) {
                section("Focus session") {
                    ForEach(options.focusPresets, id: \.minutes) { preset in
                        Button(preset.label) { store.dispatch(.startPomodoro(minutes: preset.minutes)) }
                            .buttonStyle(.chip)
                    }
                }
                section("Sleep timer") {
                    ForEach(options.sleepPresets, id: \.minutes) { preset in
                        Button(preset.label) { store.dispatch(.startSleepTimer(minutes: preset.minutes)) }
                            .buttonStyle(.ghostChip)
                    }
                }
                section("Stopwatch") {
                    Button("Start stopwatch") { store.dispatch(.startStopwatch) }
                        .buttonStyle(.ghostChip)
                }
                section("Custom") {
                    Button("Custom…") { showCustom.toggle() }
                        .buttonStyle(.ghostChip(active: showCustom))
                        .accessibilityValue(showCustom ? "Open" : "Closed")
                }
                if showCustom { custom }
            }
            .frame(maxWidth: .infinity, alignment: .leading)
        }
    }

    private func section(_ title: String, @ViewBuilder chips: () -> some View) -> some View {
        VStack(alignment: .leading, spacing: 8) {
            Text(title).headingLettering()
            HStack(spacing: 8, content: chips)
        }
    }

    private var custom: some View {
        VStack(alignment: .leading, spacing: 12) {
            HStack(spacing: 6) {
                modeChip("Focus", .focus)
                modeChip("Sleep", .sleep)
            }
            // Side by side where there is room, as on all but small phones.
            ViewThatFits(in: .horizontal) {
                HStack(spacing: 12) { minutesAndStart }
                VStack(alignment: .leading, spacing: 12) { minutesAndStart }
            }
        }
        .frame(maxWidth: .infinity, alignment: .leading)
        .card(padding: 14)
    }

    @ViewBuilder
    private var minutesAndStart: some View {
        HStack(spacing: 10) { minutesField }
        Button(mode == .focus ? "Start session" : "Start sleep timer", action: start)
            .buttonStyle(.primaryChip)
            .fixedSize()
    }

    private func modeChip(_ name: String, _ its: Mode) -> some View {
        Button(name) {
            mode = its
            chosenMinutes = nil
        }
        .buttonStyle(.ghostChip(active: mode == its))
        .accessibilityAddTraits(mode == its ? .isSelected : [])
    }

    @ViewBuilder
    private var minutesField: some View {
        #if os(macOS)
        Text("Minutes").labelLettering()
        TextField(
            "Minutes",
            value: Binding(get: { minutes }, set: { chosenMinutes = $0 }),
            format: .number.grouping(.never)
        )
        .textFieldStyle(WellFieldStyle())
        .frame(width: 70)
        .onSubmit(start)
        #else
        // Steps keep the keyboard away, for one hand in the dark.
        Stepper(
            value: Binding(get: { minutes }, set: { chosenMinutes = $0 }),
            in: options.minMinutes ... options.maxMinutes,
            step: 5
        ) {
            Text("\(minutes) min").monospacedDigit().lettering(14)
        }
        .fixedSize()
        #endif
    }

    private func start() {
        // Only a positive number crosses; the core clamps it into the limits.
        let (minutes, mode) = (minutes, mode)
        guard minutes > 0 else { return }
        chosenMinutes = nil
        showCustom = false
        store.dispatch(mode == .focus ? .startPomodoro(minutes: minutes) : .startSleepTimer(minutes: minutes))
    }
}
