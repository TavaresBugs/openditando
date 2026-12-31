import QtQuick
import QtTest
import "../ui" as WindowUi
import "../ui/Logic.js" as Logic

Item {
  id: harness
  width: 1100
  height: 720

  readonly property double fixedNow: new Date(2026, 11, 31, 15, 0, 0, 0).getTime()

  MockTheme { id: mockTheme }
  MockService { id: mockService }

  WindowUi.App {
    id: app
    anchors.fill: parent
    theme: mockTheme
    service: mockService
    nowMs: harness.fixedNow
  }

  Loader {
    id: lazyLoader
    active: false
  }

  TestCase {
    name: "OpenDitandoJuntoTests"
    when: windowShown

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

    function countByObjectNames(parent, names) {
      if (!parent) return 0
      var count = names.indexOf(parent.objectName) >= 0 ? 1 : 0
      var kids = parent.children || []
      for (var i = 0; i < kids.length; i++) {
        count += countByObjectNames(kids[i], names)
      }
      return count
    }

    function init() {
      harness.width = 1100
      harness.height = 720
      mockService.populateSample(harness.fixedNow)
      app.navigate("home", false)
      var hp = findByObjectName(app, "homePage")
      if (hp) {
        hp.expandedKey = ""
        hp.closePopups()
        var sf = findByObjectName(hp, "historySearch")
        if (sf) sf.text = ""
        var hl = findByObjectName(hp, "historyList")
        if (hl) hl.contentY = hl.originY
      }
      var mp = findByObjectName(app, "modelsPage")
      if (mp) {
        mp.languagesOpen = false
        mp.formatsOpen = false
        var mt = findByObjectName(mp, "modelTargetInput")
        if (mt) mt.text = ""
      }
      var sp = findByObjectName(app, "settingsPage")
      if (sp) sp.closePopups()
      var wp = findByObjectName(app, "wordsPage")
      if (wp) wp.resetForm()
      app.forceActiveFocus()
      wait(20)
    }

    function test_theme_dark_only_and_inter_font() {
      compare(mockTheme.bg.toString(), "#0d0d0f")
      compare(mockTheme.accent.toString(), "#c6613f")
      compare(mockTheme.fontFamily, "Inter")
    }

    function test_sidebar_navigation_compact_and_languages_redirect() {
      compare(findByObjectName(app, "nav_languages"), null)
      verify(findByObjectName(app, "nav_home") !== null)
      verify(findByObjectName(app, "nav_words") !== null)
      verify(findByObjectName(app, "nav_models") !== null)
      verify(findByObjectName(app, "nav_settings") !== null)

      // Compact icon-only sidebar at <= 760px
      harness.width = 760
      harness.height = 600
      wait(20)
      verify(app.compact)
      compare(findByObjectName(app, "sidebar").width, 58)

      harness.width = 1100
      harness.height = 720
      wait(20)
      verify(!app.compact)
      compare(findByObjectName(app, "sidebar").width, 188)

      // Any link/IPC to "languages" opens Modelos with TinyASR languages drawer open
      app.navigate("languages", false)
      wait(20)
      compare(app.page, "models")
      verify(findByObjectName(app, "modelsPage").languagesOpen)
    }

    function test_models_tinyasr_drawer_download_and_formats() {
      mouseClick(findByObjectName(app, "nav_models"))
      wait(20)
      var mp = findByObjectName(app, "modelsPage")
      verify(!mp.languagesOpen)
      verify(findByObjectName(mp, "tinyAsrLanguagesSummary").text.indexOf("Português") >= 0)

      // Formatting of found models normalizes lowercase engine detail & local server label
      var tr = function(k) { return mockTheme.t(k) }
      compare(Logic.formatFoundModelName("Local server (:8000)", tr), "Servidor Local (Porta 8000)")
      compare(Logic.formatFoundModelDetail("whisper · 44 MB", tr), "Whisper · 44 MB")
      compare(Logic.deriveModelName("https://example.com/ggml-large-v3.bin"), "ggml-large-v3")

      // Open TinyASR languages in place
      mouseClick(findByObjectName(mp, "tinyAsrLanguagesToggle"))
      wait(20)
      verify(mp.languagesOpen)
      verify(findByObjectName(mp, "tinyAsrLanguagesDrawer").visible)

      // When another model is active, show live-text note inside TinyASR languages
      mockService.setModel("whisper-local")
      wait(20)
      verify(findByObjectName(mp, "tinyAsrLiveNote").visible)

      // Start downloading French -> other Baixar controls disable cleanly while one runs
      mockService.download("fr.tzf", "fr")
      wait(20)
      var frBtn = findByObjectName(mp, "downloadPackButton_fr")
      var jaBtn = findByObjectName(mp, "downloadPackButton_ja")
      verify(frBtn !== null)
      compare(frBtn.status, "downloading")
      verify(jaBtn !== null)
      verify(!jaBtn.enabled)

      // Pause and cancel (re-query delegate after model refresh)
      mockService.pauseDownload()
      wait(20)
      frBtn = findByObjectName(mp, "downloadPackButton_fr")
      verify(frBtn !== null)
      compare(frBtn.status, "paused")
      mockService.cancelDownload("fr.tzf")
      wait(20)
      frBtn = findByObjectName(mp, "downloadPackButton_fr")
      verify(frBtn !== null)
      compare(frBtn.status, "idle")

      // Close languages drawer and test "Ver Formatos" toggle
      mp.languagesOpen = false
      wait(20)
      verify(!findByObjectName(mp, "formatsDetailText").visible)
      mp.children[0].contentY = Math.max(0, mp.children[0].contentHeight - mp.children[0].height)
      wait(20)
      mouseClick(findByObjectName(mp, "formatsToggle"))
      wait(20)
      verify(findByObjectName(mp, "formatsDetailText").visible)
    }

    function test_shortcut_floating_popover_home_and_settings() {
      // Pure whitelist & hostile input checks + RETURN -> Enter
      compare(Logic.safeLuaShortcut(["ALT", "SPACE"]), "ALT + SPACE")
      compare(Logic.safeLuaShortcut(["F9"]), "F9")
      compare(Logic.safeLuaShortcut(["SHIFT", "A"]), "")
      compare(Logic.safeLuaShortcut(["A"]), "")
      compare(Logic.safeLuaShortcut(['ALT + SPACE"); os.execute("id")']), "")
      compare(Logic.findShortcutConflict(["SUPER", "RETURN"], mockService.binds), "Terminal")
      compare(Logic.findShortcutConflict(["SUPER", "ALT", "SPACE"], mockService.binds), "")
      compare(Logic.formatShortcutKey("RETURN", function(k) { return mockTheme.t(k) }), "Enter")

      var hp = findByObjectName(app, "homePage")
      var sc = findByObjectName(hp, "homeShortcutControl")
      verify(!app.recordingShortcut)
      var topRowHeightBefore = sc.parent.parent.height

      // Click shortcut capsule -> opens floating UiGlass popover without moving page layout
      mouseClick(findByObjectName(sc, "editShortcutButton"))
      wait(20)
      verify(sc.recording)
      verify(app.recordingShortcut)
      verify(findByObjectName(hp, "shortcutPopover") !== null)
      compare(sc.parent.parent.height, topRowHeightBefore)

      // Shift + plain letter refused
      keyClick(Qt.Key_A, Qt.ShiftModifier)
      wait(20)
      compare(sc.validationReason, "shift-letter")
      verify(!findByObjectName(hp, "saveShortcutButton").enabled)

      // Plain letter without modifier refused
      keyClick(Qt.Key_D, Qt.NoModifier)
      wait(20)
      compare(sc.validationReason, "need-mod")
      verify(!findByObjectName(hp, "saveShortcutButton").enabled)

      // Function key alone accepted
      keyClick(Qt.Key_F9, Qt.NoModifier)
      wait(20)
      compare(sc.validationReason, "")
      compare(sc.conflictDesc, "")
      verify(findByObjectName(hp, "saveShortcutButton").enabled)

      // Conflicting shortcut detected ("Terminal") -> offers "Trocar Mesmo Assim", height unchanged
      keyClick(Qt.Key_Return, Qt.MetaModifier)
      wait(20)
      compare(sc.conflictDesc, "Terminal")
      compare(findByObjectName(hp, "saveShortcutButton").text, "Trocar Mesmo Assim")
      compare(sc.parent.parent.height, topRowHeightBefore)

      // Escape cancels recording
      keyClick(Qt.Key_Escape)
      wait(20)
      verify(!sc.recording)
      verify(!app.recordingShortcut)

      // Re-open, capture valid combo, and save
      mouseClick(findByObjectName(sc, "editShortcutButton"))
      wait(20)
      keyClick(Qt.Key_Space, Qt.MetaModifier | Qt.AltModifier)
      wait(20)
      mouseClick(findByObjectName(hp, "saveShortcutButton"))
      wait(20)
      verify(!sc.recording)
      compare(mockService.shortcutKeys.join(" + "), "SUPER + ALT + SPACE")

      // Same floating shortcut control also works on Configurações
      mouseClick(findByObjectName(app, "nav_settings"))
      wait(20)
      var sp = findByObjectName(app, "settingsPage")
      var ssc = findByObjectName(sp, "settingsShortcutControl")
      verify(ssc !== null)
      mouseClick(findByObjectName(ssc, "editShortcutButton"))
      wait(20)
      verify(ssc.recording)
      verify(findByObjectName(sp, "shortcutPopover") !== null)
      keyClick(Qt.Key_Escape)
      wait(20)
      verify(!ssc.recording)
    }

    function test_settings_save_history_retention_segmented_and_clear() {
      // UiSelect keyboard navigation (Down + Enter) on Início
      var hp = findByObjectName(app, "homePage")
      var sel = findByObjectName(hp, "homeMicSelect")
      compare(mockService.microphone, "alsa_input.usb-shure-mv7")
      mouseClick(sel)
      wait(30)
      verify(sel.open)
      keyClick(Qt.Key_Down)
      wait(20)
      keyClick(Qt.Key_Return)
      wait(30)
      verify(!sel.open)
      compare(mockService.microphone, "alsa_input.pci-built-in")

      // Navigate to Configurações
      mouseClick(findByObjectName(app, "nav_settings"))
      wait(20)
      var sp = findByObjectName(app, "settingsPage")
      verify(findByObjectName(sp, "appVersionText").text.indexOf("0.1.0") >= 0)

      // UiSegmented position toggle
      var seg = findByObjectName(sp, "positionSegmented")
      compare(mockService.edge, "bottom")
      mouseClick(findByObjectName(seg, "segment_top"))
      wait(20)
      compare(mockService.edge, "top")

      // Salvar Histórico OFF: dictations do NOT write to history, but year-map days counts keep growing
      var wordsBeforeOff = Logic.yearStats(mockService.days, fixedNow).words
      var histCountBeforeOff = mockService.history.length
      var writesBeforeOff = mockService.historyDiskWrites
      mouseClick(findByObjectName(sp, "saveHistorySwitch"))
      wait(20)
      verify(!mockService.saveHistory)
      mockService.recordDictation("texto privado que não vai para o disco", harness.fixedNow, 4.0)
      wait(20)
      compare(mockService.history.length, histCountBeforeOff)
      compare(mockService.historyDiskWrites, writesBeforeOff)
      compare(Logic.yearStats(mockService.days, fixedNow).words, wordsBeforeOff + 8)

      // Turn Salvar Histórico back ON: next dictation is saved normally
      mouseClick(findByObjectName(sp, "saveHistorySwitch"))
      wait(20)
      verify(mockService.saveHistory)
      mockService.recordDictation("texto salvo novamente", harness.fixedNow, 2.0)
      wait(20)
      compare(mockService.history.length, histCountBeforeOff + 1)
      compare(mockService.historyDiskWrites, writesBeforeOff + 1)

      // Guardar Por shorter retention: asks first with exact count of texts to be removed, keeps year-map days
      var wordsBeforePrune = Logic.yearStats(mockService.days, fixedNow).words
      var expectedExpired = Logic.countExpiredHistory(mockService.history, "1w", harness.fixedNow)
      verify(expectedExpired > 0)
      sp.requestRetention("1w")
      wait(20)
      var retHost = findByObjectName(sp, "retentionConfirmHost")
      verify(retHost.open)
      compare(sp.pendingExpiredCount, expectedExpired)
      verify(retHost.body.indexOf(String(expectedExpired)) >= 0)

      // Cancel keeps everything intact
      mouseClick(findByObjectName(retHost, "confirmCancelButton"))
      wait(20)
      verify(!retHost.open)
      compare(mockService.historyRetention, "forever")

      // Confirm prunes only older texts, keeps year-map days untouched
      sp.requestRetention("1w")
      wait(20)
      mouseClick(findByObjectName(retHost, "confirmDangerButton"))
      wait(20)
      verify(!retHost.open)
      compare(mockService.historyRetention, "1w")
      compare(Logic.countExpiredHistory(mockService.history, "1w", harness.fixedNow), 0)
      compare(Logic.yearStats(mockService.days, fixedNow).words, wordsBeforePrune)

      // Limpar Histórico confirmation dialog keeps year-map days
      var clearHost = findByObjectName(sp, "clearConfirmHost")
      mouseClick(findByObjectName(sp, "clearHistoryButton"))
      wait(20)
      verify(clearHost.open)
      mouseClick(findByObjectName(clearHost, "confirmDangerButton"))
      wait(20)
      compare(mockService.history.length, 0)
      compare(Logic.yearStats(mockService.days, fixedNow).words, wordsBeforePrune)
    }

    function test_words_add_edit_heard_and_in_place_delete() {
      mouseClick(findByObjectName(app, "nav_words"))
      wait(20)
      var wp = findByObjectName(app, "wordsPage")
      var countBefore = mockService.words.length

      // Add a new word via long capsule field
      var wordInput = findByObjectName(wp, "wordInput")
      wordInput.text = "Wayland"
      wp.submit()
      wait(20)
      compare(mockService.words.length, countBefore + 1)
      var added = mockService.words.find(function(w) { return w.word === "Wayland" })
      verify(added !== undefined)

      // Edit word + mishearings
      wp.startEdit(added)
      wait(20)
      verify(wp.editingEntry !== null)
      findByObjectName(wp, "heardInput").text = "uei land, way land"
      wp.submit()
      wait(20)
      compare(wp.editingEntry, null)
      var edited = mockService.words.find(function(w) { return w.word === "Wayland" })
      compare(edited.heard.length, 2)

      // In-place 2-click "Apagar?" confirmation on first word row
      var delBtn = findByObjectName(wp, "deleteWordButton")
      verify(delBtn !== null)
      mouseClick(delBtn)
      wait(20)
      verify(delBtn.confirming)
      compare(mockService.words.length, countBefore + 1)
      mouseClick(delBtn)
      wait(20)
      compare(mockService.words.length, countBefore)
    }

    function test_home_numbers_search_expand_delete_first_use_and_heatmap() {
      compare(mockTheme.formatNumber(43737), "43.737")
      compare(mockTheme.formatNumber(25.8, 1), "25,8")
      var tr = function(k) { return mockTheme.t(k) }
      var fmt = function(v, d) { return mockTheme.formatNumber(v, d) }
      compare(Logic.formatDuration(69, tr, fmt), "1 min 9 s")
      compare(Logic.countWords("今天天气很好"), 6)
      compare(Logic.countWords("東京でOpenDitandoを使う"), 7)

      // New year: the count goes on. Words without a known time do not turn into speed.
      var old = Logic.daysFromHistory([{ text: "um dois três quatro", at: fixedNow }])
      var both = Logic.recordDay(old, { text: "um dois três quatro cinco seis", at: fixedNow, seconds: 3 })
      var nextDay = Logic.yearStats(both, fixedNow + 86400000)
      compare(nextDay.words, 10)
      compare(nextDay.wpm, 120)

      var hp = findByObjectName(app, "homePage")
      verify(findByObjectName(hp, "statsTotalWords").text.indexOf(".") >= 0)
      verify(findByObjectName(hp, "statsWpm").text.indexOf("12 meses") >= 0)

      // Search with / expands UiSearch and filters history
      keyClick(Qt.Key_Slash)
      wait(20)
      var sf = findByObjectName(hp, "historySearch")
      verify(sf.focused)
      sf.text = "Nasdaq"
      wait(20)
      compare(hp.groups.length, 1)
      sf.text = ""
      wait(20)

      // Open row -> reveals copy & delete; 2-click delete removes entry
      var histBefore = mockService.history.length
      hp.expandedKey = mockService.history[0].at + "_0"
      wait(20)
      var delBtn = findByObjectName(hp, "deleteDictationButton")
      verify(delBtn !== null)
      mouseClick(delBtn)
      wait(20)
      verify(delBtn.confirming)
      compare(mockService.history.length, histBefore)
      mouseClick(delBtn)
      wait(20)
      compare(mockService.history.length, histBefore - 1)

      // Heatmap hover floating glass balloon (UiTip)
      var hm = findByObjectName(hp, "yearHeatmap")
      verify(hm.cellSize >= 10 && hm.cellSize <= 18)
      var idx = hm.grid.cells.findIndex(function(c) { return !c.future && c.count > 0 })
      var cell = hm.grid.cells[idx]
      mouseMove(hm, cell.col * hm.colStep + hm.cellSize / 2,
                hm.monthRowHeight + cell.row * hm.rowStep + hm.cellSize / 2)
      wait(20)
      verify(findByObjectName(hm, "heatmapTooltip").visible)

      // First use block replaces history when no pack is installed
      mockService.populateFirstUse()
      wait(20)
      var card = findByObjectName(hp, "firstUseCard")
      verify(card.visible)
      compare(findByObjectName(hp, "firstUseSummary").text, "Português e Mais 3 · 32 MB")
      mouseClick(findByObjectName(card, "firstUseDownloadButton"))
      wait(20)
      compare(mockService.downloading, "en-es-it-pt.tzf")

      // Loader release check
      lazyLoader.active = true
      lazyLoader.setSource(Qt.resolvedUrl("../ui/App.qml"), { theme: mockTheme, service: mockService, nowMs: harness.fixedNow })
      wait(20)
      verify(lazyLoader.item !== null)
      lazyLoader.active = false
      lazyLoader.setSource("")
      wait(20)
      compare(lazyLoader.item, null)
    }

    function test_lazy_pages_not_built_and_no_hidden_layout() {
      lazyLoader.active = true
      lazyLoader.setSource(Qt.resolvedUrl("../ui/App.qml"), {
        theme: mockTheme,
        service: mockService,
        nowMs: harness.fixedNow,
        width: 1100,
        height: 720
      })
      wait(20)
      var fresh = lazyLoader.item
      verify(findByObjectName(fresh, "homePage") !== null)
      compare(findByObjectName(fresh, "wordsPage"), null)
      compare(findByObjectName(fresh, "modelsPage"), null)
      compare(findByObjectName(fresh, "settingsPage"), null)

      // Visit settings, scroll, return to home, resize -> hidden settingsPage width must NOT change
      fresh.navigate("settings", false)
      wait(20)
      var sp = findByObjectName(fresh, "settingsPage")
      verify(sp !== null)
      var widthAt1100 = sp.width
      fresh.navigate("home", false)
      wait(20)
      fresh.width = 820
      wait(20)
      compare(sp.width, widthAt1100)

      // Returning to settings updates width cleanly
      fresh.navigate("settings", false)
      wait(20)
      verify(sp.width < widthAt1100)

      lazyLoader.active = false
      lazyLoader.setSource("")
      wait(20)
    }

    function test_history_virtualization_1000_entries_and_scroll_preserve() {
      var list = []
      var baseText = "Frase longa de ditado para verificar virtualização no ListView do OpenDitando."
      for (var i = 0; i < 1000; i++) {
        list.push({ text: "Item " + i + " " + baseText, at: harness.fixedNow - i * 3600000, seconds: 5 })
      }
      mockService.history = list
      wait(40)

      var hp = findByObjectName(app, "homePage")
      var hl = findByObjectName(hp, "historyList")
      verify(hl !== null)
      var builtRows = countByObjectNames(hl, ["historyEntryRow", "historyDayRow"])
      verify(builtRows > 0 && builtRows <= 35, "Expected <= 35 virtualized rows for 1000 entries, got " + builtRows)

      // Scroll down and delete an entry in place -> scroll position stays near where user was
      hl.contentY = 1200
      wait(30)
      var yBefore = hl.contentY
      hp.deleteEntry({ at: list[25].at, text: list[25].text })
      wait(40)
      compare(mockService.history.length, 999)
      verify(Math.abs(hl.contentY - yBefore) < 50, "Scroll jumped after delete: before=" + yBefore + " after=" + hl.contentY)
    }

    function test_uiline_physical_pixel_height() {
      var comp = Qt.createComponent(Qt.resolvedUrl("../ui/UiLine.qml"))
      verify(comp.status === Component.Ready)
      var line = comp.createObject(harness, { theme: mockTheme, width: 200 })
      verify(line !== null)
      wait(20)
      verify(Math.abs(line.height - 1.0 / Screen.devicePixelRatio) < 0.001)
      // On Wayland the scale of the window is not the one of the screen.
      var before = mockTheme.pixelRatio
      mockTheme.pixelRatio = 1.25
      compare(line.height, 0.8)
      mockTheme.pixelRatio = before
      line.destroy()
    }

    function test_history_stays_at_the_top_while_resizing() {
      app.navigate("home")
      wait(30)
      var before = mockService.history
      var many = []
      for (var i = 0; i < 100; i++) many.push({ text: "Frase " + i, at: harness.fixedNow - i * 3600000, seconds: 3 })
      mockService.history = many
      wait(30)
      var list = findByObjectName(app, "historyList")
      list.positionViewAtBeginning()
      for (var step = 1; step <= 60; step++) {
        harness.width = 1100 - (step <= 30 ? step : 60 - step) * 11
        wait(5)
        compare(list.contentY, list.originY)
      }
      harness.width = 1100
      wait(150)
      list.contentY = list.originY + 300
      wait(150)
      harness.width = 1000
      wait(150)
      verify(list.contentY > list.originY + 100)
      harness.width = 1100
      mockService.history = before
    }

    function test_agent_model_prompt_and_hf_page() {
      var tr = function(k) { return mockTheme.t(k) }
      // Pure helper: generic (no link), fallback engine, link with control chars stripped, custom engine
      var generic = Logic.buildAgentModelPrompt("", "", tr)
      verify(generic.indexOf("~/.local/bin/ditando guide") >= 0)
      verify(generic.indexOf("Me sugira um bom") >= 0)

      var withLink = Logic.buildAgentModelPrompt("  https://huggingface.co/openai/whisper-large-v3\n\t ", "/opt/ditando", tr)
      verify(withLink.indexOf("https://huggingface.co/openai/whisper-large-v3") >= 0)
      verify(withLink.indexOf("/opt/ditando guide") >= 0)
      verify(withLink.indexOf("\t") < 0)
      compare(Logic.classifyModelTarget("https://huggingface.co/openai/whisper-large-v3"), "hf-page")
      compare(Logic.classifyModelTarget("https://huggingface.co/handy/w/resolve/main/model.gguf"), "link")

      // UI behavior in ModelsPage
      mouseClick(findByObjectName(app, "nav_models"))
      wait(20)
      var mp = findByObjectName(app, "modelsPage")
      var targetField = findByObjectName(mp, "modelTargetInput")
      var copyBtn = findByObjectName(mp, "copyAgentPromptButton")
      var hintLbl = findByObjectName(mp, "agentPromptHint")
      verify(copyBtn !== null)
      compare(copyBtn.variant, "soft")

      targetField.text = "https://huggingface.co/openai/whisper-large-v3"
      wait(20)
      verify(!targetField.actionEnabled)
      compare(copyBtn.variant, "primary")
      verify(hintLbl.text.indexOf("página do modelo") >= 0)

      mockService.engine = "/usr/local/bin/ditando"
      mp.children[0].contentY = Math.max(0, mp.children[0].contentHeight - mp.children[0].height)
      wait(20)
      mouseClick(copyBtn)
      wait(20)
      verify(mockService.lastCopied.indexOf("https://huggingface.co/openai/whisper-large-v3") >= 0)
      verify(mockService.lastCopied.indexOf("/usr/local/bin/ditando guide") >= 0)
      mockService.engine = ""
    }

    function test_popup_closes_on_resize_and_stays_in_bounds() {
      harness.width = 760
      harness.height = 520
      var many = []
      for (var i = 0; i < 15; i++) many.push({ name: "mic_" + i, description: "Microfone " + i })
      mockService.microphones = many
      wait(20)

      var hp = findByObjectName(app, "homePage")
      var sel = findByObjectName(hp, "homeMicSelect")
      sel.openPopup()
      wait(30)
      verify(sel.open)
      var pop = findByObjectName(hp, "selectPopup")
      verify(pop !== null)
      verify(pop.height > 200, "Popup should show multiple scrollable rows, got " + pop.height)
      var popPt = pop.mapToItem(harness, 0, 0)
      verify(popPt.y >= 0 && popPt.y + pop.height <= harness.height, "Popup left window bounds")

      // Resize closes open popup
      harness.width = 900
      wait(30)
      verify(!sel.open)
    }
  }
}
