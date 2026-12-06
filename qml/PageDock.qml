import QtQuick
import "components"

Item {
    id: dock
    height: 40
    property var pages: Backend.island.pages || []
    property string currentPage: Backend.island.currentPage || "home"
    property real carouselPos: 0
    property string hoveredLabel: ""
    property real hoveredCenterX: 0
    readonly property bool motionOn: (Backend.theme.animScale !== undefined ? Backend.theme.animScale : 1.0) > 0.01

    readonly property int activeIndex: {
        var list = pages
        for (var i = 0; i < list.length; ++i) {
            if (list[i].key === currentPage) return i
        }
        return 0
    }

    WheelHandler {
        property double lastWheelMs: 0
        onWheel: function(event) {
            var nowMs = Date.now()
            if (nowMs - lastWheelMs < 85) {
                event.accepted = true
                return
            }
            lastWheelMs = nowMs
            var dir = event.angleDelta.y > 0 ? -1 : 1
            Backend.dispatch("page:step", { value: dir, swipe: false })
            event.accepted = true
        }
    }

    // Floating Tooltip Pill Above Hovered Inactive Tab
    Rectangle {
        id: tipBubble
        readonly property bool shown: dock.hoveredLabel.length > 0
        visible: opacity > 0.01
        opacity: shown ? 1.0 : 0.0
        x: Math.max(10, Math.min(dock.width - width - 10, dock.hoveredCenterX - width * 0.5))
        y: shown ? -23 : -18
        width: tipTxt.implicitWidth + 18
        height: 22
        radius: 11
        color: Backend.theme.surface || "#121218"
        border.width: 1
        border.color: "#28ffffff"
        z: 20

        Behavior on opacity { NumberAnimation { duration: Motion.fast; easing.type: Easing.OutCubic } }
        Behavior on y { NumberAnimation { duration: Motion.normal; easing.type: Motion.pop } }
        Behavior on x { NumberAnimation { duration: Motion.fast; easing.type: Easing.OutQuint } }

        Text {
            id: tipTxt
            anchors.centerIn: parent
            text: dock.hoveredLabel
            font.family: Backend.theme.fontFamily || "Segoe UI"
            font.pixelSize: 11
            font.weight: Font.DemiBold
            color: Backend.theme.text || "#f5f5f7"
        }
    }

    // Centered Studio Glass Navigation Bar (`[ Icons + Sliding Active Pill ]`)
    Row {
        anchors.centerIn: parent
        anchors.verticalCenterOffset: -2
        spacing: 6

        // Main Segmented Glass Dock Track
        Rectangle {
            id: track
            height: 30
            width: itemsRow.implicitWidth + 8
            radius: 15
            color: "#10ffffff"
            border.width: 1
            border.color: "#18ffffff"
            anchors.verticalCenter: parent.verticalCenter

            // no width animation of its own: the tab cells already animate, and a second animation chasing
            // them made the track lag its contents.

            // Liquid-Glass Sliding Active Pill Indicator
            Rectangle {
                id: slidingPill
                readonly property Item activeItem: (dock.activeIndex >= 0 && dock.activeIndex < pagesRepeater.count)
                    ? pagesRepeater.itemAt(dock.activeIndex)
                    : null
                visible: activeItem !== null
                x: activeItem ? (itemsRow.x + activeItem.x) : 4
                width: activeItem ? activeItem.width : 58
                height: 24
                anchors.verticalCenter: parent.verticalCenter
                radius: 12
                color: Backend.theme.accentSoft || "#300a84ff"
                border.width: 1
                border.color: Backend.theme.accentEdge || "#660a84ff"

                // a whisper of overshoot so the pill lands like it has mass
                // (snaps while the dock is hidden, so opening the island never shows it sailing over)
                Behavior on x { enabled: dock.visible && dock.motionOn; NumberAnimation { duration: Motion.slow; easing.type: Motion.pop; easing.overshoot: 0.7 } }
                Behavior on width { enabled: dock.visible && dock.motionOn; NumberAnimation { duration: Motion.slow; easing.type: Motion.pop; easing.overshoot: 0.6 } }
            }

            Row {
                id: itemsRow
                anchors.centerIn: parent
                spacing: 2

                Repeater {
                    id: pagesRepeater
                    // Count model + lookup by index: the island state is pushed many times a second
                    // (e.g. 20 Hz while music plays on Home), and an array model would rebuild every tab
                    // on each push, resetting hover states and killing animations.
                    model: dock.pages.length
                    delegate: Item {
                        id: cell
                        readonly property var pg: dock.pages[index] || ({})
                        readonly property bool isActive: cell.pg.key === dock.currentPage
                        readonly property bool isHovered: cellMa.containsMouse

                        // the icon of the page we just landed on gives a small pop
                        onIsActiveChanged: if (isActive && dock.motionOn) iconPop.restart()

                        height: 24
                        width: isActive ? (tabRow.implicitWidth + 18) : 30
                        anchors.verticalCenter: parent.verticalCenter

                        Behavior on width { enabled: dock.visible; NumberAnimation { duration: Motion.normal; easing.type: Easing.OutQuint } }

                        // Subtle hover highlight on inactive tabs
                        Rectangle {
                            anchors.fill: parent
                            radius: 12
                            visible: !cell.isActive && cell.isHovered
                            color: "#16ffffff"
                        }

                        Row {
                            id: tabRow
                            anchors.centerIn: parent
                            spacing: 5
                            scale: cellMa.pressed ? 0.88 : (!cell.isActive && cell.isHovered ? 1.08 : 1.0)

                            Behavior on scale { NumberAnimation { duration: Motion.fast; easing.type: Motion.pop } }

                            FluentIcon {
                                id: tabIcon
                                glyph: cell.pg.glyph || "home"
                                iconSize: 13
                                strokeWeight: cell.isActive ? 2.2 : 1.9
                                iconColor: cell.isActive
                                    ? (Backend.theme.accent || "#0a84ff")
                                    : (cell.isHovered ? (Backend.theme.text || "#f5f5f7") : (Backend.theme.text2 || "#99f5f5f7"))
                                anchors.verticalCenter: parent.verticalCenter
                            }

                            Text {
                                visible: cell.isActive
                                text: cell.pg.label || ""
                                font.family: Backend.theme.fontFamily || "Segoe UI"
                                font.pixelSize: 11
                                font.weight: Font.DemiBold
                                color: Backend.theme.text || "#f5f5f7"
                                anchors.verticalCenter: parent.verticalCenter
                            }
                        }

                        SequentialAnimation {
                            id: iconPop
                            NumberAnimation { target: tabIcon; property: "scale"; to: 1.3; duration: Motion.fast; easing.type: Easing.OutCubic }
                            NumberAnimation { target: tabIcon; property: "scale"; to: 1.0; duration: Motion.slow; easing.type: Motion.pop }
                        }

                        MouseArea {
                            id: cellMa
                            anchors.fill: parent
                            hoverEnabled: true
                            cursorShape: Qt.PointingHandCursor
                            onEntered: {
                                if (!cell.isActive) {
                                    dock.hoveredLabel = cell.pg.label || ""
                                    var pt = cell.mapToItem(dock, cell.width * 0.5, 0)
                                    dock.hoveredCenterX = pt.x
                                } else {
                                    dock.hoveredLabel = ""
                                }
                            }
                            onPositionChanged: {
                                if (!cell.isActive) {
                                    var pt = cell.mapToItem(dock, cell.width * 0.5, 0)
                                    dock.hoveredCenterX = pt.x
                                }
                            }
                            onExited: {
                                if (dock.hoveredLabel === (cell.pg.label || "")) {
                                    dock.hoveredLabel = ""
                                }
                            }
                            onClicked: {
                                dock.hoveredLabel = ""
                                Backend.dispatch("page:go", cell.pg.key)
                            }
                        }
                    }
                }
            }
        }
    }
}
