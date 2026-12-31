import QtQuick

// UiHighlight ("a gota"): stretching pill highlight matching visual-aprovado.html.
Rectangle {
  id: root

  required property var theme
  property string axis: "y"
  property real crossPos: 0
  property real crossSize: 100
  property real cornerRadius: theme.radiusSmall
  property real minPos: -1e9
  property real maxEnd: 1e9
  property color fillColor: theme.l2
  property color topEdgeColor: theme.rimTop
  property color rimColor: theme.rimSubtle

  property real fromPos: 0
  property real fromSize: 36
  property real toPos: 0
  property real toSize: 36
  property real progress: 1.0
  property bool initialized: false
  readonly property bool animating: slideAnim.running

  readonly property bool forward: toPos >= fromPos
  readonly property real leadT: Math.min(1.0, theme.mola(Math.min(1.0, progress * 1.35)))
  readonly property real lagT: theme.mola(Math.max(0.0, progress * 1.12 - 0.10))
  readonly property real rawStart: fromPos + (toPos - fromPos) * (forward ? lagT : leadT)
  readonly property real rawEnd: (fromPos + fromSize) + ((toPos + toSize) - (fromPos + fromSize)) * (forward ? leadT : lagT)
  readonly property real curStart: Math.max(minPos, rawStart)
  readonly property real curEnd: Math.min(maxEnd, rawEnd)
  readonly property real curSize: Math.max(8, curEnd - curStart)

  x: axis === "x" ? curStart : crossPos
  y: axis === "y" ? curStart : crossPos
  width: axis === "x" ? curSize : crossSize
  height: axis === "y" ? curSize : crossSize

  radius: cornerRadius
  color: fillColor

  ShaderEffect {
    anchors.fill: parent
    readonly property vector2d itemSize: Qt.vector2d(width, height)
    readonly property vector4d bgColor: Qt.vector4d(0.0, 0.0, 0.0, 0.0)
    readonly property vector4d fillColor: Qt.vector4d(0.0, 0.0, 0.0, 0.0)
    readonly property vector4d rimParams: Qt.vector4d(0.0, root.topEdgeColor.a * 1.25, root.rimColor.a, root.cornerRadius)
    fragmentShader: Qt.resolvedUrl("shaders/capsule_fill.frag.qsb")
  }

  NumberAnimation {
    id: slideAnim
    target: root
    property: "progress"
    from: 0.0
    to: 1.0
    duration: root.theme.duration(480)
    easing.type: Easing.Linear
  }

  function moveTo(pos, size, instant) {
    var dur = theme.duration(480)
    if (!initialized || instant || dur <= 0) {
      slideAnim.stop()
      fromPos = pos
      fromSize = size
      toPos = pos
      toSize = size
      progress = 1.0
      initialized = true
      return
    }
    var startNow = curStart
    var sizeNow = curSize
    slideAnim.stop()
    fromPos = startNow
    fromSize = sizeNow
    toPos = pos
    toSize = size
    progress = 0.0
    slideAnim.start()
  }
}
