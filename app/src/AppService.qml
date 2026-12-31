import QtQuick
import OpenDitandoCore 1.0
import "../ui/Logic.js" as Logic

// Standalone app service matching the contract expected by app/ui/*.qml.
// Reads and writes the same config/state files as plugin/Service.qml atomically
// with cross-process locking and live watching.
Item {
  id: root
  visible: false

  readonly property string home: desktopPlatform ? desktopPlatform.homePath : ""
  readonly property string engine: desktopPlatform ? desktopPlatform.enginePath : ""

  property string phase: "idle"
  property string error: ""
  property var settingsObj: ({})
  property var history: []
  readonly property int historySize: 1000
  property var days: ({})
  property bool historyLoaded: false
  property bool daysLoaded: false
  property bool daysMissing: false

  property var models: []
  property var foundModels: []
  property bool findingModels: false
  property bool addingModel: false
  property real modelProgress: -1
  property double modelDownloadBytes: 0
  property double modelDownloadTotal: 0
  property double modelDownloadRate: 0
  property bool modelPaused: false
  property var lastModelRecipe: null
  property string recipeError: ""

  property var words: []
  property var packs: []
  property var suggested: null
  property string downloading: ""
  property string paused: ""
  property string wanted: ""
  property real progress: 0
  property double downloadBytes: 0
  property double downloadTotal: 0
  property double downloadRate: 0

  readonly property var microphones: microphoneSource ? microphoneSource.list : []

  property var binds: []
  property var shortcutKeys: []
  property string shortcutError: ""
  property var pendingShortcutKeys: null
  property string previousShortcutLine: ""
  readonly property string shortcut: {
    void (appTranslator ? appTranslator.revision : 0)
    return Logic.formatShortcut(shortcutKeys, function(k) {
      return appTranslator ? appTranslator.t(k) : k
    })
  }

  readonly property var languages: Array.isArray(settingsObj.languages) ? settingsObj.languages : ["pt", "en"]
  readonly property string microphone: typeof settingsObj.microphone === "string" ? settingsObj.microphone : ""
  readonly property bool live: settingsObj.live !== undefined ? !!settingsObj.live : true
  readonly property bool saveHistory: settingsObj.saveHistory !== undefined ? !!settingsObj.saveHistory : true
  readonly property string historyRetention: Logic.validRetention(settingsObj.historyRetention)
  readonly property string version: Qt.application.version || "0.1.0"
  readonly property var model: {
    var chosen = typeof settingsObj.model === "string" ? settingsObj.model : ""
    if (!chosen) return null
    for (let i = 0; i < models.length; i++) {
      if (models[i] && models[i].id === chosen) return models[i]
    }
    return null
  }
  readonly property bool on: settingsObj.on !== undefined ? !!settingsObj.on : true
  readonly property string edge: settingsObj.edge === "top" ? "top" : "bottom"
  readonly property var installed: packs.filter(function(pack) { return pack && pack.installed })
  readonly property var usable: {
    if (model) return Array.from(languages)
    var here = []
    for (let i = 0; i < installed.length; i++) {
      const langs = installed[i].languages || []
      for (let j = 0; j < langs.length; j++) here.push(langs[j].code)
    }
    return Array.from(languages).filter(function(code) { return here.indexOf(code) >= 0 })
  }

  signal settingsWanted()
  signal modelAdded()

  function defaultSettings() {
    return {
      languages: ["pt", "en"],
      microphone: "",
      live: true,
      on: true,
      edge: "bottom",
      model: "",
      saveHistory: true,
      historyRetention: "forever"
    }
  }

  function parseSettingsObject(raw) {
    if (raw && raw.trim() !== "") {
      try {
        const parsed = JSON.parse(raw)
        if (parsed && typeof parsed === "object" && !Array.isArray(parsed)) return parsed
      } catch (e) {}
    }
    return defaultSettings()
  }

  function applySettingsText(raw) {
    settingsObj = parseSettingsObject(raw)
  }

  function updateSettings(mutator) {
    settingsFile.update(function(raw) {
      var obj = parseSettingsObject(raw)
      mutator(obj)
      return JSON.stringify(obj, null, 2) + "\n"
    })
  }

  function parseWordsRaw(raw) {
    if (!raw || raw.trim() === "") return []
    try {
      const parsed = JSON.parse(raw)
      if (!Array.isArray(parsed)) return []
      return parsed.filter(function(entry) { return entry && typeof entry.word === "string" })
    } catch (e) {
      return []
    }
  }

  function parseHistoryRaw(raw) {
    if (!raw || raw.trim() === "") return []
    try {
      return Logic.normalizeHistory(JSON.parse(raw)).slice(0, historySize)
    } catch (e) {
      return []
    }
  }

  function applyHistoryText(raw) {
    var loaded = parseHistoryRaw(raw)
    var pruned = Logic.pruneHistory(loaded, historyRetention, Date.now())
    history = pruned
    historyLoaded = true
    if (pruned.length !== loaded.length) {
      historyFile.update(function(freshRaw) {
        var fresh = parseHistoryRaw(freshRaw)
        var freshPruned = Logic.pruneHistory(fresh, historyRetention, Date.now())
        if (freshPruned.length === fresh.length) return null
        return JSON.stringify(freshPruned)
      })
    }
    maybeBackfillDays()
  }

  function applyDaysText(raw, exists) {
    if (!exists || !raw || raw.trim() === "") {
      days = ({})
      daysMissing = true
    } else {
      try {
        days = Logic.normalizeDays(JSON.parse(raw))
        daysMissing = false
      } catch (e) {
        days = ({})
        daysMissing = true
      }
    }
    daysLoaded = true
    maybeBackfillDays()
  }

  function maybeBackfillDays() {
    if (!historyLoaded || !daysLoaded || !daysMissing) return
    daysMissing = false
    if (history.length > 0) {
      daysFile.writeAtomic(JSON.stringify(Logic.daysFromHistory(history)))
    }
  }

  function parseShortcutFileText(raw) {
    var line = String(raw || "").split(/\r?\n/)[0] || ""
    var parts = line.split("+").map(function(p) { return p.trim() }).filter(Boolean)
    var check = Logic.validateShortcutKeys(parts)
    return check.ok ? check.keys : []
  }

  function syncShortcutFromFile() {
    var fromFile = parseShortcutFileText(shortcutFile.text)
    if (fromFile.length > 0) shortcutKeys = fromFile
  }

  function touchCatalogStamp() {
    catalogStamp.writeAtomic(String(Date.now()) + "\n")
  }

  function addWord(word, heard, before) {
    var cleanWord = String(word || "").trim()
    if (!cleanWord) return
    var heardList = Array.isArray(heard) ? heard : []
    wordsFile.update(function(raw) {
      var list = parseWordsRaw(raw)
      var next = list.filter(function(entry) {
        return entry.word !== before && entry.word.toLowerCase() !== cleanWord.toLowerCase()
      }).concat([heardList.length ? { word: cleanWord, heard: heardList } : { word: cleanWord }])
      next.sort(function(a, b) { return a.word.localeCompare(b.word) })
      return JSON.stringify(next, null, 2) + "\n"
    })
  }

  function removeWord(word) {
    wordsFile.update(function(raw) {
      var list = parseWordsRaw(raw)
      var next = list.filter(function(entry) { return entry.word !== word })
      if (next.length === list.length) return null
      return JSON.stringify(next, null, 2) + "\n"
    })
  }

  // Accepts { at, text } (or numeric index as fallback). Re-reads before writing under lock.
  function removeHistory(target) {
    var targetAt = null
    var targetText = null
    if (target && typeof target === "object") {
      targetAt = target.at
      targetText = target.text
    } else if (typeof target === "number" && target >= 0 && target < history.length) {
      targetAt = history[target].at
      targetText = history[target].text
    }
    if (typeof targetAt !== "number" || typeof targetText !== "string") return

    historyFile.update(function(raw) {
      var list = parseHistoryRaw(raw)
      var removed = false
      var next = []
      for (let i = 0; i < list.length; i++) {
        if (!removed && list[i].at === targetAt && list[i].text === targetText) {
          removed = true
          continue
        }
        next.push(list[i])
      }
      if (!removed) return null
      return JSON.stringify(next)
    })
  }

  function clearHistory() {
    historyFile.writeAtomic("[]")
  }

  function setSaveHistory(enabled) {
    updateSettings(function(obj) { obj.saveHistory = !!enabled })
  }

  function setHistoryRetention(retention, nowMs) {
    var next = Logic.validRetention(retention)
    var refNow = nowMs !== undefined ? nowMs : Date.now()
    updateSettings(function(obj) { obj.historyRetention = next })
    historyFile.update(function(raw) {
      var list = parseHistoryRaw(raw)
      var pruned = Logic.pruneHistory(list, next, refNow)
      if (pruned.length === list.length) return null
      return JSON.stringify(pruned)
    })
  }

  function copyText(text) {
    if (!text) return
    if (desktopPlatform) desktopPlatform.copyToClipboard(text)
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
    if (active) error = ""
    updateSettings(function(obj) { obj.on = !!active })
  }

  function setModel(id) {
    updateSettings(function(obj) { obj.model = String(id || "") })
  }

  function setEdge(nextEdge) {
    updateSettings(function(obj) { obj.edge = nextEdge === "top" ? "top" : "bottom" })
  }

  function setLive(active) {
    updateSettings(function(obj) { obj.live = !!active })
  }

  function setShortcut(keys) {
    var validText = Logic.safeLuaShortcut(keys)
    if (!validText || applyShortcutProc.running) return
    shortcutError = ""
    previousShortcutLine = Logic.safeLuaShortcut(shortcutKeys)
    pendingShortcutKeys = Logic.validateShortcutKeys(keys).keys
    shortcutFile.writeAtomic(validText + "\n")
    if (!desktopPlatform || !desktopPlatform.hyprlandActive) {
      shortcutKeys = pendingShortcutKeys
      pendingShortcutKeys = null
      return
    }
    // Whitelisted ASCII tokens only: no quotes, escapes, or arbitrary code.
    applyShortcutProc.start(desktopPlatform.hyprctlPath, ["eval", "o.ditando_atalho(\"" + validText + "\")"])
  }

  function rollbackShortcut() {
    if (previousShortcutLine) shortcutFile.writeAtomic(previousShortcutLine + "\n")
    pendingShortcutKeys = null
    shortcutError = "shortcut-apply"
  }

  function addModel(recipe) {
    if (addingProc.running) return
    recipeError = ""
    lastModelRecipe = recipe
    addingModel = true
    modelPaused = false
    modelProgress = recipe && recipe.url ? 0 : -1
    modelDownloadBytes = 0
    modelDownloadTotal = 0
    modelDownloadRate = 0
    if (!addingProc.start(root.engine, ["add-model"])) {
      addingModel = false
      recipeError = "other"
      return
    }
    addingProc.write(JSON.stringify(recipe) + "\n")
    if (!recipe || !recipe.url) addingProc.closeStdin()
  }

  function pauseModelDownload() {
    if (!addingModel || !addingProc.running) return
    modelPaused = true
    addingProc.write("pause\n")
  }

  function resumeModelDownload() {
    if (!modelPaused || addingModel || !lastModelRecipe) return
    addModel(lastModelRecipe)
  }

  function cancelModelDownload() {
    if (addingModel && addingProc.running) {
      modelPaused = false
      addingProc.write("cancel\n")
      return
    }
    modelPaused = false
    modelProgress = -1
    modelDownloadBytes = 0
    modelDownloadTotal = 0
    modelDownloadRate = 0
    lastModelRecipe = null
  }

  function findModels() {
    if (finderProc.running || !root.engine) return
    findingModels = true
    finderProc.start(root.engine, ["find-models"])
  }

  function removeModel(id) {
    if (settingsObj.model === id) setModel("")
    removalProc.start(root.engine, ["remove-model", id])
  }

  function download(name, language) {
    if (downloading || !root.engine) return
    wanted = language || ""
    downloading = name
    paused = ""
    progress = 0
    downloadBytes = 0
    downloadTotal = 0
    downloadRate = 0
    error = ""
    fetchProc.start(root.engine, ["download", name])
  }

  function pauseDownload() {
    if (!downloading || !fetchProc.running) return
    paused = downloading
    fetchProc.write("pause\n")
  }

  function resumeDownload(name, language) {
    var target = name || paused
    if (!target || downloading) return
    download(target, language !== undefined ? language : wanted)
  }

  function cancelDownload(name) {
    if (downloading && fetchProc.running && (!name || name === downloading)) {
      if (paused === downloading) paused = ""
      fetchProc.write("cancel\n")
      return
    }
    var target = name || paused
    if (!target) return
    if (paused === target) paused = ""
    removalProc.start(root.engine, ["cancel", target])
  }

  function remove(name) {
    removalProc.start(root.engine, ["remove", name])
  }

  function refreshPacks() {
    if (!root.engine) return
    packsProc.start(root.engine, ["packs"])
    suggestProc.start(root.engine, ["suggest"])
  }

  function refreshModels() {
    if (!root.engine) return
    modelsProc.start(root.engine, ["models"])
  }

  function refreshBinds() {
    if (desktopPlatform && desktopPlatform.hyprlandActive) {
      bindsProc.start(desktopPlatform.hyprctlPath, ["binds", "-j"])
    } else {
      syncShortcutFromFile()
    }
  }

  function refresh() {
    refreshPacks()
    refreshModels()
    findModels()
    refreshBinds()
    if (microphoneSource) microphoneSource.refresh()
  }

  Component.onCompleted: {
    applySettingsText(settingsFile.text)
    words = parseWordsRaw(wordsFile.text)
    applyHistoryText(historyFile.text)
    applyDaysText(daysFile.text, daysFile.exists)
    syncShortcutFromFile()
    refresh()
  }

  WatchedFile {
    id: settingsFile
    path: root.home + "/.config/ditando/settings.json"
    onChanged: root.applySettingsText(text)
  }

  WatchedFile {
    id: wordsFile
    path: root.home + "/.config/ditando/words.json"
    onChanged: root.words = root.parseWordsRaw(text)
  }

  WatchedFile {
    id: historyFile
    path: root.home + "/.local/state/ditando/history.json"
    ownerOnly: true
    onChanged: root.applyHistoryText(text)
  }

  WatchedFile {
    id: daysFile
    path: root.home + "/.local/state/ditando/days.json"
    onChanged: root.applyDaysText(text, exists)
  }

  WatchedFile {
    id: shortcutFile
    path: root.home + "/.config/ditando/shortcut"
    onChanged: if (!desktopPlatform || !desktopPlatform.hyprlandActive) root.syncShortcutFromFile()
  }

  WatchedFile {
    id: catalogStamp
    path: root.home + "/.local/state/ditando/catalog.stamp"
  }

  // Watch external additions/removals in ~/.config/ditando/models (e.g. CLI agent).
  WatchedFile {
    id: modelsDir
    path: root.home + "/.config/ditando/models"
    directory: true
    onChanged: root.refreshModels()
  }

  WatchedFile {
    id: packsDir
    path: root.home + "/.local/share/ditando/models"
    directory: true
    onChanged: root.refreshPacks()
  }

  ProcessRunner {
    id: applyShortcutProc
    onFinished: function(code, crashed) {
      if (code !== 0 || crashed) root.rollbackShortcut()
      root.refreshBinds()
    }
  }

  ProcessRunner {
    id: bindsProc
    onFinished: function(code, crashed, out) {
      if (code === 0 && !crashed) {
        try {
          const parsed = JSON.parse(out)
          root.binds = Array.isArray(parsed) ? parsed : []
          root.shortcutKeys = Logic.shortcutKeysFrom(root.binds)
        } catch (e) {
          root.binds = []
          root.shortcutKeys = []
        }
      }
      if (root.pendingShortcutKeys !== null) {
        if (!Logic.equalShortcutKeys(root.shortcutKeys, root.pendingShortcutKeys)) {
          root.rollbackShortcut()
        } else {
          root.pendingShortcutKeys = null
          root.shortcutError = ""
        }
      }
    }
  }

  ProcessRunner {
    id: packsProc
    onFinished: function(code, crashed, out) {
      if (code !== 0 || crashed) return
      try {
        const parsed = JSON.parse(out)
        if (Array.isArray(parsed)) root.packs = parsed
      } catch (e) {}
    }
  }

  ProcessRunner {
    id: suggestProc
    onFinished: function(code, crashed, out) {
      if (code !== 0 || crashed) return
      try { root.suggested = JSON.parse(out) } catch (e) { root.suggested = null }
    }
  }

  ProcessRunner {
    id: modelsProc
    onFinished: function(code, crashed, out) {
      if (code !== 0 || crashed) return
      try {
        const parsed = JSON.parse(out)
        if (Array.isArray(parsed)) root.models = parsed
      } catch (e) {}
    }
  }

  ProcessRunner {
    id: finderProc
    onFinished: function(code, crashed, out) {
      root.findingModels = false
      if (code !== 0 || crashed) {
        root.foundModels = []
        return
      }
      try {
        const parsed = JSON.parse(out)
        root.foundModels = Array.isArray(parsed) ? parsed : []
      } catch (e) {
        root.foundModels = []
      }
    }
  }

  ProcessRunner {
    id: addingProc
    onLineRead: function(line) {
      var message
      try { message = JSON.parse(line) } catch (e) { return }
      if (message.type === "progress") {
        root.modelProgress = message.value
        if (message.bytes !== undefined) root.modelDownloadBytes = message.bytes
        if (message.total !== undefined) root.modelDownloadTotal = message.total
        if (message.rate !== undefined) root.modelDownloadRate = message.rate
      } else if (message.type === "paused") {
        root.modelPaused = true
        if (message.bytes !== undefined) root.modelDownloadBytes = message.bytes
        if (message.total !== undefined) root.modelDownloadTotal = message.total
      } else if (message.type === "cancelled") {
        root.modelPaused = false
        root.modelProgress = -1
        root.modelDownloadBytes = 0
        root.modelDownloadTotal = 0
        root.modelDownloadRate = 0
        root.lastModelRecipe = null
      } else if (message.type === "added") {
        root.modelPaused = false
        root.lastModelRecipe = null
        root.setModel(message.id)
        root.touchCatalogStamp()
        root.modelAdded()
      } else {
        const known = [
          "recipe", "audio", "open-key", "model-file", "https-only",
          "not-model-link", "download", "no-space", "missing-program"
        ]
        root.recipeError = known.indexOf(message.code) >= 0 ? message.code : "other"
      }
    }
    onFinished: function(code) {
      root.addingModel = false
      root.modelDownloadRate = 0
      if (code === 0 || !root.modelPaused) {
        root.modelProgress = -1
      }
      root.refreshModels()
      root.findModels()
    }
  }

  ProcessRunner {
    id: fetchProc
    onLineRead: function(line) {
      var message
      try { message = JSON.parse(line) } catch (e) { return }
      if (message.type === "progress") {
        root.progress = message.value
        if (message.bytes !== undefined) root.downloadBytes = message.bytes
        if (message.total !== undefined) root.downloadTotal = message.total
        if (message.rate !== undefined) root.downloadRate = message.rate
      } else if (message.type === "paused") {
        root.paused = root.downloading
        if (message.bytes !== undefined) root.downloadBytes = message.bytes
        if (message.total !== undefined) root.downloadTotal = message.total
      } else if (message.type === "cancelled") {
        root.paused = ""
        root.progress = 0
        root.downloadBytes = 0
        root.downloadTotal = 0
        root.downloadRate = 0
      } else if (message.type === "error") {
        root.error = message.code || "other"
      }
    }
    onFinished: function(code) {
      root.downloading = ""
      root.downloadRate = 0
      if (code === 0) {
        root.paused = ""
        if (root.wanted) root.setLanguage(root.wanted, true)
        root.touchCatalogStamp()
      }
      root.refreshPacks()
    }
  }

  ProcessRunner {
    id: removalProc
    onFinished: function() {
      root.touchCatalogStamp()
      root.refreshPacks()
      root.refreshModels()
    }
  }
}
