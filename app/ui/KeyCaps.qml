pragma ComponentBehavior: Bound
import QtQuick
import "Logic.js" as Logic

// Shortcut keycaps matching visual-aprovado.html (.teclas kbd & .grava .teclas kbd).
Item {
  id: root

  required property var theme
  property var keys: []
  property bool large: false
  property string emptyText: theme.t("noShortcut")

  readonly property bool hasKeys: !!keys && keys.length > 0
  readonly property int capHeight: large ? 26 : 20
  readonly property int capPadX: large ? 11 : 7
  readonly property int capRadius: large ? theme.radiusChipLarge : theme.radiusChip

  implicitWidth: hasKeys ? Math.ceil(capsRow.implicitWidth) : Math.ceil(emptyLabel.implicitWidth)
  implicitHeight: capHeight

  Row {
    id: capsRow
    visible: root.hasKeys
    anchors.verticalCenter: parent.verticalCenter
    spacing: root.large ? 5 : 4

    Repeater {
      model: root.hasKeys ? root.keys : []
      Rectangle {
        id: cap
        required property string modelData
        width: Math.ceil(capLabel.implicitWidth) + root.capPadX * 2
        height: root.capHeight
        radius: root.capRadius
        color: root.large ? root.theme.keyCapBgLarge : root.theme.keyCapBg

        Text {
          id: capLabel
          x: Math.round((parent.width - width) / 2)
          y: Math.round((parent.height - height) / 2)
          width: Math.ceil(implicitWidth)
          textFormat: Text.PlainText
          text: Logic.formatShortcutKey(cap.modelData, function(k) { return root.theme.t(k) })
          color: root.theme.text
          font.family: root.theme.fontFamily
          font.pixelSize: root.theme.fontSmall
          font.weight: Font.Medium
        }
      }
    }
  }

  Text {
    id: emptyLabel
    visible: !root.hasKeys
    width: Math.ceil(implicitWidth)
    anchors.verticalCenter: parent.verticalCenter
    textFormat: Text.PlainText
    text: root.emptyText
    color: root.theme.textMuted
    font.family: root.theme.fontFamily
    font.pixelSize: root.large ? root.theme.fontBody : root.theme.fontSmall
    font.weight: root.large ? Font.Normal : Font.Medium
  }
}
