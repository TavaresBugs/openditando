pragma ComponentBehavior: Bound
import QtQuick
import "Logic.js" as Logic

// Início page (.inicio in visual-aprovado.html):
// ListView with virtualized, reused delegates so mount/resize/search/scroll cost is O(visible rows),
// independent of history size (up to 1000+ entries). Top hero + heatmap + first-use + search live in header.
Item {
  id: root

  required property var theme
  required property var service
  property bool compact: false
  property double nowMs: Date.now()
  property string expandedKey: ""
  property string searchText: ""

  property bool recordingShortcut: false
  property bool popupOpen: false
  property bool searchFocused: false
  property bool hasPendingRestoreY: false
  property real pendingRestoreY: 0

  readonly property var stats: Logic.yearStats(service ? service.days : ({}), nowMs)
  readonly property var suggestedInfo: Logic.suggestedPackInfo(service, tr, fmt)
  readonly property bool firstUse: !!service
    && (!service.installed || service.installed.length === 0)
    && !service.model
    && suggestedInfo !== null
  readonly property bool suggestedDownloading: firstUse && Logic.packMatches(suggestedInfo, service.downloading)
  readonly property bool suggestedPausedOrPartial: firstUse && !suggestedDownloading
    && (Logic.packMatches(suggestedInfo, service.paused) || suggestedInfo.state === "partial" || suggestedInfo.downloaded > 0)

  readonly property var micOptions: {
    var list = [{ value: "", label: root.theme.t("systemMicrophone") }]
    var mics = (root.service && root.service.microphones) ? root.service.microphones : []
    for (var i = 0; i < mics.length; i++) {
      list.push({ value: mics[i].name, label: mics[i].description || mics[i].name })
    }
    return list
  }

  readonly property var flatHistory: Logic.flattenHistory(service ? service.history : [], searchText, nowMs, tr)
  readonly property var flatRows: flatHistory.rows
  readonly property var groups: {
    var out = []
    var rows = flatRows
    for (var i = 0; i < rows.length; i++) {
      if (rows[i].kind === "day") out.push(rows[i])
    }
    return out
  }
  readonly property bool hasAnyHistory: !!service && !!service.history && service.history.length > 0
  readonly property int padX: compact ? 18 : 32
  readonly property int padTop: compact ? 22 : 28
  readonly property int padBottom: compact ? 28 : 40

  signal focusSearchRequested()
  signal closePopupsRequested()
  signal backdropMoved()

  function focusSearch() { focusSearchRequested() }
  function closePopups() { closePopupsRequested() }
  function toggleExpanded(key) { expandedKey = expandedKey === key ? "" : key }
  function tr(k) { return root.theme.t(k) }
  function fmt(v, d) { return root.theme.formatNumber(v, d) }

  function deleteEntry(entry) {
    pendingRestoreY = list.contentY
    hasPendingRestoreY = true
    if (expandedKey === entry.key) expandedKey = ""
    if (service && typeof service.removeHistory === "function") {
      service.removeHistory({ at: entry.at, text: entry.text })
    }
  }

  function applyScrollRestore() {
    if (!hasPendingRestoreY) return
    var minY = list.originY
    var maxY = Math.max(minY, list.originY + list.contentHeight - list.height)
    list.contentY = Math.max(minY, Math.min(pendingRestoreY, maxY))
  }

  Timer {
    id: restoreScrollTimer
    interval: 0
    repeat: false
    onTriggered: {
      root.applyScrollRestore()
      root.hasPendingRestoreY = false
    }
  }

  ListView {
    id: list
    objectName: "historyList"
    anchors.fill: parent
    clip: true
    reuseItems: true
    cacheBuffer: 200
    boundsBehavior: Flickable.StopAtBounds
    model: root.flatRows
    footer: Item { width: list.width; height: root.padBottom }

    onModelChanged: {
      if (root.hasPendingRestoreY) {
        root.applyScrollRestore()
        restoreScrollTimer.restart()
      }
    }
    onContentYChanged: root.backdropMoved()

    // A list at the top stays there while the window changes size and the header with it.
    property bool atTop: true
    function holdTop() {
      atTop = contentY <= originY + 1
      if (atTop) topTimer.restart()
    }
    onWidthChanged: holdTop()
    onHeightChanged: holdTop()
    onOriginYChanged: if (topTimer.running) contentY = originY
    Timer {
      id: topTimer
      interval: 100
      onTriggered: list.contentY = list.originY
    }
    onMovementStarted: topTimer.stop()

    header: Item {
      id: headerRoot
      width: list.width
      implicitHeight: headerCol.implicitHeight + root.padTop
      height: implicitHeight

      Column {
        id: headerCol
        x: root.padX
        y: root.padTop
        width: headerRoot.width - root.padX * 2
        spacing: 0

        // .topo: big word count left + Shortcut & Mic capsules right (wraps cleanly on narrow widths)
        Item {
          id: topoRow
          width: parent.width
          readonly property bool stacked: statsWordsText.implicitWidth + 16 + heroControls.implicitWidth > width
          readonly property real topBandH: stacked
            ? statsWordsText.implicitHeight + 8 + heroControls.implicitHeight
            : Math.max(statsWordsText.implicitHeight, heroControls.implicitHeight)
          implicitHeight: topBandH + 4 + statsWpmText.implicitHeight
          height: implicitHeight

          Text {
            id: statsWordsText
            objectName: "statsTotalWords"
            x: 0; y: 0
            width: topoRow.stacked ? parent.width : Math.max(0, parent.width - heroControls.implicitWidth - 16)
            textFormat: Text.PlainText
            text: root.fmt(root.stats.words)
            color: root.theme.text
            font.family: root.theme.fontFamily
            font.pixelSize: root.theme.fontHero
            font.weight: Font.DemiBold
            font.letterSpacing: -1.1
            elide: Text.ElideRight
          }

          Row {
            id: heroControls
            x: topoRow.stacked ? 0 : Math.max(0, parent.width - implicitWidth)
            y: topoRow.stacked ? statsWordsText.implicitHeight + 8 : 0
            spacing: 8

            ShortcutControl {
              id: shortcutControl
              objectName: "homeShortcutControl"
              theme: root.theme
              service: root.service
              overlayParent: overlayLayer
              backdropSource: list
              margin: root.padX
              compact: root.compact
              onRecordingChanged: root.recordingShortcut = recording
            }

            UiSelect {
              id: micSelect
              objectName: "homeMicSelect"
              theme: root.theme
              overlayParent: overlayLayer
              backdropSource: list
              margin: root.padX
              leadingIcon: "mic"
              options: root.micOptions
              currentValue: root.service ? root.service.microphone : ""
              displayText: Logic.microphoneName(root.service, root.service ? root.service.microphones : [], root.tr)
              onOpenChanged: root.popupOpen = open
              onSelected: function(val) { if (root.service) root.service.setMicrophone(val) }
            }
          }

          Text {
            id: statsWpmText
            objectName: "statsWpm"
            x: 0
            y: topoRow.topBandH + 4
            width: parent.width
            textFormat: Text.PlainText
            text: {
              var base = root.theme.t("wordsLastYear")
              if (root.stats.wpm > 0) return base + " · " + root.theme.t("wpmInline").arg(root.fmt(root.stats.wpm))
              return base
            }
            color: root.theme.textMuted
            font.family: root.theme.fontFamily
            font.pixelSize: root.theme.fontBody
            wrapMode: Text.Wrap
          }
        }

        Item { width: parent.width; height: 24 }

        Heatmap {
          id: heatmap
          objectName: "yearHeatmap"
          width: parent.width
          theme: root.theme
          days: root.service ? root.service.days : ({})
          nowMs: root.nowMs
        }

        Item { width: parent.width; height: 30 }

        // First use download block
        UiCard {
          id: firstUseCard
          objectName: "firstUseCard"
          visible: root.firstUse
          theme: root.theme
          padding: 18

          Column {
            width: parent.width
            spacing: 14

            Item {
              width: parent.width
              implicitHeight: Math.max(firstUseTextCol.implicitHeight, firstUseBtn.visible ? firstUseBtn.implicitHeight : 0)

              Column {
                id: firstUseTextCol
                anchors {
                  left: parent.left
                  right: firstUseBtn.visible ? firstUseBtn.left : parent.right
                  rightMargin: firstUseBtn.visible ? 16 : 0
                  verticalCenter: parent.verticalCenter
                }
                spacing: 3

                Text {
                  objectName: "firstUseSummary"
                  width: parent.width
                  textFormat: Text.PlainText
                  text: root.suggestedInfo ? root.suggestedInfo.summary : ""
                  color: root.theme.text
                  font.family: root.theme.fontFamily
                  font.pixelSize: root.theme.fontTitle
                  font.weight: Font.DemiBold
                  elide: Text.ElideRight
                }

                Text {
                  width: parent.width
                  wrapMode: Text.Wrap
                  textFormat: Text.PlainText
                  text: root.theme.t("firstUseHint")
                  color: root.theme.textMuted
                  font.family: root.theme.fontFamily
                  font.pixelSize: root.theme.fontBody
                }
              }

              UiButton {
                id: firstUseBtn
                objectName: "firstUseDownloadButton"
                visible: !root.suggestedDownloading && !root.suggestedPausedOrPartial
                anchors { right: parent.right; verticalCenter: parent.verticalCenter }
                theme: root.theme
                variant: "primary"
                icon: "download"
                text: root.theme.t("downloadAndStart")
                onClicked: if (root.service && root.suggestedInfo) root.service.download(root.suggestedInfo.file, root.suggestedInfo.code)
              }
            }

            UiDownload {
              objectName: "firstUseProgress"
              visible: root.suggestedDownloading || root.suggestedPausedOrPartial
              width: parent.width
              theme: root.theme
              mode: "bar"
              bytes: root.suggestedDownloading
                ? (root.service ? root.service.downloadBytes : 0)
                : ((root.service && Logic.packMatches(root.suggestedInfo, root.service.paused) && root.service.downloadBytes > 0)
                    ? root.service.downloadBytes
                    : (root.suggestedInfo ? root.suggestedInfo.downloaded : 0))
              total: (root.suggestedDownloading && root.service && root.service.downloadTotal > 0)
                ? root.service.downloadTotal
                : (root.suggestedInfo ? root.suggestedInfo.totalBytes : 0)
              rate: root.suggestedDownloading && root.service ? root.service.downloadRate : 0
              progress: root.suggestedDownloading && root.service ? root.service.progress : -1
              paused: root.suggestedPausedOrPartial
              canResume: !root.service || !root.service.downloading
              resumeHint: root.theme.t("oneDownloadAtATime")
              onPauseRequested: if (root.service) root.service.pauseDownload()
              onResumeRequested: if (root.service && root.suggestedInfo) root.service.resumeDownload(root.suggestedInfo.file, root.suggestedInfo.code)
              onCancelRequested: if (root.service && root.suggestedInfo) root.service.cancelDownload(root.suggestedInfo.file)
            }
          }
        }

        // Histórico header + expanding search (.lin)
        Item {
          visible: !root.firstUse || root.hasAnyHistory
          width: parent.width
          height: 36

          SectionTitle {
            id: historyHeading
            subheading: true
            theme: root.theme
            anchors { left: parent.left; verticalCenter: parent.verticalCenter }
            width: Math.ceil(implicitWidth)
            text: root.theme.t("dictations")
          }

          UiSearch {
            id: searchField
            objectName: "historySearch"
            anchors { right: parent.right; verticalCenter: parent.verticalCenter }
            theme: root.theme
            restWidth: root.compact ? 170 : 200
            expandedWidth: Math.min(root.compact ? 250 : 310, Math.max(160, parent.width - historyHeading.width - 16))
            placeholderText: root.theme.t("searchPlaceholder")
            shortcutHint: "/"
            onTextChanged: root.searchText = text
            onFocusedChanged: root.searchFocused = focused
            onEscapePressed: {
              if (text !== "") text = ""
              else root.forceActiveFocus()
            }
          }
        }

        Text {
          objectName: "homeEmptyState"
          visible: !root.firstUse && !root.hasAnyHistory
          width: parent.width
          topPadding: 28
          bottomPadding: 28
          horizontalAlignment: Text.AlignHCenter
          wrapMode: Text.Wrap
          textFormat: Text.PlainText
          text: (root.service && root.service.shortcut)
            ? root.theme.t("emptyHint").arg(root.service.shortcut)
            : root.theme.t("emptyHintNoShortcut")
          color: root.theme.textMuted
          font.family: root.theme.fontFamily
          font.pixelSize: root.theme.fontBody
        }

        Text {
          visible: root.hasAnyHistory && root.flatRows.length === 0
          width: parent.width
          topPadding: 26
          bottomPadding: 26
          horizontalAlignment: Text.AlignHCenter
          textFormat: Text.PlainText
          text: root.theme.t("searchEmpty")
          color: root.theme.textMuted
          font.family: root.theme.fontFamily
          font.pixelSize: root.theme.fontBody
        }
      }

      Connections {
        target: root
        function onFocusSearchRequested() { searchField.focusInput() }
        function onClosePopupsRequested() { micSelect.closePopup(); shortcutControl.cancelRecording() }
        function onBackdropMoved() { micSelect.refreshBackdrop(); shortcutControl.refreshBackdrop() }
      }
    }

    delegate: Item {
      id: rowRoot
      required property var modelData
      readonly property bool isDay: modelData.kind === "day"
      readonly property bool expanded: !isDay && root.expandedKey === modelData.key
      property bool confirmingDelete: false
      readonly property bool showActions: !isDay && (expanded || rowHover.hovered || confirmingDelete)

      objectName: isDay ? "historyDayRow" : "historyEntryRow"
      width: list.width
      height: isDay ? dayLabel.implicitHeight : entryRect.height

      ListView.onReused: {
        confirmingDelete = false
        if (actionsLoader.item) actionsLoader.item.resetTransient()
      }

      // Day heading row (.dia)
      Text {
        id: dayLabel
        visible: rowRoot.isDay
        x: root.padX
        width: rowRoot.width - root.padX * 2
        topPadding: 18
        bottomPadding: 6
        textFormat: Text.PlainText
        text: rowRoot.isDay ? rowRoot.modelData.label : ""
        color: root.theme.textFaint
        font.family: root.theme.fontFamily
        font.pixelSize: root.theme.fontSmall
        font.weight: Font.Medium
      }

      // Dictation row (.it)
      Rectangle {
        id: entryRect
        visible: !rowRoot.isDay
        x: root.padX - 12
        width: rowRoot.width - root.padX * 2 + 24
        height: 44 + (expandedLoader.item ? expandedLoader.item.implicitHeight : 0)
        radius: root.theme.radiusRow
        color: (rowRoot.expanded || rowHover.hovered) ? root.theme.l1 : "transparent"
        Behavior on color { ColorAnimation { duration: root.theme.duration(150) } }

        HoverHandler { id: rowHover; enabled: !rowRoot.isDay }

        Item {
          width: parent.width
          height: 44

          MouseArea {
            anchors.fill: parent
            cursorShape: Qt.PointingHandCursor
            onClicked: root.toggleExpanded(rowRoot.modelData.key)
          }

          Text {
            id: timeLabel
            anchors { left: parent.left; leftMargin: 12; verticalCenter: parent.verticalCenter }
            width: 48
            textFormat: Text.PlainText
            text: rowRoot.isDay ? "" : rowRoot.modelData.time
            color: root.theme.textFaint
            font.family: root.theme.fontFamily
            font.pixelSize: root.theme.fontSmall
          }

          Text {
            visible: !rowRoot.expanded
            anchors {
              left: timeLabel.right
              right: rowRoot.showActions ? actionsLoader.left : parent.right
              rightMargin: 12
              verticalCenter: parent.verticalCenter
            }
            textFormat: Text.PlainText
            text: rowRoot.isDay ? "" : rowRoot.modelData.preview
            color: root.theme.text
            font.family: root.theme.fontFamily
            font.pixelSize: root.theme.fontBody
            elide: Text.ElideRight
          }

          Text {
            objectName: rowRoot.expanded ? "expandedMetaText" : ""
            visible: rowRoot.expanded
            anchors {
              left: timeLabel.right
              right: actionsLoader.left; rightMargin: 12
              verticalCenter: parent.verticalCenter
            }
            textFormat: Text.PlainText
            text: {
              if (!rowRoot.expanded || rowRoot.isDay) return ""
              var w = Logic.formatCount(rowRoot.modelData.words, "wordCountOne", "wordCountMany", root.tr, root.fmt)
              if (rowRoot.modelData.seconds > 0) return w + " · " + Logic.formatDuration(rowRoot.modelData.seconds, root.tr, root.fmt)
              return w
            }
            color: root.theme.textMuted
            font.family: root.theme.fontFamily
            font.pixelSize: root.theme.fontSmall
            elide: Text.ElideRight
          }

          // Lazy action buttons: 0 UiButtons on unhovered collapsed rows
          Loader {
            id: actionsLoader
            active: rowRoot.showActions
            anchors { right: parent.right; rightMargin: 6; verticalCenter: parent.verticalCenter }

            sourceComponent: Row {
              spacing: 2

              function resetTransient() {
                copyBtn.resetTransient()
                deleteBtn.resetTransient()
              }

              UiButton {
                id: copyBtn
                objectName: "copyDictationButton"
                theme: root.theme
                variant: "icon"
                icon: "copy"
                copyAction: true
                copiedLabel: root.theme.t("copied")
                onClicked: {
                  if (root.service && typeof root.service.copyText === "function") {
                    root.service.copyText(rowRoot.modelData.text)
                  }
                }
              }

              UiButton {
                id: deleteBtn
                objectName: "deleteDictationButton"
                theme: root.theme
                variant: "icon"
                icon: "trash"
                confirmInPlace: true
                confirmLabel: root.theme.t("confirmDelete")
                onConfirmingChanged: rowRoot.confirmingDelete = confirming
                onConfirmed: root.deleteEntry(rowRoot.modelData)
              }
            }
          }
        }

        // Lazy expanded full text (.dob)
        Loader {
          id: expandedLoader
          active: rowRoot.expanded
          y: 44
          width: parent.width

          sourceComponent: Item {
            width: parent ? parent.width : 0
            implicitHeight: Math.ceil(fullText.implicitHeight) + 15

            Text {
              id: fullText
              objectName: "expandedDictationText"
              anchors {
                left: parent.left; leftMargin: 60
                right: parent.right; rightMargin: 44
                top: parent.top
              }
              textFormat: Text.PlainText
              text: rowRoot.modelData.text
              color: root.theme.text
              font.family: root.theme.fontFamily
              font.pixelSize: root.theme.fontBody
              wrapMode: Text.Wrap
              lineHeight: text.length > 120 ? 1.45 : 1.0
            }
          }
        }
      }
    }
  }

  Item {
    id: overlayLayer
    anchors.fill: parent
    z: 50
  }
}
