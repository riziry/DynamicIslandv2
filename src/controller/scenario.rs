//! A scripted run of the controller for before / after checks of refactors: it drives QML actions,
//! `--ipc` commands and service events through a real controller and writes everything it would
//! have sent to QML (every slice and signal, in order) to `<FLUX_SIM_OUT>/trace.txt`.
//!
//! `FLUX_SIM_APPDATA=<scratch copy of %APPDATA%> FLUX_SIM_OUT=<folder>
//!  cargo test scenario_trace -- --ignored`
//!
//! Run it on the code before and after a change (each time on a fresh copy of the data folder) and
//! diff the two traces: a refactor that keeps behaviour leaves them identical. Values that follow
//! the wall clock (clock text, "Ends at", ages) are blanked and numbers rounded, so two runs of
//! the same code match.

use super::*;
use crate::app_info::data_dir;
use crate::services::media::MediaSnapshot;
use serde_json::{json, Value};
use std::fs;
use crate::services::privacy::PrivacyState;

/// Blanks what follows the wall clock and rounds numbers (sub-millisecond timing noise).
fn normalize(v: &mut Value) {
    const CLOCKY: &[&str] = &[
        "pillClock", "bubbleHour", "bubbleMinute", "bubbleWeekday", "bubbleDay", "clock", "ampm",
        "date", "greeting", "setupEnds", "runEnds", "focusSetupEnds", "endsClock",
        "statusCheckedAt", "ago", "age", "subtitle", "dataDir",
    ];
    match v {
        Value::Object(o) => {
            for (k, x) in o.iter_mut() {
                if CLOCKY.contains(&k.as_str()) && x.is_string() {
                    // the welcome / toast subtitles carry the date; keep the rest of the text
                    if k == "subtitle" {
                        if let Some(s) = x.as_str() {
                            if s.contains("day, ") {
                                *x = json!("<date>");
                            }
                        }
                    } else {
                        *x = json!("<clock>");
                    }
                } else if k == "key" && x.as_str().is_some_and(|s| s.starts_with('t') && s[1..].starts_with(|c: char| c.is_ascii_digit())) {
                    // to-do keys carry the time the item was made
                    *x = json!("<todo>");
                } else {
                    normalize(x);
                }
            }
        }
        Value::Array(a) => a.iter_mut().for_each(normalize),
        Value::Number(n) => {
            if let Some(f) = n.as_f64() {
                if n.is_f64() {
                    *v = json!((f * 100.0).round() / 100.0);
                }
            }
        }
        _ => {}
    }
}

fn step(ctrl: &mut AppController, label: &str) {
    crate::qt::TRACE.with(|t| t.borrow_mut().push(format!("== {}", label)));
    ctrl.drain_events();
}

fn act(ctrl: &mut AppController, action: &str, payload: Value) {
    step(ctrl, &format!("action {} {}", action, payload));
    ctrl.dispatch_qml_action(action, payload);
}

fn ipc(ctrl: &mut AppController, cmd: &str) {
    step(ctrl, &format!("ipc {}", cmd));
    let parts: Vec<String> = cmd.split(' ').map(String::from).collect();
    ctrl.handle_ipc(&parts);
}

fn event(ctrl: &mut AppController, label: &str, ev: AppEvent) {
    step(ctrl, &format!("event {}", label));
    ctrl.sink.send(ev);
    ctrl.drain_events();
}

/// Generation counters of the lyrics / weather lookups (a loaded result names the lookup it answers).
fn lyrics_gen(c: &AppController) -> u32 {
    c.lyrics.gen()
}
fn weather_gen(c: &AppController) -> u32 {
    c.weather.gen()
}

fn song(title: &str, playing: bool, pos: f64) -> MediaSnapshot {
    MediaSnapshot {
        has_session: true,
        session_count: 1,
        has_media: true,
        playing,
        title: title.into(),
        artist: "Hindia".into(),
        source_name: "Firefox".into(),
        duration_secs: 200.0,
        position_secs: pos,
        timeline_at: Instant::now(),
        ..MediaSnapshot::default()
    }
}

