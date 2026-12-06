//! The theme as QML sees it: palette tokens, fonts and motion settings. A pure function of the
//! settings and the wallpaper's color seed (`crate::theme` does the color work).

use crate::store::AppSettings;
use crate::theme::{Color, Palette, ThemeState, ThemeTokens, RAINBOW};
use serde_json::{json, Value};

pub fn tokens(s: &AppSettings, wall_seed: Color) -> ThemeTokens {
    ThemeTokens::from_palette(&Palette::resolve(s, wall_seed))
}

pub fn font_family(s: &AppSettings) -> String {
    match s.font {
        0 => "Inter".to_string(),
        1 => "Segoe UI".to_string(),
        2 => {
            let c = s.font_custom.trim();
            if c.is_empty() { "Segoe UI".to_string() } else { c.to_string() }
        }
        _ => "JetBrainsMono Nerd Font".to_string(),
    }
}

/// How much wider text runs in the picked font than in Inter, which the size estimates assume
/// (the closed pill's clock, a note's card, the lyrics line, the song on the pill). JetBrains Mono
/// gives every character 0.6 em (~9% wider than Inter on average); a custom font is unknown, so it
/// gets room to spare. QML still elides what doesn't fit, but a pill sized for its text shouldn't
/// have to.
pub fn text_width_factor(s: &AppSettings) -> f64 {
    match s.font {
        3 => 1.1,
        2 if !s.font_custom.trim().is_empty() => 1.12,
        _ => 1.0,
    }
}

fn card(key: &str, label: &str, p: &Palette) -> Value {
    json!({
        "key": key,
        "label": label,
        "island": p.island.to_qml(),
        "surface": p.surface.to_qml(),
        "raised": p.raised.to_qml(),
        "accent": p.accent.to_qml(),
        "text": p.text.to_qml(),
    })
}

/// The Theme slice.
pub fn slice(s: &AppSettings, wall_seed: Color) -> Value {
    let p = Palette::resolve(s, wall_seed);
    let t = ThemeTokens::from_palette(&p);
    let (fill0, fill1) = ThemeState::fill_stops(&p, s.tint);
    let (out0, out1) = ThemeState::outline_stops(&p, s.outline);

    let mut cards = vec![card("wallpaper", "Wallpaper", &Palette::make_wallpaper(wall_seed))];
    for bp in Palette::builtins() {
        cards.push(card(bp.key, bp.label, &bp));
    }
    let cust_p = Palette::make_custom(
        &s.custom_accent,
        &s.custom_accent2,
        s.tint_hue,
        s.tint_strength,
        s.depth,
    );
    cards.push(card("custom", "Custom", &cust_p));
    let rainbow_hex: Vec<String> = RAINBOW.iter().map(|c| c.to_qml()).collect();
    let (anim_scale, moments) = crate::motion::slice(s);
    let page_transition = moments["pages"]["style"].as_str().unwrap_or("slide").to_string();
    let content_on = moments["content"]["on"].as_bool().unwrap_or(true);

    json!({
        "paletteKey": s.palette,
        "island": t.island.to_qml(),
        "surface": t.surface.to_qml(),
        "raised": t.raised.to_qml(),
        "hover": t.hover.to_qml(),
        "text": t.text.to_qml(),
        "text2": t.text2.to_qml(),
        "text3": t.text3.to_qml(),
        "hairline": t.hairline.to_qml(),
        "highlight": t.highlight.to_qml(),
        "accent": t.accent.to_qml(),
        "accent2": t.accent2.to_qml(),
        "secondAccent": p.second_accent().to_qml(),
        "green": t.green.to_qml(),
        "orange": t.orange.to_qml(),
        "red": t.red.to_qml(),
        "yellow": t.yellow.to_qml(),
        "onAccent": t.on_accent.to_qml(),
        "accentSoft": t.accent_soft.to_qml(),
        "redSoft": t.red_soft.to_qml(),
        "orangeSoft": t.orange_soft.to_qml(),
        "greenSoft": t.green_soft.to_qml(),
        "glassBase": t.glass_base.to_qml(),
        "glassSide": t.glass_side.to_qml(),
        "glassCard": t.glass_card.to_qml(),
        "glassEdge": t.glass_edge.to_qml(),
        "glassField": t.glass_field.to_qml(),
        "accentEdge": t.accent_edge.to_qml(),
        "useGradient": t.use_gradient,
        "fillStart": fill0.to_qml(),
        "fillEnd": fill1.to_qml(),
        "outlineStart": out0.to_qml(),
        "outlineEnd": out1.to_qml(),
        "outlineMode": s.outline,
        "outlineWidth": s.outline_width,
        "fontFamily": font_family(s),
        "monoFontFamily": "JetBrainsMono Nerd Font",
        "iconFontFamily": "Segoe Fluent Icons",
        // the speed setting times the `global` moment's pace (0 = no animation)
        "animScale": anim_scale,
        "springy": s.springy,
        // the motion tokens QML's Motion singleton reads (before the speed setting)
        "motion": {
            // each animation moment, resolved (crate::motion): Motion.enabled / dur / curve / style
            "moments": moments,
            "instantMs": (s.motion_fast_ms / 2).max(20),
            "fastMs": s.motion_fast_ms,
            "normalMs": s.motion_normal_ms,
            "slowMs": s.motion_slow_ms,
            "emphasisMs": s.motion_emphasis_ms,
            "pageTransition": page_transition,
        },
        "contentMotion": content_on,
        "shadows": s.shadows,
        "extraMotion": s.extra_motion,
        "ambientMedia": s.ambient_media,
        "palettes": cards,
        "rainbow": rainbow_hex,
    })
}
