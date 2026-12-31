pragma ComponentBehavior: Bound
import QtQuick
import QtQuick.Effects

// Floating dark Liquid Glass surface for Qt 6 Quick (QSB ShaderEffect + MultiEffect).
// Captures only while active and visible; uses an owned Timer (never dangling Qt.callLater).
Item {
  id: root

  required property var theme
  property Item backdropSource: null
  property bool active: true
  property real radius: theme.radiusPopup
  property real tintAlpha: theme.floatAlpha
  property bool highlighted: false
  property bool hovered: false
  property color accentTint: "transparent"
  property real blurStrength: 1.0
  property real saturation: 1.6
  property real blurScale: 0.36
  property string elevation: "floating"
  property real squircle: 1.0
  property Item captureAnchorItem: null
  property real captureAnchorX: 0
  property real captureAnchorY: 0
  default property alias content: body.data

  readonly property bool floating: backdropSource !== null
  readonly property bool captureActive: floating && active && visible && width > 0 && height > 0
  property rect captureRect: Qt.rect(0, 0, 1, 1)
  property var activeSharpTex: dummyTex
  property var activeBlurTex: dummyTex

  signal backdropDirty()

  readonly property real padPx: elevation === "floating" ? 28
    : elevation === "panel" ? 16
    : elevation === "control" ? 8
    : 2

  readonly property real shorter: Math.max(1, Math.min(width, height))
  readonly property real bezelPx: Math.min(18, shorter * 0.22)
  readonly property real pullStrength: Math.min(1.0, 110 / shorter) * 0.14
  readonly property color resolvedTint: accentTint.a > 0.001 ? accentTint : theme.floatTint

  function computeCaptureRect() {
    if (!backdropSource) return Qt.rect(0, 0, 2, 2)
    var pt = captureAnchorItem
      ? captureAnchorItem.mapToItem(backdropSource, captureAnchorX - padPx, captureAnchorY - padPx)
      : root.mapToItem(backdropSource, -padPx, -padPx)
    return Qt.rect(pt.x, pt.y, Math.max(2, root.width + padPx * 2), Math.max(2, root.height + padPx * 2))
  }

  function refreshBackdrop() {
    if (!captureActive || !backdropSource) return
    captureRect = computeCaptureRect()
    backdropDirty()
  }

  function scheduleRefresh() {
    if (captureActive) refreshTimer.restart()
  }

  Timer {
    id: refreshTimer
    interval: 0
    repeat: false
    onTriggered: root.refreshBackdrop()
  }

  onCaptureActiveChanged: if (captureActive) { captureRect = computeCaptureRect(); backdropDirty() }
  onWidthChanged: scheduleRefresh()
  onHeightChanged: scheduleRefresh()
  onXChanged: if (!captureAnchorItem) scheduleRefresh()
  onYChanged: if (!captureAnchorItem) scheduleRefresh()
  onCaptureAnchorXChanged: scheduleRefresh()
  onCaptureAnchorYChanged: scheduleRefresh()
  onVisibleChanged: scheduleRefresh()

  ShaderEffectSource {
    id: dummyTex
    visible: false
    live: false
    width: 2; height: 2
    sourceItem: Rectangle { visible: false; width: 2; height: 2; color: root.resolvedTint }
  }

  Loader {
    id: blurLoader
    active: root.captureActive
    x: -root.padPx
    y: -root.padPx
    width: root.width + root.padPx * 2
    height: root.height + root.padPx * 2

    sourceComponent: Item {
      id: rig
      anchors.fill: parent
      readonly property size downSize: Qt.size(
        Math.max(8, Math.round(width * root.blurScale)),
        Math.max(8, Math.round(height * root.blurScale))
      )

      function runCapture() {
        sharpCap.scheduleUpdate()
        blurPass1Cap.scheduleUpdate()
        blurCap.scheduleUpdate()
        blurChain1.restart()
      }

      Timer {
        id: blurChain1
        interval: 1
        repeat: false
        onTriggered: {
          blurPass1Cap.scheduleUpdate()
          blurChain2.restart()
        }
      }
      Timer {
        id: blurChain2
        interval: 1
        repeat: false
        onTriggered: blurCap.scheduleUpdate()
      }

      Connections {
        target: root
        function onBackdropDirty() { rig.runCapture() }
      }

      ShaderEffectSource {
        id: sharpCap
        anchors.fill: parent
        sourceItem: root.backdropSource
        sourceRect: root.captureRect
        textureSize: rig.downSize
        live: false
        smooth: true
        visible: false
      }

      MultiEffect {
        id: blurFx1
        anchors.fill: parent
        source: sharpCap
        blurEnabled: true
        blurMax: 64
        blur: root.blurStrength
        autoPaddingEnabled: false
        visible: false
      }

      ShaderEffectSource {
        id: blurPass1Cap
        anchors.fill: parent
        sourceItem: blurFx1
        textureSize: rig.downSize
        live: false
        smooth: true
        visible: false
      }

      MultiEffect {
        id: blurFx2
        anchors.fill: parent
        source: blurPass1Cap
        blurEnabled: true
        blurMax: 64
        blur: root.blurStrength
        autoPaddingEnabled: false
        visible: false
      }

      ShaderEffectSource {
        id: blurCap
        anchors.fill: parent
        sourceItem: blurFx2
        textureSize: rig.downSize
        live: false
        smooth: true
        visible: false
      }

      Component.onCompleted: {
        root.captureRect = root.computeCaptureRect()
        root.activeSharpTex = sharpCap
        root.activeBlurTex = blurCap
        runCapture()
      }
      Component.onDestruction: {
        root.activeSharpTex = dummyTex
        root.activeBlurTex = dummyTex
      }
    }
  }

  ShaderEffect {
    x: -root.padPx
    y: -root.padPx
    width: root.width + root.padPx * 2
    height: root.height + root.padPx * 2

    readonly property vector2d itemSize: Qt.vector2d(width, height)
    readonly property vector2d halfSize: Qt.vector2d(root.width * 0.5, root.height * 0.5)
    readonly property vector4d geomParams: Qt.vector4d(root.radius, root.squircle, root.captureActive ? 1.0 : 0.0, 1.0)
    readonly property vector4d faceParams: Qt.vector4d(24 / 255, 0.84, 0.36, root.saturation)
    readonly property vector4d bendParams: Qt.vector4d(root.bezelPx, root.pullStrength, 0.0, 1.0)
    readonly property vector4d lightParams: Qt.vector4d(
      root.highlighted ? 0.28 : (root.hovered ? 0.24 : 0.19),
      0.065,
      0.38,
      0.0
    )
    readonly property vector4d tintColor: Qt.vector4d(root.resolvedTint.r, root.resolvedTint.g, root.resolvedTint.b, root.tintAlpha)
    readonly property vector4d baseColor: Qt.vector4d(root.resolvedTint.r, root.resolvedTint.g, root.resolvedTint.b, 1.0)
    readonly property vector4d shadowParams: {
      var boost = root.hovered ? 0.5 : (root.highlighted ? 0.4 : 0.0)
      if (root.elevation === "floating") return Qt.vector4d(10.0, 22.0, 0.46, boost)
      if (root.elevation === "panel") return Qt.vector4d(7.0, 12.0, 0.30, boost)
      if (root.elevation === "control") return Qt.vector4d(2.0, 4.0, 0.20, boost)
      return Qt.vector4d(0.0, 1.0, 0.0, boost)
    }
    readonly property vector4d pointerParams: Qt.vector4d(0.0, -1.0, 0.0, 0.0)
    readonly property vector4d accentRim: Qt.vector4d(1.0, 1.0, 1.0, root.highlighted ? 0.16 : 0.06)

    readonly property var sharpSrc: root.captureActive ? root.activeSharpTex : dummyTex
    readonly property var blurSrc: root.captureActive ? root.activeBlurTex : dummyTex

    fragmentShader: Qt.resolvedUrl("shaders/liquid_glass.frag.qsb")
  }

  Item {
    id: body
    anchors.fill: parent
  }
}
