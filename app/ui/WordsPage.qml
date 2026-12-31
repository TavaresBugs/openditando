pragma ComponentBehavior: Bound
import QtQuick
import "Logic.js" as Logic

// Palavras page: long capsule field with primary "Adicionar" inside + grouped list (.gr).
Item {
  id: root

  required property var theme
  required property var service
  property bool compact: false
  property var editingEntry: null

  readonly property int padX: compact ? 18 : 32
  readonly property int padTop: compact ? 22 : 28
  readonly property int padBottom: compact ? 28 : 40
  readonly property bool canSave: wordField.text.trim() !== ""
  readonly property bool fieldFocused: wordField.focused || heardField.focused

  function startEdit(entry) {
    editingEntry = entry
    wordField.text = entry ? entry.word : ""
    heardField.text = entry ? (entry.heard || []).join(", ") : ""
    wordField.focusInput()
  }

  function resetForm() {
    editingEntry = null
    wordField.text = ""
    heardField.text = ""
  }

  function submit() {
    if (!canSave || !service) return
    service.addWord(wordField.text.trim(), Logic.parseHeard(heardField.text), editingEntry ? editingEntry.word : "")
    resetForm()
  }

  Flickable {
    id: flick
    anchors.fill: parent
    contentWidth: width
    contentHeight: body.implicitHeight + root.padTop + root.padBottom
    clip: true
    boundsBehavior: Flickable.StopAtBounds

    Column {
      id: body
      x: root.padX
      y: root.padTop
      width: flick.width - root.padX * 2
      spacing: 0

      SectionTitle { heading: true; theme: root.theme; text: root.theme.t("words") }

      Text {
        width: parent.width
        topPadding: 4
        wrapMode: Text.Wrap
        textFormat: Text.PlainText
        text: root.theme.t("wordsHint")
        color: root.theme.textMuted
        font.family: root.theme.fontFamily
        font.pixelSize: root.theme.fontBody
      }

      Item { width: parent.width; height: 14 }

      UiField {
        id: wordField
        objectName: "wordInput"
        width: parent.width
        theme: root.theme
        maximumLength: 60
        placeholderText: root.theme.t("form.word")
        actionText: root.editingEntry ? root.theme.t("form.change") : root.theme.t("form.save")
        actionEnabled: root.canSave
        onAccepted: root.submit()
        onActionClicked: root.submit()
        onEscapePressed: root.resetForm()
      }

      Column {
        visible: root.editingEntry !== null
        width: parent.width
        topPadding: 10
        spacing: 8

        Row {
          width: parent.width
          spacing: 8

          UiField {
            id: heardField
            objectName: "heardInput"
            width: parent.width - cancelEditBtn.width - 8
            height: root.theme.controlHeight
            theme: root.theme
            maximumLength: 200
            placeholderText: root.theme.t("form.heard")
            onAccepted: root.submit()
            onEscapePressed: root.resetForm()
          }

          UiButton {
            id: cancelEditBtn
            anchors.verticalCenter: parent.verticalCenter
            theme: root.theme
            text: root.theme.t("cancel")
            onClicked: root.resetForm()
          }
        }

        Text {
          width: parent.width
          wrapMode: Text.Wrap
          textFormat: Text.PlainText
          text: root.theme.t("form.wordHint")
          color: root.theme.textFaint
          font.family: root.theme.fontFamily
          font.pixelSize: root.theme.fontSmall
        }
      }

      Item { width: parent.width; height: 16 }

      Text {
        visible: !root.service || !root.service.words || root.service.words.length === 0
        width: parent.width
        topPadding: 24
        bottomPadding: 24
        horizontalAlignment: Text.AlignHCenter
        textFormat: Text.PlainText
        text: root.theme.t("wordsEmpty")
        color: root.theme.textMuted
        font.family: root.theme.fontFamily
        font.pixelSize: root.theme.fontBody
      }

      UiCard {
        visible: !!root.service && !!root.service.words && root.service.words.length > 0
        theme: root.theme

        Repeater {
          model: (root.service && root.service.words) ? root.service.words : []

          UiRow {
            id: wordRow
            required property var modelData
            required property int index
            readonly property string heardText: (modelData.heard || []).join(", ")

            theme: root.theme
            divider: index > 0
            interactive: true
            minHeight: root.theme.rowHeightCompact
            contentHeight: textCol.implicitHeight + 16
            onClicked: root.startEdit(wordRow.modelData)

            HoverHandler { id: wordHover }

            Column {
              id: textCol
              anchors {
                left: parent.left; leftMargin: root.theme.rowPadX
                right: rowActions.left; rightMargin: 12
                verticalCenter: parent.verticalCenter
              }
              spacing: 1

              Text {
                width: parent.width
                textFormat: Text.PlainText
                text: wordRow.modelData.word
                color: root.theme.text
                font.family: root.theme.fontFamily
                font.pixelSize: root.theme.fontBody
                font.weight: Font.Medium
                elide: Text.ElideRight
              }

              Text {
                visible: wordRow.heardText !== ""
                width: parent.width
                textFormat: Text.PlainText
                text: wordRow.heardText
                color: root.theme.textMuted
                font.family: root.theme.fontFamily
                font.pixelSize: root.theme.fontSmall
                elide: Text.ElideRight
              }
            }

            Row {
              id: rowActions
              anchors { right: parent.right; rightMargin: 8; verticalCenter: parent.verticalCenter }
              spacing: 2

              UiButton {
                objectName: "editWordButton"
                visible: wordHover.hovered
                theme: root.theme
                variant: "icon"
                icon: "edit"
                onClicked: root.startEdit(wordRow.modelData)
              }

              UiButton {
                objectName: "deleteWordButton"
                theme: root.theme
                variant: "icon"
                icon: "trash"
                confirmInPlace: true
                confirmLabel: root.theme.t("confirmDelete")
                onConfirmed: {
                  if (root.editingEntry && root.editingEntry.word === wordRow.modelData.word) root.resetForm()
                  root.service.removeWord(wordRow.modelData.word)
                }
              }
            }
          }
        }
      }
    }
  }
}
