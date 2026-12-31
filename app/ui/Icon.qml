import QtQuick

// Crisp 1.6-stroke outline SVG icons matching plugin/window/Icon.qml + pause/play for UiDownload.
Item {
  id: root

  required property string name
  property color color: "#ededf0"
  property real size: 16

  implicitWidth: size
  implicitHeight: size

  readonly property string ink: "rgb("
    + Math.round(color.r * 255) + ","
    + Math.round(color.g * 255) + ","
    + Math.round(color.b * 255) + ")"

  readonly property var paths: ({
    home: "<path d='M3 10.5L12 3l9 7.5'/><path d='M5 9.5V20a1 1 0 0 0 1 1h4.5v-6h3v6H18a1 1 0 0 0 1-1V9.5'/>",
    words: "<path d='M4 4.5h16'/><path d='M4 10.5h12'/><path d='M4 16.5h8'/><path d='M17 13.5l3 3-3 3'/>",
    models: "<rect x='4' y='4' width='16' height='16' rx='3'/><rect x='9' y='9' width='6' height='6' rx='1'/><path d='M9 2v2M15 2v2M9 20v2M15 20v2M2 9h2M2 15h2M20 9h2M20 15h2'/>",
    languages: "<circle cx='12' cy='12' r='9'/><path d='M3 12h18'/><path d='M12 3a14 14 0 0 1 3.5 9A14 14 0 0 1 12 21a14 14 0 0 1-3.5-9A14 14 0 0 1 12 3z'/>",
    settings: "<circle cx='12' cy='12' r='3'/><path d='M19.4 15a1.6 1.6 0 0 0 .3 1.8l.1.1a2 2 0 1 1-2.8 2.8l-.1-.1a1.6 1.6 0 0 0-1.8-.3 1.6 1.6 0 0 0-1 1.5V21a2 2 0 1 1-4 0v-.1a1.6 1.6 0 0 0-1-1.5 1.6 1.6 0 0 0-1.8.3l-.1.1a2 2 0 1 1-2.8-2.8l.1-.1a1.6 1.6 0 0 0 .3-1.8 1.6 1.6 0 0 0-1.5-1H3a2 2 0 1 1 0-4h.1a1.6 1.6 0 0 0 1.5-1 1.6 1.6 0 0 0-.3-1.8l-.1-.1a2 2 0 1 1 2.8-2.8l.1.1a1.6 1.6 0 0 0 1.8.3H9a1.6 1.6 0 0 0 1-1.5V3a2 2 0 1 1 4 0v.1a1.6 1.6 0 0 0 1 1.5 1.6 1.6 0 0 0 1.8-.3l.1-.1a2 2 0 1 1 2.8 2.8l-.1.1a1.6 1.6 0 0 0-.3 1.8V9a1.6 1.6 0 0 0 1.5 1H21a2 2 0 1 1 0 4h-.1a1.6 1.6 0 0 0-1.5 1z'/>",
    mic: "<rect x='9' y='3' width='6' height='11' rx='3'/><path d='M5 11a7 7 0 0 0 14 0'/><path d='M12 18v3'/><path d='M8.5 21h7'/>",
    search: "<circle cx='11' cy='11' r='7'/><path d='M20 20l-4.2-4.2'/>",
    copy: "<rect x='9' y='9' width='11' height='11' rx='2'/><path d='M5 15H4a2 2 0 0 1-2-2V4a2 2 0 0 1 2-2h9a2 2 0 0 1 2 2v1'/>",
    trash: "<path d='M4 7h16'/><path d='M10 11v6'/><path d='M14 11v6'/><path d='M6 7l1 13a2 2 0 0 0 2 2h6a2 2 0 0 0 2-2l1-13'/><path d='M9 7V4a1 1 0 0 1 1-1h4a1 1 0 0 1 1 1v3'/>",
    check: "<path d='M5 12.5l4.5 4.5L19 7.5'/>",
    chevronDown: "<path d='M6 9l6 6 6-6'/>",
    chevronRight: "<path d='M9 6l6 6-6 6'/>",
    download: "<path d='M12 4.5v11'/><path d='M7.5 12L12 16.5l4.5-4.5'/><path d='M4 19.5h16'/>",
    plus: "<path d='M12 5v14'/><path d='M5 12h14'/>",
    close: "<path d='M6 6l12 12'/><path d='M18 6L6 18'/>",
    edit: "<path d='M16.5 4.5l3 3L8 19l-4 1 1-4L16.5 4.5z'/>",
    pause: "<path d='M9 6v12'/><path d='M15 6v12'/>",
    play: "<path d='M8 5.5l10 6.5-10 6.5z'/>"
  })

  readonly property string svg: "<svg xmlns='http://www.w3.org/2000/svg' viewBox='0 0 24 24' fill='none' stroke='"
    + ink + "' stroke-width='1.6' stroke-linecap='round' stroke-linejoin='round'>"
    + (paths[name] || "") + "</svg>"

  Image {
    anchors.fill: parent
    source: "data:image/svg+xml," + encodeURIComponent(root.svg)
    sourceSize: Qt.size(32, 32)
    fillMode: Image.PreserveAspectFit
    mipmap: true
    smooth: true
  }
}
