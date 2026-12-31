import QtQuick

// The voice as it comes in: dots in silence, bars with speech. It starts empty; each moment enters
// on the right and moves to the left, fading in and out at the ends.
Item {
  id: root

  property color color: "white"
  property real level: 0
  property bool running: false

  readonly property int barWidth: 2
  readonly property int barStep: 6
  readonly property real barSeconds: 0.08
  readonly property int fade: 24

  property var levels: []
  property real passed: 0

  function clear() {
    levels = []
    passed = 0
  }

  clip: true

  FrameAnimation {
    running: root.running
    onTriggered: {
      var passed = root.passed + Math.min(frameTime, 1) / root.barSeconds
      var entering = Math.floor(passed)
      if (entering > 0) {
        var next = root.levels.slice(0, bars.count)
        for (var i = 0; i < Math.min(entering, bars.count); i++) next.unshift(root.level)
        root.levels = next.slice(0, bars.count)
      }
      root.passed = passed - entering
    }
  }

  Repeater {
    id: bars
    model: Math.max(0, Math.ceil(root.width / root.barStep) + 1)

    Rectangle {
      required property int index
      visible: index < root.levels.length
      x: root.width - (index + root.passed) * root.barStep
      width: root.barWidth
      height: root.barWidth + (root.levels[index] || 0) * (root.height - root.barWidth)
      anchors.verticalCenter: parent.verticalCenter
      radius: width / 2
      color: root.color
      opacity: Math.max(0, Math.min(1, x / root.fade, (root.width - x) / root.fade))
    }
  }
}
