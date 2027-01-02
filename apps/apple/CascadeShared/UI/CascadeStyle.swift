import SwiftUI

/// Text in the web app's sizes, which still follows the system's text size.
private struct Lettering: ViewModifier {
    @ScaledMetric private var size: CGFloat
    let weight: Font.Weight
    /// Space between letters, as a share of the size.
    let spread: CGFloat
    let color: Color

    init(size: CGFloat, weight: Font.Weight, spread: CGFloat, color: Color) {
        _size = ScaledMetric(wrappedValue: size, relativeTo: .body)
        self.weight = weight
        self.spread = spread
        self.color = color
    }

    func body(content: Content) -> some View {
        content
            .font(.system(size: size, weight: weight))
            .tracking(size * spread)
            .foregroundStyle(color)
    }
}

extension View {
    func lettering(
        _ size: CGFloat,
        _ color: Color = CascadeColors.ink,
        weight: Font.Weight = .regular,
        spread: CGFloat = 0
    ) -> some View {
        modifier(Lettering(size: size, weight: weight, spread: spread, color: color))
    }

    /// The tiny capitals above a group of buttons.
    func headingLettering() -> some View {
        textCase(.uppercase)
            .lettering(10, CascadeColors.inkFaint, weight: .semibold, spread: 0.22)
            .accessibilityAddTraits(.isHeader)
    }

    /// The capitals beside a slider or switch.
    func labelLettering() -> some View {
        textCase(.uppercase).lettering(12, CascadeColors.inkDim, spread: 0.16)
    }

    /// A faintly lit panel.
    func card(padding: CGFloat = 18) -> some View {
        self.padding(padding)
            .background(CascadeColors.paper, in: .rect(cornerRadius: 14))
            .overlay(RoundedRectangle(cornerRadius: 14).strokeBorder(CascadeColors.paperStrong))
    }
}

/// A pill button: `solid` and `ghost` start things, `primary` is the one that
/// finishes a form.
struct ChipStyle: ButtonStyle {
    enum Kind { case solid, ghost, primary }
    var kind: Kind = .solid
    var isActive = false

    func makeBody(configuration: Configuration) -> some View {
        Chip(style: self, configuration: configuration)
    }

    private struct Chip: View {
        let style: ChipStyle
        let configuration: Configuration
        @Environment(\.isEnabled) private var isEnabled
        @State private var isHovered = false

        var body: some View {
            configuration.label
                .lettering(13, ink, weight: style.kind == .primary ? .semibold : .regular, spread: 0.06)
                .lineLimit(1)
                .padding(.horizontal, 16)
                .padding(.vertical, 9)
                .background(fill, in: .capsule)
                .overlay(Capsule().strokeBorder(rim))
                .contentShape(.capsule)
                .opacity(!isEnabled ? 0.5 : configuration.isPressed ? 0.7 : 1)
                .onHover { isHovered = $0 }
        }

        private var ink: Color {
            switch style.kind {
            case .solid: CascadeColors.ink
            case .ghost: style.isActive ? CascadeColors.accent : CascadeColors.inkDim
            case .primary: CascadeColors.onAccent
            }
        }

        private var fill: Color {
            switch style.kind {
            case .primary: CascadeColors.accent
            case .solid: isHovered ? CascadeColors.paperStrong : CascadeColors.paper
            case .ghost: isHovered ? CascadeColors.paper : .clear
            }
        }

        private var rim: Color {
            guard style.kind == .ghost else { return .clear }
            return style.isActive ? CascadeColors.accent : CascadeColors.paperStrong
        }
    }
}

extension ButtonStyle where Self == ChipStyle {
    static var chip: ChipStyle { ChipStyle() }
    static var ghostChip: ChipStyle { ChipStyle(kind: .ghost) }
    static var primaryChip: ChipStyle { ChipStyle(kind: .primary) }
    static func ghostChip(active: Bool) -> ChipStyle { ChipStyle(kind: .ghost, isActive: active) }
}

/// A named 0–100 slider with its value at the end of the line.
struct PercentSlider<Leading: View>: View {
    let name: String
    let percent: Int
    var readout: String?
    let onChange: (Int) -> Void
    @ViewBuilder var leading: Leading

    var body: some View {
        VStack(alignment: .leading, spacing: 6) {
            HStack(spacing: 8) {
                leading
                // The slider carries the name and value.
                Text(name).labelLettering().accessibilityHidden(true)
                Spacer()
                Text(readout ?? "\(percent)%")
                    .monospacedDigit()
                    .lettering(14, spread: 0.05)
                    .accessibilityHidden(true)
            }
            // No `step`: on the Mac it draws a row of dots.
            Slider(
                value: Binding(
                    get: { Double(percent) },
                    set: { new in
                        let whole = Int(new.rounded())
                        if whole != percent { onChange(whole) }
                    }
                ),
                in: 0 ... 100
            )
            .tint(CascadeColors.accent)
            .accessibilityLabel(name)
            .accessibilityValue(readout ?? "\(percent)%")
        }
    }
}

extension PercentSlider where Leading == EmptyView {
    init(name: String, percent: Int, onChange: @escaping (Int) -> Void) {
        self.init(name: name, percent: percent, onChange: onChange) { EmptyView() }
    }
}

/// A text field in a dark well.
struct WellFieldStyle: TextFieldStyle {
    func _body(configuration: TextField<Self._Label>) -> some View {
        configuration
            .textFieldStyle(.plain)
            .lettering(14)
            .padding(.horizontal, 12)
            .padding(.vertical, 9)
            .background(CascadeColors.bgDeep, in: .rect(cornerRadius: 9))
            .overlay(RoundedRectangle(cornerRadius: 9).strokeBorder(CascadeColors.paperStrong))
    }
}

/// Three soft glows over near-black, brighter while the water runs.
struct CascadeBackdrop: View {
    let isPlaying: Bool
    /// How far along the timer is, 0–1. Turns the deepest glow towards green.
    let progress: Float

    var body: some View {
        ZStack {
            LinearGradient(colors: [CascadeColors.bg, CascadeColors.bgDeep], startPoint: .top, endPoint: .bottom)
            EllipticalGradient(
                colors: [CascadeColors.accent.opacity(0.08), .clear],
                center: .top, startRadiusFraction: 0, endRadiusFraction: 0.6
            )
            GeometryReader { space in
                ZStack {
                    glow(tint, x: -0.2, y: -0.1, in: space.size)
                    glow(CascadeColors.accent.opacity(0.35), x: 0.2, y: 0.1, in: space.size)
                    glow(Color(red: 0.71, green: 0.92, blue: 0.97).opacity(0.18), x: 0, y: 0.3, in: space.size)
                }
                .frame(width: space.size.width, height: space.size.height)
            }
            .opacity(isPlaying ? 1 : 0.55)
            .animation(.easeInOut(duration: 0.8), value: isPlaying)
        }
        .ignoresSafeArea()
        .accessibilityHidden(true)
    }

    private var tint: Color {
        Color(
            hue: (200 - 40 * Double(min(max(progress, 0), 1))) / 360,
            saturation: 0.82,
            brightness: isPlaying ? 0.37 : 0.24
        )
    }

    /// One glow, half as big again as the window and moved by a share of that.
    private func glow(_ color: Color, x: CGFloat, y: CGFloat, in size: CGSize) -> some View {
        let (w, h) = (size.width * 1.5, size.height * 1.5)
        return EllipticalGradient(colors: [color, .clear], startRadiusFraction: 0, endRadiusFraction: 0.35)
            .frame(width: w, height: h)
            .offset(x: x * w, y: y * h)
            .opacity(0.55)
    }
}
