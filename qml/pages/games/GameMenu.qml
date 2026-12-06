import QtQuick
import QtQuick.Layouts
import "../../components"

// Games page → the four game cards.
// `page` is the Games page: the games slice (`g`, `blocks`, …) and the shared effects.
RowLayout {
    required property Item page
    anchors.fill: parent
    anchors.topMargin: 4
    anchors.bottomMargin: 6
    spacing: 8
    visible: page.activeGame === ""

    Repeater {
        model: [
            { id: "blocks", title: "Blocks", sub: "Stack & clear", glyph: "\uE74C", best: page.g.bestBlocks || "Play", col: "#7aa2f7" },
            { id: "sudoku", title: "Sudoku", sub: "9×9 logic", glyph: "\uE80A", best: page.g.bestSudoku || "Play", col: "#bb9af7" },
            { id: "mines", title: "Mines", sub: "16×9 sweep", glyph: "\uE7C1", best: page.g.bestMines || "Play", col: "#ff9e64" },
            { id: "merge", title: "Merge", sub: "2048 slide", glyph: "\uE8B1", best: page.g.bestMerge || "Play", col: "#9ece6a" }
        ]

        delegate: Rectangle {
            Layout.fillWidth: true
            Layout.fillHeight: true
            radius: 16
            color: gCardMa.containsMouse ? "#1affffff" : "#0dffffff"
            border.width: 1
            border.color: gCardMa.containsMouse
                ? Qt.rgba(Qt.color(modelData.col).r, Qt.color(modelData.col).g, Qt.color(modelData.col).b, 0.55)
                : "#16ffffff"
            scale: gCardMa.pressed ? 0.95 : 1.0
            opacity: page.cascade.beat(1 + index)
            transform: [
                Translate {
                    y: (!gCardMa.pressed && gCardMa.containsMouse) ? -2.5 : 0.0
                    Behavior on y { NumberAnimation { duration: Motion.ms(150); easing.type: Easing.OutCubic } }
                },
                Translate { y: page.cascade.lift(1 + index) * 1.4 }
            ]

            Behavior on color { ColorAnimation { duration: Motion.ms(140) } }
            Behavior on border.color { ColorAnimation { duration: Motion.ms(140) } }
            Behavior on scale { NumberAnimation { duration: Motion.ms(140); easing.type: Motion.pop } }

            Column {
                anchors.centerIn: parent
                spacing: 6

                Rectangle {
                    anchors.horizontalCenter: parent.horizontalCenter
                    width: 42
                    height: 42
                    radius: 12
                    color: Qt.rgba(Qt.color(modelData.col).r, Qt.color(modelData.col).g, Qt.color(modelData.col).b, gCardMa.containsMouse ? 0.30 : 0.20)
                    scale: gCardMa.containsMouse ? 1.1 : 1.0
                    rotation: gCardMa.containsMouse ? -6 : 0
                    Behavior on scale { enabled: page.cascade.animScale > 0.01; NumberAnimation { duration: Motion.ms(260); easing.type: Motion.pop } }
                    Behavior on rotation { enabled: page.cascade.animScale > 0.01; NumberAnimation { duration: Motion.ms(300); easing.type: Motion.pop } }
                    Behavior on color { ColorAnimation { duration: Motion.ms(160) } }

                    FluentIcon {
                        anchors.centerIn: parent
                        glyph: modelData.glyph
                        iconSize: 18
                        iconColor: modelData.col
                    }
                }

                Text {
                    anchors.horizontalCenter: parent.horizontalCenter
                    text: modelData.title
                    font.family: Backend.theme.fontFamily || "Segoe UI"
                    font.pixelSize: 13
                    font.weight: Font.DemiBold
                    color: Backend.theme.text || "#f5f5f7"
                }

                Text {
                    anchors.horizontalCenter: parent.horizontalCenter
                    text: modelData.sub
                    font.family: Backend.theme.fontFamily || "Segoe UI"
                    font.pixelSize: 10
                    color: Backend.theme.text3 || "#66f5f5f7"
                }

                Text {
                    anchors.horizontalCenter: parent.horizontalCenter
                    text: modelData.best
                    font.family: Backend.theme.fontFamily || "Segoe UI"
                    font.pixelSize: 10
                    font.weight: Font.DemiBold
                    color: Backend.theme.accent || "#0a84ff"
                }
            }

            MouseArea {
                id: gCardMa
                anchors.fill: parent
                hoverEnabled: true
                cursorShape: Qt.PointingHandCursor
                onClicked: {
                    Backend.setKeyboardFocusAllowed(true, true)
                    page.forceActiveFocus()
                    Backend.dispatch("game:action", { id: "open:" + modelData.id })
                }
            }
        }
    }
}
