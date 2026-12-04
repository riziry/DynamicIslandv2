import QtQuick
import QtQuick.Layouts

Column {
    id: mdRoot
    property var blocks: []
    spacing: 8

    Repeater {
        model: mdRoot.blocks || []
        delegate: Loader {
            id: blockLoader
            width: mdRoot.width
            property var blk: modelData

            sourceComponent: {
                var k = (modelData && modelData.kind) ? modelData.kind : "p"
                if (k === "h") return headingComp
                if (k === "code") return codeComp
                if (k === "rule") return ruleComp
                if (k === "quote") return quoteComp
                if (k === "list") return listComp
                if (k === "table") return tableComp
                return paraComp
            }
        }
    }

    Component {
        id: paraComp
        Text {
            width: parent ? parent.width : 300
            text: blk.html || ""
            textFormat: Text.RichText
            wrapMode: Text.WordWrap
            font.family: Backend.theme.fontFamily || "Segoe UI"
            font.pixelSize: 13
            lineHeight: 1.35
            color: Backend.theme.text || "#f5f5f7"
            onLinkActivated: function(link) { Backend.dispatch("ai:openUrl", link) }
        }
    }

    Component {
        id: headingComp
        Text {
            width: parent ? parent.width : 300
            text: blk.html || ""
            textFormat: Text.RichText
            wrapMode: Text.WordWrap
            font.family: Backend.theme.fontFamily || "Segoe UI"
            font.pixelSize: blk.level === 1 ? 17 : (blk.level === 2 ? 15 : (blk.level === 3 ? 14 : 13))
            font.weight: blk.level <= 2 ? Font.Bold : Font.DemiBold
            color: Backend.theme.text || "#f5f5f7"
            topPadding: 3
            onLinkActivated: function(link) { Backend.dispatch("ai:openUrl", link) }
        }
    }

    Component {
        id: ruleComp
        Rectangle {
            width: parent ? parent.width : 300
            height: 1
            color: Backend.theme.hairline || "#1affffff"
        }
    }

    Component {
        id: codeComp
        Rectangle {
            id: codeCard
            width: parent ? parent.width : 300
            height: codeCol.implicitHeight + 12
            radius: 10
            color: Backend.theme.surface || "#0b0b0d"
            border.width: 1
            border.color: Backend.theme.hairline || "#1affffff"
            property bool copied: false

            Timer {
                id: copiedTimer
                interval: 1400
                onTriggered: codeCard.copied = false
            }

            Column {
                id: codeCol
                width: parent.width - 20
                x: 10
                y: 6
                spacing: 6

                Item {
                    width: parent.width
                    height: 20

                    Text {
                        anchors.left: parent.left
                        anchors.verticalCenter: parent.verticalCenter
                        text: blk.lang || "code"
                        font.family: Backend.theme.monoFontFamily || "Consolas"
                        font.pixelSize: 11
                        color: Backend.theme.text3 || "#66f5f5f7"
                    }

                    Rectangle {
                        anchors.right: parent.right
                        anchors.verticalCenter: parent.verticalCenter
                        height: 20
                        width: cpRow.implicitWidth + 14
                        radius: 10
                        color: codeCard.copied
                            ? (Backend.theme.greenSoft || "#2e30d158")
                            : (cpMa.containsMouse ? (Backend.theme.hover || "#222228") : (Backend.theme.raised || "#17171b"))

                        Row {
                            id: cpRow
                            anchors.centerIn: parent
                            spacing: 4

                            FluentIcon {
                                glyph: codeCard.copied ? "check" : "copy"
                                iconSize: 10
                                iconColor: codeCard.copied
                                    ? (Backend.theme.green || "#30d158")
                                    : (Backend.theme.text2 || "#99f5f5f7")
                                anchors.verticalCenter: parent.verticalCenter
                            }

                            Text {
                                id: cpLbl
                                anchors.verticalCenter: parent.verticalCenter
                                text: codeCard.copied ? "Copied" : "Copy"
                                font.family: Backend.theme.fontFamily || "Segoe UI"
                                font.pixelSize: 10
                                font.weight: Font.DemiBold
                                color: codeCard.copied
                                    ? (Backend.theme.green || "#30d158")
                                    : (Backend.theme.text2 || "#99f5f5f7")
                            }
                        }

                        MouseArea {
                            id: cpMa
                            anchors.fill: parent
                            hoverEnabled: true
                            cursorShape: Qt.PointingHandCursor
                            onClicked: {
                                Backend.copyText(blk.code || "")
                                codeCard.copied = true
                                copiedTimer.restart()
                            }
                        }
                    }
                }

                Text {
                    width: parent.width
                    text: blk.code || ""
                    font.family: Backend.theme.monoFontFamily || "Consolas"
                    font.pixelSize: 12
                    lineHeight: 1.35
                    wrapMode: Text.WrapAnywhere
                    color: Backend.theme.text || "#f5f5f7"
                }
            }
        }
    }

    Component {
        id: quoteComp
        Row {
            width: parent ? parent.width : 300
            spacing: 10

            Rectangle {
                width: 3
                height: quoteInner.implicitHeight
                radius: 1.5
                color: Backend.theme.accent || "#0a84ff"
            }

            Column {
                id: quoteInner
                width: parent.width - 13
                spacing: 4

                Repeater {
                    model: blk.blocks || []
                    delegate: Text {
                        width: quoteInner.width
                        text: modelData.html || modelData.code || ""
                        textFormat: modelData.html ? Text.RichText : Text.PlainText
                        wrapMode: Text.WordWrap
                        font.family: Backend.theme.fontFamily || "Segoe UI"
                        font.pixelSize: 13
                        color: Backend.theme.text2 || "#99f5f5f7"
                        onLinkActivated: function(link) { Backend.dispatch("ai:openUrl", link) }
                    }
                }
            }
        }
    }

    Component {
        id: listComp
        Row {
            width: parent ? parent.width : 300
            leftPadding: (blk.level || 0) * 16
            spacing: 8

            FluentIcon {
                visible: (blk.task !== undefined && blk.task >= 0)
                glyph: blk.task === 1 ? "\uE73A" : "\uE739"
                iconSize: 12
                iconColor: blk.task === 1
                    ? (Backend.theme.green || "#30d158")
                    : (Backend.theme.text2 || "#99f5f5f7")
                y: 3
            }

            Text {
                visible: (blk.task === undefined || blk.task < 0)
                text: blk.marker || "•"
                font.family: Backend.theme.fontFamily || "Segoe UI"
                font.pixelSize: 13
                font.weight: Font.DemiBold
                color: Backend.theme.accent || "#0a84ff"
            }

            Text {
                width: parent.width - parent.leftPadding - 24
                text: blk.html || ""
                textFormat: Text.RichText
                wrapMode: Text.WordWrap
                font.family: Backend.theme.fontFamily || "Segoe UI"
                font.pixelSize: 13
                lineHeight: 1.32
                color: Backend.theme.text || "#f5f5f7"
                onLinkActivated: function(link) { Backend.dispatch("ai:openUrl", link) }
            }
        }
    }

    Component {
        id: tableComp
        Rectangle {
            id: tblFrame
            width: parent ? parent.width : 300
            height: tblCol.implicitHeight + 2
            radius: 10
            color: Backend.theme.surface || "#0b0b0d"
            border.width: 1
            border.color: Backend.theme.hairline || "#1affffff"
            clip: true

            readonly property var headers: blk.headers || []
            readonly property var rows: blk.rows || []
            readonly property int colCount: Math.max(1, headers.length)

            Column {
                id: tblCol
                width: parent.width - 2
                x: 1
                y: 1

                // Header Row
                Rectangle {
                    width: parent.width
                    height: hdrRow.implicitHeight + 12
                    color: Backend.theme.raised || "#17171b"

                    Row {
                        id: hdrRow
                        width: parent.width
                        y: 6
                        Repeater {
                            model: tblFrame.headers
                            delegate: Text {
                                width: tblFrame.width / tblFrame.colCount
                                leftPadding: 8
                                rightPadding: 8
                                text: modelData || ""
                                textFormat: Text.RichText
                                wrapMode: Text.WordWrap
                                font.family: Backend.theme.fontFamily || "Segoe UI"
                                font.pixelSize: 12
                                font.weight: Font.DemiBold
                                color: Backend.theme.text || "#f5f5f7"
                            }
                        }
                    }
                }

                // Data Rows
                Repeater {
                    model: tblFrame.rows
                    delegate: Column {
                        width: tblCol.width
                        property var rowCells: modelData || []

                        Rectangle {
                            width: parent.width
                            height: 1
                            color: Backend.theme.hairline || "#14ffffff"
                        }

                        Row {
                            width: parent.width
                            topPadding: 5
                            bottomPadding: 5
                            Repeater {
                                model: rowCells
                                delegate: Text {
                                    width: tblFrame.width / tblFrame.colCount
                                    leftPadding: 8
                                    rightPadding: 8
                                    text: modelData || ""
                                    textFormat: Text.RichText
                                    wrapMode: Text.WordWrap
                                    font.family: Backend.theme.fontFamily || "Segoe UI"
                                    font.pixelSize: 12
                                    color: Backend.theme.text2 || "#ccf5f5f7"
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}
