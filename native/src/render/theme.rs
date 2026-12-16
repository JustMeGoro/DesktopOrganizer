use crate::core::models::AppearanceSettings;
use windows::Win32::Graphics::Direct2D::Common::D2D1_COLOR_F;

#[derive(Debug, Clone, Copy)]
pub struct Rgba {
    pub r: f32,
    pub g: f32,
    pub b: f32,
    pub a: f32,
}

impl Rgba {
    pub const TRANSPARENT: Rgba = Rgba { r: 0.0, g: 0.0, b: 0.0, a: 0.0 };
    pub const WHITE: Rgba = Rgba { r: 1.0, g: 1.0, b: 1.0, a: 1.0 };

    pub fn from_u8(r: u8, g: u8, b: u8, a: f32) -> Self {
        Self {
            r: r as f32 / 255.0,
            g: g as f32 / 255.0,
            b: b as f32 / 255.0,
            a: a.clamp(0.0, 1.0),
        }
    }

    pub fn with_alpha(self, a: f32) -> Self {
        Self { a: a.clamp(0.0, 1.0), ..self }
    }

    pub fn to_d2d(self) -> D2D1_COLOR_F {
        D2D1_COLOR_F {
            r: self.r,
            g: self.g,
            b: self.b,
            a: self.a,
        }
    }
}

pub fn parse_hex_color(hex: &str, fallback: (u8, u8, u8)) -> (u8, u8, u8) {
    let cleaned = hex.trim().trim_start_matches('#');
    if cleaned.len() == 3 {
        let mut chars = cleaned.chars();
        if let (Some(c0), Some(c1), Some(c2)) = (chars.next(), chars.next(), chars.next()) {
            let r = u8::from_str_radix(&format!("{c0}{c0}"), 16);
            let g = u8::from_str_radix(&format!("{c1}{c1}"), 16);
            let b = u8::from_str_radix(&format!("{c2}{c2}"), 16);
            if let (Ok(r), Ok(g), Ok(b)) = (r, g, b) {
                return (r, g, b);
            }
        }
    } else if cleaned.len() == 6 {
        let r = u8::from_str_radix(&cleaned[0..2], 16);
        let g = u8::from_str_radix(&cleaned[2..4], 16);
        let b = u8::from_str_radix(&cleaned[4..6], 16);
        if let (Ok(r), Ok(g), Ok(b)) = (r, g, b) {
            return (r, g, b);
        }
    }
    fallback
}

pub fn parse_hex_rgba(hex: &str, alpha: f32, fallback: (u8, u8, u8)) -> Rgba {
    let (r, g, b) = parse_hex_color(hex, fallback);
    Rgba::from_u8(r, g, b, alpha)
}

pub fn format_hex_color((r, g, b): (u8, u8, u8)) -> String {
    format!("#{:02x}{:02x}{:02x}", r, g, b)
}

/// Converts `(r, g, b)` in `0..=255` to `(h: 0..360, s: 0..1, l: 0..1)`.
pub fn rgb_to_hsl((r, g, b): (u8, u8, u8)) -> (f32, f32, f32) {
    let rf = r as f32 / 255.0;
    let gf = g as f32 / 255.0;
    let bf = b as f32 / 255.0;
    let max = rf.max(gf).max(bf);
    let min = rf.min(gf).min(bf);
    let l = (max + min) * 0.5;
    let d = max - min;
    if d < 1e-5 {
        return (0.0, 0.0, l);
    }
    let s = if l > 0.5 {
        d / (2.0 - max - min)
    } else {
        d / (max + min)
    };
    let mut h = if (max - rf).abs() < 1e-5 {
        (gf - bf) / d + if gf < bf { 6.0 } else { 0.0 }
    } else if (max - gf).abs() < 1e-5 {
        (bf - rf) / d + 2.0
    } else {
        (rf - gf) / d + 4.0
    };
    h *= 60.0;
    (h.rem_euclid(360.0), s.clamp(0.0, 1.0), l.clamp(0.0, 1.0))
}

