import QtQuick

// Unified settings/option row: title + optional hint on left, right-aligned control slot, 1px physical divider.
UiRow {
  id: root

  property string title: ""
  property string hint: ""
  property bool elideTitle: hint === ""
  default property alias control: controlSlot.data

  contentHeight: Math.max(infoCol.implicitHeight, controlSlot.height) + 20

  Column {
    id: infoCol
    anchors {
      left: parent.left; leftMargin: root.theme.rowPadX
      right: controlSlot.left; rightMargin: root.theme.rowPadX
      verticalCenter: parent.verticalCenter
    }
    spacing: 1

    Text {
      width: parent.width
      textFormat: Text.PlainText
      text: root.title
      color: root.theme.text
      font.family: root.theme.fontFamily
      font.pixelSize: root.theme.fontBody
      font.weight: Font.Medium
      elide: root.elideTitle ? Text.ElideRight : Text.ElideNone
      wrapMode: root.elideTitle ? Text.NoWrap : Text.Wrap
    }

    Text {
      visible: root.hint !== ""
      width: parent.width
      wrapMode: Text.Wrap
      textFormat: Text.PlainText
      text: root.hint
      color: root.theme.textMuted
      font.family: root.theme.fontFamily
      font.pixelSize: root.theme.fontSmall
    }
  }

  Item {
    id: controlSlot
    anchors {
      right: parent.right; rightMargin: root.theme.rowPadX
      verticalCenter: parent.verticalCenter
    }
    width: Math.ceil(childrenRect.width)
    height: Math.ceil(childrenRect.height)
  }
}
