import QtQuick

// Shared page heading, section subheading, or subtle group title.
Text {
  required property var theme
  property bool heading: false
  property bool subheading: false

  width: parent ? parent.width : implicitWidth
  bottomPadding: (!heading && !subheading) ? 8 : 0
  textFormat: Text.PlainText
  color: (heading || subheading) ? theme.text : theme.textFaint
  font.family: theme.fontFamily
  font.pixelSize: heading ? theme.fontHeading : (subheading ? theme.fontTitle : theme.fontSmall)
  font.weight: (heading || subheading) ? Font.DemiBold : Font.Medium
  font.letterSpacing: heading ? -0.4 : 0
  elide: Text.ElideRight
}
