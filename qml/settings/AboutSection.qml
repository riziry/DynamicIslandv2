import QtQuick
import QtQuick.Layouts
import "../components"

// Settings → About. `win` is the Settings window (its settings slice `s`, `setField`, …).
ColumnLayout {
    required property var win
    readonly property string sectionKey: "about"
    readonly property var s: win.s
    readonly property var upd: win.upd
    readonly property bool hasRepo: (s.repo || "").length > 0
    visible: win.showSec("about", "about version update updates new release github source issue bug report")
    Layout.fillWidth: true
    spacing: 14

    SettingsHeader {
        title: "About"
        subtitle: Backend.appName + " for Windows, version " + (s.version || "") + "."
    }

    SettingCard {
        header: "UPDATES"
        SettingRow {
            title: "Version " + (s.version || "")
            desc: {
                var st = upd.state || "idle"
                if (st === "checking") return "Looking for a newer version…"
                if (st === "upToDate") return "You have the latest version."
                if (st === "available") return "Version " + (upd.latestVersion || "") + " is out."
                if (st === "downloading") return "Downloading… " + (upd.progress || 0) + "%"
                if (st === "installing") return "Installing; the island will restart…"
                if (st === "error") return upd.error || "Couldn't check for updates."
                if (!hasRepo) return "This build has no update source, so it never looks for updates."
                return "Updates come from GitHub."
            }
            descError: (upd.state || "") === "error"

            PillButton {
                visible: (upd.state || "idle") === "available" && (upd.hasAsset || false)
                primary: true
                glyph: "download"
                text: "Update to " + (upd.latestVersion || "")
                onClicked: Backend.dispatch("updater:install")
            }
            PillButton {
                visible: hasRepo && ["idle", "upToDate", "error"].indexOf(upd.state || "idle") >= 0
                glyph: "refresh"
                text: (upd.state === "upToDate") ? "Check again" : "Check now"
                onClicked: Backend.dispatch("updater:check")
            }
        }
        SettingRow {
            visible: hasRepo
            title: "Look for updates at start"
            ToggleSwitch {
                checked: s.AutoCheckUpdates !== false
                onToggled: function(v) { win.setField("AutoCheckUpdates", v) }
            }
        }
    }

    SettingCard {
        visible: hasRepo
        header: "LINKS"
        SettingRow {
            title: "Source code"
            desc: "github.com/" + (s.repo || "")
            PillButton {
                glyph: "globe"
                text: "Open"
                onClicked: Backend.dispatch("settings:openUrl", "https://github.com/" + s.repo)
            }
        }
        SettingRow {
            title: "Report a problem"
            desc: "Tell what happened; error.log in the data folder (Advanced) helps."
            PillButton {
                glyph: "globe"
                text: "Open issues"
                onClicked: Backend.dispatch("settings:openUrl", "https://github.com/" + s.repo + "/issues")
            }
        }
    }
}
