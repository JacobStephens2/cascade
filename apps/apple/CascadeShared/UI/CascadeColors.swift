import SwiftUI

/// The web app's colours (`:root` in apps/web/src/styles.css), so every Cascade
/// looks like the same product. Android and Windows keep the same list.
enum CascadeColors {
    static let bg = rgb(0x050B10)
    static let bgDeep = rgb(0x02060A)
    static let ink = rgb(0xE6F1F6)
    static let inkDim = rgb(0x8AA3B0)
    static let inkFaint = rgb(0x4F6B78)
    static let accent = rgb(0x6EC9E2)
    static let accentGlow = accent.opacity(0.45)
    static let accentSoft = accent.opacity(0.12)
    /// Text on a filled accent button.
    static let onAccent = rgb(0x03161E)
    static let paper = Color.white.opacity(0.04)
    static let paperStrong = Color.white.opacity(0.07)
    static let danger = rgb(0xFF8A72)

    private static func rgb(_ hex: UInt32) -> Color {
        Color(
            red: Double(hex >> 16 & 0xFF) / 255,
            green: Double(hex >> 8 & 0xFF) / 255,
            blue: Double(hex & 0xFF) / 255
        )
    }
}
