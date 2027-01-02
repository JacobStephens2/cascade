import SwiftUI

/// Compact menu-bar surface — the 95%-case daily interaction. Click the
/// drop icon, see status, hit play, pick a duration.
struct MenuBarRoot: View {
    @Environment(AppStore.self) private var store
    @Environment(\.openWindow) private var openWindow

    var body: some View {
        let snapshot = store.snapshot
        VStack(alignment: .leading, spacing: 10) {
            BrandMark()
            Text(snapshot.timer.statusLabel).lettering(12, CascadeColors.inkDim)

            Divider()

            // Big play / pause action.
            Button {
                store.dispatch(.togglePlayback)
            } label: {
                Label(snapshot.primaryButtonLabel, systemImage: snapshot.isPlaying ? "pause.fill" : "play.fill")
                    .frame(maxWidth: .infinity)
            }
            .buttonStyle(.primaryChip)

            // Inline volume.
            HStack {
                Image(systemName: "speaker.fill")
                    .foregroundStyle(CascadeColors.inkDim)
                Slider(
                    value: Binding(
                        get: { Double(snapshot.volumePercent) },
                        set: { store.dispatch(.setVolume(percent: Int($0.rounded()))) }
                    ),
                    in: 0 ... 100
                )
                Image(systemName: "speaker.wave.3.fill")
                    .foregroundStyle(CascadeColors.inkDim)
            }

            Divider()

            Text("Focus session").headingLettering()
            HStack(spacing: 6) {
                ForEach(snapshot.timerOptions.focusPresets, id: \.minutes) { preset in
                    Button(preset.shortLabel) { store.dispatch(.startPomodoro(minutes: preset.minutes)) }
                        .buttonStyle(.chip)
                }
            }

            Text("Sleep timer").headingLettering()
            HStack(spacing: 6) {
                ForEach(snapshot.timerOptions.sleepPresets, id: \.minutes) { preset in
                    Button(preset.shortLabel) { store.dispatch(.startSleepTimer(minutes: preset.minutes)) }
                        .buttonStyle(.ghostChip)
                }
            }

            if snapshot.timer.isActive {
                Button("Cancel timer") { store.dispatch(.cancelTimer) }
                    .buttonStyle(.link)
            }

            Divider()

            Button("Open Cascade…") {
                NSApp.activate(ignoringOtherApps: true)
                openWindow(id: "main")
            }
            SettingsLink {
                Text("Settings…")
            }
            .keyboardShortcut(",", modifiers: [.command])
            Button("Quit Cascade") { NSApp.terminate(nil) }
                .keyboardShortcut("q", modifiers: [.command])
        }
        .padding(14)
        .frame(width: 280)
        .background { CascadeBackdrop(isPlaying: snapshot.isPlaying, progress: snapshot.timer.progress) }
        .tint(CascadeColors.accent)
        .preferredColorScheme(.dark)
    }
}
