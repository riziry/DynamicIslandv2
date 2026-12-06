import QtQuick

// Equalizer bars.
// With live audio (Backend.vizLive, posted by the Rust visualizer from a WASAPI loopback FFT) each
// bar follows a real frequency band of what is playing. Without it they fall back to a gentle
// synthetic motion. Heights are set directly per frame (no per-bar Behavior), so the window only
// redraws when a new frame arrives instead of animating continuously.
Row {
    id: eq
    property int barCount: 5
    property real barWidth: 3
    property real maxBarHeight: 15
    property color barColor: "#ffffff"
    property bool playing: false
    property int mode: 1 // 0 = Full, 1 = Reduced, 2 = Off (static)

    readonly property var liveLevels: Backend.vizLevels || []
    readonly property bool live: mode !== 2 && playing
        && (Backend.vizLive || false) && liveLevels.length >= barCount

    property real phase: 0.0
    // true for a moment after play / pause so the bars ease up or settle instead of snapping
    property bool settling: false

    spacing: 2.5
    height: maxBarHeight

    onPlayingChanged: {
        settling = true
        settleTimer.restart()
    }

    Timer {
        id: settleTimer
        interval: 320
        onTriggered: eq.settling = false
    }

    // synthetic fallback (no loopback device, or before the first live frame arrives)
    Timer {
        interval: eq.mode === 0 ? 50 : 125
        running: eq.visible && eq.playing && eq.mode !== 2 && !eq.live
        repeat: true
        onTriggered: eq.phase += (eq.mode === 0 ? 0.34 : 0.72)
    }

    Repeater {
        model: eq.barCount
        delegate: Item {
            width: eq.barWidth
            height: eq.maxBarHeight

            readonly property real staticFrac: [0.40, 0.80, 0.55, 0.95, 0.68][index % 5]
            readonly property real dynFrac: {
                if (!eq.playing) return 0.26
                if (eq.mode === 2) return staticFrac
                if (eq.live) return 0.16 + 0.84 * Math.max(0, Math.min(1, eq.liveLevels[index] || 0))
                var spd = [1.3, 0.95, 1.55, 1.1, 0.85][index % 5]
                return 0.22 + 0.78 * (0.5 + 0.5 * Math.sin(eq.phase * spd + index * 1.35))
            }

            Rectangle {
                width: parent.width
                height: Math.max(eq.barWidth, parent.height * parent.dynFrac)
                radius: width * 0.5
                color: eq.barColor
                anchors.verticalCenter: parent.verticalCenter

                Behavior on height {
                    enabled: eq.settling
                    NumberAnimation { duration: Motion.slow; easing.type: Easing.OutCubic }
                }
            }
        }
    }
}
