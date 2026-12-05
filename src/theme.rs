// Palettes, HSL/Hex color math, animated theme transitions, and IslandLook fill/outline gradients.
use crate::physics::Ease;
use crate::store::AppSettings;
use std::time::Instant;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub struct Color {
    pub r: u8,
    pub g: u8,
    pub b: u8,
    pub a: u8,
}

impl Color {
    pub const TRANSPARENT: Color = Color::rgba(0, 0, 0, 0);
    pub const BLACK: Color = Color::rgb(0, 0, 0);
    pub const WHITE: Color = Color::rgb(255, 255, 255);

    pub const fn rgb(r: u8, g: u8, b: u8) -> Self {
        Self { r, g, b, a: 255 }
    }

    pub const fn rgba(r: u8, g: u8, b: u8, a: u8) -> Self {
        Self { r, g, b, a }
    }

    pub fn with_alpha(self, alpha_0_1: f64) -> Self {
        let a = (alpha_0_1.clamp(0.0, 1.0) * 255.0).round() as u8;
        Self {
            r: self.r,
            g: self.g,
            b: self.b,
            a,
        }
    }

    pub fn scale_alpha(self, mul: f64) -> Self {
        let a = ((self.a as f64) * mul.clamp(0.0, 1.0)).round() as u8;
        Self {
            r: self.r,
            g: self.g,
            b: self.b,
            a,
        }
    }

    pub fn mix(self, other: Self, t: f64) -> Self {
        let t = t.clamp(0.0, 1.0);
        let inv = 1.0 - t;
        Self {
            r: (self.r as f64 * inv + other.r as f64 * t).round() as u8,
            g: (self.g as f64 * inv + other.g as f64 * t).round() as u8,
            b: (self.b as f64 * inv + other.b as f64 * t).round() as u8,
            a: (self.a as f64 * inv + other.a as f64 * t).round() as u8,
        }
    }

    pub fn hex(s: &str) -> Self {
        let h = s.trim().trim_start_matches('#');
        match h.len() {
            3 => {
                let r = u8::from_str_radix(&h[0..1], 16).unwrap_or(128) * 17;
                let g = u8::from_str_radix(&h[1..2], 16).unwrap_or(128) * 17;
                let b = u8::from_str_radix(&h[2..3], 16).unwrap_or(128) * 17;
                Self::rgb(r, g, b)
            }
            6 => {
                let r = u8::from_str_radix(&h[0..2], 16).unwrap_or(128);
                let g = u8::from_str_radix(&h[2..4], 16).unwrap_or(128);
                let b = u8::from_str_radix(&h[4..6], 16).unwrap_or(128);
                Self::rgb(r, g, b)
            }
            8 => {
                let a = u8::from_str_radix(&h[0..2], 16).unwrap_or(255);
                let r = u8::from_str_radix(&h[2..4], 16).unwrap_or(128);
                let g = u8::from_str_radix(&h[4..6], 16).unwrap_or(128);
                let b = u8::from_str_radix(&h[6..8], 16).unwrap_or(128);
                Self::rgba(r, g, b, a)
            }
            _ => Self::rgb(128, 128, 128),
        }
    }

    pub fn is_valid_hex6(s: &str) -> bool {
        let s = s.trim();
        s.len() == 7 && s.starts_with('#') && s[1..].chars().all(|c| c.is_ascii_hexdigit())
    }

    pub fn to_hex(self) -> String {
        format!("#{:02x}{:02x}{:02x}", self.r, self.g, self.b)
    }

    pub fn hsl(h: f64, s: f64, l: f64) -> Self {
        let h = ((h % 1.0) + 1.0) % 1.0;
        let s = s.clamp(0.0, 1.0);
        let l = l.clamp(0.0, 1.0);
        let q = if l < 0.5 {
            l * (1.0 + s)
        } else {
            l + s - l * s
        };
        let p = 2.0 * l - q;
        let chan = |mut t: f64| -> u8 {
            if t < 0.0 {
                t += 1.0;
            }
            if t > 1.0 {
                t -= 1.0;
            }
            let v = if t < 1.0 / 6.0 {
                p + (q - p) * 6.0 * t
            } else if t < 0.5 {
                q
            } else if t < 2.0 / 3.0 {
                p + (q - p) * (2.0 / 3.0 - t) * 6.0
            } else {
                p
            };
            (v * 255.0).round() as u8
        };
        Self::rgb(chan(h + 1.0 / 3.0), chan(h), chan(h - 1.0 / 3.0))
    }

