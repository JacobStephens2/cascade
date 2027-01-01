import SwiftUI

/// Recording or live waterfall, and the live one's sliders. Shared by the
/// macOS and iOS UIs; without a recording there is nothing to switch.
struct SoundControlsView: View {
    @Environment(AppStore.self) private var store

    var body: some View {
        let sound = store.snapshot.sound
        VStack(alignment: .leading, spacing: 12) {
            HStack {
                VStack(alignment: .leading, spacing: 2) {
                    Text("Live waterfall")
                        .font(.title3.weight(.light))
                    Text("Made as you listen. Never repeats.")
                        .font(.caption)
                        .foregroundStyle(.secondary)
                }
                // The toggle carries the label.
                .accessibilityHidden(AudioEngine.hasRecording)
                Spacer()
                if AudioEngine.hasRecording {
                    Toggle(
                        "Live waterfall",
                        isOn: Binding(
                            get: { sound.live },
                            set: { store.dispatch(.setLiveSound(live: $0)) }
                        )
                    )
                    .labelsHidden()
                    .accessibilityHint("Made as you listen. Never repeats.")
                }
            }
            if sound.live {
                SceneSlider(name: "Height", percent: sound.height) {
                    store.dispatch(.setScene(height: $0, distance: sound.distance, rain: sound.rain))
                }
                SceneSlider(name: "Distance", percent: sound.distance) {
                    store.dispatch(.setScene(height: sound.height, distance: $0, rain: sound.rain))
                }
                SceneSlider(name: "Rain", percent: sound.rain) {
                    store.dispatch(.setScene(height: sound.height, distance: sound.distance, rain: $0))
                }
            }
        }
    }
}

private struct SceneSlider: View {
    let name: String
    let percent: Int
    let onChange: (Int) -> Void

    var body: some View {
        VStack(alignment: .leading, spacing: 6) {
            HStack {
                Text(name)
                    .font(.caption)
                    .foregroundStyle(.secondary)
                    .tracking(2)
                Spacer()
                Text("\(percent)%")
                    .font(.caption.monospacedDigit())
            }
            // The slider carries the name and value.
            .accessibilityHidden(true)
            Slider(
                value: Binding(
                    get: { Double(percent) },
                    set: { onChange(Int($0.rounded())) }
                ),
                in: 0 ... 100
            )
            .accessibilityLabel(name)
            .accessibilityValue("\(percent)%")
        }
    }
}
