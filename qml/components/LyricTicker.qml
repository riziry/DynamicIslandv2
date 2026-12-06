import QtQuick
import QtQuick.Effects

// The line being sung, on the closed music pill (synced lyrics). A new line rolls up into place
// while the old one rolls away above it; between lines the song's title sits there, dimmed.
// A line a little too wide is drawn a touch smaller; a much wider one glides once to show its end,
// finishing before the next line. Nothing loops: the pill can sit over games and video.
//
// `line` is the island slice's `pillLyric`: { text, title, seq, dur }. The slice is re-pushed for
// many reasons, so only a new `seq` rolls; the same seq with different words (a new song's title
// before its lyrics) just swaps them.
Item {
    id: tk
    property var line: ({})
    property int pixelSize: 12
    // the line rolling in is part of the `text` moment
    readonly property bool motionOn: Motion.enabled("text")
    clip: true

    property Slot cur: slotA
    property Slot old: slotB
    property int lastSeq: -1

    component Slot: Item {
        id: sl
        property string text: ""
        property bool dim: false
        property real rise: 0
        property real scrollX: 0
        width: tk.width
        height: tk.height
        // the line's width at full size; scaled down to 0.84 at most to fit, the rest glides
        readonly property real natural: tm.advanceWidth
        readonly property real fit: natural > 0 ? Math.max(0.84, Math.min(1.0, tk.width / natural)) : 1.0
        readonly property real overflow: Math.max(0, natural * fit - tk.width)

        TextMetrics { id: tm; font: label.font; text: sl.text }
        Text {
            id: label
            text: sl.text
            font.family: Backend.theme.fontFamily || "Segoe UI"
            font.pixelSize: tk.pixelSize
            font.weight: sl.dim ? Font.Medium : Font.DemiBold
            color: sl.dim ? (Backend.theme.text2 || "#a6f5f5f7") : (Backend.theme.text || "#f5f5f7")
            anchors.verticalCenter: parent.verticalCenter
            x: sl.overflow > 0 ? 0 : (tk.width - sl.natural * sl.fit) / 2
            transformOrigin: Item.Left
            scale: sl.fit
            transform: Translate { x: sl.scrollX; y: sl.rise }
        }
    }

    // While a line is wider than the room, its ends fade instead of being cut: the left fade grows
    // as the line glides away from its start, the right one goes as its end comes into view. The
    // mask (a layer) is on only then; a line that fits costs nothing.
    readonly property bool fading: motionOn
        && ((slotA.opacity > 0.01 && slotA.overflow > 0) || (slotB.opacity > 0.01 && slotB.overflow > 0))
    readonly property real fadeL: cur ? Math.min(12, -cur.scrollX) : 0
    readonly property real fadeR: cur ? Math.min(14, cur.overflow + cur.scrollX) : 0

    Item {
        id: lane
        anchors.fill: parent
        layer.enabled: tk.fading
        layer.effect: MultiEffect {
            // threshold 0.5 + spread 1 = the mask's alpha 0..1 eases the line 0..1 (a soft fade);
            // threshold 0 would let everything through
            maskEnabled: true
            maskSource: edgeMask
            maskThresholdMin: 0.5
            maskSpreadAtMin: 1.0
        }
        Slot { id: slotA }
        Slot { id: slotB; opacity: 0 }
    }

    Item {
        id: edgeMask
        anchors.fill: parent
        visible: false
        layer.enabled: tk.fading
        Rectangle {
            anchors.fill: parent
            gradient: Gradient {
                orientation: Gradient.Horizontal
                GradientStop { position: 0.0; color: tk.fadeL > 0.5 ? "transparent" : "white" }
                GradientStop { position: Math.min(0.45, tk.fadeL / Math.max(1, tk.width)); color: "white" }
                GradientStop { position: Math.max(0.55, 1 - tk.fadeR / Math.max(1, tk.width)); color: "white" }
                GradientStop { position: 1.0; color: tk.fadeR > 0.5 ? "transparent" : "white" }
            }
        }
    }

    // read straight from `line` (not from bindings derived from it: their update order against
    // this handler isn't guaranteed)
    function sync() {
        const l = tk.line || {}
        const hasText = (l.text || "").length > 0
        const words = hasText ? l.text : (l.title || "")
        const seq = l.seq !== undefined ? l.seq : 0
        if (seq !== lastSeq) {
            const first = lastSeq < 0
            lastSeq = seq
            if (first) {
                cur.text = words
                cur.dim = !hasText
                return
            }
            roll(words, !hasText)
        } else if (cur.text !== words || cur.dim !== !hasText) {
            cur.text = words
            cur.dim = !hasText
            cur.scrollX = 0
        }
    }
    onLineChanged: sync()
    Component.onCompleted: sync()

    function roll(words, dim) {
        rollAnim.stop()
        scrollTimer.stop()
        scrollAnim.stop()
        const incoming = old
        const outgoing = cur
        incoming.text = words
        incoming.dim = dim
        incoming.scrollX = 0
        cur = incoming
        old = outgoing
        if (motionOn) {
            rollAnim.start()
        } else {
            outgoing.opacity = 0
            incoming.opacity = 1
            incoming.rise = 0
        }
        scrollTimer.restart()
    }

    ParallelAnimation {
        id: rollAnim
        // the old line lifts away quickly; the new one rises in a touch slower and settles
        NumberAnimation { target: tk.old; property: "rise"; to: -tk.height * 0.62; duration: Motion.dur("text", 300); easing.type: Motion.exit }
        NumberAnimation { target: tk.old; property: "opacity"; to: 0; duration: Motion.dur("text", 220); easing.type: Motion.exit }
        NumberAnimation { target: tk.cur; property: "rise"; from: tk.height * 0.62; to: 0; duration: Motion.dur("text", 460); easing: Motion.curve("text", Easing.OutCubic) }
        NumberAnimation { target: tk.cur; property: "opacity"; from: 0; to: 1; duration: Motion.dur("text", 320); easing: Motion.curve("text", Easing.OutCubic) }
    }

    // a line wider than the room: after a moment to start reading, one glide to its end that's
    // over before the next line comes
    Timer {
        id: scrollTimer
        interval: 900
        onTriggered: {
            const s = tk.cur
            if (!tk.motionOn || s.overflow <= 1) return
            const d = (tk.line && tk.line.dur > 0) ? tk.line.dur : 4
            scrollAnim.target = s
            scrollAnim.from = 0
            scrollAnim.to = -s.overflow
            scrollAnim.duration = Math.round(Math.max(1200, Math.min(7000, (d - 1.7) * 1000)))
            scrollAnim.restart()
        }
    }
    NumberAnimation { id: scrollAnim; property: "scrollX"; easing.type: Motion.wave }
}
