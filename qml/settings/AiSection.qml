import QtQuick
import QtQuick.Controls
import QtQuick.Layouts
import "../components"

// Settings → AI chat. `win` is the Settings window (its settings slice `s`, `setField`, …).
ColumnLayout {
    id: sec
    required property var win
    readonly property string sectionKey: "ai"
    readonly property var s: win.s
    readonly property var ai: Backend.ai || ({})
    readonly property string provider: s.AiProvider || "claude"
    readonly property string method: s.AiMethod || "auto"
    readonly property var providers: ["claude", "gemini", "gpt"]
    visible: win.showSec("ai", "ai chat assistant claude gemini gpt openai provider sign in login browser cli api key effort thinking instructions system prompt")
    Layout.fillWidth: true
    spacing: 14

    // "Signed in with the claude app", "The agy app isn't installed", …
    function statusText(st) {
        var app = (st.cliName || "its") + " app"
        var main = st.signedIn ? "Signed in with the " + app
            : st.cli ? "The " + app + " is installed but not signed in"
            : "The " + app + " isn't installed"
        return main + (st.key ? " · API key saved" : "")
    }

    SettingsHeader {
        title: "AI chat"
        subtitle: "Chat with Claude, Gemini or GPT on the island. Sign in with your browser, or paste an API key."
    }

    SettingCard {
        header: "CHAT WITH"
        SettingRow {
            title: "AI"
            desc: "The one the AI page talks to."
            SegmentedControl {
                model: ["Claude", "Gemini", "GPT"]
                segWidth: 76
                currentIndex: Math.max(0, sec.providers.indexOf(sec.provider))
                onSelected: function(i) { Backend.dispatch("ai:setProvider", sec.providers[i]) }
            }
        }
        SettingRow {
            title: "Connect with"
            desc: ({
                "auto": "Your sign-in when there is one, otherwise your API key.",
                "cli": "The AI's own app, signed in with your browser. No key needed.",
                "key": "An API key you paste below."
            })[sec.method] || ""
            SegmentedControl {
                model: ["Automatic", "Sign-in", "API key"]
                segWidth: 82
                currentIndex: Math.max(0, ["auto", "cli", "key"].indexOf(sec.method))
                onSelected: function(i) { Backend.dispatch("ai:setMethod", ["auto", "cli", "key"][i]) }
            }
        }
        SettingRow {
            visible: sec.provider === "claude"
            title: "Thinking"
            desc: "How hard Claude thinks before it answers; higher is slower. Only with an API key."
            SegmentedControl {
                model: ["Low", "Medium", "High"]
                segWidth: 70
                currentIndex: Math.max(0, ["low", "medium", "high"].indexOf(s.Effort || "low"))
                onSelected: function(i) { win.setField("Effort", ["low", "medium", "high"][i]) }
            }
        }
    }

    Repeater {
        model: sec.providers
        delegate: SettingCard {
            readonly property var st: (sec.ai.statuses && sec.ai.statuses[modelData]) || ({})
            readonly property bool inUse: sec.provider === modelData
            header: (st.label || modelData).toUpperCase() + (inUse ? "  ·  IN USE" : "")

            SettingRow {
                title: "Sign-in"
                desc: sec.statusText(st)
                PillButton {
                    glyph: "user"
                    primary: !(st.signedIn || false) && inUse && sec.method !== "key"
                    text: !(st.cli || false) ? "Install & sign in" : ((st.signedIn || false) ? "Sign in again" : "Sign in")
                    onClicked: Backend.dispatch("ai:signIn", modelData)
                }
                PillButton {
                    visible: st.cli || false
                    glyph: "download"
                    text: "Update"
                    onClicked: Backend.dispatch("ai:updateCli", modelData)
                }
            }
            SettingRow {
                title: "API key"
                desc: "Get one at " + (st.keyHint || "the provider's site") + ". Stored encrypted on this PC."
                SettingInput {
                    width: 200; mono: true; password: true; clearOnCommit: true
                    placeholder: (st.hasSavedKey || false) ? "•••••••• saved" : "Paste a key…"
                    onCommitted: function(t) { Backend.dispatch("ai:setApiKey", { provider: modelData, key: t.trim() }) }
                }
            }
        }
    }

    SettingCard {
        SettingRow {
            title: "Check again"
            desc: {
                if (sec.ai.statusChecking) return "Looking at the apps and keys…"
                if (!(sec.ai.statusCheckedAt || "")) return "After you sign in or install an app outside the island."
                return "Last checked at " + sec.ai.statusCheckedAt + "."
            }
            PillButton {
                readonly property bool busy: sec.ai.statusChecking || false
                glyph: "refresh"
                text: busy ? "Checking…" : "Check now"
                enabled: !busy
                onClicked: Backend.dispatch("ai:checkStatus")
            }
        }
    }

    SettingCard {
        header: "INSTRUCTIONS"
        Text {
            Layout.fillWidth: true
            Layout.leftMargin: 12
            Layout.rightMargin: 12
            Layout.topMargin: 4
            wrapMode: Text.WordWrap
            text: "What the AI is told before every chat: its tone, language, how long its answers are."
            font.family: Backend.theme.fontFamily || "Segoe UI"
            font.pixelSize: 12
            color: Backend.theme.text2 || "#99f5f5f7"
        }
        Rectangle {
            Layout.fillWidth: true; Layout.margins: 8; Layout.preferredHeight: 150; radius: 8
            color: Backend.theme.surface || "#0b0b0d"
            border.width: 1
            border.color: sysPromptBox.activeFocus ? (Backend.theme.accentEdge || "#730a84ff") : (Backend.theme.hairline || "#20ffffff")
            ScrollView {
                anchors.fill: parent
                contentWidth: availableWidth
                clip: true
                ScrollBar.horizontal.policy: ScrollBar.AlwaysOff
                TextArea {
                    id: sysPromptBox
                    padding: 10
                    wrapMode: TextEdit.Wrap
                    font.family: Backend.theme.fontFamily || "Segoe UI"; font.pixelSize: 12
                    color: Backend.theme.text || "#f5f5f7"
                    selectionColor: Backend.theme.accent || "#0a84ff"
                    background: null
                    // Typing breaks a plain `text:` binding, after which "Reset" changed the setting
                    // but not the box (and the next focus-out wrote the old text back). So the box is
                    // filled by hand from the setting whenever it isn't being edited, and saves itself
                    // while typing (debounced): editingFinished alone never fired if Settings was
                    // closed with the cursor still in the box.
                    readonly property string saved: s.SystemPrompt || ""
                    Component.onCompleted: text = saved
                    onSavedChanged: if (!activeFocus && text !== saved) text = saved
                    onTextChanged: if (activeFocus) sysPromptSave.restart()
                    onEditingFinished: sysPromptBox.flush()
                    Component.onDestruction: sysPromptBox.flush()

                    function flush() {
                        sysPromptSave.stop()
                        // straight to the backend: this also runs while the window is torn down
                        if (text !== saved) Backend.dispatch("settings:set", { key: "SystemPrompt", value: text })
                    }

                    Timer {
                        id: sysPromptSave
                        interval: 700
                        onTriggered: sysPromptBox.flush()
                    }
                }
            }
        }
        SettingRow {
            available: (s.SystemPrompt || "") !== (s.defaultPrompt || "")
            title: "Back to the default"
            PillButton {
                glyph: "refresh"; text: "Reset instructions"
                onClicked: {
                    var def = s.defaultPrompt || ""
                    sysPromptSave.stop()
                    sysPromptBox.text = def
                    win.setField("SystemPrompt", def)
                }
            }
        }
    }
}
