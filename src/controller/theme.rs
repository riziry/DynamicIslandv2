//! The Theme slice: palette colors, fonts and motion settings for QML.

use super::*;

impl AppController {
    pub fn push_theme(&self) {
        let p = Palette::resolve(&self.store.s, self.wall_seed);
        let t = ThemeTokens::from_palette(&p);
        let (fill0, fill1) = crate::theme::ThemeState::fill_stops(&p, self.store.s.tint);
        let (out0, out1) = crate::theme::ThemeState::outline_stops(&p, self.store.s.outline);

        let mut cards = Vec::new();
        let wall_p = Palette::make_wallpaper(self.wall_seed);
        cards.push(json!({
            "key": "wallpaper",
            "label": "Wallpaper",
            "island": wall_p.island.to_qml(),
            "surface": wall_p.surface.to_qml(),
            "raised": wall_p.raised.to_qml(),
            "accent": wall_p.accent.to_qml(),
            "text": wall_p.text.to_qml(),
        }));
        for bp in Palette::builtins() {
            cards.push(json!({
                "key": bp.key,
                "label": bp.label,
                "island": bp.island.to_qml(),
                "surface": bp.surface.to_qml(),
                "raised": bp.raised.to_qml(),
                "accent": bp.accent.to_qml(),
                "text": bp.text.to_qml(),
            }));
        }
        let cust_p = Palette::make_custom(
            &self.store.s.custom_accent,
            &self.store.s.custom_accent2,
            self.store.s.tint_hue,
            self.store.s.tint_strength,
            self.store.s.depth,
        );
        cards.push(json!({
            "key": "custom",
            "label": "Custom",
            "island": cust_p.island.to_qml(),
            "surface": cust_p.surface.to_qml(),
            "raised": cust_p.raised.to_qml(),
            "accent": cust_p.accent.to_qml(),
            "text": cust_p.text.to_qml(),
        }));

        let rainbow_hex: Vec<String> = RAINBOW.iter().map(|c| c.to_qml()).collect();

        qt::set_slice(
            SliceId::Theme,
            &json!({
                "paletteKey": self.store.s.palette,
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
                "outlineMode": self.store.s.outline,
                "outlineWidth": self.store.s.outline_width,
                "fontFamily": self.ui_font_family(),
                "monoFontFamily": "JetBrainsMono Nerd Font",
                "iconFontFamily": "Segoe Fluent Icons",
                "animScale": self.store.s.anim_scale(),
                "springy": self.store.s.springy,
                "contentMotion": self.store.s.content_motion,
                "shadows": self.store.s.shadows,
                "extraMotion": self.store.s.extra_motion,
                "ambientMedia": self.store.s.ambient_media,
                "palettes": cards,
                "rainbow": rainbow_hex,
            }),
        );
    }

}
