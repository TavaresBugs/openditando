import QtQuick
import QtQuick.Window
import OpenDitandoCore 1.0
import "../ui" as Ui

Window {
  id: win

  width: 1100
  height: 720
  minimumWidth: 760
  minimumHeight: 520
  visible: true
  color: "#0d0d0f"
  title: appTheme.t("name") || "OpenDitando"

  // Set by main.cpp, the only one who can ask the window.
  property real pixelRatio: 1

  readonly property string startPage: appInitialPage === "languages" ? "models" : (appInitialPage || "home")
  readonly property bool startWithLanguages: appInitialPage === "languages"

  function activatePage(next) {
    var target = next === "languages" ? "models" : (next || "home")
    app.navigate(target, next === "languages")
  }

  Ui.Theme {
    id: appTheme
    animationsEnabled: !desktopPlatform || !desktopPlatform.reduceMotion
    durationProvider: function(ms) {
      return (desktopPlatform && desktopPlatform.reduceMotion) ? 0 : ms
    }
    translator: function(key) {
      void (appTranslator ? appTranslator.revision : 0)
      return appTranslator ? appTranslator.t(key) : key
    }
    appVersion: Qt.application.version || "0.1.0"
    pixelRatio: win.pixelRatio
  }

  AppService {
    id: appService
    objectName: "appService"
  }

  // Active only while recording a new shortcut so global compositor binds pass through.
  ShortcutInhibitor {
    id: shortcutInhibitor
    objectName: "shortcutInhibitor"
    window: win
    enabled: app.recordingShortcut
  }

  Ui.App {
    id: app
    objectName: "rootApp"
    anchors.fill: parent
    theme: appTheme
    service: appService
    page: win.startPage
    openModelLanguages: win.startWithLanguages
  }
}
