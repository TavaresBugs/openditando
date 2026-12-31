import QtQuick
import "../ui" as WindowUi

WindowUi.Theme {
  id: root

  property string locale: "pt-BR"
  property var catalog: loadCatalog(locale)

  animationsEnabled: false
  appVersion: "0.1.0"
  translator: function(key) {
    var v = root.catalog[key]
    return typeof v === "string" && v.length > 0 ? v : key
  }

  function loadCatalog(code) {
    var xhr = new XMLHttpRequest()
    xhr.open("GET", Qt.resolvedUrl("../i18n/" + code + ".json"), false)
    xhr.send()
    if (xhr.responseText) {
      try { return JSON.parse(xhr.responseText) } catch (e) { return ({}) }
    }
    return ({})
  }
}
