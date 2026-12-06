pragma Singleton
import QtQuick

// The app's motion, in one place: every animation takes its duration and curve from here, so
// they share one rhythm and all follow Settings → Mouse & animation (speed, springiness; "Off"
// = no motion at all, every duration 0).
//
// The tiers' base lengths come from the theme slice (the config file's `animation` section can
// change them); `scale` is the speed setting. Use a tier for anything ordinary:
//     Behavior on opacity { NumberAnimation { duration: Motion.fast; easing.type: Motion.enter } }
// and Motion.ms(…) only for a choreography tuned by hand (it still follows the speed).
QtObject {
    id: motion
    readonly property var tokens: Backend.theme.motion || ({})
    // the speed setting: 0 off, 0.65 fast, 1 normal, 1.35 slow, or the custom pace
    readonly property real scale: Backend.theme.animScale !== undefined ? Backend.theme.animScale : 1.0
    readonly property bool on: scale > 0.01
    // soft overshoot (Settings → springy): pop-ins overshoot only while it's on
    readonly property bool springy: Backend.theme.springy !== false
    // "slide" (pages glide sideways) | "fade" (they cross-fade in place)
    readonly property string pageTransition: tokens.pageTransition || "slide"

    // --- durations (ms) ---
    // press / tiny state changes
    readonly property int instant: ms(tokens.instantMs || 70)
    // hover, highlight, small fades
    readonly property int fast: ms(tokens.fastMs || 140)
    // most changes: a panel showing, a value moving
    readonly property int normal: ms(tokens.normalMs || 220)
    // bigger moves and layout changes
    readonly property int slow: ms(tokens.slowMs || 340)
    // the island itself, a page's arrival
    readonly property int emphasis: ms(tokens.emphasisMs || 520)

    // --- curves ---
    readonly property int enter: Easing.OutCubic   // things arriving / settling
    readonly property int exit: Easing.InCubic     // things leaving
    readonly property int move: Easing.InOutCubic  // from one place to another
    readonly property int settle: Easing.OutQuint  // a long, soft landing
    readonly property int pop: springy ? Easing.OutBack : Easing.OutCubic

    // A hand-tuned length at the user's speed; `floor` keeps a morph readable at fast speeds
    // (never applied when motion is off: then it's 0).
    function ms(base, floor) {
        if (!on)
            return 0
        var v = Math.round(base * scale)
        return floor !== undefined ? Math.max(floor, v) : v
    }
}
