pragma ComponentBehavior: Bound
import QtQuick

// Plain QtQuick window shell matching visual-aprovado.html:
// Lazy page mounting (built on first visit; hidden pages never lay out or repaint on resize,
// while preserving scroll, search, and form state when returning).
FocusScope {
  id: root

  required property var theme
  required property var service
  property string page: "home"
  property bool openModelLanguages: false
  property double nowMs: Date.now()

  property bool homeVisited: page === "home"
  property bool wordsVisited: page === "words"
  property bool modelsVisited: page === "models" || page === "languages"
  property bool settingsVisited: page === "settings"

  readonly property bool compact: width <= 760
  readonly property int sidebarWidth: compact ? 58 : 188
  readonly property real dpr: theme.pixelRatio
  readonly property bool recordingShortcut:
    (homeLoader.item ? homeLoader.item.recordingShortcut : false)
    || (settingsLoader.item ? settingsLoader.item.recordingShortcut : false)

  readonly property var topNav: [
    { id: "home", icon: "home", key: "nav.home" },
    { id: "words", icon: "words", key: "nav.words" },
    { id: "models", icon: "models", key: "nav.models" }
  ]

  function markVisited(target) {
    if (target === "home") homeVisited = true
    else if (target === "words") wordsVisited = true
    else if (target === "models") modelsVisited = true
    else if (target === "settings") settingsVisited = true
  }

  function closeActivePopups() {
    if (homeLoader.item) homeLoader.item.closePopups()
    if (settingsLoader.item) settingsLoader.item.closePopups()
  }

  function navigate(next, withLanguages) {
    var target = next === "languages" ? "models" : next
    var wantLangs = next === "languages" || !!withLanguages
    closeActivePopups()
    markVisited(target)
    page = target
    if (target === "models") {
      if (wantLangs && modelsLoader.item) modelsLoader.item.languagesOpen = true
      if (service && typeof service.findModels === "function") service.findModels()
    }
  }

  onPageChanged: { markVisited(page); navHighlight.moveTo(sidebar.navYFor(page), 36, false) }

  Component.onCompleted: {
    if (page === "languages" || openModelLanguages) navigate("models", true)
    else markVisited(page)
    navHighlight.moveTo(sidebar.navYFor(page), 36, true)
  }

  function anyTextInputFocused() {
    if (recordingShortcut) return true
    if (page === "home" && homeLoader.item) return homeLoader.item.searchFocused || homeLoader.item.popupOpen
    if (page === "words" && wordsLoader.item) return wordsLoader.item.fieldFocused
    if (page === "models" && modelsLoader.item) return modelsLoader.item.fieldFocused
    if (page === "settings" && settingsLoader.item) return settingsLoader.item.popupOpen
    return false
  }

  focus: true

  Keys.onPressed: function(event) {
    if ((event.key === Qt.Key_Slash || event.text === "/") && root.page === "home" && !root.anyTextInputFocused()) {
      if (homeLoader.item) homeLoader.item.focusSearch()
      event.accepted = true
    } else if (event.key === Qt.Key_Escape && !root.recordingShortcut) {
      root.closeActivePopups()
    }
  }

  Rectangle { anchors.fill: parent; color: root.theme.bg }

  Item {
    id: sidebar
    objectName: "sidebar"
    anchors { left: parent.left; top: parent.top; bottom: parent.bottom }
    width: root.sidebarWidth

    function navYFor(p) {
      if (p === "settings") return settingsNav.y
      var idx = root.topNav.findIndex(function(item) { return item.id === p })
      return navCol.y + Math.max(0, idx) * 36
    }

    onHeightChanged: if (root.page === "settings") navHighlight.moveTo(navYFor("settings"), 36, true)

    Item {
      id: brandRow; x: 10; y: 18; width: parent.width - 20; height: 24
      BrandLogo {
        id: brandMark; x: root.compact ? Math.round((parent.width - width) / 2) : 10
        anchors.verticalCenter: parent.verticalCenter; size: 24
        color: root.theme.text; waveColor: root.theme.accent; opacity: (!root.service || root.service.on) ? 1.0 : 0.45
      }
      Text {
        visible: !root.compact
        anchors { left: brandMark.right; leftMargin: 10; right: parent.right; verticalCenter: parent.verticalCenter }
        textFormat: Text.PlainText; text: root.theme.t("name"); color: root.theme.text
        font.family: root.theme.fontFamily; font.pixelSize: root.theme.fontSubtitle; font.weight: Font.DemiBold; font.letterSpacing: -0.15
        elide: Text.ElideRight
      }
    }

    UiHighlight {
      id: navHighlight; theme: root.theme; axis: "y"; crossPos: 10; crossSize: sidebar.width - 20
      cornerRadius: root.theme.radiusSmall; fillColor: root.theme.l2
    }

    Column {
      id: navCol; x: 10; y: brandRow.y + brandRow.height + 16; width: parent.width - 20; spacing: 0
      Repeater {
        model: root.topNav
        NavRow {
          required property var modelData
          width: parent.width; navId: modelData.id; iconName: modelData.icon
          label: root.theme.t(modelData.key); selected: root.page === modelData.id; compact: root.compact
          onPicked: root.navigate(modelData.id, false)
        }
      }
    }

    NavRow {
      id: settingsNav; x: 10; y: parent.height - 18 - height; width: parent.width - 20
      navId: "settings"; iconName: "settings"; label: root.theme.t("nav.settings")
      selected: root.page === "settings"; compact: root.compact
      onPicked: root.navigate("settings", false)
    }
  }

  Rectangle {
    id: mainPanel
    anchors { left: sidebar.right; right: parent.right; rightMargin: 8; top: parent.top; topMargin: 8; bottom: parent.bottom; bottomMargin: 8 }
    radius: root.theme.radiusPanel; color: root.theme.pageBg
    border.width: 1 / root.dpr; border.color: root.theme.pageBorder; clip: true

    PageSlot { id: homeLoader; active: root.homeVisited; visible: root.page === "home"; sourceComponent: HomePage { objectName: "homePage"; theme: root.theme; service: root.service; compact: homeLoader.pageCompact; nowMs: root.nowMs } }
    PageSlot { id: wordsLoader; active: root.wordsVisited; visible: root.page === "words"; sourceComponent: WordsPage { objectName: "wordsPage"; theme: root.theme; service: root.service; compact: wordsLoader.pageCompact } }
    PageSlot { id: modelsLoader; active: root.modelsVisited; visible: root.page === "models"; sourceComponent: ModelsPage { objectName: "modelsPage"; theme: root.theme; service: root.service; compact: modelsLoader.pageCompact } }
    PageSlot { id: settingsLoader; active: root.settingsVisited; visible: root.page === "settings"; sourceComponent: SettingsPage { objectName: "settingsPage"; theme: root.theme; service: root.service; compact: settingsLoader.pageCompact; nowMs: root.nowMs } }
  }

  component PageSlot: Loader {
    id: slot
    property bool pageCompact: root.compact
    onLoaded: { width = mainPanel.width; height = mainPanel.height; pageCompact = root.compact }
    Binding { when: slot.visible; target: slot; property: "width"; value: mainPanel.width; restoreMode: Binding.RestoreNone }
    Binding { when: slot.visible; target: slot; property: "height"; value: mainPanel.height; restoreMode: Binding.RestoreNone }
    Binding { when: slot.visible; target: slot; property: "pageCompact"; value: root.compact; restoreMode: Binding.RestoreNone }
  }

  component NavRow: Item {
    id: navItem
    property string navId: ""; property string iconName: ""; property string label: ""
    property bool selected: false; property bool compact: false
    signal picked()
    objectName: "nav_" + navId; height: 36

    Icon {
      id: navIcon; x: navItem.compact ? Math.round((parent.width - width) / 2) : 12; anchors.verticalCenter: parent.verticalCenter
      name: navItem.iconName; size: 16; scale: navMouse.pressed ? 0.86 : 1.0
      color: navItem.selected || navMouse.containsMouse ? root.theme.text : root.theme.textMuted
      Behavior on scale { NumberAnimation { duration: root.theme.duration(180); easing.type: Easing.OutCubic } }
    }
    Text {
      visible: !navItem.compact
      anchors { left: navIcon.right; leftMargin: 11; right: parent.right; rightMargin: 12; verticalCenter: parent.verticalCenter }
      textFormat: Text.PlainText; text: navItem.label
      color: navItem.selected || navMouse.containsMouse ? root.theme.text : root.theme.textMuted
      font.family: root.theme.fontFamily; font.pixelSize: root.theme.fontBody; font.weight: Font.Medium; elide: Text.ElideRight
    }
    MouseArea { id: navMouse; anchors.fill: parent; hoverEnabled: true; cursorShape: Qt.PointingHandCursor; onClicked: navItem.picked() }
  }
}