    pub fn to_hsl(self) -> (f64, f64, f64) {
        let r = self.r as f64 / 255.0;
        let g = self.g as f64 / 255.0;
        let b = self.b as f64 / 255.0;
        let mx = r.max(g).max(b);
        let mn = r.min(g).min(b);
        let l = (mx + mn) * 0.5;
        if (mx - mn).abs() < 1e-9 {
            return (0.0, 0.0, l);
        }
        let d = mx - mn;
        let s = if l > 0.5 {
            d / (2.0 - mx - mn)
        } else {
            d / (mx + mn)
        };
        let mut h = if (mx - r).abs() < 1e-9 {
            (g - b) / d + if g < b { 6.0 } else { 0.0 }
        } else if (mx - g).abs() < 1e-9 {
            (b - r) / d + 2.0
        } else {
            (r - g) / d + 4.0
        };
        h /= 6.0;
        (h, s, l)
    }

    pub fn luminance(self) -> f64 {
        0.2126 * (self.r as f64 / 255.0)
            + 0.7152 * (self.g as f64 / 255.0)
            + 0.0722 * (self.b as f64 / 255.0)
    }

    /// Formats as Qt/QML hex string (`#rrggbb` when opaque, `#aarrggbb` with alpha).
    pub fn to_qml(self) -> String {
        if self.a == 255 {
            format!("#{:02x}{:02x}{:02x}", self.r, self.g, self.b)
        } else {
            format!("#{:02x}{:02x}{:02x}{:02x}", self.a, self.r, self.g, self.b)
        }
    }
}

#[derive(Clone, Debug)]
pub struct Palette {
    pub key: &'static str,
    pub label: &'static str,
    pub island: Color,
    pub surface: Color,
    pub raised: Color,
    pub hover: Color,
    pub text: Color,
    pub accent: Color,
    pub accent2: Color,
    pub green: Color,
    pub orange: Color,
    pub red: Color,
    pub yellow: Color,
}

impl Palette {
    pub fn new(
        key: &'static str,
        label: &'static str,
        island: &str,
        surface: &str,
        raised: &str,
        hover: &str,
        text: &str,
        accent: &str,
        green: &str,
        orange: &str,
        red: &str,
        yellow: &str,
    ) -> Self {
        let acc = Color::hex(accent);
        Self {
            key,
            label,
            island: Color::hex(island),
            surface: Color::hex(surface),
            raised: Color::hex(raised),
            hover: Color::hex(hover),
            text: Color::hex(text),
            accent: acc,
            accent2: acc,
            green: Color::hex(green),
            orange: Color::hex(orange),
            red: Color::hex(red),
            yellow: Color::hex(yellow),
        }
    }

