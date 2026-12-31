import QtQuick
import "../ui/Logic.js" as Logic

QtObject {
  id: root

  property string phase: "idle"
  property bool on: true
  property bool live: true
  property bool saveHistory: true
  property string historyRetention: "forever"
  property string version: "0.1.0"
  property string engine: ""
  property int historyDiskWrites: 0
  property string edge: "bottom"
  property string microphone: "alsa_input.usb-shure-mv7"
  property var microphones: [
    { name: "alsa_input.usb-shure-mv7", description: "Shure MV7 USB" },
    { name: "alsa_input.pci-built-in", description: "Microfone Interno" },
    { name: "alsa_input.usb-webcam", description: "Webcam C920" }
  ]
  property var shortcutKeys: ["ALT", "SPACE"]
  property string shortcutError: ""
  property var binds: [
    { modmask: 8, key: "SPACE", submap: "", description: "Ditado (Ditando)" },
    { modmask: 64, key: "RETURN", submap: "", description: "Terminal" },
    { modmask: 64, key: "B", submap: "", description: "Navegador" }
  ]
  readonly property string shortcut: Logic.formatShortcut(shortcutKeys, function(k) {
    return k === "space" ? "Espaço" : k
  })

  property var languages: ["pt", "en"]
  property string modelId: ""
  property var models: [
    { id: "whisper-local", name: "Whisper Local", here: true },
    { id: "groq-whisper", name: "Servidor Groq", here: false }
  ]
  readonly property var model: models.find(function(m) { return m.id === modelId }) || null
  property var foundModels: [
    {
      name: "whisper-tiny-Q4_K_M",
      detail: "whisper · 44 MB",
      kind: "file",
      recipe: { name: "whisper-tiny-Q4_K_M", file: "/home/user/models/whisper-tiny-Q4_K_M.gguf" }
    },
    {
      name: "Servidor Local (Porta 8000)",
      detail: "http://127.0.0.1:8000 · Neste Computador",
      kind: "server",
      recipe: { name: "Servidor Local", run: "http://127.0.0.1:8000", model: "whisper-1", key: "" }
    }
  ]
  property bool findingModels: false
  property bool addingModel: false
  property real modelProgress: -1
  property double modelDownloadBytes: 0
  property double modelDownloadTotal: 0
  property double modelDownloadRate: 0
  property bool modelPaused: false
  property string recipeError: ""

  property var words: [
    { word: "Fair Value Gap", heard: ["fair velho garp", "fer value gap"] },
    { word: "Nasdaq" },
    { word: "OpenDitando", heard: ["open de tando", "opem ditando"] },
    { word: "Quickshell", heard: ["quick shell"] }
  ]

  property var packs: [
    {
      id: "tinyasr-en-es-it-pt",
      file: "en-es-it-pt.tzf",
      installed: true,
      state: "ready",
      downloaded: 32000000,
      bytes: 32000000,
      languages: [{ code: "pt" }, { code: "en" }, { code: "es" }, { code: "it" }]
    },
    { id: "tinyasr-fr", file: "fr.tzf", installed: false, state: "missing", downloaded: 0, bytes: 38000000, languages: [{ code: "fr" }] },
    { id: "tinyasr-de", file: "de.tzf", installed: false, state: "partial", downloaded: 14200000, bytes: 41000000, languages: [{ code: "de" }] },
    { id: "tinyasr-ja", file: "ja.tzf", installed: false, state: "missing", downloaded: 0, bytes: 49000000, languages: [{ code: "ja" }] },
    { id: "tinyasr-zh", file: "zh.tzf", installed: false, state: "missing", downloaded: 0, bytes: 54000000, languages: [{ code: "zh" }] },
    { id: "tinyasr-ko", file: "ko.tzf", installed: false, state: "missing", downloaded: 0, bytes: 44000000, languages: [{ code: "ko" }] }
  ]
  property var suggested: ({
    id: "tinyasr-en-es-it-pt",
    file: "en-es-it-pt.tzf",
    language: "pt",
    languages: ["pt"],
    multiple: false,
    size: 32000000,
    total_size: 38000000,
    state: "missing",
    downloaded: 0
  })

  readonly property var installed: packs.filter(function(p) { return p.installed })
  readonly property var usable: {
    if (model) return Array.from(languages)
    var here = []
    var i = 0
    var j = 0
    for (i = 0; i < installed.length; i++)
      for (j = 0; j < installed[i].languages.length; j++) here.push(installed[i].languages[j].code)
    return Array.from(languages).filter(function(code) { return here.indexOf(code) >= 0 })
  }

  property string downloading: ""
  property string paused: ""
  property real progress: 0
  property double downloadBytes: 0
  property double downloadTotal: 0
  property double downloadRate: 0

  property var history: []
  property var days: ({})

  property string lastCopied: ""
  property var lastAddedRecipe: null
  property string lastAction: ""

  signal modelAdded()
  signal settingsWanted()

  function setOn(v) { on = v }
  function setLive(v) { live = v }
  function setSaveHistory(v) { saveHistory = !!v }
  function setHistoryRetention(retention, nowMs) {
    var next = Logic.validRetention(retention)
    historyRetention = next
    var refNow = nowMs !== undefined ? nowMs : new Date(2026, 11, 31, 15, 0, 0, 0).getTime()
    var pruned = Logic.pruneHistory(history, next, refNow)
    if (pruned.length !== history.length) {
      history = pruned
      historyDiskWrites += 1
    }
  }
  function recordDictation(text, atMs, seconds) {
    if (!text) return
    var entry = { text: text, at: atMs, seconds: seconds || 0 }
    if (saveHistory) {
      history = Logic.pruneHistory([entry].concat(history), historyRetention, atMs)
      historyDiskWrites += 1
    }
    days = Logic.recordDay(days, entry)
  }
  function setEdge(v) { edge = v }
  function setMicrophone(v) { microphone = v }
  function setShortcut(keys) {
    var check = Logic.validateShortcutKeys(keys)
    if (!check.ok) return
    shortcutError = ""
    shortcutKeys = check.keys
  }
  function setModel(id) { modelId = id }
  function setLanguage(code, active) {
    var next = Array.from(languages).filter(function(c) { return c !== code })
    languages = active ? next.concat([code]) : next
  }
  function addWord(word, heard, before) {
    words = words.filter(function(e) { return e.word !== before && e.word.toLowerCase() !== word.toLowerCase() })
      .concat([heard.length ? { word: word, heard: heard } : { word: word }])
      .sort(function(a, b) { return a.word.localeCompare(b.word) })
  }
  function removeWord(word) {
    words = words.filter(function(e) { return e.word !== word })
  }
  function findModels() {
    lastAction = "findModels"
  }
  function addModel(recipe) {
    lastAddedRecipe = recipe
    lastAction = "addModel"
    if (recipe && recipe.url) {
      addingModel = true
      modelPaused = false
      modelProgress = 0.42
      modelDownloadBytes = 18500000
      modelDownloadTotal = 44000000
      modelDownloadRate = 1800000
      return
    }
    var id = "custom-" + (models.length + 1)
    models = models.concat([{ id: id, name: recipe.name, here: !Logic.isServerRun(recipe.run || "") }])
    modelId = id
    modelAdded()
  }
  function pauseModelDownload() {
    lastAction = "pauseModel"
    addingModel = false
    modelPaused = true
    modelDownloadRate = 0
  }
  function resumeModelDownload() {
    lastAction = "resumeModel"
    addingModel = true
    modelPaused = false
    modelDownloadRate = 1800000
  }
  function cancelModelDownload() {
    lastAction = "cancelModel"
    addingModel = false
    modelPaused = false
    modelProgress = -1
    modelDownloadBytes = 0
    modelDownloadTotal = 0
    modelDownloadRate = 0
  }
  function removeModel(id) {
    if (modelId === id) modelId = ""
    models = models.filter(function(m) { return m.id !== id })
  }
  function download(file, code) {
    if (downloading) return
    lastAction = "download:" + file
    downloading = file
    paused = ""
    progress = 0.679
    downloadBytes = 25800000
    downloadTotal = 38000000
    downloadRate = 1020000
  }
  function pauseDownload() {
    if (!downloading) return
    lastAction = "pause:" + downloading
    paused = downloading
    downloading = ""
    downloadRate = 0
  }
  function resumeDownload(file, code) {
    if (downloading) return
    var target = file || paused
    if (!target) return
    lastAction = "resume:" + target
    downloading = target
    paused = ""
    downloadRate = 1200000
  }
  function cancelDownload(file) {
    var target = file || downloading || paused
    lastAction = "cancel:" + target
    if (downloading === target) downloading = ""
    if (paused === target) paused = ""
    progress = 0
    downloadBytes = 0
    downloadTotal = 0
    downloadRate = 0
    packs = packs.map(function(p) {
      if (Logic.packMatches(p, target)) {
        return { id: p.id, file: p.file, installed: p.installed, state: "missing", downloaded: 0, bytes: p.bytes, languages: p.languages }
      }
      return p
    })
  }
  function remove(file) {
    packs = packs.map(function(p) {
      return p.file === file ? ({ id: p.id, file: p.file, installed: false, state: "missing", downloaded: 0, bytes: p.bytes, languages: p.languages }) : p
    })
  }
  function removeHistory(entry) {
    if (!entry || typeof entry !== "object") return
    var idx = history.findIndex(function(h) { return h && h.at === entry.at && h.text === entry.text })
    if (idx < 0) return
    history = history.slice(0, idx).concat(history.slice(idx + 1))
  }
  function clearHistory() { history = [] }
  function copyText(text) { lastCopied = text }

  function populateSample(nowMs) {
    downloading = ""
    paused = ""
    saveHistory = true
    historyRetention = "forever"
    historyDiskWrites = 0
    shortcutKeys = ["ALT", "SPACE"]
    shortcutError = ""
    microphone = "alsa_input.usb-shure-mv7"
    microphones = [
      { name: "alsa_input.usb-shure-mv7", description: "Shure MV7 USB" },
      { name: "alsa_input.pci-built-in", description: "Microfone Interno" },
      { name: "alsa_input.usb-webcam", description: "Webcam C920" }
    ]
    progress = 0
    downloadBytes = 0
    downloadTotal = 0
    downloadRate = 0
    addingModel = false
    modelPaused = false
    modelProgress = -1
    modelId = ""
    models = [
      { id: "whisper-local", name: "Whisper Local", here: true },
      { id: "groq-whisper", name: "Servidor Groq", here: false }
    ]
    foundModels = [
      {
        name: "whisper-tiny-Q4_K_M",
        detail: "whisper · 44 MB",
        kind: "file",
        recipe: { name: "whisper-tiny-Q4_K_M", file: "/home/user/models/whisper-tiny-Q4_K_M.gguf" }
      },
      {
        name: "Servidor Local (Porta 8000)",
        detail: "http://127.0.0.1:8000 · Neste Computador",
        kind: "server",
        recipe: { name: "Servidor Local", run: "http://127.0.0.1:8000", model: "whisper-1", key: "" }
      }
    ]
    words = [
      { word: "Fair Value Gap", heard: ["fair velho garp", "fer value gap"] },
      { word: "Nasdaq" },
      { word: "OpenDitando", heard: ["open de tando", "opem ditando"] },
      { word: "Quickshell", heard: ["quick shell"] }
    ]

    packs = [
      { id: "tinyasr-en-es-it-pt", file: "en-es-it-pt.tzf", installed: true, state: "ready", downloaded: 32000000, bytes: 32000000, languages: [{ code: "pt" }, { code: "en" }, { code: "es" }, { code: "it" }] },
      { id: "tinyasr-fr", file: "fr.tzf", installed: false, state: "missing", downloaded: 0, bytes: 38000000, languages: [{ code: "fr" }] },
      { id: "tinyasr-de", file: "de.tzf", installed: false, state: "partial", downloaded: 14200000, bytes: 41000000, languages: [{ code: "de" }] },
      { id: "tinyasr-ja", file: "ja.tzf", installed: false, state: "missing", downloaded: 0, bytes: 49000000, languages: [{ code: "ja" }] },
      { id: "tinyasr-zh", file: "zh.tzf", installed: false, state: "missing", downloaded: 0, bytes: 54000000, languages: [{ code: "zh" }] },
      { id: "tinyasr-ko", file: "ko.tzf", installed: false, state: "missing", downloaded: 0, bytes: 44000000, languages: [{ code: "ko" }] }
    ]

    var today = Logic.parseDayKey(Logic.localDayKey(nowMs))
    var map = {}
    var offset = 0
    for (offset = 0; offset < 365; offset++) {
      var d = Logic.addDays(today, -offset)
      var key = Logic.localDayKey(d.getTime())
      var hash = ((offset * 37 + 13) % 29)
      if (hash < 11) continue
      var count = 1 + (hash % 8)
      var wordsCount = count * (18 + ((offset * 19) % 55))
      var secs = Math.round((wordsCount / (115 + (hash % 35))) * 60 * 10) / 10
      map[key] = { count: count, words: wordsCount, seconds: secs, timed: wordsCount }
    }
    days = map

    var yest = Logic.addDays(today, -1)
    var old1 = Logic.addDays(today, -4)
    var old2 = Logic.addDays(today, -12)

    function atHour(dateObj, h, m) {
      return new Date(dateObj.getFullYear(), dateObj.getMonth(), dateObj.getDate(), h, m, 0, 0).getTime()
    }

    var longParagraph =
      "A reunião de alinhamento hoje cedo deixou bem claro o que precisamos entregar até sexta-feira. " +
      "Primeiro, o fluxo principal do OpenDitando precisa abrir rápido, sem pesar na memória quando a janela está fechada, " +
      "mantendo o TinyASR funcionando offline logo depois da instalação para quem não quer configurar nada. " +
      "Segundo, cada ditado agora guarda o tempo falado em segundos e os números diários ficam separados do texto, " +
      "assim dá para apagar uma anotação sensível sem perder o histórico de palavras do ano inteiro.\n\n" +
      "Também combinamos de revisar o comportamento em telas menores de 760 pixels de largura, garantindo que o gráfico de " +
      "atividade anual com todas as semanas do ano, os botões de copiar e apagar e o campo de busca continuem confortáveis " +
      "de ler sem cortar nenhuma palavra nem criar barras horizontais desnecessárias. Por fim, vamos testar o filtro de busca " +
      "com a tecla barra, a contagem de palavras em chinês e japonês sem espaços e a troca de microfone direto no topo da tela."

    history = [
      { text: "Enviar o rascunho atualizado da apresentação antes das três horas e confirmar o horário da call de amanhã.", at: atHour(today, 14, 32), seconds: 8.4 },
      { text: longParagraph, at: atHour(today, 11, 15), seconds: 68.5 },
      { text: "Lembrar de revisar as palavras personalizadas do glossário: OpenDitando, Quickshell e Nasdaq.", at: atHour(today, 9, 4), seconds: 5.2 },
      { text: "O áudio do microfone USB ficou bem mais limpo depois que aproximei o braço articulado da mesa.", at: atHour(yest, 18, 47), seconds: 7.1 },
      { text: "Fechar a revisão da branch principal e rodar os testes automáticos antes de liberar a versão nova.", at: atHour(yest, 10, 22), seconds: 6.8 },
      { text: "Comprar café em grãos, filtro de papel e leite de aveia na volta para casa.", at: atHour(old1, 17, 5), seconds: 4.5 },
      { text: "Anotação antiga sem campo seconds para testar compatibilidade com o formato anterior.", at: atHour(old2, 15, 10) }
    ]
  }

  function populateEmpty() {
    populateSample(new Date(2026, 11, 31, 15, 0, 0, 0).getTime())
    days = ({})
    history = []
    words = []
    models = []
    modelId = ""
    foundModels = []
  }

  function populateFirstUse() {
    populateEmpty()
    packs = [
      { id: "tinyasr-en-es-it-pt", file: "en-es-it-pt.tzf", installed: false, state: "missing", downloaded: 0, bytes: 32000000, languages: [{ code: "pt" }, { code: "en" }, { code: "es" }, { code: "it" }] },
      { id: "tinyasr-fr", file: "fr.tzf", installed: false, state: "missing", downloaded: 0, bytes: 38000000, languages: [{ code: "fr" }] }
    ]
    suggested = {
      id: "tinyasr-en-es-it-pt",
      file: "en-es-it-pt.tzf",
      language: "pt",
      languages: ["pt"],
      multiple: false,
      size: 32000000,
      total_size: 38000000,
      state: "missing",
      downloaded: 0
    }
  }
}
