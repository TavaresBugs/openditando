import QtQuick
import QtQuick.Window
import "../ui" as WindowUi

// Offscreen screenshot harness for obra/junto (approved dark visual):
// Captures every page and key interaction state at 1100x720 and 760x600.
Window {
  id: win

  width: 1100
  height: 720
  visible: true
  color: mockTheme.bg

  readonly property string outDir: "/home/jhontavares/.config/orca/chat-scratch/9080d89cfeae7ce83fc17da964a0f7db/obra/texto/ref/qml"
  readonly property double fixedNow: new Date(2026, 11, 31, 15, 0, 0, 0).getTime()

  function findByObjectName(parent, name) {
    if (!parent) return null
    if (parent.objectName === name) return parent
    var kids = parent.children || []
    for (var i = 0; i < kids.length; i++) {
      var found = findByObjectName(kids[i], name)
      if (found) return found
    }
    return null
  }

  MockTheme { id: mockTheme }
  MockService { id: mockService }

  WindowUi.App {
    id: app
    anchors.fill: parent
    theme: mockTheme
    service: mockService
    nowMs: win.fixedNow
  }

  function resetAll() {
    mockService.populateSample(win.fixedNow)
    var hp = findByObjectName(app, "homePage")
    if (hp) {
      hp.expandedKey = ""
      hp.closePopups()
      findByObjectName(hp, "historySearch").text = ""
      findByObjectName(hp, "yearHeatmap").hoveredIndex = -1
    }
    var sp = findByObjectName(app, "settingsPage")
    if (sp) sp.closePopups()
    var mp = findByObjectName(app, "modelsPage")
    if (mp) {
      mp.languagesOpen = false
      mp.formatsOpen = false
      if (mp.children[0] && mp.children[0].contentY !== undefined) mp.children[0].contentY = 0
    }
    var wp = findByObjectName(app, "wordsPage")
    if (wp) wp.resetForm()
  }

  property int stepIndex: 0
  property var steps: [
    // 1. Início 1100x720
    { name: "inicio-1100x720.png", w: 1100, h: 720, setup: function() {
      win.resetAll()
      app.navigate("home", false)
    }},
    // 2. Início 760x600 (compact icon rail)
    { name: "inicio-760x600.png", w: 760, h: 600, setup: function() {
      win.resetAll()
      app.navigate("home", false)
    }},
    // 3. Início: expanded dictation + heatmap glass tip
    { name: "inicio-aberto-1100x720.png", w: 1100, h: 720, setup: function() {
      win.resetAll()
      app.navigate("home", false)
      var hp = win.findByObjectName(app, "homePage")
      hp.expandedKey = mockService.history[1].at + "_1"
      var hm = win.findByObjectName(hp, "yearHeatmap")
      hm.hoveredIndex = hm.grid.cells.findIndex(function(c, i) { return !c.future && c.count > 0 && i > 200 })
    }},
    // 4. Início: microphone select open (Liquid Glass popup)
    { name: "inicio-select-1100x720.png", w: 1100, h: 720, setup: function() {
      win.resetAll()
      app.navigate("home", false)
      var hp = win.findByObjectName(app, "homePage")
      win.findByObjectName(hp, "homeMicSelect").openPopup()
    }},
    // 5. Atalho: gravando (floating Liquid Glass box under capsule)
    { name: "atalho-gravando-1100x720.png", w: 1100, h: 720, setup: function() {
      win.resetAll()
      app.navigate("home", false)
      var hp = win.findByObjectName(app, "homePage")
      win.findByObjectName(hp, "homeShortcutControl").beginRecording()
    }},
    // 6. Atalho: conflito ("Atalho já em uso: Terminal.")
    { name: "atalho-conflito-1100x720.png", w: 1100, h: 720, setup: function() {
      win.resetAll()
      app.navigate("home", false)
      var hp = win.findByObjectName(app, "homePage")
      var sc = win.findByObjectName(hp, "homeShortcutControl")
      sc.beginRecording()
      sc.applyKeys(["SUPER", "RETURN"])
    }},
    // 7. Início: primeiro uso (1100x720)
    { name: "inicio-primeiro-uso-1100x720.png", w: 1100, h: 720, setup: function() {
      win.resetAll()
      mockService.populateFirstUse()
      app.navigate("home", false)
    }},
    // 8. Início: primeiro uso (760x600)
    { name: "inicio-primeiro-uso-760x600.png", w: 760, h: 600, setup: function() {
      win.resetAll()
      mockService.populateFirstUse()
      app.navigate("home", false)
    }},
    // 9. Palavras 1100x720
    { name: "palavras-1100x720.png", w: 1100, h: 720, setup: function() {
      win.resetAll()
      app.navigate("words", false)
    }},
    // 10. Palavras 760x600
    { name: "palavras-760x600.png", w: 760, h: 600, setup: function() {
      win.resetAll()
      app.navigate("words", false)
    }},
    // 11. Palavras editando ("Como costuma sair errado")
    { name: "palavras-editando-1100x720.png", w: 1100, h: 720, setup: function() {
      win.resetAll()
      app.navigate("words", false)
      win.findByObjectName(app, "wordsPage").startEdit(mockService.words[0])
    }},
    // 12. Modelos fechado 1100x720
    { name: "modelos-fechado-1100x720.png", w: 1100, h: 720, setup: function() {
      win.resetAll()
      app.navigate("models", false)
    }},
    // 13. Modelos 760x600
    { name: "modelos-760x600.png", w: 760, h: 600, setup: function() {
      win.resetAll()
      app.navigate("models", false)
    }},
    // 14. Modelos idiomas aberto 1100x720
    { name: "modelos-aberto-1100x720.png", w: 1100, h: 720, setup: function() {
      win.resetAll()
      app.navigate("models", true)
    }},
    // 15. Modelos idiomas baixando 1100x720
    { name: "modelos-baixando-1100x720.png", w: 1100, h: 720, setup: function() {
      win.resetAll()
      mockService.download("fr.tzf", "fr")
      app.navigate("models", true)
      var mp = win.findByObjectName(app, "modelsPage")
      mp.children[0].contentY = 240
    }},
    // 16. Configurações 1100x720
    { name: "config-1100x720.png", w: 1100, h: 720, setup: function() {
      win.resetAll()
      app.navigate("settings", false)
    }},
    // 17. Configurações 760x600
    { name: "config-760x600.png", w: 760, h: 600, setup: function() {
      win.resetAll()
      app.navigate("settings", false)
    }},
    // 18. Configurações: confirmação de retenção mais curta
    { name: "config-retencao-confirm-1100x720.png", w: 1100, h: 720, setup: function() {
      win.resetAll()
      app.navigate("settings", false)
      win.findByObjectName(app, "settingsPage").requestRetention("1w")
    }}
  ]

  function runNext() {
    if (stepIndex >= steps.length) {
      console.log("ALL_SCREENSHOTS_DONE:" + steps.length)
      Qt.quit()
      return
    }
    var step = steps[stepIndex]
    win.width = step.w
    win.height = step.h
    step.setup()
    grabDelay.restart()
  }

  Timer {
    id: grabDelay
    interval: 180
    onTriggered: {
      var step = win.steps[win.stepIndex]
      var path = win.outDir + "/" + step.name
      app.grabToImage(function(result) {
        var ok = result.saveToFile(path)
        console.log((ok ? "SAVED:" : "FAILED:") + path)
        win.stepIndex += 1
        win.runNext()
      })
    }
  }

  Component.onCompleted: Qt.callLater(runNext)
}
