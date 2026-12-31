import QtQuick

// UiTip: floating blurred balloon for the year map (.dica in visual-aprovado.html).
// Glass shader & capture are loaded ONLY while shown/fading (0 shaders & 0 VRAM at rest).
Item {
  id: root

  required property var theme
  property Item backdropSource: null
  property string text: ""
  property bool shown: text !== ""
  property bool animateMove: true

  visible: opacity > 0.005
  opacity: shown ? 1.0 : 0.0
  Behavior on opacity { NumberAnimation { duration: root.theme.duration(140); easing.type: Easing.OutCubic } }

  Behavior on x {
    enabled: root.animateMove
    NumberAnimation { duration: root.theme.duration(320); easing.type: Easing.OutCubic }
  }
  Behavior on y {
    enabled: root.animateMove
    NumberAnimation { duration: root.theme.duration(320); easing.type: Easing.OutCubic }
  }

  implicitWidth: Math.ceil(measureLabel.implicitWidth) + 24
  implicitHeight: Math.max(28, Math.ceil(measureLabel.implicitHeight / 2) * 2 + 12)
  width: implicitWidth
  height: implicitHeight

  function refreshBackdrop() {
    if (glassLoader.item) glassLoader.item.refreshBackdrop()
  }

  function moveTo(tx, ty, instant) {
    if (instant || !shown || opacity < 0.5) {
      animateMove = false
      x = tx
      y = ty
      animateMove = true
    } else {
      x = tx
      y = ty
    }
    refreshTimer.restart()
  }

  Timer {
    id: refreshTimer
    interval: 0
    repeat: false
    onTriggered: root.refreshBackdrop()
  }

  Text {
    id: measureLabel
    visible: false
    textFormat: Text.PlainText
    text: root.text
    font.family: root.theme.fontFamily
    font.pixelSize: root.theme.fontSmall
    font.weight: Font.Medium
  }

  Loader {
    id: glassLoader
    anchors.fill: parent
    active: root.shown || root.visible

    sourceComponent: UiGlass {
      anchors.fill: parent
      theme: root.theme
      backdropSource: root.backdropSource
      active: root.shown
      radius: root.theme.radiusTip
      squircle: 0.0
      blurStrength: 0.90
      blurScale: 0.40
      saturation: 1.5
      accentTint: root.theme.tipTint
      tintAlpha: root.theme.tipAlpha
      elevation: "floating"

      Text {
        anchors.horizontalCenter: parent.horizontalCenter
        y: Math.round((parent.height - height) / 2)
        textFormat: Text.PlainText
        text: root.text
        color: root.theme.text
        font.family: root.theme.fontFamily
        font.pixelSize: root.theme.fontSmall
        font.weight: Font.Medium
      }
    }
  }
}
