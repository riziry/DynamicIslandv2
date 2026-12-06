import QtQuick

// Staggered entrance for a page's sections. When the island opens on `pageKey`, or the carousel
// lands on it, a clock runs and beat(i) eases 0 → 1 for the i-th section, `stagger` ms after the
// previous one. Sections bind, e.g.:
//     opacity: beats.beat(1)
//     transform: Translate { y: beats.lift(1) }
// With "Content motion" off or animations off, every beat stays at 1.
Item {
    id: cb
    property string pageKey: ""
    property int count: 4
    // as designed (ms at normal speed): the `cascade` moment's pace and the speed setting scale them
    property int stagger: 45
    property int duration: 400
    property real distance: 9

    // the speed setting (pages read it to know whether anything animates at all)
    readonly property real animScale: Motion.scale
    // the cascade's own speed factor (0 when the `cascade` moment is off)
    readonly property real pace: Motion.pace("cascade")
    readonly property bool motionOn: pace > 0.05
    // the curve each section eases in on (quintic ease-out unless the moment sets one)
    property easingCurve ease: Motion.curve("cascade", Easing.OutQuint)
    readonly property bool openHere: (Backend.island.expanded || false)
        && (Backend.island.currentPage === pageKey)
        && ((Backend.island.overlay || "") === "")
    readonly property real span: (duration + stagger * Math.max(0, count - 1)) * Math.max(0.3, pace)

    // ms since the cascade started; "huge" means settled (everything shown)
    property real clock: 1e6

    width: 0
    height: 0
    visible: false

    onOpenHereChanged: {
        // Only cascade when the page arrives from off-screen (island opening, arrow / dock / wheel
        // navigation). After a carousel drag the page is already fully on screen under the finger,
        // and restarting the cascade there would make it blink.
        var alreadyShown = parent && parent.visible
        if (openHere && motionOn && !alreadyShown) {
            clockAnim.stop()
            clock = 0
            clockAnim.start()
        } else if (!openHere) {
            clockAnim.stop()
            clock = 1e6
        }
    }

    NumberAnimation {
        id: clockAnim
        target: cb
        property: "clock"
        from: 0
        to: cb.span
        duration: cb.span
        easing.type: Easing.Linear
    }

    // 0 → 1 along `ease` for section `i`
    function beat(i) {
        var sc = Math.max(0.3, pace)
        var t = (clock - i * stagger * sc) / (duration * sc)
        if (t <= 0) return 0
        if (t >= 1) return 1
        return ease.valueForProgress(t)
    }

    // vertical offset that settles to 0 as the beat completes
    function lift(i) {
        return (1 - beat(i)) * distance
    }
}
