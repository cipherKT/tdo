use ratatui::style::Color;
use std::path::PathBuf;

#[derive(Debug, Clone, Copy)]
pub struct Theme {
    pub border_active: Color,
    pub border_inactive: Color,
    pub primary_accent: Color,
    pub secondary_accent: Color,
    pub highlight: Color,
    pub status_done: Color,
    pub status_pending: Color,
    pub status_overdue: Color,
    pub label: Color,
    pub value: Color,
    pub tag: Color,
    pub background: Color,
}

impl Default for Theme {
    fn default() -> Self {
        Self {
            border_active: Color::Cyan,
            border_inactive: Color::DarkGray,
            primary_accent: Color::Cyan,
            secondary_accent: Color::Yellow,
            highlight: Color::White,
            status_done: Color::Rgb(166, 227, 161),
            status_pending: Color::Rgb(249, 226, 175),
            status_overdue: Color::Rgb(243, 139, 168),
            label: Color::DarkGray,
            value: Color::LightCyan,
            tag: Color::Magenta,
            background: Color::Rgb(0x1a, 0x1b, 0x26),
        }
    }
}

impl Theme {
    pub fn load() -> Self {
        let mut theme = Self::default();
        if let Some(home) = std::env::var_os("HOME") {
            let colors_path = PathBuf::from(home).join(".config/omarchy/current/theme/colors.toml");
            if let Ok(content) = std::fs::read_to_string(colors_path) {
                for line in content.lines() {
                    let parts: Vec<&str> = line.split('=').collect();
                    if parts.len() == 2 {
                        let key = parts[0].trim();
                        let val = parts[1].trim();
                        if let Some(color) = parse_hex_color(val) {
                            theme.apply(key, color);
                        }
                    }
                }
            }
        }
        theme.enforce_contrast();
        theme
    }

    /// Map a single key from the omarchy palette onto the theme.
    fn apply(&mut self, key: &str, color: Color) {
        match key {
            "accent" => {
                self.border_active = color;
                self.primary_accent = color;
            }
            "cursor" => {
                self.secondary_accent = color;
            }
            "color0" | "color8" => {
                self.border_inactive = color;
            }
            "color1" => {
                self.status_overdue = color;
            }
            "color2" => {
                self.status_done = color;
            }
            "color3" => {
                self.status_pending = color;
            }
            "color5" => {
                self.tag = color;
            }
            "color15" => {
                self.value = color;
            }
            "foreground" => {
                self.label = color;
            }
            "selection_foreground" => {
                self.highlight = color;
            }
            "background" => {
                self.background = color;
            }
            _ => {}
        }
    }

    /// Guarantee every text-bearing color is readable against the background.
    ///
    /// Colors drawn too close to the background (low WCAG contrast) are swapped
    /// for the theme's foreground, which itself falls back to a safe black/white
    /// if it is also low-contrast. Only explicit RGB colors are adjusted.
    /// Text colors need a strict contrast ratio (4.0); decorative borders a
    /// lenient one (1.5) so subtle dim borders are preserved.
    fn enforce_contrast(&mut self) {
        // If the palette never supplied value/highlight colors, mirror the
        // palette's foreground/cursor so the fallback is always readable rather
        // than a hardcoded default. Only do this when a palette is actually in
        // effect (indicated by one of its RGB colors already being mapped).
        if matches!(self.label, Color::Rgb(..)) && !matches!(self.value, Color::Rgb(..)) {
            self.value = self.label;
        }
        if matches!(self.secondary_accent, Color::Rgb(..))
            && !matches!(self.highlight, Color::Rgb(..))
        {
            self.highlight = self.secondary_accent;
        }

        let safe = if relative_luminance(self.background) < 0.4 {
            Color::Rgb(0xff, 0xff, 0xff)
        } else {
            Color::Rgb(0x00, 0x00, 0x00)
        };
        let foreground = ensure_contrast(self.label, self.background, safe, 4.0);
        self.label = foreground;

        self.border_active = ensure_contrast(self.border_active, self.background, foreground, 1.5);
        self.border_inactive =
            ensure_contrast(self.border_inactive, self.background, foreground, 1.5);
        self.primary_accent =
            ensure_contrast(self.primary_accent, self.background, foreground, 4.0);
        self.secondary_accent =
            ensure_contrast(self.secondary_accent, self.background, foreground, 4.0);
        self.highlight = ensure_contrast(self.highlight, self.background, foreground, 4.0);
        self.status_done = ensure_contrast(self.status_done, self.background, foreground, 4.0);
        self.status_pending =
            ensure_contrast(self.status_pending, self.background, foreground, 4.0);
        self.status_overdue =
            ensure_contrast(self.status_overdue, self.background, foreground, 4.0);
        self.value = ensure_contrast(self.value, self.background, foreground, 4.0);
        self.tag = ensure_contrast(self.tag, self.background, foreground, 4.0);
    }
}

