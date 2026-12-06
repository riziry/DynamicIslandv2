import QtQuick

// A row of choices with a sliding highlight. Each segment is `segWidth` wide, or wider when its
// label needs it (a wide font like JetBrains Mono spilled "Clipboard" out of a fixed segment).
Rectangle {
    id: seg
    property var model: []
    property int currentIndex: 0
    property int segWidth: 80
    property int segHeight: 30
    signal selected(int index)

    function labelOf(m) { return typeof m === "string" ? m : (m.label || "") }

    implicitWidth: row.width + 4
    width: implicitWidth
    height: segHeight
    radius: segHeight * 0.5
    color: Backend.theme.raised || "#17171b"
    border.width: 1
    border.color: Backend.theme.hairline || "#18ffffff"

    Rectangle {
        id: indicator
        // the selected segment (re-read when the segments are made or change size)
        readonly property Item cur: (rep.count, row.width,
            rep.itemAt(Math.max(0, Math.min(rep.count - 1, seg.currentIndex))))
        visible: seg.currentIndex >= 0
        x: 2 + (cur ? cur.x : 0)
        y: 2
        width: cur ? cur.width : seg.segWidth
        height: seg.height - 4
        radius: height * 0.5
        color: Backend.theme.hover || "#2c2c34"
        border.width: 1
        border.color: Backend.theme.hairline || "#20ffffff"

        Behavior on x { NumberAnimation { duration: Motion.normal; easing.type: Motion.pop } }
        Behavior on width { NumberAnimation { duration: Motion.normal; easing.type: Motion.pop } }
    }

    Row {
        id: row
        x: 2
        y: 2
        height: seg.height - 4

        Repeater {
            id: rep
            model: seg.model
            delegate: Item {
                // measured in the bolder weight, so selecting it doesn't resize it
                width: Math.max(seg.segWidth, Math.ceil(fit.advanceWidth) + 20)
                height: seg.height - 4

                TextMetrics {
                    id: fit
                    font.family: Backend.theme.fontFamily || "Segoe UI"
                    font.pixelSize: 12
                    font.weight: Font.DemiBold
                    text: seg.labelOf(modelData)
                }

                Text {
                    anchors.centerIn: parent
                    text: seg.labelOf(modelData)
                    font.family: Backend.theme.fontFamily || "Segoe UI"
                    font.pixelSize: 12
                    font.weight: index === seg.currentIndex ? Font.DemiBold : Font.Medium
                    color: index === seg.currentIndex ? (Backend.theme.text || "#f5f5f7") : (Backend.theme.text2 || "#99f5f5f7")
                }

                MouseArea {
                    anchors.fill: parent
                    cursorShape: Qt.PointingHandCursor
                    onClicked: seg.selected(index)
                }
            }
        }
    }
}