    pub fn builtins() -> Vec<Palette> {
        vec![
            Palette::new("oled", "OLED", "#000000", "#0b0b0d", "#17171b", "#222228", "#f5f5f7", "#0a84ff", "#30d158", "#ff9f0a", "#ff453a", "#ffd60a"),
            Palette::new("graphite", "Graphite", "#0e0e10", "#1c1c1e", "#2c2c2e", "#3a3a3c", "#f2f2f7", "#64d2ff", "#32d74b", "#ff9f0a", "#ff453a", "#ffd60a"),
            Palette::new("tokyonight", "Tokyo Night", "#13131c", "#1a1b26", "#24283b", "#2f3549", "#c0caf5", "#7aa2f7", "#9ece6a", "#ff9e64", "#f7768e", "#e0af68"),
            Palette::new("catppuccin", "Catppuccin", "#11111b", "#1e1e2e", "#313244", "#45475a", "#cdd6f4", "#cba6f7", "#a6e3a1", "#fab387", "#f38ba8", "#f9e2af"),
            Palette::new("nord", "Nord", "#20242d", "#2e3440", "#3b4252", "#434c5e", "#eceff4", "#88c0d0", "#a3be8c", "#d08770", "#bf616a", "#ebcb8b"),
            Palette::new("gruvbox", "Gruvbox", "#1d2021", "#282828", "#3c3836", "#504945", "#ebdbb2", "#83a598", "#b8bb26", "#fe8019", "#fb4934", "#fabd2f"),
            Palette::new("rosepine", "Rosé Pine", "#141220", "#1f1d2e", "#26233a", "#393552", "#e0def4", "#c4a7e7", "#9ccfd8", "#f6c177", "#eb6f92", "#f6c177"),
            Palette::new("aurora", "Aurora", "#070a12", "#0e1320", "#18203a", "#222c4a", "#e6ecff", "#5eead4", "#4ade80", "#fb923c", "#f87171", "#facc15"),
            Palette::new("sunset", "Sunset", "#120a0d", "#1c1116", "#2b1a22", "#3a2430", "#fde8e4", "#fb923c", "#86efac", "#fdba74", "#fb7185", "#fde047"),
            Palette::new("forest", "Forest", "#080d0a", "#101812", "#1a261d", "#24342a", "#e3f1e6", "#86efac", "#4ade80", "#fdba74", "#fca5a5", "#fde68a"),
        ]
    }

    pub fn make_custom(accent: &str, accent2: &str, hue: f64, strength: f64, depth: f64) -> Self {
        let b = 0.02 + 0.06 * depth;
        let mut p = Palette::new(
            "custom",
            "Custom",
            "#000000",
            "#000000",
            "#000000",
            "#000000",
            "#ffffff",
            accent,
            "#86efac",
            "#fdba74",
            "#fca5a5",
            "#fde68a",
        );
        p.island = Color::hsl(hue, strength, b);
        p.surface = Color::hsl(hue, strength * 0.9, b + 0.05);
        p.raised = Color::hsl(hue, strength * 0.85, b + 0.11);
        p.hover = Color::hsl(hue, strength * 0.8, b + 0.16);
        p.text = Color::hsl(hue, strength.min(0.3), 0.93);
        p.accent = Color::hex(accent);
        p.accent2 = Color::hex(accent2);
        p
    }

    pub fn make_wallpaper(seed: Color) -> Self {
        let (h, s, _l) = seed.to_hsl();
        let sat = s.clamp(0.35, 0.85);
        let mut p = Palette::new(
            "wallpaper",
            "Wallpaper",
            "#000000",
            "#000000",
            "#000000",
            "#000000",
            "#ffffff",
            "#ffffff",
            "#86efac",
            "#fdba74",
            "#fca5a5",
            "#fde68a",
        );
        p.island = Color::hsl(h, 0.28, 0.04);
        p.surface = Color::hsl(h, 0.22, 0.085);
        p.raised = Color::hsl(h, 0.2, 0.14);
        p.hover = Color::hsl(h, 0.18, 0.19);
        p.text = Color::hsl(h, 0.25, 0.93);
        p.accent = Color::hsl(h, sat, 0.7);
        p.accent2 = p.accent;
        p
    }

    /// The palette the settings pick, with the config file's `theme { … }` colors laid over it.
    pub fn resolve(s: &AppSettings, wall_seed: Color) -> Self {
        let mut p = Self::resolve_base(s, wall_seed);
        p.apply_overrides(&s.color_overrides);
        p
    }

    fn resolve_base(s: &AppSettings, wall_seed: Color) -> Self {
        if s.palette == "custom" {
            return Self::make_custom(
                &s.custom_accent,
                &s.custom_accent2,
                s.tint_hue,
                s.tint_strength,
                s.depth,
            );
        }
        if s.palette == "wallpaper" {
            return Self::make_wallpaper(wall_seed);
        }
        let all = Self::builtins();
        all.iter()
            .find(|p| p.key == s.palette)
            .cloned()
            .unwrap_or_else(|| all[0].clone())
    }

