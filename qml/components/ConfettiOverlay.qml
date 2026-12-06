import QtQuick

Item {
    id: layer
    property real originX: width * 0.5
    property real originY: 44

    ListModel { id: confettiModel }

    // The `confetti` moment: off = none; its pace stretches the fall (with the speed setting,
    // which it used to ignore) and its strength is how much is thrown.
    function burst() {
        confettiModel.clear()
        if (!Motion.enabled("confetti"))
            return
        var pace = Math.max(0.3, Motion.pace("confetti"))
        var count = Math.round(56 * Math.max(0, Math.min(3, Motion.strength("confetti"))))
        var cols = Backend.theme.rainbow || ["#ff5f6d", "#ffa74f", "#ffe066", "#7ae582", "#5ac8fa", "#a78bfa", "#f472b6"]
        for (var i = 0; i < count; ++i) {
            confettiModel.append({
                "sx": originX + (Math.random() - 0.5) * 60,
                "sy": originY,
                "dx": (Math.random() - 0.5) * 520,
                "peakY": -(40 + Math.random() * 105),
                "endY": 180 + Math.random() * 190,
                "rot": (Math.random() - 0.5) * 1400,
                "dur": (1500 + Math.random() * 850) * pace,
                "delay": Math.random() * 120 * pace,
                "col": cols[i % cols.length],
                "round": (i % 3 === 0),
                "pw": 5 + Math.random() * 3,
                "ph": 8 + Math.random() * 5
            })
        }
    }

    Repeater {
        model: confettiModel
        delegate: Rectangle {
            id: piece
            x: model.sx
            y: model.sy
            width: model.round ? 7 : model.pw
            height: model.round ? 7 : model.ph
            radius: model.round ? 3.5 : 2
            color: model.col
            opacity: 0

            SequentialAnimation {
                running: true
                PauseAnimation { duration: model.delay }
                ParallelAnimation {
                    NumberAnimation {
                        target: piece; property: "x"
                        from: model.sx; to: model.sx + model.dx
                        duration: model.dur; easing.type: Easing.OutQuad
                    }
                    SequentialAnimation {
                        NumberAnimation {
                            target: piece; property: "y"
                            from: model.sy; to: model.sy + model.peakY
                            duration: model.dur * 0.28; easing.type: Easing.OutQuad
                        }
                        NumberAnimation {
                            target: piece; property: "y"
                            to: model.sy + model.endY
                            duration: model.dur * 0.72; easing.type: Easing.InQuad
                        }
                    }
                    NumberAnimation {
                        target: piece; property: "rotation"
                        from: 0; to: model.rot
                        duration: model.dur
                    }
                    SequentialAnimation {
                        PropertyAction { target: piece; property: "opacity"; value: 1.0 }
                        PauseAnimation { duration: model.dur * 0.68 }
                        NumberAnimation {
                            target: piece; property: "opacity"
                            to: 0.0; duration: model.dur * 0.32
                        }
                    }
                }
            }
        }
    }
}
