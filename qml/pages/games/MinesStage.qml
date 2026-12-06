import QtQuick
import QtQuick.Layouts
import "../../components"

// Games page → Mines (16 x 9).
// `page` is the Games page: the games slice (`g`, `blocks`, …) and the shared effects.
Column {
    required property Item page
    // the board, for effects placed over it (floating points, confetti)
    readonly property Item grid: minesGrid
    anchors.centerIn: parent
    spacing: 6
    visible: page.activeGame === "mines"
    transform: Translate { x: page.shakeX; y: page.shakeY }

    Item {
        width: minesGrid.width
        height: minesGrid.height

        Grid {
            id: minesGrid
            columns: 16
            rows: 9
            spacing: 2

            Repeater {
                model: (page.mines.cells || []).length
                delegate: Item {
                    id: mCell
                    readonly property var cd: (page.mines.cells || [])[index] || ({})
                    readonly property bool isOpen: cd.open || false
                    readonly property bool isFlag: cd.flag || false
                    readonly property bool showMine: (cd.mine || false) && !isFlag

                    // openT: 0 looks closed, 1 fully open. Driven per cell so a flood fill
                    // ripples outward from the click instead of appearing all at once.
                    property real openT: 0
                    property real popS: 1.0
                    property real ringT: 1.0
                    property real mineT: 1.0
                    property real flagS: 1.0

                    width: 21
                    height: 21
                    z: (popS > 1.01 || ringT < 1) ? 2 : 0
                    scale: popS

                    function distFrom(o) {
                        if (o < 0) return 0
                        var dr = Math.floor(index / 16) - Math.floor(o / 16)
                        var dc = index % 16 - o % 16
                        return Math.sqrt(dr * dr + dc * dc)
                    }
                    function startReveal() {
                        if (!isOpen) return
                        revealAnim.delay = Math.min(520, Math.round(distFrom(page.revealOrigin) * 26))
                        revealAnim.restart()
                    }
                    function startMineShow() {
                        if (!showMine) return
                        mineAnim.delay = Math.min(760, Math.round(distFrom(page.revealOrigin) * 42))
                        mineAnim.restart()
                    }

                    Component.onCompleted: openT = isOpen ? 1 : 0
                    onIsOpenChanged: {
                        if (!isOpen) {
                            revealAnim.stop()
                            openT = 0
                            popS = 1
                        } else if (page.fxMotion && page.visible) {
                            openT = 0
                            // after this update settles, so the ripple origin is already known
                            Qt.callLater(startReveal)
                        } else {
                            openT = 1
                        }
                    }
                    onShowMineChanged: {
                        if (showMine && !(cd.hit || false) && page.fxMotion && page.visible) {
                            mineT = 0
                            Qt.callLater(startMineShow)
                        } else {
                            mineAnim.stop()
                            mineT = 1
                        }
                    }
                    onIsFlagChanged: {
                        if (page.fxMotion && !(page.mines.over || false)) flagPop.restart()
                    }

                    Connections {
                        target: page
                        function onCellFx(kind, cells, origin) {
                            if (!page.fxMotion) return
                            if (kind === "boom" && index === origin) {
                                boomAnim.restart()
                            } else if (kind === "win") {
                                winWave.delay = (Math.floor(index / 16) + index % 16) * 16
                                winWave.restart()
                            }
                        }
                    }

                    SequentialAnimation {
                        id: revealAnim
                        property int delay: 0
                        PauseAnimation { duration: Motion.ms(revealAnim.delay) }
                        ParallelAnimation {
                            NumberAnimation { target: mCell; property: "openT"; from: 0; to: 1; duration: Motion.ms(200); easing.type: Easing.OutCubic }
                            NumberAnimation { target: mCell; property: "popS"; from: 0.8; to: 1.0; duration: Motion.ms(300); easing.type: Motion.pop }
                        }
                    }
                    SequentialAnimation {
                        id: mineAnim
                        property int delay: 0
                        PauseAnimation { duration: Motion.ms(mineAnim.delay) }
                        NumberAnimation { target: mCell; property: "mineT"; from: 0; to: 1; duration: Motion.ms(320); easing.type: Motion.pop; easing.overshoot: 2.2 }
                    }
                    SequentialAnimation {
                        id: flagPop
                        NumberAnimation { target: mCell; property: "flagS"; from: 0.4; to: 1.25; duration: Motion.ms(140); easing.type: Easing.OutCubic }
                        NumberAnimation { target: mCell; property: "flagS"; to: 1.0; duration: Motion.ms(220); easing.type: Motion.pop }
                    }
                    ParallelAnimation {
                        id: boomAnim
                        NumberAnimation { target: mCell; property: "ringT"; from: 0; to: 1; duration: Motion.ms(640); easing.type: Easing.OutCubic }
                        SequentialAnimation {
                            NumberAnimation { target: mCell; property: "popS"; to: 1.45; duration: Motion.ms(100); easing.type: Easing.OutCubic }
                            NumberAnimation { target: mCell; property: "popS"; to: 1.0; duration: Motion.ms(420); easing.type: Motion.pop }
                        }
                    }
                    SequentialAnimation {
                        id: winWave
                        property int delay: 0
                        PauseAnimation { duration: Motion.ms(winWave.delay) }
                        NumberAnimation { target: mCell; property: "popS"; to: 1.18; duration: Motion.ms(120); easing.type: Easing.OutCubic }
                        NumberAnimation { target: mCell; property: "popS"; to: 1.0; duration: Motion.ms(260); easing.type: Motion.pop }
                    }

                    // opened look
                    Rectangle {
                        anchors.fill: parent
                        radius: 4
                        color: (mCell.cd.hit || false) ? (Backend.theme.red || "#ff453a") : "#0cf5f5f7"
                    }

                    // closed cover, fades away as the cell opens
                    Rectangle {
                        anchors.fill: parent
                        radius: 4
                        color: mMa.containsMouse ? (Backend.theme.hover || "#2c2c34") : (Backend.theme.raised || "#1c1c22")
                        opacity: (mCell.cd.hit || false) ? 0.0 : (1.0 - mCell.openT)
                        visible: opacity > 0.005
                    }

                    Text {
                        anchors.centerIn: parent
                        visible: mCell.isOpen && (mCell.cd.adj || 0) > 0 && !(mCell.cd.mine || false)
                        opacity: mCell.openT
                        text: (mCell.cd.adj || 0).toString()
                        font.family: Backend.theme.fontFamily || "Segoe UI"
                        font.pixelSize: 11
                        font.weight: Font.Bold
                        color: ["#000000", "#7aa2f7", "#9ece6a", "#f7768e", "#bb9af7", "#ff9e64", "#7dcfff", "#e0af68", "#f5f5f7"][mCell.cd.adj || 1]
                    }

                    FluentIcon {
                        anchors.centerIn: parent
                        visible: (mCell.cd.flag || false) || (mCell.cd.mine || false) || (mCell.cd.wrongFlag || false)
                        opacity: mCell.showMine ? mCell.mineT : 1.0
                        scale: mCell.isFlag ? mCell.flagS : (mCell.showMine ? (0.3 + 0.7 * mCell.mineT) : 1.0)
                        glyph: (mCell.cd.wrongFlag || false) ? "" : (mCell.isFlag ? "" : "")
                        iconSize: 10
                        iconColor: mCell.isFlag ? (Backend.theme.orange || "#ff9f0a") : (Backend.theme.red || "#ff453a")
                    }

                    // shock ring from the mine that went off
                    Rectangle {
                        anchors.centerIn: parent
                        width: 21
                        height: 21
                        radius: 10.5
                        color: "transparent"
                        border.width: 2
                        border.color: Backend.theme.red || "#ff453a"
                        scale: 1.0 + 3.4 * mCell.ringT
                        opacity: (1.0 - mCell.ringT) * 0.9
                        visible: mCell.ringT < 1
                    }

                    MouseArea {
                        id: mMa
                        anchors.fill: parent
                        hoverEnabled: true
                        acceptedButtons: Qt.LeftButton | Qt.RightButton
                        cursorShape: Qt.PointingHandCursor
                        onClicked: function(mouse) {
                            Backend.dispatch("game:action", {
                                id: "mines:cell:" + index,
                                right: (mouse.button === Qt.RightButton)
                            })
                        }
                    }
                }
            }
        }

        Rectangle {
            anchors.fill: parent
            anchors.margins: -3
            radius: 7
            color: page.flashColor
            opacity: page.flashLevel
            visible: opacity > 0.005
        }
    }

    Text {
        anchors.horizontalCenter: parent.horizontalCenter
        text: "Left-click dig or chord · Right-click flag"
        font.family: Backend.theme.fontFamily || "Segoe UI"
        font.pixelSize: 10
        color: Backend.theme.text3 || "#66f5f5f7"
    }
}