    /// Replaces single colors (names as in `config::schema::THEME_COLORS`). A new accent without
    /// a new accent2 takes accent2 along, so the palette doesn't turn into a gradient by itself.
    pub fn apply_overrides(&mut self, o: &std::collections::HashMap<String, String>) {
        if o.is_empty() {
            return;
        }
        let had_one_accent = self.accent2 == self.accent;
        for (name, hex) in o {
            let c = Color::hex(hex);
            match name.as_str() {
                "island" => self.island = c,
                "surface" => self.surface = c,
                "raised" => self.raised = c,
                "hover" => self.hover = c,
                "text" => self.text = c,
                "accent" => self.accent = c,
                "accent2" => self.accent2 = c,
                "green" => self.green = c,
                "orange" => self.orange = c,
                "red" => self.red = c,
                "yellow" => self.yellow = c,
                _ => {}
            }
        }
        if had_one_accent && !o.contains_key("accent2") {
            self.accent2 = self.accent;
        }
    }

    pub fn second_accent(&self) -> Color {
        if self.accent2 != self.accent {
            self.accent2
        } else {
            let (h, s, l) = self.accent.to_hsl();
            Color::hsl(h + 0.125, s, l)
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct ThemeTokens {
    pub island: Color,
    pub surface: Color,
    pub raised: Color,
    pub hover: Color,
    pub text: Color,
    pub text2: Color,
    pub text3: Color,
    pub hairline: Color,
    pub highlight: Color,
    pub accent: Color,
    pub accent2: Color,
    pub green: Color,
    pub orange: Color,
    pub red: Color,
    pub yellow: Color,
    pub on_accent: Color,
    pub accent_soft: Color,
    pub red_soft: Color,
    pub orange_soft: Color,
    pub green_soft: Color,
    pub shadow: Color,
    pub glass_base: Color,
    pub glass_side: Color,
    pub glass_card: Color,
    pub glass_edge: Color,
    pub glass_field: Color,
    pub accent_edge: Color,
    pub use_gradient: bool,
}

impl ThemeTokens {
    pub fn from_palette(p: &Palette) -> Self {
        let use_gradient = p.key == "custom" && p.accent != p.accent2;
        let on_accent = if p.accent.luminance() > 0.6 {
            p.island
        } else {
            Color::WHITE
        };
        Self {
            island: p.island,
            surface: p.surface,
            raised: p.raised,
            hover: p.hover,
            text: p.text,
            text2: p.text.with_alpha(0.62),
            text3: p.text.with_alpha(0.38),
            hairline: p.text.with_alpha(0.09),
            highlight: p.text.with_alpha(0.06),
            accent: p.accent,
            accent2: if use_gradient { p.accent2 } else { p.accent },
            green: p.green,
            orange: p.orange,
            red: p.red,
            yellow: p.yellow,
            on_accent,
            accent_soft: p.accent.with_alpha(0.18),
            red_soft: p.red.with_alpha(0.18),
            orange_soft: p.orange.with_alpha(0.18),
            green_soft: p.green.with_alpha(0.18),
            shadow: Color::BLACK.with_alpha(0.5),
            glass_base: p.surface.with_alpha(0.42),
            glass_side: p.island.with_alpha(0.30),
            glass_card: p.raised.with_alpha(0.42),
            glass_edge: p.text.with_alpha(0.08),
            glass_field: p.island.with_alpha(0.45),
            accent_edge: p.accent.with_alpha(0.45),
            use_gradient,
        }
    }

    pub fn lerp(self, to: Self, t: f64) -> Self {
        Self {
            island: self.island.mix(to.island, t),
            surface: self.surface.mix(to.surface, t),
            raised: self.raised.mix(to.raised, t),
            hover: self.hover.mix(to.hover, t),
            text: self.text.mix(to.text, t),
            text2: self.text2.mix(to.text2, t),
            text3: self.text3.mix(to.text3, t),
            hairline: self.hairline.mix(to.hairline, t),
            highlight: self.highlight.mix(to.highlight, t),
            accent: self.accent.mix(to.accent, t),
            accent2: self.accent2.mix(to.accent2, t),
            green: self.green.mix(to.green, t),
            orange: self.orange.mix(to.orange, t),
            red: self.red.mix(to.red, t),
            yellow: self.yellow.mix(to.yellow, t),
            on_accent: self.on_accent.mix(to.on_accent, t),
            accent_soft: self.accent_soft.mix(to.accent_soft, t),
            red_soft: self.red_soft.mix(to.red_soft, t),
            orange_soft: self.orange_soft.mix(to.orange_soft, t),
            green_soft: self.green_soft.mix(to.green_soft, t),
            shadow: to.shadow,
            glass_base: self.glass_base.mix(to.glass_base, t),
            glass_side: self.glass_side.mix(to.glass_side, t),
            glass_card: self.glass_card.mix(to.glass_card, t),
            glass_edge: self.glass_edge.mix(to.glass_edge, t),
            glass_field: self.glass_field.mix(to.glass_field, t),
            accent_edge: self.accent_edge.mix(to.accent_edge, t),
            use_gradient: to.use_gradient || self.use_gradient,
        }
    }
}

pub struct ThemeState {
    pub palette: Palette,
    from: ThemeTokens,
    to: ThemeTokens,
    anim_start: Instant,
    anim_dur_ms: f64,
    pub look_fill_from: (Color, Color),
    pub look_fill_to: (Color, Color),
    pub look_out_from: (Color, Color),
    pub look_out_to: (Color, Color),
    pub look_start: Instant,
    pub look_dur_ms: f64,
    pub shine_start: Option<Instant>,
    pub shine_dur_ms: f64,
    last_tint: i32,
    last_outline: i32,
}

impl ThemeState {
    pub fn new(s: &AppSettings, wall_seed: Color) -> Self {
        let p = Palette::resolve(s, wall_seed);
        let tok = ThemeTokens::from_palette(&p);
        let fill = Self::fill_stops(&p, s.tint);
        let out = Self::outline_stops(&p, s.outline);
        let now = Instant::now();
        Self {
            palette: p,
            from: tok,
            to: tok,
            anim_start: now,
            anim_dur_ms: 0.0,
            look_fill_from: fill,
            look_fill_to: fill,
            look_out_from: out,
            look_out_to: out,
            look_start: now,
            look_dur_ms: 0.0,
            shine_start: None,
            shine_dur_ms: 0.0,
            last_tint: s.tint,
            last_outline: s.outline,
        }
    }

    pub fn apply(&mut self, s: &AppSettings, wall_seed: Color, anim: bool, now: Instant) -> bool {
        let cur_tok = self.tokens(now);
        let cur_fill = self.fill_colors(now);
        let cur_out = self.outline_colors(now);

        let p = Palette::resolve(s, wall_seed);
        let next_tok = ThemeTokens::from_palette(&p);
        let next_fill = Self::fill_stops(&p, s.tint);
        let next_out = Self::outline_stops(&p, s.outline);

        let look_changed = s.tint != self.last_tint || s.outline != self.last_outline;
        self.last_tint = s.tint;
        self.last_outline = s.outline;
        self.palette = p;

        let scale = s.anim_scale();
        if anim && scale > 0.0 {
            self.from = cur_tok;
            self.to = next_tok;
            self.anim_start = now;
            self.anim_dur_ms = 450.0;

            self.look_fill_from = cur_fill;
            self.look_fill_to = next_fill;
            self.look_out_from = cur_out;
            self.look_out_to = next_out;
            self.look_start = now;
            self.look_dur_ms = 520.0 * scale;

            if look_changed {
                self.shine_start = Some(now);
                self.shine_dur_ms = 760.0 * scale;
            }
        } else {
            self.from = next_tok;
            self.to = next_tok;
            self.anim_dur_ms = 0.0;
            self.look_fill_from = next_fill;
            self.look_fill_to = next_fill;
            self.look_out_from = next_out;
            self.look_out_to = next_out;
            self.look_dur_ms = 0.0;
        }
        look_changed
    }

    pub fn tokens(&self, now: Instant) -> ThemeTokens {
        if self.anim_dur_ms <= 0.001 {
            return self.to;
        }
        let el = now.saturating_duration_since(self.anim_start).as_secs_f64() * 1000.0;
        if el >= self.anim_dur_ms {
            return self.to;
        }
        let t = Ease::OutCubic.eval(el / self.anim_dur_ms);
        self.from.lerp(self.to, t)
    }

    pub fn fill_stops(p: &Palette, tint: i32) -> (Color, Color) {
        match tint {
            1 => (p.surface, p.surface),
            2 => {
                let c = p.island.mix(p.accent, 0.22);
                (c, c)
            }
            3 => (
                p.island.mix(p.accent, 0.30),
                p.island.mix(p.second_accent(), 0.30),
            ),
            _ => (p.island, p.island),
        }
    }

    pub fn outline_stops(p: &Palette, outline: i32) -> (Color, Color) {
        match outline {
            0 => (p.text.with_alpha(0.0), p.text.with_alpha(0.0)),
            2 => {
                let c = p.accent.with_alpha(0.75);
                (c, c)
            }
            3 => (
                p.accent.with_alpha(0.90),
                p.second_accent().with_alpha(0.90),
            ),
            _ => {
                let c = p.text.with_alpha(0.13);
                (c, c)
            }
        }
    }

    pub fn fill_colors(&self, now: Instant) -> (Color, Color) {
        if self.look_dur_ms <= 0.001 {
            return self.look_fill_to;
        }
        let el = now.saturating_duration_since(self.look_start).as_secs_f64() * 1000.0;
        let t0 = Ease::OutCubic.eval((el / self.look_dur_ms).clamp(0.0, 1.0));
        let t1 = Ease::OutCubic.eval(((el - 90.0).max(0.0) / self.look_dur_ms).clamp(0.0, 1.0));
        (
            self.look_fill_from.0.mix(self.look_fill_to.0, t0),
            self.look_fill_from.1.mix(self.look_fill_to.1, t1),
        )
    }

    pub fn outline_colors(&self, now: Instant) -> (Color, Color) {
        if self.look_dur_ms <= 0.001 {
            return self.look_out_to;
        }
        let el = now.saturating_duration_since(self.look_start).as_secs_f64() * 1000.0;
        let t0 = Ease::OutCubic.eval((el / self.look_dur_ms).clamp(0.0, 1.0));
        let t1 = Ease::OutCubic.eval(((el - 90.0).max(0.0) / self.look_dur_ms).clamp(0.0, 1.0));
        (
            self.look_out_from.0.mix(self.look_out_to.0, t0),
            self.look_out_from.1.mix(self.look_out_to.1, t1),
        )
    }

    pub fn shine_progress(&self, now: Instant) -> Option<f64> {
        let st = self.shine_start?;
        if self.shine_dur_ms <= 0.001 {
            return None;
        }
        let el = now.saturating_duration_since(st).as_secs_f64() * 1000.0;
        if el >= self.shine_dur_ms {
            None
        } else {
            Some(Ease::InOutCubic.eval(el / self.shine_dur_ms))
        }
    }

    pub fn is_animating(&self, now: Instant) -> bool {
        let el_t = now.saturating_duration_since(self.anim_start).as_secs_f64() * 1000.0;
        let el_l = now.saturating_duration_since(self.look_start).as_secs_f64() * 1000.0;
        (self.anim_dur_ms > 0.001 && el_t < self.anim_dur_ms)
            || (self.look_dur_ms > 0.001 && el_l < self.look_dur_ms + 90.0)
            || self.shine_progress(now).is_some()
    }
}

pub const RAINBOW: [Color; 7] = [
    Color::rgb(0xff, 0x5f, 0x6d),
    Color::rgb(0xff, 0xa7, 0x4f),
    Color::rgb(0xff, 0xe0, 0x66),
    Color::rgb(0x7a, 0xe5, 0x82),
    Color::rgb(0x5a, 0xc8, 0xfa),
    Color::rgb(0xa7, 0x8b, 0xfa),
    Color::rgb(0xf4, 0x72, 0xb6),
];
