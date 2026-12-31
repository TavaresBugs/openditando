pragma ComponentBehavior: Bound
import QtQuick
import "Logic.js" as Logic

// Modelos page: TinyAsrCard, Outros Modelos, conditional Encontrados neste Computador, and ModelPlugForm.
Item {
  id: root

  required property var theme
  required property var service
  property bool compact: false
  property alias languagesOpen: tinyAsrCard.languagesOpen
  property alias formatsOpen: plugForm.formatsOpen

  readonly property int padX: compact ? 18 : 32
  readonly property int padTop: compact ? 22 : 28
  readonly property int padBottom: compact ? 28 : 40
  readonly property string activeModelId: (service && service.model) ? service.model.id : ""
  readonly property var foundModels: (service && service.foundModels) ? service.foundModels : []
  readonly property bool busy: !!service && service.addingModel
  readonly property bool fieldFocused: plugForm.fieldFocused || tinyAsrCard.filterFocused

  function tr(k) { return root.theme.t(k) }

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

      SectionTitle {
        heading: true
        theme: root.theme
        text: root.theme.t("nav.models")
      }

      Text {
        width: parent.width
        topPadding: 4
        wrapMode: Text.Wrap
        textFormat: Text.PlainText
        text: root.theme.t("modelsSubtitle")
        color: root.theme.textMuted
        font.family: root.theme.fontFamily
        font.pixelSize: root.theme.fontBody
      }

      Item { width: parent.width; height: 16 }

      // 1. TinyASR + collapsible languages drawer
      TinyAsrCard {
        id: tinyAsrCard
        theme: root.theme
        service: root.service
        activeModelId: root.activeModelId
      }

      Item { width: parent.width; height: 26 }

      // 2. Outros Modelos
      Column {
        visible: !!root.service && !!root.service.models && root.service.models.length > 0
        width: parent.width
        spacing: 12

        SectionTitle {
          subheading: true
          theme: root.theme
          text: root.theme.t("useOtherModel")
        }

        UiCard {
          theme: root.theme

          Repeater {
            model: (root.service && root.service.models) ? root.service.models : []

            UiRow {
              id: modelRow
              required property var modelData
              required property int index
              readonly property bool picked: root.activeModelId === modelData.id

              theme: root.theme
              divider: index > 0
              interactive: !picked
              onClicked: if (root.service) root.service.setModel(modelRow.modelData.id)

              HoverHandler { id: modelHover }

              Column {
                anchors {
                  left: parent.left; leftMargin: root.theme.rowPadX
                  right: modelActions.left; rightMargin: 12
                  verticalCenter: parent.verticalCenter
                }
                spacing: 1

                Text {
                  width: parent.width
                  textFormat: Text.PlainText
                  text: modelRow.modelData.name
                  color: root.theme.text
                  font.family: root.theme.fontFamily
                  font.pixelSize: root.theme.fontBody
                  font.weight: Font.Medium
                  elide: Text.ElideRight
                }

                Text {
                  width: parent.width
                  textFormat: Text.PlainText
                  text: root.theme.t(modelRow.modelData.here ? "here" : "internet")
                  color: root.theme.textMuted
                  font.family: root.theme.fontFamily
                  font.pixelSize: root.theme.fontSmall
                  elide: Text.ElideRight
                }
              }

              Row {
                id: modelActions
                anchors { right: parent.right; rightMargin: root.theme.rowPadX; verticalCenter: parent.verticalCenter }
                spacing: 6

                Row {
                  visible: modelRow.picked
                  anchors.verticalCenter: parent.verticalCenter
                  spacing: 6
                  Icon { anchors.verticalCenter: parent.verticalCenter; name: "check"; size: 14; color: root.theme.accentInk }
                  Text {
                    anchors.verticalCenter: parent.verticalCenter
                    width: Math.ceil(implicitWidth)
                    textFormat: Text.PlainText
                    text: root.theme.t("inUse")
                    color: root.theme.accentInk
                    font.family: root.theme.fontFamily
                    font.pixelSize: root.theme.fontBody
                    font.weight: Font.Medium
                  }
                }

                UiButton {
                  visible: !modelRow.picked
                  anchors.verticalCenter: parent.verticalCenter
                  theme: root.theme
                  text: root.theme.t("use")
                  onClicked: if (root.service) root.service.setModel(modelRow.modelData.id)
                }

                UiButton {
                  id: delModelBtn
                  visible: modelHover.hovered || delModelBtn.confirming
                  anchors.verticalCenter: parent.verticalCenter
                  theme: root.theme
                  variant: "icon"
                  icon: "trash"
                  confirmInPlace: true
                  confirmLabel: root.theme.t("confirmDelete")
                  onConfirmed: if (root.service) root.service.removeModel(modelRow.modelData.id)
                }
              }
            }
          }
        }

        Item { width: parent.width; height: 14 }
      }

      // 3. Discovered models on this computer
      Column {
        objectName: "foundModelsSection"
        visible: root.foundModels.length > 0
        width: parent.width
        spacing: 12

        SectionTitle {
          subheading: true
          theme: root.theme
          text: root.theme.t("foundHere")
        }

        UiCard {
          theme: root.theme

          Repeater {
            model: root.foundModels

            UiRow {
              id: foundRow
              required property var modelData
              required property int index

              theme: root.theme
              divider: index > 0

              Column {
                anchors {
                  left: parent.left; leftMargin: root.theme.rowPadX
                  right: foundAddBtn.left; rightMargin: 12
                  verticalCenter: parent.verticalCenter
                }
                spacing: 1

                Text {
                  width: parent.width
                  textFormat: Text.PlainText
                  text: Logic.formatFoundModelName(foundRow.modelData.name, root.tr)
                  color: root.theme.text
                  font.family: root.theme.fontFamily
                  font.pixelSize: root.theme.fontBody
                  font.weight: Font.Medium
                  elide: Text.ElideRight
                }

                Text {
                  visible: !!foundRow.modelData.detail
                  width: parent.width
                  textFormat: Text.PlainText
                  text: Logic.formatFoundModelDetail(foundRow.modelData.detail, root.tr)
                  color: root.theme.textMuted
                  font.family: root.theme.fontFamily
                  font.pixelSize: root.theme.fontSmall
                  elide: Text.ElideRight
                }
              }

              UiButton {
                id: foundAddBtn
                objectName: "addFoundModelButton_" + foundRow.index
                anchors { right: parent.right; rightMargin: root.theme.rowPadX; verticalCenter: parent.verticalCenter }
                theme: root.theme
                icon: "plus"
                text: root.theme.t("form.save")
                muted: root.busy
                hint: root.busy ? root.theme.t("oneDownloadAtATime") : ""
                onClicked: if (root.service && foundRow.modelData.recipe) root.service.addModel(foundRow.modelData.recipe)
              }
            }
          }
        }

        Item { width: parent.width; height: 14 }
      }

      // 4. Plugar um Modelo + agent request helper
      ModelPlugForm {
        id: plugForm
        theme: root.theme
        service: root.service
      }
    }
  }
}
