import QtQuick
import QtQuick.Shapes

Item {
    id: root
    property real bodyW: 128
    property real bodyH: 34
    property real cornerR: 17
    property real earS: 0
    property bool attached: false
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

    readonly property real safeR: Math.max(0, Math.min(cornerR, bodyW * 0.5, attached ? Math.max(0, bodyH - earS) : bodyH * 0.5))
    readonly property real pad: Math.max(0.5, outlineWidth * 0.5)
    readonly property real rIn: Math.max(0, safeR - pad)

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

    Shape {
        anchors.fill: parent
        preferredRendererType: Shape.CurveRenderer

        // 1. Main Fill Silhouette (Pill or Notch with concave top ears)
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

            startX: root.earS > 0.05 ? 0 : root.safeR
            startY: 0

            PathLine {
                x: root.earS > 0.05 ? root.width : (root.width - root.safeR)
                y: 0
            }
            PathArc {
                x: root.earS > 0.05 ? (root.width - root.earS) : root.width
                y: root.earS > 0.05 ? root.earS : root.safeR
                radiusX: root.earS > 0.05 ? root.earS : root.safeR
                radiusY: root.earS > 0.05 ? root.earS : root.safeR
                direction: root.earS > 0.05 ? PathArc.Counterclockwise : PathArc.Clockwise
            }
            PathLine {
                x: root.width - root.earS
                y: root.height - root.safeR
            }
            PathArc {
                x: root.width - root.earS - root.safeR
                y: root.height
                radiusX: root.safeR
                radiusY: root.safeR
                direction: PathArc.Clockwise
            }
            PathLine {
                x: root.earS + root.safeR
                y: root.height
            }
            PathArc {
                x: root.earS
                y: root.height - root.safeR
                radiusX: root.safeR
                radiusY: root.safeR
                direction: PathArc.Clockwise
            }
            PathLine {
                x: root.earS
                y: root.earS > 0.05 ? root.earS : root.safeR
            }
            PathArc {
                x: root.earS > 0.05 ? 0 : root.safeR
                y: 0
                radiusX: root.earS > 0.05 ? root.earS : root.safeR
                radiusY: root.earS > 0.05 ? root.earS : root.safeR
                direction: root.earS > 0.05 ? PathArc.Counterclockwise : PathArc.Clockwise
            }
        }

        // 2. Crisp Inside Outline Stroke (open top when attached to screen top edge)
        ShapePath {
            strokeWidth: (!root.showOutline || root.outlineMode === 0) ? -1 : root.outlineWidth
            fillColor: "transparent"
            capStyle: ShapePath.RoundCap
            joinStyle: ShapePath.RoundJoin
            strokeGradient: LinearGradient {
                x1: 0
                y1: root.height * 0.2
                x2: root.width
                y2: root.height * 0.8
                GradientStop { position: 0.0; color: (!root.showOutline || root.outlineMode === 0) ? "transparent" : root.outlineStart }
                GradientStop { position: 1.0; color: (!root.showOutline || root.outlineMode === 0) ? "transparent" : root.outlineEnd }
            }

            startX: root.earS > 0.05 ? root.width : (root.pad + root.rIn)
            startY: root.earS > 0.05 ? 0 : root.pad

            PathLine {
                x: root.earS > 0.05 ? root.width : (root.width - root.pad - root.rIn)
                y: root.earS > 0.05 ? 0 : root.pad
            }
            PathArc {
                x: root.earS > 0.05 ? (root.width - root.earS - root.pad) : (root.width - root.pad)
                y: root.earS > 0.05 ? root.earS : (root.pad + root.rIn)
                radiusX: root.earS > 0.05 ? (root.earS + root.pad) : root.rIn
                radiusY: root.earS > 0.05 ? root.earS : root.rIn
                direction: root.earS > 0.05 ? PathArc.Counterclockwise : PathArc.Clockwise
            }
            PathLine {
                x: root.width - root.earS - root.pad
                y: root.height - root.pad - root.rIn
            }
            PathArc {
                x: root.width - root.earS - root.pad - root.rIn
                y: root.height - root.pad
                radiusX: root.rIn
                radiusY: root.rIn
                direction: PathArc.Clockwise
            }
            PathLine {
                x: root.earS + root.pad + root.rIn
                y: root.height - root.pad
            }
            PathArc {
                x: root.earS + root.pad
                y: root.height - root.pad - root.rIn
                radiusX: root.rIn
                radiusY: root.rIn
                direction: PathArc.Clockwise
            }
            PathLine {
                x: root.earS + root.pad
                y: root.earS > 0.05 ? root.earS : (root.pad + root.rIn)
            }
            PathArc {
                x: root.earS > 0.05 ? 0 : (root.pad + root.rIn)
                y: root.earS > 0.05 ? 0 : root.pad
                radiusX: root.earS > 0.05 ? (root.earS + root.pad) : root.rIn
                radiusY: root.earS > 0.05 ? root.earS : root.rIn
                direction: root.earS > 0.05 ? PathArc.Counterclockwise : PathArc.Clockwise
            }
        }

        // 3. Specular Shine Sweep Along Outline
        ShapePath {
            strokeWidth: (root.showOutline && root.shineActive) ? 1.6 : -1
            fillColor: "transparent"
            capStyle: ShapePath.RoundCap
            joinStyle: ShapePath.RoundJoin
            strokeGradient: LinearGradient {
                x1: 0
                y1: root.height * 0.3
                x2: root.width
                y2: root.height * 0.7
                GradientStop { position: Math.max(0.0, Math.min(1.0, root.shineProgress - 0.16)); color: "transparent" }
                GradientStop { position: Math.max(0.0, Math.min(1.0, root.shineProgress)); color: "#d8ffffff" }
                GradientStop { position: Math.max(0.0, Math.min(1.0, root.shineProgress + 0.16)); color: "transparent" }
            }

            startX: root.earS > 0.05 ? root.width : (root.pad + root.rIn)
            startY: root.earS > 0.05 ? 0 : root.pad

            PathLine {
                x: root.earS > 0.05 ? root.width : (root.width - root.pad - root.rIn)
                y: root.earS > 0.05 ? 0 : root.pad
            }
            PathArc {
                x: root.earS > 0.05 ? (root.width - root.earS - root.pad) : (root.width - root.pad)
                y: root.earS > 0.05 ? root.earS : (root.pad + root.rIn)
                radiusX: root.earS > 0.05 ? (root.earS + root.pad) : root.rIn
                radiusY: root.earS > 0.05 ? root.earS : root.rIn
                direction: root.earS > 0.05 ? PathArc.Counterclockwise : PathArc.Clockwise
            }
            PathLine {
                x: root.width - root.earS - root.pad
                y: root.height - root.pad - root.rIn
            }
            PathArc {
                x: root.width - root.earS - root.pad - root.rIn
                y: root.height - root.pad
                radiusX: root.rIn
                radiusY: root.rIn
                direction: PathArc.Clockwise
            }
            PathLine {
                x: root.earS + root.pad + root.rIn
                y: root.height - root.pad
            }
            PathArc {
                x: root.earS + root.pad
                y: root.height - root.pad - root.rIn
                radiusX: root.rIn
                radiusY: root.rIn
                direction: PathArc.Clockwise
            }
            PathLine {
                x: root.earS + root.pad
                y: root.earS > 0.05 ? root.earS : (root.pad + root.rIn)
            }
            PathArc {
                x: root.earS > 0.05 ? 0 : (root.pad + root.rIn)
                y: root.earS > 0.05 ? 0 : root.pad
                radiusX: root.earS > 0.05 ? (root.earS + root.pad) : root.rIn
                radiusY: root.earS > 0.05 ? root.earS : root.rIn
                direction: root.earS > 0.05 ? PathArc.Counterclockwise : PathArc.Clockwise
            }
        }
    }
}