/// Converts `(h: 0..360, s: 0..1, l: 0..1)` to `(r, g, b)` in `0..=255`.
pub fn hsl_to_rgb(h: f32, s: f32, l: f32) -> (u8, u8, u8) {
    let h = h.rem_euclid(360.0);
    let s = s.clamp(0.0, 1.0);
    let l = l.clamp(0.0, 1.0);
    let c = (1.0 - (2.0 * l - 1.0).abs()) * s;
    let x = c * (1.0 - ((h / 60.0) % 2.0 - 1.0).abs());
    let m = l - c * 0.5;
    let (r1, g1, b1) = match (h / 60.0) as i32 {
        0 => (c, x, 0.0),
        1 => (x, c, 0.0),
        2 => (0.0, c, x),
        3 => (0.0, x, c),
        4 => (x, 0.0, c),
        _ => (c, 0.0, x),
    };
    (
        ((r1 + m) * 255.0).round().clamp(0.0, 255.0) as u8,
        ((g1 + m) * 255.0).round().clamp(0.0, 255.0) as u8,
        ((b1 + m) * 255.0).round().clamp(0.0, 255.0) as u8,
    )
}

fn relative_luminance((r, g, b): (u8, u8, u8)) -> f64 {
    (0.299 * r as f64 + 0.587 * g as f64 + 0.114 * b as f64) / 255.0
}

#[derive(Debug, Clone, Copy)]
pub struct ResolvedTheme {
    pub bg_top: Rgba,
    pub bg_bottom: Rgba,
    pub bg_angle_deg: f32,
    pub border: Rgba,
    pub border_hover: Rgba,
    pub highlight: Rgba,
    pub header_top: Rgba,
    pub header_divider: Rgba,
    pub text_primary: Rgba,
    pub text_secondary: Rgba,
    pub text_muted: Rgba,
    pub card_bg: Rgba,
    pub card_bg_hover: Rgba,
    pub card_border: Rgba,
    pub input_bg: Rgba,
    pub accent: Rgba,
    pub radius: f32,
    pub icon_size: f32,
    pub font_base: f32,
    pub font_label: f32,
    pub grid_cell_min: f32,
    pub grid_gap: f32,
    pub show_accent_dot: bool,
    pub minimal_header: bool,
    pub is_light: bool,
}

