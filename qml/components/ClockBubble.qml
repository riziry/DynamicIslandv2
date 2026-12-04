import QtQuick
import QtQuick.Shapes

// The clock bubble that sits beside the music pill: hours over minutes in a circle the height of the
// pill. It separates from the pill's right end like a drop of liquid (a metaball neck that stretches,
// thins and snaps, then the bubble pops into place), and merges back the same way. Hovered, the circle
// stretches into a capsule that shows the date.
//
// Lives in the island container's coordinates (x/y 0, no size of its own): the neck spans the gap
// between the pill's end cap and the bubble. The island drives `out` / `peek` with springs.
Item {
    id: cb

    // 0: tucked inside the pill's right end … 1: out beside it (may overshoot a little)
    property real out: 0
    // 0 … 1 hovered: the circle stretches into a capsule showing the date
    property real peek: 0
    property real h: 34
    property real gap: 9
    // the pill's right end cap (container coordinates)
    property real capCx: 0
    property real capCy: h * 0.5
    property real capR: h * 0.5
    // the liquid neck needs round ends; square / rounded islands just slide
    property bool capsule: true
    property bool motionOn: true
    property bool interactive: true
    property real cornerRadius: h * 0.5

    property string hour: ""
    property string minute: ""
    property string weekday: ""
    property string day: ""

    property alias body: bubbleBody
    signal clicked()

    readonly property real outC: Math.max(0, Math.min(1, out))
    readonly property real r: h * 0.5
    readonly property real cx: capCx + (capR + gap + r) * Math.max(0, out)
    readonly property real cy: r
    readonly property bool hasTime: hour.length > 0
    readonly property bool hasDate: day.length > 0

    // the neck exists until the drop is far enough out, then it snaps
    readonly property var neck: (capsule && motionOn && out > 0.004)
        ? metaball(capCx, capCy, capR, cx, cy, r, capR + r + gap * 0.62) : null
    readonly property bool linked: neck !== null
    // free of the pill: content and outline come in (none while it's still tied to it)
    readonly property real freeA: linked ? 0.0 : ss(0.66, 1.0, outC)

    function ss(e0, e1, x) {
        var t = Math.max(0, Math.min(1, (x - e0) / (e1 - e0)))
        return t * t * (3 - 2 * t)
    }

    // Metaball neck between two circles: two curves tangent to both, pinched in the middle.
    // (After the well-known SVG metaball construction; v = spread, handle = curve tension.)
    function metaball(c1x, c1y, r1, c2x, c2y, r2, maxDist) {
        var v = 0.55, handle = 2.4
        var dx = c2x - c1x, dy = c2y - c1y
        var d = Math.sqrt(dx * dx + dy * dy)
        if (r1 <= 0 || r2 <= 0 || d > maxDist || d <= Math.abs(r1 - r2) + 0.5) return null
        var u1 = 0, u2 = 0
        if (d < r1 + r2) {
            u1 = Math.acos(Math.max(-1, Math.min(1, (r1 * r1 + d * d - r2 * r2) / (2 * r1 * d))))
            u2 = Math.acos(Math.max(-1, Math.min(1, (r2 * r2 + d * d - r1 * r1) / (2 * r2 * d))))
        }
        var ac = Math.atan2(dy, dx)
        var spread = Math.acos(Math.max(-1, Math.min(1, (r1 - r2) / d)))
        var a1 = ac + u1 + (spread - u1) * v
        var a2 = ac - u1 - (spread - u1) * v
        var a3 = ac + Math.PI - u2 - (Math.PI - u2 - spread) * v
        var a4 = ac - Math.PI + u2 + (Math.PI - u2 - spread) * v
        var p1x = c1x + r1 * Math.cos(a1), p1y = c1y + r1 * Math.sin(a1)
        var p2x = c1x + r1 * Math.cos(a2), p2y = c1y + r1 * Math.sin(a2)
        var p3x = c2x + r2 * Math.cos(a3), p3y = c2y + r2 * Math.sin(a3)
        var p4x = c2x + r2 * Math.cos(a4), p4y = c2y + r2 * Math.sin(a4)
        var tr = r1 + r2
        var d13 = Math.sqrt((p1x - p3x) * (p1x - p3x) + (p1y - p3y) * (p1y - p3y))
        var k = Math.min(v * handle, d13 / tr) * Math.min(1, (d * 2) / tr)
        var l1 = r1 * k, l2 = r2 * k
        var hp = Math.PI / 2
        return {
            p1x: p1x, p1y: p1y, p2x: p2x, p2y: p2y, p3x: p3x, p3y: p3y, p4x: p4x, p4y: p4y,
            h1x: p1x + l1 * Math.cos(a1 - hp), h1y: p1y + l1 * Math.sin(a1 - hp),
            h2x: p2x + l1 * Math.cos(a2 + hp), h2y: p2y + l1 * Math.sin(a2 + hp),
            h3x: p3x + l2 * Math.cos(a3 + hp), h3y: p3y + l2 * Math.sin(a3 + hp),
            h4x: p4x + l2 * Math.cos(a4 - hp), h4y: p4y + l2 * Math.sin(a4 - hp),
            r2: r2, escaped: d > r1
        }
    }
    readonly property var noNeck: ({ p1x: 0, p1y: 0, p2x: 0, p2y: 0, p3x: 0, p3y: 0, p4x: 0, p4y: 0,
                                     h1x: 0, h1y: 0, h2x: 0, h2y: 0, h3x: 0, h3y: 0, h4x: 0, h4y: 0,
                                     r2: 1, escaped: false })

    readonly property var nk: neck || noNeck
    readonly property color fill: Backend.theme.fillEnd || Backend.theme.island || "#000000"

    // ---- the neck --------------------------------------------------------------------------------
    Shape {
        visible: cb.linked
        preferredRendererType: Shape.CurveRenderer
        ShapePath {
            strokeWidth: -1
            strokeColor: "transparent"
            fillColor: cb.fill
            startX: cb.nk.p1x
            startY: cb.nk.p1y
            PathCubic {
                control1X: cb.nk.h1x; control1Y: cb.nk.h1y
                control2X: cb.nk.h3x; control2Y: cb.nk.h3y
                x: cb.nk.p3x; y: cb.nk.p3y
            }
            PathArc {
                x: cb.nk.p4x; y: cb.nk.p4y
                radiusX: cb.nk.r2; radiusY: cb.nk.r2
                useLargeArc: cb.nk.escaped
                direction: PathArc.Counterclockwise
            }
            PathCubic {
                control1X: cb.nk.h4x; control1Y: cb.nk.h4y
                control2X: cb.nk.h2x; control2Y: cb.nk.h2y
                x: cb.nk.p2x; y: cb.nk.p2y
            }
            PathLine { x: cb.nk.p1x; y: cb.nk.p1y }
        }
    }

    // ---- the bubble ------------------------------------------------------------------------------
    // a quick pop when the neck snaps
    property real pop: 1.0
    onLinkedChanged: {
        if (!linked && motionOn && outC > 0.5 && interactive) popAnim.restart()
    }
    SequentialAnimation {
        id: popAnim
        NumberAnimation { target: cb; property: "pop"; to: 1.12; duration: 90; easing.type: Easing.OutCubic }
        NumberAnimation { target: cb; property: "pop"; to: 1.0; duration: 360; easing.type: Easing.OutBack; easing.overshoot: 2.4 }
    }

    readonly property real peekExtra: (hasTime && hasDate) ? dateCol.implicitWidth + h * 0.34 : 0

    Item {
        id: bubbleBody
        x: cb.cx - cb.r
        y: 0
        width: cb.h + cb.peekExtra * Math.max(0, cb.peek)
        height: cb.h
        visible: cb.out > 0.004
        transform: Scale {
            origin.x: cb.r
            origin.y: cb.r
            xScale: cb.pop * (1 + 0.035 * cb.peek) * (tap.pressed ? 0.93 : 1.0)
            yScale: xScale
        }

        Rectangle {
            anchors.fill: parent
            radius: Math.min(height * 0.5, cb.cornerRadius)
            color: cb.fill
        }
        // a touch of light while hovered
        Rectangle {
            anchors.fill: parent
            radius: Math.min(height * 0.5, cb.cornerRadius)
            color: "#0effffff"
            opacity: Math.max(0, Math.min(1, cb.peek))
            visible: opacity > 0.01
        }
        // outline like the pill's, once the bubble is free of it (it would cut across the neck)
        Rectangle {
            anchors.fill: parent
            radius: Math.min(height * 0.5, cb.cornerRadius)
            color: "transparent"
            border.width: (Backend.theme.outlineMode !== undefined ? Backend.theme.outlineMode : 1) === 0
                ? 0 : (Backend.theme.outlineWidth || 1)
            border.color: Backend.theme.outlineStart || "#22ffffff"
            opacity: cb.freeA
            visible: opacity > 0.01 && border.width > 0
        }

        Item {
            anchors.fill: parent
            clip: true

            // hours over minutes (or the date alone, when the clock is off), centred in the circle
            Column {
                x: (cb.h - width) * 0.5
                anchors.verticalCenter: parent.verticalCenter
                anchors.verticalCenterOffset: 0.5
                spacing: -Math.round(cb.h * 0.13)
                opacity: cb.freeA
                scale: 0.55 + 0.45 * cb.freeA
                visible: opacity > 0.01

                RollingText {
                    anchors.horizontalCenter: parent.horizontalCenter
                    text: cb.hasTime ? cb.hour : cb.weekday
                    pixelSize: Math.round(cb.h * (cb.hasTime ? 0.385 : 0.3))
                    weight: Font.Bold
                    color: Backend.theme.text || "#f5f5f7"
                }
                RollingText {
                    anchors.horizontalCenter: parent.horizontalCenter
                    text: cb.hasTime ? cb.minute : cb.day.split(" ")[0]
                    pixelSize: Math.round(cb.h * (cb.hasTime ? 0.385 : 0.36))
                    weight: Font.Bold
                    color: cb.hasTime ? (Backend.theme.text2 || "#99f5f5f7") : (Backend.theme.text || "#f5f5f7")
                }
            }

            // the date, revealed as the capsule opens
            Column {
                id: dateCol
                x: cb.h - cb.h * 0.08 + 6 * (1 - Math.max(0, Math.min(1, cb.peek)))
                anchors.verticalCenter: parent.verticalCenter
                anchors.verticalCenterOffset: 0.5
                spacing: -Math.round(cb.h * 0.07)
                opacity: cb.ss(0.35, 1.0, cb.peek) * cb.freeA
                visible: cb.hasTime && cb.hasDate && opacity > 0.01

                Text {
                    text: cb.weekday
                    font.family: Backend.theme.fontFamily || "Segoe UI"
                    font.pixelSize: Math.round(cb.h * 0.3)
                    font.weight: Font.Medium
                    color: Backend.theme.text2 || "#99f5f5f7"
                }
                Text {
                    text: cb.day
                    font.family: Backend.theme.fontFamily || "Segoe UI"
                    font.pixelSize: Math.round(cb.h * 0.3)
                    font.weight: Font.DemiBold
                    color: Backend.theme.text || "#f5f5f7"
                }
            }
        }

        TapHandler {
            id: tap
            enabled: cb.interactive
            onTapped: cb.clicked()
        }
    }
}
