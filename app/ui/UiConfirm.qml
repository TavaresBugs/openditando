import QtQuick

// Floating Liquid Glass confirmation dialog. Loaded only while open/closing (0 shaders at rest).
Item {
  id: root

  required property var theme
  property Item backdropSource: null
  property bool open: false
  property string title: ""
  property string body: ""
  property string confirmText: ""
  property string cancelText: ""

  signal confirmed()
  signal cancelled()

  anchors.fill: parent
  visible: open || closing
  z: 70

  property bool closing: false
  property real popProgress: 0.0

  onOpenChanged: {
    if (open) {
      closing = false
      var dur = theme.duration(360)
      if (dur <= 0) popProgress = 1.0
      else {
        popProgress = 0.0
        openAnim.start()
      }
      focusTimer.restart()
    } else {
      openAnim.stop()
      var closeDur = theme.duration(130)
      if (closeDur <= 0) {
        popProgress = 0.0
        closing = false
      } else {
        closing = true
        closeAnim.start()
      }
    }
  }

  Timer {
    id: focusTimer
    interval: 0
    repeat: false
    onTriggered: {
      if (dialogLoader.item) dialogLoader.item.activateDialog()
    }
  }

  NumberAnimation {
    id: openAnim
    target: root
    property: "popProgress"
    from: 0.0; to: 1.0
    duration: root.theme.duration(360)
    easing.type: Easing.Linear
  }

  NumberAnimation {
    id: closeAnim
    target: root
    property: "popProgress"
    to: 0.0
    duration: root.theme.duration(130)
    easing.type: Easing.OutCubic
    onFinished: root.closing = false
  }

  Loader {
    id: dialogLoader
    anchors.fill: parent
    active: root.open || root.closing

    sourceComponent: Item {
      anchors.fill: parent

      function activateDialog() {
        glassCard.refreshBackdrop()
        keyScope.forceActiveFocus()
      }

      Rectangle {
        anchors.fill: parent
        color: Qt.rgba(root.theme.backdropDim.r, root.theme.backdropDim.g, root.theme.backdropDim.b,
                       root.theme.backdropDim.a * Math.min(1.0, root.popProgress / 0.35))
        MouseArea {
          anchors.fill: parent
          onClicked: root.cancelled()
          onWheel: function(w) { w.accepted = true }
        }
      }

      FocusScope {
        id: keyScope
        anchors.fill: parent
        Keys.onEscapePressed: root.cancelled()

        UiGlass {
          id: glassCard
          objectName: "confirmDialog"
          anchors.centerIn: parent
          width: Math.min(parent.width - 48, 360)
          height: Math.ceil(contentCol.implicitHeight) + 40
          scale: 0.92 + 0.08 * root.theme.mola(root.popProgress)
          opacity: Math.min(1.0, root.popProgress / 0.30)
          theme: root.theme
          backdropSource: root.backdropSource
          active: root.open || root.closing
          radius: root.theme.radiusPopup
          squircle: 1.0
          blurStrength: 1.0
          blurScale: 0.34
          saturation: 1.6
          accentTint: root.theme.floatTint
          tintAlpha: 0.72
          elevation: "floating"

          Column {
            id: contentCol
            x: 20; y: 20
            width: parent.width - 40
            spacing: 12

            Text {
              width: parent.width
              textFormat: Text.PlainText
              text: root.title
              color: root.theme.text
              font.family: root.theme.fontFamily
              font.pixelSize: root.theme.fontTitle
              font.weight: Font.DemiBold
              wrapMode: Text.Wrap
            }

            Text {
              width: parent.width
              wrapMode: Text.Wrap
              textFormat: Text.PlainText
              text: root.body
              color: root.theme.textMuted
              font.family: root.theme.fontFamily
              font.pixelSize: root.theme.fontBody
              lineHeight: 1.45
            }

            Row {
              anchors.right: parent.right
              topPadding: 6
              spacing: 8

              UiButton {
                objectName: "confirmCancelButton"
                theme: root.theme
                variant: "soft"
                text: root.cancelText || root.theme.t("cancel")
                onClicked: root.cancelled()
              }

              UiButton {
                objectName: "confirmDangerButton"
                theme: root.theme
                variant: "confirmDanger"
                text: root.confirmText || root.theme.t("confirmDelete")
                onClicked: root.confirmed()
              }
            }
          }
        }
      }
    }
  }
}
