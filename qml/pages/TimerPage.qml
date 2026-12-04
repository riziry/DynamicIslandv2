import QtQuick
import QtQuick.Layouts
import "../components"

Item {
    id: timerPage
    readonly property var t: Backend.timer || ({})
    readonly property bool running: t.running || false

    CascadeBeats { id: beats; pageKey: "timer"; count: 3 }

    // 1. Setup View (`!tRunning`)
    ColumnLayout {
        anchors.fill: parent
        anchors.leftMargin: 20
        anchors.rightMargin: 20
        anchors.topMargin: 12
        anchors.bottomMargin: 6
        spacing: 9
        visible: opacity > 0.01
        opacity: timerPage.running ? 0.0 : 1.0
        scale: timerPage.running ? 0.95 : 1.0

        Behavior on opacity { NumberAnimation { duration: 180; easing.type: Easing.OutCubic } }
        Behavior on scale { NumberAnimation { duration: 220; easing.type: Easing.OutQuint } }

        RowLayout {
            Layout.fillWidth: true
            opacity: beats.beat(0)
            transform: Translate { y: beats.lift(0) }
            Text {
                text: "FOCUS TIMER"
                font.family: Backend.theme.fontFamily || "Segoe UI"
                font.pixelSize: 10
                font.weight: Font.Bold
                font.letterSpacing: 0.8
                color: Backend.theme.text3 || "#77f5f5f7"
                Layout.fillWidth: true
            }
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
                        iconColor: Backend.theme.orange || "#ff9f0a"
                        anchors.verticalCenter: parent.verticalCenter
                    }
                    Text {
                        text: timerPage.t.setupEnds || ""
                        font.family: Backend.theme.fontFamily || "Segoe UI"
                        font.pixelSize: 11
                        font.weight: Font.Medium
                        color: Backend.theme.text2 || "#aaf5f5f7"
                        anchors.verticalCenter: parent.verticalCenter
                    }
                }
            }
        }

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
                        duration: 320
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
    }

    // 2. Running View (`tRunning`)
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

        Behavior on opacity { NumberAnimation { duration: 200; easing.type: Easing.OutCubic } }
        Behavior on scale { NumberAnimation { duration: 240; easing.type: Easing.OutQuint } }

        Item {
            Layout.preferredWidth: 142
            Layout.preferredHeight: 142

            // Soft halo in the ring colour while the countdown is live: two wide, faint strokes under the
            // ring (cheap vector shapes; a blur here re-ran on every tick of the countdown)
            Item {
                anchors.fill: parent
                opacity: (timerPage.running && !(timerPage.t.paused || false)) ? 1.0 : 0.0
                readonly property color haloBase: Backend.theme.orange || "#ff9f0a"
                visible: opacity > 0.01
                Behavior on opacity { NumberAnimation { duration: 300 } }

                ProgressRing {
                    anchors.fill: parent
                    anchors.margins: -5
                    strokeWidth: 18
                    progress: runRing.progress
                    trackColor: "transparent"
                    ringColor: Qt.rgba(parent.haloBase.r, parent.haloBase.g, parent.haloBase.b, 0.10)
                }
                ProgressRing {
                    anchors.fill: parent
                    anchors.margins: -2
                    strokeWidth: 12.5
                    progress: runRing.progress
                    trackColor: "transparent"
                    ringColor: Qt.rgba(parent.haloBase.r, parent.haloBase.g, parent.haloBase.b, 0.16)
                }
            }

            ProgressRing {
                id: runRing
                anchors.fill: parent
                strokeWidth: 8.5
                progress: timerPage.t.progress || 0
                ringColor: (timerPage.t.paused || false)
                    ? (Backend.theme.text3 || "#66f5f5f7")
                    : (Backend.theme.orange || "#ff9f0a")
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
                    // counts down, but +1 min rolls up
                    autoDirection: true
                    duration: 360
                    color: Backend.theme.text || "#f5f5f7"

                    SequentialAnimation on opacity {
                        running: timerPage.running && (timerPage.t.paused || false)
                        loops: Animation.Infinite
                        NumberAnimation { from: 1.0; to: 0.38; duration: 750 }
                        NumberAnimation { from: 0.38; to: 1.0; duration: 750 }
                    }
                }

                Text {
                    anchors.horizontalCenter: parent.horizontalCenter
                    text: "of " + (timerPage.t.totalText || "0:00")
                    font.family: Backend.theme.fontFamily || "Segoe UI"
                    font.pixelSize: 11
                    color: Backend.theme.text3 || "#66f5f5f7"
                }
            }
        }

        ColumnLayout {
            Layout.fillWidth: true
            spacing: 10

            Rectangle {
                implicitHeight: 22
                implicitWidth: stRow.implicitWidth + 14
                radius: 11
                color: (timerPage.t.paused || false) ? "#16ffffff" : (Backend.theme.orangeSoft || "#2eff9f0a")
                border.width: 1
                border.color: (timerPage.t.paused || false) ? "#22ffffff" : "#44ff9f0a"

                Row {
                    id: stRow
                    anchors.centerIn: parent
                    spacing: 6
                    Rectangle {
                        width: 6
                        height: 6
                        radius: 3
                        color: (timerPage.t.paused || false)
                            ? (Backend.theme.text3 || "#66f5f5f7")
                            : (Backend.theme.orange || "#ff9f0a")
                        anchors.verticalCenter: parent.verticalCenter
                    }
                    Text {
                        text: (timerPage.t.paused || false) ? "Paused" : "Counting down"
                        font.family: Backend.theme.fontFamily || "Segoe UI"
                        font.pixelSize: 11
                        font.weight: Font.DemiBold
                        color: (timerPage.t.paused || false)
                            ? (Backend.theme.text2 || "#99f5f5f7")
                            : (Backend.theme.orange || "#ff9f0a")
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

            Row {
                spacing: 12
                Layout.topMargin: 2

                Column {
                    spacing: 4
                    IconButton {
                        size: 44
                        glyph: (timerPage.t.paused || false) ? "play" : "pause"
                        iconSize: 16
                        normalBg: Backend.theme.orangeSoft || "#2eff9f0a"
                        hoverBg: Backend.theme.orange || "#ff9f0a"
                        iconColor: Backend.theme.orange || "#ff9f0a"
                        hoverIconColor: "#000000"
                        border.width: 1
                        border.color: "#44ff9f0a"
                        onClicked: Backend.dispatch("timer:pauseToggle")
                    }
                    Text {
                        anchors.horizontalCenter: parent.horizontalCenter
                        text: (timerPage.t.paused || false) ? "Resume" : "Pause"
                        font.family: Backend.theme.fontFamily || "Segoe UI"
                        font.pixelSize: 10
                        color: Backend.theme.text2 || "#99f5f5f7"
                    }
                }

                Column {
                    spacing: 4
                    IconButton {
                        size: 44
                        glyph: "plus"
                        iconSize: 15
                        normalBg: "#14ffffff"
                        hoverBg: "#26ffffff"
                        iconColor: Backend.theme.text || "#f5f5f7"
                        border.width: 1
                        border.color: "#1effffff"
                        onClicked: Backend.dispatch("timer:addMin")
                    }
                    Text {
                        anchors.horizontalCenter: parent.horizontalCenter
                        text: "+1 min"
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
                        text: "Reset"
                        font.family: Backend.theme.fontFamily || "Segoe UI"
                        font.pixelSize: 10
                        color: Backend.theme.text2 || "#99f5f5f7"
                    }
                }
            }
        }
    }
}
