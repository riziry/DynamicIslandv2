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
    property int stagger: 45
    property int duration: Motion.ms(400)
    property real distance: 9

    readonly property real animScale: Backend.theme.animScale !== undefined ? Backend.theme.animScale : 1.0
    readonly property bool motionOn: (Backend.theme.contentMotion !== false) && animScale > 0.05
    readonly property bool openHere: (Backend.island.expanded || false)
        && (Backend.island.currentPage === pageKey)
        && ((Backend.island.overlay || "") === "")
    readonly property real span: (duration + stagger * Math.max(0, count - 1)) * Math.max(0.3, animScale)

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

    // 0 → 1 (ease-out quint) for section `i`
    function beat(i) {
        var sc = Math.max(0.3, animScale)
        var t = (clock - i * stagger * sc) / (duration * sc)
        if (t <= 0) return 0
        if (t >= 1) return 1
        var u = 1 - t
        return 1 - u * u * u * u * u
    }

    // vertical offset that settles to 0 as the beat completes
    function lift(i) {
        return (1 - beat(i)) * distance
    }
}
