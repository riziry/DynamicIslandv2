import QtQuick
import QtQuick.Layouts
import "../components"

Item {
    id: sysPage
    readonly property var st: Backend.stats || ({})
    readonly property var history: st.history || []

    onHistoryChanged: chartCanvas.requestPaint()

    CascadeBeats { id: beats; pageKey: "system"; count: 3 }

    // Card values by index. The Repeater below uses a fixed count (not an inline array of live
    // values), so its delegates survive each stats update and the rings / numbers can animate.
    function card(i) {
        if (i === 0) return {
            title: "CPU",
            frac: st.cpu || 0,
            pct: st.cpuPct !== undefined ? st.cpuPct : 0,
            col: st.cpuColor || (Backend.theme.accent || "#0a84ff"),
            sub: st.cpuSub || "Normal"
        }
        if (i === 1) return {
            title: "Memory",
            frac: st.mem || 0,
            pct: st.memPct !== undefined ? st.memPct : 0,
            col: st.memColor || (Backend.theme.accent || "#0a84ff"),
            sub: st.memSub || "0 / 0 GB"
        }
        return {
            title: "Disk",
            frac: st.disk || 0,
            pct: st.diskPct !== undefined ? st.diskPct : 0,
            col: st.diskColor || (Backend.theme.accent || "#0a84ff"),
            sub: st.diskSub || "0 GB free"
        }
    }

    ColumnLayout {
        anchors.fill: parent
        anchors.leftMargin: 18
        anchors.rightMargin: 18
        anchors.topMargin: 12
        anchors.bottomMargin: 4
        spacing: 8

        // 3 Bento Telemetry Cards (CPU, Memory, Disk)
        RowLayout {
            Layout.fillWidth: true
            spacing: 8
            opacity: beats.beat(0)
            transform: Translate { y: beats.lift(0) }

            Repeater {
                model: 3

                delegate: Rectangle {
                    id: statCard
                    readonly property var d: sysPage.card(index)
                    property real shownPct: d.pct
                    Behavior on shownPct { NumberAnimation { duration: Motion.emphasis; easing.type: Easing.OutCubic } }

                    Layout.fillWidth: true
                    Layout.preferredHeight: 112
                    radius: 15
                    color: cardHover.hovered ? "#12ffffff" : "#0cffffff"
                    border.width: 1
                    border.color: cardHover.hovered ? "#22ffffff" : "#15ffffff"
                    Behavior on color { ColorAnimation { duration: Motion.fast } }
                    Behavior on border.color { ColorAnimation { duration: Motion.fast } }

                    HoverHandler { id: cardHover }

                    ColumnLayout {
                        anchors.centerIn: parent
                        spacing: 3

                        Item {
                            Layout.alignment: Qt.AlignHCenter
                            width: 60
                            height: 60

                            ProgressRing {
                                anchors.fill: parent
                                strokeWidth: 5.5
                                progress: statCard.d.frac
                                ringColor: statCard.d.col
                            }

                            Text {
                                anchors.centerIn: parent
                                text: Math.round(statCard.shownPct) + "%"
                                font.family: Backend.theme.fontFamily || "Segoe UI"
                                font.pixelSize: 14
                                font.weight: Font.DemiBold
                                font.features: { "tnum": 1 }
                                color: statCard.d.pct >= 70 ? statCard.d.col : (Backend.theme.text || "#f5f5f7")
                                Behavior on color { ColorAnimation { duration: Motion.normal } }
                            }
                        }

                        Text {
                            Layout.alignment: Qt.AlignHCenter
                            text: statCard.d.title
                            font.family: Backend.theme.fontFamily || "Segoe UI"
                            font.pixelSize: 11
                            font.weight: Font.DemiBold
                            color: Backend.theme.text || "#f5f5f7"
                        }

                        Text {
                            Layout.alignment: Qt.AlignHCenter
                            text: statCard.d.sub
                            font.family: Backend.theme.fontFamily || "Segoe UI"
                            font.pixelSize: 10
                            font.features: { "tnum": 1 }
                            color: Backend.theme.text2 || "#99f5f5f7"
                        }
                    }
                }
            }
        }

        // Smooth Quadratic-Spline CPU Sparkline Card
        Rectangle {
            Layout.fillWidth: true
            Layout.preferredHeight: 68
            radius: 14
            opacity: beats.beat(1)
            transform: Translate { y: beats.lift(1) }
            color: "#0cffffff"
            border.width: 1
            border.color: "#15ffffff"
            clip: true

            RowLayout {
                anchors.top: parent.top
                anchors.left: parent.left
                anchors.right: parent.right
                anchors.leftMargin: 12
                anchors.rightMargin: 12
                anchors.topMargin: 6
                z: 2

                Text {
                    text: "CPU LOAD · 60S"
                    font.family: Backend.theme.fontFamily || "Segoe UI"
                    font.pixelSize: 9
                    font.weight: Font.Bold
                    font.letterSpacing: 0.6
                    color: Backend.theme.text3 || "#77f5f5f7"
                    Layout.fillWidth: true
                }
                Text {
                    text: (sysPage.st.cpuPct !== undefined ? sysPage.st.cpuPct : 0) + "%"
                    font.family: Backend.theme.fontFamily || "Segoe UI"
                    font.pixelSize: 11
                    font.weight: Font.DemiBold
                    font.features: { "tnum": 1 }
                    color: sysPage.st.cpuColor || (Backend.theme.accent || "#0a84ff")
                }
            }

            Canvas {
                id: chartCanvas
                anchors.fill: parent
                anchors.topMargin: 22
                anchors.leftMargin: 2
                anchors.rightMargin: 2
                anchors.bottomMargin: 2

                onPaint: {
                    var ctx = getContext("2d")
                    ctx.reset()
                    var w = width
                    var h = height
                    if (w <= 4 || h <= 4) return

                    ctx.strokeStyle = "#12ffffff"
                    ctx.lineWidth = 1
                    ctx.setLineDash([3, 3])
                    ctx.beginPath()
                    ctx.moveTo(0, h * 0.5)
                    ctx.lineTo(w, h * 0.5)
                    ctx.stroke()
                    ctx.setLineDash([])

                    var pts = sysPage.history
                    if (!pts || pts.length < 2) return

                    var col = (sysPage.st.cpuColor || Backend.theme.accent || "#0a84ff").toString()
                    // keep the newest point (and its dot) clear of the right edge
                    var step = (w - 7) / 39.0
                    var startIdx = 40 - pts.length

                    var coords = []
                    for (var i = 0; i < pts.length; ++i) {
                        coords.push({
                            x: (startIdx + i) * step,
                            y: h - Math.max(0.03, Math.min(0.96, pts[i])) * (h - 5) - 2
                        })
                    }

                    // Smooth midpoint quadratic spline
                    ctx.beginPath()
                    ctx.moveTo(coords[0].x, coords[0].y)
                    for (var j = 0; j < coords.length - 1; ++j) {
                        var midX = (coords[j].x + coords[j + 1].x) * 0.5
                        var midY = (coords[j].y + coords[j + 1].y) * 0.5
                        ctx.quadraticCurveTo(coords[j].x, coords[j].y, midX, midY)
                    }
                    var last = coords[coords.length - 1]
                    ctx.lineTo(last.x, last.y)

                    ctx.strokeStyle = col
                    ctx.lineJoin = "round"
                    ctx.lineCap = "round"
                    ctx.lineWidth = 2.0
                    ctx.stroke()

                    ctx.lineTo(last.x, h)
                    ctx.lineTo(coords[0].x, h)
                    ctx.closePath()

                    var grad = ctx.createLinearGradient(0, 0, 0, h)
                    var qc = Qt.color(col)
                    grad.addColorStop(0.0, Qt.rgba(qc.r, qc.g, qc.b, 0.36))
                    grad.addColorStop(1.0, Qt.rgba(qc.r, qc.g, qc.b, 0.01))
                    ctx.fillStyle = grad
                    ctx.fill()

                    // live head: soft halo + solid dot on the newest sample
                    ctx.beginPath()
                    ctx.arc(last.x, last.y, 5.5, 0, Math.PI * 2)
                    ctx.fillStyle = Qt.rgba(qc.r, qc.g, qc.b, 0.22)
                    ctx.fill()
                    ctx.beginPath()
                    ctx.arc(last.x, last.y, 2.6, 0, Math.PI * 2)
                    ctx.fillStyle = col
                    ctx.fill()
                }
            }
        }

        // Bottom Telemetry Pills
        Row {
            spacing: 6
            Layout.fillWidth: true
            opacity: beats.beat(2)
            transform: Translate { y: beats.lift(2) }

            Repeater {
                model: [
                    { glyph: "clock", text: sysPage.st.uptime || "Up 0h 0m" },
                    { glyph: "activity", text: sysPage.st.processes || "0 processes" },
                    { glyph: "database", text: sysPage.st.virtualMem || "Virtual 0 / 0 GB" }
                ]

                delegate: Rectangle {
                    height: 22
                    width: chipRow.implicitWidth + 16
                    radius: 11
                    color: "#0effffff"
                    border.width: 1
                    border.color: "#15ffffff"

                    Row {
                        id: chipRow
                        anchors.centerIn: parent
                        spacing: 5

                        FluentIcon {
                            glyph: modelData.glyph
                            iconSize: 10
                            iconColor: Backend.theme.text2 || "#99f5f5f7"
                            anchors.verticalCenter: parent.verticalCenter
                        }

                        Text {
                            text: modelData.text
                            font.family: Backend.theme.fontFamily || "Segoe UI"
                            font.pixelSize: 10
                            color: Backend.theme.text2 || "#99f5f5f7"
                            anchors.verticalCenter: parent.verticalCenter
                        }
                    }
                }
            }
        }
    }
}
