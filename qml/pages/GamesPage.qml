import QtQuick
import QtQuick.Layouts
import "../components"
import "games"

Item {
    id: gamesPage
    readonly property var g: Backend.games || ({})
    readonly property string activeGame: g.activeGame || ""
    readonly property var ov: g.overlay || ({})
    readonly property var blocks: g.blocks || ({})
    readonly property var sudoku: g.sudoku || ({})
    readonly property var mines: g.mines || ({})
    readonly property var merge: g.merge || ({})

    CascadeBeats { id: beats; pageKey: "games"; count: 5; stagger: 40 }
    // the stagger the game cards (pages/games/GameMenu.qml) fade in with
    property alias cascade: beats

    // ======================================================================
    // Game feel: board shake, flashes, floating points, ripples, confetti.
    // Rust bumps `fx.seq` for every moment worth celebrating (or regretting): lines cleared,
    // tiles merged, a mine going off, a puzzle solved… and describes it in `fx`.
    // ======================================================================
    readonly property var fx: g.fx || ({})
    readonly property int fxSeq: fx.seq !== undefined ? fx.seq : 0
    readonly property bool fxMotion: (Backend.theme.animScale !== undefined ? Backend.theme.animScale : 1.0) > 0.01
    property int seenFxSeq: -1
    // cell the latest reveal / explosion started from (Mines ripple origin)
    property int revealOrigin: -1
    // the latest effect and when it played (the result card waits a beat after a dramatic one)
    property string lastFxKind: ""
    property double lastFxAt: 0
    // per-cell effects for the board delegates: "place", "conflict", "unit", "win", "boom"
    signal cellFx(string kind, var cells, int origin)

    Component.onCompleted: seenFxSeq = fxSeq
    onFxSeqChanged: {
        if (fxSeq === seenFxSeq) return
        seenFxSeq = fxSeq
        if ((fx.game || "") === "" || fx.game !== activeGame) return
        playFx(fx)
    }

    function playFx(f) {
        var kind = f.kind || ""
        var p = f.power || 0
        lastFxKind = kind
        lastFxAt = Date.now()
        if (kind === "lines") {
            shake(p, false)
            if ((f.sub || "").indexOf("Level") >= 0) bumpStat()
            flash("#ffffff", 0.06 + 0.1 * p)
            flashRowsNow(f.rows || [])
            popAtBlocksRows(f.text || "", f.sub || "", f.rows || [], p)
        } else if (kind === "drop") {
            thud()
        } else if (kind === "merge") {
            if (p >= 0.6) shake((p - 0.5) * 1.3, false)
            burstMergeCells(f.cells || [])
            popAtMergeCell(f.text || "", f.cell, p)
            bumpStat()
        } else if (kind === "blocked") {
            wiggle()
        } else if (kind === "boom") {
            revealOrigin = f.cell
            shake(1.0, false)
            flash(Backend.theme.red || "#ff453a", 0.32)
            cellFx("boom", [], f.cell)
        } else if (kind === "reveal") {
            revealOrigin = f.cell
            if (p > 0.01) shake(p, true)
        } else if (kind === "conflict" || kind === "place" || kind === "unit") {
            cellFx(kind, f.cells || [], f.cell)
            if (kind === "conflict") flash(Backend.theme.red || "#ff453a", 0.08)
        } else if (kind === "win" || kind === "best") {
            celebrate(f)
        } else if (kind === "over") {
            shake(p, false)
            flash(Backend.theme.red || "#ff453a", 0.22)
        }
    }

    // ---- board shake (a damped wobble applied to the active board) ----
    property real shakeT: 1
    property real shakeAmp: 0
    property real shakeKx: 1
    property real shakeKy: 0.45
    property real shakeFreq: 38
    readonly property real shakeX: shakeT >= 1 ? 0 : shakeAmp * shakeKx * Math.pow(1 - shakeT, 2) * Math.sin(shakeT * shakeFreq)
    readonly property real shakeY: shakeT >= 1 ? 0 : shakeAmp * shakeKy * Math.pow(1 - shakeT, 2) * Math.sin(shakeT * shakeFreq * 0.83 + 0.9)
    NumberAnimation { id: shakeAnim; target: gamesPage; property: "shakeT"; from: 0; to: 1; duration: Motion.ms(420) }

    function shake(power, vertical) {
        if (!fxMotion || power <= 0.01) return
        var dir = Math.random() < 0.5 ? -1 : 1
        shakeAmp = 1.5 + 9.5 * power
        shakeKx = (vertical ? 0.2 : 1.0) * dir
        shakeKy = vertical ? 1.0 : 0.45
        shakeFreq = 38
        shakeAnim.duration = Math.round(240 + 360 * power)
        shakeAnim.restart()
    }
    // a short downward thump (hard drop)
    function thud() {
        if (!fxMotion) return
        shakeAmp = 2.6; shakeKx = 0; shakeKy = 1; shakeFreq = 12
        shakeAnim.duration = 230
        shakeAnim.restart()
    }
    // a quick side-to-side "nope" (a move that changes nothing)
    function wiggle() {
        if (!fxMotion) return
        shakeAmp = 4.5; shakeKx = 1; shakeKy = 0; shakeFreq = 30
        shakeAnim.duration = 320
        shakeAnim.restart()
    }

    // ---- full-board flash ----
    property color flashColor: "#ffffff"
    property real flashLevel: 0
    NumberAnimation { id: flashAnim; target: gamesPage; property: "flashLevel"; to: 0; duration: Motion.ms(460); easing.type: Easing.OutCubic }
    function flash(col, strength) {
        if (!fxMotion) return
        flashColor = col
        flashLevel = strength
        flashAnim.restart()
    }

    // ---- Blocks: cleared rows flash and collapse ----
    property var flashRows: []
    property real rowFlashT: 1
    NumberAnimation { id: rowFlashAnim; target: gamesPage; property: "rowFlashT"; from: 0; to: 1; duration: Motion.ms(480); easing.type: Easing.OutCubic }
    function flashRowsNow(rows) {
        if (!fxMotion || rows.length === 0) return
        flashRows = rows
        rowFlashAnim.restart()
    }

    // ---- Merge: rings burst out of every merged tile ----
    property var burstCells: []
    property real burstT: 1
    NumberAnimation { id: burstAnim; target: gamesPage; property: "burstT"; from: 0; to: 1; duration: Motion.ms(460); easing.type: Easing.OutCubic }
    function burstMergeCells(cells) {
        if (!fxMotion || cells.length === 0) return
        burstCells = cells
        burstAnim.restart()
    }

    // ---- live stat chip bump ----
    property real statPop: 1
    SequentialAnimation {
        id: statPopAnim
        NumberAnimation { target: gamesPage; property: "statPop"; to: 1.14; duration: Motion.ms(90); easing.type: Easing.OutCubic }
        NumberAnimation { target: gamesPage; property: "statPop"; to: 1.0; duration: Motion.ms(280); easing.type: Motion.pop }
    }
    function bumpStat() { if (fxMotion) statPopAnim.restart() }

    // ---- floating "+points" labels ----
    function popup(text, sub, cx, cy, col, big) {
        if (!fxMotion || (text.length === 0 && sub.length === 0)) return
        popupComp.createObject(fxLayer, { cx: cx, cy: cy, text: text, sub: sub, col: col, big: big })
    }
    function popAtBlocksRows(text, sub, rows, p) {
        var avg = 9.5
        if (rows.length > 0) {
            var sum = 0
            for (var i = 0; i < rows.length; ++i) sum += rows[i]
            avg = sum / rows.length
        }
        var pt = blocksStage.grid.mapToItem(fxLayer, blocksStage.grid.width * 0.5, avg * 12 + 5.5)
        popup(text, sub, pt.x, pt.y, Backend.theme.accent || "#0a84ff", 1.0 + 0.45 * p)
    }
    function popAtMergeCell(text, cell, p) {
        var r = cell >= 0 ? Math.floor(cell / 4) : 1.5
        var c = cell >= 0 ? cell % 4 : 1.5
        // start just above the tile's own number so the two never sit on top of each other
        var pt = mergeStage.grid.mapToItem(fxLayer, c * 56 + 25, r * 56 + 8)
        popup(text, "", pt.x, pt.y, Backend.theme.accent || "#0a84ff", 0.9 + 0.5 * p)
    }

    // ---- wins: big label, confetti, a wave across the board ----
    function activeBoard() {
        if (activeGame === "blocks") return blocksStage.grid
        if (activeGame === "sudoku") return sudokuStage.grid
        if (activeGame === "mines") return minesStage.grid
        if (activeGame === "merge") return mergeStage.grid
        return null
    }
    function celebrate(f) {
        var b = activeBoard()
        if (!b || !fxMotion) return
        var pt = b.mapToItem(fxLayer, b.width * 0.5, b.height * 0.5)
        // games with a result card already say "Solved!" / "New best!"; Merge keeps playing at 2048
        if (activeGame === "merge") {
            popup(f.text || "", "", pt.x, pt.y, Backend.theme.yellow || "#ffd60a", 1.9)
        }
        flash(Backend.theme.accent || "#0a84ff", 0.16)
        shake(0.25, true)
        cellFx("win", [], f.cell)
        gameConfetti.originX = pt.x
        gameConfetti.originY = pt.y
        gameConfetti.burst()
    }

    Component {
        id: popupComp
        Item {
            id: pop
            property real cx: 0
            property real cy: 0
            property string text: ""
            property string sub: ""
            property color col: "#ffffff"
            property real big: 1.0
            property real rise: 0
            x: cx
            y: cy + rise
            opacity: 0
            scale: 0.5

            Column {
                anchors.horizontalCenter: parent.horizontalCenter
                anchors.verticalCenter: parent.verticalCenter
                spacing: -1

                Text {
                    anchors.horizontalCenter: parent.horizontalCenter
                    visible: pop.text.length > 0
                    text: pop.text
                    font.family: Backend.theme.fontFamily || "Segoe UI"
                    font.pixelSize: Math.round(15 * pop.big)
                    font.weight: Font.Black
                    font.features: { "tnum": 1 }
                    color: pop.col
                    style: Text.Outline
                    styleColor: "#a6000000"
                }
                Text {
                    anchors.horizontalCenter: parent.horizontalCenter
                    visible: pop.sub.length > 0
                    text: pop.sub
                    font.family: Backend.theme.fontFamily || "Segoe UI"
                    font.pixelSize: 11
                    font.weight: Font.Bold
                    color: Backend.theme.text || "#f5f5f7"
                    style: Text.Outline
                    styleColor: "#a6000000"
                }
            }

            SequentialAnimation {
                running: true
                ParallelAnimation {
                    NumberAnimation { target: pop; property: "opacity"; to: 1; duration: Motion.ms(110) }
                    NumberAnimation { target: pop; property: "scale"; to: 1; duration: Motion.ms(340); easing.type: Motion.pop; easing.overshoot: 2.4 }
                    NumberAnimation { target: pop; property: "rise"; to: -20; duration: Motion.ms(420); easing.type: Easing.OutCubic }
                }
                PauseAnimation { duration: Motion.ms(160) }
                ParallelAnimation {
                    NumberAnimation { target: pop; property: "rise"; to: -40; duration: Motion.ms(460); easing.type: Easing.InCubic }
                    NumberAnimation { target: pop; property: "opacity"; to: 0; duration: Motion.ms(460); easing.type: Easing.InCubic }
                }
                ScriptAction { script: pop.destroy() }
            }
        }
    }

    focus: visible
    Keys.onPressed: function(event) {
        if (gamesPage.activeGame !== "") {
            Backend.dispatch("game:key", event.key)
            event.accepted = true
        }
    }

    ColumnLayout {
        anchors.fill: parent
        anchors.leftMargin: 16
        anchors.rightMargin: 16
        anchors.topMargin: 10
        anchors.bottomMargin: 4
        spacing: 6

        // Header Row
        RowLayout {
            Layout.fillWidth: true
            Layout.preferredHeight: 28
            spacing: 6
            opacity: beats.beat(0)
            transform: Translate { y: beats.lift(0) }

            IconButton {
                visible: gamesPage.activeGame !== ""
                size: 26
                glyph: "\uE72B"
                iconSize: 12
                onClicked: Backend.dispatch("game:action", { id: "back" })
            }

            Text {
                text: {
                    if (gamesPage.activeGame === "blocks") return "Blocks"
                    if (gamesPage.activeGame === "sudoku") return "Sudoku"
                    if (gamesPage.activeGame === "mines") return "Mines"
                    if (gamesPage.activeGame === "merge") return "Merge"
                    return "Games"
                }
                font.family: Backend.theme.fontFamily || "Segoe UI"
                font.pixelSize: 13
                font.weight: Font.DemiBold
                color: Backend.theme.text || "#f5f5f7"
                Layout.fillWidth: true
            }

            // Live Stat Chips
            Rectangle {
                visible: gamesPage.activeGame !== ""
                implicitHeight: 22
                implicitWidth: chip1Txt.implicitWidth + 16
                radius: 11
                color: Backend.theme.raised || "#17171b"
                scale: gamesPage.statPop

                // digits roll as the level / clock / score changes
                RollingText {
                    id: chip1Txt
                    anchors.centerIn: parent
                    text: {
                        if (gamesPage.activeGame === "blocks") return "Level " + (gamesPage.blocks.level || 1)
                        if (gamesPage.activeGame === "sudoku") return gamesPage.sudoku.timeText || "0:00"
                        if (gamesPage.activeGame === "mines") return gamesPage.mines.timeText || "0:00"
                        if (gamesPage.activeGame === "merge") return "Score " + (gamesPage.merge.scoreText || "0")
                        return ""
                    }
                    pixelSize: 11
                    duration: Motion.ms(300)
                    color: Backend.theme.text2 || "#99f5f5f7"
                }
            }

            Rectangle {
                visible: gamesPage.activeGame !== ""
                implicitHeight: 22
                implicitWidth: chip2Row.implicitWidth + 16
                radius: 11
                color: "#12ffffff"
                border.width: 1
                border.color: "#1affffff"

                Row {
                    id: chip2Row
                    anchors.centerIn: parent
                    spacing: 5

                    FluentIcon {
                        visible: gamesPage.activeGame === "mines"
                        glyph: "flag"
                        iconSize: 10
                        iconColor: Backend.theme.accent || "#0a84ff"
                        anchors.verticalCenter: parent.verticalCenter
                    }

                    Text {
                        id: chip2Txt
                        anchors.verticalCenter: parent.verticalCenter
                        text: {
                            if (gamesPage.activeGame === "blocks") return "Best " + (gamesPage.blocks.bestText || "0")
                            if (gamesPage.activeGame === "sudoku") return gamesPage.sudoku.diffLabel || "Easy"
                            if (gamesPage.activeGame === "mines") return (gamesPage.mines.flagsLeft !== undefined ? gamesPage.mines.flagsLeft : 22) + " left"
                            if (gamesPage.activeGame === "merge") return "Best " + (gamesPage.merge.bestText || "0")
                            return ""
                        }
                        font.family: Backend.theme.fontFamily || "Segoe UI"
                        font.pixelSize: 11
                        font.features: { "tnum": 1 }
                        color: Backend.theme.accent || "#0a84ff"
                    }
                }
            }

            IconButton {
                visible: gamesPage.activeGame !== ""
                size: 26
                glyph: "\uE72C"
                iconSize: 11
                onClicked: Backend.dispatch("game:action", { id: "restart" })
            }
        }

        // Stage Container
        Item {
            Layout.fillWidth: true
            Layout.fillHeight: true

            // One file per board, in pages/games/. `page` (this page) gives them the games slice
            // and the shared effects (shake, flash, row flashes, bursts).
            GameMenu { page: gamesPage }
            BlocksStage { id: blocksStage; page: gamesPage }
            SudokuStage { id: sudokuStage; page: gamesPage }
            MinesStage { id: minesStage; page: gamesPage }
            MergeStage { id: mergeStage; page: gamesPage }
            GameOverlay { page: gamesPage }
        }
    }

    // floating labels and confetti sit above the boards
    Item {
        id: fxLayer
        anchors.fill: parent
        z: 30
    }

    ConfettiOverlay {
        id: gameConfetti
        anchors.fill: parent
        z: 31
    }
}
