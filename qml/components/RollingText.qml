import QtQuick

// Odometer-style text: a character that changes rolls out vertically while its replacement rolls in.
// Digits use tabular figures so cells keep a steady width and neighbours never jiggle.
//   direction  1: the new character rises from below (clocks, counting up)
//   direction -1: the new character drops in from above (countdowns)
//   autoDirection: for values that move both ways (a timer you set with ± or the wheel, a countdown
//   that +1 min pushes back up): each change rolls up if the number grew and down if it shrank,
//   judged from its digits ("4:00" → "5:00" and "9:59" → "10:00" up, "5:00" → "4:00" down).
//   `direction` is then the starting guess. Clocks keep a fixed direction: midnight must not roll back.
Row {
    id: rt
    property string text: ""
    property string fontFamily: Backend.theme.fontFamily || "Segoe UI"
    property real pixelSize: 14
    property int weight: Font.Normal
    property color color: Backend.theme.text || "#f5f5f7"
    property int direction: 1
    property bool autoDirection: false
    // how long a roll takes, at the user's speed (a tier like Motion.slow, or Motion.ms(…)); the
    // `text` moment's pace and curve apply on top
    property int duration: Motion.ms(440)

    readonly property bool motionOn: Motion.enabled("text")

    // What the cells show. It follows `text`, but only once the direction of this change is known, so
    // every cell that rolls for it rolls the same way.
    property string shown: ""
    property int rollDir: direction

    function digitsValue(s) {
        var d = s.replace(/[^0-9]/g, "")
        return d.length > 0 ? Number(d) : NaN
    }

    function advance() {
        if (autoDirection) {
            var before = digitsValue(shown)
            var after = digitsValue(text)
            if (!isNaN(before) && !isNaN(after) && before !== after) {
                rollDir = after > before ? 1 : -1
            }
        } else {
            rollDir = direction
        }
        shown = text
    }

    onTextChanged: advance()
    onDirectionChanged: if (!autoDirection) rollDir = direction
    Component.onCompleted: {
        rollDir = direction
        shown = text
    }

    Repeater {
        model: rt.shown.length

        delegate: Item {
            id: cell
            readonly property string ch: rt.shown.charAt(index)
            property string cur: ch
            property string old: ""
            property real p: 1.0
            // the direction of the roll in flight, taken when it starts
            property int dir: 1

            width: curTxt.implicitWidth
            height: curTxt.implicitHeight
            clip: p < 1.0

            Behavior on width {
                enabled: rt.motionOn
                NumberAnimation { duration: Motion.dur("text", 180); easing: Motion.curve("text", Easing.OutCubic) }
            }

            onChChanged: {
                if (ch === cur) return
                if (rt.motionOn && rt.visible) {
                    old = cur
                    cur = ch
                    dir = rt.rollDir
                    roll.restart()
                } else {
                    roll.stop()
                    p = 1.0
                    cur = ch
                }
            }

            Text {
                visible: cell.p < 1.0
                text: cell.old
                y: -cell.dir * cell.p * cell.height * 0.85
                opacity: 1.0 - cell.p
                font.family: rt.fontFamily
                font.pixelSize: rt.pixelSize
                font.weight: rt.weight
                font.features: { "tnum": 1 }
                color: rt.color
            }

            Text {
                id: curTxt
                text: cell.cur
                y: cell.dir * (1.0 - cell.p) * cell.height * 0.85
                opacity: 0.15 + 0.85 * cell.p
                font.family: rt.fontFamily
                font.pixelSize: rt.pixelSize
                font.weight: rt.weight
                font.features: { "tnum": 1 }
                color: rt.color
            }

            NumberAnimation {
                id: roll
                target: cell
                property: "p"
                from: 0.0
                to: 1.0
                // (rt.duration already follows the speed: scaling it again ran rolls 1.8× long at Slow)
                duration: Motion.paced("text", rt.duration)
                easing: Motion.curve("text", Easing.OutCubic)
            }
        }
    }
}
