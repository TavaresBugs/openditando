import QtQuick

// Subtle flat dark group surface (.gr in visual-aprovado.html: radius 16, l1, no harsh border).
Rectangle {
  id: root

  required property var theme
  property int padding: 0
  property bool highlighted: false
  property bool interactive: false
  default property alias content: body.data

  signal clicked()

  width: parent ? parent.width : 0
  implicitHeight: body.implicitHeight + padding * 2
  radius: theme.radius
  color: theme.l1
  border.width: 0

  MouseArea {
    id: cardMouse
    visible: root.interactive
    anchors.fill: parent
    hoverEnabled: true
    cursorShape: Qt.PointingHandCursor
    onClicked: root.clicked()
  }

  Column {
    id: body
    x: root.padding
    y: root.padding
    width: parent.width - root.padding * 2
  }
}
