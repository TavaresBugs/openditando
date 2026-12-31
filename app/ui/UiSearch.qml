import QtQuick

// UiSearch: expanding capsule search (.busca in visual-aprovado.html).
// Animates width ONLY on expand/collapse (snaps during window resize so resize never lags).
Item {
  id: root

  required property var theme
  property alias text: input.text
  property string placeholderText: "Buscar"
  property string shortcutHint: "/"
  property real restWidth: 200
  property real expandedWidth: 310
  property real maxWidth: 310

  readonly property bool focused: input.activeFocus
  readonly property bool hasText: text.length > 0
  readonly property bool expanded: focused || hasText
  readonly property real targetWidth: expanded ? Math.min(expandedWidth, maxWidth) : Math.min(restWidth, maxWidth)
  readonly property real dpr: theme.pixelRatio
  property bool animateWidth: false

  signal accepted()
  signal escapePressed()

  function focusInput() { input.forceActiveFocus(); input.cursorPosition = input.text.length }

  onExpandedChanged: { animateWidth = true; animOffTimer.restart() }
  Timer { id: animOffTimer; interval: root.theme.duration(560); onTriggered: root.animateWidth = false }

  implicitWidth: targetWidth; implicitHeight: theme.fieldHeight; width: targetWidth; height: theme.fieldHeight
  opacity: enabled ? 1.0 : 0.45

  Behavior on width {
    enabled: root.animateWidth
    NumberAnimation { duration: root.theme.duration(550); easing.type: Easing.OutBack; easing.overshoot: 1.05 }
  }

  Rectangle { visible: root.focused && root.enabled; anchors.fill: parent; anchors.margins: -4; radius: height / 2; color: root.theme.focusHalo }

  Rectangle {
    anchors.fill: parent; radius: height / 2
    color: root.focused ? root.theme.fieldBgHover : (hoverArea.containsMouse && root.enabled ? root.theme.l3 : root.theme.l2)
    border.width: 1 / root.dpr
    border.color: root.focused ? root.theme.fieldBorderFocus : root.theme.rimSubtle
    Behavior on color { ColorAnimation { duration: root.theme.duration(200) } }
    Behavior on border.color { ColorAnimation { duration: root.theme.duration(200) } }
  }

  MouseArea {
    id: hoverArea; anchors.fill: parent; hoverEnabled: true
    cursorShape: root.enabled ? Qt.IBeamCursor : Qt.ArrowCursor
    onClicked: if (root.enabled) root.focusInput()
  }

  Icon {
    id: lead; anchors { left: parent.left; leftMargin: 13; verticalCenter: parent.verticalCenter }
    name: "search"; size: 15; color: root.focused ? root.theme.text : root.theme.textMuted
    scale: root.focused ? 1.08 : 1.0; rotation: root.focused ? -8 : 0
    Behavior on scale { NumberAnimation { duration: root.theme.duration(500); easing.type: Easing.OutBack; easing.overshoot: 1.15 } }
    Behavior on rotation { NumberAnimation { duration: root.theme.duration(500); easing.type: Easing.OutBack; easing.overshoot: 1.15 } }
  }

  Rectangle {
    id: chip; visible: root.hasText || root.shortcutHint !== ""
    anchors { right: parent.right; rightMargin: 6; verticalCenter: parent.verticalCenter }
    width: 24; height: 24; radius: 12
    color: clearMouse.containsMouse && root.hasText ? root.theme.chipBgHover : root.theme.chipBg

    Text { visible: !root.hasText; anchors.centerIn: parent; textFormat: Text.PlainText; text: root.shortcutHint; color: root.theme.textFaint; font.family: root.theme.fontFamily; font.pixelSize: root.theme.fontCaption; font.weight: Font.Medium }
    Icon { visible: root.hasText; anchors.centerIn: parent; name: "close"; size: 11; color: clearMouse.containsMouse ? root.theme.text : root.theme.textMuted }
    MouseArea { id: clearMouse; anchors.fill: parent; enabled: root.enabled && root.hasText; hoverEnabled: true; cursorShape: Qt.PointingHandCursor; onClicked: { root.text = ""; root.focusInput() } }
  }

  Item {
    anchors { left: lead.right; leftMargin: 9; right: chip.visible ? chip.left : parent.right; rightMargin: chip.visible ? 6 : 13; top: parent.top; bottom: parent.bottom }
    clip: true

    Text {
      visible: input.text === ""; anchors { left: parent.left; right: parent.right; verticalCenter: parent.verticalCenter }
      textFormat: Text.PlainText; text: root.placeholderText; color: root.theme.textFaint
      font.family: root.theme.fontFamily; font.pixelSize: root.theme.fontSubtitle; elide: Text.ElideRight
    }

    TextInput {
      id: input; enabled: root.enabled; anchors { left: parent.left; right: parent.right; verticalCenter: parent.verticalCenter }
      color: root.theme.text; selectionColor: root.theme.selectionBg; selectedTextColor: root.theme.text
      font.family: root.theme.fontFamily; font.pixelSize: root.theme.fontSubtitle; selectByMouse: true
      onAccepted: root.accepted()
      Keys.onEscapePressed: { if (text !== "") text = ""; else root.escapePressed() }
    }
  }
}
