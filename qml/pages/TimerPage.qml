import QtQuick
import QtQuick.Layouts
import "../components"

Item {
    id: timerPage
    readonly property var t: Backend.timer || ({})
    readonly property bool running: t.running || false
    readonly property bool paused: t.paused || false
    // the Timer | Focus switch (setup only: a running countdown shows whichever it is)
    readonly property bool focusMode: t.focusMode || false
    readonly property bool inSession: t.inSession || false
    readonly property bool onBreak: t.phase === "break" || t.phase === "long"
    readonly property bool motion: (Backend.theme.animScale !== undefined ? Backend.theme.animScale : 1.0) > 0.01

    readonly property color orange: Backend.theme.orange || "#ff9f0a"
    readonly property color green: Backend.theme.green || "#30d158"
    // the running countdown's colour: orange for a timer or a focus phase, green on a break
    readonly property color tint: paused ? (Backend.theme.text3 || "#66f5f5f7") : (onBreak ? green : orange)
    readonly property color liveTint: onBreak ? green : orange

    function soft(c, a) { return Qt.rgba(c.r, c.g, c.b, a) }

    CascadeBeats { id: beats; pageKey: "timer"; count: 3 }

    // ---------------------------------------------------------------- shared pieces

    // One Focus setting: a caption over "− value +", the wheel adjusts it too.
    component FocusCell: Item {
        id: cell
        property string label: ""
        property string value: ""
        property string unit: ""
        property string field: ""
        Layout.fillWidth: true
        Layout.fillHeight: true

        Column {
            anchors.centerIn: parent
            spacing: 3

            Text {
                anchors.horizontalCenter: parent.horizontalCenter
                text: cell.label
                font.family: Backend.theme.fontFamily || "Segoe UI"
                font.pixelSize: 9
                font.weight: Font.Bold
                font.letterSpacing: 0.8
                color: Backend.theme.text3 || "#77f5f5f7"
            }

            Row {
                anchors.horizontalCenter: parent.horizontalCenter
                spacing: 1

                IconButton {
                    size: 22
                    glyph: "minus"
                    iconSize: 10
                    anchors.verticalCenter: parent.verticalCenter
                    opacity: cellHover.hovered ? 1.0 : 0.45
                    Behavior on opacity { NumberAnimation { duration: Motion.fast } }
                    onClicked: Backend.dispatch("timer:focusAdjust", { field: cell.field, delta: -1 })
                }

                Row {
                    anchors.verticalCenter: parent.verticalCenter
                    spacing: 1
                    RollingText {
                        anchors.bottom: parent.bottom
                        text: cell.value
                        pixelSize: 24
                        weight: Font.Light
                        autoDirection: true
                        duration: Motion.slow
                        color: Backend.theme.text || "#f5f5f7"
                    }
                    Text {
                        id: unitTxt
                        anchors.bottom: parent.bottom
                        anchors.bottomMargin: 4
                        text: cell.unit
                        font.family: Backend.theme.fontFamily || "Segoe UI"
                        font.pixelSize: 11
                        font.weight: Font.Medium
                        color: Backend.theme.text3 || "#77f5f5f7"
                    }
                }

                IconButton {
                    size: 22
                    glyph: "plus"
                    iconSize: 10
                    anchors.verticalCenter: parent.verticalCenter
                    opacity: cellHover.hovered ? 1.0 : 0.45
                    Behavior on opacity { NumberAnimation { duration: Motion.fast } }
                    onClicked: Backend.dispatch("timer:focusAdjust", { field: cell.field, delta: 1 })
                }
            }
        }

        HoverHandler { id: cellHover }
        WheelHandler {
            onWheel: function(event) {
                Backend.dispatch("timer:focusAdjust", { field: cell.field, delta: event.angleDelta.y > 0 ? 1 : -1 })
                event.accepted = true
            }
        }
    }

    // A Focus session drawn to scale: one segment per phase (focus orange, breaks green). While a
    // session runs, finished phases are solid, the running one fills with its countdown and the
    // rest are faint.
    component SessionStrip: Item {
        id: strip
        property var plan: []
        property int current: -1          // -1 = preview (everything solid)
        property real currentProgress: 0
        property real gap: 3
        implicitHeight: 6

        readonly property real totalMins: {
            let s = 0
            for (let i = 0; i < plan.length; i++) s += (plan[i].mins || 0)
            return Math.max(1, s)
        }
        readonly property real usable: Math.max(0, width - gap * Math.max(0, plan.length - 1))

        Row {
            anchors.fill: parent
            spacing: strip.gap

            Repeater {
                model: strip.plan.length
                delegate: Rectangle {
                    readonly property var seg: strip.plan[index] || ({})
                    readonly property bool isFocus: seg.phase === "focus"
                    readonly property color segColor: isFocus ? timerPage.orange : timerPage.green
                    readonly property bool done: strip.current >= 0 && index < strip.current
                    readonly property bool live: index === strip.current
                    width: strip.usable * (seg.mins || 0) / strip.totalMins
                    height: strip.height
                    radius: height / 2
                    color: (strip.current < 0 || done)
                        ? timerPage.soft(segColor, seg.phase === "break" ? 0.6 : 0.95)
                        : timerPage.soft(segColor, 0.16)

                    Behavior on width {
                        enabled: timerPage.motion
                        NumberAnimation { duration: Motion.slow; easing.type: Easing.OutCubic }
                    }

                    Rectangle {
                        visible: parent.live
                        height: parent.height
                        radius: parent.radius
                        width: Math.max(height, parent.width * Math.max(0, Math.min(1, strip.currentProgress)))
                        color: parent.segColor
                        Behavior on width {
                            enabled: timerPage.motion
                            NumberAnimation { duration: Motion.normal; easing.type: Easing.OutCubic }
                        }
                    }
                }
            }
        }
    }

    // ---------------------------------------------------------------- 1. Setup (not running)
    ColumnLayout {
        id: setupView
        anchors.fill: parent
        anchors.leftMargin: 20
        anchors.rightMargin: 20
        anchors.topMargin: 12
        anchors.bottomMargin: 6
        spacing: 9
        visible: opacity > 0.01
        opacity: timerPage.running ? 0.0 : 1.0
        scale: timerPage.running ? 0.95 : 1.0

        Behavior on opacity { NumberAnimation { duration: Motion.normal; easing.type: Easing.OutCubic } }
        Behavior on scale { NumberAnimation { duration: Motion.normal; easing.type: Easing.OutQuint } }

        RowLayout {
            Layout.fillWidth: true
            opacity: beats.beat(0)
            transform: Translate { y: beats.lift(0) }

            SegmentedControl {
                model: ["Timer", "Focus"]
                segWidth: 62
                segHeight: 24
                currentIndex: timerPage.focusMode ? 1 : 0
                onSelected: function(i) { Backend.dispatch("timer:mode", i === 1 ? "focus" : "timer") }
            }

            Item { Layout.fillWidth: true }

            Rectangle {
                implicitHeight: 22
                implicitWidth: endsRow.implicitWidth + 14
                radius: 11
                color: "#10ffffff"
                border.width: 1
                border.color: "#16ffffff"

                Row {
                    id: endsRow
                    anchors.centerIn: parent
                    spacing: 5
                    FluentIcon {
                        glyph: "clock"
                        iconSize: 11
                        iconColor: timerPage.orange
                        anchors.verticalCenter: parent.verticalCenter
                    }
                    Text {
                        text: timerPage.focusMode ? (timerPage.t.focusSetupEnds || "") : (timerPage.t.setupEnds || "")
                        font.family: Backend.theme.fontFamily || "Segoe UI"
                        font.pixelSize: 11
                        font.weight: Font.Medium
                        color: Backend.theme.text2 || "#aaf5f5f7"
                        anchors.verticalCenter: parent.verticalCenter
                    }
                }
            }
        }

        // The two setups share this space and trade places with a short slide + fade
        // (Timer sits to the left of Focus, like the switch).
        Item {
            Layout.fillWidth: true
            Layout.fillHeight: true
            clip: true

            // ---- Timer: dial + presets
            ColumnLayout {
                id: plainSetup
                width: parent.width
                height: parent.height
                spacing: 9
                visible: opacity > 0.01
                opacity: timerPage.focusMode ? 0.0 : 1.0
                x: timerPage.focusMode ? -24 : 0
                Behavior on opacity { enabled: timerPage.motion; NumberAnimation { duration: Motion.normal; easing.type: Easing.OutCubic } }
                Behavior on x { enabled: timerPage.motion; NumberAnimation { duration: Motion.slow; easing.type: Easing.OutCubic } }

                // Chrono Dial Box with -5 / -1 / +1 / +5 Quick Steppers & Wheel Scroll
                Rectangle {
                    Layout.fillWidth: true
                    Layout.preferredHeight: 74
                    radius: 18
                    opacity: beats.beat(1)
                    transform: Translate { y: beats.lift(1) }
                    color: "#0cffffff"
                    border.width: 1
                    border.color: "#16ffffff"

                    RowLayout {
                        anchors.fill: parent
                        anchors.leftMargin: 12
                        anchors.rightMargin: 12
                        spacing: 6

                        PillButton {
                            text: "-5m"
                            pillHeight: 30
                            hPad: 9
                            fontSize: 11
                            onClicked: Backend.dispatch("timer:adjust", -5)
                        }

                        IconButton {
                            size: 34
                            glyph: "minus"
                            iconSize: 13
                            normalBg: "#14ffffff"
                            hoverBg: "#26ffffff"
                            iconColor: Backend.theme.text || "#f5f5f7"
                            border.width: 1
                            border.color: "#18ffffff"
                            onClicked: Backend.dispatch("timer:adjust", -1)
                        }

                        ColumnLayout {
                            Layout.fillWidth: true
                            spacing: 0

                            RollingText {
                                text: timerPage.t.setupText || "5:00"
                                pixelSize: 40
                                weight: Font.Light
                                spacing: -0.6
                                duration: Motion.slow
                                // up for +, down for −, whichever stepper / wheel / preset changed it
                                autoDirection: true
                                color: Backend.theme.text || "#f5f5f7"
                                Layout.alignment: Qt.AlignHCenter
                            }

                            Text {
                                text: "scroll wheel to fine-tune"
                                font.family: Backend.theme.fontFamily || "Segoe UI"
                                font.pixelSize: 10
                                color: Backend.theme.text3 || "#66f5f5f7"
                                Layout.alignment: Qt.AlignHCenter
                            }
                        }

                        IconButton {
                            size: 34
                            glyph: "plus"
                            iconSize: 13
                            normalBg: "#14ffffff"
                            hoverBg: "#26ffffff"
                            iconColor: Backend.theme.text || "#f5f5f7"
                            border.width: 1
                            border.color: "#18ffffff"
                            onClicked: Backend.dispatch("timer:adjust", 1)
                        }

                        PillButton {
                            text: "+5m"
                            pillHeight: 30
                            hPad: 9
                            fontSize: 11
                            onClicked: Backend.dispatch("timer:adjust", 5)
                        }
                    }

                    WheelHandler {
                        onWheel: function(event) {
                            var d = event.angleDelta.y > 0 ? 1 : -1
                            Backend.dispatch("timer:adjust", d)
                            event.accepted = true
                        }
                    }
                }

                // Preset Pills + Primary Start Action Row
                RowLayout {
                    Layout.fillWidth: true
                    spacing: 8
                    opacity: beats.beat(2)
                    transform: Translate { y: beats.lift(2) }

                    Flow {
                        Layout.fillWidth: true
                        spacing: 5

                        Repeater {
                            model: (timerPage.t.presets || []).length
                            delegate: PillButton {
                                readonly property var preset: (timerPage.t.presets || [])[index] || ({})
                                text: preset.label || ""
                                pillHeight: 32
                                hPad: 11
                                fontSize: 11
                                selected: (preset.mins === timerPage.t.setupMins)
                                onClicked: Backend.dispatch("timer:preset", preset.mins)
                            }
                        }
                    }

                    PillButton {
                        pillHeight: 34
                        hPad: 18
                        glyph: "play"
                        text: "Start"
                        primary: true
                        onClicked: Backend.dispatch("timer:start")
                    }
                }

                Item { Layout.fillHeight: true }
            }

            // ---- Focus: focus / break / long break / rounds, the session to scale, Start
            ColumnLayout {
                id: focusSetup
                width: parent.width
                height: parent.height
                spacing: 9
                visible: opacity > 0.01
                opacity: timerPage.focusMode ? 1.0 : 0.0
                x: timerPage.focusMode ? 0 : 24
                Behavior on opacity { enabled: timerPage.motion; NumberAnimation { duration: Motion.normal; easing.type: Easing.OutCubic } }
                Behavior on x { enabled: timerPage.motion; NumberAnimation { duration: Motion.slow; easing.type: Easing.OutCubic } }

                Rectangle {
                    Layout.fillWidth: true
                    Layout.preferredHeight: 74
                    radius: 18
                    opacity: beats.beat(1)
                    transform: Translate { y: beats.lift(1) }
                    color: "#0cffffff"
                    border.width: 1
                    border.color: "#16ffffff"

                    RowLayout {
                        anchors.fill: parent
                        anchors.leftMargin: 4
                        anchors.rightMargin: 4
                        spacing: 0

                        FocusCell { label: "FOCUS"; field: "focus"; unit: "m"; value: String(timerPage.t.focusMins || 25) }
                        Rectangle { Layout.preferredWidth: 1; Layout.preferredHeight: 34; color: "#14ffffff" }
                        FocusCell { label: "BREAK"; field: "break"; unit: "m"; value: String(timerPage.t.breakMins || 5) }
                        Rectangle { Layout.preferredWidth: 1; Layout.preferredHeight: 34; color: "#14ffffff" }
                        FocusCell {
                            label: "LONG BREAK"
                            field: "long"
                            unit: (timerPage.t.longBreakMins || 0) > 0 ? "m" : ""
                            value: (timerPage.t.longBreakMins || 0) > 0 ? String(timerPage.t.longBreakMins) : "off"
                        }
                        Rectangle { Layout.preferredWidth: 1; Layout.preferredHeight: 34; color: "#14ffffff" }
                        FocusCell { label: "ROUNDS"; field: "rounds"; unit: "×"; value: String(timerPage.t.focusRounds || 4) }
                    }
                }

                RowLayout {
                    Layout.fillWidth: true
                    spacing: 12
                    opacity: beats.beat(2)
                    transform: Translate { y: beats.lift(2) }

                    ColumnLayout {
                        Layout.fillWidth: true
                        spacing: 6

                        Text {
                            Layout.fillWidth: true
                            text: (timerPage.t.focusRounds || 4) + " × " + (timerPage.t.focusMins || 25) + " min focus  ·  "
                                + (timerPage.t.focusPlanText || "") + " in all"
                            font.family: Backend.theme.fontFamily || "Segoe UI"
                            font.pixelSize: 11
                            font.weight: Font.Medium
                            color: Backend.theme.text2 || "#99f5f5f7"
                            elide: Text.ElideRight
                        }

                        SessionStrip {
                            Layout.fillWidth: true
                            implicitHeight: 7
                            plan: timerPage.t.focusPlan || []
                        }
                    }

                    PillButton {
                        pillHeight: 34
                        hPad: 16
                        glyph: "focus"
                        text: "Start focus"
                        primary: true
                        onClicked: Backend.dispatch("timer:focusStart")
                    }
                }

                Item { Layout.fillHeight: true }
            }
        }
    }

    // ---------------------------------------------------------------- 2. Running
    RowLayout {
        anchors.fill: parent
        anchors.leftMargin: 22
        anchors.rightMargin: 20
        anchors.topMargin: 14
        anchors.bottomMargin: 6
        spacing: 20
        visible: opacity > 0.01
        opacity: timerPage.running ? 1.0 : 0.0
        scale: timerPage.running ? 1.0 : 0.95

        Behavior on opacity { NumberAnimation { duration: Motion.normal; easing.type: Easing.OutCubic } }
        Behavior on scale { NumberAnimation { duration: Motion.normal; easing.type: Easing.OutQuint } }

        Item {
            Layout.preferredWidth: 142
            Layout.preferredHeight: 142
            // the same entrance as every page: opening the island on a running countdown
            opacity: beats.beat(0)
            transform: Translate { y: beats.lift(0) }

            // Soft halo in the ring colour while the countdown is live: two wide, faint strokes under the
            // ring (cheap vector shapes; a blur here re-ran on every tick of the countdown)
            Item {
                anchors.fill: parent
                opacity: (timerPage.running && !timerPage.paused) ? 1.0 : 0.0
                visible: opacity > 0.01
                Behavior on opacity { NumberAnimation { duration: Motion.slow } }

                ProgressRing {
                    anchors.fill: parent
                    anchors.margins: -5
                    strokeWidth: 18
                    progress: runRing.progress
                    trackColor: "transparent"
                    ringColor: timerPage.soft(timerPage.liveTint, 0.10)
                }
                ProgressRing {
                    anchors.fill: parent
                    anchors.margins: -2
                    strokeWidth: 12.5
                    progress: runRing.progress
                    trackColor: "transparent"
                    ringColor: timerPage.soft(timerPage.liveTint, 0.16)
                }
            }

            ProgressRing {
                id: runRing
                anchors.fill: parent
                strokeWidth: 8.5
                progress: timerPage.t.progress || 0
                ringColor: timerPage.tint
                Behavior on ringColor { ColorAnimation { duration: Motion.slow } }
            }

            Column {
                anchors.centerIn: parent
                spacing: 2

                RollingText {
                    id: remTxt
                    anchors.horizontalCenter: parent.horizontalCenter
                    text: timerPage.t.remText || "0:00"
                    pixelSize: 30
                    weight: Font.Light
                    direction: -1
                    // counts down, but +1 min (or the next phase) rolls up
                    autoDirection: true
                    duration: Motion.slow
                    color: Backend.theme.text || "#f5f5f7"

                    // dimmed while paused (a fixed dim, not an endless blink: no 60 fps repaint)
                    opacity: timerPage.paused ? 0.5 : 1.0
                    Behavior on opacity { NumberAnimation { duration: Motion.normal } }
                }

                Text {
                    anchors.horizontalCenter: parent.horizontalCenter
                    text: timerPage.inSession
                        ? (timerPage.t.phaseLabel || "").toLowerCase() + " · " + (timerPage.t.totalText || "0:00")
                        : "of " + (timerPage.t.totalText || "0:00")
                    font.family: Backend.theme.fontFamily || "Segoe UI"
                    font.pixelSize: 11
                    color: Backend.theme.text3 || "#66f5f5f7"
                }
            }
        }

        ColumnLayout {
            Layout.fillWidth: true
            spacing: timerPage.inSession ? 8 : 10
            opacity: beats.beat(1)
            transform: Translate { y: beats.lift(1) }

            Rectangle {
                implicitHeight: 22
                implicitWidth: stRow.implicitWidth + 14
                radius: 11
                color: timerPage.paused ? "#16ffffff" : timerPage.soft(timerPage.liveTint, 0.18)
                border.width: 1
                border.color: timerPage.paused ? "#22ffffff" : timerPage.soft(timerPage.liveTint, 0.27)
                Behavior on color { ColorAnimation { duration: Motion.slow } }

                Row {
                    id: stRow
                    anchors.centerIn: parent
                    spacing: 6
                    FluentIcon {
                        visible: timerPage.inSession
                        glyph: timerPage.onBreak ? "caffeine" : "focus"
                        iconSize: 11
                        iconColor: timerPage.paused ? (Backend.theme.text2 || "#99f5f5f7") : timerPage.liveTint
                        anchors.verticalCenter: parent.verticalCenter
                    }
                    Rectangle {
                        visible: !timerPage.inSession
                        width: 6
                        height: 6
                        radius: 3
                        color: timerPage.tint
                        anchors.verticalCenter: parent.verticalCenter
                    }
                    Text {
                        text: {
                            const base = timerPage.inSession
                                ? (timerPage.t.phaseLabel || "Focus") + "  " + (timerPage.t.round || 1) + "/" + (timerPage.t.rounds || 1)
                                : "Counting down"
                            return timerPage.paused ? (timerPage.inSession ? base + " · paused" : "Paused") : base
                        }
                        font.family: Backend.theme.fontFamily || "Segoe UI"
                        font.pixelSize: 11
                        font.weight: Font.DemiBold
                        color: timerPage.paused ? (Backend.theme.text2 || "#99f5f5f7") : timerPage.liveTint
                        anchors.verticalCenter: parent.verticalCenter
                    }
                }
            }

            Text {
                text: timerPage.t.runEnds || ""
                font.family: Backend.theme.fontFamily || "Segoe UI"
                font.pixelSize: 14
                font.weight: Font.Medium
                color: Backend.theme.text || "#f5f5f7"
                elide: Text.ElideRight
                Layout.fillWidth: true
            }

            // where this phase sits in the whole session
            SessionStrip {
                visible: timerPage.inSession
                Layout.fillWidth: true
                Layout.rightMargin: 4
                implicitHeight: 5
                gap: 2.5
                plan: timerPage.t.focusPlan || []
                current: timerPage.t.planIndex !== undefined ? timerPage.t.planIndex : -1
                currentProgress: timerPage.t.progress || 0
            }

            Row {
                spacing: 12
                Layout.topMargin: 2

                Column {
                    spacing: 4
                    IconButton {
                        size: 44
                        glyph: timerPage.paused ? "play" : "pause"
                        iconSize: 16
                        normalBg: timerPage.soft(timerPage.liveTint, 0.18)
                        hoverBg: timerPage.liveTint
                        iconColor: timerPage.liveTint
                        hoverIconColor: "#000000"
                        border.width: 1
                        border.color: timerPage.soft(timerPage.liveTint, 0.27)
                        onClicked: Backend.dispatch("timer:pauseToggle")
                    }
                    Text {
                        anchors.horizontalCenter: parent.horizontalCenter
                        text: timerPage.paused ? "Resume" : "Pause"
                        font.family: Backend.theme.fontFamily || "Segoe UI"
                        font.pixelSize: 10
                        color: Backend.theme.text2 || "#99f5f5f7"
                    }
                }

                // +1 min on a plain timer; Skip (to the next phase) in a Focus session
                Column {
                    spacing: 4
                    IconButton {
                        size: 44
                        glyph: timerPage.inSession ? "next" : "plus"
                        iconSize: timerPage.inSession ? 13 : 15
                        normalBg: "#14ffffff"
                        hoverBg: "#26ffffff"
                        iconColor: Backend.theme.text || "#f5f5f7"
                        border.width: 1
                        border.color: "#1effffff"
                        onClicked: Backend.dispatch(timerPage.inSession ? "timer:skip" : "timer:addMin")
                    }
                    Text {
                        anchors.horizontalCenter: parent.horizontalCenter
                        text: timerPage.inSession ? "Skip" : "+1 min"
                        font.family: Backend.theme.fontFamily || "Segoe UI"
                        font.pixelSize: 10
                        color: Backend.theme.text2 || "#99f5f5f7"
                    }
                }

                Column {
                    spacing: 4
                    IconButton {
                        size: 44
                        glyph: "close"
                        iconSize: 14
                        normalBg: Backend.theme.redSoft || "#2eff453a"
                        hoverBg: Backend.theme.red || "#ff453a"
                        iconColor: Backend.theme.red || "#ff453a"
                        hoverIconColor: "#ffffff"
                        border.width: 1
                        border.color: "#3aff453a"
                        onClicked: Backend.dispatch("timer:cancel")
                    }
                    Text {
                        anchors.horizontalCenter: parent.horizontalCenter
                        text: timerPage.inSession ? "End" : "Reset"
                        font.family: Backend.theme.fontFamily || "Segoe UI"
                        font.pixelSize: 10
                        color: Backend.theme.text2 || "#99f5f5f7"
                    }
                }
            }
        }
    }
}
