import QtQuick
import QtQuick.Controls
import QtQuick.Layouts
import "../components"
import "../components/listsync.js" as ListSync

Item {
    id: todoPage
    readonly property var td: Backend.todos || ({})
    readonly property var items: td.items || []
    property string editingKey: ""
    // true inside the popped-out TodoFloatWindow: the island's focus plumbing doesn't apply there
    property bool floating: false
    // false for the copy the hand-off morph carries: it must match the real list from its first
    // frame, not fade its rows in
    property bool animateList: true
    // lets the morph copy open scrolled exactly like the window it replaces (applied right after
    // the rows are first filled in, so there is something to scroll)
    property alias listContentY: listView.contentY
    property real initialListY: 0

    CascadeBeats { id: beats; pageKey: "todo"; count: 3 }

    // The island is a no-activate window, so typing needs it to take focus first. The floating
    // window is an ordinary window and focuses itself; calling this there would pull focus back
    // onto the island.
    function grabKeyboard() {
        if (!floating) {
            Backend.setKeyboardFocusAllowed(true, true)
        }
    }

    // Rows live in a keyed ListModel so a checked / edited / added / removed task animates
    // in place instead of the whole list being rebuilt on every backend update.
    ListModel { id: rows }
    onItemsChanged: ListSync.sync(rows, items, "key")
    Component.onCompleted: {
        ListSync.sync(rows, items, "key")
        if (initialListY > 0) {
            listView.forceLayout()
            listView.contentY = initialListY
        }
    }

    function focusInput() {
        newInput.forceActiveFocus()
    }

    function addFromInput() {
        if (newInput.text.trim().length > 0) {
            Backend.dispatch("todo:add", newInput.text)
            newInput.text = ""
        }
    }

    Connections {
        target: Backend
        function onFocusInputRequested(target) {
            if (target === "todo" && !todoPage.floating) {
                newInput.forceActiveFocus()
            }
        }
    }

    ColumnLayout {
        anchors.fill: parent
        anchors.leftMargin: 18
        anchors.rightMargin: 18
        anchors.topMargin: 12
        anchors.bottomMargin: 4
        spacing: 8

        // Header + Progress + Clear Done
        ColumnLayout {
            Layout.fillWidth: true
            spacing: 6
            opacity: beats.beat(0)
            transform: Translate { y: beats.lift(0) }

            RowLayout {
                Layout.fillWidth: true
                Layout.preferredHeight: 22
                spacing: 8

                Text {
                    text: "TASKS"
                    font.family: Backend.theme.fontFamily || "Segoe UI"
                    font.pixelSize: 10
                    font.weight: Font.Bold
                    font.letterSpacing: 0.8
                    color: Backend.theme.text3 || "#77f5f5f7"
                    Layout.fillWidth: true
                }

                Text {
                    text: todoPage.td.countLabel || ""
                    font.family: Backend.theme.fontFamily || "Segoe UI"
                    font.pixelSize: 11
                    font.weight: Font.DemiBold
                    font.features: { "tnum": 1 }
                    color: (todoPage.td.total || 0) > 0 && (todoPage.td.done || 0) === (todoPage.td.total || 0)
                        ? (Backend.theme.green || "#30d158")
                        : (Backend.theme.text2 || "#aaf5f5f7")
                    Behavior on color { ColorAnimation { duration: Motion.normal } }
                }

                PillButton {
                    visible: (todoPage.td.done || 0) > 0
                    pillHeight: 22
                    fontSize: 10
                    hPad: 9
                    glyph: "trash"
                    text: "Clear done"
                    onClicked: Backend.dispatch("todo:clearDone")
                }

                // Pop the list out into its own always-on-top window
                IconButton {
                    visible: !todoPage.floating
                    size: 22
                    iconSize: 11
                    glyph: "maximize"
                    onClicked: Backend.dispatch("todo:float", true)
                }
            }

            // Completion bar (only meaningful once there is something to complete)
            Rectangle {
                visible: todoPage.items.length > 0
                Layout.fillWidth: true
                height: 3
                radius: 1.5
                color: Backend.theme.hairline || "#16ffffff"

                Rectangle {
                    width: parent.width * Math.max(0, Math.min(1, todoPage.td.progress || 0))
                    height: parent.height
                    radius: parent.radius
                    color: Backend.theme.green || "#30d158"
                    Behavior on width { NumberAnimation { duration: Motion.slow; easing.type: Easing.OutCubic } }
                }
            }
        }

        // Command-Style Input Bar
        Rectangle {
            Layout.fillWidth: true
            Layout.preferredHeight: 38
            radius: 13
            color: newInput.activeFocus ? "#16ffffff" : "#0effffff"
            border.width: 1
            border.color: newInput.activeFocus
                ? (Backend.theme.accentEdge || "#730a84ff")
                : "#1affffff"
            opacity: beats.beat(1)
            transform: Translate { y: beats.lift(1) }

            Behavior on color { ColorAnimation { duration: Motion.fast } }
            Behavior on border.color { ColorAnimation { duration: Motion.fast } }

            RowLayout {
                anchors.fill: parent
                anchors.leftMargin: 12
                anchors.rightMargin: 6
                spacing: 8

                FluentIcon {
                    glyph: "plus"
                    iconSize: 13
                    iconColor: newInput.activeFocus ? (Backend.theme.accent || "#0a84ff") : (Backend.theme.text3 || "#66f5f5f7")
                    rotation: newInput.activeFocus ? 90 : 0
                    Behavior on rotation { NumberAnimation { duration: Motion.normal; easing.type: Motion.pop } }
                }

                TextInput {
                    id: newInput
                    Layout.fillWidth: true
                    font.family: Backend.theme.fontFamily || "Segoe UI"
                    font.pixelSize: 13
                    color: Backend.theme.text || "#f5f5f7"
                    selectionColor: Backend.theme.accent || "#0a84ff"
                    clip: true

                    Text {
                        visible: newInput.text.length === 0
                        text: (todoPage.td.total || 0) >= (todoPage.td.max || 1e9)
                            ? "List is full · clear done tasks to add more"
                            : "Add a task and press Enter…"
                        font: newInput.font
                        color: Backend.theme.text3 || "#66f5f5f7"
                    }

                    onAccepted: todoPage.addFromInput()

                    MouseArea {
                        anchors.fill: parent
                        cursorShape: Qt.IBeamCursor
                        onPressed: function(mouse) {
                            todoPage.grabKeyboard()
                            mouse.accepted = false
                        }
                    }
                }

                PillButton {
                    visible: newInput.text.trim().length > 0
                    pillHeight: 26
                    hPad: 11
                    fontSize: 11
                    text: "Add"
                    primary: true
                    onClicked: todoPage.addFromInput()
                }
            }
        }

        // Task List / Empty State
        Item {
            Layout.fillWidth: true
            Layout.fillHeight: true
            opacity: beats.beat(2)
            transform: Translate { y: beats.lift(2) }

            Column {
                anchors.centerIn: parent
                spacing: 6
                visible: opacity > 0.01
                opacity: todoPage.items.length === 0 ? 1.0 : 0.0
                scale: todoPage.items.length === 0 ? 1.0 : 0.94
                Behavior on opacity { NumberAnimation { duration: Motion.normal; easing.type: Easing.OutCubic } }
                Behavior on scale { NumberAnimation { duration: Motion.normal; easing.type: Motion.pop } }

                Rectangle {
                    anchors.horizontalCenter: parent.horizontalCenter
                    width: 40
                    height: 40
                    radius: 20
                    color: Backend.theme.greenSoft || "#2e30d158"
                    border.width: 1
                    border.color: "#4030d158"
                    FluentIcon {
                        anchors.centerIn: parent
                        glyph: "check"
                        iconSize: 18
                        iconColor: Backend.theme.green || "#30d158"
                    }
                }

                Text {
                    anchors.horizontalCenter: parent.horizontalCenter
                    text: "All caught up"
                    font.family: Backend.theme.fontFamily || "Segoe UI"
                    font.pixelSize: 14
                    font.weight: Font.DemiBold
                    color: Backend.theme.text || "#f5f5f7"
                }

                Text {
                    anchors.horizontalCenter: parent.horizontalCenter
                    text: "Type above and press Enter to add a task"
                    font.family: Backend.theme.fontFamily || "Segoe UI"
                    font.pixelSize: 11
                    color: Backend.theme.text3 || "#66f5f5f7"
                }
            }

            ListView {
                id: listView
                anchors.fill: parent
                clip: true
                spacing: 4
                model: rows
                boundsBehavior: Flickable.StopAtBounds

                add: Transition {
                    enabled: todoPage.animateList && beats.animScale > 0.01
                    ParallelAnimation {
                        NumberAnimation { property: "opacity"; from: 0; to: 1; duration: Motion.normal; easing.type: Easing.OutCubic }
                        NumberAnimation { property: "scale"; from: 0.94; to: 1; duration: Motion.slow; easing.type: Motion.pop }
                    }
                }
                remove: Transition {
                    enabled: todoPage.animateList && beats.animScale > 0.01
                    ParallelAnimation {
                        NumberAnimation { property: "opacity"; to: 0; duration: Motion.normal; easing.type: Easing.InCubic }
                        NumberAnimation { property: "x"; to: 28; duration: Motion.normal; easing.type: Easing.InCubic }
                    }
                }
                displaced: Transition {
                    enabled: todoPage.animateList && beats.animScale > 0.01
                    NumberAnimation { properties: "x,y"; duration: Motion.normal; easing.type: Easing.OutQuint }
                    NumberAnimation { property: "opacity"; to: 1; duration: Motion.fast }
                    NumberAnimation { property: "scale"; to: 1; duration: Motion.fast }
                }

                delegate: Rectangle {
                    id: rowRect
                    readonly property bool isDone: model.done || false
                    readonly property bool editing: todoPage.editingKey === model.key

                    width: listView.width
                    height: 38
                    radius: 11
                    color: rowHover.hovered ? "#16ffffff" : "#08ffffff"
                    border.width: 1
                    border.color: rowHover.hovered ? "#22ffffff" : "#0effffff"

                    Behavior on color { ColorAnimation { duration: Motion.fast } }
                    Behavior on border.color { ColorAnimation { duration: Motion.fast } }

                    HoverHandler { id: rowHover }

                    onIsDoneChanged: {
                        if (isDone && beats.animScale > 0.01) checkPop.restart()
                    }

                    RowLayout {
                        anchors.fill: parent
                        anchors.leftMargin: 10
                        anchors.rightMargin: 6
                        spacing: 10

                        // Check circle: fills and pops when a task is completed
                        Rectangle {
                            id: checkCircle
                            width: 20
                            height: 20
                            radius: 10
                            scale: chkMa.pressed ? 0.85 : 1.0
                            color: rowRect.isDone ? (Backend.theme.green || "#30d158") : (chkMa.containsMouse ? "#18ffffff" : "transparent")
                            border.width: rowRect.isDone ? 0 : 1.6
                            border.color: chkMa.containsMouse ? (Backend.theme.green || "#30d158") : (Backend.theme.text3 || "#66f5f5f7")

                            Behavior on scale { NumberAnimation { duration: Motion.fast; easing.type: Motion.pop } }
                            Behavior on color { ColorAnimation { duration: Motion.fast } }

                            SequentialAnimation {
                                id: checkPop
                                NumberAnimation { target: checkCircle; property: "scale"; to: 1.28; duration: Motion.fast; easing.type: Easing.OutCubic }
                                NumberAnimation { target: checkCircle; property: "scale"; to: 1.0; duration: Motion.slow; easing.type: Motion.pop }
                            }

                            FluentIcon {
                                anchors.centerIn: parent
                                glyph: "check"
                                iconSize: 12
                                strokeWeight: 2.5
                                iconColor: "#000000"
                                opacity: rowRect.isDone ? 1.0 : 0.0
                                scale: rowRect.isDone ? 1.0 : 0.4
                                Behavior on opacity { NumberAnimation { duration: Motion.fast } }
                                Behavior on scale { NumberAnimation { duration: Motion.normal; easing.type: Motion.pop } }
                            }

                            MouseArea {
                                id: chkMa
                                anchors.fill: parent
                                anchors.margins: -4
                                hoverEnabled: true
                                cursorShape: Qt.PointingHandCursor
                                onClicked: Backend.dispatch("todo:toggle", model.idx)
                            }
                        }

                        // Task Text (with a drawn strike-through) or Inline Edit
                        Item {
                            Layout.fillWidth: true
                            Layout.fillHeight: true

                            Text {
                                id: taskTxt
                                anchors.verticalCenter: parent.verticalCenter
                                width: parent.width
                                visible: !rowRect.editing
                                text: model.text || ""
                                font.family: Backend.theme.fontFamily || "Segoe UI"
                                font.pixelSize: 13
                                font.weight: rowRect.isDone ? Font.Normal : Font.Medium
                                color: rowRect.isDone
                                    ? (Backend.theme.text3 || "#66f5f5f7")
                                    : (Backend.theme.text || "#f5f5f7")
                                elide: Text.ElideRight
                                Behavior on color { ColorAnimation { duration: Motion.normal } }

                                MouseArea {
                                    anchors.fill: parent
                                    cursorShape: Qt.IBeamCursor
                                    onClicked: {
                                        todoPage.grabKeyboard()
                                        todoPage.editingKey = model.key
                                        editBox.text = model.text || ""
                                        editBox.forceActiveFocus()
                                        editBox.selectAll()
                                    }
                                }
                            }

                            Rectangle {
                                visible: !rowRect.editing
                                anchors.verticalCenter: taskTxt.verticalCenter
                                anchors.verticalCenterOffset: 1
                                height: 1.5
                                radius: 0.75
                                width: rowRect.isDone ? Math.min(taskTxt.paintedWidth, taskTxt.width) : 0
                                color: Backend.theme.text3 || "#66f5f5f7"
                                Behavior on width { NumberAnimation { duration: Motion.slow; easing.type: Easing.OutCubic } }
                            }

                            TextInput {
                                id: editBox
                                clip: true
                                anchors.verticalCenter: parent.verticalCenter
                                width: parent.width
                                visible: rowRect.editing
                                font.family: Backend.theme.fontFamily || "Segoe UI"
                                font.pixelSize: 13
                                color: Backend.theme.text || "#f5f5f7"
                                selectionColor: Backend.theme.accent || "#0a84ff"
                                onAccepted: {
                                    todoPage.editingKey = ""
                                    Backend.dispatch("todo:edit", { idx: model.idx, text: text })
                                }
                                onActiveFocusChanged: {
                                    if (!activeFocus && rowRect.editing) {
                                        todoPage.editingKey = ""
                                        Backend.dispatch("todo:edit", { idx: model.idx, text: text })
                                    }
                                }
                                Keys.onEscapePressed: {
                                    todoPage.editingKey = ""
                                }
                            }
                        }

                        // Age, or the delete button on hover
                        Item {
                            Layout.preferredWidth: 32
                            Layout.preferredHeight: 28

                            Text {
                                anchors.centerIn: parent
                                opacity: rowHover.hovered ? 0.0 : 1.0
                                text: model.age || ""
                                font.family: Backend.theme.fontFamily || "Segoe UI"
                                font.pixelSize: 10
                                color: Backend.theme.text3 || "#66f5f5f7"
                                Behavior on opacity { NumberAnimation { duration: Motion.fast } }
                            }

                            IconButton {
                                anchors.centerIn: parent
                                visible: opacity > 0.01
                                opacity: rowHover.hovered ? 1.0 : 0.0
                                scale: rowHover.hovered ? 1.0 : 0.7
                                Behavior on opacity { NumberAnimation { duration: Motion.fast } }
                                Behavior on scale { NumberAnimation { duration: Motion.normal; easing.type: Motion.pop } }
                                size: 26
                                glyph: "trash"
                                iconSize: 12
                                hoverBg: Backend.theme.redSoft || "#2eff453a"
                                hoverIconColor: Backend.theme.red || "#ff453a"
                                onClicked: Backend.dispatch("todo:delete", model.idx)
                            }
                        }
                    }
                }
            }
        }
    }
}
