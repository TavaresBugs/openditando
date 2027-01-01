import QtQuick
import QtQuick.Shapes
import Quickshell
import Quickshell.Wayland
import qs.Commons

// A small ball with the mark slides out of an edge of the screen in use and opens into the balloon: the
// ball becomes the stop button. It closes into the ball to leave. It never takes the keyboard: the text goes to the window the person was already in.
PanelWindow {
  id: root

  required property var service
  required property var strings

  readonly property bool shown: service.phase !== "idle" || service.error !== ""
  // Asked of the service, not of the text on screen: the broom changes that text, and would go round.
  readonly property bool hasText: (service.phase !== "idle" || service.error === "") && (service.phrases.length > 0 || service.interim !== "")
  readonly property int padding: Style.space(7)
  // Black in every theme, so what is on it does not follow the theme either.
  readonly property color paper: "#010409"
  readonly property color ink: "#ededed"

  // The warning on show, kept while it slides away.
  property string warning: ""
  // Set as it comes out, so it goes back where it came from.
  property bool fromTop: false

  // Stays while it slides away.
  visible: shown || card.out < 1
  color: "transparent"
  anchors.top: fromTop
  anchors.bottom: !fromTop
  implicitWidth: Style.space(400)
  implicitHeight: Style.space(200)
  exclusionMode: ExclusionMode.Ignore
  WlrLayershell.namespace: "ditando"
  WlrLayershell.layer: WlrLayer.Overlay
  WlrLayershell.keyboardFocus: WlrKeyboardFocus.None
  mask: Region { item: card }

  onShownChanged: {
    if (!shown) {
      firstFrame.stop()
      entering.stop()
      leaving.start()
      return
    }
    leaving.stop()
    fromTop = service.edge === "top"
    warning = service.error
    wave.clear()
    // A warning has no button for the ball to become: it comes in open.
    if (warning !== "") card.open = 1
    if (card.out < 1) entering.start()
    else firstFrame.start()
  }
  // The window takes a moment to be there, and the way in would be half gone by then. The timer is for
  // a window that never says so.
  Timer { id: firstFrame; interval: 150; onTriggered: entering.start() }
  Connections {
    target: card.Window.window
    enabled: firstFrame.running
    function onFrameSwapped() {
      firstFrame.stop()
      entering.start()
    }
  }
  Connections {
    target: root.service
    function onErrorChanged() { if (root.service.error !== "" || root.service.phase !== "idle") root.warning = root.service.error }
  }

  SequentialAnimation {
    id: entering
    NumberAnimation { target: card; property: "out"; to: 0; duration: Style.duration(240); easing.type: Easing.Bezier; easing.bezierCurve: Style.easeOut }
    NumberAnimation { target: card; property: "open"; to: 1; duration: Style.duration(280); easing.type: Easing.Bezier; easing.bezierCurve: Style.easeOut }
  }
  SequentialAnimation {
    id: leaving
    NumberAnimation { target: card; property: "open"; to: root.warning !== "" ? 1 : 0; duration: Style.duration(root.warning !== "" ? 0 : 150); easing.type: Easing.OutCubic }
    NumberAnimation { target: card; property: "out"; to: 1; duration: Style.duration(150); easing.type: Easing.OutCubic }
    ScriptAction { script: card.open = 0 }
  }

  Rectangle {
    id: card

    // 0 in its place, 1 past the edge.
    property real out: 1
    // 0 only the ball, 1 the whole balloon.
    property real open: 0
    readonly property int rest: Style.space(48)
    property real fullWidth: root.warning !== "" ? message.implicitWidth + Style.space(36)
      : root.hasText ? Style.space(360) : Style.space(196)
    property real sheetHeight: root.hasText ? sheet.height + Style.space(10) : 0

    anchors.horizontalCenter: parent.horizontalCenter
    y: root.fromTop ? rest - out * (rest + height) : parent.height - height - rest + out * (rest + height)
    width: controls.height + (fullWidth - controls.height) * open
    height: controls.height + sheetHeight * open
    radius: Style.space(20)
    color: root.paper
    border.width: 1
    border.color: Util.alpha(root.ink, 0.16)

    Behavior on fullWidth { enabled: root.shown && card.open > 0; NumberAnimation { duration: Style.duration(220); easing.type: Easing.Bezier; easing.bezierCurve: Style.easeOut } }
    Behavior on sheetHeight { enabled: root.shown && card.open > 0; NumberAnimation { duration: Style.duration(220); easing.type: Easing.Bezier; easing.bezierCurve: Style.easeOut } }

    // The end of what was said: older lines leave through the top. The wave keeps to the edge and
    // the words grow away from it.
    Item {
      id: sheet
      anchors { left: parent.left; right: parent.right; leftMargin: Style.space(16); rightMargin: Style.space(16) }
      y: root.fromTop ? controls.height - Style.space(2) : Style.space(12)
      height: Math.min(words.implicitHeight, line.height * 3)
      visible: root.hasText
      // Only once there is room for the words above the buttons.
      opacity: Math.max(0, 2 * Math.min(1, card.sheetHeight / (line.height + Style.space(10))) * card.open - 1)
      clip: true

      FontMetrics { id: line; font: words.font }

      Text {
        id: words
        anchors.bottom: parent.bottom
        // The width it ends with, so the lines do not break again while the balloon grows.
        width: Style.space(360) - Style.space(32)
        wrapMode: Text.Wrap
        textFormat: Text.StyledText
        text: root.service.phase === "idle" && root.service.error !== "" ? "" : root.service.spokenMarkup(Util.alpha(root.ink, 0.55), eraseArea.leaving)
        color: root.ink
        font.family: Style.font.family
        font.pixelSize: Style.font.subtitle
      }
    }

    Item {
      id: controls
      anchors { left: parent.left; right: parent.right }
      y: root.fromTop ? 0 : parent.height - height
      height: Style.space(40)

      Text {
        id: message
        anchors.centerIn: parent
        visible: root.warning !== ""
        textFormat: Text.PlainText
        text: root.warning !== "" ? (root.service && root.service.t ? root.service.t("error." + root.warning) : root.strings.t("error." + root.warning)) : ""
        color: root.ink
        font.family: Style.font.family
        font.pixelSize: Style.font.body
      }

      Item {
        id: discard
        anchors { left: parent.left; leftMargin: root.padding; verticalCenter: parent.verticalCenter }
        width: Style.space(26)
        height: width
        visible: root.warning === ""
        // It comes out from behind the ball.
        opacity: Math.max(0, card.open * 2 - 1)

        Repeater {
          model: [45, -45]
          Rectangle {
            required property int modelData
            anchors.centerIn: parent
            width: Style.space(11)
            height: 1.5
            radius: 1
            rotation: modelData
            color: root.ink
            opacity: discardArea.containsMouse ? 0.9 : 0.45
          }
        }
        MouseArea {
          id: discardArea
          anchors.fill: parent
          hoverEnabled: true
          cursorShape: Qt.PointingHandCursor
          onClicked: root.service.cancel()
        }
      }

      Wave {
        id: wave
        anchors { left: discard.right; right: erase.visible ? erase.left : stop.left; leftMargin: Style.space(4); rightMargin: Style.space(10); verticalCenter: parent.verticalCenter }
        height: Style.space(20)
        visible: root.warning === "" && card.open > 0.5
        color: root.ink
        opacity: (root.service.phase === "listening" ? 0.75 : 0.35) * (card.open * 2 - 1)
        level: root.service.level
        running: root.service.phase === "listening" && root.service.hearing
      }

      // A click forgets the last phrase and holding it forgets them all; it goes on listening.
      Rectangle {
        id: erase
        anchors { right: stop.left; rightMargin: Style.space(6); verticalCenter: parent.verticalCenter }
        width: Style.space(26)
        height: width
        radius: width / 2
        visible: root.hasText && root.service.phase === "listening" && root.warning === ""
        opacity: Math.max(0, card.open * 2 - 1)
        color: Util.alpha(root.ink, eraseArea.containsMouse ? 0.28 : 0.17)
        scale: eraseArea.pressed ? 0.94 : 1
        Behavior on scale { NumberAnimation { duration: Style.duration(100); easing.type: Easing.OutCubic } }

        Text {
          anchors.centerIn: parent
          textFormat: Text.PlainText
          text: "\u{F00E2}"
          color: root.ink
          font.family: Style.font.family
          font.pixelSize: Style.space(16)
        }
        // Closes while it is held: when it is whole, everything goes.
        Shape {
          anchors.fill: parent
          preferredRendererType: Shape.CurveRenderer
          ShapePath {
            strokeColor: eraseArea.held > 0 ? root.ink : "transparent"
            strokeWidth: 2
            fillColor: "transparent"
            capStyle: ShapePath.RoundCap
            PathAngleArc {
              centerX: erase.width / 2
              centerY: centerX
              radiusX: centerX - 1
              radiusY: radiusX
              startAngle: -90
              sweepAngle: 360 * eraseArea.held
            }
          }
        }
        MouseArea {
          id: eraseArea
          // From 0 to 1. It starts a moment after the press, so a click does not show it.
          property real held: 0
          readonly property int leaving: !containsMouse || !erase.visible ? 0 : held > 0 ? 1000 : 1
          anchors.fill: parent
          hoverEnabled: true
          cursorShape: Qt.PointingHandCursor
          pressAndHoldInterval: 1000
          onClicked: root.service.erase()
          onPressAndHold: root.service.eraseAll()

          // The time it takes is the time to hold, not decoration, so it runs with animations off too.
          SequentialAnimation {
            running: eraseArea.pressed
            onStopped: eraseArea.held = 0
            PauseAnimation { duration: 200 }
            NumberAnimation { target: eraseArea; property: "held"; from: 0; to: 1; duration: 800 }
          }
        }
      }

      Rectangle {
        id: stop
        // Closed, the ball is larger, with the black of the balloon as a ring around it.
        anchors { right: parent.right; rightMargin: (controls.height - width) / 2; verticalCenter: parent.verticalCenter }
        width: Style.space(32) - Style.space(6) * card.open
        height: width
        radius: width / 2
        visible: root.warning === ""
        color: stopArea.containsMouse ? "#b0552f" : "#c6613f"
        opacity: root.service.phase === "writing" ? 0.5 : 1
        scale: stopArea.pressed ? 0.94 : 1
        Behavior on scale { NumberAnimation { duration: Style.duration(100); easing.type: Easing.OutCubic } }

        Logo {
          anchors.centerIn: parent
          size: Style.space(24)
          weight: 7
          color: "white"
          waveColor: "white"
          opacity: Math.max(0, 1 - card.open * 2)
          scale: 1 - card.open * 0.5
        }
        Rectangle {
          anchors.centerIn: parent
          width: Style.space(9)
          height: width
          radius: 2
          color: "white"
          opacity: Math.max(0, card.open * 2 - 1)
        }
        MouseArea {
          id: stopArea
          anchors.fill: parent
          hoverEnabled: true
          cursorShape: Qt.PointingHandCursor
          onClicked: root.service.stop()
        }
      }
    }
  }
}
