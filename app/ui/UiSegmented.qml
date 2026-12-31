pragma ComponentBehavior: Bound
import QtQuick

// Approved Segmented Control (.seg + UiHighlight in visual-aprovado.html).
FocusScope {
  id: root

  required property var theme
  property var options: []
  property string currentValue: ""

  signal selected(string value)

  readonly property int activeIndex: Math.max(0, options.findIndex(function(o) { return o.value === currentValue }))
  readonly property int pad: 3
  readonly property int segmentWidth: options.length > 0 ? Math.max(82, Math.floor((width - pad * 2) / options.length)) : 88
  readonly property bool showFocusRing: activeFocus && enabled
  readonly property real dpr: theme.pixelRatio

  implicitWidth: Math.max(182, options.length * 90 + pad * 2)
  implicitHeight: theme.controlHeight
  opacity: enabled ? 1.0 : 0.45

  function syncDrop(instant) {
    if (!options || options.length <= 0) return
    drop.moveTo(pad + activeIndex * segmentWidth, segmentWidth, instant)
  }

  onActiveIndexChanged: syncDrop(false)
  onWidthChanged: syncDrop(true)
  Component.onCompleted: syncDrop(true)

  Keys.onLeftPressed: function(e) {
    if (!enabled || !options || options.length < 2) return
    var next = (activeIndex - 1 + options.length) % options.length
    selected(options[next].value)
    e.accepted = true
  }
  Keys.onRightPressed: function(e) {
    if (!enabled || !options || options.length < 2) return
    var next = (activeIndex + 1) % options.length
    selected(options[next].value)
    e.accepted = true
  }

  Rectangle {
    visible: root.showFocusRing
    anchors.fill: parent
    anchors.margins: -4
    radius: height / 2
    color: "transparent"
    border.width: 2
    border.color: root.theme.focusRing
  }

  Rectangle {
    anchors.fill: parent
    radius: root.theme.radiusCapsule
    color: root.theme.wellBg
    border.width: 1 / root.dpr
    border.color: root.theme.wellBorder

    UiHighlight {
      id: drop
      visible: root.options.length > 0
      theme: root.theme
      axis: "x"
      crossPos: root.pad
      crossSize: root.height - root.pad * 2
      minPos: root.pad
      maxEnd: root.width - root.pad
      cornerRadius: root.theme.radiusSegment
      fillColor: root.theme.segmentActiveBg
      topEdgeColor: root.theme.segmentTopEdge
      rimColor: root.theme.rimSubtle
    }

    Row {
      anchors { fill: parent; margins: root.pad }

      Repeater {
        model: root.options

        Item {
          id: seg
          required property var modelData
          required property int index
          readonly property bool active: root.activeIndex === index

          objectName: "segment_" + modelData.value
          width: root.segmentWidth
          height: parent.height

          Text {
            anchors { left: parent.left; right: parent.right; leftMargin: 8; rightMargin: 8; verticalCenter: parent.verticalCenter }
            horizontalAlignment: Text.AlignHCenter
            elide: Text.ElideRight
            textFormat: Text.PlainText
            text: seg.modelData.label
            color: seg.active ? root.theme.text : (segMouse.containsMouse && root.enabled ? root.theme.text : root.theme.textMuted)
            font.family: root.theme.fontFamily
            font.pixelSize: root.theme.fontBody
            font.weight: Font.Medium
            Behavior on color { ColorAnimation { duration: root.theme.duration(200) } }
          }

          MouseArea {
            id: segMouse
            anchors.fill: parent
            hoverEnabled: true
            cursorShape: root.enabled ? Qt.PointingHandCursor : Qt.ArrowCursor
            onClicked: if (root.enabled) root.selected(seg.modelData.value)
          }
        }
      }
    }
  }
}
