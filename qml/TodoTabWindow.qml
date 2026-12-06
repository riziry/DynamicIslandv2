import QtQuick
import "components"
import QtQuick.Window

// The tucked To-do on a screen edge. Peeks out a few px on hover; a click, or a pull away from the
// edge, opens the list again; a drag along the edge slides the tab to another height.
//
// Shown and hidden only by TodoFloatWindow, in step with TodoMorphOverlay: it appears with its face
// hidden at the spot the card is about to land on, and goes blank for a frame before hiding (so the
// next show never flashes an old frame).
Window {
    id: tabWin
    property var morph: null
    property int edge: 1
    readonly property real faceW: 34
    readonly property real faceH: 116
    // inner room beside the face for the hover peek and the pull-out stretch
    readonly property real pad: 26

    property bool faceShown: false
    property bool revealPending: false
    property bool hidePending: false

    property bool pressed: false
    property real pressGX: 0
    property real pressGY: 0
    property real pressWY: 0
    property bool movedAlong: false
    property real pull: 0
    // released to open: hold the face as it is until the morph has taken it over
    property bool opening: false

    signal openRequested()
    signal slid(real faceX, real faceY)

    width: faceW + pad
    height: faceH
    visible: false
    color: "transparent"
    objectName: "todoTabWindow"
    title: "To-do tab"
    // never takes focus: it is a handle, not a place to type
    flags: Qt.Tool | Qt.FramelessWindowHint | Qt.WindowStaysOnTopHint | Qt.WindowDoesNotAcceptFocus
    transientParent: null

    // Wait at the edge (face hidden) for the card to land here
    function place(e, r) {
        edge = e
        x = Math.round(e === 1 ? r.x - pad : r.x)
        y = Math.round(r.y)
        faceShown = false
        hidePending = false
        visible = true
    }
    // where the face is at rest, and where it is right now (it may be peeking / stretched)
    function faceRect() {
        return { x: edge === 1 ? x + pad : x, y: y, w: faceW, h: faceH }
    }
    function visualFaceRect() {
        return { x: edge === 1 ? x + width - face.width : x, y: y, w: face.width, h: faceH }
    }
    function reveal() {
        faceShown = true
        revealPending = true
        revealFallback.restart()
    }
    function showNow() {
        faceShown = true
        visible = true
    }
    function hideAfterBlank() {
        faceShown = false
        pressed = false
        opening = false
        pull = 0
        hidePending = true
        hideFallback.restart()
    }
    // the open didn't happen (busy): let the face settle back
    function settle() {
        opening = false
        pull = 0
    }

    onFrameSwapped: {
        if (hidePending) {
            hidePending = false
            hideFallback.stop()
            visible = false
            return
        }
        if (revealPending) {
            revealPending = false
            revealFallback.stop()
            if (morph) morph.release()
        }
    }
    Timer {
        id: revealFallback
        interval: 150
        onTriggered: {
            if (tabWin.revealPending) {
                tabWin.revealPending = false
                if (tabWin.morph) tabWin.morph.release()
            }
        }
    }
    Timer {
        id: hideFallback
        interval: 120
        onTriggered: {
            if (tabWin.hidePending) {
                tabWin.hidePending = false
                tabWin.visible = false
            }
        }
    }

    // a few px out on hover; follows the pointer (rubber-banded) while being pulled out
    readonly property real peek: !faceShown ? 0
        : ((pressed || opening) ? Math.min(pad - 2, pull * 0.45) : (ma.containsMouse ? 5 : 0))
    property real peekShown: peek
    Behavior on peekShown {
        enabled: !tabWin.pressed && !tabWin.opening
        NumberAnimation { duration: Motion.ms(200); easing.type: Easing.OutCubic }
    }

    TodoTabFace {
        id: face
        edge: tabWin.edge
        width: tabWin.faceW + tabWin.peekShown
        height: tabWin.faceH
        x: tabWin.edge === 1 ? tabWin.width - width : 0
        opacity: tabWin.faceShown ? 1 : 0
        hot: ma.containsMouse || tabWin.pressed
    }

    MouseArea {
        id: ma
        x: face.x
        width: face.width
        height: parent.height
        enabled: tabWin.faceShown
        hoverEnabled: true
        cursorShape: Qt.PointingHandCursor

        onPressed: {
            var c = Backend.cursorPos()
            tabWin.pressGX = c.x
            tabWin.pressGY = c.y
            tabWin.pressWY = tabWin.y
            tabWin.movedAlong = false
            tabWin.pull = 0
            tabWin.pressed = true
        }
        onPositionChanged: {
            if (!tabWin.pressed) return
            var c = Backend.cursorPos()
            var dy = c.y - tabWin.pressGY
            var out = tabWin.edge === 1 ? tabWin.pressGX - c.x : c.x - tabWin.pressGX
            tabWin.pull = Math.max(0, out)
            if (Math.abs(dy) > 3) tabWin.movedAlong = true
            if (tabWin.movedAlong) {
                var r = tabWin.faceRect()
                var info = Backend.screenInfoAt(r.x + r.w * 0.5, c.y)
                var ny = tabWin.pressWY + dy
                tabWin.y = Math.round(Math.max(info.ay + 8, Math.min(info.ay + info.ah - tabWin.faceH - 8, ny)))
            }
        }
        onReleased: {
            if (!tabWin.pressed) return
            var pulledOut = tabWin.pull > 28
            var moved = tabWin.movedAlong
            if (pulledOut || !moved) {
                tabWin.opening = true
                tabWin.pressed = false
                tabWin.openRequested()
                return
            }
            tabWin.pressed = false
            tabWin.pull = 0
            var r = tabWin.faceRect()
            tabWin.slid(r.x, r.y)
        }
        onCanceled: {
            tabWin.pressed = false
            tabWin.pull = 0
        }
    }
}
