pragma Singleton
import QtQuick

// The app's motion, in one place: every animation takes its duration and curve from here, so
// they share one rhythm and all follow Settings → Mouse & animation (speed, springiness; "Off"
// = no motion at all, every duration 0).
//
// The tiers' base lengths come from the theme slice (the config file's `animation` section can
// change them); `scale` is the speed setting (times the `global` moment's pace). Use a tier for
// anything ordinary:
//     Behavior on opacity { NumberAnimation { duration: Motion.fast; easing.type: Motion.enter } }
// and Motion.ms(…) only for a choreography tuned by hand (it still follows the speed).
//
// Moments: the things the island animates that people notice on their own (the nudge when a note
// arrives, the shine, page changes …) can each be switched off and given their own pace, curve and
// style, like Hyprland's `animations` (src/motion.rs has the list; Settings → What moves and the
// config file's `animations` section set them). An animation that belongs to a moment asks for it:
//     enabled: Motion.enabled("shine")
//     NumberAnimation { duration: Motion.dur("shine", 760, 240); easing: Motion.curve("shine", Easing.InOutCubic) }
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
    // name → { on, k (pace relative to `scale`), curve (null | name | [x1, y1, x2, y2]), style, strength }
    readonly property var moments: tokens.moments || ({})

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
    readonly property int wave: Easing.InOutSine   // back and forth: a sweep, a bob, a breath
    readonly property int pop: springy ? Easing.OutBack : Easing.OutCubic

    // A hand-tuned length at the user's speed; `floor` keeps a morph readable at fast speeds
    // (never applied when motion is off: then it's 0).
    function ms(base, floor) {
        if (!on)
            return 0
        var v = Math.round(base * scale)
        return floor !== undefined ? Math.max(floor, v) : v
    }

    // --- moments ---
    function moment(name) {
        return moments[name] || ({})
    }
    // Does this moment animate? (false too when all animation is off)
    function enabled(name) {
        return on && moment(name).on !== false
    }
    // Its speed factor (for springs and hand-made clocks): the speed setting times its pace.
    // 0 when it doesn't animate.
    function pace(name) {
        if (!enabled(name))
            return 0
        var k = moment(name).k
        return scale * (k !== undefined ? k : 1.0)
    }
    // A length that already follows the speed setting (a tier like Motion.slow, or Motion.ms(…)),
    // at this moment's own pace on top: for components that take their length from the caller.
    function paced(name, scaledMs) {
        if (!enabled(name))
            return 0
        var k = moment(name).k
        return Math.round(scaledMs * (k !== undefined ? k : 1.0))
    }
    // A length of this moment: `base` ms as designed, at the user's speed and the moment's pace.
    function dur(name, base, floor) {
        var p = pace(name)
        if (p <= 0)
            return 0
        var v = Math.round(base * p)
        return floor !== undefined ? Math.max(floor, v) : v
    }
    // Its curve, for `easing:`: the one set for it (a name or a Bézier), else `fallback` (an Easing
    // type, the curve it was designed with).
    readonly property var curveTypes: ({
        "linear": Easing.Linear,
        "ease_in": Easing.InCubic,
        "ease_out": Easing.OutCubic,
        "ease_in_out": Easing.InOutCubic,
        "soft": Easing.OutQuint,
        "sine": Easing.InOutSine,
        "expo": Easing.OutExpo,
        "overshoot": Easing.OutBack,
        "bounce": Easing.OutBounce,
        "elastic": Easing.OutElastic
    })
    function curve(name, fallback) {
        var c = moment(name).curve
        if (Array.isArray(c) && c.length === 4)
            return { type: Easing.BezierSpline, bezierCurve: [c[0], c[1], c[2], c[3], 1, 1] }
        if (typeof c === "string" && curveTypes[c] !== undefined)
            return { type: curveTypes[c] }
        return { type: fallback !== undefined ? fallback : Easing.OutCubic }
    }
    // A curve was set for it (springs switch to a glide then).
    function curveSet(name) {
        var c = moment(name).curve
        return c !== null && c !== undefined
    }
    // Its style word ("slide", "bouncy" …), or "" for none.
    function style(name) {
        return moment(name).style || ""
    }
    // A percent style as a factor (1 = as designed).
    function strength(name) {
        var s = moment(name).strength
        return s !== undefined ? s : 1.0
    }
}
