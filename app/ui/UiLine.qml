import QtQuick
import QtQuick.Window

// Exact 1-physical-pixel divider aligned to the physical pixel grid (1, 1.25, 1.6, 2x).
Item {
  id: root

  required property var theme
  property color color: theme.line
  property bool vertical: false

  readonly property real dpr: theme.pixelRatio
  readonly property real px: 1.0 / dpr
  property real snapOffset: 0

  implicitWidth: vertical ? px : 0
  implicitHeight: vertical ? 0 : px
  height: vertical ? (parent ? parent.height : 0) : px

  function syncSnap() {
    if (!visible || !Window.window || dpr <= 0) return
    var p = mapToItem(null, 0, 0)
    var pos = vertical ? p.x : p.y
    snapOffset = Math.round(pos * dpr) / dpr - pos
  }

  Timer {
    id: snapTimer
    interval: 0
    repeat: false
    onTriggered: root.syncSnap()
  }

  Component.onCompleted: snapTimer.restart()
  onVisibleChanged: if (visible) snapTimer.restart()
  onXChanged: if (vertical) snapTimer.restart()
  onYChanged: if (!vertical) snapTimer.restart()
  onDprChanged: snapTimer.restart()

  Connections {
    target: root.parent
    ignoreUnknownSignals: true
    function onYChanged() { if (!root.vertical) snapTimer.restart() }
    function onXChanged() { if (root.vertical) snapTimer.restart() }
  }

  Connections {
    target: root.parent ? root.parent.parent : null
    ignoreUnknownSignals: true
    function onYChanged() { if (!root.vertical) snapTimer.restart() }
  }

  Connections {
    target: root.Window.window
    ignoreUnknownSignals: true
    function onHeightChanged() { if (!root.vertical) snapTimer.restart() }
    function onWidthChanged() { if (root.vertical) snapTimer.restart() }
  }

  Rectangle {
    x: root.vertical ? root.snapOffset : 0
    y: root.vertical ? 0 : root.snapOffset
    width: root.vertical ? root.px : parent.width
    height: root.vertical ? parent.height : root.px
    color: root.color
    antialiasing: false
  }
}