/// Return `color` if it has adequate contrast against `bg`, otherwise `fallback`.
fn ensure_contrast(color: Color, bg: Color, fallback: Color, min: f64) -> Color {
    if contrast_ratio(color, bg) >= min {
        color
    } else {
        fallback
    }
}

fn parse_hex_color(hex_str: &str) -> Option<Color> {
    let clean = hex_str.trim().trim_matches('"').trim_start_matches('#');
    if clean.len() == 6 {
        let r = u8::from_str_radix(&clean[0..2], 16).ok()?;
        let g = u8::from_str_radix(&clean[2..4], 16).ok()?;
        let b = u8::from_str_radix(&clean[4..6], 16).ok()?;
        Some(Color::Rgb(r, g, b))
    } else {
        None
    }
}

fn channel_luminance(c: u8) -> f64 {
    let c = c as f64 / 255.0;
    if c <= 0.03928 {
        c / 12.92
    } else {
        ((c + 0.055) / 1.055).powf(2.4)
    }
}

fn relative_luminance(color: Color) -> f64 {
    match color {
        Color::Rgb(r, g, b) => {
            0.2126 * channel_luminance(r)
                + 0.7152 * channel_luminance(g)
                + 0.0722 * channel_luminance(b)
        }
        Color::White => 1.0,
        Color::Black => 0.0,
        Color::Gray | Color::DarkGray => 0.36,
        _ => 0.5,
    }
}

