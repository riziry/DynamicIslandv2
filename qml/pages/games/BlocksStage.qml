import QtQuick
import QtQuick.Layouts
import "../../components"

// Games page → Blocks (10 x 20).
// `page` is the Games page: the games slice (`g`, `blocks`, …) and the shared effects.
RowLayout {
    required property Item page
    // the board, for effects placed over it (floating points, confetti)
    readonly property Item grid: blocksGrid
    anchors.centerIn: parent
    spacing: 18
    visible: page.activeGame === "blocks"
    transform: Translate { x: page.shakeX; y: page.shakeY }

    Rectangle {
        id: blocksBoard
        width: 126
        height: 246
        radius: 9
        color: Backend.theme.surface || "#0b0b0d"
        border.width: 1
        border.color: Backend.theme.hairline || "#20ffffff"
        // the board swells a touch when lines clear (eased in Rust)
        scale: page.fxMotion ? (page.blocks.boardScale || 1.0) : 1.0

        Grid {
            id: blocksGrid
            anchors.centerIn: parent
            columns: 10
            rows: 20
            spacing: 1

            Repeater {
                model: (page.blocks.cells || []).length
                delegate: Rectangle {
                    readonly property var cd: (page.blocks.cells || [])[index] || ""
                    width: 11
                    height: 11
                    radius: 2.2
                    color: (cd && cd.length > 0) ? cd : "#0cf5f5f7"
                }
            }
        }

        // cleared lines: a bright bar that flares and collapses where each row was
        Repeater {
            model: page.flashRows.length
            delegate: Rectangle {
                readonly property int row: page.flashRows[index] || 0
                x: blocksGrid.x - 1
                y: blocksGrid.y + row * 12 - 1
                width: blocksGrid.width + 2
                height: 13
                radius: 3
                color: "#ffffff"
                opacity: (1.0 - page.rowFlashT) * 0.95
                visible: page.rowFlashT < 1
                transform: Scale {
                    origin.x: blocksGrid.width * 0.5
                    origin.y: 6.5
                    xScale: 1.0 + 0.12 * page.rowFlashT
                    yScale: 1.0 - 0.75 * page.rowFlashT
                }
            }
        }

        Rectangle {
            anchors.fill: parent
            radius: parent.radius
            color: page.flashColor
            opacity: page.flashLevel
            visible: opacity > 0.005
        }
    }

    ColumnLayout {
        spacing: 8

        Text {
            text: "NEXT"
            font.family: Backend.theme.fontFamily || "Segoe UI"
            font.pixelSize: 10
            font.weight: Font.Bold
            color: Backend.theme.text3 || "#66f5f5f7"
        }

        Rectangle {
            width: 52
            height: 52
            radius: 8
            color: Backend.theme.raised || "#17171b"
            opacity: (page.blocks.swapped || false) ? 0.45 : 1.0

            Grid {
                anchors.centerIn: parent
                columns: 4
                rows: 4
                spacing: 1
                Repeater {
                    model: (page.blocks.nextCells || []).length
                    delegate: Rectangle {
                        readonly property var cd: (page.blocks.nextCells || [])[index] || ""
                        width: 10
                        height: 10
                        radius: 2
                        color: (cd && cd.length > 0) ? cd : "transparent"
                    }
                }
            }

            MouseArea {
                anchors.fill: parent
                cursorShape: Qt.PointingHandCursor
                onClicked: Backend.dispatch("game:action", { id: "blocks:swap" })
            }
        }

        RollingText {
            text: page.blocks.scoreText || "0"
            pixelSize: 22
            weight: Font.Light
            duration: Motion.ms(300)
            color: Backend.theme.text || "#f5f5f7"
        }

        Text {
            text: (page.blocks.lines || 0) + " lines · level " + (page.blocks.level || 1)
            font.family: Backend.theme.fontFamily || "Segoe UI"
            font.pixelSize: 11
            color: Backend.theme.text2 || "#99f5f5f7"
        }

        Grid {
            columns: 3
            spacing: 5
            Repeater {
                model: [
                    { cmd: "left", glyph: "\uE72B" },
                    { cmd: "up", glyph: "\uE72C" },
                    { cmd: "right", glyph: "\uE72A" },
                    { cmd: "drop", glyph: "\uE74B" },
                    { cmd: "swap", glyph: "\uE8AB" },
                    { cmd: "pause", glyph: "\uE769" }
                ]
                delegate: IconButton {
                    size: 28
                    glyph: modelData.glyph
                    iconSize: 11
                    normalBg: Backend.theme.raised || "#17171b"
                    iconColor: Backend.theme.text || "#f5f5f7"
                    onClicked: {
                        page.forceActiveFocus()
                        Backend.dispatch("game:action", { id: "blocks:" + modelData.cmd })
                    }
                }
            }
        }

        Text {
            text: "← → move · ↑ rotate · Space drop"
            font.family: Backend.theme.fontFamily || "Segoe UI"
            font.pixelSize: 10
            color: Backend.theme.text3 || "#66f5f5f7"
        }
    }
}
