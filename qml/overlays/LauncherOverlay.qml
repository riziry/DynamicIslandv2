import QtQuick
import QtQuick.Controls
import QtQuick.Layouts
import "../components"

Item {
    id: launcherView
    readonly property var l: Backend.launcher || ({})
    readonly property var results: l.results || []
    readonly property var frequent: l.frequent || []
    readonly property var allApps: l.allApps || []
    readonly property int selectedIdx: l.selected || 0

    // Keep the field in step when the query is changed from outside (e.g. `--ipc launcher <text>`),
    // but never overwrite what the user is typing with an echo of an earlier keystroke.
    property string lastSentQuery: ""
    readonly property string backendQuery: l.query || ""
    onBackendQueryChanged: {
        if (backendQuery !== lastSentQuery && searchBox.text !== backendQuery) {
            lastSentQuery = backendQuery
            searchBox.text = backendQuery
        }
    }

    Connections {
        target: Backend
        function onFocusInputRequested(target) {
            if (target === "launcher") {
                Backend.setKeyboardFocusAllowed(true, true)
                searchBox.forceActiveFocus()
            }
        }
    }

    onVisibleChanged: {
        if (visible) {
            Backend.setKeyboardFocusAllowed(true, true)
            searchBox.text = Backend.launcher.query || ""
            searchBox.forceActiveFocus()
        }
    }

    ColumnLayout {
        anchors.fill: parent
        anchors.leftMargin: 16
        anchors.rightMargin: 16
        anchors.topMargin: 14
        anchors.bottomMargin: 12
        spacing: 10

        // Search Input Bar
        Rectangle {
            Layout.fillWidth: true
            Layout.preferredHeight: 46
            radius: 14
            color: Backend.theme.raised || "#17171b"
            border.width: searchBox.activeFocus ? 1.2 : 1
            border.color: searchBox.activeFocus
                ? (Backend.theme.accentEdge || "#730a84ff")
                : (Backend.theme.hairline || "#18ffffff")

            RowLayout {
                anchors.fill: parent
                anchors.leftMargin: 14
                anchors.rightMargin: 10
                spacing: 10

                FluentIcon {
                    glyph: "\uE721"
                    iconSize: 16
                    iconColor: Backend.theme.accent || "#0a84ff"
                }

                TextInput {
                    id: searchBox
                    Layout.fillWidth: true
                    font.family: Backend.theme.fontFamily || "Segoe UI"
                    font.pixelSize: 16
                    color: Backend.theme.text || "#f5f5f7"
                    selectionColor: Backend.theme.accent || "#0a84ff"
                    clip: true

                    Text {
                        visible: searchBox.text.length === 0
                        text: "Search apps, 2*(3+4), 5 min timer, a site, ?web search, >command"
                        // a wide font (JetBrains Mono) doesn't fit it all: an ellipsis, not a cut
                        width: searchBox.width
                        elide: Text.ElideRight
                        font.family: Backend.theme.fontFamily || "Segoe UI"
                        font.pixelSize: 14
                        color: Backend.theme.text3 || "#66f5f5f7"
                    }

                    onTextChanged: {
                        if (text !== (Backend.launcher.query || "")) {
                            launcherView.lastSentQuery = text
                            Backend.dispatch("launcher:query", text)
                        }
                    }

                    Keys.onDownPressed: Backend.dispatch("launcher:moveSel", 1)
                    Keys.onUpPressed: Backend.dispatch("launcher:moveSel", -1)
                    Keys.onTabPressed: Backend.dispatch("launcher:moveSel", 1)
                    Keys.onReturnPressed: Backend.dispatch("launcher:exec", launcherView.selectedIdx)
                    Keys.onEnterPressed: Backend.dispatch("launcher:exec", launcherView.selectedIdx)
                    Keys.onEscapePressed: {
                        if (searchBox.text.length > 0) {
                            searchBox.text = ""
                        } else {
                            Backend.dispatch("island:collapse")
                        }
                    }
                }

                Rectangle {
                    visible: searchBox.text.length === 0
                    height: 20
                    width: 34
                    radius: 6
                    color: Backend.theme.surface || "#0b0b0d"
                    border.width: 1
                    border.color: Backend.theme.hairline || "#1affffff"
                    Text {
                        anchors.centerIn: parent
                        text: "Esc"
                        font.family: Backend.theme.fontFamily || "Segoe UI"
                        font.pixelSize: 10
                        color: Backend.theme.text3 || "#66f5f5f7"
                    }
                }

                IconButton {
                    visible: searchBox.text.length > 0
                    size: 26
                    glyph: "\uE711"
                    iconSize: 10
                    onClicked: {
                        searchBox.text = ""
                        searchBox.forceActiveFocus()
                    }
                }
            }
        }

        // Empty-Query App Browse Grid OR Ranked Search Results
        Item {
            Layout.fillWidth: true
            Layout.fillHeight: true

            // Browse Grid (`query === ""`)
            Flickable {
                id: browseScroll
                anchors.fill: parent
                visible: searchBox.text.trim().length === 0
                contentWidth: width
                contentHeight: browseCol.implicitHeight + 8
                clip: true

                Column {
                    id: browseCol
                    width: browseScroll.width
                    spacing: 10

                    Text {
                        visible: launcherView.frequent.length > 0
                        text: "FREQUENTLY USED"
                        font.family: Backend.theme.fontFamily || "Segoe UI"
                        font.pixelSize: 10
                        font.weight: Font.Bold
                        color: Backend.theme.text3 || "#66f5f5f7"
                    }

                    Flow {
                        visible: launcherView.frequent.length > 0
                        width: parent.width
                        spacing: 6

                        Repeater {
                            model: launcherView.frequent
                            delegate: Rectangle {
                                width: 82
                                height: 80
                                radius: 12
                                color: fqMa.containsMouse ? (Backend.theme.hover || "#222228") : "transparent"

                                Column {
                                    anchors.centerIn: parent
                                    spacing: 5

                                    Image {
                                        anchors.horizontalCenter: parent.horizontalCenter
                                        width: 32
                                        height: 32
                                        source: modelData.iconUrl || ""
                                        fillMode: Image.PreserveAspectFit
                                        visible: (modelData.iconUrl || "").length > 0
                                    }

                                    FluentIcon {
                                        anchors.horizontalCenter: parent.horizontalCenter
                                        visible: (modelData.iconUrl || "").length === 0
                                        glyph: "\uE737"
                                        iconSize: 22
                                        iconColor: Backend.theme.accent || "#0a84ff"
                                    }

                                    Text {
                                        width: 74
                                        horizontalAlignment: Text.AlignHCenter
                                        text: modelData.name || ""
                                        font.family: Backend.theme.fontFamily || "Segoe UI"
                                        font.pixelSize: 11
                                        maximumLineCount: 2
                                        wrapMode: Text.Wrap
                                        elide: Text.ElideRight
                                        color: Backend.theme.text || "#f5f5f7"
                                    }
                                }

                                MouseArea {
                                    id: fqMa
                                    anchors.fill: parent
                                    hoverEnabled: true
                                    cursorShape: Qt.PointingHandCursor
                                    onClicked: Backend.dispatch("launcher:openApp", modelData.path)
                                }
                            }
                        }
                    }

                    Text {
                        text: "ALL APPS · " + (launcherView.l.totalApps || 0)
                        font.family: Backend.theme.fontFamily || "Segoe UI"
                        font.pixelSize: 10
                        font.weight: Font.Bold
                        color: Backend.theme.text3 || "#66f5f5f7"
                    }

                    Flow {
                        width: parent.width
                        spacing: 6

                        Repeater {
                            model: launcherView.allApps
                            delegate: Rectangle {
                                width: 82
                                height: 80
                                radius: 12
                                color: allMa.containsMouse ? (Backend.theme.hover || "#222228") : "transparent"

                                Column {
                                    anchors.centerIn: parent
                                    spacing: 5

                                    Image {
                                        anchors.horizontalCenter: parent.horizontalCenter
                                        width: 32
                                        height: 32
                                        source: modelData.iconUrl || ""
                                        fillMode: Image.PreserveAspectFit
                                        visible: (modelData.iconUrl || "").length > 0
                                    }

                                    FluentIcon {
                                        anchors.horizontalCenter: parent.horizontalCenter
                                        visible: (modelData.iconUrl || "").length === 0
                                        glyph: "\uE737"
                                        iconSize: 22
                                        iconColor: Backend.theme.text2 || "#99f5f5f7"
                                    }

                                    Text {
                                        width: 74
                                        horizontalAlignment: Text.AlignHCenter
                                        text: modelData.name || ""
                                        font.family: Backend.theme.fontFamily || "Segoe UI"
                                        font.pixelSize: 11
                                        maximumLineCount: 2
                                        wrapMode: Text.Wrap
                                        elide: Text.ElideRight
                                        color: Backend.theme.text || "#f5f5f7"
                                    }
                                }

                                MouseArea {
                                    id: allMa
                                    anchors.fill: parent
                                    hoverEnabled: true
                                    cursorShape: Qt.PointingHandCursor
                                    onClicked: Backend.dispatch("launcher:openApp", modelData.path)
                                }
                            }
                        }
                    }
                }
            }

            // Ranked Search Results (`query !== ""`)
            ListView {
                id: resList
                anchors.fill: parent
                visible: searchBox.text.trim().length > 0
                clip: true
                spacing: 2
                // Count model + lookup: moving the selection (keys or hover) re-pushes the launcher state,
                // and an array model would rebuild every row each time. With stable rows the shared
                // highlight below can glide from one result to the next.
                model: launcherView.results.length
                currentIndex: launcherView.selectedIdx
                highlightFollowsCurrentItem: true
                highlightMoveDuration: 150
                highlightMoveVelocity: -1
                highlightResizeDuration: 150
                highlightResizeVelocity: -1

                highlight: Rectangle {
                    radius: 12
                    color: "#18ffffff"
                    border.width: 1
                    border.color: "#22ffffff"

                    Rectangle {
                        x: 0
                        anchors.verticalCenter: parent.verticalCenter
                        width: 3
                        height: 18
                        radius: 1.5
                        color: Backend.theme.accent || "#0a84ff"
                    }
                }

                delegate: Item {
                    id: resRow
                    readonly property var r: launcherView.results[index] || ({})
                    width: resList.width
                    height: resRow.r.kind === "calc" ? 54 : 46
                    readonly property bool isSel: index === launcherView.selectedIdx

                    RowLayout {
                        anchors.fill: parent
                        anchors.leftMargin: 12
                        anchors.rightMargin: 10
                        spacing: 10

                        Item {
                            Layout.preferredWidth: 28
                            Layout.preferredHeight: 28

                            Image {
                                anchors.fill: parent
                                source: resRow.r.iconUrl || ""
                                fillMode: Image.PreserveAspectFit
                                visible: (resRow.r.iconUrl || "").length > 0
                            }

                            FluentIcon {
                                anchors.centerIn: parent
                                visible: (resRow.r.iconUrl || "").length === 0
                                glyph: resRow.r.glyph || "\uE737"
                                iconSize: 16
                                iconColor: resRow.r.kind === "calc"
                                    ? (Backend.theme.accent || "#0a84ff")
                                    : (Backend.theme.text2 || "#99f5f5f7")
                            }
                        }

                        ColumnLayout {
                            Layout.fillWidth: true
                            spacing: 1

                            Text {
                                text: resRow.r.title || ""
                                font.family: Backend.theme.fontFamily || "Segoe UI"
                                font.pixelSize: resRow.r.kind === "calc" ? 16 : 13
                                font.weight: Font.DemiBold
                                color: Backend.theme.text || "#f5f5f7"
                                elide: Text.ElideRight
                                Layout.fillWidth: true
                            }

                            Text {
                                text: resRow.r.sub || ""
                                font.family: Backend.theme.fontFamily || "Segoe UI"
                                font.pixelSize: 11
                                color: Backend.theme.text2 || "#99f5f5f7"
                                elide: Text.ElideRight
                                Layout.fillWidth: true
                            }
                        }

                        Row {
                            visible: isSel
                            spacing: 6

                            Text {
                                text: resRow.r.actionLabel || "Open"
                                font.family: Backend.theme.fontFamily || "Segoe UI"
                                font.pixelSize: 11
                                font.weight: Font.Medium
                                color: Backend.theme.text2 || "#aaf5f5f7"
                                anchors.verticalCenter: parent.verticalCenter
                            }

                            Rectangle {
                                height: 20
                                width: 40
                                radius: 6
                                color: "#1cffffff"
                                border.width: 1
                                border.color: "#26ffffff"
                                anchors.verticalCenter: parent.verticalCenter

                                Text {
                                    anchors.centerIn: parent
                                    text: "Enter"
                                    font.family: Backend.theme.fontFamily || "Segoe UI"
                                    font.pixelSize: 10
                                    font.weight: Font.DemiBold
                                    color: Backend.theme.text || "#f5f5f7"
                                }
                            }
                        }
                    }

                    MouseArea {
                        anchors.fill: parent
                        hoverEnabled: true
                        cursorShape: Qt.PointingHandCursor
                        onEntered: Backend.dispatch("launcher:setSel", index)
                        onClicked: Backend.dispatch("launcher:exec", index)
                    }
                }
            }
        }
    }
}
