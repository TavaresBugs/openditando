pragma ComponentBehavior: Bound
import QtQuick

// Approved Select (.sel, .flut, .op) with scrollable clamped glass popup, resize auto-close,
// lazy radial light shader, and Theme tokens.
FocusScope {
  id: root

  required property var theme
  property Item overlayParent: null
  property Item backdropSource: null
  property int margin: 18
  property string leadingIcon: ""
  property var options: []
  property string currentValue: ""
  property string displayText: ""

  signal selected(string value)
  signal repositionRequested()
  signal openAnimRequested()
  signal closeAnimRequested()
  signal hoverMoveRequested(int idx, bool instant)

  property bool open: false
  property int cursor: -1
  readonly property bool hot: trigMouse.containsMouse && enabled
  readonly property bool down: trigMouse.pressed && enabled
  readonly property bool showFocusRing: activeFocus && enabled && !open

  implicitHeight: theme.controlHeight
  implicitWidth: theme.selectWidth
  opacity: enabled ? 1.0 : 0.45

  function openPopup() {
    if (open || !enabled) return
    var idx = options.findIndex(function(o) { return o.value === currentValue })
    cursor = idx >= 0 ? idx : 0
    open = true
  }
  function closePopup() { if (open) open = false }
  function togglePopup() { if (open) closePopup(); else openPopup() }
  function refreshBackdrop() { repositionRequested() }
  function pickOption(val) { closePopup(); selected(val) }

  Keys.onReturnPressed: function(e) { if (enabled) { togglePopup(); e.accepted = true } }
  Keys.onEnterPressed: function(e) { if (enabled) { togglePopup(); e.accepted = true } }
  Keys.onSpacePressed: function(e) { if (enabled) { togglePopup(); e.accepted = true } }
  Keys.onDownPressed: function(e) { if (enabled && !open) { openPopup(); e.accepted = true } }

  Rectangle {
    visible: root.showFocusRing
    anchors.fill: parent; anchors.margins: -4; radius: height / 2
    color: "transparent"; border.width: 2; border.color: root.theme.focusRing
  }

  Item {
    anchors.fill: parent
    scale: root.down ? 0.955 : 1.0
    Behavior on scale {
      NumberAnimation {
        duration: root.down ? root.theme.duration(90) : root.theme.duration(450)
        easing.type: root.down ? Easing.OutCubic : Easing.OutBack; easing.overshoot: 1.25
      }
    }

    Rectangle { x: 0; y: 2; width: parent.width; height: parent.height; radius: root.theme.radiusCapsule; color: root.theme.shadowSoft }

    Rectangle {
      anchors.fill: parent; radius: root.theme.radiusCapsule
      color: (root.open || root.hot) ? root.theme.l3 : root.theme.l2
      Behavior on color { ColorAnimation { duration: root.theme.duration(180) } }

      ShaderEffect {
        anchors.fill: parent
        readonly property vector2d itemSize: Qt.vector2d(width, height)
        readonly property vector4d bgColor: Qt.vector4d(0, 0, 0, 0)
        readonly property vector4d fillColor: Qt.vector4d(0, 0, 0, 0)
        readonly property vector4d rimParams: Qt.vector4d(0, 0.14, 0.06, root.theme.radiusCapsule)
        fragmentShader: Qt.resolvedUrl("shaders/capsule_fill.frag.qsb")
      }

      Loader {
        anchors.fill: parent; active: root.hot
        sourceComponent: ShaderEffect {
          anchors.fill: parent
          readonly property vector2d itemSize: Qt.vector2d(width, height)
          readonly property vector2d pointerPos: Qt.vector2d(trigMouse.mouseX, trigMouse.mouseY)
          readonly property vector4d lightColor: Qt.vector4d(1, 1, 1, 0.17)
          readonly property real radiusPx: 70.0
          readonly property real cornerRadius: root.theme.radiusCapsule
          fragmentShader: Qt.resolvedUrl("shaders/radial_light.frag.qsb")
        }
      }
    }

    Icon {
      id: leadIcon
      visible: root.leadingIcon !== ""
      anchors { left: parent.left; leftMargin: 13; verticalCenter: parent.verticalCenter }
      name: root.leadingIcon; size: 16; color: root.theme.text
    }

    Icon {
      id: chev
      anchors { right: parent.right; rightMargin: 11; verticalCenter: parent.verticalCenter }
      name: "chevronDown"; size: 14; color: root.theme.textMuted
      rotation: root.open ? 180 : 0
      Behavior on rotation { NumberAnimation { duration: root.theme.duration(450); easing.type: Easing.OutBack; easing.overshoot: 1.1 } }
    }

    Text {
      anchors {
        left: leadIcon.visible ? leadIcon.right : parent.left; leftMargin: leadIcon.visible ? 9 : 13
        right: chev.left; rightMargin: 9; verticalCenter: parent.verticalCenter
      }
      textFormat: Text.PlainText; text: root.displayText; color: root.theme.text
      font.family: root.theme.fontFamily; font.pixelSize: root.theme.fontBody; font.weight: Font.Medium
      elide: Text.ElideRight
    }

    MouseArea {
      id: trigMouse; anchors.fill: parent; hoverEnabled: true
      cursorShape: root.enabled ? Qt.PointingHandCursor : Qt.ArrowCursor
      onClicked: if (root.enabled) root.togglePopup()
    }
  }

  Loader {
    id: popupLoader
    active: root.open || closing
    property bool closing: false

    Connections {
      target: root
      function onOpenChanged() {
        if (root.open) { popupLoader.closing = false; root.openAnimRequested() }
        else if (popupLoader.item) {
          if (root.theme.duration(130) <= 0) popupLoader.closing = false
          else { popupLoader.closing = true; root.closeAnimRequested() }
        }
      }
    }

    sourceComponent: Item {
      id: overlayHost
      parent: root.overlayParent || root.parent
      anchors.fill: parent; z: 60

      property real popX: 0
      property real popY: 0
      property real popW: 232
      property real popH: 44
      property real lastW: 0
      property real lastH: 0
      property real openProgress: 1.0

      readonly property real springT: root.theme.mola(openProgress)
      readonly property real popOpacity: openProgress <= 0 ? 0.0 : Math.min(1.0, Math.pow(openProgress / 0.25, 0.65))

      function repositionAndRefresh() {
        if (!parent || parent.width <= 0 || parent.height <= 0) return
        var count = root.options ? root.options.length : 0
        var w = Math.min(parent.width - root.margin * 2, Math.max(root.width, 232))
        var fullH = Math.max(optCol.implicitHeight, count * root.theme.controlHeight) + 10
        var trigPt = root.mapToItem(parent, root.width - w, 0)
        var belowTop = trigPt.y + root.height + 8
        var spaceBelow = parent.height - belowTop - root.margin
        var spaceAbove = trigPt.y - 8 - root.margin
        popW = w
        popX = Math.round(Math.max(root.margin, Math.min(parent.width - w - root.margin, trigPt.x)))
        if (fullH <= spaceBelow || spaceBelow >= spaceAbove) {
          popH = Math.max(44, Math.min(fullH, Math.max(44, spaceBelow)))
          popY = Math.round(Math.max(root.margin, Math.min(parent.height - popH - root.margin, belowTop)))
        } else {
          popH = Math.max(44, Math.min(fullH, Math.max(44, spaceAbove)))
          popY = Math.round(Math.max(root.margin, trigPt.y - 8 - popH))
        }
        glassBox.refreshBackdrop()
      }

      function ensureCursorVisible() {
        if (root.cursor < 0) return
        var rowY = root.cursor * root.theme.controlHeight
        if (rowY < optFlick.contentY) optFlick.contentY = rowY
        else if (rowY + root.theme.controlHeight > optFlick.contentY + optFlick.height)
          optFlick.contentY = rowY + root.theme.controlHeight - optFlick.height
      }

      function syncHoverDrop(idx, instant) {
        if (idx < 0) { hoverDrop.opacity = 0.0; return }
        hoverDrop.visible = true; hoverDrop.opacity = 1.0
        hoverDrop.moveTo(idx * root.theme.controlHeight, root.theme.controlHeight, instant)
      }

      function animateOpen() {
        repositionAndRefresh()
        closeAnim.stop()
        if (root.theme.duration(420) <= 0) openProgress = 1.0
        else { openProgress = 0.0; openAnim.start() }
        keyScope.forceActiveFocus()
      }

      Connections {
        target: root
        function onRepositionRequested() { overlayHost.repositionAndRefresh() }
        function onOpenAnimRequested() { overlayHost.animateOpen() }
        function onCloseAnimRequested() { openAnim.stop(); closeAnim.start() }
        function onHoverMoveRequested(idx, instant) { overlayHost.ensureCursorVisible(); overlayHost.syncHoverDrop(idx, instant) }
      }

      Component.onCompleted: {
        lastW = width; lastH = height
        repositionAndRefresh()
        if (root.cursor >= 0) { ensureCursorVisible(); syncHoverDrop(root.cursor, true) }
        animateOpen()
      }
      onWidthChanged: {
        if (lastW > 0 && width !== lastW) { root.closePopup(); return }
        if (width > 0) { lastW = width; repositionAndRefresh() }
      }
      onHeightChanged: {
        if (lastH > 0 && height !== lastH) { root.closePopup(); return }
        if (height > 0) { lastH = height; repositionAndRefresh() }
      }

      NumberAnimation { id: openAnim; target: overlayHost; property: "openProgress"; from: 0; to: 1; duration: root.theme.duration(420) }
      NumberAnimation { id: closeAnim; target: overlayHost; property: "openProgress"; to: 0; duration: root.theme.duration(130); easing.type: Easing.OutCubic; onFinished: popupLoader.closing = false }

      MouseArea { anchors.fill: parent; onClicked: root.closePopup(); onWheel: function(w) { w.accepted = true } }

      FocusScope {
        id: keyScope; anchors.fill: parent
        Keys.onPressed: function(event) {
          var len = root.options ? root.options.length : 0
          if (event.key === Qt.Key_Escape) { root.closePopup(); event.accepted = true }
          else if ((event.key === Qt.Key_Down || event.key === Qt.Key_Up) && len > 0) {
            var wasHidden = root.cursor < 0
            root.cursor = event.key === Qt.Key_Down ? (root.cursor + 1) % len : (root.cursor - 1 + len) % len
            root.hoverMoveRequested(root.cursor, wasHidden); event.accepted = true
          } else if ((event.key === Qt.Key_Home || event.key === Qt.Key_End) && len > 0) {
            root.cursor = event.key === Qt.Key_Home ? 0 : len - 1
            root.hoverMoveRequested(root.cursor, false); event.accepted = true
          } else if ((event.key === Qt.Key_Return || event.key === Qt.Key_Enter || event.key === Qt.Key_Space) && len > 0) {
            root.pickOption(root.options[Math.max(0, Math.min(len - 1, root.cursor))].value); event.accepted = true
          }
        }

        Item {
          id: scaleBox
          x: overlayHost.popX; y: overlayHost.popY; width: overlayHost.popW; height: overlayHost.popH
          opacity: overlayHost.popOpacity
          transform: Scale {
            origin.x: scaleBox.width - 40; origin.y: -8
            xScale: 0.90 + 0.10 * overlayHost.springT; yScale: 0.80 + 0.20 * overlayHost.springT
          }

          UiGlass {
            id: glassBox; objectName: "selectPopup"; anchors.fill: parent
            theme: root.theme; backdropSource: root.backdropSource
            captureAnchorItem: overlayHost; captureAnchorX: overlayHost.popX; captureAnchorY: overlayHost.popY
            active: root.open; radius: root.theme.radiusPopup; blurScale: 0.34
            accentTint: root.theme.floatTint; tintAlpha: root.theme.floatAlpha

            Flickable {
              id: optFlick; anchors { fill: parent; margins: 5 }
              contentWidth: width; contentHeight: optCol.implicitHeight
              clip: true; interactive: contentHeight > height; boundsBehavior: Flickable.StopAtBounds

              UiHighlight {
                id: hoverDrop
                visible: root.cursor >= 0; opacity: root.cursor >= 0 ? 1.0 : 0.0
                Behavior on opacity { NumberAnimation { duration: root.theme.duration(140) } }
                theme: root.theme; axis: "y"; crossPos: 0; crossSize: optFlick.width
                minPos: 0; maxEnd: optCol.implicitHeight; cornerRadius: root.theme.radiusSelectItem
                fillColor: root.theme.selectHoverBg; topEdgeColor: root.theme.selectHoverBg; rimColor: root.theme.rimSubtle
              }

              Column {
                id: optCol; width: optFlick.width; spacing: 0

                Repeater {
                  model: root.options
                  Item {
                    id: optRow; required property var modelData; required property int index
                    readonly property bool picked: root.currentValue === modelData.value
                    objectName: "selectOption_" + index
                    width: optCol.width; height: root.theme.controlHeight

                    Text {
                      anchors { left: parent.left; leftMargin: 12; right: optCheck.left; rightMargin: 12; verticalCenter: parent.verticalCenter }
                      textFormat: Text.PlainText; text: optRow.modelData.label; color: root.theme.text
                      font.family: root.theme.fontFamily; font.pixelSize: root.theme.fontBody; elide: Text.ElideRight
                    }

                    Icon {
                      id: optCheck; anchors { right: parent.right; rightMargin: 12; verticalCenter: parent.verticalCenter }
                      name: "check"; size: 14; color: root.theme.text
                      opacity: optRow.picked ? 1.0 : 0.0; scale: optRow.picked ? 1.0 : 0.4
                      Behavior on scale { NumberAnimation { duration: root.theme.duration(450); easing.type: Easing.OutBack; easing.overshoot: 1.2 } }
                      Behavior on opacity { NumberAnimation { duration: root.theme.duration(150) } }
                    }

                    MouseArea {
                      anchors.fill: parent; hoverEnabled: true; cursorShape: Qt.PointingHandCursor
                      onEntered: { var h = hoverDrop.opacity < 0.5; root.cursor = optRow.index; root.hoverMoveRequested(optRow.index, h) }
                      onClicked: root.pickOption(optRow.modelData.value)
                    }
                  }
                }
              }
            }
          }
        }
      }
    }
  }
}
