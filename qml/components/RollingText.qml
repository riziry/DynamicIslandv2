import QtQuick

// Odometer-style text: a character that changes rolls out vertically while its replacement rolls in.
// Digits use tabular figures so cells keep a steady width and neighbours never jiggle.
//   direction  1: the new character rises from below (clocks, counting up)
//   direction -1: the new character drops in from above (countdowns)
Row {
    id: rt
    property string text: ""
    property string fontFamily: Backend.theme.fontFamily || "Segoe UI"
    property real pixelSize: 14
    property int weight: Font.Normal
    property color color: Backend.theme.text || "#f5f5f7"
    property int direction: 1
    property int duration: 440

    readonly property real animScale: Backend.theme.animScale !== undefined ? Backend.theme.animScale : 1.0
    readonly property bool motionOn: (Backend.theme.contentMotion !== false) && animScale > 0.05

    Repeater {
        model: rt.text.length

        delegate: Item {
            id: cell
            readonly property string ch: rt.text.charAt(index)
            property string cur: ch
            property string old: ""
            property real p: 1.0

            width: curTxt.implicitWidth
            height: curTxt.implicitHeight
            clip: p < 1.0

            Behavior on width {
                enabled: rt.motionOn
                NumberAnimation { duration: 180; easing.type: Easing.OutCubic }
            }

            onChChanged: {
                if (ch === cur) return
                if (rt.motionOn && rt.visible) {
                    old = cur
                    cur = ch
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
                y: -rt.direction * cell.p * cell.height * 0.85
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
                y: rt.direction * (1.0 - cell.p) * cell.height * 0.85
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
                duration: Math.round(rt.duration * Math.max(0.3, rt.animScale))
                easing.type: Easing.OutCubic
            }
        }
    }
}
