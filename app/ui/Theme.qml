import QtQuick
import QtQuick.Window
import "Logic.js" as Logic

// Fixed dark identity for the OpenDitando window (exact tokens from visual-aprovado.html).
// Colours do NOT follow the Omarchy shell theme (only BarWidget and Balloon do).
Item {
  id: root

  visible: false
  width: 0
  height: 0

  property bool animationsEnabled: true
  // Optional function(ms) -> ms from host shell (e.g. Style.duration).
  property var durationProvider: null
  // Optional function(key) -> translated string from host shell or test catalog.
  property var translator: null
  property string appVersion: "0.1.0"
  // Real pixels in one unit. The app gives the one of the window: on Wayland the screen rounds its own
  // up (1.25 becomes 2), and a line of half a pixel falls between two and is not drawn.
  property real pixelRatio: Screen.devicePixelRatio

  // Fixed dark mode only.
  readonly property bool isLight: false

  // Official Inter 4.1 static weights (400/500/600); Qt automatically falls back for CJK/Arabic/etc.
  FontLoader { id: interRegular; source: Qt.resolvedUrl("fonts/Inter-Regular.ttf") }
  FontLoader { id: interMedium; source: Qt.resolvedUrl("fonts/Inter-Medium.ttf") }
  FontLoader { id: interSemiBold; source: Qt.resolvedUrl("fonts/Inter-SemiBold.ttf") }

  readonly property string fontFamily: interRegular.status === FontLoader.Ready
    ? interRegular.name
    : (interMedium.status === FontLoader.Ready ? interMedium.name : "sans-serif")

  // Palette (visual-aprovado.html)
  readonly property color bg: "#0d0d0f"
  readonly property color sidebarBg: "#0d0d0f"
  readonly property color pageBg: Qt.rgba(1, 1, 1, 0.022)
  readonly property color pageBorder: Qt.rgba(1, 1, 1, 0.045)

  readonly property color l1: Qt.rgba(1, 1, 1, 0.036)
  readonly property color l2: Qt.rgba(1, 1, 1, 0.075)
  readonly property color l3: Qt.rgba(1, 1, 1, 0.115)
  readonly property color line: Qt.rgba(1, 1, 1, 0.065)
  readonly property color rimTop: Qt.rgba(1, 1, 1, 0.11)
  readonly property color rimSubtle: Qt.rgba(1, 1, 1, 0.06)

  // Aliases kept compatible with existing & vidro components
  readonly property color surface: l1
  readonly property color surfaceAlt: l2
  readonly property color surfaceHover: l3
  readonly property color border: line
  readonly property color borderStrong: l3

  readonly property color text: "#ededf0"
  readonly property color textMuted: "#94949c"
  readonly property color textFaint: "#63636b"

  // Terracotta accent: switches, year map, "Em Uso", download fill
  readonly property color accent: "#c6613f"
  readonly property color accentInk: "#e59a7f"
  readonly property color accentSoftBg: Qt.rgba(198 / 255, 97 / 255, 63 / 255, 0.16)
  readonly property color accentBorder: Qt.rgba(198 / 255, 97 / 255, 63 / 255, 0.40)
  readonly property color selectionBg: Qt.rgba(198 / 255, 97 / 255, 63 / 255, 0.38)

  // Main primary button (owner decision: warm brown gradient, not white)
  readonly property color mainTop: "#78422f"
  readonly property color mainBottom: "#673727"
  readonly property color mainHoverTop: "#874b36"
  readonly property color mainHoverBottom: "#743f2d"
  readonly property color mainText: "#fbeee8"
  readonly property color mainTopEdge: Qt.rgba(1, 1, 1, 0.18)
  readonly property color mainInnerEdge: Qt.rgba(1, 1, 1, 0.07)

  // Danger / destructive hover & confirm
  readonly property color urgent: "#f0857a"
  readonly property color dangerHover: "#f0857a"
  readonly property color dangerText: "#f39a90"
  readonly property color dangerBg: Qt.rgba(226 / 255, 84 / 255, 70 / 255, 0.16)
  readonly property color dangerBgHover: Qt.rgba(226 / 255, 84 / 255, 70 / 255, 0.24)
  readonly property color dangerBgSubtle: Qt.rgba(226 / 255, 84 / 255, 70 / 255, 0.14)
  readonly property color dangerBorder: Qt.rgba(226 / 255, 84 / 255, 70 / 255, 0.35)

  // Control surfaces, shadows & interactive highlights
  readonly property color focusRing: Qt.rgba(1, 1, 1, 0.40)
  readonly property color focusHalo: Qt.rgba(1, 1, 1, 0.045)
  readonly property color fieldBgFocus: Qt.rgba(1, 1, 1, 0.095)
  readonly property color fieldBgHover: Qt.rgba(1, 1, 1, 0.10)
  readonly property color fieldBorderFocus: Qt.rgba(1, 1, 1, 0.20)
  readonly property color chipBg: Qt.rgba(1, 1, 1, 0.055)
  readonly property color chipBgHover: Qt.rgba(1, 1, 1, 0.14)
  readonly property color keyCapBg: Qt.rgba(1, 1, 1, 0.10)
  readonly property color keyCapBgLarge: Qt.rgba(1, 1, 1, 0.12)
  readonly property color wellBg: Qt.rgba(0, 0, 0, 0.28)
  readonly property color wellBorder: Qt.rgba(1, 1, 1, 0.07)
  readonly property color segmentActiveBg: Qt.rgba(1, 1, 1, 0.15)
  readonly property color segmentTopEdge: Qt.rgba(1, 1, 1, 0.20)
  readonly property color selectHoverBg: Qt.rgba(1, 1, 1, 0.12)
  readonly property color mutedFill: Qt.rgba(1, 1, 1, 0.045)
  readonly property color shadowSoft: Qt.rgba(0, 0, 0, 0.25)
  readonly property color shadowMain: Qt.rgba(0, 0, 0, 0.40)
  readonly property color shadowThumb: Qt.rgba(0, 0, 0, 0.35)
  readonly property color backdropDim: Qt.rgba(0, 0, 0, 0.46)
  readonly property color thumbColor: "#ffffff"
  readonly property color hintBorder: Qt.rgba(1, 1, 1, 0.12)
  readonly property color heatmapEmpty: Qt.rgba(1, 1, 1, 0.05)
  readonly property color overlayControlBg: Qt.rgba(13 / 255, 13 / 255, 15 / 255, 0.55)
  readonly property color overlayControlHover: Qt.rgba(1, 1, 1, 0.20)
  readonly property color overlayCancelHover: Qt.rgba(226 / 255, 84 / 255, 70 / 255, 0.36)

  // Floating glass tints
  readonly property color floatTint: "#26262a"
  readonly property real floatAlpha: 0.66
  readonly property color tipTint: "#2c2c30"
  readonly property real tipAlpha: 0.70

  // Typography scale
  readonly property int fontCaption: 11
  readonly property int fontSmall: 12
  readonly property int fontBody: 13
  readonly property int fontSubtitle: 14
  readonly property int fontTitle: 15
  readonly property int fontHeading: 21
  readonly property int fontHero: 32

  // Shared control & row geometry
  readonly property int controlHeight: 34
  readonly property int controlHeightCompact: 30
  readonly property int iconButtonSize: 32
  readonly property int fieldHeight: 36
  readonly property int fieldActionHeight: 46
  readonly property int rowHeight: 58
  readonly property int rowHeightCompact: 50
  readonly property int rowPadX: 16
  readonly property int selectWidth: 210

  // Radii
  readonly property int radius: 16
  readonly property int radiusPanel: 12
  readonly property int radiusSmall: 12
  readonly property int radiusRow: 14
  readonly property int radiusCapsule: 17
  readonly property int radiusPopup: 18
  readonly property int radiusField: 23
  readonly property int radiusChip: 7
  readonly property int radiusChipLarge: 9
  readonly property int radiusTip: 14
  readonly property int radiusSegment: 14
  readonly property int radiusSelectItem: 13

  // Motion curves
  readonly property var easeOut: [0.22, 1.0, 0.36, 1.0, 1.0, 1.0]

  function space(px) { return Math.max(1, Math.round(px)) }

  function duration(ms) {
    if (!animationsEnabled || ms <= 0) return 0
    return durationProvider ? durationProvider(ms) : ms
  }

  // Spring curve from visual-aprovado.html: mola(t) = 1 - exp(-6.2*t) * cos(7.2*t)
  function mola(t) {
    if (t <= 0) return 0
    if (t >= 1) return 1
    return 1.0 - Math.exp(-6.2 * t) * Math.cos(7.2 * t)
  }

  function t(key) {
    return translator ? translator(key) : key
  }

  function formatNumber(value, decimals) {
    return Logic.formatNumber(value, decimals, t("number.group"), t("number.decimal"))
  }
}
