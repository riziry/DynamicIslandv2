import QtQuick
import QtQuick.Shapes

Item {
    id: ring
    property real progress: 0.0
    property real strokeWidth: 6.0
    property color ringColor: Backend.theme.accent || "#0a84ff"
    property color trackColor: Backend.theme.hairline || "#1affffff"

    property real animProgress: progress
    Behavior on animProgress {
        NumberAnimation { duration: Motion.slow; easing.type: Easing.OutCubic }
    }
    Behavior on ringColor {
        ColorAnimation { duration: Motion.normal }
    }

    readonly property real pad: strokeWidth * 0.5 + 0.5
    readonly property real rx: Math.max(1, width * 0.5 - pad)
    readonly property real ry: Math.max(1, height * 0.5 - pad)
    readonly property real clampedProg: Math.max(0.0, Math.min(1.0, animProgress))

    Shape {
        anchors.fill: parent
        preferredRendererType: Shape.CurveRenderer

        // Background Track Circle
        ShapePath {
            strokeWidth: ring.strokeWidth
            strokeColor: ring.trackColor
            fillColor: "transparent"
            capStyle: ShapePath.RoundCap

            PathAngleArc {
                centerX: ring.width * 0.5
                centerY: ring.height * 0.5
                radiusX: ring.rx
                radiusY: ring.ry
                startAngle: -90
                sweepAngle: 360
            }
        }

        // Active Progress Arc
        ShapePath {
            strokeWidth: ring.clampedProg > 0.003 ? ring.strokeWidth : -1
            strokeColor: ring.clampedProg > 0.003 ? ring.ringColor : "transparent"
            fillColor: "transparent"
            capStyle: ShapePath.RoundCap

            PathAngleArc {
                centerX: ring.width * 0.5
                centerY: ring.height * 0.5
                radiusX: ring.rx
                radiusY: ring.ry
                startAngle: -90
                sweepAngle: Math.max(0.5, ring.clampedProg * 359.95)
            }
        }
    }
}
