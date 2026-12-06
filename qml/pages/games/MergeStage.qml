import QtQuick
import QtQuick.Layouts
import "../../components"

// Games page → Merge (4 x 4).
// `page` is the Games page: the games slice (`g`, `blocks`, …) and the shared effects.
Column {
    required property Item page
    // the board, for effects placed over it (floating points, confetti)
    readonly property Item grid: mergeGrid
    anchors.centerIn: parent
    spacing: 6
    visible: page.activeGame === "merge"
    transform: Translate { x: page.shakeX; y: page.shakeY }

    Rectangle {
        id: mergeBoard
        width: 230
        height: 230
        radius: 14
        color: Backend.theme.surface || "#0b0b0d"
        border.width: 1
        border.color: Backend.theme.hairline || "#20ffffff"

        Grid {
            id: mergeGrid
            anchors.centerIn: parent
            columns: 4
            rows: 4
            spacing: 6

            Repeater {
                model: (page.merge.cells || []).length
                delegate: Rectangle {
                    readonly property var cd: (page.merge.cells || [])[index] || ({})
                    width: 50
                    height: 50
                    radius: 10
                    color: (cd.val || 0) > 0 ? (cd.bg || "#222228") : "#0df5f5f7"
                    // big tiles get a bright rim
                    border.width: (cd.glow || false) ? 1.5 : 0
                    border.color: Qt.lighter(cd.bg || "#222228", 1.45)
                    scale: cd.pop ? 1.12 : 1.0
                    Behavior on scale { NumberAnimation { duration: Motion.ms(160); easing.type: Motion.pop } }
                    Behavior on color { ColorAnimation { duration: Motion.ms(140) } }

                    Text {
                        anchors.centerIn: parent
                        visible: (cd.val || 0) > 0
                        text: (cd.val || 0).toString()
                        font.family: Backend.theme.fontFamily || "Segoe UI"
                        font.pixelSize: (cd.val || 0) >= 1024 ? 13 : ((cd.val || 0) >= 128 ? 15 : 17)
                        font.weight: Font.Bold
                        color: cd.fg || "#f5f5f7"
                    }
                }
            }
        }

        // merged tiles throw off a ring
        Repeater {
            model: page.burstCells.length
            delegate: Rectangle {
                readonly property int cell: page.burstCells[index] || 0
                x: mergeGrid.x + (cell % 4) * 56
                y: mergeGrid.y + Math.floor(cell / 4) * 56
                width: 50
                height: 50
                radius: 12
                color: "transparent"
                border.width: 2
                border.color: Backend.theme.accent || "#0a84ff"
                scale: 1.0 + 0.45 * page.burstT
                opacity: (1.0 - page.burstT) * 0.85
                visible: page.burstT < 1
            }
        }

        Rectangle {
            anchors.fill: parent
            radius: parent.radius
            color: page.flashColor
            opacity: page.flashLevel
            visible: opacity > 0.005
        }

        MouseArea {
            anchors.fill: parent
            property point downPt: Qt.point(0, 0)
            property bool swiped: false
            onPressed: function(mouse) {
                page.forceActiveFocus()
                downPt = Qt.point(mouse.x, mouse.y)
                swiped = false
            }
            onPositionChanged: function(mouse) {
                if (!pressed || swiped) return
                var dx = mouse.x - downPt.x
                var dy = mouse.y - downPt.y
                if (Math.max(Math.abs(dx), Math.abs(dy)) >= 24) {
                    swiped = true
                    var dir = Math.abs(dx) > Math.abs(dy) ? (dx > 0 ? 1 : 3) : (dy > 0 ? 2 : 0)
                    Backend.dispatch("game:action", { id: "merge:move:" + dir })
                }
            }
        }
    }

    RowLayout {
        width: 230
        Text {
            text: "Arrows / WASD or drag"
            font.family: Backend.theme.fontFamily || "Segoe UI"
            font.pixelSize: 10
            color: Backend.theme.text3 || "#66f5f5f7"
            Layout.fillWidth: true
        }
        PillButton {
            pillHeight: 24
            fontSize: 11
            hPad: 10
            enabled: page.merge.canUndo || false
            text: "Undo"
            onClicked: Backend.dispatch("game:action", { id: "merge:undo" })
        }
    }
}
