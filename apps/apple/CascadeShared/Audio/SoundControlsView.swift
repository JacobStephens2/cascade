import SwiftUI

/// Recording or live waterfall, and the live one's sliders. Without a
/// recording there is nothing to switch.
struct SoundControlsView: View {
    @Environment(AppStore.self) private var store

    var body: some View {
        let sound = store.snapshot.sound
        VStack(alignment: .leading, spacing: 18) {
            HStack(spacing: 16) {
                VStack(alignment: .leading, spacing: 2) {
                    Text("Live waterfall").labelLettering()
                    Text("Made as you listen.").lettering(13, CascadeColors.inkDim)
                }
                // The switch carries the label.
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
                    .toggleStyle(.switch)
                    .labelsHidden()
                    .accessibilityHint("Made as you listen.")
                }
            }
            if sound.live {
                PercentSlider(name: "Height", percent: sound.height) {
                    store.dispatch(.setScene(height: $0, distance: sound.distance, rain: sound.rain))
                }
                PercentSlider(name: "Distance", percent: sound.distance) {
                    store.dispatch(.setScene(height: sound.height, distance: $0, rain: sound.rain))
                }
                PercentSlider(name: "Rain", percent: sound.rain) {
                    store.dispatch(.setScene(height: sound.height, distance: sound.distance, rain: $0))
                }
            }
        }
    }
}
