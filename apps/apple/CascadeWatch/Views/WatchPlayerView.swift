import SwiftUI
import WatchKit

/// Primary screen: status text on top, oversized play/pause in the middle,
/// Digital Crown for volume. The watch hardware's strongest affordances are
/// the tap target and the crown; everything else is glanceable polish.
struct WatchPlayerView: View {
    @Environment(WatchConnectivityClient.self) private var conn
    @State private var crownVolume: Double = 60
    @State private var didSyncFromSnapshot = false

    var body: some View {
        VStack(spacing: 6) {
            Text(conn.snapshot.statusLine)
                .font(.caption.monospacedDigit())
                .lineLimit(1)
                .minimumScaleFactor(0.6)
                .foregroundStyle(CascadeColors.inkDim)

            Button(action: togglePlayback) {
                Image(systemName: conn.snapshot.isPlaying ? "pause.fill" : "play.fill")
                    .resizable()
                    .scaledToFit()
                    .frame(width: 34, height: 34)
                    .foregroundStyle(CascadeColors.ink)
                    .shadow(color: CascadeColors.accent.opacity(0.5), radius: 6)
                    .offset(x: conn.snapshot.isPlaying ? 0 : 2)
                    .frame(width: 92, height: 92)
                    .background(CascadeColors.accent.opacity(conn.snapshot.isPlaying ? 0.16 : 0.06), in: .circle)
                    .overlay(
                        Circle()
                            .strokeBorder(CascadeColors.accent.opacity(conn.snapshot.isPlaying ? 1 : 0.35), lineWidth: 1.5)
                            .shadow(color: conn.snapshot.isPlaying ? CascadeColors.accentGlow : .clear, radius: 8)
                    )
                    .contentShape(.circle)
            }
            .buttonStyle(.plain)
            .accessibilityLabel(conn.snapshot.isPlaying ? "Pause" : "Play")

            HStack(spacing: 4) {
                Button {
                    WatchHaptics.tap()
                    conn.send(.toggleMute)
                } label: {
                    Image(systemName: conn.snapshot.isMuted ? "speaker.slash.fill" : "speaker.fill")
                        .font(.caption2)
                }
                .buttonStyle(.plain)
                .foregroundStyle(conn.snapshot.isMuted ? CascadeColors.accent : CascadeColors.inkDim)
                .accessibilityLabel(conn.snapshot.isMuted ? "Unmute" : "Mute")
                ProgressView(value: Double(conn.snapshot.volumePercent), total: 100)
                    .tint(CascadeColors.accent)
                Text(conn.snapshot.isMuted ? "Muted" : "\(conn.snapshot.volumePercent)%")
                    .font(.caption2.monospacedDigit())
                    .foregroundStyle(CascadeColors.inkDim)
            }
        }
        .padding(.horizontal, 4)
        .focusable()
        .digitalCrownRotation(
            $crownVolume,
            from: 0,
            through: 100,
            by: 1,
            sensitivity: .medium,
            isContinuous: false,
            isHapticFeedbackEnabled: true
        )
        .onChange(of: crownVolume) { _, new in
            // Avoid echoing back the value the iPhone just told us about.
            let intValue = Int(new.rounded())
            guard intValue != conn.snapshot.volumePercent else { return }
            conn.send(.setVolume(percent: intValue))
        }
        .onChange(of: conn.snapshot.volumePercent) { _, new in
            // Reflect remote changes (user adjusted volume on the phone).
            crownVolume = Double(new)
        }
        .onAppear {
            if !didSyncFromSnapshot {
                crownVolume = Double(conn.snapshot.volumePercent)
                didSyncFromSnapshot = true
            }
        }
    }

    private func togglePlayback() {
        WatchHaptics.tap()
        conn.send(.togglePlayback)
    }
}
