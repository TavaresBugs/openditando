import QtQuick
import Qt.labs.folderlistmodel
import Quickshell
import Quickshell.Io
import Quickshell.Services.Pipewire
import qs.Commons
import qs.Commons as Commons
import "Logic.js" as Logic

// Dictation for the whole desktop. The engine runs only while someone speaks; settings, history,
// words, models, and downloads live in the standalone OpenDitando app.
Item {
  id: root

  readonly property string home: Quickshell.env("HOME")
  property string resolvedEngine: Quickshell.env("DITANDO_ENGINE") || ""
  readonly property string engine: resolvedEngine !== "" ? resolvedEngine : (home + "/.local/bin/ditando")
  readonly property string appBin: Quickshell.env("DITANDO_APP") || home + "/.local/bin/openditando"
  property var shell: null
  property var manifest: null
  property string omarchyPath: Quickshell.env("OMARCHY_PATH") || "/usr/share/omarchy"

  // "idle", "listening", or "writing": the last words, after the stop.
  property string phase: "idle"
  property bool hearing: false
  property real level: 0
  property var phrases: []
  property string interim: ""
  property var history: []
  readonly property int historySize: 1000
  property var days: ({})
  property bool historyLoaded: false
  property bool historyExisted: false
  property bool daysLoaded: false
  property bool daysMissing: false
  property double listenedAt: 0
  property double spokenSeconds: 0
  property string error: ""
  property string fallbackCode: ""
  property int goingBack: 0
  property bool pendingStart: false

  property var settingsObj: ({})
  property var models: []
  property var packs: []
  property var words: []
  property bool panelOpen: false

  readonly property var microphones: panelOpen
    ? Pipewire.nodes.values.filter(function(node) { return node.audio && !node.isSink && !node.isStream }) : []
  PwObjectTracker { objects: root.microphones }

  property var binds: []
  property var shortcutKeys: []
  readonly property string shortcut: Logic.formatShortcut(shortcutKeys, function(k) { return root.t(k) })

  readonly property string uiLanguage: typeof settingsObj.uiLanguage === "string" ? settingsObj.uiLanguage : ""
  property var catalogEn: ({})
  property var catalogPtBr: ({})
  property int langRev: 0
  onUiLanguageChanged: langRev++

  function t(key) {
    var _rev = root.langRev
    var code = root.uiLanguage.trim()
    if (code === "pt-BR") {
      if (root.catalogPtBr[key] !== undefined) return root.catalogPtBr[key]
      if (root.catalogEn[key] !== undefined) return root.catalogEn[key]
      return strings.t(key)
    }
    if (code !== "") {
      // Explicit non-pt-BR override defaults strictly to English.
      if (root.catalogEn[key] !== undefined) return root.catalogEn[key]
      return strings.t(key)
    }
    // System mode: only pt-BR uses pt-BR catalog; everything else defaults to English.
    if (strings.language === "pt-BR") {
      if (root.catalogPtBr[key] !== undefined) return root.catalogPtBr[key]
      if (root.catalogEn[key] !== undefined) return root.catalogEn[key]
    }
    if (root.catalogEn[key] !== undefined) return root.catalogEn[key]
    return strings.t(key)
  }

  readonly property var languages: Array.isArray(settingsObj.languages) ? settingsObj.languages : ["pt", "en"]
  readonly property string microphone: typeof settingsObj.microphone === "string" ? settingsObj.microphone : ""
  readonly property bool live: settingsObj.live !== undefined ? !!settingsObj.live : true
  readonly property bool saveHistory: settingsObj.saveHistory !== undefined ? !!settingsObj.saveHistory : true
  readonly property string historyRetention: Logic.validRetention(settingsObj.historyRetention)
  readonly property string version: (manifest && manifest.version) ? manifest.version : "0.1.0"
  readonly property string selectedModelId: typeof settingsObj.model === "string" ? settingsObj.model : ""
  readonly property var model: models.find(function(m) { return m.id === selectedModelId }) || null
  readonly property bool on: settingsObj.on !== undefined ? !!settingsObj.on : true
  readonly property string edge: settingsObj.edge === "top" ? "top" : "bottom"
  readonly property var installed: packs.filter(function(pack) { return pack.installed })
  readonly property var usable: {
    if (model) return Array.from(languages)
    var here = []
    for (var i = 0; i < installed.length; i++)
      for (var j = 0; j < installed[i].languages.length; j++) here.push(installed[i].languages[j].code)
    return Array.from(languages).filter(function(code) { return here.indexOf(code) >= 0 })
  }

  // Pending page while locating the standalone app binary.
  property string pendingAppPage: ""

  signal settingsWanted()

  readonly property bool listening: phase === "listening"
  onListeningChanged: Quickshell.execDetached(["hyprctl", "dispatch", listening ? "o.ditando_ouvindo" : "o.ditando_parado"])

  function defaultSettings() {
    return {
      languages: ["pt", "en"],
      microphone: "",
      live: true,
      on: true,
      edge: "bottom",
      model: "",
      saveHistory: true,
      historyRetention: "forever",
      uiLanguage: ""
    }
  }

  function parseSettingsText(raw) {
    if (raw && raw.trim() !== "") {
      try {
        var parsed = JSON.parse(raw)
        if (parsed && typeof parsed === "object" && !Array.isArray(parsed)) return parsed
      } catch (e) {}
    }
    return defaultSettings()
  }

  function applySettingsText(raw) {
    var next = parseSettingsText(raw)
    settingsObj = next
    if (typeof next.model === "string" && next.model !== "" && !models.find(function(m) { return m.id === next.model })) {
      refreshModels()
    }
  }

  // Re-reads settings.json before writing and preserves any unknown keys.
  function updateSettings(mutator) {
    settingsFile.reload()
    var obj = parseSettingsText(settingsFile.text())
    mutator(obj)
    settingsObj = obj
    settingsFile.setText(JSON.stringify(obj, null, 2) + "\n")
  }

  function parseHistoryText(raw) {
    if (!raw || raw.trim() === "") return []
    try {
      return Logic.normalizeHistory(JSON.parse(raw)).slice(0, historySize)
    } catch (e) {
      return []
    }
  }

  function parseDaysText(raw) {
    if (!raw || raw.trim() === "") return ({})
    try {
      return Logic.normalizeDays(JSON.parse(raw))
    } catch (e) {
      return ({})
    }
  }

  function toggle() { phase === "listening" ? stop() : start() }

  function beginListening() {
    if (phase !== "idle") return
    if (!on) return fail("off")
    if (usable.length === 0) {
      fail("no-pack")
      settingsWanted()
      return
    }
    error = ""
    phrases = []
    interim = ""
    goingBack = 0
    level = 0
    hearing = false
    fallbackCode = ""
    listenedAt = Date.now()
    spokenSeconds = 0
    phase = "listening"
    ears.command = [engine, "listen", "--languages", usable.join(","), "--mic", microphone, "--model", model ? model.id : ""].concat(live ? [] : ["--no-live"])
    ears.running = true
  }

  function start() {
    if (phase !== "idle") return
    if (!on) return fail("off")
    // Refresh packs/models before failing if the app or CLI just installed one.
    if (usable.length === 0 || (selectedModelId !== "" && !model)) {
      pendingStart = true
      refreshPacks()
      refreshModels()
      return
    }
    beginListening()
  }

  function checkPendingStart() {
    if (!pendingStart) return
    if (list.running || modelList.running) return
    pendingStart = false
    beginListening()
  }

  function stop() {
    if (phase !== "listening") return
    if (listenedAt > 0) spokenSeconds = Math.round(Math.max(0, Date.now() - listenedAt) / 100) / 10
    phase = "writing"
    ears.write("stop\n")
  }

  function erase() {
    if (phase !== "listening") return
    if (interim) return back(phrases.length)
    if (phrases.length === 0) return
    ears.write("erase " + (phrases.length - 1) + "\n")
    phrases = phrases.slice(0, -1)
  }
  function eraseAll() { if (phase === "listening") back(0) }

  function back(kept) {
    goingBack++
    phrases = phrases.slice(0, kept)
    interim = ""
    ears.write("back " + kept + "\n")
  }

  function cancel() {
    pendingStart = false
    listenedAt = 0
    spokenSeconds = 0
    phase = "idle"
    ears.running = false
  }

  function fail(code) {
    pendingStart = false
    listenedAt = 0
    spokenSeconds = 0
    phase = "idle"
    var known = [
      "off", "no-pack", "microphone", "download", "damaged", "no-space", "model",
      "model-file", "missing-program", "server-off",
      "fallback", "fallback-model-file", "fallback-missing-program", "fallback-server-off",
      "app-missing"
    ]
    error = known.indexOf(code) >= 0 ? code : "other"
    errorTimer.restart()
  }

  function hear(line) {
    if (phase === "idle") return
    var message
    var elapsed
    var entry
    var fallbackMap
    try { message = JSON.parse(line) } catch (e) { return }
    if (message.type === "level") {
      level = message.value
      hearing = true
    } else if (message.type === "back") {
      goingBack--
    } else if (goingBack > 0 && ["interim", "text"].indexOf(message.type) >= 0) {
      return
    } else if (message.type === "interim") {
      interim = message.text
    } else if (message.type === "text") {
      phrases = phrases.concat([message.text])
      interim = ""
    } else if (message.type === "fallback") {
      fallbackMap = {
        "model-file": "fallback-model-file",
        "missing-program": "fallback-missing-program",
        "server-off": "fallback-server-off"
      }
      fallbackCode = fallbackMap[message.code] || "fallback"
    } else if (message.type === "done") {
      elapsed = spokenSeconds > 0
        ? spokenSeconds
        : (listenedAt > 0 ? Math.round(Math.max(0, Date.now() - listenedAt) / 100) / 10 : 0)
      listenedAt = 0
      spokenSeconds = 0
      phase = "idle"
      if (fallbackCode) fail(fallbackCode)
      if (message.text) {
        entry = { text: message.text, at: Date.now(), seconds: elapsed }
        if (saveHistory) {
          past.reload()
          var freshHistory = parseHistoryText(past.text())
          var nextHistory = Logic.pruneHistory([entry].concat(freshHistory), historyRetention, entry.at).slice(0, historySize)
          history = nextHistory
          past.setText(JSON.stringify(nextHistory))
          if (!historyExisted) {
            historyExisted = true
            Quickshell.execDetached(["chmod", "600", past.path])
          }
        }
        daysFile.reload()
        var freshDays = parseDaysText(daysFile.text())
        var nextDays = Logic.recordDay(freshDays, entry)
        days = nextDays
        daysFile.setText(JSON.stringify(nextDays))
        Quickshell.execDetached([omarchyPath + "/bin/omarchy-clipboard-paste-text", "--universal", message.text])
      }
    } else if (message.type === "error") {
      fail(message.code)
    }
  }

  function spokenMarkup(soft, leaving) {
    function plain(text) { return text.replace(/&/g, "&amp;").replace(/</g, "&lt;").replace(/>/g, "&gt;") }
    var parts = phrases.map(plain)
    if (interim) parts.push("<font color=\"" + soft + "\">" + plain(interim) + "</font>")
    return parts.map(function(part, at) {
      return at >= parts.length - leaving ? "<font color=\"" + soft + "\"><s>" + part + "</s></font>" : part
    }).join(" ")
  }

  function maybeBackfillDays() {
    if (!historyLoaded || !daysLoaded || !daysMissing) return
    daysMissing = false
    if (history.length > 0) {
      days = Logic.daysFromHistory(history)
      daysFile.setText(JSON.stringify(days))
    }
  }

  function copyText(text) {
    if (!text) return
    Quickshell.execDetached(["wl-copy", "--", text])
  }

  function openApp(page) {
    var allowed = ["home", "words", "models", "languages", "settings"]
    var target = allowed.indexOf(page) >= 0 ? page : "home"
    if (appCheckProc.running || appWhichProc.running) return
    pendingAppPage = target
    appCheckProc.command = ["test", "-x", root.appBin]
    appCheckProc.running = true
  }

  function setLanguage(code, active) {
    updateSettings(function(obj) {
      var cur = Array.isArray(obj.languages) ? obj.languages : ["pt", "en"]
      var next = cur.filter(function(other) { return other !== code })
      obj.languages = active ? next.concat([code]) : next
    })
  }

  function setMicrophone(name) {
    updateSettings(function(obj) { obj.microphone = String(name || "") })
  }

  function setOn(active) {
    if (!active && phase !== "idle") cancel()
    if (active) error = ""
    updateSettings(function(obj) { obj.on = !!active })
  }

  function setLive(active) {
    updateSettings(function(obj) { obj.live = !!active })
  }

  function refreshPacks() {
    if (!list.running) list.running = true
  }

  function refreshModels() {
    if (!modelList.running) modelList.running = true
  }

  function refresh() {
    refreshPacks()
    refreshModels()
    if (!bindsProc.running) bindsProc.running = true
  }

  Component.onCompleted: {
    if (resolvedEngine === "" && !engineLocateProc.running) engineLocateProc.running = true
    else refresh()
  }

  Process {
    id: engineLocateProc
    command: ["sh", "-c", "for p in \"$HOME/.local/bin/ditando\" /usr/bin/ditando; do [ -x \"$p\" ] && { printf '%s' \"$p\"; exit 0; }; done; command -v ditando || true"]
    stdout: StdioCollector {
      onStreamFinished: {
        var found = text.trim()
        if (found !== "") root.resolvedEngine = found
      }
    }
    onExited: root.refresh()
  }

  Commons.Translations { id: strings; directory: Qt.resolvedUrl("i18n") }

  FileView {
    id: enCatalogFile
    path: String(Qt.resolvedUrl("i18n/en.json")).replace(/^file:\/\//, "")
    blockLoading: true
    printErrors: false
    onLoaded: {
      try { root.catalogEn = JSON.parse(text()); root.langRev++ } catch (e) {}
    }
  }

  FileView {
    id: ptBrCatalogFile
    path: String(Qt.resolvedUrl("i18n/pt-BR.json")).replace(/^file:\/\//, "")
    blockLoading: true
    printErrors: false
    onLoaded: {
      try { root.catalogPtBr = JSON.parse(text()); root.langRev++ } catch (e) {}
    }
  }

  FileView {
    id: settingsFile
    path: root.home + "/.config/ditando/settings.json"
    blockLoading: true
    blockWrites: true
    watchChanges: true
    printErrors: false
    onFileChanged: reload()
    onLoaded: root.applySettingsText(text())
    onLoadFailed: root.settingsObj = root.defaultSettings()
  }

  FileView {
    id: glossary
    path: root.home + "/.config/ditando/words.json"
    blockLoading: true
    watchChanges: true
    printErrors: false
    onFileChanged: reload()
    onLoaded: {
      try { root.words = JSON.parse(text()).filter(function(entry) { return entry && typeof entry.word === "string" }) }
      catch (e) { root.words = [] }
    }
    onLoadFailed: root.words = []
  }

  FileView {
    id: past
    path: root.home + "/.local/state/ditando/history.json"
    blockLoading: true
    blockWrites: true
    watchChanges: true
    printErrors: false
    onFileChanged: reload()
    onLoaded: {
      root.historyExisted = true
      var loaded = root.parseHistoryText(text())
      var pruned = Logic.pruneHistory(loaded, root.historyRetention, Date.now())
      root.history = pruned
      root.historyLoaded = true
      root.maybeBackfillDays()
    }
    onLoadFailed: {
      root.historyExisted = false
      root.history = []
      root.historyLoaded = true
      root.maybeBackfillDays()
    }
  }

  FileView {
    id: daysFile
    path: root.home + "/.local/state/ditando/days.json"
    blockLoading: true
    blockWrites: true
    watchChanges: true
    printErrors: false
    onFileChanged: reload()
    onLoaded: {
      try {
        root.days = Logic.normalizeDays(JSON.parse(text()))
        root.daysMissing = false
      } catch (e) {
        root.days = ({})
        root.daysMissing = true
      }
      root.daysLoaded = true
      root.maybeBackfillDays()
    }
    onLoadFailed: {
      root.days = ({})
      root.daysMissing = true
      root.daysLoaded = true
      root.maybeBackfillDays()
    }
  }

  // Updated by the standalone app whenever language packs or models change.
  FileView {
    id: catalogStamp
    path: root.home + "/.local/state/ditando/catalog.stamp"
    watchChanges: true
    printErrors: false
    onFileChanged: {
      reload()
      root.refreshPacks()
      root.refreshModels()
    }
  }

  // Keeps the bar panel shortcut label in sync after edits made in the app.
  FileView {
    id: shortcutFile
    path: root.home + "/.config/ditando/shortcut"
    watchChanges: true
    printErrors: false
    onFileChanged: {
      reload()
      if (!bindsProc.running) bindsProc.running = true
    }
  }

  // Watch ~/.config/ditando/models directly so CLI/agent-plugged models appear live.
  FolderListModel {
    id: configDirWatch
    folder: "file://" + root.home + "/.config/ditando"
    showFiles: false
    showDirs: true
    onCountChanged: {
      modelsDirWatch.folder = ""
      modelsDirWatch.folder = "file://" + root.home + "/.config/ditando/models"
      root.refreshModels()
    }
  }

  FolderListModel {
    id: modelsDirWatch
    folder: "file://" + root.home + "/.config/ditando/models"
    showDirs: false
    nameFilters: ["*.json"]
    onCountChanged: root.refreshModels()
    onRowsInserted: root.refreshModels()
    onRowsRemoved: root.refreshModels()
  }

  Process {
    id: appCheckProc
    onExited: function(code) {
      if (code === 0) {
        Quickshell.execDetached([root.appBin, root.pendingAppPage || "home"])
        root.pendingAppPage = ""
      } else {
        appWhichProc.command = ["which", "openditando"]
        appWhichProc.running = true
      }
    }
  }

  Process {
    id: appWhichProc
    property string foundPath: ""
    stdout: StdioCollector {
      onStreamFinished: appWhichProc.foundPath = text.trim()
    }
    onExited: function(code) {
      var target = root.pendingAppPage || "home"
      root.pendingAppPage = ""
      if (code === 0 && foundPath !== "") {
        Quickshell.execDetached([foundPath, target])
      } else {
        root.fail("app-missing")
      }
      foundPath = ""
    }
  }

  Process {
    id: bindsProc
    command: ["hyprctl", "binds", "-j"]
    stdout: StdioCollector {
      onStreamFinished: {
        try {
          var parsed = JSON.parse(text)
          root.binds = Array.isArray(parsed) ? parsed : []
          root.shortcutKeys = Logic.shortcutKeysFrom(root.binds)
        } catch (e) {
          root.binds = []
          root.shortcutKeys = []
        }
      }
    }
  }

  Process {
    id: ears
    stdinEnabled: true
    stdout: SplitParser { onRead: function(line) { root.hear(line) } }
    onExited: if (root.phase !== "idle") root.fail("other")
  }

  Process {
    id: list
    command: [root.engine, "packs"]
    stdout: StdioCollector {
      onStreamFinished: {
        try { root.packs = JSON.parse(text) } catch (e) { root.packs = [] }
      }
    }
    onExited: root.checkPendingStart()
  }

  Process {
    id: modelList
    command: [root.engine, "models"]
    stdout: StdioCollector {
      onStreamFinished: {
        try { root.models = JSON.parse(text) } catch (e) { root.models = [] }
      }
    }
    onExited: root.checkPendingStart()
  }

  Timer {
    id: errorTimer
    interval: 4000
    onTriggered: root.error = ""
  }

  ShellIpc {
    target: "ditando"
    function toggle(): void { root.toggle() }
    function start(): void { root.start() }
    function stop(): void { root.stop() }
    function erase(): void { root.erase() }
    function eraseAll(): void { root.eraseAll() }
    function cancel(): void { root.cancel() }
    function state(): string { return root.phase }
    function window(): void { root.openApp("home") }
  }

  Balloon {
    service: root
    strings: strings
  }
}
