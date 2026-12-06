import QtQuick
import QtQuick.Shapes

// A bubble beside the island's pill that separates from it like a drop of liquid and merges back the
// same way: a metaball neck between the pill's end cap and the bubble stretches, thins and snaps, the
// bubble pops into place and its content comes in. Hovered, it stretches into a capsule *away* from
// the pill to reveal more. ClockBubble (right side) and TimerBubble (left side) supply the content:
//   face   drawn in the circle, next to the pill
//   extra  revealed in the capsule as it opens (optional)
//
// Lives in the island container's coordinates (x/y 0, no size of its own): the neck spans the gap
// between the pill's end cap and the bubble.
Item {
    id: lb

    // which side of the pill: 1 right, -1 left
    property int side: 1
    // beside the pill (true) or tucked into it (false); the split / merge run on changes
    property bool wanted: false
    // the cursor is on it: stretch into the capsule
    property bool hovered: false
    // the `bubbles` moment's speed factor (Motion.pace: 0 = it doesn't animate)
    property real animScale: Motion.pace("bubbles")
    property bool springy: true

    property real h: 34
    property real gap: 9
    // the pill's end cap on this side (container coordinates)
    property real capCx: 0
    property real capCy: h * 0.5
    property real capR: h * 0.5
    // the liquid neck needs round ends; square / rounded islands just slide
    property bool capsuleStyle: true
    property real cornerRadius: h * 0.5
    property bool interactive: wanted
    // Notch style (the island hangs from the screen's top edge): the bubble is a small notch of its
    // own, hanging from the edge with the same concave shoulders (`earS`). It slides out from under
    // the island along the top edge, joined to it by a web that clings to the edge, thins in the
    // middle and snaps; there is no round neck (a floating circle beside a notch looked stuck on).
    property bool notchStyle: false
    property real earS: 0
    // The pill is tucking into the fullscreen tab: the bubble goes in quickly, before the pill is a
    // sliver.
    property bool tuck: false

    // While it merges back, the bubble keeps the look it had when it was let go. The pill may be
    // turning into the tab meanwhile (hanging from the edge, tiny corners); following that halfway
    // made the drop a square block hanging off a thin bar.
    property bool heldNotch: false
    property bool heldCapsule: true
    onNotchStyleChanged: if (wanted) heldNotch = notchStyle
    onCapsuleStyleChanged: if (wanted) heldCapsule = capsuleStyle
    readonly property bool notch: wanted ? notchStyle : heldNotch
    readonly property bool capsule: wanted ? capsuleStyle : heldCapsule

    property Component face
    property Component extra

    property alias body: bubbleBody
    signal clicked()

    readonly property bool motionOn: animScale > 0.01

    // ---- motion ----------------------------------------------------------------------------------
    // 0 tucked inside the pill's end … 1 out beside it. Choreographed rather than one spring (a spring
    // is too quick to see the liquid): the drop pulls away slowly while the neck stretches and thins,
    // the neck snaps (pop), then it settles into its gap. Merging glides back in.
    property real out: 0
    function ms(v) { return motionOn ? Math.round(v * animScale) : 0 }
    function step() {
        split.stop()
        merge.stop()
        if (!motionOn) {
            out = wanted ? 1.0 : 0.0
        } else if (wanted) {
            split.start()
        } else {
            merge.start()
        }
    }
    onWantedChanged: {
        if (wanted) {
            heldNotch = notchStyle
            heldCapsule = capsuleStyle
        }
        step()
    }
    // already wanted when the island starts: simply there
    Component.onCompleted: {
        heldNotch = notchStyle
        heldCapsule = capsuleStyle
        out = wanted ? 1.0 : 0.0
    }

    SequentialAnimation {
        id: split
        NumberAnimation { target: lb; property: "out"; to: 0.93; duration: lb.ms(340); easing.type: Motion.wave }
        NumberAnimation { target: lb; property: "out"; to: 1.0; duration: lb.ms(220); easing.type: Motion.enter }
    }
    NumberAnimation {
        id: merge
        target: lb; property: "out"; to: 0.0
        duration: lb.tuck ? lb.ms(230) : lb.ms(380)
        easing.type: lb.tuck ? Motion.settle : Motion.move
    }

    property real peek: (hovered && wanted) ? 1.0 : 0.0
    Behavior on peek {
        enabled: lb.motionOn
        SpringAnimation {
            spring: 4.0 / Math.max(0.3, lb.animScale)
            damping: lb.springy ? 0.32 : 0.6
            epsilon: 0.002
        }
    }

    // ---- geometry --------------------------------------------------------------------------------
    readonly property real outC: Math.max(0, Math.min(1, out))
    readonly property real peekC: Math.max(0, Math.min(1, peek))
    readonly property real r: h * 0.5
    // notch: the island's side edge, and the room between it and the bubble at rest (enough for both
    // shoulders, so the two shapes read as two)
    readonly property real edge: capCx + side * capR
    readonly property real notchGap: Math.max(gap, earS * 2 + 6)
    readonly property real cx: notch
        ? edge + side * ((h + notchGap) * Math.max(0, out) - r)   // starts tucked under the island
        : capCx + side * (capR + gap + r) * Math.max(0, out)
    readonly property real cy: r

    // the neck exists until the drop is far enough out, then it snaps
    readonly property var neck: (!notch && capsule && motionOn && out > 0.004)
        ? metaball(capCx, capCy, capR, cx, cy, r, capR + r + gap * 0.62) : null

    // Notch web: how far apart the two bodies are, and how deep the web hangs between them (all the
    // way down while they overlap, gone a little before the bubble reaches its place)
    readonly property real webGap: (h + notchGap) * Math.max(0, out) - h
    readonly property real webT: Math.max(0, Math.min(1, webGap / (notchGap * 0.9)))
    readonly property real webD: (notch && motionOn && out > 0.004)
        ? h * Math.min(1, Math.pow(Math.max(0, 1 - webGap / (notchGap * 0.9)), 1.6)) : 0
    readonly property bool linked: notch ? webD > 0.6 : neck !== null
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

    // the pill's own colour at its ends
    readonly property color fill: side > 0
        ? (Backend.theme.fillEnd || Backend.theme.island || "#000000")
        : (Backend.theme.fillStart || Backend.theme.island || "#000000")

    // ---- the neck --------------------------------------------------------------------------------
    Shape {
        visible: lb.linked
        preferredRendererType: Shape.CurveRenderer
        ShapePath {
            strokeWidth: -1
            strokeColor: "transparent"
            fillColor: lb.fill
            startX: lb.nk.p1x
            startY: lb.nk.p1y
            PathCubic {
                control1X: lb.nk.h1x; control1Y: lb.nk.h1y
                control2X: lb.nk.h3x; control2Y: lb.nk.h3y
                x: lb.nk.p3x; y: lb.nk.p3y
            }
            PathArc {
                x: lb.nk.p4x; y: lb.nk.p4y
                radiusX: lb.nk.r2; radiusY: lb.nk.r2
                useLargeArc: lb.nk.escaped
                direction: PathArc.Counterclockwise
            }
            PathCubic {
                control1X: lb.nk.h4x; control1Y: lb.nk.h4y
                control2X: lb.nk.h2x; control2Y: lb.nk.h2y
                x: lb.nk.p2x; y: lb.nk.p2y
            }
            PathLine { x: lb.nk.p1x; y: lb.nk.p1y }
        }
    }

    // ---- the notch web --------------------------------------------------------------------------
    // Between the island's side and the bubble's, hanging from the top edge: its lower edge sags
    // evenly while they're close and lifts in the middle as they part, like liquid pulled thin.
    Shape {
        id: webShape
        visible: lb.notch && lb.linked && lb.webGap > 0.3
        preferredRendererType: Shape.CurveRenderer
        // the lower edge starts inside both bodies (they cover those ends), so it runs smoothly
        // over their rounded bottom corners instead of meeting them at a kink
        readonly property real tuck: Math.min(lb.cornerRadius, lb.r)
        readonly property real a: lb.edge - lb.side * tuck
        readonly property real b: lb.edge + lb.side * (lb.webGap + tuck)
        ShapePath {
            strokeWidth: -1
            strokeColor: "transparent"
            fillColor: lb.fill
            startX: webShape.a; startY: 0
            PathLine { x: webShape.b; y: 0 }
            PathLine { x: webShape.b; y: lb.webD }
            PathQuad {
                controlX: (webShape.a + webShape.b) * 0.5
                // a meniscus: higher in the middle from the start, thinning to the edge as they part
                controlY: lb.webD * 0.3 * (1 - lb.webT)
                x: webShape.a; y: lb.webD
            }
            PathLine { x: webShape.a; y: 0 }
        }
    }

    // ---- the bubble ------------------------------------------------------------------------------
    // a quick pop when the neck snaps
    property real pop: 1.0
    onLinkedChanged: {
        if (!linked && motionOn && outC > 0.5 && wanted) popAnim.restart()
    }
    SequentialAnimation {
        id: popAnim
        NumberAnimation { target: lb; property: "pop"; to: 1.12; duration: lb.ms(90); easing.type: Motion.enter }
        NumberAnimation { target: lb; property: "pop"; to: 1.0; duration: lb.ms(360); easing.type: Motion.pop; easing.overshoot: 2.4 }
    }

    // how much the capsule grows when hovered: the extra content plus breathing room. Measured on the
    // loaded item itself, not on the Loader: the Loader announces its item before it syncs its own
    // size, and syncs it lazily when it moves, which would feed the capsule's width back into itself.
    readonly property Item extraItem: extraLoader.item as Item
    readonly property real extraContentW: extraItem ? extraItem.implicitWidth : 0
    readonly property real extraW: extraContentW > 0 ? extraContentW + h * 0.34 : 0

    Item {
        id: bubbleBody
        // grows away from the pill: to the right on the right side, to the left on the left side
        x: lb.side > 0 ? lb.cx - lb.r : lb.cx - lb.r - lb.extraW * Math.max(0, lb.peek)
        y: 0
        width: lb.h + lb.extraW * Math.max(0, lb.peek)
        height: lb.h
        visible: lb.out > 0.004
        transform: Scale {
            // about the circle's centre, which stays next to the pill (notch: about the top edge,
            // which it hangs from)
            origin.x: lb.side > 0 ? lb.r : bubbleBody.width - lb.r
            origin.y: lb.notch ? 0 : lb.r
            xScale: lb.pop * (1 + 0.035 * lb.peek) * (tap.pressed ? 0.93 : 1.0)
            yScale: xScale
        }

        readonly property real outlineW: (Backend.theme.outlineMode !== undefined ? Backend.theme.outlineMode : 1) === 0
            ? 0 : (Backend.theme.outlineWidth || 1)

        // ---- floating: a circle / capsule
        Rectangle {
            visible: !lb.notch
            anchors.fill: parent
            radius: Math.min(height * 0.5, lb.cornerRadius)
            color: lb.fill
        }
        // a touch of light while hovered
        Rectangle {
            anchors.fill: parent
            radius: Math.min(height * 0.5, lb.cornerRadius)
            color: "#0effffff"
            opacity: lb.peekC
            visible: !lb.notch && opacity > 0.01
        }
        // outline like the pill's, once the bubble is free of it (it would cut across the neck)
        Rectangle {
            anchors.fill: parent
            radius: Math.min(height * 0.5, lb.cornerRadius)
            color: "transparent"
            border.width: bubbleBody.outlineW
            border.color: Backend.theme.outlineStart || "#22ffffff"
            opacity: lb.freeA
            visible: !lb.notch && opacity > 0.01 && border.width > 0
        }

        // ---- notch: hangs from the top edge, square top with concave shoulders, round bottom
        Shape {
            id: lobe
            visible: lb.notch
            preferredRendererType: Shape.CurveRenderer
            readonly property real bw: bubbleBody.width
            readonly property real bh: bubbleBody.height
            readonly property real e: Math.max(0.01, lb.earS)
            readonly property real cr: Math.max(0, Math.min(lb.cornerRadius, bh - lb.earS, bw * 0.5))
            readonly property real pad: Math.max(0.5, bubbleBody.outlineW * 0.5)

            // fill, and the hover light over it (same outline, two colours)
            Repeater {
                model: 2
                delegate: Shape {
                    preferredRendererType: Shape.CurveRenderer
                    opacity: index === 0 ? 1.0 : lb.peekC
                    visible: opacity > 0.01
                    ShapePath {
                        strokeWidth: -1
                        strokeColor: "transparent"
                        fillColor: index === 0 ? lb.fill : "#0effffff"
                        startX: -lobe.e; startY: 0
                        PathLine { x: lobe.bw + lobe.e; y: 0 }
                        PathArc { x: lobe.bw; y: lobe.e; radiusX: lobe.e; radiusY: lobe.e; direction: PathArc.Counterclockwise }
                        PathLine { x: lobe.bw; y: lobe.bh - lobe.cr }
                        PathArc { x: lobe.bw - lobe.cr; y: lobe.bh; radiusX: lobe.cr; radiusY: lobe.cr; direction: PathArc.Clockwise }
                        PathLine { x: lobe.cr; y: lobe.bh }
                        PathArc { x: 0; y: lobe.bh - lobe.cr; radiusX: lobe.cr; radiusY: lobe.cr; direction: PathArc.Clockwise }
                        PathLine { x: 0; y: lobe.e }
                        PathArc { x: -lobe.e; y: 0; radiusX: lobe.e; radiusY: lobe.e; direction: PathArc.Counterclockwise }
                    }
                }
            }

            // outline: sides, shoulders and bottom, open along the screen edge (like the island's)
            Shape {
                preferredRendererType: Shape.CurveRenderer
                opacity: lb.freeA
                visible: opacity > 0.01 && bubbleBody.outlineW > 0
                ShapePath {
                    strokeWidth: bubbleBody.outlineW
                    strokeColor: Backend.theme.outlineStart || "#22ffffff"
                    fillColor: "transparent"
                    capStyle: ShapePath.RoundCap
                    joinStyle: ShapePath.RoundJoin
                    startX: lobe.bw + lobe.e; startY: 0
                    PathArc { x: lobe.bw - lobe.pad; y: lobe.e; radiusX: lobe.e + lobe.pad; radiusY: lobe.e; direction: PathArc.Counterclockwise }
                    PathLine { x: lobe.bw - lobe.pad; y: lobe.bh - lobe.cr }
                    PathArc { x: lobe.bw - lobe.cr; y: lobe.bh - lobe.pad; radiusX: lobe.cr - lobe.pad; radiusY: lobe.cr - lobe.pad; direction: PathArc.Clockwise }
                    PathLine { x: lobe.cr; y: lobe.bh - lobe.pad }
                    PathArc { x: lobe.pad; y: lobe.bh - lobe.cr; radiusX: lobe.cr - lobe.pad; radiusY: lobe.cr - lobe.pad; direction: PathArc.Clockwise }
                    PathLine { x: lobe.pad; y: lobe.e }
                    PathArc { x: -lobe.e; y: 0; radiusX: lobe.e + lobe.pad; radiusY: lobe.e; direction: PathArc.Counterclockwise }
                }
            }
        }

        Item {
            anchors.fill: parent
            clip: true

            // the circle's content, beside the pill
            Loader {
                x: lb.side > 0 ? 0 : bubbleBody.width - lb.h
                width: lb.h
                height: lb.h
                sourceComponent: lb.face
                opacity: lb.freeA
                scale: 0.55 + 0.45 * lb.freeA
                visible: opacity > 0.01
            }

            // revealed as the capsule opens, on the far side from the pill
            Loader {
                id: extraLoader
                readonly property real slide: 6 * (1 - lb.peekC)
                x: lb.side > 0
                    ? lb.h - lb.h * 0.08 + slide
                    : bubbleBody.width - lb.h + lb.h * 0.08 - lb.extraContentW - slide
                anchors.verticalCenter: parent.verticalCenter
                anchors.verticalCenterOffset: 0.5
                sourceComponent: lb.extra
                opacity: lb.ss(0.35, 1.0, lb.peek) * lb.freeA
                visible: opacity > 0.01
            }
        }

        TapHandler {
            id: tap
            enabled: lb.interactive
            onTapped: lb.clicked()
        }
    }
}
