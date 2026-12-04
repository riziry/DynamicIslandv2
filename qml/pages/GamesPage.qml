import QtQuick
import QtQuick.Layouts
import "../components"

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
    NumberAnimation { id: shakeAnim; target: gamesPage; property: "shakeT"; from: 0; to: 1; duration: 420 }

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
    NumberAnimation { id: flashAnim; target: gamesPage; property: "flashLevel"; to: 0; duration: 460; easing.type: Easing.OutCubic }
    function flash(col, strength) {
        if (!fxMotion) return
        flashColor = col
        flashLevel = strength
        flashAnim.restart()
    }

    // ---- Blocks: cleared rows flash and collapse ----
    property var flashRows: []
    property real rowFlashT: 1
    NumberAnimation { id: rowFlashAnim; target: gamesPage; property: "rowFlashT"; from: 0; to: 1; duration: 480; easing.type: Easing.OutCubic }
    function flashRowsNow(rows) {
        if (!fxMotion || rows.length === 0) return
        flashRows = rows
        rowFlashAnim.restart()
    }

    // ---- Merge: rings burst out of every merged tile ----
    property var burstCells: []
    property real burstT: 1
    NumberAnimation { id: burstAnim; target: gamesPage; property: "burstT"; from: 0; to: 1; duration: 460; easing.type: Easing.OutCubic }
    function burstMergeCells(cells) {
        if (!fxMotion || cells.length === 0) return
        burstCells = cells
        burstAnim.restart()
    }

    // ---- live stat chip bump ----
    property real statPop: 1
    SequentialAnimation {
        id: statPopAnim
        NumberAnimation { target: gamesPage; property: "statPop"; to: 1.14; duration: 90; easing.type: Easing.OutCubic }
        NumberAnimation { target: gamesPage; property: "statPop"; to: 1.0; duration: 280; easing.type: Easing.OutBack }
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
        var pt = blocksGrid.mapToItem(fxLayer, blocksGrid.width * 0.5, avg * 12 + 5.5)
        popup(text, sub, pt.x, pt.y, Backend.theme.accent || "#0a84ff", 1.0 + 0.45 * p)
    }
    function popAtMergeCell(text, cell, p) {
        var r = cell >= 0 ? Math.floor(cell / 4) : 1.5
        var c = cell >= 0 ? cell % 4 : 1.5
        // start just above the tile's own number so the two never sit on top of each other
        var pt = mergeGrid.mapToItem(fxLayer, c * 56 + 25, r * 56 + 8)
        popup(text, "", pt.x, pt.y, Backend.theme.accent || "#0a84ff", 0.9 + 0.5 * p)
    }

    // ---- wins: big label, confetti, a wave across the board ----
    function activeBoard() {
        if (activeGame === "blocks") return blocksGrid
        if (activeGame === "sudoku") return sudokuGrid
        if (activeGame === "mines") return minesGrid
        if (activeGame === "merge") return mergeGrid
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
                    NumberAnimation { target: pop; property: "opacity"; to: 1; duration: 110 }
                    NumberAnimation { target: pop; property: "scale"; to: 1; duration: 340; easing.type: Easing.OutBack; easing.overshoot: 2.4 }
                    NumberAnimation { target: pop; property: "rise"; to: -20; duration: 420; easing.type: Easing.OutCubic }
                }
                PauseAnimation { duration: 160 }
                ParallelAnimation {
                    NumberAnimation { target: pop; property: "rise"; to: -40; duration: 460; easing.type: Easing.InCubic }
                    NumberAnimation { target: pop; property: "opacity"; to: 0; duration: 460; easing.type: Easing.InCubic }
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
                    duration: 300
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

            // 0. 4-Card Menu
            RowLayout {
                anchors.fill: parent
                anchors.topMargin: 4
                anchors.bottomMargin: 6
                spacing: 8
                visible: gamesPage.activeGame === ""

                Repeater {
                    model: [
                        { id: "blocks", title: "Blocks", sub: "Stack & clear", glyph: "\uE74C", best: gamesPage.g.bestBlocks || "Play", col: "#7aa2f7" },
                        { id: "sudoku", title: "Sudoku", sub: "9×9 logic", glyph: "\uE80A", best: gamesPage.g.bestSudoku || "Play", col: "#bb9af7" },
                        { id: "mines", title: "Mines", sub: "16×9 sweep", glyph: "\uE7C1", best: gamesPage.g.bestMines || "Play", col: "#ff9e64" },
                        { id: "merge", title: "Merge", sub: "2048 slide", glyph: "\uE8B1", best: gamesPage.g.bestMerge || "Play", col: "#9ece6a" }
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
                        opacity: beats.beat(1 + index)
                        transform: [
                            Translate {
                                y: (!gCardMa.pressed && gCardMa.containsMouse) ? -2.5 : 0.0
                                Behavior on y { NumberAnimation { duration: 150; easing.type: Easing.OutCubic } }
                            },
                            Translate { y: beats.lift(1 + index) * 1.4 }
                        ]

                        Behavior on color { ColorAnimation { duration: 140 } }
                        Behavior on border.color { ColorAnimation { duration: 140 } }
                        Behavior on scale { NumberAnimation { duration: 140; easing.type: Easing.OutBack } }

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
                                Behavior on scale { enabled: beats.animScale > 0.01; NumberAnimation { duration: 260; easing.type: Easing.OutBack } }
                                Behavior on rotation { enabled: beats.animScale > 0.01; NumberAnimation { duration: 300; easing.type: Easing.OutBack } }
                                Behavior on color { ColorAnimation { duration: 160 } }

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
                                gamesPage.forceActiveFocus()
                                Backend.dispatch("game:action", { id: "open:" + modelData.id })
                            }
                        }
                    }
                }
            }

            // 1. Blocks Stage (10 x 20)
            RowLayout {
                anchors.centerIn: parent
                spacing: 18
                visible: gamesPage.activeGame === "blocks"
                transform: Translate { x: gamesPage.shakeX; y: gamesPage.shakeY }

                Rectangle {
                    id: blocksBoard
                    width: 126
                    height: 246
                    radius: 9
                    color: Backend.theme.surface || "#0b0b0d"
                    border.width: 1
                    border.color: Backend.theme.hairline || "#20ffffff"
                    // the board swells a touch when lines clear (eased in Rust)
                    scale: gamesPage.fxMotion ? (gamesPage.blocks.boardScale || 1.0) : 1.0

                    Grid {
                        id: blocksGrid
                        anchors.centerIn: parent
                        columns: 10
                        rows: 20
                        spacing: 1

                        Repeater {
                            model: (gamesPage.blocks.cells || []).length
                            delegate: Rectangle {
                                readonly property var cd: (gamesPage.blocks.cells || [])[index] || ""
                                width: 11
                                height: 11
                                radius: 2.2
                                color: (cd && cd.length > 0) ? cd : "#0cf5f5f7"
                            }
                        }
                    }

                    // cleared lines: a bright bar that flares and collapses where each row was
                    Repeater {
                        model: gamesPage.flashRows.length
                        delegate: Rectangle {
                            readonly property int row: gamesPage.flashRows[index] || 0
                            x: blocksGrid.x - 1
                            y: blocksGrid.y + row * 12 - 1
                            width: blocksGrid.width + 2
                            height: 13
                            radius: 3
                            color: "#ffffff"
                            opacity: (1.0 - gamesPage.rowFlashT) * 0.95
                            visible: gamesPage.rowFlashT < 1
                            transform: Scale {
                                origin.x: blocksGrid.width * 0.5
                                origin.y: 6.5
                                xScale: 1.0 + 0.12 * gamesPage.rowFlashT
                                yScale: 1.0 - 0.75 * gamesPage.rowFlashT
                            }
                        }
                    }

                    Rectangle {
                        anchors.fill: parent
                        radius: parent.radius
                        color: gamesPage.flashColor
                        opacity: gamesPage.flashLevel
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
                        opacity: (gamesPage.blocks.swapped || false) ? 0.45 : 1.0

                        Grid {
                            anchors.centerIn: parent
                            columns: 4
                            rows: 4
                            spacing: 1
                            Repeater {
                                model: (gamesPage.blocks.nextCells || []).length
                                delegate: Rectangle {
                                    readonly property var cd: (gamesPage.blocks.nextCells || [])[index] || ""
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
                        text: gamesPage.blocks.scoreText || "0"
                        pixelSize: 22
                        weight: Font.Light
                        duration: 300
                        color: Backend.theme.text || "#f5f5f7"
                    }

                    Text {
                        text: (gamesPage.blocks.lines || 0) + " lines · level " + (gamesPage.blocks.level || 1)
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
                                    gamesPage.forceActiveFocus()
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

            // 2. Sudoku Stage (9 x 9)
            RowLayout {
                anchors.centerIn: parent
                spacing: 14
                visible: gamesPage.activeGame === "sudoku"
                transform: Translate { x: gamesPage.shakeX; y: gamesPage.shakeY }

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
                            model: (gamesPage.sudoku.cells || []).length
                            delegate: Rectangle {
                                id: sdCell
                                readonly property var cd: (gamesPage.sudoku.cells || [])[index] || ({})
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
                                    target: gamesPage
                                    function onCellFx(kind, cells, origin) {
                                        if (!gamesPage.fxMotion) return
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
                                    NumberAnimation { target: sdCell; property: "popS"; to: 1.24; duration: 90; easing.type: Easing.OutCubic }
                                    NumberAnimation { target: sdCell; property: "popS"; to: 1.0; duration: 300; easing.type: Easing.OutBack }
                                }
                                SequentialAnimation {
                                    id: sdWig
                                    NumberAnimation { target: sdCell; property: "wig"; to: -3.5; duration: 45 }
                                    NumberAnimation { target: sdCell; property: "wig"; to: 3.5; duration: 70 }
                                    NumberAnimation { target: sdCell; property: "wig"; to: -2.5; duration: 60 }
                                    NumberAnimation { target: sdCell; property: "wig"; to: 2; duration: 55 }
                                    NumberAnimation { target: sdCell; property: "wig"; to: 0; duration: 50 }
                                }
                                SequentialAnimation {
                                    id: sdGlow
                                    property int delay: 0
                                    PauseAnimation { duration: sdGlow.delay }
                                    NumberAnimation { target: sdCell; property: "glow"; from: 1.0; to: 0.0; duration: 560; easing.type: Easing.OutCubic }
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
                                        gamesPage.forceActiveFocus()
                                        Backend.dispatch("game:action", { id: "sd:cell:" + index })
                                    }
                                }
                            }
                        }
                    }

                    Text {
                        anchors.centerIn: parent
                        visible: gamesPage.sudoku.busy || false
                        text: "Generating puzzle…"
                        font.family: Backend.theme.fontFamily || "Segoe UI"
                        font.pixelSize: 12
                        color: Backend.theme.text2 || "#99f5f5f7"
                    }

                    Rectangle {
                        anchors.fill: parent
                        radius: parent.radius
                        color: gamesPage.flashColor
                        opacity: gamesPage.flashLevel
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
                                selected: (gamesPage.sudoku.diff || "easy") === modelData.id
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
                                opacity: (modelData > 0 && gamesPage.sudoku.digitDone && gamesPage.sudoku.digitDone[modelData - 1]) ? 0.35 : 1.0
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

            // 3. Mines Stage (16 x 9)
            Column {
                anchors.centerIn: parent
                spacing: 6
                visible: gamesPage.activeGame === "mines"
                transform: Translate { x: gamesPage.shakeX; y: gamesPage.shakeY }

                Item {
                    width: minesGrid.width
                    height: minesGrid.height

                    Grid {
                        id: minesGrid
                        columns: 16
                        rows: 9
                        spacing: 2

                        Repeater {
                            model: (gamesPage.mines.cells || []).length
                            delegate: Item {
                                id: mCell
                                readonly property var cd: (gamesPage.mines.cells || [])[index] || ({})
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
                                    revealAnim.delay = Math.min(520, Math.round(distFrom(gamesPage.revealOrigin) * 26))
                                    revealAnim.restart()
                                }
                                function startMineShow() {
                                    if (!showMine) return
                                    mineAnim.delay = Math.min(760, Math.round(distFrom(gamesPage.revealOrigin) * 42))
                                    mineAnim.restart()
                                }

                                Component.onCompleted: openT = isOpen ? 1 : 0
                                onIsOpenChanged: {
                                    if (!isOpen) {
                                        revealAnim.stop()
                                        openT = 0
                                        popS = 1
                                    } else if (gamesPage.fxMotion && gamesPage.visible) {
                                        openT = 0
                                        // after this update settles, so the ripple origin is already known
                                        Qt.callLater(startReveal)
                                    } else {
                                        openT = 1
                                    }
                                }
                                onShowMineChanged: {
                                    if (showMine && !(cd.hit || false) && gamesPage.fxMotion && gamesPage.visible) {
                                        mineT = 0
                                        Qt.callLater(startMineShow)
                                    } else {
                                        mineAnim.stop()
                                        mineT = 1
                                    }
                                }
                                onIsFlagChanged: {
                                    if (gamesPage.fxMotion && !(gamesPage.mines.over || false)) flagPop.restart()
                                }

                                Connections {
                                    target: gamesPage
                                    function onCellFx(kind, cells, origin) {
                                        if (!gamesPage.fxMotion) return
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
                                    PauseAnimation { duration: revealAnim.delay }
                                    ParallelAnimation {
                                        NumberAnimation { target: mCell; property: "openT"; from: 0; to: 1; duration: 200; easing.type: Easing.OutCubic }
                                        NumberAnimation { target: mCell; property: "popS"; from: 0.8; to: 1.0; duration: 300; easing.type: Easing.OutBack }
                                    }
                                }
                                SequentialAnimation {
                                    id: mineAnim
                                    property int delay: 0
                                    PauseAnimation { duration: mineAnim.delay }
                                    NumberAnimation { target: mCell; property: "mineT"; from: 0; to: 1; duration: 320; easing.type: Easing.OutBack; easing.overshoot: 2.2 }
                                }
                                SequentialAnimation {
                                    id: flagPop
                                    NumberAnimation { target: mCell; property: "flagS"; from: 0.4; to: 1.25; duration: 140; easing.type: Easing.OutCubic }
                                    NumberAnimation { target: mCell; property: "flagS"; to: 1.0; duration: 220; easing.type: Easing.OutBack }
                                }
                                ParallelAnimation {
                                    id: boomAnim
                                    NumberAnimation { target: mCell; property: "ringT"; from: 0; to: 1; duration: 640; easing.type: Easing.OutCubic }
                                    SequentialAnimation {
                                        NumberAnimation { target: mCell; property: "popS"; to: 1.45; duration: 100; easing.type: Easing.OutCubic }
                                        NumberAnimation { target: mCell; property: "popS"; to: 1.0; duration: 420; easing.type: Easing.OutBack }
                                    }
                                }
                                SequentialAnimation {
                                    id: winWave
                                    property int delay: 0
                                    PauseAnimation { duration: winWave.delay }
                                    NumberAnimation { target: mCell; property: "popS"; to: 1.18; duration: 120; easing.type: Easing.OutCubic }
                                    NumberAnimation { target: mCell; property: "popS"; to: 1.0; duration: 260; easing.type: Easing.OutBack }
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
                        color: gamesPage.flashColor
                        opacity: gamesPage.flashLevel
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

            // 4. Merge (2048) Stage (4 x 4)
            Column {
                anchors.centerIn: parent
                spacing: 6
                visible: gamesPage.activeGame === "merge"
                transform: Translate { x: gamesPage.shakeX; y: gamesPage.shakeY }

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
                            model: (gamesPage.merge.cells || []).length
                            delegate: Rectangle {
                                readonly property var cd: (gamesPage.merge.cells || [])[index] || ({})
                                width: 50
                                height: 50
                                radius: 10
                                color: (cd.val || 0) > 0 ? (cd.bg || "#222228") : "#0df5f5f7"
                                // big tiles get a bright rim
                                border.width: (cd.glow || false) ? 1.5 : 0
                                border.color: Qt.lighter(cd.bg || "#222228", 1.45)
                                scale: cd.pop ? 1.12 : 1.0
                                Behavior on scale { NumberAnimation { duration: 160; easing.type: Easing.OutBack } }
                                Behavior on color { ColorAnimation { duration: 140 } }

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
                        model: gamesPage.burstCells.length
                        delegate: Rectangle {
                            readonly property int cell: gamesPage.burstCells[index] || 0
                            x: mergeGrid.x + (cell % 4) * 56
                            y: mergeGrid.y + Math.floor(cell / 4) * 56
                            width: 50
                            height: 50
                            radius: 12
                            color: "transparent"
                            border.width: 2
                            border.color: Backend.theme.accent || "#0a84ff"
                            scale: 1.0 + 0.45 * gamesPage.burstT
                            opacity: (1.0 - gamesPage.burstT) * 0.85
                            visible: gamesPage.burstT < 1
                        }
                    }

                    Rectangle {
                        anchors.fill: parent
                        radius: parent.radius
                        color: gamesPage.flashColor
                        opacity: gamesPage.flashLevel
                        visible: opacity > 0.005
                    }

                    MouseArea {
                        anchors.fill: parent
                        property point downPt: Qt.point(0, 0)
                        property bool swiped: false
                        onPressed: function(mouse) {
                            gamesPage.forceActiveFocus()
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
                        enabled: gamesPage.merge.canUndo || false
                        text: "Undo"
                        onClicked: Backend.dispatch("game:action", { id: "merge:undo" })
                    }
                }
            }

            // Pause / Game-Over Overlay. After a dramatic ending (a mine going off, game over, a win)
            // it waits a beat so the effect on the board is seen, then fades in.
            Rectangle {
                id: ovCard
                anchors.fill: parent
                radius: 14
                color: "#e6000000"
                z: 10
                property bool shown: false
                visible: opacity > 0.01
                opacity: shown ? 1.0 : 0.0
                Behavior on opacity { NumberAnimation { duration: 240; easing.type: Easing.OutCubic } }

                readonly property bool wanted: gamesPage.ov.active || false
                Component.onCompleted: shown = wanted
                onWantedChanged: {
                    if (!wanted) {
                        ovDelay.stop()
                        shown = false
                        return
                    }
                    // decide once this update has settled (the effect that ended the game arrives with it)
                    Qt.callLater(decide)
                }
                function decide() {
                    if (!wanted) return
                    var k = gamesPage.lastFxKind
                    var dramatic = gamesPage.fxMotion
                        && (Date.now() - gamesPage.lastFxAt) < 400
                        && (k === "boom" || k === "over" || k === "win" || k === "best")
                    if (dramatic) {
                        ovDelay.interval = (k === "boom") ? 950 : 700
                        ovDelay.restart()
                    } else {
                        shown = true
                    }
                }
                Timer {
                    id: ovDelay
                    onTriggered: ovCard.shown = ovCard.wanted
                }

                Column {
                    anchors.centerIn: parent
                    spacing: 8
                    scale: ovCard.shown ? 1.0 : 0.92
                    Behavior on scale { NumberAnimation { duration: 320; easing.type: Easing.OutBack } }

                    Text {
                        anchors.horizontalCenter: parent.horizontalCenter
                        text: gamesPage.ov.title || ""
                        font.family: Backend.theme.fontFamily || "Segoe UI"
                        font.pixelSize: 18
                        font.weight: Font.DemiBold
                        color: Backend.theme.text || "#f5f5f7"
                    }

                    Text {
                        anchors.horizontalCenter: parent.horizontalCenter
                        text: gamesPage.ov.sub || ""
                        font.family: Backend.theme.fontFamily || "Segoe UI"
                        font.pixelSize: 12
                        color: Backend.theme.text2 || "#99f5f5f7"
                    }

                    PillButton {
                        anchors.horizontalCenter: parent.horizontalCenter
                        pillHeight: 34
                        hPad: 18
                        primary: true
                        text: gamesPage.ov.btn || "Continue"
                        onClicked: Backend.dispatch("game:action", { id: "overlay_btn" })
                    }
                }
            }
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
