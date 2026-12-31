import QtQuick

// Approved long capsule input with optional embedded main button (.campo in visual-aprovado.html).
Item {
  id: root

  required property var theme
  property alias text: input.text
  property string placeholderText: ""
  property string leadingIcon: ""
  property string shortcutHint: ""
  property bool clearable: false
  property bool password: false
  property int maximumLength: 32767
  property string actionText: ""
  property bool actionEnabled: text.trim() !== ""
  property string actionObjectName: ""

  readonly property bool hasAction: actionText !== ""
  readonly property bool focused: input.activeFocus
  readonly property real dpr: theme.pixelRatio

  signal accepted()
  signal escapePressed()
  signal actionClicked()

  function focusInput() {
    input.forceActiveFocus()
    input.cursorPosition = input.text.length
  }

  implicitWidth: 360
  implicitHeight: hasAction ? theme.fieldActionHeight : theme.fieldHeight
  opacity: enabled ? 1.0 : 0.45

  Rectangle {
    visible: root.focused && root.enabled
    anchors.fill: parent
    anchors.margins: -4
    radius: height / 2
    color: root.theme.focusHalo
  }

  Rectangle {
    anchors.fill: parent
    radius: height / 2
    color: root.focused
      ? root.theme.fieldBgFocus
      : (hoverArea.containsMouse && root.enabled ? root.theme.fieldBgHover : root.theme.l2)
    border.width: 1 / root.dpr
    border.color: root.focused ? root.theme.fieldBorderFocus : root.theme.rimSubtle

    Behavior on color { ColorAnimation { duration: root.theme.duration(200) } }
    Behavior on border.color { ColorAnimation { duration: root.theme.duration(200) } }
  }

  MouseArea {
    id: hoverArea
    anchors.fill: parent
    hoverEnabled: true
    acceptedButtons: Qt.LeftButton
    cursorShape: root.enabled ? Qt.IBeamCursor : Qt.ArrowCursor
    onClicked: if (root.enabled) root.focusInput()
  }

  Icon {
    id: lead
    visible: root.leadingIcon !== ""
    anchors { left: parent.left; leftMargin: 13; verticalCenter: parent.verticalCenter }
    name: root.leadingIcon
    size: 15
    color: root.focused ? root.theme.text : root.theme.textMuted
  }

  UiButton {
    id: embeddedBtn
    objectName: root.actionObjectName
    visible: root.hasAction
    anchors { right: parent.right; rightMargin: 6; verticalCenter: parent.verticalCenter }
    theme: root.theme
    variant: "main"
    text: root.actionText
    enabled: root.enabled && root.actionEnabled
    onClicked: root.actionClicked()
  }

  Rectangle {
    id: trailChip
    visible: !root.hasAction && ((root.clearable && root.text !== "") || (root.shortcutHint !== "" && root.text === "" && !root.focused))
    anchors { right: parent.right; rightMargin: 6; verticalCenter: parent.verticalCenter }
    width: 24; height: 24; radius: 12
    color: clearMouse.containsMouse && root.text !== "" ? root.theme.chipBgHover : root.theme.chipBg

    Text {
      visible: root.text === ""
      anchors.centerIn: parent
      textFormat: Text.PlainText
      text: root.shortcutHint
      color: root.theme.textFaint
      font.family: root.theme.fontFamily
      font.pixelSize: root.theme.fontCaption
      font.weight: Font.Medium
    }

    Icon {
      visible: root.text !== ""
      anchors.centerIn: parent
      name: "close"
      size: 11
      color: clearMouse.containsMouse ? root.theme.text : root.theme.textMuted
    }

    MouseArea {
      id: clearMouse
      anchors.fill: parent
      enabled: root.enabled && root.text !== ""
      hoverEnabled: true
      cursorShape: Qt.PointingHandCursor
      onClicked: {
        root.text = ""
        root.focusInput()
      }
    }
  }

  Item {
    anchors {
      left: lead.visible ? lead.right : parent.left
      leftMargin: lead.visible ? 9 : (root.hasAction ? 17 : 14)
      right: embeddedBtn.visible ? embeddedBtn.left : (trailChip.visible ? trailChip.left : parent.right)
      rightMargin: embeddedBtn.visible ? 8 : (trailChip.visible ? 6 : 14)
      top: parent.top
      bottom: parent.bottom
    }
    clip: true

    Text {
      visible: input.text === ""
      anchors { left: parent.left; right: parent.right; verticalCenter: parent.verticalCenter }
      textFormat: Text.PlainText
      text: root.placeholderText
      color: root.theme.textFaint
      font.family: root.theme.fontFamily
      font.pixelSize: root.theme.fontSubtitle
      elide: Text.ElideRight
    }

    TextInput {
      id: input
      enabled: root.enabled
      anchors { left: parent.left; right: parent.right; verticalCenter: parent.verticalCenter }
      color: root.theme.text
      selectionColor: root.theme.selectionBg
      selectedTextColor: root.theme.text
      font.family: root.theme.fontFamily
      font.pixelSize: root.theme.fontSubtitle
      echoMode: root.password ? TextInput.Password : TextInput.Normal
      maximumLength: root.maximumLength
      selectByMouse: true
      onAccepted: {
        root.accepted()
        if (root.hasAction && root.actionEnabled) root.actionClicked()
      }
      Keys.onEscapePressed: root.escapePressed()
    }
  }
}
