import QtQuick
import QtQuick.Effects
import "../components"
import "../pages"
import ".." // PageDock

// Stage C of the island: the open island's pages carousel, with drag-to-slide, the edge
// hover zones and the PageDock. A fixed `expStageW x expStageH` anchored at top-center, so
// layouts never squash or reflow while the island morphs open / closed.
// `win` is the island window (its springs, metrics and page state).
Item {
    required property var win
    // Home, for the clock that flies into the closed pill
    readonly property Item homePage: homePageItem
    id: expandedStage
    readonly property bool active: win.isExpanded && win.overlayMode === ""
    width: win.expStageW
    height: win.expStageH
    anchors.top: parent.top
    anchors.horizontalCenter: parent.horizontalCenter
    visible: opacity > 0.01
    opacity: active ? 1.0 : 0.0
    // follows the body spring both ways (a hard snap to 0.95 on close made the page jump)
    scale: Math.max(0.9, Math.min(1.0, win.bodyW / Math.max(1.0, width)))

    Behavior on opacity {
        NumberAnimation {
            duration: expandedStage.active ? 220 : 115
            easing.type: Easing.OutCubic
        }
    }

    // Interactive Horizontal Drag-to-Slide Across Pages
    DragHandler {
        id: carouselDrag
        enabled: expandedStage.active
            && win.pagesList.length > 1
            && !(win.currentPage === "games" && (Backend.games.activeGame || "") !== "")
        xAxis.enabled: true
        yAxis.enabled: false
        dragThreshold: 12
        grabPermissions: PointerHandler.TakeOverForbidden
        target: null

        property real prevX: 0
        property double prevMs: 0
        property real dragVelPx: 0

        onActiveChanged: {
            if (active) {
                win.pageDragging = true
                win.jumpFromKey = ""
                win.jumpToKey = ""
                win.dragStartPg = win.pgVal
                prevX = centroid.position.x
                prevMs = Date.now()
                dragVelPx = 0
                Backend.dispatch("island:pin")
            } else if (win.pageDragging) {
                win.pageDragging = false
                var w = Math.max(180, expandedStage.width)
                var projected = win.pgVal - (dragVelPx / w) * 0.16
                var targetIdx = Math.round(projected)
                if (Math.abs(targetIdx - Math.round(win.dragStartPg)) > 1) {
                    targetIdx = Math.round(win.dragStartPg) + (targetIdx > win.dragStartPg ? 1 : -1)
                }
                var n = win.pagesList.length
                var stepDelta = targetIdx - Math.round(win.dragStartPg)
                if (stepDelta !== 0 && n > 1) {
                    Backend.dispatch("page:step", { value: stepDelta > 0 ? 1 : -1, swipe: false })
                }
                win.kickSprings()
            }
        }

        onCentroidChanged: {
            if (!active) return
            var nowMs = Date.now()
            var dt = Math.max(0.004, (nowMs - prevMs) * 0.001)
            var curX = centroid.position.x
            dragVelPx = 0.65 * ((curX - prevX) / dt) + 0.35 * dragVelPx
            prevX = curX
            prevMs = nowMs

            var dx = centroid.position.x - centroid.pressPosition.x
            var rawPg = win.dragStartPg - dx / Math.max(180, expandedStage.width)
            var n = win.pagesList.length
            if (Backend.settings.LoopPages === false && n > 0) {
                if (rawPg < 0) rawPg = rawPg * 0.28
                if (rawPg > n - 1) rawPg = (n - 1) + (rawPg - (n - 1)) * 0.28
            }
            win.pgVal = rawPg
            win.pgVel = 0
        }
    }

    // Sliding Pages Viewport
    Item {
        id: pageStage
        anchors.left: parent.left
        anchors.right: parent.right
        anchors.top: parent.top
        anchors.bottom: pageDock.top
        clip: true

        // Helper wrapper macro via inline Items so each page glides, scales, & fades smoothly
        Item {
            readonly property real rel: win.pageRelativeOffset("home")
            visible: Math.abs(rel) < 0.999
            x: Math.round(rel * pageStage.width)
            width: pageStage.width; height: pageStage.height
            scale: 1.0 - 0.055 * Math.min(1.0, Math.abs(rel))
            opacity: Math.max(0.0, 1.0 - 0.58 * Math.min(1.0, Math.abs(rel)))
            HomePage { id: homePageItem; anchors.fill: parent }
        }

        Item {
            readonly property real rel: win.pageRelativeOffset("media")
            visible: Math.abs(rel) < 0.999
            x: Math.round(rel * pageStage.width)
            width: pageStage.width; height: pageStage.height
            scale: 1.0 - 0.055 * Math.min(1.0, Math.abs(rel))
            opacity: Math.max(0.0, 1.0 - 0.58 * Math.min(1.0, Math.abs(rel)))
            MediaPage { anchors.fill: parent }
        }

        Item {
            readonly property real rel: win.pageRelativeOffset("ai")
            visible: Math.abs(rel) < 0.999
            x: Math.round(rel * pageStage.width)
            width: pageStage.width; height: pageStage.height
            scale: 1.0 - 0.055 * Math.min(1.0, Math.abs(rel))
            opacity: Math.max(0.0, 1.0 - 0.58 * Math.min(1.0, Math.abs(rel)))
            AiPage { anchors.fill: parent }
        }

        Item {
            readonly property real rel: win.pageRelativeOffset("timer")
            visible: Math.abs(rel) < 0.999
            x: Math.round(rel * pageStage.width)
            width: pageStage.width; height: pageStage.height
            scale: 1.0 - 0.055 * Math.min(1.0, Math.abs(rel))
            opacity: Math.max(0.0, 1.0 - 0.58 * Math.min(1.0, Math.abs(rel)))
            TimerPage { anchors.fill: parent }
        }

        Item {
            readonly property real rel: win.pageRelativeOffset("todo")
            visible: Math.abs(rel) < 0.999
            x: Math.round(rel * pageStage.width)
            width: pageStage.width; height: pageStage.height
            scale: 1.0 - 0.055 * Math.min(1.0, Math.abs(rel))
            opacity: Math.max(0.0, 1.0 - 0.58 * Math.min(1.0, Math.abs(rel)))
            TodoPage { anchors.fill: parent }
        }

        Item {
            readonly property real rel: win.pageRelativeOffset("shelf")
            visible: Math.abs(rel) < 0.999
            x: Math.round(rel * pageStage.width)
            width: pageStage.width; height: pageStage.height
            scale: 1.0 - 0.055 * Math.min(1.0, Math.abs(rel))
            opacity: Math.max(0.0, 1.0 - 0.58 * Math.min(1.0, Math.abs(rel)))
            ShelfPage { anchors.fill: parent }
        }

        Item {
            readonly property real rel: win.pageRelativeOffset("system")
            visible: Math.abs(rel) < 0.999
            x: Math.round(rel * pageStage.width)
            width: pageStage.width; height: pageStage.height
            scale: 1.0 - 0.055 * Math.min(1.0, Math.abs(rel))
            opacity: Math.max(0.0, 1.0 - 0.58 * Math.min(1.0, Math.abs(rel)))
            SystemPage { anchors.fill: parent }
        }

        Item {
            readonly property real rel: win.pageRelativeOffset("games")
            visible: Math.abs(rel) < 0.999
            x: Math.round(rel * pageStage.width)
            width: pageStage.width; height: pageStage.height
            scale: 1.0 - 0.055 * Math.min(1.0, Math.abs(rel))
            opacity: Math.max(0.0, 1.0 - 0.58 * Math.min(1.0, Math.abs(rel)))
            GamesPage { anchors.fill: parent }
        }

        // Subtle Left / Right Hover Edge Chevrons for 1-Click Mouse Page Navigation
        Item {
            id: leftEdgeZone
            visible: win.pagesList.length > 1
                && !(win.currentPage === "games" && (Backend.games.activeGame || "") !== "")
            anchors.left: parent.left
            anchors.verticalCenter: parent.verticalCenter
            width: 24
            height: 64
            z: 10

            HoverHandler { id: leftEdgeHover }

            Rectangle {
                anchors.left: parent.left
                anchors.leftMargin: 3
                anchors.verticalCenter: parent.verticalCenter
                width: 18
                height: 36
                radius: 9
                opacity: leftEdgeHover.hovered ? 0.95 : 0.0
                scale: leftEdgeMa.pressed ? 0.90 : (leftEdgeHover.hovered ? 1.0 : 0.85)
                // bare chevron: the rectangle only keeps the hit area, no button chrome
                color: "transparent"

                Behavior on opacity { NumberAnimation { duration: 150; easing.type: Easing.OutCubic } }
                Behavior on scale { NumberAnimation { duration: 150; easing.type: Easing.OutBack } }

                FluentIcon {
                    anchors.centerIn: parent
                    glyph: "\uE76B"
                    iconSize: 13
                    iconColor: Backend.theme.text || "#f5f5f7"
                }

                MouseArea {
                    id: leftEdgeMa
                    anchors.fill: parent
                    enabled: leftEdgeHover.hovered
                    cursorShape: Qt.PointingHandCursor
                    onClicked: Backend.dispatch("page:step", { value: -1, swipe: false })
                }
            }
        }

        Item {
            id: rightEdgeZone
            visible: win.pagesList.length > 1
                && !(win.currentPage === "games" && (Backend.games.activeGame || "") !== "")
            anchors.right: parent.right
            anchors.verticalCenter: parent.verticalCenter
            width: 24
            height: 64
            z: 10

            HoverHandler { id: rightEdgeHover }

            Rectangle {
                anchors.right: parent.right
                anchors.rightMargin: 3
                anchors.verticalCenter: parent.verticalCenter
                width: 18
                height: 36
                radius: 9
                opacity: rightEdgeHover.hovered ? 0.95 : 0.0
                scale: rightEdgeMa.pressed ? 0.90 : (rightEdgeHover.hovered ? 1.0 : 0.85)
                // bare chevron: the rectangle only keeps the hit area, no button chrome
                color: "transparent"

                Behavior on opacity { NumberAnimation { duration: 150; easing.type: Easing.OutCubic } }
                Behavior on scale { NumberAnimation { duration: 150; easing.type: Easing.OutBack } }

                FluentIcon {
                    anchors.centerIn: parent
                    glyph: "\uE76C"
                    iconSize: 13
                    iconColor: Backend.theme.text || "#f5f5f7"
                }

                MouseArea {
                    id: rightEdgeMa
                    anchors.fill: parent
                    enabled: rightEdgeHover.hovered
                    cursorShape: Qt.PointingHandCursor
                    onClicked: Backend.dispatch("page:step", { value: 1, swipe: false })
                }
            }
        }
    }

    PageDock {
        id: pageDock
        anchors.left: parent.left
        anchors.right: parent.right
        anchors.bottom: parent.bottom
        carouselPos: win.pgVal
    }
}

