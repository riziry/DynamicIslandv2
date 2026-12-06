import QtQuick

Rectangle {
    id: seg
    property var model: []
    property int currentIndex: 0
    property int segWidth: 80
    property int segHeight: 30
    signal selected(int index)

    width: Math.max(1, model.length) * segWidth + 4
    height: segHeight
    radius: segHeight * 0.5
    color: Backend.theme.raised || "#17171b"
    border.width: 1
    border.color: Backend.theme.hairline || "#18ffffff"

    Rectangle {
        id: indicator
        visible: seg.currentIndex >= 0
        x: 2 + Math.max(0, Math.min(seg.model.length - 1, seg.currentIndex)) * seg.segWidth
        y: 2
        width: seg.segWidth
        height: seg.height - 4
        radius: height * 0.5
        color: Backend.theme.hover || "#2c2c34"
        border.width: 1
        border.color: Backend.theme.hairline || "#20ffffff"

        Behavior on x { NumberAnimation { duration: Motion.normal; easing.type: Motion.pop } }
    }

    Row {
        x: 2
        y: 2
        height: seg.height - 4

        Repeater {
            model: seg.model
            delegate: Item {
                width: seg.segWidth
                height: seg.height - 4

                Text {
                    anchors.centerIn: parent
                    text: typeof modelData === "string" ? modelData : (modelData.label || "")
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
