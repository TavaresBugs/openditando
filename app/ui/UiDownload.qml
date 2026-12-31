import QtQuick
import "Logic.js" as Logic

// Unified resumable download control:
//   mode === "capsule" (default): 104x34 capsule pill that fills terracotta while downloading,
//     shows Pause/Resume + Cancel on hover, and morphs into UiSwitch or "Baixado" when done.
//   mode === "bar": full-width progress bar with status line and Pause/Resume + Cancel UiButtons.
FocusScope {
  id: root

  required property var theme
  property string mode: "capsule"        // "capsule" | "bar"
  property string status: "idle"         // "idle" | "downloading" | "paused" | "done"
  property real progress: -1
  property string idleLabel: theme.t("downloadButton")
  property bool switchOnDone: true
  property bool checked: true
  property bool canResume: true
  property string resumeHint: ""
  property string title: ""
  property double bytes: 0
  property double total: 0
  property double rate: 0
  property bool paused: status === "paused"

  signal downloadRequested()
  signal pauseRequested()
  signal resumeRequested()
  signal cancelRequested()
  signal toggled()

  readonly property bool isBar: mode === "bar"
  readonly property bool activeTransfer: status === "downloading" || status === "paused"
  readonly property bool hot: (pillHover.containsMouse || pauseMouse.containsMouse || cancelMouse.containsMouse) && enabled
  readonly property bool showHoverControls: !isBar && activeTransfer && hot
  readonly property real clampedProgress: {
    if (progress >= 0) return Math.max(0.0, Math.min(1.0, progress))
    if (total > 0) return Math.max(0.0, Math.min(1.0, bytes / total))
    return 0.0
  }
  readonly property real capsuleWidth: status === "done" ? (switchOnDone ? 44 : 92) : 104

  readonly property string barStatusLine: {
    if (total > 0) {
      return Logic.downloadStatusText(
        bytes,
        total,
        rate,
        paused,
        function(k) { return root.theme.t(k) },
        function(v, d) { return root.theme.formatNumber(v, d) }
      )
    }
    var pct = root.theme.formatNumber(Math.round(clampedProgress * 100)) + "%"
    return paused ? (root.theme.t("pausedLabel") + " · " + pct) : pct
  }

  implicitWidth: isBar ? (parent ? parent.width : 300) : capsuleWidth
  implicitHeight: isBar ? barCol.implicitHeight : theme.controlHeight
  width: isBar ? (parent ? parent.width : 300) : capsuleWidth
  height: implicitHeight
  opacity: enabled ? 1.0 : 0.45

  Behavior on width {
    enabled: !root.isBar
    NumberAnimation { duration: root.theme.duration(400); easing.type: Easing.OutBack; easing.overshoot: 1.05 }
  }

  Keys.onReturnPressed: function(e) {
    if (!enabled || isBar) return
    if (status === "idle") { downloadRequested(); e.accepted = true }
    else if (status === "downloading") { pauseRequested(); e.accepted = true }
    else if (status === "paused" && canResume) { resumeRequested(); e.accepted = true }
    else if (status === "done" && switchOnDone) { toggled(); e.accepted = true }
  }
  Keys.onSpacePressed: function(e) {
    if (!enabled || isBar) return
    if (status === "idle") { downloadRequested(); e.accepted = true }
    else if (status === "done" && switchOnDone) { toggled(); e.accepted = true }
  }

  // Focus ring (capsule mode)
  Rectangle {
    visible: !root.isBar && root.activeFocus && root.enabled
    anchors.fill: parent
    anchors.margins: -4
    radius: height / 2
    color: "transparent"
    border.width: 2
    border.color: root.theme.focusRing
  }

  // --- Capsule mode ---
  Item {
    visible: !root.isBar && !(root.status === "done" && root.switchOnDone)
    anchors.fill: parent
    scale: (pillHover.pressed && root.status === "idle") ? 0.955 : 1.0
    Behavior on scale {
      NumberAnimation {
        duration: (pillHover.pressed && root.status === "idle") ? root.theme.duration(90) : root.theme.duration(420)
        easing.type: (pillHover.pressed && root.status === "idle") ? Easing.OutCubic : Easing.OutBack
      }
    }

    Loader {
      anchors.fill: parent
      active: !root.isBar && !(root.status === "done" && root.switchOnDone)
      sourceComponent: ShaderEffect {
        anchors.fill: parent
        property real animProgress: root.activeTransfer ? root.clampedProgress : 0.0
        Behavior on animProgress { NumberAnimation { duration: root.theme.duration(120); easing.type: Easing.OutCubic } }

        readonly property vector2d itemSize: Qt.vector2d(width, height)
        readonly property vector4d bgColor: (root.status === "idle" && root.hot)
          ? Qt.vector4d(1.0, 1.0, 1.0, 0.115)
          : Qt.vector4d(1.0, 1.0, 1.0, 0.075)
        readonly property vector4d fillColor: root.status === "paused"
          ? Qt.vector4d(root.theme.accent.r, root.theme.accent.g, root.theme.accent.b, 0.28)
          : Qt.vector4d(root.theme.accent.r, root.theme.accent.g, root.theme.accent.b, 0.50)
        readonly property vector4d rimParams: Qt.vector4d(animProgress, 0.14, 0.06, root.theme.radiusCapsule)

        fragmentShader: Qt.resolvedUrl("shaders/capsule_fill.frag.qsb")
      }
    }

    Loader {
      anchors.fill: parent
      active: !root.isBar && root.status === "idle" && root.hot
      sourceComponent: ShaderEffect {
        anchors.fill: parent
        readonly property vector2d itemSize: Qt.vector2d(width, height)
        readonly property vector2d pointerPos: Qt.vector2d(pillHover.mouseX, pillHover.mouseY)
        readonly property vector4d lightColor: Qt.vector4d(1.0, 1.0, 1.0, 0.17)
        readonly property real radiusPx: 70.0
        readonly property real cornerRadius: root.theme.radiusCapsule
        fragmentShader: Qt.resolvedUrl("shaders/radial_light.frag.qsb")
      }
    }

    Row {
      visible: !root.showHoverControls
      anchors.centerIn: parent
      spacing: 7

      Icon {
        visible: root.status === "idle" || root.status === "done"
        anchors.verticalCenter: parent.verticalCenter
        name: root.status === "done" ? "check" : "download"
        size: 15
        color: root.status === "done" ? root.theme.accentInk : root.theme.text
      }

      Text {
        anchors.verticalCenter: parent.verticalCenter
        textFormat: Text.PlainText
        text: {
          if (root.status === "done") return root.theme.t("downloaded")
          if (root.status === "paused") return root.theme.t("pausedLabel")
          if (root.status === "downloading") return Math.round(root.clampedProgress * 100) + "%"
          return root.idleLabel
        }
        color: root.status === "done"
          ? root.theme.accentInk
          : (root.status === "paused" ? root.theme.textMuted : root.theme.text)
        font.family: root.theme.fontFamily
        font.pixelSize: root.theme.fontBody
        font.weight: Font.Medium
      }
    }

    MouseArea {
      id: pillHover
      anchors.fill: parent
      hoverEnabled: true
      cursorShape: (root.enabled && root.status === "idle") ? Qt.PointingHandCursor : Qt.ArrowCursor
      onClicked: if (root.enabled && root.status === "idle") root.downloadRequested()
    }

    Row {
      visible: root.showHoverControls
      anchors.centerIn: parent
      spacing: 6
      z: 2

      Rectangle {
        width: 38; height: 24; radius: 12
        color: pauseMouse.containsMouse ? root.theme.overlayControlHover : root.theme.overlayControlBg
        opacity: (root.status === "paused" && !root.canResume) ? 0.45 : 1.0

        Icon {
          anchors.centerIn: parent
          name: root.status === "paused" ? "play" : "pause"
          size: 13
          color: root.theme.text
        }

        MouseArea {
          id: pauseMouse
          anchors.fill: parent
          hoverEnabled: true
          cursorShape: Qt.PointingHandCursor
          onClicked: {
            if (root.status === "downloading") root.pauseRequested()
            else if (root.status === "paused" && root.canResume) root.resumeRequested()
          }
        }
      }

      Rectangle {
        width: 38; height: 24; radius: 12
        color: cancelMouse.containsMouse ? root.theme.overlayCancelHover : root.theme.overlayControlBg

        Icon {
          anchors.centerIn: parent
          name: "close"
          size: 13
          color: cancelMouse.containsMouse ? root.theme.dangerText : root.theme.text
        }

        MouseArea {
          id: cancelMouse
          anchors.fill: parent
          hoverEnabled: true
          cursorShape: Qt.PointingHandCursor
          onClicked: root.cancelRequested()
        }
      }
    }
  }

  UiSwitch {
    visible: !root.isBar && root.status === "done" && root.switchOnDone
    anchors.centerIn: parent
    theme: root.theme
    checked: root.checked
    enabled: root.enabled
    onToggled: root.toggled()
  }

  // --- Full-width bar mode ---
  Column {
    id: barCol
    visible: root.isBar
    width: parent.width
    spacing: root.theme.space(8)

    Item {
      width: parent.width
      implicitHeight: Math.max(
        root.title !== "" ? barTitleText.implicitHeight : barInlineStatus.implicitHeight,
        barControls.implicitHeight
      )

      Text {
        id: barTitleText
        visible: root.title !== ""
        anchors {
          left: parent.left
          right: barControls.left; rightMargin: root.theme.space(12)
          verticalCenter: parent.verticalCenter
          verticalCenterOffset: 1
        }
        textFormat: Text.PlainText
        text: root.title
        color: root.theme.text
        font.family: root.theme.fontFamily
        font.pixelSize: root.theme.fontBody
        font.weight: Font.Medium
        elide: Text.ElideRight
      }

      Text {
        id: barInlineStatus
        objectName: root.title === "" ? "downloadStatusText" : ""
        visible: root.title === ""
        anchors {
          left: parent.left
          right: barControls.left; rightMargin: root.theme.space(12)
          verticalCenter: parent.verticalCenter
          verticalCenterOffset: 1
        }
        textFormat: Text.PlainText
        text: root.barStatusLine
        color: root.paused ? root.theme.textMuted : root.theme.text
        font.family: root.theme.fontFamily
        font.pixelSize: root.theme.fontSmall
        elide: Text.ElideRight
      }

      Row {
        id: barControls
        anchors { right: parent.right; verticalCenter: parent.verticalCenter }
        spacing: root.theme.space(6)

        UiButton {
          objectName: "pauseDownloadButton"
          visible: !root.paused
          theme: root.theme
          compact: true
          text: root.theme.t("pause")
          onClicked: root.pauseRequested()
        }

        UiButton {
          objectName: "resumeDownloadButton"
          visible: root.paused
          theme: root.theme
          compact: true
          variant: root.canResume ? "primary" : "subtle"
          muted: !root.canResume
          hint: root.canResume ? "" : root.resumeHint
          text: root.theme.t("resume")
          onClicked: root.resumeRequested()
        }

        UiButton {
          objectName: "cancelDownloadButton"
          theme: root.theme
          compact: true
          variant: "danger"
          text: root.theme.t("cancel")
          onClicked: root.cancelRequested()
        }
      }
    }

    Text {
      objectName: root.title !== "" ? "downloadStatusText" : ""
      visible: root.title !== ""
      width: parent.width
      textFormat: Text.PlainText
      text: root.barStatusLine
      color: root.theme.textMuted
      font.family: root.theme.fontFamily
      font.pixelSize: root.theme.fontSmall
      elide: Text.ElideRight
    }

    Rectangle {
      width: parent.width
      height: root.theme.space(6)
      radius: height / 2
      color: root.theme.surfaceAlt
      clip: true

      Rectangle {
        anchors { left: parent.left; top: parent.top; bottom: parent.bottom }
        width: Math.max(root.clampedProgress > 0 ? height : 0, Math.round(parent.width * root.clampedProgress))
        radius: height / 2
        color: root.paused
          ? Qt.rgba(root.theme.accent.r, root.theme.accent.g, root.theme.accent.b, 0.55)
          : root.theme.accent
        Behavior on width { NumberAnimation { duration: root.theme.duration(140); easing.type: Easing.OutCubic } }
      }
    }
  }
}
