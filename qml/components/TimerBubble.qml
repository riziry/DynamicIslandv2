import QtQuick

// The running timer beside the pill (left side) while music holds it: an orange progress ring with
// the time left stacked inside (minutes over seconds, or hours over minutes past the hour); hovered,
// the capsule shows when it ends (or that it's paused). Motion and shape: LiquidBubble.
LiquidBubble {
    id: tb
    side: -1

    readonly property var t: Backend.timer || ({})
    readonly property bool paused: t.paused || false
    readonly property string rem: t.remText || "0:00"
    readonly property var parts: rem.split(":")
    readonly property bool hours: parts.length >= 3
    readonly property string upper: hours ? parts[0] + "h" : parts[0]
    readonly property string lower: hours ? parts[1] : (parts.length > 1 ? parts[1] : "00")
    readonly property bool onBreak: t.phase === "break" || t.phase === "long"
    readonly property color tint: paused ? (Backend.theme.text2 || "#99f5f5f7")
        : onBreak ? (Backend.theme.green || "#30d158") : (Backend.theme.orange || "#ff9f0a")

    face: Component {
        Item {
            ProgressRing {
                anchors.centerIn: parent
                width: tb.h - 4
                height: width
                strokeWidth: 2.2
                progress: tb.t.progress || 0
                ringColor: tb.tint
            }
            Column {
                anchors.centerIn: parent
                anchors.verticalCenterOffset: 0.5
                spacing: -Math.round(tb.h * 0.12)

                // a countdown: digits drop in, but +1 min rolls them back up. The lower line is a step
                // smaller, like the clock bubble's minutes.
                RollingText {
                    anchors.horizontalCenter: parent.horizontalCenter
                    text: tb.upper
                    pixelSize: Math.round(tb.h * 0.34)
                    weight: Font.Bold
                    direction: -1
                    autoDirection: true
                    duration: Motion.slow
                    color: tb.tint
                }
                RollingText {
                    anchors.horizontalCenter: parent.horizontalCenter
                    text: tb.lower
                    pixelSize: Math.round(tb.h * 0.28)
                    weight: Font.DemiBold
                    direction: -1
                    autoDirection: true
                    duration: Motion.slow
                    color: tb.paused ? (Backend.theme.text3 || "#66f5f5f7") : (Backend.theme.text2 || "#99f5f5f7")
                }
            }
        }
    }

    extra: endsExtra

    Component {
        id: endsExtra
        // right-aligned on the left of the ring, with a little air before it (the ring fills the
        // circle, unlike the clock's digits)
        Item {
            implicitWidth: endsCol.width + Math.round(tb.h * 0.18)
            implicitHeight: endsCol.height
            Column {
                id: endsCol
                spacing: -Math.round(tb.h * 0.07)
                width: Math.max(endsLabel.implicitWidth, endsValue.implicitWidth)
                Text {
                    id: endsLabel
                    width: endsCol.width
                    horizontalAlignment: Text.AlignRight
                    // in a Focus session: "Focus ends" / "Break ends"
                    text: tb.paused ? "Paused" : ((tb.t.inSession || false) ? (tb.onBreak ? "Break ends" : "Focus ends") : "Ends")
                    font.family: Backend.theme.fontFamily || "Segoe UI"
                    font.pixelSize: Math.round(tb.h * 0.3)
                    font.weight: Font.Medium
                    color: Backend.theme.text2 || "#99f5f5f7"
                }
                Text {
                    id: endsValue
                    width: endsCol.width
                    horizontalAlignment: Text.AlignRight
                    text: tb.paused ? (tb.rem + " left") : (tb.t.endsClock || "")
                    font.family: Backend.theme.fontFamily || "Segoe UI"
                    font.pixelSize: Math.round(tb.h * 0.3)
                    font.weight: Font.DemiBold
                    color: Backend.theme.text || "#f5f5f7"
                }
            }
        }
    }
}
