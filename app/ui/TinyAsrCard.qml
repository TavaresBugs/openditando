pragma ComponentBehavior: Bound
import QtQuick
import "Logic.js" as Logic

// TinyASR card with header row and lazy collapsible languages drawer (0 drawer items until opened).
UiCard {
  id: root

  required property var service
  property string activeModelId: ""
  property bool languagesOpen: false
  property bool filterFocused: false

  readonly property bool anyPackDownloading: !!service && !!service.downloading
  readonly property string languagesSummary: Logic.activeLanguagesSummary(service, tr, fmt)

  function tr(k) { return root.theme.t(k) }
  function fmt(v, d) { return root.theme.formatNumber(v, d) }

  // TinyASR header row
  UiRow {
    theme: root.theme
    interactive: root.activeModelId !== ""
    contentHeight: Math.max(tinyTextCol.implicitHeight, tinySlot.height) + 20
    onClicked: if (root.service) root.service.setModel("")

    Column {
      id: tinyTextCol
      anchors {
        left: parent.left; leftMargin: root.theme.rowPadX
        right: tinySlot.left; rightMargin: root.theme.rowPadX
        verticalCenter: parent.verticalCenter
      }
      spacing: 1

      Text {
        width: parent.width
        textFormat: Text.PlainText
        text: "TinyASR"
        color: root.theme.text
        font.family: root.theme.fontFamily
        font.pixelSize: root.theme.fontBody
        font.weight: Font.Medium
      }

      Text {
        width: parent.width
        wrapMode: Text.Wrap
        textFormat: Text.PlainText
        text: root.theme.t("tinyAsrDesc")
        color: root.theme.textMuted
        font.family: root.theme.fontFamily
        font.pixelSize: root.theme.fontSmall
      }
    }

    Item {
      id: tinySlot
      anchors { right: parent.right; rightMargin: root.theme.rowPadX; verticalCenter: parent.verticalCenter }
      width: root.activeModelId === "" ? Math.ceil(tinyInUse.implicitWidth) : tinyUseBtn.width
      height: root.theme.controlHeight

      Row {
        id: tinyInUse
        visible: root.activeModelId === ""
        anchors.centerIn: parent
        spacing: 6

        Icon { anchors.verticalCenter: parent.verticalCenter; name: "check"; size: 14; color: root.theme.accentInk }
        Text {
          anchors.verticalCenter: parent.verticalCenter
          width: Math.ceil(implicitWidth)
          textFormat: Text.PlainText
          text: root.theme.t("inUse")
          color: root.theme.accentInk
          font.family: root.theme.fontFamily
          font.pixelSize: root.theme.fontBody
          font.weight: Font.Medium
        }
      }

      UiButton {
        id: tinyUseBtn
        visible: root.activeModelId !== ""
        anchors.centerIn: parent
        theme: root.theme
        text: root.theme.t("use")
        onClicked: if (root.service) root.service.setModel("")
      }
    }
  }

  // Collapsible "Idiomas do TinyASR" toggle row (.gav)
  UiRow {
    objectName: "tinyAsrLanguagesToggle"
    theme: root.theme
    divider: true
    interactive: true
    contentHeight: langToggleCol.implicitHeight + 20
    onClicked: root.languagesOpen = !root.languagesOpen

    Column {
      id: langToggleCol
      anchors {
        left: parent.left; leftMargin: root.theme.rowPadX
        right: langChev.left; rightMargin: 12
        verticalCenter: parent.verticalCenter
      }
      spacing: 1

      Text {
        width: parent.width
        textFormat: Text.PlainText
        text: root.theme.t("tinyAsrLanguages")
        color: root.theme.text
        font.family: root.theme.fontFamily
        font.pixelSize: root.theme.fontBody
        font.weight: Font.Medium
        elide: Text.ElideRight
      }

      Text {
        objectName: "tinyAsrLanguagesSummary"
        width: parent.width
        textFormat: Text.PlainText
        text: root.languagesSummary
        color: root.theme.textMuted
        font.family: root.theme.fontFamily
        font.pixelSize: root.theme.fontSmall
        elide: Text.ElideRight
      }
    }

    Icon {
      id: langChev
      anchors { right: parent.right; rightMargin: root.theme.rowPadX; verticalCenter: parent.verticalCenter }
      name: "chevronDown"
      size: 16
      color: root.theme.textMuted
      rotation: root.languagesOpen ? 180 : 0
      Behavior on rotation { NumberAnimation { duration: root.theme.duration(300); easing.type: Easing.Bezier; easing.bezierCurve: root.theme.easeOut } }
    }
  }

  // Lazy languages drawer: instantiated only while open
  Loader {
    id: drawerLoader
    width: parent.width
    active: root.languagesOpen
    visible: active

    sourceComponent: Column {
      id: languagesDrawer
      objectName: "tinyAsrLanguagesDrawer"
      width: drawerLoader.width

      readonly property var langData: Logic.languageItems(root.service, root.tr)
      readonly property var packCat: Logic.packCatalog(root.service, root.tr, root.fmt)
      readonly property var filteredAvailable: {
        var q = langFilterField.text.trim().toLowerCase()
        var list = packCat.available || []
        if (!q) return list
        return list.filter(function(item) { return item.label.toLowerCase().indexOf(q) >= 0 })
      }

      // Live-text note when another model is active
      Item {
        visible: root.activeModelId !== ""
        width: parent.width
        implicitHeight: Math.ceil(liveNoteText.implicitHeight) + 20

        UiLine { anchors { left: parent.left; right: parent.right; top: parent.top } theme: root.theme }

        Text {
          id: liveNoteText
          objectName: "tinyAsrLiveNote"
          x: root.theme.rowPadX; y: 10
          width: parent.width - root.theme.rowPadX * 2
          wrapMode: Text.Wrap
          textFormat: Text.PlainText
          text: root.theme.t("tinyAsrLiveNote")
          color: root.theme.textMuted
          font.family: root.theme.fontFamily
          font.pixelSize: root.theme.fontSmall
        }
      }

      // Ready language switches
      Repeater {
        model: languagesDrawer.langData.installed

        UiRow {
          id: langRow
          required property var modelData
          theme: root.theme
          divider: true
          interactive: true
          minHeight: root.theme.rowHeightCompact
          onClicked: if (root.service) root.service.setLanguage(langRow.modelData.code, !langRow.modelData.on)

          Text {
            anchors {
              left: parent.left; leftMargin: root.theme.rowPadX
              right: langSwitch.left; rightMargin: 12
              verticalCenter: parent.verticalCenter
            }
            textFormat: Text.PlainText
            text: langRow.modelData.label
            color: root.theme.text
            font.family: root.theme.fontFamily
            font.pixelSize: root.theme.fontBody
            elide: Text.ElideRight
          }

          UiSwitch {
            id: langSwitch
            anchors { right: parent.right; rightMargin: root.theme.rowPadX; verticalCenter: parent.verticalCenter }
            theme: root.theme
            checked: langRow.modelData.on
            onToggled: if (root.service) root.service.setLanguage(langRow.modelData.code, !langRow.modelData.on)
          }
        }
      }

      // Empty installed languages hint
      Item {
        visible: languagesDrawer.langData.installed.length === 0
        width: parent.width
        implicitHeight: Math.ceil(noLangLbl.implicitHeight) + 22
        UiLine { anchors { left: parent.left; right: parent.right; top: parent.top } theme: root.theme }
        Text {
          id: noLangLbl
          x: root.theme.rowPadX; y: 11
          width: parent.width - root.theme.rowPadX * 2
          textFormat: Text.PlainText
          text: root.theme.t("noLanguagesYet")
          color: root.theme.textMuted
          font.family: root.theme.fontFamily
          font.pixelSize: root.theme.fontSmall
        }
      }

      // Downloaded packs management
      Repeater {
        model: languagesDrawer.packCat.installed

        UiRow {
          id: instPackRow
          required property var modelData
          theme: root.theme
          divider: true
          minHeight: root.theme.rowHeightCompact

          Text {
            anchors {
              left: parent.left; leftMargin: root.theme.rowPadX
              right: instPackRight.left; rightMargin: 12
              verticalCenter: parent.verticalCenter
            }
            textFormat: Text.PlainText
            text: instPackRow.modelData.label
            color: root.theme.textMuted
            font.family: root.theme.fontFamily
            font.pixelSize: root.theme.fontSmall
            elide: Text.ElideRight
          }

          Row {
            id: instPackRight
            anchors { right: parent.right; rightMargin: 10; verticalCenter: parent.verticalCenter }
            spacing: 6

            Text {
              anchors.verticalCenter: parent.verticalCenter
              width: Math.ceil(implicitWidth)
              textFormat: Text.PlainText
              text: instPackRow.modelData.value
              color: root.theme.textFaint
              font.family: root.theme.fontFamily
              font.pixelSize: root.theme.fontSmall
            }

            UiButton {
              theme: root.theme
              variant: "icon"
              icon: "trash"
              confirmInPlace: true
              confirmLabel: root.theme.t("confirmDelete")
              onConfirmed: if (root.service) root.service.remove(instPackRow.modelData.file)
            }
          }
        }
      }

      // Language filter row
      Item {
        visible: languagesDrawer.packCat.available.length > 0
        width: parent.width
        height: 52

        UiLine { anchors { left: parent.left; right: parent.right; top: parent.top } theme: root.theme }

        Text {
          id: dlMoreLbl
          anchors {
            left: parent.left; leftMargin: root.theme.rowPadX
            right: langFilterField.left; rightMargin: 12
            verticalCenter: parent.verticalCenter
          }
          textFormat: Text.PlainText
          text: root.anyPackDownloading ? root.theme.t("oneDownloadAtATime") : root.theme.t("download")
          color: root.theme.textFaint
          font.family: root.theme.fontFamily
          font.pixelSize: root.theme.fontSmall
          font.weight: Font.Medium
          elide: Text.ElideRight
        }

        UiSearch {
          id: langFilterField
          objectName: "tinyAsrLanguageFilter"
          anchors { right: parent.right; rightMargin: root.theme.rowPadX; verticalCenter: parent.verticalCenter }
          theme: root.theme
          restWidth: 188
          expandedWidth: Math.min(240, Math.max(188, parent.width * 0.45))
          shortcutHint: ""
          placeholderText: root.theme.t("filterLanguages")
          onFocusedChanged: root.filterFocused = focused
        }
      }

      // Downloadable packs rows
      Repeater {
        model: languagesDrawer.filteredAvailable

        UiRow {
          id: availRow
          required property var modelData
          readonly property bool active: modelData.downloading
          readonly property bool partial: modelData.partial
          readonly property string dlState: active ? "downloading" : (partial ? "paused" : "idle")

          theme: root.theme
          divider: true
          minHeight: root.theme.rowHeightCompact

          Column {
            anchors {
              left: parent.left; leftMargin: root.theme.rowPadX
              right: availRight.left; rightMargin: 12
              verticalCenter: parent.verticalCenter
            }
            spacing: 1

            Text {
              width: parent.width
              textFormat: Text.PlainText
              text: availRow.modelData.label
              color: root.theme.text
              font.family: root.theme.fontFamily
              font.pixelSize: root.theme.fontBody
              elide: Text.ElideRight
            }

            Text {
              visible: availRow.active || availRow.partial
              width: parent.width
              textFormat: Text.PlainText
              text: Logic.downloadStatusText(
                availRow.modelData.downloaded,
                availRow.modelData.bytes,
                availRow.modelData.rate,
                !availRow.active,
                root.tr,
                root.fmt
              )
              color: root.theme.textMuted
              font.family: root.theme.fontFamily
              font.pixelSize: root.theme.fontSmall
              elide: Text.ElideRight
            }
          }

          Row {
            id: availRight
            anchors { right: parent.right; rightMargin: root.theme.rowPadX; verticalCenter: parent.verticalCenter }
            spacing: 10

            Text {
              visible: availRow.dlState === "idle"
              anchors.verticalCenter: parent.verticalCenter
              width: Math.ceil(implicitWidth)
              textFormat: Text.PlainText
              text: availRow.modelData.value
              color: root.theme.textMuted
              font.family: root.theme.fontFamily
              font.pixelSize: root.theme.fontSmall
            }

            UiDownload {
              objectName: "downloadPackButton_" + availRow.modelData.code
              anchors.verticalCenter: parent.verticalCenter
              theme: root.theme
              status: availRow.dlState
              progress: availRow.modelData.progress >= 0 ? availRow.modelData.progress : 0
              idleLabel: root.theme.t("downloadButton")
              switchOnDone: false
              enabled: !(availRow.dlState === "idle" && root.anyPackDownloading)
              canResume: !root.anyPackDownloading
              onDownloadRequested: if (root.service) root.service.download(availRow.modelData.file, availRow.modelData.code)
              onPauseRequested: if (root.service) root.service.pauseDownload()
              onResumeRequested: if (root.service) root.service.resumeDownload(availRow.modelData.file, availRow.modelData.code)
              onCancelRequested: if (root.service) root.service.cancelDownload(availRow.modelData.file)
            }
          }
        }
      }
    }
  }
}
