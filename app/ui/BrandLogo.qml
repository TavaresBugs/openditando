import QtQuick
import QtQuick.Shapes

// The OpenDitando mark: the balloon, the microphone, and the voice in its corner. The one drawing for
// the bar, its panel, the balloon and the app (plugin/Logo.qml is a link to this file).
// Drawn on a fixed 130 x 130 grid and only scaled, so nothing here can change its own size.
Item {
  id: root

  property real size: 24
  property color color: "#ededf0"
  property color micColor: color
  property color waveColor: "#c85c37"
  property real weight: 5.6
  // For the bar: a heavier line, and three bars, since five become a blur.
  property bool small: false
  // The last loudnesses heard (0 to 1), newest first: they leave the middle bar for the sides.
  // Empty, the bars stand as in the logo.
  property var voice: []
  // Milliseconds of each change of color and height.
  property int motion: 0

  width: size
  height: size

  Behavior on color { ColorAnimation { duration: root.motion } }
  Behavior on micColor { ColorAnimation { duration: root.motion } }
  Behavior on waveColor { ColorAnimation { duration: root.motion } }

  Item {
    width: 130
    height: 130
    scale: root.size / 130
    transformOrigin: Item.TopLeft

    Shape {
      anchors.fill: parent
      preferredRendererType: Shape.CurveRenderer

      ShapePath {
        strokeColor: root.color
        strokeWidth: root.weight
        fillColor: "transparent"
        capStyle: ShapePath.RoundCap
        joinStyle: ShapePath.RoundJoin
        PathSvg { path: "M73 18H36C21 18 14 26 14 41V78C14 88 17 94 22 98L16 113L39 102H82C97 102 104 94 104 79V49" }
      }
      ShapePath {
        strokeColor: root.micColor
        strokeWidth: root.weight
        fillColor: "transparent"
        capStyle: ShapePath.RoundCap
        PathSvg { path: "M41.5 56V58A17.5 17.5 0 0 0 76.5 58V56M59 75.5V86M49 86H69" }
      }
    }

    Rectangle {
      x: 49; y: 32
      width: 20; height: 36
      radius: 10
      color: root.micColor
      antialiasing: true
    }

    Repeater {
      id: bars
      model: root.small ? [16, 35, 16] : [7, 21, 35, 21, 7]

      Rectangle {
        required property int index
        required property int modelData
        readonly property real loud: root.voice.length ? root.voice[Math.abs(index - (bars.count - 1) / 2)] || 0 : -1

        width: root.small ? 8 : root.weight - 1
        height: loud < 0 ? modelData : Math.max(width, modelData * (0.3 + 0.7 * loud))
        x: 100.6 + (index - (bars.count - 1) / 2) * (root.small ? 14.4 : 8.8) - width / 2
        y: 25.5 - height / 2
        radius: width / 2
        color: root.waveColor
        antialiasing: true
        Behavior on height { NumberAnimation { duration: root.motion; easing.type: Easing.OutCubic } }
      }
    }
  }
}
