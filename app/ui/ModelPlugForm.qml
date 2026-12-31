import QtQuick
import "Logic.js" as Logic

// "Plugar um Modelo" section: capsule target field, agent prompt copy helper, HF page detection,
// optional server/name fields, resumable download bar, and collapsible "Ver Formatos".
Column {
  id: root

  required property var theme
  required property var service
  property bool formatsOpen: false

  readonly property string targetKind: Logic.classifyModelTarget(targetField.text)
  readonly property bool hfPage: targetKind === "hf-page"
  readonly property bool server: targetKind === "server"
  readonly property bool busy: !!service && service.addingModel
  readonly property bool modelDownloadActive: !!service && ((service.addingModel && service.modelProgress >= 0) || service.modelPaused)
  readonly property bool canAdd: targetField.text.trim() !== "" && !busy && !hfPage
  readonly property bool fieldFocused: nameField.focused || targetField.focused || modelField.focused || keyField.focused

  width: parent ? parent.width : 0
  spacing: 10

  function tr(k) { return root.theme.t(k) }

  function clearForm() {
    nameField.text = ""
    targetField.text = ""
    modelField.text = ""
    keyField.text = ""
  }

  function submitModel() {
    if (!canAdd || !service) return
    service.addModel(Logic.buildModelRecipe(nameField.text.trim(), targetField.text, modelField.text, keyField.text))
  }

  function copyAgentRequest() {
    if (!service || typeof service.copyText !== "function") return
    var eng = service.engine || ""
    service.copyText(Logic.buildAgentModelPrompt(targetField.text, eng, tr))
  }

  Connections {
    target: root.service
    function onModelAdded() { root.clearForm() }
  }

  SectionTitle {
    subheading: true
    theme: root.theme
    text: root.theme.t("addModel")
  }

  UiField {
    id: targetField
    objectName: "modelTargetInput"
    width: parent.width
    theme: root.theme
    placeholderText: root.theme.t("form.run")
    actionText: root.modelDownloadActive ? "" : root.theme.t("form.save")
    actionEnabled: root.canAdd
    onAccepted: root.submitModel()
    onActionClicked: root.submitModel()
  }

  UiField {
    id: nameField
    objectName: "modelNameInput"
    visible: root.server || root.formatsOpen
    width: parent.width
    theme: root.theme
    placeholderText: root.theme.t("form.name")
    onAccepted: root.submitModel()
  }

  UiField {
    id: modelField
    visible: root.server
    width: parent.width
    theme: root.theme
    placeholderText: root.theme.t("form.model")
    onAccepted: root.submitModel()
  }

  UiField {
    id: keyField
    visible: root.server
    width: parent.width
    theme: root.theme
    password: true
    placeholderText: root.theme.t("form.key")
    onAccepted: root.submitModel()
  }

  UiDownload {
    objectName: "modelDownloadProgress"
    visible: root.modelDownloadActive
    width: parent.width
    theme: root.theme
    mode: "bar"
    bytes: root.service ? root.service.modelDownloadBytes : 0
    total: root.service ? root.service.modelDownloadTotal : 0
    rate: root.service ? root.service.modelDownloadRate : 0
    progress: root.service ? root.service.modelProgress : -1
    paused: !!root.service && root.service.modelPaused
    canResume: !root.busy
    onPauseRequested: if (root.service && typeof root.service.pauseModelDownload === "function") root.service.pauseModelDownload()
    onResumeRequested: if (root.service && typeof root.service.resumeModelDownload === "function") root.service.resumeModelDownload()
    onCancelRequested: if (root.service && typeof root.service.cancelModelDownload === "function") root.service.cancelModelDownload()
  }

  // Quiet status / error / HF page notice / agent hint line
  Text {
    id: statusOrHintText
    objectName: "agentPromptHint"
    readonly property string err: (root.service && root.service.recipeError) ? root.service.recipeError : ""
    width: parent.width
    wrapMode: Text.Wrap
    textFormat: Text.PlainText
    text: {
      if (err) return root.theme.t("error." + err)
      if (root.hfPage) return root.theme.t("form.hfPageHint")
      if (root.targetKind === "server") return root.theme.t("form.serverHint")
      if (root.targetKind === "link") return root.theme.t("form.linkHint")
      if (root.targetKind === "file") return root.theme.t("form.fileHint")
      return root.theme.t("form.agentHint")
    }
    color: err ? root.theme.dangerText : (root.hfPage ? root.theme.text : root.theme.textMuted)
    font.family: root.theme.fontFamily
    font.pixelSize: root.theme.fontSmall
  }

  // Copy request for agent button + quiet "Ver Formatos" toggle (wraps cleanly at 760x520)
  Flow {
    width: parent.width
    spacing: 12

    UiButton {
      objectName: "copyAgentPromptButton"
      theme: root.theme
      variant: root.hfPage ? "primary" : "soft"
      icon: "copy"
      copyAction: true
      text: root.theme.t("form.copyAgentPrompt")
      copiedLabel: root.theme.t("copied")
      onClicked: root.copyAgentRequest()
    }

    Item {
      width: Math.ceil(formatsLbl.implicitWidth)
      height: root.theme.controlHeight

      Text {
        id: formatsLbl
        objectName: "formatsToggle"
        anchors.verticalCenter: parent.verticalCenter
        width: Math.ceil(implicitWidth)
        textFormat: Text.PlainText
        text: root.formatsOpen ? root.theme.t("form.formatsHide") : root.theme.t("form.formatsToggle")
        color: formatsMouse.containsMouse ? root.theme.text : root.theme.textFaint
        font.family: root.theme.fontFamily
        font.pixelSize: root.theme.fontSmall
        font.underline: formatsMouse.containsMouse

        MouseArea {
          id: formatsMouse
          anchors.fill: parent
          anchors.margins: -4
          hoverEnabled: true
          cursorShape: Qt.PointingHandCursor
          onClicked: root.formatsOpen = !root.formatsOpen
        }
      }
    }
  }

  Text {
    objectName: "formatsDetailText"
    visible: root.formatsOpen
    width: parent.width
    wrapMode: Text.Wrap
    textFormat: Text.PlainText
    text: root.theme.t("form.formatsDetail")
    color: root.theme.textMuted
    font.family: root.theme.fontFamily
    font.pixelSize: root.theme.fontSmall
  }
}
