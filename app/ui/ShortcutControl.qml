pragma ComponentBehavior: Bound
import QtQuick
import "Logic.js" as Logic

// Capsule shortcut control (.atalho + .flut.grava):
// Uses UiButton + KeyCaps for the trigger and a floating Liquid Glass recorder popover.
Item {
  id: root

  required property var theme
  required property var service
  property Item overlayParent: null
  property Item backdropSource: null
  property int margin: 18
  property bool compact: false
  property bool alignRight: true

  property bool recording: false
  property var capturedKeys: []
  property string validationReason: ""
  property string conflictDesc: ""
  property string feedbackText: ""
  property bool feedbackError: false

  signal repositionRequested()

  readonly property var currentKeys: (service && service.shortcutKeys) ? service.shortcutKeys : []
  readonly property bool hasValidCapture: capturedKeys.length > 0 && validationReason === ""
  readonly property real dpr: theme.pixelRatio

  implicitWidth: Math.ceil(outerRow.implicitWidth)
  implicitHeight: theme.controlHeight
  width: implicitWidth
  height: implicitHeight

  function beginRecording() {
    capturedKeys = []
    validationReason = ""
    conflictDesc = ""
    feedbackText = ""
    feedbackError = false
    recording = true
  }

  function cancelRecording() {
    recording = false
    capturedKeys = []
    validationReason = ""
    conflictDesc = ""
  }

  function refreshBackdrop() {
    if (recording) repositionRequested()
  }

  function applyKeys(keys) {
    var check = Logic.validateShortcutKeys(keys)
    if (!check.ok) {
      capturedKeys = keys
      validationReason = check.reason
      conflictDesc = ""
      return
    }
    capturedKeys = check.keys
    validationReason = ""
    conflictDesc = Logic.findShortcutConflict(
      check.keys,
      (service && service.binds) ? service.binds : [],
      function(k) { return root.theme.t(k) }
    )
  }

  function saveCaptured() {
    if (!hasValidCapture || !service || typeof service.setShortcut !== "function") return
    service.setShortcut(capturedKeys)
    recording = false
    capturedKeys = []
    validationReason = ""
    conflictDesc = ""
    feedbackText = theme.t("shortcutSaved")
    feedbackError = false
    feedbackTimer.restart()
  }

  Connections {
    target: root.service
    function onShortcutErrorChanged() {
      if (root.service && root.service.shortcutError) {
        root.feedbackText = root.theme.t("shortcutApplyFailed")
        root.feedbackError = true
        feedbackTimer.restart()
      }
    }
  }

  Timer {
    id: feedbackTimer
    interval: 3000
    onTriggered: {
      root.feedbackText = ""
      root.feedbackError = false
    }
  }

  Row {
    id: outerRow
    anchors.verticalCenter: parent.verticalCenter
    spacing: 8

    Text {
      objectName: "shortcutFeedback"
      visible: root.feedbackText !== ""
      anchors.verticalCenter: parent.verticalCenter
      width: Math.ceil(implicitWidth)
      textFormat: Text.PlainText
      text: root.feedbackText
      color: root.feedbackError ? root.theme.dangerText : root.theme.textMuted
      font.family: root.theme.fontFamily
      font.pixelSize: root.theme.fontSmall
    }

    UiButton {
      id: capsuleBtn
      objectName: "editShortcutButton"
      theme: root.theme
      variant: "soft"
      forceHover: root.recording
      onClicked: root.recording ? root.cancelRecording() : root.beginRecording()

      KeyCaps {
        anchors.verticalCenter: parent.verticalCenter
        theme: root.theme
        keys: root.currentKeys
      }

      Icon {
        anchors.verticalCenter: parent.verticalCenter
        name: "edit"
        size: 14
        color: root.recording || capsuleBtn.hot ? root.theme.text : root.theme.textMuted
      }
    }
  }

  Loader {
    id: popupLoader
    active: root.recording

    sourceComponent: Item {
      id: overlayHost
      parent: root.overlayParent || root.parent
      anchors.fill: parent
      z: 65

      property real popX: 0
      property real popY: 0
      property real popW: 280
      property real lastW: 0
      property real lastH: 0

      function repositionAndRefresh() {
        if (!parent) return
        var minW = Math.max(280, Math.ceil(actionButtonsRow.implicitWidth) + 36)
        var w = Math.round(Math.min(parent.width - root.margin * 2, minW))
        var h = Math.round(glassBox.implicitHeight)
        var ptBelow = capsuleBtn.mapToItem(parent, capsuleBtn.width - w, capsuleBtn.height + 8)
        var ptAbove = capsuleBtn.mapToItem(parent, capsuleBtn.width - w, -h - 8)
        popW = w
        popX = Math.round(Math.max(root.margin, Math.min(parent.width - w - root.margin, ptBelow.x)))
        if (ptBelow.y + h <= parent.height - root.margin) {
          popY = Math.round(Math.max(root.margin, ptBelow.y))
        } else {
          popY = Math.round(Math.max(root.margin, Math.min(parent.height - h - root.margin, ptAbove.y)))
        }
        glassBox.refreshBackdrop()
      }

      Timer {
        id: reposTimer
        interval: 0
        repeat: false
        onTriggered: overlayHost.repositionAndRefresh()
      }

      Connections {
        target: root
        function onRepositionRequested() { overlayHost.repositionAndRefresh() }
        function onConflictDescChanged() { reposTimer.restart() }
        function onValidationReasonChanged() { reposTimer.restart() }
      }

      Component.onCompleted: {
        lastW = width
        lastH = height
        repositionAndRefresh()
        captureScope.forceActiveFocus()
      }
      onWidthChanged: {
        if (lastW > 0 && width !== lastW) { root.cancelRecording(); return }
        if (width > 0) { lastW = width; repositionAndRefresh() }
      }
      onHeightChanged: {
        if (lastH > 0 && height !== lastH) { root.cancelRecording(); return }
        if (height > 0) { lastH = height; repositionAndRefresh() }
      }

      MouseArea {
        anchors.fill: parent
        onClicked: root.cancelRecording()
        onWheel: function(w) { w.accepted = true }
      }

      UiGlass {
        id: glassBox
        objectName: "shortcutPopover"
        x: overlayHost.popX
        y: overlayHost.popY
        width: overlayHost.popW
        implicitHeight: editCol.implicitHeight + 28
        height: implicitHeight
        theme: root.theme
        backdropSource: root.backdropSource
        active: root.recording
        radius: root.theme.radiusPopup
        tintAlpha: root.theme.floatAlpha

        MouseArea {
          anchors.fill: parent
          onClicked: captureScope.forceActiveFocus()
          onWheel: function(w) { w.accepted = true }
        }

        Column {
          id: editCol
          x: 14
          y: 14
          width: parent.width - 28
          spacing: 10

          Text {
            width: parent.width
            horizontalAlignment: Text.AlignHCenter
            textFormat: Text.PlainText
            text: root.theme.t("shortcutPrompt")
            color: root.theme.text
            font.family: root.theme.fontFamily
            font.pixelSize: root.theme.fontBody
            font.weight: Font.DemiBold
          }

          FocusScope {
            id: captureScope
            objectName: "shortcutCaptureScope"
            width: parent.width
            height: 46

            Keys.onPressed: function(event) {
              if (!root.recording) return
              if (event.key === Qt.Key_Escape) {
                root.cancelRecording()
                event.accepted = true
                return
              }
              var mods = Logic.qtModifiersToList(event.modifiers)
              var mainKey = Logic.qtKeyToName(event.key)
              if (!mainKey) {
                if (mods.length > 0) {
                  root.capturedKeys = mods
                  root.validationReason = "need-key"
                  root.conflictDesc = ""
                }
                event.accepted = true
                return
              }
              root.applyKeys(mods.concat([mainKey]))
              event.accepted = true
            }

            Rectangle {
              anchors.fill: parent
              radius: root.theme.radiusRow
              color: root.theme.shadowSoft
              border.width: root.validationReason !== "" && root.validationReason !== "need-key" ? 1 / root.dpr : 0
              border.color: root.theme.dangerHover

              KeyCaps {
                anchors.centerIn: parent
                theme: root.theme
                keys: root.capturedKeys
                large: true
                emptyText: root.theme.t("shortcutWaiting")
              }

              MouseArea {
                anchors.fill: parent
                onClicked: captureScope.forceActiveFocus()
              }
            }
          }

          Text {
            objectName: "shortcutStatusMessage"
            visible: text !== ""
            width: parent.width
            horizontalAlignment: Text.AlignHCenter
            wrapMode: Text.Wrap
            textFormat: Text.PlainText
            text: {
              if (root.validationReason === "shift-letter") return root.theme.t("shortcutShiftLetter")
              if (root.validationReason === "need-mod") return root.theme.t("shortcutNeedMod")
              if (root.conflictDesc !== "") return root.theme.t("shortcutConflict").arg(root.conflictDesc)
              return ""
            }
            color: root.validationReason !== "" ? root.theme.dangerText : root.theme.textMuted
            font.family: root.theme.fontFamily
            font.pixelSize: root.theme.fontSmall
          }

          Row {
            id: actionButtonsRow
            anchors.horizontalCenter: parent.horizontalCenter
            spacing: 8

            UiButton {
              objectName: "cancelShortcutButton"
              theme: root.theme
              text: root.theme.t("cancel")
              onClicked: root.cancelRecording()
            }

            UiButton {
              objectName: "saveShortcutButton"
              theme: root.theme
              variant: "primary"
              enabled: root.hasValidCapture
              text: root.conflictDesc !== "" ? root.theme.t("shortcutReplaceAnyway") : root.theme.t("form.change")
              onClicked: root.saveCaptured()
            }
          }
        }
      }
    }
  }
}