impl ResolvedTheme {
    pub fn from_settings(s: &AppearanceSettings) -> Self {
        let fill = s.opacity.clamp(0.0, 1.0);
        let effective = if fill <= 0.0 {
            0.0
        } else if fill >= 1.0 {
            1.0
        } else {
            fill.powf(2.15)
        };

        let top_ratio = 0.88 + 0.12 * fill;
        let alpha_top = (effective * top_ratio) as f32;
        let alpha_bottom = effective as f32;
        let highlight_scale = if fill <= 0.005 {
            0.0
        } else {
            (fill * 1.35).min(1.0) as f32
        };

        let border_alpha: f32 = match s.border_style.as_str() {
            "subtle" => 0.09,
            "strong" => 0.34,
            _ => 0.18,
        };

        let mut is_light = false;
        let (bg_top, bg_bottom, bg_angle_deg, border, highlight) = match s.theme.as_str() {
            "custom" => {
                let c1 = parse_hex_color(&s.custom_color_1, (59, 130, 246));
                let is_solid = s.custom_fill_mode == "solid";
                let c2 = if is_solid {
                    c1
                } else {
                    parse_hex_color(&s.custom_color_2, (139, 92, 246))
                };
                let angle = if is_solid {
                    165.0
                } else {
                    (s.custom_gradient_angle.min(360)) as f32
                };
                let avg_lum = if is_solid {
                    relative_luminance(c1)
                } else {
                    (relative_luminance(c1) + relative_luminance(c2)) * 0.5
                };
                is_light = match s.custom_text_mode.as_str() {
                    "dark" => true,
                    "light" => false,
                    _ => avg_lum > 0.62 && fill >= 0.35,
                };
                let a = effective as f32;
                let (b_col, h_col) = if is_light {
                    (
                        Rgba::from_u8(255, 255, 255, (border_alpha + 0.28 * fill as f32).min(0.85)),
                        Rgba::from_u8(255, 255, 255, 0.65 * highlight_scale),
                    )
                } else {
                    (
                        Rgba::from_u8(255, 255, 255, border_alpha),
                        Rgba::from_u8(255, 255, 255, 0.22 * highlight_scale),
                    )
                };
                (
                    Rgba::from_u8(c1.0, c1.1, c1.2, a),
                    Rgba::from_u8(c2.0, c2.1, c2.2, a),
                    angle,
                    b_col,
                    h_col,
                )
            }
            "light" => {
                is_light = fill >= 0.35;
                (
                    Rgba::from_u8(244, 246, 250, alpha_top),
                    Rgba::from_u8(220, 226, 236, alpha_bottom),
                    165.0,
                    Rgba::from_u8(255, 255, 255, (border_alpha + 0.32 * fill as f32).min(0.85)),
                    Rgba::from_u8(255, 255, 255, 0.72 * highlight_scale),
                )
            }
            "dark" => (
                Rgba::from_u8(30, 30, 36, alpha_top),
                Rgba::from_u8(16, 16, 20, alpha_bottom),
                165.0,
                Rgba::from_u8(255, 255, 255, border_alpha),
                Rgba::from_u8(255, 255, 255, 0.16 * highlight_scale),
            ),
            "blue" => (
                Rgba::from_u8(36, 52, 82, alpha_top),
                Rgba::from_u8(20, 30, 50, alpha_bottom),
                165.0,
                Rgba::from_u8(186, 220, 255, border_alpha),
                Rgba::from_u8(224, 242, 254, 0.22 * highlight_scale),
            ),
            _ => (
                Rgba::from_u8(98, 100, 108, alpha_top),
                Rgba::from_u8(66, 68, 76, alpha_bottom),
                165.0,
                Rgba::from_u8(255, 255, 255, border_alpha),
                Rgba::from_u8(255, 255, 255, 0.24 * highlight_scale),
            ),
        };

        let (text_primary, text_secondary, text_muted, card_bg, card_bg_hover, card_border, input_bg) =
            if is_light {
                (
                    Rgba::from_u8(15, 23, 42, 0.95),
                    Rgba::from_u8(30, 41, 59, 0.82),
                    Rgba::from_u8(51, 65, 85, 0.65),
                    Rgba::from_u8(15, 23, 42, 0.06),
                    Rgba::from_u8(15, 23, 42, 0.12),
                    Rgba::from_u8(15, 23, 42, 0.12),
                    Rgba::from_u8(15, 23, 42, 0.08),
                )
            } else {
                (
                    Rgba::from_u8(255, 255, 255, 0.96),
                    Rgba::from_u8(236, 238, 246, 0.82),
                    Rgba::from_u8(212, 216, 228, 0.62),
                    Rgba::from_u8(255, 255, 255, 0.075),
                    Rgba::from_u8(255, 255, 255, 0.145),
                    Rgba::from_u8(255, 255, 255, 0.12),
                    Rgba::from_u8(0, 0, 0, 0.22),
                )
            };

        let minimal_header = s.header_style == "minimal" || fill <= 0.005;
        let (header_top, header_divider) = if minimal_header {
            (
                Rgba::TRANSPARENT,
                if s.header_style == "minimal" {
                    Rgba::TRANSPARENT
                } else {
                    Rgba::from_u8(255, 255, 255, 0.05)
                },
            )
        } else if is_light {
            (
                Rgba::from_u8(255, 255, 255, 0.08 * highlight_scale),
                Rgba::from_u8(15, 23, 42, 0.09),
            )
        } else {
            (
                Rgba::from_u8(255, 255, 255, 0.06 * highlight_scale),
                Rgba::from_u8(255, 255, 255, 0.04 + 0.04 * fill as f32),
            )
        };

        let (font_base, font_label) = match s.font_scale.as_str() {
            "small" => (11.5, 10.0),
            "large" => (14.0, 12.0),
            _ => (12.5, 11.0),
        };
        let (grid_cell_min, grid_gap) = match s.grid_density.as_str() {
            "compact" => (64.0, 4.0),
            "spacious" => (92.0, 12.0),
            _ => (76.0, 8.0),
        };

        Self {
            bg_top,
            bg_bottom,
            bg_angle_deg,
            border,
            border_hover: Rgba::from_u8(255, 255, 255, (border.a + 0.12).min(0.85)),
            highlight,
            header_top,
            header_divider,
            text_primary,
            text_secondary,
            text_muted,
            card_bg,
            card_bg_hover,
            card_border,
            input_bg,
            accent: parse_hex_rgba(&s.accent_color, 1.0, (161, 161, 170)),
            radius: s.corner_radius.clamp(4, 22) as f32,
            icon_size: s.icon_size.clamp(24, 52) as f32,
            font_base,
            font_label,
            grid_cell_min,
            grid_gap,
            show_accent_dot: s.show_accent_dot,
            minimal_header,
            is_light,
        }
    }
}
