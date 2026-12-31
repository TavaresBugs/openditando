import QtQuick
import QtQuick.Layouts
import Quickshell
import qs.Commons
import qs.Commons as Commons
import qs.Ui
import "Logic.js" as Logic

// The microphone in the bar: a click opens the quick panel, a right click dictates.
// Full management (settings, history, models, words, downloads) lives in the OpenDitando app.
Panel {
  id: root
  moduleName: "jhontavares.ditando"
  ipcTarget: "jhontavares.ditando"

  property var service: bar && bar.shell && typeof bar.shell.serviceFor === "function"
    ? bar.shell.serviceFor("jhontavares.ditando") : null

  readonly property color ink: Commons.Color.popups.text
  readonly property color dim: Qt.darker(ink, 1.55)
  readonly property bool listening: !!service && service.phase !== "idle"
  readonly property bool on: !!service && service.on
  // The last three loudnesses while it listens, newest first.
  property var voice: []
  readonly property bool speaking: voice.length > 0 && Math.max(voice[0], voice[1], voice[2]) > 0.25
  onListeningChanged: voice = listening ? [0, 0, 0] : []
  readonly property var microphones: service ? service.microphones : []
  readonly property string shortcut: service ? service.shortcut : ""

  property string page: ""
  property int cursor: -1
  readonly property int onPower: -2
  property bool copied: false
  property double now: Date.now()

  property var trail: []
  readonly property var pages: ({
    "": firstRows, languages: languageRows, microphone: microphoneRows
  })
  readonly property var rows: service ? pages[page]() : []

  function tr(key) { return strings.t(key) }
  function fmt(v, d) { return Logic.formatNumber(v, d, tr("number.group"), tr("number.decimal")) }

  // What was said, what is switched right here, and what opens the app: in the order of how often.
  function firstRows() {
    var last = service.history && service.history.length > 0 ? service.history[0] : null
    var quickLanguages = service.installed.length > 0 || !!service.model
    return (last ? [{
      id: "said", glyph: copied ? "󰄬" : "󰆏", text: last.text, label: last.text,
      value: Logic.age(last.at, now, tr, fmt), long: true
    }] : []).concat([
      { id: "historyWindow", glyph: "󰋚", label: strings.t("history"), app: true },
      { line: true },
      { id: "microphone", glyph: "󰍬", label: strings.t("microphone"), value: Logic.microphoneName(service, microphones, tr), opens: true },
      {
        id: quickLanguages ? "languages" : "languagesWindow", glyph: "󰗊", label: strings.t("languages"),
        value: service.usable.map(languageName).join(", ") || strings.t("none"), opens: quickLanguages, app: !quickLanguages
      },
      { id: "live", glyph: "󰦨", label: strings.t("live"), on: service.live },
      { line: true },
      { id: "modelsWindow", glyph: "󰍛", label: strings.t("model"), value: service.model ? service.model.name : "TinyASR", app: true },
      { id: "wordsWindow", glyph: "󰓆", label: strings.t("words"), value: service.words.length ? fmt(service.words.length) : strings.t("noWords"), app: true },
      { id: "settingsWindow", glyph: "󰒓", label: strings.t("settings"), app: true }
    ])
  }

  function languageRows() {
    var data = Logic.languageItems(service, tr)
    var installed = data.installed.map(function(item) {
      return { id: "language", code: item.code, label: item.label, on: item.on }
    })
    if (service.model) {
      var extra = data.extra.map(function(item) {
        return { id: "language", code: item.code, label: item.label, on: item.on }
      })
      return installed.concat(
        installed.length > 0 && extra.length > 0 ? [{ line: true }] : [],
        extra,
        [{ line: true }, { id: "languagesWindow", glyph: "󰇚", label: strings.t("download"), app: true }]
      )
    }
    return installed.concat([{ line: true }, { id: "languagesWindow", glyph: "󰇚", label: strings.t("download"), app: true }])
  }

  function microphoneRows() {
    return [{ id: "input", name: "", label: strings.t("systemMicrophone"), picked: service.microphone === "" }].concat(
      microphones.map(function(node) {
        return { id: "input", name: node.name, label: node.description || node.name, picked: service.microphone === node.name }
      }))
  }

  function languageName(code) { return Logic.languageName(code, tr) }

  function usable(index) { return index >= 0 && index < rows.length && !!rows[index].id }

  function show(next, from, byKeyboard) {
    page = next
    list.contentY = 0
    cursor = byKeyboard ? Math.max(0, rows.findIndex(function(row) { return row.id === from || row.picked })) : -1
    keys.forceActiveFocus()
  }
  function go(next, byKeyboard) {
    var from = page
    trail = trail.concat([from])
    show(next, from, byKeyboard)
  }
  function goBack(byKeyboard) {
    var from = page
    var next = trail.length > 0 ? trail[trail.length - 1] : ""
    trail = trail.slice(0, -1)
    show(next, from, byKeyboard)
  }

  function move(dx, dy) {
    var next = 0
    if (dx < 0) { if (page !== "") goBack(true); return }
    if (dx > 0) { if (usable(cursor) && rows[cursor].opens) activate(rows[cursor], true); return }
    for (next = Math.max(cursor, -1) + dy; next >= 0 && next < rows.length; next += dy)
      if (usable(next)) { cursor = next; Qt.callLater(showCursor); return }
    if (dy < 0) cursor = onPower
  }

  function showCursor() {
    var item = repeater.itemAt(cursor)
    if (!item) return
    var most = Math.max(0, list.contentHeight - list.height)
    if (item.y < list.contentY) list.contentY = item.y
    else if (item.y + item.height > list.contentY + list.height) list.contentY = Math.min(most, item.y + item.height - list.height)
  }

  function activate(row, byKeyboard) {
    if (row.id === "historyWindow") { service.openApp("home"); root.close() }
    else if (row.id === "settingsWindow") { service.openApp("settings"); root.close() }
    else if (row.id === "modelsWindow") { service.openApp("models"); root.close() }
    else if (row.id === "wordsWindow") { service.openApp("words"); root.close() }
    else if (row.id === "languagesWindow") { service.openApp("languages"); root.close() }
    else if (row.opens) go(row.id, byKeyboard)
    else if (row.id === "live") service.setLive(!service.live)
    else if (row.id === "language") service.setLanguage(row.code, !row.on)
    else if (row.id === "input") { service.setMicrophone(row.name); goBack(byKeyboard) }
    else if (row.id === "said") {
      service.copyText(row.text)
      copied = true
      copiedTimer.restart()
    }
  }

  implicitWidth: button.implicitWidth
  implicitHeight: button.implicitHeight

  onOpenedChanged: {
    page = ""
    trail = []
    cursor = -1
    now = Date.now()
    if (service) {
      service.panelOpen = opened
      if (opened) service.refresh()
    }
  }

  Commons.Translations { id: strings; directory: Qt.resolvedUrl("i18n") }

  Connections {
    target: root.service
    function onSettingsWanted() {
      root.close()
      if (root.service) root.service.openApp("home")
    }
  }

  Connections {
    target: root.service
    enabled: root.listening
    function onLevelChanged() { root.voice = [root.service.level, root.voice[0] || 0, root.voice[1] || 0] }
  }

  Timer { id: copiedTimer; interval: 1500; onTriggered: root.copied = false }

  BarIconButton {
    id: button
    anchors.fill: parent
    bar: root.bar
    iconComponent: Component { Item {} }
    active: root.listening
    opacity: root.on ? 1 : 0.5
    tooltipText: strings.t("tooltip")
    onPressed: function(mouseButton) {
      if (mouseButton === Qt.RightButton && root.service) root.service.toggle()
      else root.toggle()
    }

    // Red while it listens, as before; the microphone and the voice light up when it hears someone.
    Logo {
      id: barMark
      readonly property color lit: root.speaking ? "#ffb08a" : color
      anchors.centerIn: parent
      size: Style.space(24)
      weight: 8
      small: true
      motion: Style.duration(90)
      scale: button.pressScale
      color: button.active ? button.activeColor : button.foreground
      micColor: lit
      waveColor: button.active ? lit : "#c85c37"
      voice: root.voice
    }
  }

  KeyboardPanel {
    id: panel
    anchorItem: button
    owner: root
    bar: root.bar
    open: root.opened
    focusTarget: keys
    contentWidth: panel.fittedContentWidth(Style.space(360))
    contentHeight: panel.fittedContentHeight(top.implicitHeight + Style.space(12) + rowsColumn.implicitHeight, Style.space(480))

    PanelKeyCatcher {
      id: keys
      anchors.fill: parent
      onMoveRequested: function(dx, dy) { root.move(dx, dy) }
      onActivateRequested: {
        if (root.cursor === root.onPower) root.service.setOn(!root.on)
        else if (root.usable(root.cursor)) root.activate(root.rows[root.cursor], true)
      }
      onCloseRequested: root.page === "" ? root.close() : root.goBack(true)

      Column {
        id: top
        width: parent.width
        spacing: Style.space(12)

        Item {
          width: parent.width
          height: Math.max(names.implicitHeight, power.implicitHeight)

          Logo {
            id: mark
            anchors.verticalCenter: parent.verticalCenter
            size: Style.space(32)
            weight: 6.5
            color: root.ink
            opacity: root.on ? 1 : 0.5
          }
          Column {
            id: names
            anchors { left: mark.right; leftMargin: Style.space(14); right: power.left; rightMargin: Style.space(12); verticalCenter: parent.verticalCenter }
            spacing: Style.space(2)
            Text {
              textFormat: Text.PlainText
              text: strings.t("name")
              color: root.ink
              font.family: Style.font.family
              font.pixelSize: Style.font.subtitle
              font.bold: true
            }
            Text {
              readonly property string error: root.service ? root.service.error : ""
              width: parent.width
              textFormat: Text.PlainText
              text: root.copied ? strings.t("copied").toUpperCase() : error ? strings.t("error." + error)
                : root.listening ? strings.t(root.service.phase)
                : !root.on ? strings.t("off").toUpperCase()
                : (root.shortcut || strings.t("noShortcut")).toUpperCase()
              color: root.dim
              font.family: Style.font.family
              font.pixelSize: Style.font.caption
              font.bold: true
              font.letterSpacing: error || root.listening ? 0 : 1.2
              elide: Text.ElideRight
            }
          }

          ToggleSwitch {
            id: power
            anchors { right: parent.right; verticalCenter: parent.verticalCenter }
            checked: root.on
            foreground: root.ink
            hasCursor: root.cursor === root.onPower
            onToggled: root.service.setOn(!root.on)

            PanelToolTip {
              visible: power.containsMouse
              text: strings.t(root.on ? "turnOff" : "turnOn")
              fontFamily: Style.font.family
            }
          }
        }

        PanelSeparator { foreground: root.ink }

        Row {
          id: back
          visible: root.page !== ""
          spacing: Style.space(8)
          leftPadding: Style.space(10)
          Text {
            textFormat: Text.PlainText
            text: (Commons.I18n.rightToLeft ? "›" : "‹") + "  " + (root.page ? strings.t(root.page) : "")
            color: root.ink
            opacity: backArea.containsMouse ? 1 : 0.8
            font.family: Style.font.family
            font.pixelSize: Style.font.body
            font.bold: true
            MouseArea {
              id: backArea
              anchors.fill: parent
              anchors.margins: -Style.space(6)
              hoverEnabled: true
              cursorShape: Qt.PointingHandCursor
              onClicked: root.goBack(false)
            }
          }
        }
      }

      Flickable {
        id: list
        anchors { top: top.bottom; topMargin: Style.space(12); left: parent.left; right: parent.right; bottom: parent.bottom }
        contentHeight: rowsColumn.implicitHeight
        clip: true
        boundsBehavior: Flickable.StopAtBounds
        interactive: contentHeight > height

        Column {
          id: rowsColumn
          width: parent.width
          spacing: Style.space(4)

          Repeater {
            id: repeater
            model: root.rows.length
            PanelRow { width: rowsColumn.width }
          }
        }
      }
    }
  }

  component PanelRow: Item {
    id: item
    required property int index
    readonly property var row: root.rows[index] || ({ line: true })

    height: row.line ? Style.space(13) : surface.implicitHeight

    PanelSeparator {
      visible: !!item.row.line
      anchors.verticalCenter: parent.verticalCenter
      width: parent.width
      foreground: root.ink
    }

    CursorSurface {
      id: surface
      visible: !item.row.line
      anchors.fill: parent
      hasCursor: root.cursor === item.index
      foreground: root.ink
      implicitHeight: content.implicitHeight + Style.spacing.rowPaddingX

      MouseArea {
        anchors.fill: parent
        enabled: !!item.row.id
        hoverEnabled: true
        cursorShape: Qt.PointingHandCursor
        onPositionChanged: root.cursor = item.index
        onExited: if (root.cursor === item.index) root.cursor = -1
        onClicked: root.activate(item.row, false)
      }

      RowLayout {
        id: content
        anchors { left: parent.left; right: parent.right; verticalCenter: parent.verticalCenter; leftMargin: Style.space(10); rightMargin: Style.space(10) }
        spacing: Style.space(8)

        PlainText {
          visible: !!item.row.glyph
          Layout.preferredWidth: Style.space(16)
          horizontalAlignment: Text.AlignHCenter
          text: item.row.glyph || ""
          font.pixelSize: Style.font.icon
        }
        PlainText {
          Layout.fillWidth: item.row.long || !item.row.value
          Layout.maximumWidth: item.row.long || !item.row.value ? Number.POSITIVE_INFINITY : content.width * 0.7
          text: item.row.label || ""
          color: item.row.note ? root.dim : root.ink
          elide: Text.ElideRight
          wrapMode: item.row.long ? Text.Wrap : Text.NoWrap
          maximumLineCount: item.row.long ? 2 : 1
        }
        PlainText {
          visible: !!item.row.value
          Layout.fillWidth: !item.row.long
          Layout.alignment: item.row.long ? Qt.AlignTop : Qt.AlignVCenter
          horizontalAlignment: Text.AlignRight
          text: item.row.value || ""
          color: root.dim
          elide: Text.ElideRight
        }
        PlainText {
          visible: !!item.row.picked
          text: "󰄬"
        }
        ToggleSwitch {
          visible: item.row.on !== undefined
          checked: item.row.on === true
          interactive: false
          foreground: root.ink
          trackHeight: Style.space(18)
        }
        PlainText {
          visible: !!item.row.opens
          Layout.preferredWidth: Style.space(14)
          horizontalAlignment: Text.AlignHCenter
          text: Commons.I18n.rightToLeft ? "‹" : "›"
        }
        PlainText {
          visible: !!item.row.app
          Layout.preferredWidth: Style.space(14)
          horizontalAlignment: Text.AlignHCenter
          text: "󰏌"
          color: root.dim
        }
      }
    }
  }

  component PlainText: Text {
    textFormat: Text.PlainText
    color: root.ink
    font.family: Style.font.family
    font.pixelSize: Style.font.body
  }
}
