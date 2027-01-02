import SwiftUI

/// The whole player, for the Mac window and the iPhone and iPad alike. Same
/// order and look as the web app.
struct PlayerView: View {
    @Environment(AppStore.self) private var store

    var body: some View {
        let snapshot = store.snapshot
        ScrollView {
            VStack(spacing: 32) {
                Header(subtitle: snapshot.subtitle)
                TimerReadout(timer: snapshot.timer)
                PlayButton(isPlaying: snapshot.isPlaying, label: snapshot.primaryButtonLabel) {
                    store.dispatch(.togglePlayback)
                }
                VolumeSlider(percent: snapshot.volumePercent, isMuted: snapshot.isMuted)
                SoundControlsView()
                TimerControls()
                if let message = snapshot.errorMessage ?? store.lastError {
                    ErrorNote(message: message)
                }
                ListeningCard(listening: snapshot.listening)
                AccountControlsView()
                Footer(isLive: snapshot.sound.live)
            }
            .frame(maxWidth: 480)
            .padding(.horizontal, 24)
            .padding(.vertical, 24)
            .frame(maxWidth: .infinity)
        }
        .scrollIndicators(.hidden)
        // Off the edge by a hair, it no longer scrolls under the clock on a
        // phone or the window buttons on a Mac.
        .padding(.top, 1)
        .background { CascadeBackdrop(isPlaying: snapshot.isPlaying, progress: snapshot.timer.progress) }
        .tint(CascadeColors.accent)
        // Dark only, like the web app.
        .preferredColorScheme(.dark)
    }
}

private struct Header: View {
    let subtitle: String

    var body: some View {
        HStack(alignment: .firstTextBaseline, spacing: 12) {
            BrandMark()
            Text(subtitle).lettering(13, CascadeColors.inkDim, spread: 0.04)
            Spacer(minLength: 0)
        }
    }
}

struct BrandMark: View {
    var body: some View {
        Text("Cascade")
            .textCase(.uppercase)
            .lettering(18, CascadeColors.accent, weight: .semibold, spread: 0.18)
            .shadow(color: CascadeColors.accentGlow, radius: 12)
            .accessibilityAddTraits(.isHeader)
    }
}

private struct TimerReadout: View {
    let timer: TimerSnapshot

    var body: some View {
        VStack(spacing: 8) {
            if let kind {
                Text(kind)
                    .textCase(.uppercase)
                    .lettering(11, CascadeColors.accent, spread: 0.22)
            }
            switch timer.kind {
            case .off:
                Text("No timer running")
                    .textCase(.uppercase)
                    .lettering(12, CascadeColors.inkFaint, spread: 0.18)
            case .justCompleted:
                Text(timer.remainingLabel).lettering(22, CascadeColors.accent, weight: .light, spread: 0.1)
            case .pomodoro, .sleep, .stopwatch:
                Text(timer.remainingLabel)
                    .monospacedDigit()
                    .lettering(52, weight: .light, spread: 0.04)
                    .lineLimit(1)
                    .minimumScaleFactor(0.5)
            }
            if timer.kind == .pomodoro || timer.kind == .sleep {
                TimerBar(progress: timer.progress)
            }
        }
        .frame(maxWidth: .infinity, minHeight: 76, alignment: .top)
    }

    private var kind: String? {
        switch timer.kind {
        case .pomodoro: "Focus session"
        case .sleep: "Sleep timer"
        case .stopwatch: "Stopwatch"
        case .off, .justCompleted: nil
        }
    }
}

private struct TimerBar: View {
    let progress: Float

    var body: some View {
        Capsule()
            .fill(CascadeColors.paperStrong)
            .overlay(alignment: .leading) {
                GeometryReader { space in
                    Capsule()
                        .fill(CascadeColors.accent)
                        .frame(width: space.size.width * CGFloat(min(max(progress, 0), 1)))
                }
            }
            .frame(maxWidth: 240, maxHeight: 2)
            .padding(.top, 4)
            .accessibilityElement()
            .accessibilityLabel("Timer progress")
            .accessibilityValue("\(Int((progress * 100).rounded()))%")
    }
}

/// A dark disc in a thin ring, lit up while the water runs. The dashed ring
/// stands still: turning it would cost battery all night.
private struct PlayButton: View {
    let isPlaying: Bool
    let label: String
    let action: () -> Void

