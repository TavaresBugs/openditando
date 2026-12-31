import QtQuick

// Approved Switch (.sw in visual-aprovado.html): 44x26 track, terracotta when on, spring thumb.
FocusScope {
  id: root

  required property var theme
  property bool checked: false

  signal toggled()

  readonly property bool isPressed: mouse.pressed && enabled
  readonly property bool showFocusRing: activeFocus && enabled
  readonly property real thumbW: isPressed ? 26 : 20
  readonly property real thumbX: checked ? (isPressed ? 15 : 21) : 3
  readonly property real dpr: theme.pixelRatio

  implicitWidth: 44
  implicitHeight: 26
  width: 44
  height: 26
  opacity: enabled ? 1.0 : 0.45

  Keys.onSpacePressed: function(e) { if (enabled) { toggled(); e.accepted = true } }
  Keys.onReturnPressed: function(e) { if (enabled) { toggled(); e.accepted = true } }
  Keys.onEnterPressed: function(e) { if (enabled) { toggled(); e.accepted = true } }

  Rectangle {
    visible: root.showFocusRing
    anchors.fill: parent
    anchors.margins: -4
    radius: height / 2
    color: "transparent"
    border.width: 2
    border.color: root.theme.focusRing
  }

  Rectangle {
    anchors.fill: parent
    radius: height / 2
    color: root.checked ? root.theme.accent : root.theme.l3
    Behavior on color { ColorAnimation { duration: root.theme.duration(250); easing.type: Easing.OutCubic } }

    Rectangle {
      anchors.fill: parent
      radius: height / 2
      color: "transparent"
      border.width: 1 / root.dpr
      border.color: root.theme.shadowSoft
    }
  }

  Rectangle {
    x: thumb.x
    y: thumb.y + 1
    width: thumb.width
    height: thumb.height
    radius: height / 2
    color: root.theme.shadowThumb
  }

  Rectangle {
    id: thumb
    x: root.thumbX
    y: 3
    width: root.thumbW
    height: 20
    radius: height / 2
    color: root.theme.thumbColor

    Behavior on x {
      NumberAnimation {
        duration: root.isPressed ? root.theme.duration(180) : root.theme.duration(420)
        easing.type: root.isPressed ? Easing.OutCubic : Easing.OutBack
        easing.overshoot: 1.15
      }
    }
    Behavior on width {
      NumberAnimation { duration: root.theme.duration(220); easing.type: Easing.OutCubic }
    }
  }

  MouseArea {
    id: mouse
    anchors.fill: parent
    hoverEnabled: true
    cursorShape: root.enabled ? Qt.PointingHandCursor : Qt.ArrowCursor
    onClicked: if (root.enabled) root.toggled()
  }
}
