import QtQuick
import "components"
import QtQuick.Window

// The To-do list popped out of the island: a small frameless window that stays on top of
// everything, can be dragged by its header, resized from its edges, and remembers where it was.
// It shows the same TodoPage as the island (same backend list, so both stay in sync).
//
// Edge tuck: dragged into a screen edge (pushed past the point where it stops), or flung hard toward
// one, it tucks into a slim "To-do" tab on that edge (TodoTabWindow); a click or a pull on the tab
// brings it back.
//
// The window itself never travels: every trip (island ⇄ window ⇄ tab) is drawn by
// TodoMorphOverlay (`morph`), which hands over at identical pixels. Without that surface
// (animations off, ...) things simply appear in place.
Window {
    id: todoWin
    property var island: null
    property var morph: null
    readonly property var s: Backend.settings || ({})

    readonly property real animScale: Backend.theme.animScale !== undefined ? Backend.theme.animScale : 1.0
    readonly property bool motionOn: animScale > 0.01

    property bool placed: false
    property bool closing: false
    property bool revealPending: false
    property bool hidePending: false
    property real cardOpacity: 1.0
    property real cardScale: 1.0

    // ---- edge tuck state ----
    property bool tucked: false
    property int tuckEdge: 1

    // ---- drag state (the header drags the window; see dragStart/Move/End) ----
    property bool dragging: false
    property real pressGX: 0
    property real pressGY: 0
    property real pressWX: 0
    property real pressWY: 0
    property real lastT: 0
    property real lastX: 0
    property real lastY: 0
    property real velX: 0
    property real velY: 0
    // the outer screen edge the window is being pushed into (-1: none): letting go tucks it there
    property int armedEdge: -1
    property int hintSide: 1
    property real squeeze: armedEdge >= 0 ? 0.97 : 1.0
    Behavior on squeeze { NumberAnimation { duration: Motion.ms(170); easing.type: Easing.OutCubic } }
    property real hintShown: armedEdge >= 0 ? 1.0 : 0.0
    Behavior on hintShown { NumberAnimation { duration: Motion.ms(170); easing.type: Easing.OutCubic } }

    width: 320
    height: 400
    minimumWidth: 240
    minimumHeight: 200
    // shown from Component.onCompleted once it knows where (and whether: it may start tucked)
    visible: false
    color: "transparent"
    objectName: "todoFloatWindow"
    title: "To-do"
    // Tool: no taskbar button. StaysOnTop: floats over other apps.
    flags: Qt.Tool | Qt.FramelessWindowHint | Qt.WindowStaysOnTopHint
    // Loaded by a Loader with no window of its own: without this, Qt 6.7+ makes the Loader
    // the transient parent and defers showing this window forever.
    transientParent: null

    function dur(ms) { return Motion.ms(ms, 60) }

    Component.onCompleted: {
        var w = s.TodoFloatW > 0 ? s.TodoFloatW : 320
        var h = s.TodoFloatH > 0 ? s.TodoFloatH : 400
        var availW = Screen.desktopAvailableWidth
        var availH = Screen.desktopAvailableHeight
        w = Math.min(w, availW - 16)
        h = Math.min(h, availH - 16)
        var px = s.TodoFloatX !== undefined ? s.TodoFloatX : -1
        var py = s.TodoFloatY !== undefined ? s.TodoFloatY : -1
        // first time, or the saved spot is now off-screen (monitor unplugged / resolution change)
        if (px < 0 || py < 0 || px > availW - 60 || py > availH - 40) {
            px = availW - w - 24
            py = 96
        }
        width = w
        height = h
        x = px
        y = py

        if (s.TodoTucked === true) {
            // it was tucked when the app last closed: come back as the tab
            restoreTab()
            placed = true
            return
        }

        var fromIsland = (Backend.windows && Backend.windows.todoFloatFromIsland) || false
        var handedOff = false
        if (motionOn && fromIsland && morph && island) {
            // Popped out of the island: the card flies here from the island's body. Ours stays
            // hidden until it lands exactly on top of it.
            handedOff = morph.popOut(island.bodyGlobalRect(), { x: px, y: py, w: w, h: h },
                                     function() { todoWin.reveal() })
        }
        if (handedOff) {
            cardOpacity = 0
        } else if (motionOn) {
            cardOpacity = 0
            cardScale = 0.96
            fadeIn.start()
        }
        visible = true
        placed = true
    }

    onVisibleChanged: {
        if (visible) {
            // registered as an aux window, the island's fullscreen / overlap check ignores it
            Backend.registerAuxWindow("todo", todoWin)
        }
    }

    // ---- hand-off with the morph surface -------------------------------------------------------
    // The morph's card sits exactly on ours: show ours, and once that frame is out, let it go.
    function reveal() {
        cardOpacity = 1
        cardScale = 1
        revealPending = true
        revealFallback.restart()
    }

    // Hide only after a blank frame is out, so the next show can't flash the old card for a frame.
    function hideAfterBlank() {
        cardOpacity = 0
        hidePending = true
        hideFallback.restart()
    }

    onFrameSwapped: {
        if (hidePending) {
            hidePending = false
            hideFallback.stop()
            visible = false
            return
        }
        if (!revealPending) return
        revealPending = false
        revealFallback.stop()
        if (morph) morph.release()
    }

    Timer {
        id: revealFallback
        interval: 150
        onTriggered: {
            if (todoWin.revealPending) {
                todoWin.revealPending = false
                if (todoWin.morph) todoWin.morph.release()
            }
        }
    }
    Timer {
        id: hideFallback
        interval: 120
        onTriggered: {
            if (todoWin.hidePending) {
                todoWin.hidePending = false
                todoWin.visible = false
            }
        }
    }

    function closeToIsland() {
        if (closing || tucked) return
        closing = true
        // keep the spot it had (a move that ended moments ago may still be waiting to save)
        if (geomSave.running) {
            geomSave.stop()
            saveGeom()
        }
        placed = false
        fadeIn.stop()
        nudge.stop()
        revealPending = false
        revealFallback.stop()

        var started = false
        if (motionOn && morph) {
            // the morph shows our card where we are, then carries it into the island; we hide as
            // soon as its copy is on screen
            started = morph.absorb({ x: x, y: y, w: width, h: height }, card.listContentY,
                function() {
                    todoWin.cardOpacity = 0
                    todoWin.visible = false
                },
                function() { Backend.dispatch("todo:float", false) })
        }
        if (!started) {
            if (motionOn) {
                fadeOut.start()
            } else {
                Backend.dispatch("todo:float", false)
            }
        }
    }

    // ---- dragging, edge push and fling -----------------------------------------------------------
    // The header drives the move itself (not the OS move loop) so it can stop at screen edges, see
    // the speed and notice the moment it is let go. It reads the real pointer position: mouse-event
    // coordinates are relative to this very window, which is moving.
    function dragStart() {
        if (closing || tucked || cardOpacity < 0.99) return
        if (morph && morph.busy && !morph.arrived) return
        var c = Backend.cursorPos()
        pressGX = c.x
        pressGY = c.y
        pressWX = x
        pressWY = y
        lastT = Date.now()
        lastX = c.x
        lastY = c.y
        velX = 0
        velY = 0
        armedEdge = -1
        dragging = true
    }

    function dragMove() {
        if (!dragging) return
        var c = Backend.cursorPos()
        var now = Date.now()
        var dt = (now - lastT) / 1000
        if (dt > 0.002) {
            velX = 0.6 * ((c.x - lastX) / dt) + 0.4 * velX
            velY = 0.6 * ((c.y - lastY) / dt) + 0.4 * velY
            lastT = now
            lastX = c.x
            lastY = c.y
        }

        var nx = pressWX + (c.x - pressGX)
        var ny = pressWY + (c.y - pressGY)
        var info = Backend.screenInfoAt(c.x, c.y)
        var left = info.ax
        var right = info.ax + info.aw
        var arm = -1
        // Outer edges stop the window ("mentok"); pushing on past that point arms the tuck. The push
        // needed is capped by how far the pointer can still travel before it meets the edge itself.
        // Edges with another monitor beyond them let the window cross as usual.
        if (info.leftOpen && nx < left) {
            var gripL = pressGX - pressWX
            if (left - nx >= Math.max(6, Math.min(28, gripL - 4))) arm = 0
            nx = left
        } else if (info.rightOpen && nx + width > right) {
            var gripR = pressWX + width - pressGX
            if (nx + width - right >= Math.max(6, Math.min(28, gripR - 4))) arm = 1
            nx = right - width
        }
        // keep the header on screen
        ny = Math.max(info.ay, Math.min(info.ay + info.ah - 38, ny))
        x = Math.round(nx)
        y = Math.round(ny)
        if (arm >= 0) hintSide = arm
        armedEdge = arm
    }

    function dragEnd() {
        if (!dragging) return
        dragging = false
        var c = Backend.cursorPos()
        var hinted = armedEdge >= 0
        var edge = armedEdge
        armedEdge = -1
        // the speed it was let go at (zero if the pointer had come to rest first)
        var moving = (Date.now() - lastT) < 70
        var vx = moving ? velX : 0
        var vy = moving ? velY : 0
        var info = Backend.screenInfoAt(c.x, c.y)
        if (edge < 0) edge = flingEdge(vx, vy, c, info)
        if (edge >= 0) tuckTo(edge, info, hinted ? 0 : vx, hinted)
        // (an ordinary move saves itself once it settles: onX/YChanged)
    }

    // Thrown fast, mostly sideways, after a real drag toward an outer edge it would reach soon
    function flingEdge(vx, vy, c, info) {
        var speed = Math.abs(vx)
        if (speed < 1300 || speed < Math.abs(vy) * 1.2) return -1
        var toward = vx > 0 ? 1 : 0
        var travelled = (c.x - pressGX) * (toward === 1 ? 1 : -1)
        if (travelled < 90) return -1
        if (toward === 1 && !info.rightOpen) return -1
        if (toward === 0 && !info.leftOpen) return -1
        var gap = toward === 1 ? info.ax + info.aw - (x + width) : x - info.ax
        return gap <= speed * 0.32 ? toward : -1
    }

    // The tab's spot on an edge: centred on `centerY`, inside the work area
    function tabRectOn(edge, info, centerY) {
        var fw = tab.faceW, fh = tab.faceH
        var ty = Math.max(info.ay + 8, Math.min(info.ay + info.ah - fh - 8, Math.round(centerY - fh * 0.5)))
        var tx = edge === 1 ? info.ax + info.aw - fw : info.ax
        return { x: tx, y: ty, w: fw, h: fh }
    }

    function tuckTo(edge, info, vx, hinted) {
        var tr = tabRectOn(edge, info, y + height * 0.5)
        // the card as it looks right now (squeezed toward its edge while the hint was showing)
        var sq = squeeze
        var cw = width * sq
        var ch = height * sq
        var from = { x: hintSide === 1 ? x + width - cw : x, y: y + (height - ch) * 0.5,
                     w: cw, h: ch, layoutW: width, layoutH: height }
        // a fling keeps its speed: start the flight already moving as fast as the hand let go
        var travel = Math.abs((tr.x + tr.w * 0.5) - (from.x + from.w * 0.5))
        var v0 = travel > 1 ? Math.min(16, Math.abs(vx) / travel) : 0

        tucked = true
        tuckEdge = edge
        geomSave.stop()
        tab.place(edge, tr)
        var ok = motionOn && morph && morph.tuck(from, tr, edge, v0, card.listContentY, hinted,
            function() { todoWin.hideAfterBlank() },
            function() { tab.reveal() })
        if (!ok) {
            cardOpacity = 0
            visible = false
            tab.showNow()
        }
        Backend.dispatch("todo:tuck", { edge: edge, x: tr.x, y: tr.y })
    }

    // Startup in the tucked state: the tab on its edge (re-snapped, in case the screens changed)
    function restoreTab() {
        var e = s.TodoTuckEdge === 0 ? 0 : 1
        var tx = s.TodoTuckX !== undefined ? s.TodoTuckX : -1
        var ty = s.TodoTuckY !== undefined ? s.TodoTuckY : -1
        var known = tx >= 0 && ty >= 0
        var info = known ? Backend.screenInfoAt(tx + tab.faceW * 0.5, ty + tab.faceH * 0.5)
                         : Backend.screenInfoAt(x + width * 0.5, y + height * 0.5)
        var r = tabRectOn(e, info, known ? ty + tab.faceH * 0.5 : y + height * 0.5)
        tucked = true
        tuckEdge = e
        cardOpacity = 0
        tab.place(e, r)
        tab.showNow()
    }

    // Out of the tab: the list slides back out beside the edge it was tucked into
    function untuck() {
        if (!tucked || closing) return
        if (morph && morph.busy && !morph.arrived) {
            tab.settle()
            return
        }
        var fr = tab.visualFaceRect()
        var info = Backend.screenInfoAt(fr.x + fr.w * 0.5, fr.y + fr.h * 0.5)
        var w = width
        var h = height
        var nx = tuckEdge === 1 ? info.ax + info.aw - w - 16 : info.ax + 16
        var ny = Math.max(info.ay + 8, Math.min(info.ay + info.ah - h - 8, Math.round(fr.y + fr.h * 0.5 - h * 0.5)))
        placed = false
        x = nx
        y = ny
        placed = true
        tucked = false
        cardScale = 1
        cardOpacity = 0
        // blank, at the spot the card will land on (it went blank for a frame before it was hidden)
        visible = true
        var ok = motionOn && morph && morph.untuck(fr, { x: nx, y: ny, w: w, h: h }, tuckEdge,
            function() { tab.hideAfterBlank() },
            function() { todoWin.reveal() })
        if (!ok) {
            tab.hideAfterBlank()
            cardOpacity = 1
        }
        Backend.dispatch("todo:untuck", {})
        saveGeom()
    }

    // Fallbacks when there is no morph to ride: a quick settle in place
    ParallelAnimation {
        id: fadeIn
        NumberAnimation { target: todoWin; property: "cardScale"; from: 0.96; to: 1.0; duration: todoWin.dur(260); easing.type: Easing.OutCubic }
        NumberAnimation { target: todoWin; property: "cardOpacity"; from: 0.0; to: 1.0; duration: todoWin.dur(200); easing.type: Easing.OutCubic }
    }
    SequentialAnimation {
        id: fadeOut
        ParallelAnimation {
            NumberAnimation { target: todoWin; property: "cardScale"; to: 0.94; duration: todoWin.dur(170); easing.type: Easing.InCubic }
            NumberAnimation { target: todoWin; property: "cardOpacity"; to: 0.0; duration: todoWin.dur(170); easing.type: Easing.InCubic }
        }
        ScriptAction {
            script: {
                if (todoWin.island) todoWin.island.bumpIsland(0.6)
                Backend.dispatch("todo:float", false)
            }
        }
    }

    // Asked for while popped out (hotkey, Home's "Now" card...): come forward with a small nudge,
    // or out of its tab if it is tucked away
    SequentialAnimation {
        id: nudge
        NumberAnimation { target: todoWin; property: "cardScale"; to: 1.035; duration: Motion.ms(110); easing.type: Easing.OutCubic }
        NumberAnimation { target: todoWin; property: "cardScale"; to: 1.0; duration: Motion.ms(280); easing.type: Motion.pop }
    }

    readonly property int ping: (Backend.windows && Backend.windows.todoFloatPing) || 0
    onPingChanged: {
        if (closing) return
        if (tucked) {
            untuck()
            return
        }
        if (cardOpacity < 0.99) return
        todoWin.raise()
        todoWin.requestActivate()
        if (motionOn) nudge.restart()
    }

    // ---- geometry persistence ------------------------------------------------------------------
    // Saved once a move/resize settles, not on every pixel of the drag
    onXChanged: if (placed && !tucked) geomSave.restart()
    onYChanged: if (placed && !tucked) geomSave.restart()
    onWidthChanged: if (placed && !tucked) geomSave.restart()
    onHeightChanged: if (placed && !tucked) geomSave.restart()

    function saveGeom() {
        Backend.dispatch("todo:floatGeom", { x: todoWin.x, y: todoWin.y, w: todoWin.width, h: todoWin.height })
    }

    Timer {
        id: geomSave
        interval: 350
        onTriggered: todoWin.saveGeom()
    }

    TodoCard {
        id: card
        anchors.fill: parent
        opacity: todoWin.cardOpacity
        scale: todoWin.cardScale * todoWin.squeeze
        // squeezes toward the edge it is pressed against; pops from the centre otherwise
        transformOrigin: todoWin.squeeze < 0.999 ? (todoWin.hintSide === 0 ? Item.Left : Item.Right) : Item.Center
        hintEdge: todoWin.hintSide
        hintOpacity: todoWin.hintShown
        onCloseRequested: todoWin.closeToIsland()
        onDragStarted: todoWin.dragStart()
        onDragMoved: todoWin.dragMove()
        onDragEnded: todoWin.dragEnd()
    }

    // Resize from the right edge, bottom edge and bottom-right corner
    MouseArea {
        anchors.right: parent.right
        anchors.top: parent.top
        anchors.topMargin: 38
        anchors.bottom: parent.bottom
        anchors.bottomMargin: 14
        width: 5
        cursorShape: Qt.SizeHorCursor
        onPressed: todoWin.startSystemResize(Qt.RightEdge)
    }
    MouseArea {
        anchors.left: parent.left
        anchors.right: parent.right
        anchors.rightMargin: 14
        anchors.bottom: parent.bottom
        height: 5
        cursorShape: Qt.SizeVerCursor
        onPressed: todoWin.startSystemResize(Qt.BottomEdge)
    }
    MouseArea {
        anchors.right: parent.right
        anchors.bottom: parent.bottom
        width: 14
        height: 14
        cursorShape: Qt.SizeFDiagCursor
        onPressed: todoWin.startSystemResize(Qt.RightEdge | Qt.BottomEdge)
    }

    // The tucked state: a slim "To-do" tab on the screen edge
    TodoTabWindow {
        id: tab
        morph: todoWin.morph
        onOpenRequested: todoWin.untuck()
        onSlid: function(faceX, faceY) {
            Backend.dispatch("todo:tuck", { edge: todoWin.tuckEdge, x: faceX, y: faceY })
        }
    }
}