fn contrast_ratio(a: Color, b: Color) -> f64 {
    let la = relative_luminance(a);
    let lb = relative_luminance(b);
    let (hi, lo) = if la >= lb { (la, lb) } else { (lb, la) };
    (hi + 0.05) / (lo + 0.05)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn theme_from_palette(palette: &[(&str, &str)]) -> Theme {
        let mut theme = Theme::default();
        for (key, val) in palette {
            let color = parse_hex_color(val).expect("valid hex");
            theme.apply(key, color);
        }
        theme.enforce_contrast();
        theme
    }

    #[test]
    fn test_parse_hex_color() {
        assert_eq!(
            parse_hex_color("#a9b1d6"),
            Some(Color::Rgb(0xa9, 0xb1, 0xd6))
        );
        assert_eq!(
            parse_hex_color("\"#7aa2f7\""),
            Some(Color::Rgb(0x7a, 0xa2, 0xf7))
        );
        assert_eq!(
            parse_hex_color("7aa2f7"),
            Some(Color::Rgb(0x7a, 0xa2, 0xf7))
        );
        assert_eq!(parse_hex_color("xyz"), None);
        assert_eq!(parse_hex_color("12345"), None);
    }

    #[test]
    fn test_theme_mapping_from_palette() {
        // Simulate a Tokyo Night style palette.
        let theme = theme_from_palette(&[
            ("accent", "#7aa2f7"),
            ("cursor", "#c0caf5"),
            ("foreground", "#a9b1d6"),
            ("background", "#1a1b26"),
            ("selection_foreground", "#c0caf5"),
            ("color0", "#32344a"),
            ("color1", "#f7768e"),
            ("color2", "#9ece6a"),
            ("color3", "#e0af68"),
            ("color5", "#ad8ee6"),
            ("color8", "#444b6a"),
            ("color15", "#acb0d0"),
        ]);

        assert_eq!(theme.label, Color::Rgb(0xa9, 0xb1, 0xd6));
        assert_eq!(theme.value, Color::Rgb(0xac, 0xb0, 0xd0));
        assert_eq!(theme.highlight, Color::Rgb(0xc0, 0xca, 0xf5));
        assert_eq!(theme.background, Color::Rgb(0x1a, 0x1b, 0x26));
        assert_eq!(theme.primary_accent, Color::Rgb(0x7a, 0xa2, 0xf7));
        assert_eq!(theme.secondary_accent, Color::Rgb(0xc0, 0xca, 0xf5));
        assert_eq!(theme.border_inactive, Color::Rgb(0x44, 0x4b, 0x6a));
        assert_eq!(theme.status_overdue, Color::Rgb(0xf7, 0x76, 0x8e));
        assert_eq!(theme.status_done, Color::Rgb(0x9e, 0xce, 0x6a));
        assert_eq!(theme.status_pending, Color::Rgb(0xe0, 0xaf, 0x68));
        assert_eq!(theme.tag, Color::Rgb(0xad, 0x8e, 0xe6));

        // Text colors must satisfy the strict contrast threshold.
        for color in [
            theme.label,
            theme.value,
            theme.highlight,
            theme.primary_accent,
            theme.secondary_accent,
            theme.status_overdue,
            theme.status_done,
            theme.status_pending,
            theme.tag,
        ] {
            assert!(contrast_ratio(color, theme.background) >= 4.0);
        }
        // Borders are decorative and only need to be faintly visible.
        assert!(contrast_ratio(theme.border_active, theme.background) >= 1.5);
        assert!(contrast_ratio(theme.border_inactive, theme.background) >= 1.5);
    }

    #[test]
    fn test_theme_mapping_without_extra_keys() {
        // A minimal palette missing color15/selection_foreground must still
        // resolve value/highlight to sensible fallbacks.
        let theme = theme_from_palette(&[
            ("foreground", "#a9b1d6"),
            ("background", "#1a1b26"),
            ("cursor", "#c0caf5"),
        ]);

        assert_eq!(theme.label, Color::Rgb(0xa9, 0xb1, 0xd6));
        assert_eq!(theme.value, theme.label);
        assert_eq!(theme.highlight, Color::Rgb(0xc0, 0xca, 0xf5));
    }

    #[test]
    fn test_contrast_guard_replaces_bg_matching_color() {
        // A "foreground" that exactly matches the background must be replaced
        // with a safe black/white instead.
        let theme = theme_from_palette(&[("foreground", "#111111"), ("background", "#111111")]);

        assert_eq!(theme.background, Color::Rgb(0x11, 0x11, 0x11));
        // Dark background -> safe fallback is white.
        assert_eq!(theme.label, Color::Rgb(0xff, 0xff, 0xff));
        assert!(contrast_ratio(theme.label, theme.background) >= 4.0);
    }

    #[test]
    fn test_contrast_guard_uses_foreground_fallback() {
        // border_inactive is near-invisible against the background; it should be
        // swapped for the (readable) foreground, not left as-is.
        let theme = theme_from_palette(&[
            ("foreground", "#a9b1d6"),
            ("background", "#1a1b26"),
            ("color0", "#1b1c2a"),
        ]);

        assert_eq!(theme.label, Color::Rgb(0xa9, 0xb1, 0xd6));
        assert_eq!(theme.border_inactive, theme.label);
    }

    #[test]
    fn test_contrast_guard_light_background() {
        // On a light background, a low-contrast dark foreground falls back to
        // black rather than white.
        let theme = theme_from_palette(&[("foreground", "#eeeeee"), ("background", "#eeeeee")]);

        assert_eq!(theme.background, Color::Rgb(0xee, 0xee, 0xee));
        assert_eq!(theme.label, Color::Rgb(0x00, 0x00, 0x00));
    }
}
