import QtQuick
import QtQuick.Shapes

// The island's silhouette: a floating pill / rounded box, or a notch hanging from the screen's top
// edge with concave "ears" (shoulders). `att` blends the two (0 floating … 1 notch) so switching
// style morphs instead of jumping: over the first half the top corners square off as the island
// rises to the edge, over the second half the shoulders grow out of those square corners. At any
// moment only one of the two top radii is non-zero, so one path describes every step.
Item {
    id: root
    property real bodyW: 128
    property real bodyH: 34
    property real cornerR: 17
    property real earS: 0
    property bool attached: false
    property real att: attached ? 1.0 : 0.0
    property bool showFill: true
    property bool showOutline: true

    property color fillStart: Backend.theme.fillStart || "#000000"
    property color fillEnd: Backend.theme.fillEnd || "#000000"
    property color outlineStart: Backend.theme.outlineStart || "#22ffffff"
    property color outlineEnd: Backend.theme.outlineEnd || "#22ffffff"
    property real outlineWidth: Backend.theme.outlineWidth !== undefined ? Backend.theme.outlineWidth : 1.0
    property int outlineMode: Backend.theme.outlineMode !== undefined ? Backend.theme.outlineMode : 1

    Behavior on fillStart { ColorAnimation { duration: 420; easing.type: Easing.InOutCubic } }
    Behavior on fillEnd { ColorAnimation { duration: 500; easing.type: Easing.InOutCubic } }
    Behavior on outlineStart { ColorAnimation { duration: 420; easing.type: Easing.InOutCubic } }
    Behavior on outlineEnd { ColorAnimation { duration: 500; easing.type: Easing.InOutCubic } }

    width: bodyW + earS * 2
    height: bodyH

    // ---- blended geometry ----------------------------------------------------------------------
    readonly property real attC: Math.max(0, Math.min(1, att))
    // the shoulders, grown in over the second half
    readonly property real ear: earS * Math.max(0, Math.min(1, attC * 2 - 1))
    // bottom corners: a pill's are at most half the height; a notch's may reach up to the shoulders
    readonly property real safeR: Math.max(0, Math.min(cornerR, bodyW * 0.5,
        (1 - attC) * bodyH * 0.5 + attC * Math.max(0, bodyH - ear)))
    // top corners: round on a pill, squared off over the first half
    readonly property real topR: safeR * Math.max(0, Math.min(1, 1 - attC * 2))
    // body edges (the ears live outside them)
    readonly property real bl: earS
    readonly property real br: width - earS

    readonly property real pad: Math.max(0.5, outlineWidth * 0.5)
    readonly property real sIn: Math.max(0, safeR - pad)
    readonly property real tIn: Math.max(0, topR - pad)
    // the outline's top sits on the screen edge once attached
    readonly property real y0: pad * (1 - attC)
    readonly property real earX: ear > 0.05 ? ear + pad : 0
    readonly property bool strokeOn: showOutline && outlineMode !== 0
    // A floating island's outline is one closed loop, top edge included. Drawn as two strokes (the
    // sides, plus the top edge on its own), the see-through ends overlapped where they met and showed
    // as bright knots at both ends of the top edge, so the top looked like an extra line laid on the
    // island. The top edge only gets a stroke of its own while the island attaches, so it can fade.
    readonly property bool loopClosed: attC <= 0.0005

    function rr(v) { return Math.max(0.01, v) }   // PathArc dislikes a zero radius

    property real shineProgress: -0.4
    property bool shineActive: false

    function triggerShine() {
        if ((Backend.theme.animScale !== undefined ? Backend.theme.animScale : 1.0) <= 0.01) return
        shineAnim.restart()
    }

    SequentialAnimation {
        id: shineAnim
        ScriptAction { script: { root.shineProgress = -0.35; root.shineActive = true } }
        NumberAnimation {
            target: root
            property: "shineProgress"
            from: -0.35
            to: 1.35
            duration: Math.max(240, Math.round(760 * (Backend.theme.animScale !== undefined ? Backend.theme.animScale : 1.0)))
            easing.type: Easing.InOutCubic
        }
        ScriptAction { script: root.shineActive = false }
    }

    // Sides, shoulders and bottom, inset by half the stroke. Floating, it runs on along the top edge
    // back to where it started (see `loopClosed`); while the island attaches it is open along the top,
    // and the top edge has its own stroke below, which fades out. Flat ends: round ones would overlap
    // that stroke and draw twice. The shine sweep follows this path too, so it crosses the top.
    component OutlinePath: ShapePath {
        fillColor: "transparent"
        capStyle: ShapePath.FlatCap
        joinStyle: ShapePath.RoundJoin
        startX: root.br - root.pad + root.earX - root.tIn
        startY: root.y0
        PathArc {
            x: root.br - root.pad - root.tIn; y: root.y0 + root.ear
            radiusX: root.rr(root.earX); radiusY: root.rr(root.ear)
            direction: PathArc.Counterclockwise
        }
        PathArc {
            x: root.br - root.pad; y: root.y0 + root.ear + root.tIn
            radiusX: root.rr(root.tIn); radiusY: root.rr(root.tIn)
            direction: PathArc.Clockwise
        }
        PathLine { x: root.br - root.pad; y: root.height - root.pad - root.sIn }
        PathArc {
            x: root.br - root.pad - root.sIn; y: root.height - root.pad
            radiusX: root.rr(root.sIn); radiusY: root.rr(root.sIn)
            direction: PathArc.Clockwise
        }
        PathLine { x: root.bl + root.pad + root.sIn; y: root.height - root.pad }
        PathArc {
            x: root.bl + root.pad; y: root.height - root.pad - root.sIn
            radiusX: root.rr(root.sIn); radiusY: root.rr(root.sIn)
            direction: PathArc.Clockwise
        }
        PathLine { x: root.bl + root.pad; y: root.y0 + root.ear + root.tIn }
        PathArc {
            x: root.bl + root.pad + root.tIn; y: root.y0 + root.ear
            radiusX: root.rr(root.tIn); radiusY: root.rr(root.tIn)
            direction: PathArc.Clockwise
        }
        PathArc {
            x: root.bl + root.pad - root.earX + root.tIn; y: root.y0
            radiusX: root.rr(root.earX); radiusY: root.rr(root.ear)
            direction: PathArc.Counterclockwise
        }
        // the top edge, closing the loop (zero length, so nothing, while the island attaches)
        PathLine {
            x: root.loopClosed ? root.br - root.pad + root.earX - root.tIn : root.bl + root.pad - root.earX + root.tIn
            y: root.y0
        }
    }

    Shape {
        anchors.fill: parent
        preferredRendererType: Shape.CurveRenderer

        // 1. Fill: pill, rounded box or notch, and every step between
        ShapePath {
            strokeWidth: -1
            strokeColor: "transparent"
            fillGradient: LinearGradient {
                x1: 0
                y1: root.height * 0.25
                x2: root.width
                y2: root.height * 0.75
                GradientStop { position: 0.0; color: root.showFill ? root.fillStart : "transparent" }
                GradientStop { position: 1.0; color: root.showFill ? root.fillEnd : "transparent" }
            }

            startX: root.bl - root.ear + root.topR
            startY: 0
            PathLine { x: root.br + root.ear - root.topR; y: 0 }
            // right shoulder (concave), then right top corner (convex): one of them is zero-sized
            PathArc {
                x: root.br - root.topR; y: root.ear
                radiusX: root.rr(root.ear); radiusY: root.rr(root.ear)
                direction: PathArc.Counterclockwise
            }
            PathArc {
                x: root.br; y: root.ear + root.topR
                radiusX: root.rr(root.topR); radiusY: root.rr(root.topR)
                direction: PathArc.Clockwise
            }
            PathLine { x: root.br; y: root.height - root.safeR }
            PathArc {
                x: root.br - root.safeR; y: root.height
                radiusX: root.rr(root.safeR); radiusY: root.rr(root.safeR)
                direction: PathArc.Clockwise
            }
            PathLine { x: root.bl + root.safeR; y: root.height }
            PathArc {
                x: root.bl; y: root.height - root.safeR
                radiusX: root.rr(root.safeR); radiusY: root.rr(root.safeR)
                direction: PathArc.Clockwise
            }
            PathLine { x: root.bl; y: root.ear + root.topR }
            PathArc {
                x: root.bl + root.topR; y: root.ear
                radiusX: root.rr(root.topR); radiusY: root.rr(root.topR)
                direction: PathArc.Clockwise
            }
            PathArc {
                x: root.bl - root.ear + root.topR; y: 0
                radiusX: root.rr(root.ear); radiusY: root.rr(root.ear)
                direction: PathArc.Counterclockwise
            }
        }

        // 2. Crisp inside outline
        OutlinePath {
            strokeWidth: root.strokeOn ? root.outlineWidth : -1
            strokeGradient: LinearGradient {
                x1: 0
                y1: root.height * 0.2
                x2: root.width
                y2: root.height * 0.8
                GradientStop { position: 0.0; color: root.strokeOn ? root.outlineStart : "transparent" }
                GradientStop { position: 1.0; color: root.strokeOn ? root.outlineEnd : "transparent" }
            }
        }

        // 3. Specular shine sweep along the outline
        OutlinePath {
            strokeWidth: (root.showOutline && root.shineActive) ? 1.6 : -1
            strokeGradient: LinearGradient {
                x1: 0
                y1: root.height * 0.3
                x2: root.width
                y2: root.height * 0.7
                GradientStop { position: Math.max(0.0, Math.min(1.0, root.shineProgress - 0.16)); color: "transparent" }
                GradientStop { position: Math.max(0.0, Math.min(1.0, root.shineProgress)); color: "#d8ffffff" }
                GradientStop { position: Math.max(0.0, Math.min(1.0, root.shineProgress + 0.16)); color: "transparent" }
            }
        }
    }

    // The outline's top edge while the island attaches, fading out as it rises (a notch has none: the
    // screen edge is its top). At rest, a floating island's top edge is part of the loop above.
    Shape {
        anchors.fill: parent
        preferredRendererType: Shape.CurveRenderer
        opacity: Math.max(0, Math.min(1, 1 - root.attC * 2))
        visible: root.strokeOn && !root.loopClosed && opacity > 0.01
        ShapePath {
            strokeWidth: root.outlineWidth
            fillColor: "transparent"
            capStyle: ShapePath.FlatCap
            strokeGradient: LinearGradient {
                x1: 0
                y1: root.height * 0.2
                x2: root.width
                y2: root.height * 0.8
                GradientStop { position: 0.0; color: root.outlineStart }
                GradientStop { position: 1.0; color: root.outlineEnd }
            }
            startX: root.bl + root.pad + root.tIn
            startY: root.y0
            PathLine { x: root.br - root.pad - root.tIn; y: root.y0 }
        }
    }
}
