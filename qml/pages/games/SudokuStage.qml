import QtQuick
import QtQuick.Layouts
import "../../components"

// Games page → Sudoku (9 x 9).
// `page` is the Games page: the games slice (`g`, `blocks`, …) and the shared effects.
RowLayout {
    required property Item page
    // the board, for effects placed over it (floating points, confetti)
    readonly property Item grid: sudokuGrid
    anchors.centerIn: parent
    spacing: 14
    visible: page.activeGame === "sudoku"
    transform: Translate { x: page.shakeX; y: page.shakeY }

    Rectangle {
        width: 228
        height: 228
        radius: 10
        color: Backend.theme.surface || "#0b0b0d"
        border.width: 1
        border.color: Backend.theme.hairline || "#22ffffff"

        Grid {
            id: sudokuGrid
            anchors.centerIn: parent
            columns: 9
            rows: 9
            spacing: 1

            Repeater {
                model: (page.sudoku.cells || []).length
                delegate: Rectangle {
                    id: sdCell
                    readonly property var cd: (page.sudoku.cells || [])[index] || ({})
                    width: 24
                    height: 24
                    radius: 3
                    z: popS > 1.01 ? 2 : 0

                    // per-cell feel: pop when filled, wobble on a clash, glow when a unit completes
                    property real popS: 1.0
                    property real wig: 0
                    property real glow: 0
                    scale: popS
                    transform: Translate { x: sdCell.wig }

                    Connections {
                        target: page
                        function onCellFx(kind, cells, origin) {
                            if (!page.fxMotion) return
                            var r = Math.floor(index / 9), c = index % 9
                            if ((kind === "place" || kind === "unit") && index === origin) {
                                sdPop.restart()
                            }
                            if (kind === "conflict" && index === origin) {
                                sdWig.restart()
                            } else if (kind === "unit" && cells.indexOf(index) >= 0) {
                                var orr = Math.floor(origin / 9), oc = origin % 9
                                sdGlow.delay = 30 * Math.max(Math.abs(r - orr), Math.abs(c - oc))
                                sdGlow.restart()
                            } else if (kind === "win") {
                                sdGlow.delay = 24 * (r + c)
                                sdGlow.restart()
                            }
                        }
                    }
                    SequentialAnimation {
                        id: sdPop
                        NumberAnimation { target: sdCell; property: "popS"; to: 1.24; duration: Motion.ms(90); easing.type: Easing.OutCubic }
                        NumberAnimation { target: sdCell; property: "popS"; to: 1.0; duration: Motion.ms(300); easing.type: Motion.pop }
                    }
                    SequentialAnimation {
                        id: sdWig
                        NumberAnimation { target: sdCell; property: "wig"; to: -3.5; duration: Motion.ms(45) }
                        NumberAnimation { target: sdCell; property: "wig"; to: 3.5; duration: Motion.ms(70) }
                        NumberAnimation { target: sdCell; property: "wig"; to: -2.5; duration: Motion.ms(60) }
                        NumberAnimation { target: sdCell; property: "wig"; to: 2; duration: Motion.ms(55) }
                        NumberAnimation { target: sdCell; property: "wig"; to: 0; duration: Motion.ms(50) }
                    }
                    SequentialAnimation {
                        id: sdGlow
                        property int delay: 0
                        PauseAnimation { duration: Motion.ms(sdGlow.delay) }
                        NumberAnimation { target: sdCell; property: "glow"; from: 1.0; to: 0.0; duration: Motion.ms(560); easing.type: Easing.OutCubic }
                    }

                    color: {
                        if (cd.selected) return Backend.theme.accentSoft || "#3d0a84ff"
                        if (cd.conflict) return Backend.theme.redSoft || "#3dff453a"
                        if (cd.sameVal) return "#24ffffff"
                        if (cd.peer) return "#10ffffff"
                        return (((Math.floor(index / 27) + Math.floor((index % 9) / 3)) % 2) === 0)
                            ? (Backend.theme.raised || "#17171b")
                            : (Backend.theme.surface || "#101014")
                    }
                    border.width: cd.selected ? 1.2 : 0
                    border.color: Backend.theme.accent || "#0a84ff"

                    Rectangle {
                        anchors.fill: parent
                        radius: parent.radius
                        color: Backend.theme.accent || "#0a84ff"
                        opacity: sdCell.glow * 0.55
                        visible: sdCell.glow > 0.005
                    }

                    Text {
                        anchors.centerIn: parent
                        visible: (cd.val || 0) > 0
                        text: (cd.val || 0).toString()
                        font.family: Backend.theme.fontFamily || "Segoe UI"
                        font.pixelSize: 13
                        font.weight: cd.given ? Font.Bold : Font.Medium
                        color: cd.conflict
                            ? (Backend.theme.red || "#ff453a")
                            : (cd.given ? (Backend.theme.text || "#f5f5f7") : (Backend.theme.accent || "#0a84ff"))
                    }

                    MouseArea {
                        anchors.fill: parent
                        cursorShape: Qt.PointingHandCursor
                        onClicked: {
                            page.forceActiveFocus()
                            Backend.dispatch("game:action", { id: "sd:cell:" + index })
                        }
                    }
                }
            }
        }

        Text {
            anchors.centerIn: parent
            visible: page.sudoku.busy || false
            text: "Generating puzzle…"
            font.family: Backend.theme.fontFamily || "Segoe UI"
            font.pixelSize: 12
            color: Backend.theme.text2 || "#99f5f5f7"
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

        // Difficulty Pills
        Row {
            spacing: 4
            Repeater {
                model: [
                    { id: "easy", label: "Easy" },
                    { id: "medium", label: "Med" },
                    { id: "hard", label: "Hard" }
                ]
                delegate: PillButton {
                    pillHeight: 24
                    fontSize: 11
                    hPad: 9
                    text: modelData.label
                    selected: (page.sudoku.diff || "easy") === modelData.id
                    onClicked: Backend.dispatch("game:action", { id: "sd:diff:" + modelData.id })
                }
            }
        }

        // 1..9 + Erase Pad
        Grid {
            columns: 3
            spacing: 5
            Repeater {
                model: [1, 2, 3, 4, 5, 6, 7, 8, 9, 0]
                delegate: Rectangle {
                    width: 34
                    height: 32
                    radius: 8
                    opacity: (modelData > 0 && page.sudoku.digitDone && page.sudoku.digitDone[modelData - 1]) ? 0.35 : 1.0
                    color: padMa.containsMouse ? (Backend.theme.hover || "#222228") : (Backend.theme.raised || "#17171b")

                    Text {
                        anchors.centerIn: parent
                        visible: modelData > 0
                        text: modelData.toString()
                        font.family: Backend.theme.fontFamily || "Segoe UI"
                        font.pixelSize: 13
                        font.weight: Font.DemiBold
                        color: Backend.theme.text || "#f5f5f7"
                    }

                    FluentIcon {
                        anchors.centerIn: parent
                        visible: modelData === 0
                        glyph: "\uE750"
                        iconSize: 12
                        iconColor: Backend.theme.text2 || "#99f5f5f7"
                    }

                    MouseArea {
                        id: padMa
                        anchors.fill: parent
                        hoverEnabled: true
                        cursorShape: Qt.PointingHandCursor
                        onClicked: Backend.dispatch("game:action", { id: "sd:pad:" + modelData })
                    }
                }
            }
        }
    }
}
