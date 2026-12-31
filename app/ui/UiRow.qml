import QtQuick

// Group row (.ro in visual-aprovado.html): 1-physical-pixel hairline divider, unified minHeight, quiet hover.
Item {
  id: root

  required property var theme
  property bool divider: false
  property bool highlighted: false
  property bool interactive: false
  property int minHeight: theme.rowHeight
  property real contentHeight: 0
  default property alias content: slot.data

  signal clicked()

  width: parent ? parent.width : 0
  implicitHeight: Math.max(minHeight, Math.ceil(contentHeight))

  UiLine {
    id: topLine
    visible: root.divider
    anchors { left: parent.left; right: parent.right; top: parent.top }
    theme: root.theme
  }

  Rectangle {
    anchors.fill: parent
    anchors.topMargin: root.divider ? topLine.px : 0
    color: root.highlighted
      ? root.theme.l1
      : (root.interactive && rowMouse.containsMouse ? root.theme.l1 : "transparent")
    Behavior on color { ColorAnimation { duration: root.theme.duration(140) } }
  }

  MouseArea {
    id: rowMouse
    visible: root.interactive
    anchors.fill: parent
    hoverEnabled: true
    cursorShape: Qt.PointingHandCursor
    onClicked: root.clicked()
  }

  Item {
    id: slot
    anchors.fill: parent
  }
}
