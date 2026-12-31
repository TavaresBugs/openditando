pragma ComponentBehavior: Bound
import QtQuick
import "Logic.js" as Logic

// Configurações page: three light groups built uniformly from SectionTitle + UiCard + UiSetting.
Item {
  id: root

  required property var theme
  required property var service
  property bool compact: false
  property double nowMs: Date.now()

  property string pendingRetention: ""
  property int pendingExpiredCount: 0

  readonly property bool recordingShortcut: settingsShortcutControl.recording
  readonly property bool popupOpen: settingsMicSelect.open || retentionSelect.open || clearConfirm.open || retentionConfirm.open
  readonly property int padX: compact ? 18 : 32
  readonly property int padTop: compact ? 22 : 28
  readonly property int padBottom: compact ? 28 : 40

  readonly property var micOptions: {
    var list = [{ value: "", label: root.theme.t("systemMicrophone") }]
    var mics = (root.service && root.service.microphones) ? root.service.microphones : []
    for (var i = 0; i < mics.length; i++) {
      list.push({ value: mics[i].name, label: mics[i].description || mics[i].name })
    }
    return list
  }

  readonly property var retentionOptions: [
    { value: "forever", label: root.theme.t("retention.forever") },
    { value: "1y", label: root.theme.t("retention.1y") },
    { value: "3m", label: root.theme.t("retention.3m") },
    { value: "1m", label: root.theme.t("retention.1m") },
    { value: "1w", label: root.theme.t("retention.1w") }
  ]

  function retentionLabel(val) {
    return root.theme.t("retention." + Logic.validRetention(val))
  }

  function requestRetention(nextVal) {
    if (!root.service) return
    var valid = Logic.validRetention(nextVal)
    if (valid === root.service.historyRetention) return
    var expired = Logic.countExpiredHistory(root.service.history, valid, root.nowMs)
    if (expired > 0) {
      pendingRetention = valid
      pendingExpiredCount = expired
      retentionConfirm.open = true
      return
    }
    if (typeof root.service.setHistoryRetention === "function") {
      root.service.setHistoryRetention(valid, root.nowMs)
    }
  }

  function closePopups() {
    settingsMicSelect.closePopup()
    retentionSelect.closePopup()
    settingsShortcutControl.cancelRecording()
    clearConfirm.open = false
    retentionConfirm.open = false
  }
  function tr(k) { return root.theme.t(k) }

  Flickable {
    id: flick
    anchors.fill: parent
    contentWidth: width
    contentHeight: body.implicitHeight + root.padTop + root.padBottom
    clip: true
    boundsBehavior: Flickable.StopAtBounds
    onContentYChanged: {
      settingsMicSelect.refreshBackdrop()
      retentionSelect.refreshBackdrop()
      settingsShortcutControl.refreshBackdrop()
    }

    Column {
      id: body
      x: root.padX
      y: root.padTop
      width: flick.width - root.padX * 2
      spacing: 0

      SectionTitle { heading: true; theme: root.theme; text: root.theme.t("settings") }

      Item { width: parent.width; height: 20 }

      // Group 1: Geral
      SectionTitle { theme: root.theme; text: root.theme.t("settingsGeneral") }

      UiCard {
        theme: root.theme

        UiSetting {
          theme: root.theme
          title: root.theme.t("dictationActive")
          hint: root.theme.t("dictationActiveHint")

          UiSwitch {
            theme: root.theme
            checked: !!root.service && root.service.on
            onToggled: if (root.service) root.service.setOn(!root.service.on)
          }
        }

        UiSetting {
          theme: root.theme
          divider: true
          title: root.theme.t("live")
          hint: root.theme.t("liveHint")

          UiSwitch {
            theme: root.theme
            checked: !!root.service && root.service.live
            onToggled: if (root.service) root.service.setLive(!root.service.live)
          }
        }

        UiSetting {
          theme: root.theme
          divider: true
          title: root.theme.t("position")

          UiSegmented {
            objectName: "positionSegmented"
            theme: root.theme
            options: [
              { value: "top", label: root.theme.t("top") },
              { value: "bottom", label: root.theme.t("bottom") }
            ]
            currentValue: (root.service && root.service.edge === "top") ? "top" : "bottom"
            onSelected: function(val) { if (root.service) root.service.setEdge(val) }
          }
        }
      }

      Item { width: parent.width; height: 22 }

      // Group 2: Som e Atalho
      SectionTitle { theme: root.theme; text: root.theme.t("settingsAudioShortcut") }

      UiCard {
        theme: root.theme

        UiSetting {
          theme: root.theme
          title: root.theme.t("microphone")

          UiSelect {
            id: settingsMicSelect
            objectName: "settingsMicSelect"
            theme: root.theme
            overlayParent: overlayLayer
            backdropSource: flick
            margin: root.padX
            leadingIcon: "mic"
            options: root.micOptions
            currentValue: root.service ? root.service.microphone : ""
            displayText: Logic.microphoneName(root.service, root.service ? root.service.microphones : [], root.tr)
            onSelected: function(val) { if (root.service) root.service.setMicrophone(val) }
          }
        }

        UiSetting {
          theme: root.theme
          divider: true
          title: root.theme.t("shortcut")

          ShortcutControl {
            id: settingsShortcutControl
            objectName: "settingsShortcutControl"
            theme: root.theme
            service: root.service
            overlayParent: overlayLayer
            backdropSource: flick
            margin: root.padX
            compact: root.compact
            alignRight: true
          }
        }
      }

      Item { width: parent.width; height: 22 }

      // Group 3: Histórico
      SectionTitle { theme: root.theme; text: root.theme.t("settingsHistory") }

      UiCard {
        theme: root.theme

        UiSetting {
          theme: root.theme
          title: root.theme.t("saveHistory")
          hint: root.theme.t("saveHistoryHint")

          UiSwitch {
            objectName: "saveHistorySwitch"
            theme: root.theme
            checked: !root.service || root.service.saveHistory
            onToggled: if (root.service && typeof root.service.setSaveHistory === "function") root.service.setSaveHistory(!root.service.saveHistory)
          }
        }

        UiSetting {
          theme: root.theme
          divider: true
          title: root.theme.t("historyRetention")

          UiSelect {
            id: retentionSelect
            objectName: "historyRetentionSelect"
            theme: root.theme
            overlayParent: overlayLayer
            backdropSource: flick
            margin: root.padX
            options: root.retentionOptions
            currentValue: root.service ? Logic.validRetention(root.service.historyRetention) : "forever"
            displayText: root.retentionLabel(currentValue)
            onSelected: function(val) { root.requestRetention(val) }
          }
        }

        UiSetting {
          theme: root.theme
          divider: true
          title: root.theme.t("clearHistory")
          hint: root.theme.t("clearHistoryHint")

          UiButton {
            objectName: "clearHistoryButton"
            theme: root.theme
            variant: "soft"
            text: root.theme.t("clearHistory")
            enabled: !!root.service && !!root.service.history && root.service.history.length > 0
            onClicked: clearConfirm.open = true
          }
        }
      }

      Text {
        objectName: "appVersionText"
        width: parent.width
        topPadding: 20
        textFormat: Text.PlainText
        text: root.theme.t("name") + " · " + root.theme.t("versionLabel").arg(root.theme.appVersion)
        color: root.theme.textFaint
        font.family: root.theme.fontFamily
        font.pixelSize: root.theme.fontSmall
      }
    }
  }

  Item {
    id: overlayLayer
    anchors.fill: parent
    z: 50

    UiConfirm {
      id: clearConfirm
      objectName: "clearConfirmHost"
      theme: root.theme
      backdropSource: flick
      title: root.theme.t("clearHistoryConfirmTitle")
      body: root.theme.t("clearHistoryConfirmBody")
      confirmText: root.theme.t("clearHistory")
      onConfirmed: {
        open = false
        if (root.service && typeof root.service.clearHistory === "function") root.service.clearHistory()
      }
      onCancelled: open = false
    }

    UiConfirm {
      id: retentionConfirm
      objectName: "retentionConfirmHost"
      theme: root.theme
      backdropSource: flick
      title: root.theme.t("retentionConfirmTitle")
      body: root.pendingExpiredCount === 1
        ? root.theme.t("retentionConfirmOne")
        : root.theme.t("retentionConfirmMany").arg(root.theme.formatNumber(root.pendingExpiredCount))
      confirmText: root.theme.t("retentionConfirmAction")
      onConfirmed: {
        open = false
        if (root.service && typeof root.service.setHistoryRetention === "function" && root.pendingRetention) {
          root.service.setHistoryRetention(root.pendingRetention, root.nowMs)
        }
        root.pendingRetention = ""
        root.pendingExpiredCount = 0
      }
      onCancelled: {
        open = false
        root.pendingRetention = ""
        root.pendingExpiredCount = 0
      }
    }
  }
}
