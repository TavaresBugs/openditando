pragma ComponentBehavior: Bound
import QtQuick
import "Logic.js" as Logic

// Year-of-days heatmap (.mapa in visual-aprovado.html):
// Single GPU ShaderEffect over a 53x7 PGM texture (0 QML items per cell, 0 resize rebuilds),
// 12 month labels, one animated hover cell, and one floating Liquid Glass UiTip.
Item {
  id: root

  required property var theme
  property var days: ({})
  property double nowMs: Date.now()

  readonly property var grid: Logic.buildYearHeatmap(days, nowMs, function(k) { return root.theme.t(k) })
  readonly property int weeks: Math.max(1, grid.weeks)
  readonly property int cellGap: 3
  readonly property real rawCellSize: Math.max(5, (width - cellGap * (weeks - 1)) / weeks)
  readonly property int cellSize: Math.max(5, Math.floor(rawCellSize))
  readonly property real colStep: weeks > 1
    ? (width - cellSize) / (weeks - 1)
    : cellSize + cellGap
  readonly property int rowStep: cellSize + cellGap
  readonly property int gridWidth: Math.round((weeks - 1) * colStep + cellSize)
  readonly property int gridHeight: 6 * rowStep + cellSize
  readonly property int monthRowHeight: 20
  readonly property int cellRadius: Math.max(2, Math.round(cellSize * 0.28))

  // 53x7 ASCII PGM texture: 0..4 activity levels, 5 = future/hidden (updated only when days/nowMs changes)
  readonly property string levelMapSource: {
    var w = weeks
    var cells = grid.cells || []
    if (cells.length === 0) return ""
    var out = "data:image/x-portable-graymap;utf8,P2%0A" + w + "%207%0A5%0A"
    for (var r = 0; r < 7; r++) {
      var rowVals = []
      for (var c = 0; c < w; c++) {
        var cell = cells[c * 7 + r]
        rowVals.push((!cell || cell.future) ? 5 : cell.level)
      }
      out += rowVals.join("%20") + "%0A"
    }
    return out
  }

  property int hoveredIndex: -1
  readonly property var hoveredCell: hoveredIndex >= 0 && hoveredIndex < grid.cells.length ? grid.cells[hoveredIndex] : null
  readonly property string hoverText: hoveredCell && !hoveredCell.future
    ? Logic.formatDayTooltip(hoveredCell, nowMs, function(k) { return root.theme.t(k) }, function(v) { return root.theme.formatNumber(v) })
    : ""

  function levelColor(level) {
    if (level <= 0) return theme.heatmapEmpty
    var alphas = [0.05, 0.28, 0.50, 0.75, 1.0]
    return Qt.rgba(theme.accent.r, theme.accent.g, theme.accent.b, alphas[Math.min(4, level)])
  }

  implicitHeight: monthRowHeight + gridHeight

  Item {
    id: gridBody
    anchors.fill: parent

    // 12 month labels across top (.meses)
    Item {
      id: monthRow
      x: 0; y: 0
      width: root.gridWidth
      height: root.monthRowHeight

      Repeater {
        model: root.grid.months
        Text {
          required property var modelData
          x: Math.min(monthRow.width - Math.ceil(implicitWidth), Math.round(modelData.col * root.colStep))
          y: 0
          width: Math.ceil(implicitWidth)
          textFormat: Text.PlainText
          text: modelData.label
          color: root.theme.textFaint
          font.family: root.theme.fontFamily
          font.pixelSize: root.theme.fontCaption
        }
      }
    }

    // 53x7 cells rendered in a single GPU pass (.grade)
    Item {
      id: cellsArea
      x: 0
      y: root.monthRowHeight
      width: root.gridWidth
      height: root.gridHeight

      Image {
        id: levelImg
        visible: false
        smooth: false
        mipmap: false
        cache: false
        source: root.levelMapSource
      }

      ShaderEffect {
        anchors.fill: parent
        visible: levelImg.status === Image.Ready && width > 0 && height > 0
        readonly property vector2d itemSize: Qt.vector2d(width, height)
        readonly property vector4d gridParams: Qt.vector4d(root.weeks, root.cellSize, root.colStep, root.rowStep)
        readonly property vector4d accentColor: Qt.vector4d(root.theme.accent.r, root.theme.accent.g, root.theme.accent.b, root.cellRadius)
        readonly property vector4d emptyColor: Qt.vector4d(root.theme.heatmapEmpty.r, root.theme.heatmapEmpty.g, root.theme.heatmapEmpty.b, root.theme.heatmapEmpty.a)
        readonly property var levelTex: levelImg
        fragmentShader: Qt.resolvedUrl("shaders/heatmap.frag.qsb")
      }

      // Single popped hover cell (replaces 371 per-cell scale animations)
      Rectangle {
        visible: !!root.hoveredCell && !root.hoveredCell.future
        x: root.hoveredCell ? Math.round(root.hoveredCell.col * root.colStep) : 0
        y: root.hoveredCell ? root.hoveredCell.row * root.rowStep : 0
        width: root.cellSize
        height: root.cellSize
        radius: root.cellRadius
        color: root.hoveredCell ? root.levelColor(root.hoveredCell.level) : "transparent"
        scale: visible ? 1.28 : 1.0
        z: 2
        Behavior on scale { NumberAnimation { duration: root.theme.duration(180); easing.type: Easing.OutCubic } }
      }

      MouseArea {
        anchors.fill: parent
        hoverEnabled: true
        function updateCell(mx, my) {
          var col = Math.floor(mx / root.colStep)
          var row = Math.floor(my / root.rowStep)
          if (col < 0 || col >= root.weeks || row < 0 || row >= 7) {
            root.hoveredIndex = -1
            return
          }
          var idx = col * 7 + row
          var cell = root.grid.cells[idx]
          root.hoveredIndex = (cell && !cell.future) ? idx : -1
        }
        onPositionChanged: function(mouse) { updateCell(mouse.x, mouse.y) }
        onEntered: updateCell(mouseX, mouseY)
        onExited: root.hoveredIndex = -1
      }
    }
  }

  onHoveredCellChanged: positionTip()

  function positionTip() {
    if (!hoveredCell || hoveredCell.future) return
    var tx = hoveredCell.col * colStep + cellSize / 2
    var ty = monthRowHeight + hoveredCell.row * rowStep
    var tipW = tooltip.implicitWidth
    var tipH = tooltip.implicitHeight
    var px = Math.round(Math.max(0, Math.min(gridWidth - tipW, tx - tipW / 2)))
    var py = ty - tipH - 7 >= 0 ? Math.round(ty - tipH - 7) : Math.round(ty + cellSize + 7)
    tooltip.moveTo(px, py, false)
  }

  UiTip {
    id: tooltip
    objectName: "heatmapTooltip"
    z: 20
    theme: root.theme
    backdropSource: gridBody
    text: root.hoverText
    shown: root.hoverText !== ""
    onImplicitWidthChanged: root.positionTip()
  }
}
