import QtQuick

Item {
    id: slider
    property real from: 0.0
    property real to: 1.0
    property real value: 0.5
    property real stepSize: 0.0
    property real trackHeight: 5
    property real hoverTrackHeight: 7
    property bool alwaysShowKnob: false
    property int knobSize: 14
    property color fillColor: Backend.theme.accent || "#0a84ff"
    property color trackColor: Backend.theme.hover || "#222228"
    property bool dragging: dragArea.pressed

    signal moved(real newValue)
    signal committed(real finalValue)

    implicitWidth: 160
    implicitHeight: 22

    readonly property real norm: (to > from) ? Math.max(0, Math.min(1, (value - from) / (to - from))) : 0
    readonly property real activeTrackH: (dragArea.containsMouse || dragArea.pressed) ? hoverTrackHeight : trackHeight

    function snapVal(raw) {
        var clamped = Math.max(from, Math.min(to, raw))
        if (stepSize > 0) {
            clamped = Math.round((clamped - from) / stepSize) * stepSize + from
            clamped = Math.max(from, Math.min(to, clamped))
        }
        return clamped
    }

    function updateFromX(mx) {
        var frac = width > 0 ? Math.max(0, Math.min(1, mx / width)) : 0
        var v = snapVal(from + frac * (to - from))
        slider.moved(v)
    }

    Rectangle {
        id: track
        anchors.verticalCenter: parent.verticalCenter
        width: parent.width
        height: slider.activeTrackH
        radius: height * 0.5
        color: slider.trackColor

        Behavior on height { NumberAnimation { duration: Motion.fast } }

        Rectangle {
            width: parent.width * slider.norm
            height: parent.height
            radius: parent.radius
            color: slider.fillColor
            // glide between external updates (volume keys, seeking); follow the finger exactly while dragging
            Behavior on width {
                enabled: !dragArea.pressed
                NumberAnimation { duration: Motion.fast; easing.type: Easing.OutCubic }
            }
        }
    }

    Rectangle {
        id: knob
        width: slider.knobSize
        height: slider.knobSize
        radius: width * 0.5
        color: "#ffffff"
        border.width: 1
        border.color: "#33000000"
        anchors.verticalCenter: parent.verticalCenter
        x: Math.max(0, Math.min(slider.width - width, slider.width * slider.norm - width * 0.5))
        Behavior on x {
            enabled: !dragArea.pressed
            NumberAnimation { duration: Motion.fast; easing.type: Easing.OutCubic }
        }
        visible: slider.alwaysShowKnob || dragArea.containsMouse || dragArea.pressed
        scale: dragArea.pressed ? 1.12 : 1.0

        Behavior on scale { NumberAnimation { duration: Motion.fast } }
    }

    MouseArea {
        id: dragArea
        anchors.fill: parent
        hoverEnabled: true
        cursorShape: slider.enabled ? Qt.PointingHandCursor : Qt.ArrowCursor
        onPressed: function(mouse) {
            if (!slider.enabled) return
            slider.updateFromX(mouse.x)
        }
        onPositionChanged: function(mouse) {
            if (!slider.enabled || !pressed) return
            slider.updateFromX(mouse.x)
        }
        onReleased: function(mouse) {
            if (!slider.enabled) return
            var frac = slider.width > 0 ? Math.max(0, Math.min(1, mouse.x / slider.width)) : 0
            slider.committed(slider.snapVal(slider.from + frac * (slider.to - slider.from)))
        }
        onWheel: function(wheel) {
            if (!slider.enabled) return
            var dir = wheel.angleDelta.y > 0 ? 1 : -1
            var st = slider.stepSize > 0 ? slider.stepSize : (slider.to - slider.from) * 0.05
            var nv = slider.snapVal(slider.value + dir * st)
            slider.moved(nv)
            slider.committed(nv)
            wheel.accepted = true
        }
    }
}