    var body: some View {
        Button(action: action) {
            ZStack {
                Circle()
                    .strokeBorder(
                        CascadeColors.accent.opacity(isPlaying ? 0.28 : 0.12),
                        style: StrokeStyle(lineWidth: 1, dash: [3, 3])
                    )
                    .padding(-14)
                Circle()
                    .fill(RadialGradient(
                        colors: [.white.opacity(0.08), .clear],
                        center: UnitPoint(x: 0.5, y: 0.35), startRadius: 0, endRadius: 100
                    ))
                Circle()
                    .strokeBorder(CascadeColors.accent.opacity(isPlaying ? 1 : 0.35))
                    .shadow(color: isPlaying ? CascadeColors.accentGlow : .clear, radius: 20)
                Image(systemName: isPlaying ? "pause.fill" : "play.fill")
                    .font(.system(size: 42))
                    .foregroundStyle(CascadeColors.ink)
                    .shadow(color: CascadeColors.accent.opacity(0.5), radius: 9)
                    // A triangle looks centred a little to the right.
                    .offset(x: isPlaying ? 0 : 3)
            }
            .frame(width: 180, height: 180)
            .contentShape(.circle)
            .animation(.easeInOut(duration: 0.4), value: isPlaying)
        }
        .buttonStyle(.plain)
        .padding(14)
        .accessibilityLabel(label)
        #if os(macOS)
        .help("\(label) (P or space)")
        #endif
    }
}

private struct VolumeSlider: View {
    @Environment(AppStore.self) private var store
    let percent: Int
    let isMuted: Bool

    var body: some View {
        PercentSlider(
            name: "Volume",
            percent: percent,
            readout: isMuted ? "Muted" : nil,
            onChange: { store.dispatch(.setVolume(percent: $0)) }
        ) {
            Button { store.dispatch(.toggleMute) } label: {
                Image(systemName: isMuted ? "speaker.slash.fill" : "speaker.wave.2.fill")
                    .font(.system(size: 12))
                    .foregroundStyle(isMuted ? CascadeColors.accent : CascadeColors.inkDim)
                    .frame(width: 30, height: 30)
                    .background(isMuted ? CascadeColors.accentSoft : .clear, in: .circle)
                    .overlay(Circle().strokeBorder(isMuted ? CascadeColors.accent : CascadeColors.paperStrong))
                    .contentShape(.circle)
            }
            .buttonStyle(.plain)
            .accessibilityLabel(isMuted ? "Unmute" : "Mute")
        }
    }
}

private struct ErrorNote: View {
    let message: String

    var body: some View {
        Text(message)
            .lettering(14, CascadeColors.danger)
            .multilineTextAlignment(.center)
            .frame(maxWidth: .infinity)
            .padding(.horizontal, 16)
            .padding(.vertical, 12)
            .background(CascadeColors.danger.opacity(0.1), in: .rect(cornerRadius: 14))
            .overlay(RoundedRectangle(cornerRadius: 14).strokeBorder(CascadeColors.danger.opacity(0.4)))
    }
}

private struct ListeningCard: View {
    @Environment(AppStore.self) private var store
    let listening: ListeningSnapshot

    var body: some View {
        VStack(spacing: 12) {
            VStack(spacing: 2) {
                Text(listening.totalLabel)
                    .monospacedDigit()
                    .lettering(
                        26,
                        listening.trackingEnabled ? CascadeColors.ink : CascadeColors.inkFaint,
                        weight: .light, spread: 0.02
                    )
                Text(listening.trackingEnabled ? "Lifetime listening" : "Tracking paused")
                    .textCase(.uppercase)
                    .lettering(11, CascadeColors.inkFaint, spread: 0.18)
            }
            HStack(spacing: 10) {
                Toggle(
                    "Track my listening time",
                    isOn: Binding(
                        get: { listening.trackingEnabled },
                        set: { store.dispatch(.setListeningTracking(enabled: $0)) }
                    )
                )
                .toggleStyle(.switch)
                .labelsHidden()
                .controlSize(.small)
                Text("Track my listening time")
                    .lettering(13, CascadeColors.inkDim)
                    // The switch carries the label.
                    .accessibilityHidden(true)
            }
        }
        .frame(maxWidth: 284)
        .card()
    }
}

private struct Footer: View {
    let isLive: Bool

    var body: some View {
        HStack(spacing: 14) {
            Text("Cascade · \(isLive ? "live" : "looped")")
            Link("Architecture", destination: URL(string: "https://cascade.stephens.page/architecture/")!)
        }
        .textCase(.uppercase)
        .lettering(11, CascadeColors.inkFaint, spread: 0.18)
    }
}