#[test]
#[ignore]
fn scenario_trace() {
    let appdata = std::env::var("FLUX_SIM_APPDATA").expect("FLUX_SIM_APPDATA");
    let out = std::path::PathBuf::from(std::env::var("FLUX_SIM_OUT").expect("FLUX_SIM_OUT"));
    std::env::set_var("APPDATA", &appdata);
    assert!(data_dir().starts_with(&appdata), "data_dir was read before APPDATA was set");
    crate::qt::TRACE.with(|t| t.borrow_mut().clear());

    let store = Store::load();
    let mut c = AppController::new(store, true);
    step(&mut c, "start");
    c.push_all_slices();

    // settings that make the run independent of the user's own choices
    for (k, v) in [
        ("WeatherCity", json!("")),
        ("ShowWhenIdle", json!(true)),
        ("Lyrics", json!(false)),
        ("HoverExpand", json!(true)),
        ("EvTrack", json!(true)),
        ("EvVolume", json!(true)),
        ("EvApps", json!(true)),
        ("EvNetwork", json!(true)),
        ("EvBluetooth", json!(true)),
        ("EvPrivacy", json!(true)),
        ("EvDisplay", json!(true)),
        ("EvMic", json!(true)),
        ("NotifyShowText", json!(true)),
        ("FullscreenQuiet", json!(true)),
        ("Visibility", json!(0)),
        ("OpenTo", json!(0)),
        ("TimerSound", json!(false)),
        ("FocusAutoNext", json!(true)),
        ("ClockBubble", json!(true)),
        ("PrivacyDots", json!(true)),
        ("TodoFloat", json!(false)),
        ("ClipHistory", json!(true)),
    ] {
        act(&mut c, "settings:set", json!({ "key": k, "value": v }));
    }

    // navigation
    act(&mut c, "island:hover", json!(true));
    act(&mut c, "island:hoverOpen", json!(""));
    act(&mut c, "island:leaveCollapse", json!(null));
    act(&mut c, "island:click", json!(null));
    act(&mut c, "page:step", json!(1));
    act(&mut c, "page:step", json!({ "value": -1, "swipe": true }));
    act(&mut c, "page:go", json!("system"));
    act(&mut c, "page:go", json!("todo"));
    act(&mut c, "island:pin", json!(null));
    act(&mut c, "page:index", json!(0));
    act(&mut c, "home:tile", json!("timer"));
    act(&mut c, "island:hover", json!(false));
    act(&mut c, "island:escape", json!(null));

    // the timer
    act(&mut c, "timer:adjust", json!(1));
    act(&mut c, "timer:adjust", json!(-1));
    act(&mut c, "timer:preset", json!(5));
    act(&mut c, "timer:pauseToggle", json!(null));
    act(&mut c, "timer:addMin", json!(null));
    act(&mut c, "timer:pauseToggle", json!(null));
    act(&mut c, "island:spaceKey", json!(null));
    act(&mut c, "timer:cancel", json!(null));
    act(&mut c, "timer:mode", json!("focus"));
    act(&mut c, "timer:focusAdjust", json!({ "field": "focus", "delta": 1 }));
    act(&mut c, "timer:focusAdjust", json!({ "field": "rounds", "delta": -1 }));
    act(&mut c, "timer:focusAdjust", json!({ "field": "long", "delta": 1 }));
    act(&mut c, "timer:focusStart", json!(null));
    act(&mut c, "timer:skip", json!(null));
    ipc(&mut c, "timer next");
    ipc(&mut c, "timer skip");
    ipc(&mut c, "timer next");
    act(&mut c, "timer:mode", json!("timer"));
    ipc(&mut c, "timer 90");
    ipc(&mut c, "timer toggle");
    ipc(&mut c, "timer cancel");
    act(&mut c, "island:collapse", json!(null));

    // toasts
    ipc(&mut c, "event Hello there");
    ipc(&mut c, "simulate notify");
    ipc(&mut c, "simulate track");
    ipc(&mut c, "simulate urgent");
    act(&mut c, "island:click", json!(null));
    act(&mut c, "event:dismiss", json!(null));
    act(&mut c, "event:dismiss", json!(null));
    ipc(&mut c, "simulate charging");
    act(&mut c, "island:dragEnter", json!(false));
    act(&mut c, "island:dragLeave", json!(null));
    ipc(&mut c, "expand todo");
    ipc(&mut c, "simulate notify");
    ipc(&mut c, "event Queued while open");
    ipc(&mut c, "collapse");
    act(&mut c, "event:dismiss", json!(null));
    act(&mut c, "event:dismiss", json!(null));
    act(&mut c, "event:dismiss", json!(null));

    // services
    event(&mut c, "display", AppEvent::DisplayChanged);
    event(&mut c, "volume", AppEvent::VolumeChanged { level: 0.4, muted: false });
    event(&mut c, "mic", AppEvent::MicMuteChanged { muted: true });
    event(&mut c, "net", AppEvent::NetworkChanged { state: "wifi".into(), ssid: "Home".into() });
    event(&mut c, "bt", AppEvent::BluetoothChanged { name: "Buds".into(), connected: true });
    event(&mut c, "notify status", AppEvent::NotifyStatus("ok".into()));
    event(
        &mut c,
        "notification",
        AppEvent::AppNotification {
            app: "Discord".into(),
            aumid: "com.discord".into(),
            title: "Alex".into(),
            body: "Coffee at 4?".into(),
            icon: None,
        },
    );
    event(
        &mut c,
        "notification again",
        AppEvent::AppNotification {
            app: "Discord".into(),
            aumid: "com.discord".into(),
            title: "Alex".into(),
            body: "Still on?".into(),
            icon: None,
        },
    );
    act(&mut c, "event:dismiss", json!(null));
    act(&mut c, "event:dismiss", json!(null));
    act(&mut c, "event:dismiss", json!(null));
    act(&mut c, "event:dismiss", json!(null));
    act(&mut c, "event:dismiss", json!(null));

    // privacy dots: the first reading is quiet, the next one tells
    event(
        &mut c,
        "privacy first",
        AppEvent::PrivacyChanged(PrivacyState { camera: vec![], mic: vec![] }),
    );
    event(
        &mut c,
        "privacy mic",
        AppEvent::PrivacyChanged(PrivacyState { camera: vec![], mic: vec!["Zoom".into()] }),
    );
    event(
        &mut c,
        "privacy cam",
        AppEvent::PrivacyChanged(PrivacyState {
            camera: vec!["Zoom".into()],
            mic: vec!["Zoom".into()],
        }),
    );
    act(&mut c, "event:dismiss", json!(null));
    act(&mut c, "event:dismiss", json!(null));

    // media and lyrics
    event(&mut c, "media first", AppEvent::MediaUpdated(song("Evaluasi", true, 10.0)));
    event(&mut c, "media same", AppEvent::MediaUpdated(song("Evaluasi", true, 10.0)));
    event(&mut c, "media seek", AppEvent::MediaUpdated(song("Evaluasi", true, 80.0)));
    event(&mut c, "media next", AppEvent::MediaUpdated(song("Secukupnya", true, 0.0)));
    event(&mut c, "media count", AppEvent::MediaSessionsCount(2));
    act(&mut c, "event:dismiss", json!(null));
    act(&mut c, "settings:set", json!({ "key": "Lyrics", "value": true }));
    let gen = lyrics_gen(&c);
    event(
        &mut c,
        "lyrics",
        AppEvent::LyricsLoaded {
            gen,
            res: Ok(Some(crate::lyrics::Lyrics::Synced(vec![
                crate::lyrics::LyricLine { t: 0.0, text: "Lirik satu".into() },
                crate::lyrics::LyricLine { t: 3.0, text: "Lirik dua yang lebih panjang".into() },
                crate::lyrics::LyricLine { t: 6.0, text: "Tiga".into() },
            ]))),
        },
    );
    act(&mut c, "lyrics:nudge", json!(0.25));
    act(&mut c, "lyrics:nudge", json!(-0.5));
    act(&mut c, "lyrics:nudgeReset", json!(null));
    act(&mut c, "settings:set", json!({ "key": "LyricsDelay", "value": 0.4 }));
    act(&mut c, "page:go", json!("media"));
    act(&mut c, "media:seek", json!(0.5));
    act(&mut c, "island:spaceKey", json!(null));
    act(&mut c, "island:collapse", json!(null));
    ipc(&mut c, "timer 300");
    event(&mut c, "media pause", AppEvent::MediaUpdated(song("Secukupnya", false, 30.0)));
    act(&mut c, "settings:set", json!({ "key": "Lyrics", "value": false }));
    ipc(&mut c, "timer cancel");

    // weather (no city: nothing shown; a reading for the old city is dropped)
    let gen = weather_gen(&c);
    event(
        &mut c,
        "weather",
        AppEvent::WeatherLoaded {
            gen,
            res: Ok(crate::weather::WeatherNow {
                place: "Jakarta, ID".into(),
                temp: 31.4,
                feels: 35.0,
                code: 2,
                is_day: true,
                hi: 33.0,
                lo: 25.0,
                rain_chance: Some(40),
            }),
        },
    );
    let gen = weather_gen(&c);
    event(
        &mut c,
        "weather error",
        AppEvent::WeatherLoaded { gen, res: Err("offline".into()) },
    );

    // launcher
    ipc(&mut c, "launcher");
    act(&mut c, "launcher:query", json!("2+2"));
    act(&mut c, "launcher:moveSel", json!(1));
    act(&mut c, "launcher:setSel", json!(0));
    act(&mut c, "island:escape", json!(null));
    act(&mut c, "island:escape", json!(null));

    // AI page (no service in tests: the slice says not ready)
    ipc(&mut c, "expand ai");
    act(&mut c, "ai:toggleBig", json!(null));
    act(&mut c, "ai:newChat", json!(null));
    event(&mut c, "ai thinking", AppEvent::AiThinking);
    event(&mut c, "ai delta", AppEvent::AiStreamDelta("Hello".into()));
    event(
        &mut c,
        "ai models",
        AppEvent::AiModelsLoaded { provider: "claude".into(), models: vec![("m".into(), "M".into())] },
    );
    act(&mut c, "ai:toggleBig", json!(null));
    act(&mut c, "island:escape", json!(null));

    // to-dos
    act(&mut c, "todo:add", json!("Buy milk"));
    act(&mut c, "todo:add", json!("Call mom"));
    act(&mut c, "todo:toggle", json!(0));
    act(&mut c, "todo:edit", json!({ "idx": 0, "text": "Call mum" }));
    act(&mut c, "todo:clearDone", json!(null));
    act(&mut c, "todo:delete", json!(0));
    ipc(&mut c, "expand todo");
    act(&mut c, "todo:float", json!({ "value": true }));
    ipc(&mut c, "expand todo");
    act(&mut c, "todo:float", json!({ "value": false }));

    // shelf + clipboard history
    act(&mut c, "shelf:setMode", json!("move"));
    act(&mut c, "shelf:toggleKeep", json!(null));
    act(&mut c, "shelf:setMode", json!("copy"));
    act(&mut c, "shelf:toggleKeep", json!(null));
    act(&mut c, "clipboard:suppressSelf", json!(null));

    // settings window and pages
    act(&mut c, "settings:open", json!("theme"));
    act(&mut c, "settings:section", json!("look"));
    act(&mut c, "settings:set", json!({ "key": "Scale", "value": 1.1 }));
    act(&mut c, "settings:set", json!({ "key": "Scale", "value": 1.0 }));
    act(&mut c, "settings:set", json!({ "key": "ClockSeconds", "value": true }));
    act(&mut c, "settings:set", json!({ "key": "ClockSeconds", "value": false }));
    act(&mut c, "settings:movePage", json!({ "key": "timer", "dir": -1 }));
    act(&mut c, "settings:togglePageVis", json!("games"));
    act(&mut c, "settings:toggleHomeTile", json!("ai"));
    act(&mut c, "settings:resetHomeTiles", json!(null));
    act(&mut c, "settings:resetPages", json!(null));
    act(&mut c, "settings:previewWelcome", json!(null));
    act(&mut c, "settings:sampleEvent", json!(null));
    act(&mut c, "settings:close", json!(null));
    ipc(&mut c, "closesettings");
    ipc(&mut c, "setup 2");
    act(&mut c, "wizard:setStep", json!(3));
    ipc(&mut c, "closesetup");
    act(&mut c, "event:dismiss", json!(null));
    act(&mut c, "event:dismiss", json!(null));

    // Do Not Disturb holds notifications and counts them
    act(&mut c, "settings:set", json!({ "key": "DoNotDisturb", "value": true }));
    event(
        &mut c,
        "notification in dnd",
        AppEvent::AppNotification {
            app: "Slack".into(),
            aumid: String::new(),
            title: "x".into(),
            body: "y".into(),
            icon: None,
        },
    );
    act(&mut c, "tray:dnd", json!(false));
    act(&mut c, "event:dismiss", json!(null));

    // fullscreen quiet mode: low-priority toasts become a ping on the mini tab
    ipc(&mut c, "fs on");
    ipc(&mut c, "minipeek");
    ipc(&mut c, "simulate track");
    ipc(&mut c, "simulate notify");
    ipc(&mut c, "fs off");
    act(&mut c, "event:dismiss", json!(null));

    ipc(&mut c, "party");
    ipc(&mut c, "set general:clock_24h true");
    ipc(&mut c, "set Clock24h false");
    ipc(&mut c, "expand games");
    act(&mut c, "island:escape", json!(null));
    act(&mut c, "island:escape", json!(null));
    step(&mut c, "end");

    let trace = crate::qt::TRACE.with(|t| t.borrow().clone());
    let mut lines = Vec::new();
    for l in trace {
        // "slice <id> <json>": the stats slice follows the machine's load; drop its values
        if let Some(rest) = l.strip_prefix("slice ") {
            let (id, js) = rest.split_once(' ').unwrap_or((rest, "null"));
            if id == "8" {
                lines.push("slice 8 <stats>".to_string());
                continue;
            }
            let mut v: Value = serde_json::from_str(js).unwrap_or(Value::Null);
            normalize(&mut v);
            lines.push(format!("slice {} {}", id, v));
        } else {
            lines.push(l);
        }
    }
    let _ = fs::create_dir_all(&out);
    fs::write(out.join("trace.txt"), lines.join("\n")).unwrap();
}
