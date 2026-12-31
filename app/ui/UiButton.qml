import QtQuick

// Approved capsule button (.b, .b.p, .b.i, .b.del, .b.sure, .cp) with optional custom content slot.
// Shaders are instantiated lazily (0 shaders for icon buttons, 0 radial shaders while not hovered).
FocusScope {
  id: root

  required property var theme
  property string text: ""
  property string icon: ""
  property string variant: "soft"
  property bool active: false
  property bool compact: false
  property bool muted: false
  property string hint: ""
  property bool confirmInPlace: false
  property string confirmLabel: "Apagar?"
  property bool copyAction: false
  property string copiedLabel: "Copiado"
  property bool forceHover: false
  default property alias extraContent: customSlot.data

  property bool confirming: false
  property bool copied: false
  property real checkPopScale: 1.0

  signal clicked()
  signal confirmed()

  readonly property bool interactive: enabled && !muted
  readonly property bool hasCustom: customSlot.children.length > 0
  readonly property bool isMain: variant === "main" || variant === "primary"
  readonly property bool isIcon: (variant === "icon" || variant === "ghost") && text === "" && !hasCustom
  readonly property bool isDanger: variant === "danger"
  readonly property bool isConfirmDanger: variant === "confirmDanger"
  readonly property bool hot: (mouse.containsMouse || forceHover) && interactive
  readonly property bool down: mouse.pressed && interactive
  readonly property bool needsRim: !isIcon && !confirming && !(confirmInPlace && !confirming) && !(isDanger && !hot) && !isConfirmDanger
  readonly property bool needsSpot: !isIcon && !(confirmInPlace && !confirming) && !confirming
  readonly property real dpr: theme.pixelRatio

  readonly property real baseHeight: (isIcon || confirmInPlace) ? theme.iconButtonSize : (compact ? theme.controlHeightCompact : theme.controlHeight)
  readonly property real contentW: Math.ceil(contentRow.implicitWidth)
  readonly property real targetWidth: confirmInPlace
    ? (confirming ? Math.max(92, contentW + 26) : theme.iconButtonSize)
    : (isIcon ? theme.iconButtonSize : contentW + (compact || hasCustom ? 24 : 30))

  implicitWidth: targetWidth; implicitHeight: baseHeight; width: targetWidth; height: baseHeight
  opacity: enabled ? (muted ? 0.85 : 1.0) : 0.45

  Behavior on width { enabled: root.confirmInPlace; NumberAnimation { duration: root.theme.duration(450); easing.type: Easing.OutBack; easing.overshoot: 1.05 } }
  scale: down ? 0.955 : 1.0
  Behavior on scale { NumberAnimation { duration: root.down ? root.theme.duration(90) : root.theme.duration(450); easing.type: root.down ? Easing.OutCubic : Easing.OutBack; easing.overshoot: 1.25 } }

  Keys.onReturnPressed: function(e) { if (interactive) { activate(); e.accepted = true } }
  Keys.onEnterPressed: function(e) { if (interactive) { activate(); e.accepted = true } }
  Keys.onSpacePressed: function(e) { if (interactive) { activate(); e.accepted = true } }

  function activate() {
    if (!interactive) return
    if (copyAction) {
      copied = true
      if (theme.duration(320) > 0) checkPopAnim.restart(); else checkPopScale = 1.0
      copyResetTimer.restart(); clicked(); return
    }
    if (confirmInPlace) {
      if (!confirming) { confirming = true; confirmResetTimer.restart() }
      else { confirmResetTimer.stop(); confirming = false; confirmed(); clicked() }
      return
    }
    clicked()
  }

  function resetTransient() { confirmResetTimer.stop(); copyResetTimer.stop(); confirming = false; copied = false; checkPopScale = 1.0 }

  Rectangle {
    visible: root.activeFocus && root.interactive
    anchors.fill: parent; anchors.margins: -4; radius: height / 2
    color: "transparent"; border.width: 2; border.color: root.theme.focusRing
  }

  Rectangle {
    visible: !root.isIcon && !(root.confirmInPlace && !root.confirming) && !(root.isDanger && !root.hot)
    x: 0; y: 2; width: parent.width; height: parent.height; radius: height / 2
    color: root.isMain ? root.theme.shadowMain : root.theme.shadowSoft
  }

  Rectangle {
    id: body; anchors.fill: parent; radius: height / 2
    gradient: root.isMain ? (root.hot ? mainHoverGrad : mainRestGrad) : null
    color: {
      if (root.isMain) return "transparent"
      if (root.confirming || root.isConfirmDanger) return root.hot ? root.theme.dangerBgHover : root.theme.dangerBg
      if (root.isIcon || (root.confirmInPlace && !root.confirming)) return root.hot ? root.theme.l2 : "transparent"
      if (root.isDanger) return root.hot ? root.theme.dangerBgSubtle : "transparent"
      if (root.active) return root.theme.accentSoftBg
      if (root.muted) return root.theme.mutedFill
      return root.hot ? root.theme.l3 : root.theme.l2
    }
    border.width: (root.isDanger && root.hot) || root.active ? 1 / root.dpr : 0
    border.color: (root.isDanger && root.hot) ? root.theme.dangerBorder : (root.active ? root.theme.accentBorder : "transparent")
    Behavior on color { ColorAnimation { duration: root.theme.duration(180) } }

    Gradient { id: mainRestGrad; GradientStop { position: 0; color: root.theme.mainTop } GradientStop { position: 1; color: root.theme.mainBottom } }
    Gradient { id: mainHoverGrad; GradientStop { position: 0; color: root.theme.mainHoverTop } GradientStop { position: 1; color: root.theme.mainHoverBottom } }

    Loader {
      anchors.fill: parent; active: root.needsRim
      sourceComponent: ShaderEffect {
        anchors.fill: parent
        readonly property vector2d itemSize: Qt.vector2d(width, height)
        readonly property vector4d bgColor: Qt.vector4d(0, 0, 0, 0)
        readonly property vector4d fillColor: Qt.vector4d(0, 0, 0, 0)
        readonly property vector4d rimParams: Qt.vector4d(0, root.isMain ? 0.22 : 0.14, root.isMain ? 0.07 : 0.06, height * 0.5)
        fragmentShader: Qt.resolvedUrl("shaders/capsule_fill.frag.qsb")
      }
    }

    Loader {
      anchors.fill: parent; active: root.needsSpot && root.hot
      sourceComponent: ShaderEffect {
        anchors.fill: parent
        readonly property vector2d itemSize: Qt.vector2d(width, height)
        readonly property vector2d pointerPos: Qt.vector2d(mouse.mouseX, mouse.mouseY)
        readonly property vector4d lightColor: Qt.vector4d(1, 1, 1, 0.17)
        readonly property real radiusPx: 70.0; readonly property real cornerRadius: height * 0.5
        fragmentShader: Qt.resolvedUrl("shaders/radial_light.frag.qsb")
      }
    }
  }

  readonly property color labelColor: {
    if (root.muted) return root.theme.textMuted
    if (root.isMain) return root.theme.mainText
    if (root.confirming || root.isConfirmDanger) return root.theme.dangerText
    if (root.isDanger || root.confirmInPlace) return root.hot ? root.theme.dangerHover : root.theme.textMuted
    if (root.active) return root.theme.accentInk
    if (root.isIcon) return root.hot ? root.theme.text : root.theme.textMuted
    return root.theme.text
  }
  readonly property string shownIcon: (root.confirmInPlace && root.confirming) ? "" : ((root.copyAction && root.copied) ? "check" : root.icon)
  readonly property string shownText: (root.confirmInPlace && root.confirming) ? root.confirmLabel : ((root.copyAction && root.copied && root.text !== "") ? root.copiedLabel : root.text)

  Row {
    id: contentRow; anchors.centerIn: parent; spacing: 7
    Row { id: customSlot; visible: root.hasCustom && !(root.confirmInPlace && root.confirming); anchors.verticalCenter: parent.verticalCenter; spacing: 8 }
    Icon { visible: root.shownIcon !== ""; anchors.verticalCenter: parent.verticalCenter; name: root.shownIcon; size: 16; color: root.labelColor; scale: (root.copyAction && root.copied) ? root.checkPopScale : 1.0 }
    Text {
      visible: root.shownText !== ""; anchors.verticalCenter: parent.verticalCenter
      textFormat: Text.PlainText; text: root.shownText; color: root.labelColor
      font.family: root.theme.fontFamily; font.pixelSize: root.theme.fontBody; font.weight: root.isMain ? Font.DemiBold : Font.Medium
    }
  }

  SequentialAnimation {
    id: checkPopAnim
    NumberAnimation { target: root; property: "checkPopScale"; from: 0.3; to: 1.15; duration: root.theme.duration(170); easing.type: Easing.OutCubic }
    NumberAnimation { target: root; property: "checkPopScale"; to: 1.0; duration: root.theme.duration(150); easing.type: Easing.OutCubic }
  }
  Timer { id: copyResetTimer; interval: 1300; onTriggered: root.copied = false }
  Timer { id: confirmResetTimer; interval: 2400; onTriggered: root.confirming = false }

  Rectangle {
    visible: root.hint !== "" && mouse.containsMouse; z: 60
    width: Math.ceil(hintLabel.implicitWidth) + 16; height: Math.ceil(hintLabel.implicitHeight) + 8
    x: -width - 8; y: Math.round((root.height - height) / 2); radius: 10
    color: root.theme.floatTint; border.width: 1 / root.dpr; border.color: root.theme.hintBorder
    Text { id: hintLabel; anchors.centerIn: parent; textFormat: Text.PlainText; text: root.hint; color: root.theme.text; font.family: root.theme.fontFamily; font.pixelSize: root.theme.fontCaption }
  }

  MouseArea {
    id: mouse; anchors.fill: parent; hoverEnabled: true; enabled: root.enabled || root.hint !== ""
    cursorShape: root.interactive ? Qt.PointingHandCursor : Qt.ArrowCursor
    onClicked: root.activate()
  }
}
