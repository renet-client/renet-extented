//! Customizable right-side HUD info panel replacing the default movement box.

use std::fmt::Write;

use renet_graphics::{ColorRgba, Corners, Graphics, QuadItem};
use renet_text::{DEFAULT_TEXT_COLOR, DEFAULT_TEXT_OUTLINE_COLOR, FontPreset, TextRender};
use renet_ui::color::{ColorHsla, hsl_to_rgb};
use renet_ui::font_icon;

use super::nameplates::{NAMEPLATE_PING_SIGNAL_BARS, nameplate_ping_signal_bars};
use crate::config::ExtentedConfig;

pub const DEFAULT_INFO_PANEL_ORDER: &str = "lrfpdcvaz";

pub const DEFAULT_INFO_PANEL_BG_COLOR: u32 = 0;
pub const DEFAULT_INFO_PANEL_BG_RGBA: ColorRgba = ColorRgba::new(0.0, 0.0, 0.0, 1.0);

pub const DEFAULT_INFO_PANEL_TEXT_COLOR: u32 = 255;
pub const DEFAULT_INFO_PANEL_TEXT_RGBA: ColorRgba = ColorRgba::new(1.0, 1.0, 1.0, 1.0);

// Packed HSLA (H=149, S=64, L=199): crisp cool slate-gray for labels.
pub const DEFAULT_INFO_PANEL_LABEL_COLOR: u32 = (149 << 16) | (64 << 8) | 199;
// Packed HSLA (H=142, S=220, L=155): vibrant cyan-blue accent strip.
pub const DEFAULT_INFO_PANEL_ACCENT_COLOR: u32 = (142 << 16) | (220 << 8) | 155;

pub const INFO_PANEL_ANCHOR_BOTTOM: i32 = 0;
pub const INFO_PANEL_ANCHOR_CENTER: i32 = 1;
pub const INFO_PANEL_ANCHOR_TOP: i32 = 2;

pub const INFO_PANEL_LABELS_SHORT: i32 = 0;
pub const INFO_PANEL_LABELS_FULL: i32 = 1;
pub const INFO_PANEL_LABELS_HIDDEN: i32 = 2;

pub const INFO_PANEL_FIT_OFF: i32 = 0;
pub const INFO_PANEL_FIT_WHEN_HIDDEN: i32 = 1;
pub const INFO_PANEL_FIT_ALWAYS: i32 = 2;

pub const INFO_PANEL_TZ_UTC: i32 = 0;
pub const INFO_PANEL_TZ_OFFSET: i32 = 1;

pub const INFO_PANEL_COORDS_SEPARATE: i32 = 0;
pub const INFO_PANEL_COORDS_SINGLE_LINE: i32 = 1;

pub const INFO_PANEL_ICONS_LEFT: i32 = 0;
pub const INFO_PANEL_ICONS_RIGHT: i32 = 1;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum InfoPanelGroup {
    Time,
    Network,
    Movement,
    Camera,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum InfoPanelIcon {
    Clock,
    Signal(i32),
    Font(&'static str),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum InfoPanelItem {
    LocalTime,
    RaceTime,
    Fps,
    Ping,
    Prediction,
    Position,
    Velocity,
    Angle,
    Zoom,
}

pub const ALL_INFO_PANEL_ITEMS: [InfoPanelItem; 9] = [
    InfoPanelItem::LocalTime,
    InfoPanelItem::RaceTime,
    InfoPanelItem::Fps,
    InfoPanelItem::Ping,
    InfoPanelItem::Prediction,
    InfoPanelItem::Position,
    InfoPanelItem::Velocity,
    InfoPanelItem::Angle,
    InfoPanelItem::Zoom,
];

impl InfoPanelItem {
    pub const fn code(self) -> char {
        match self {
            Self::LocalTime => 'l',
            Self::RaceTime => 'r',
            Self::Fps => 'f',
            Self::Ping => 'p',
            Self::Prediction => 'd',
            Self::Position => 'c',
            Self::Velocity => 'v',
            Self::Angle => 'a',
            Self::Zoom => 'z',
        }
    }

    pub const fn from_code(c: char) -> Option<Self> {
        match c {
            'l' => Some(Self::LocalTime),
            'r' => Some(Self::RaceTime),
            'f' => Some(Self::Fps),
            'p' => Some(Self::Ping),
            'd' => Some(Self::Prediction),
            'c' => Some(Self::Position),
            'v' => Some(Self::Velocity),
            'a' => Some(Self::Angle),
            'z' => Some(Self::Zoom),
            _ => None,
        }
    }

    pub const fn group(self) -> InfoPanelGroup {
        match self {
            Self::LocalTime | Self::RaceTime => InfoPanelGroup::Time,
            Self::Fps | Self::Ping | Self::Prediction => InfoPanelGroup::Network,
            Self::Position | Self::Velocity | Self::Angle => InfoPanelGroup::Movement,
            Self::Zoom => InfoPanelGroup::Camera,
        }
    }

    pub const fn label_key(self) -> &'static str {
        match self {
            Self::LocalTime => "Local time",
            Self::RaceTime => "Race time",
            Self::Fps => "FPS",
            Self::Ping => "Ping",
            Self::Prediction => "Prediction",
            Self::Position => "Position",
            Self::Velocity => "Velocity",
            Self::Angle => "Angle",
            Self::Zoom => "Zoom",
        }
    }

    pub const fn short_label_key(self) -> &'static str {
        match self {
            Self::LocalTime => "Time",
            Self::RaceTime => "Race",
            Self::Fps => "FPS",
            Self::Ping => "Ping",
            Self::Prediction => "Pred",
            Self::Position => "Pos",
            Self::Velocity => "Vel",
            Self::Angle => "Angle",
            Self::Zoom => "Zoom",
        }
    }

    pub const fn icon_kind(self, ping_ms: i32) -> InfoPanelIcon {
        match self {
            Self::LocalTime => InfoPanelIcon::Clock,
            Self::RaceTime => InfoPanelIcon::Font(font_icon::FLAG_CHECKERED),
            Self::Fps => InfoPanelIcon::Font(font_icon::FILM),
            Self::Ping => InfoPanelIcon::Signal(ping_ms),
            Self::Prediction => InfoPanelIcon::Font(font_icon::GEAR),
            Self::Position => InfoPanelIcon::Font(font_icon::MAP),
            Self::Velocity => InfoPanelIcon::Font(font_icon::FORWARD),
            Self::Angle => InfoPanelIcon::Font(font_icon::ARROW_ROTATE_RIGHT),
            Self::Zoom => InfoPanelIcon::Font(font_icon::MAGNIFYING_GLASS),
        }
    }

    pub fn is_enabled(self, cfg: &ExtentedConfig) -> bool {
        self.enabled_ref(cfg) != 0
    }

    pub fn enabled_mut(self, cfg: &mut ExtentedConfig) -> &mut i32 {
        match self {
            Self::LocalTime => &mut cfg.info_panel_show_local_time,
            Self::RaceTime => &mut cfg.info_panel_show_race_time,
            Self::Fps => &mut cfg.info_panel_show_fps,
            Self::Ping => &mut cfg.info_panel_show_ping,
            Self::Prediction => &mut cfg.info_panel_show_prediction,
            Self::Position => &mut cfg.info_panel_show_position,
            Self::Velocity => &mut cfg.info_panel_show_velocity,
            Self::Angle => &mut cfg.info_panel_show_angle,
            Self::Zoom => &mut cfg.info_panel_show_zoom,
        }
    }

    fn enabled_ref(self, cfg: &ExtentedConfig) -> i32 {
        match self {
            Self::LocalTime => cfg.info_panel_show_local_time,
            Self::RaceTime => cfg.info_panel_show_race_time,
            Self::Fps => cfg.info_panel_show_fps,
            Self::Ping => cfg.info_panel_show_ping,
            Self::Prediction => cfg.info_panel_show_prediction,
            Self::Position => cfg.info_panel_show_position,
            Self::Velocity => cfg.info_panel_show_velocity,
            Self::Angle => cfg.info_panel_show_angle,
            Self::Zoom => cfg.info_panel_show_zoom,
        }
    }
}

/// Converts packed `0x00HHSSLL` HSLA integer into RGBA with the given alpha.
pub fn unpack_hsla_color(packed: u32, alpha: f32) -> ColorRgba {
    let h = ((packed >> 16) & 0xFF) as f32 / 255.0;
    let s = ((packed >> 8) & 0xFF) as f32 / 255.0;
    let l = (packed & 0xFF) as f32 / 255.0;
    hsl_to_rgb(ColorHsla::new(h, s, l, alpha.clamp(0.0, 1.0)))
}

pub fn default_info_panel_label_rgba() -> ColorRgba {
    unpack_hsla_color(DEFAULT_INFO_PANEL_LABEL_COLOR, 1.0)
}

pub fn default_info_panel_accent_rgba() -> ColorRgba {
    unpack_hsla_color(DEFAULT_INFO_PANEL_ACCENT_COLOR, 1.0)
}

/// Formats a UTC offset in seconds as `UTC+X` / `UTC+X:XX` or `+XX:XX`.
pub fn format_utc_offset(offset_secs: i32, tz_format: i32) -> String {
    let sign = if offset_secs >= 0 { '+' } else { '-' };
    let abs_mins = (offset_secs.abs() + 30) / 60;
    let hours = abs_mins / 60;
    let mins = abs_mins % 60;
    if tz_format == INFO_PANEL_TZ_OFFSET {
        format!("{sign}{hours:02}:{mins:02}")
    } else if mins == 0 {
        format!("UTC{sign}{hours}")
    } else {
        format!("UTC{sign}{hours}:{mins:02}")
    }
}

/// Formats FPS string according to enabled `Cur` / `Avg` / `Max` toggles.
pub fn format_fps_value(cfg: &ExtentedConfig, cur: i32, avg: i32, max: i32) -> String {
    let mut parts = Vec::with_capacity(3);
    if cfg.info_panel_fps_cur != 0 {
        parts.push(cur.max(0).to_string());
    }
    if cfg.info_panel_fps_avg != 0 {
        parts.push(avg.max(0).to_string());
    }
    if cfg.info_panel_fps_max != 0 {
        parts.push(max.max(0).to_string());
    }
    if parts.is_empty() {
        "-".to_owned()
    } else {
        parts.join(" / ")
    }
}

/// Normalizes an order string so every valid item appears once and any missing
/// items are appended in default order.
pub fn normalize_info_panel_order(raw: &str) -> String {
    let mut out = String::with_capacity(ALL_INFO_PANEL_ITEMS.len());
    for ch in raw.chars() {
        let lower = ch.to_ascii_lowercase();
        if let Some(item) = InfoPanelItem::from_code(lower) {
            let code = item.code();
            if !out.contains(code) {
                out.push(code);
            }
        }
    }
    for item in ALL_INFO_PANEL_ITEMS {
        let code = item.code();
        if !out.contains(code) {
            out.push(code);
        }
    }
    out
}

pub fn decode_info_panel_order(raw: &str) -> Vec<InfoPanelItem> {
    normalize_info_panel_order(raw)
        .chars()
        .filter_map(InfoPanelItem::from_code)
        .collect()
}

/// Moves `item` up (`delta = -1`) or down (`delta = 1`) in the order string.
pub fn move_info_panel_item(raw: &str, item: InfoPanelItem, delta: isize) -> String {
    let mut items = decode_info_panel_order(raw);
    let Some(idx) = items.iter().position(|&cur| cur == item) else {
        return normalize_info_panel_order(raw);
    };
    let target = idx as isize + delta;
    if target < 0 || target >= items.len() as isize {
        return items.into_iter().map(InfoPanelItem::code).collect();
    }
    items.swap(idx, target as usize);
    items.into_iter().map(InfoPanelItem::code).collect()
}

/// Input snapshot used to populate rows for either live HUD or menu preview.
#[derive(Clone, Debug)]
pub struct InfoPanelSample {
    pub local_time: String,
    pub utc_offset_secs: i32,
    pub race_time: Option<(String, bool)>,
    pub fps_cur: i32,
    pub fps_avg: i32,
    pub fps_max: i32,
    pub ping: Option<(i32, ColorRgba)>,
    pub prediction_ms: i32,
    pub pos: Option<(f32, f32)>,
    pub vel: Option<((f32, ColorRgba), (f32, ColorRgba))>,
    pub angle: Option<f32>,
    pub zoom: f32,
}

impl InfoPanelSample {
    /// Representative values for the settings live preview.
    pub fn preview(use_12h: bool, show_seconds: bool) -> Self {
        let local_time = if use_12h {
            if show_seconds {
                "03:45:12 PM"
            } else {
                "03:45 PM"
            }
        } else if show_seconds {
            "15:45:12"
        } else {
            "15:45"
        };
        Self {
            local_time: local_time.to_owned(),
            utc_offset_secs: 2 * 3600,
            race_time: Some(("02:18".to_owned(), false)),
            fps_cur: 240,
            fps_avg: 236,
            fps_max: 258,
            ping: Some((28, ColorRgba::new(0.25, 1.0, 0.35, 1.0))),
            prediction_ms: 25,
            pos: Some((142.50, 38.25)),
            vel: Some((
                (14.80, ColorRgba::new(0.25, 1.0, 0.35, 1.0)),
                (-2.40, ColorRgba::new(1.0, 0.5, 0.5, 1.0)),
            )),
            angle: Some(45.00),
            zoom: 10.00,
        }
    }
}

/// One rendered line in the info panel card.
#[derive(Clone, Debug)]
pub struct InfoPanelRow {
    pub item: InfoPanelItem,
    pub divider_before: bool,
    pub icon: Option<InfoPanelIcon>,
    pub icon_color_override: Option<ColorRgba>,
    pub label: String,
    pub indent_prefix: Option<String>,
    pub value: String,
    pub value_color: ColorRgba,
}

/// Measured vertical geometry of one row relative to the card top.
#[derive(Clone, Copy, Debug)]
pub struct InfoPanelRowLayout {
    pub item: InfoPanelItem,
    pub divider_y: Option<f32>,
    pub y: f32,
    pub height: f32,
}

/// Formats DDNet console zoom value matching TClient (`ln(zoom * step^10) / ln(step)`).
pub fn camera_zoom_to_console_units(zoom: f32) -> f32 {
    let step = (30.0f64 * std::f64::consts::PI / 180.0).cos();
    let val = (f64::from(zoom.max(1e-4)) * step.powi(10)).ln() / step.ln();
    val as f32
}

pub fn build_info_panel_rows(
    cfg: &ExtentedConfig,
    sample: &InfoPanelSample,
    localize: impl Fn(&str) -> String,
) -> Vec<InfoPanelRow> {
    let text_alpha = cfg.info_panel_text_alpha.clamp(0, 100) as f32 / 100.0;
    let base_text = unpack_hsla_color(cfg.info_panel_text_color, text_alpha);
    let dynamic = cfg.info_panel_dynamic_colors != 0;
    let compact = cfg.info_panel_compact.clamp(0, 1) == INFO_PANEL_COORDS_SINGLE_LINE;
    let label_mode = cfg.info_panel_labels.clamp(0, 2);
    let dividers = cfg.info_panel_dividers != 0;

    let mut rows = Vec::new();
    let mut prev_group: Option<InfoPanelGroup> = None;

    for item in decode_info_panel_order(&cfg.info_panel_order) {
        if !item.is_enabled(cfg) {
            continue;
        }
        let start_len = rows.len();
        let ping_val = sample.ping.map(|(p, _)| p).unwrap_or(-1);
        let icon = Some(item.icon_kind(ping_val));
        let label_text = match label_mode {
            INFO_PANEL_LABELS_FULL => localize(item.label_key()),
            INFO_PANEL_LABELS_SHORT => localize(item.short_label_key()),
            _ => String::new(),
        };

        match item {
            InfoPanelItem::LocalTime => {
                let value = if cfg.info_panel_timezone != 0 {
                    format!(
                        "{} ({})",
                        sample.local_time,
                        format_utc_offset(sample.utc_offset_secs, cfg.info_panel_timezone_format)
                    )
                } else {
                    sample.local_time.clone()
                };
                rows.push(simple_row(item, icon, None, label_text, value, base_text));
            }
            InfoPanelItem::RaceTime => {
                if let Some((ref time, urgent)) = sample.race_time {
                    let color = if dynamic && urgent {
                        ColorRgba::new(1.0, 0.3, 0.3, text_alpha)
                    } else {
                        base_text
                    };
                    rows.push(simple_row(
                        item,
                        icon,
                        None,
                        label_text,
                        time.clone(),
                        color,
                    ));
                }
            }
            InfoPanelItem::Fps => rows.push(simple_row(
                item,
                icon,
                None,
                label_text,
                format_fps_value(cfg, sample.fps_cur, sample.fps_avg, sample.fps_max),
                base_text,
            )),
            InfoPanelItem::Ping => {
                if let Some((latency, ping_col)) = sample.ping {
                    let mut color = if dynamic { ping_col } else { base_text };
                    color.a = text_alpha;
                    let icon_col = dynamic.then_some(color);
                    let mut buf = String::new();
                    let _ = write!(buf, "{}", latency.max(0));
                    if cfg.info_panel_ping_ms != 0 {
                        buf.push_str(" ms");
                    }
                    rows.push(simple_row(item, icon, icon_col, label_text, buf, color));
                }
            }
            InfoPanelItem::Prediction => {
                let mut buf = String::new();
                let _ = write!(buf, "{}", sample.prediction_ms.max(0));
                if cfg.info_panel_pred_ms != 0 {
                    buf.push_str(" ms");
                }
                rows.push(simple_row(item, icon, None, label_text, buf, base_text));
            }
            InfoPanelItem::Position => {
                if let Some((px, py)) = sample.pos {
                    if compact {
                        rows.push(simple_row(
                            item,
                            icon,
                            None,
                            label_text,
                            format!("{px:.2}, {py:.2}"),
                            base_text,
                        ));
                    } else {
                        push_xy_rows(
                            &mut rows,
                            item,
                            icon,
                            &label_text,
                            (format!("{px:.2}"), base_text),
                            (format!("{py:.2}"), base_text),
                        );
                    }
                }
            }
            InfoPanelItem::Velocity => {
                if let Some(((vx, mut cx), (vy, mut cy))) = sample.vel {
                    if !dynamic {
                        cx = base_text;
                        cy = base_text;
                    } else {
                        cx.a = text_alpha;
                        cy.a = text_alpha;
                    }
                    if compact {
                        rows.push(simple_row(
                            item,
                            icon,
                            None,
                            label_text,
                            format!("{vx:+.2}, {vy:+.2}"),
                            cx,
                        ));
                    } else {
                        push_xy_rows(
                            &mut rows,
                            item,
                            icon,
                            &label_text,
                            (format!("{vx:.2}"), cx),
                            (format!("{vy:.2}"), cy),
                        );
                    }
                }
            }
            InfoPanelItem::Angle => {
                if let Some(angle) = sample.angle {
                    rows.push(simple_row(
                        item,
                        icon,
                        None,
                        label_text,
                        format!("{angle:.2}\u{00B0}"),
                        base_text,
                    ));
                }
            }
            InfoPanelItem::Zoom => rows.push(simple_row(
                item,
                icon,
                None,
                label_text,
                format!("{:.2}", sample.zoom),
                base_text,
            )),
        }

        if rows.len() > start_len {
            let group = item.group();
            if dividers && prev_group.is_some_and(|prev| prev != group) {
                rows[start_len].divider_before = true;
            }
            prev_group = Some(group);
        }
    }
    rows
}

fn simple_row(
    item: InfoPanelItem,
    icon: Option<InfoPanelIcon>,
    icon_color_override: Option<ColorRgba>,
    label: String,
    value: String,
    value_color: ColorRgba,
) -> InfoPanelRow {
    InfoPanelRow {
        item,
        divider_before: false,
        icon,
        icon_color_override,
        label,
        indent_prefix: None,
        value,
        value_color,
    }
}

fn push_xy_rows(
    rows: &mut Vec<InfoPanelRow>,
    item: InfoPanelItem,
    icon: Option<InfoPanelIcon>,
    prefix: &str,
    x: (String, ColorRgba),
    y: (String, ColorRgba),
) {
    let (x_label, indent_prefix) = if prefix.is_empty() {
        ("X".to_owned(), None)
    } else {
        (format!("{prefix} X"), Some(format!("{prefix} ")))
    };
    rows.push(InfoPanelRow {
        item,
        divider_before: false,
        icon,
        icon_color_override: None,
        label: x_label,
        indent_prefix: None,
        value: x.0,
        value_color: x.1,
    });
    rows.push(InfoPanelRow {
        item,
        divider_before: false,
        icon: None,
        icon_color_override: None,
        label: "Y".to_owned(),
        indent_prefix,
        value: y.0,
        value_color: y.1,
    });
}

fn info_panel_row_needed_width(
    icon_w: f32,
    icons_right: bool,
    left_pad: f32,
    pad_x: f32,
    gap: f32,
    indent_w: f32,
    text_w: f32,
    val_w: f32,
) -> f32 {
    let left_w = if icons_right { 0.0 } else { icon_w } + indent_w + text_w;
    let right_w = val_w + if icons_right { icon_w } else { 0.0 };
    left_pad + left_w + if left_w > 0.0 { gap } else { 0.0 } + right_w + pad_x
}

/// Computes `(width, height)` in the target coordinate space for `rows`.
pub fn measure_info_panel_card(
    gfx: &mut Graphics,
    text: &mut TextRender,
    cfg: &ExtentedConfig,
    rows: &[InfoPanelRow],
    scale: f32,
) -> (f32, f32) {
    if rows.is_empty() {
        return (0.0, 0.0);
    }
    let font_size = (cfg.info_panel_font_size.clamp(45, 100) as f32 / 10.0) * scale;
    let line_h = font_size * 1.35;
    let divider_gap = 4.0 * scale;
    let pad_y = 3.0 * scale;
    let pad_x = 4.0 * scale;
    let left_pad = if cfg.info_panel_accent != 0 {
        5.5 * scale
    } else {
        pad_x
    };
    let show_icons = cfg.info_panel_icons != 0;
    let icons_right = cfg.info_panel_icons_position == INFO_PANEL_ICONS_RIGHT;
    let icon_w = if show_icons { font_size * 1.3 } else { 0.0 };
    let gap = 4.0 * scale;
    let collapse = match cfg.info_panel_fit_width.clamp(0, 2) {
        INFO_PANEL_FIT_ALWAYS => true,
        INFO_PANEL_FIT_WHEN_HIDDEN => cfg.info_panel_labels == INFO_PANEL_LABELS_HIDDEN,
        _ => false,
    };

    let mut min_w = if collapse {
        0.0
    } else {
        cfg.info_panel_width.clamp(55, 140) as f32 * scale
    };
    let mut divider_count = 0usize;
    for row in rows {
        if row.divider_before {
            divider_count += 1;
        }
        let indent_w = row
            .indent_prefix
            .as_deref()
            .map(|p| text.text_width(gfx, font_size, p, None, -1.0, 0))
            .unwrap_or(0.0);
        let text_w = if row.label.is_empty() {
            0.0
        } else {
            text.text_width(gfx, font_size, &row.label, None, -1.0, 0)
        };
        let val_w = text.text_width(gfx, font_size, &row.value, None, -1.0, 0);
        let needed = info_panel_row_needed_width(
            icon_w,
            icons_right,
            left_pad,
            pad_x,
            gap,
            indent_w,
            text_w,
            val_w,
        );
        min_w = min_w.max(needed);
    }

    let height = pad_y * 2.0 + rows.len() as f32 * line_h + divider_count as f32 * divider_gap;
    (min_w, height)
}

/// Computes per-row Y offsets and heights for both rendering and hit-testing.
pub fn compute_info_panel_row_layout(
    cfg: &ExtentedConfig,
    rows: &[InfoPanelRow],
    card_y: f32,
    scale: f32,
) -> Vec<InfoPanelRowLayout> {
    let font_size = (cfg.info_panel_font_size.clamp(45, 100) as f32 / 10.0) * scale;
    let line_h = font_size * 1.35;
    let divider_gap = 4.0 * scale;
    let pad_y = 3.0 * scale;

    let mut out = Vec::with_capacity(rows.len());
    let mut cursor_y = card_y + pad_y;
    for row in rows {
        let divider_y = if row.divider_before {
            let line_y = cursor_y + divider_gap * 0.45;
            cursor_y += divider_gap;
            Some(line_y)
        } else {
            None
        };
        out.push(InfoPanelRowLayout {
            item: row.item,
            divider_y,
            y: cursor_y,
            height: line_h,
        });
        cursor_y += line_h;
    }
    out
}

/// Draws the styled card backdrop and optional left accent strip.
#[allow(clippy::too_many_arguments)]
pub fn render_info_panel_backdrop(
    gfx: &mut Graphics,
    cfg: &ExtentedConfig,
    x: f32,
    y: f32,
    width: f32,
    height: f32,
    scale: f32,
    corners: i32,
) {
    let bg_alpha = cfg.info_panel_bg_alpha.clamp(0, 100) as f32 / 100.0;
    let text_alpha = cfg.info_panel_text_alpha.clamp(0, 100) as f32 / 100.0;
    let rounding = cfg.info_panel_rounding.clamp(0, 10) as f32 * scale;
    let bg_color = unpack_hsla_color(cfg.info_panel_bg_color, bg_alpha);
    let accent_color = unpack_hsla_color(cfg.info_panel_accent_color, (text_alpha + 0.15).min(1.0));

    gfx.draw_rect(x, y, width, height, bg_color, corners, rounding);

    if cfg.info_panel_accent != 0 {
        let bar_w = (2.0 * scale).max(1.5);
        let bar_pad_y = (rounding * 0.45).max(2.5 * scale).min(height * 0.35);
        let bar_h = (height - bar_pad_y * 2.0).max(2.0);
        gfx.draw_rect(
            x + 1.5 * scale,
            y + bar_pad_y,
            bar_w,
            bar_h,
            accent_color,
            Corners::ALL,
            bar_w * 0.5,
        );
    }
}

/// Draws a single row (without divider) at `slot_y`, with optional alpha and X shift.
#[allow(clippy::too_many_arguments)]
pub fn render_info_panel_row(
    gfx: &mut Graphics,
    text: &mut TextRender,
    cfg: &ExtentedConfig,
    row: &InfoPanelRow,
    card_x: f32,
    slot_y: f32,
    card_width: f32,
    scale: f32,
    x_shift: f32,
    alpha_mul: f32,
) {
    let bg_alpha = cfg.info_panel_bg_alpha.clamp(0, 100) as f32 / 100.0;
    let text_alpha = (cfg.info_panel_text_alpha.clamp(0, 100) as f32 / 100.0) * alpha_mul;
    let bg_color = unpack_hsla_color(cfg.info_panel_bg_color, bg_alpha);
    let label_color = unpack_hsla_color(cfg.info_panel_label_color, text_alpha);
    let accent_color = unpack_hsla_color(cfg.info_panel_accent_color, (text_alpha + 0.15).min(1.0));
    let font_size = (cfg.info_panel_font_size.clamp(45, 100) as f32 / 10.0) * scale;
    let line_h = font_size * 1.35;
    let pad_x = 4.0 * scale;
    let left_pad = if cfg.info_panel_accent != 0 {
        5.5 * scale
    } else {
        pad_x
    };
    let show_icons = cfg.info_panel_icons != 0;
    let icons_right = cfg.info_panel_icons_position == INFO_PANEL_ICONS_RIGHT;
    let icon_w = if show_icons { font_size * 1.3 } else { 0.0 };
    let box_size = font_size * 0.92;
    let outline = ColorRgba::new(0.0, 0.0, 0.0, 0.55 * text_alpha);
    let row_y = slot_y + (line_h - font_size) * 0.5;

    text.set_text_outline_color(outline);
    if show_icons && let Some(icon) = row.icon {
        let mut icon_color = row.icon_color_override.unwrap_or_else(|| {
            if cfg.info_panel_accent != 0 {
                accent_color
            } else {
                label_color
            }
        });
        icon_color.a *= alpha_mul;
        let icon_x = if icons_right {
            card_x + card_width - pad_x - box_size
        } else {
            card_x + left_pad + x_shift
        };
        render_row_icon(
            gfx,
            text,
            icon,
            icon_x,
            row_y,
            font_size,
            icon_color,
            bg_color,
            text_alpha,
            icons_right,
        );
    }

    if !row.label.is_empty() {
        let indent_w = row
            .indent_prefix
            .as_deref()
            .map(|p| text.text_width(gfx, font_size, p, None, -1.0, 0))
            .unwrap_or(0.0);
        let left_icon_w = if icons_right { 0.0 } else { icon_w };
        text.set_font_preset(FontPreset::DefaultFont);
        text.set_text_color(label_color);
        text.text(
            gfx,
            card_x + left_pad + left_icon_w + indent_w + x_shift,
            row_y,
            font_size,
            &row.label,
            -1.0,
        );
    }

    let val_w = text.text_width(gfx, font_size, &row.value, None, -1.0, 0);
    let right_icon_w = if icons_right { icon_w } else { 0.0 };
    let mut val_color = row.value_color;
    val_color.a *= alpha_mul;
    text.set_font_preset(FontPreset::DefaultFont);
    text.set_text_color(val_color);
    text.text(
        gfx,
        card_x + card_width - pad_x - right_icon_w - val_w,
        row_y,
        font_size,
        &row.value,
        -1.0,
    );

    text.set_font_preset(FontPreset::DefaultFont);
    text.set_text_color(DEFAULT_TEXT_COLOR);
    text.set_text_outline_color(DEFAULT_TEXT_OUTLINE_COLOR);
}

/// Renders the styled info panel card at `(x, y)` with measured `(width, height)`.
#[allow(clippy::too_many_arguments)]
pub fn render_info_panel_card(
    gfx: &mut Graphics,
    text: &mut TextRender,
    cfg: &ExtentedConfig,
    rows: &[InfoPanelRow],
    x: f32,
    y: f32,
    width: f32,
    height: f32,
    scale: f32,
    corners: i32,
) {
    if rows.is_empty() || width <= 0.0 || height <= 0.0 {
        return;
    }

    render_info_panel_backdrop(gfx, cfg, x, y, width, height, scale, corners);

    let text_alpha = cfg.info_panel_text_alpha.clamp(0, 100) as f32 / 100.0;
    let label_color = unpack_hsla_color(cfg.info_panel_label_color, text_alpha);
    let divider_color = ColorRgba::new(label_color.r, label_color.g, label_color.b, 0.22 * text_alpha);
    let pad_x = 4.0 * scale;
    let left_pad = if cfg.info_panel_accent != 0 {
        5.5 * scale
    } else {
        pad_x
    };
    let line_h_px = (0.75 * scale).max(1.0);
    let layout = compute_info_panel_row_layout(cfg, rows, y, scale);

    for (row, geom) in rows.iter().zip(layout.iter()) {
        if let Some(div_y) = geom.divider_y {
            gfx.draw_rect(
                x + left_pad,
                div_y,
                (width - left_pad - pad_x).max(1.0),
                line_h_px,
                divider_color,
                Corners::NONE,
                0.0,
            );
        }
        render_info_panel_row(gfx, text, cfg, row, x, geom.y, width, scale, 0.0, 1.0);
    }
}

#[allow(clippy::too_many_arguments)]
fn render_row_icon(
    gfx: &mut Graphics,
    text: &mut TextRender,
    icon: InfoPanelIcon,
    x: f32,
    y: f32,
    font_size: f32,
    icon_color: ColorRgba,
    bg_color: ColorRgba,
    text_alpha: f32,
    center_glyph: bool,
) {
    let box_size = font_size * 0.92;
    let top_y = y + (font_size - box_size) * 0.55;
    match icon {
        InfoPanelIcon::Clock => {
            let r = box_size * 0.45;
            let cx = x + box_size * 0.5;
            let cy = top_y + box_size * 0.5;
            let inner = ColorRgba::new(
                bg_color.r,
                bg_color.g,
                bg_color.b,
                (bg_color.a + 0.35).min(0.95),
            );
            let t = (font_size * 0.12).max(0.8);
            gfx.texture_clear();
            gfx.quads_begin();
            gfx.set_color(icon_color);
            gfx.draw_circle(cx, cy, r, 16);
            gfx.set_color(inner);
            gfx.draw_circle(cx, cy, r * 0.72, 16);
            gfx.set_color(icon_color);
            gfx.quads_draw_tl(&[
                QuadItem::new(cx - t * 0.5, cy - r * 0.52, t, r * 0.55),
                QuadItem::new(cx - t * 0.5, cy - t * 0.5, r * 0.48, t),
            ]);
            gfx.quads_end();
        }
        InfoPanelIcon::Signal(ping) => {
            let bars = NAMEPLATE_PING_SIGNAL_BARS;
            let active = nameplate_ping_signal_bars(ping);
            let gap = (box_size * 0.12).max(0.6);
            let bar_w = ((box_size - gap * (bars - 1) as f32) / bars as f32).max(0.8);
            let bottom = top_y + box_size;
            let inactive = ColorRgba::new(0.6, 0.6, 0.6, 0.3 * text_alpha);
            gfx.texture_clear();
            gfx.quads_begin();
            for i in 0..bars {
                let bar_h = box_size * ((i + 1) as f32 / bars as f32);
                let bx = x + i as f32 * (bar_w + gap);
                let by = bottom - bar_h;
                gfx.set_color(if i < active { icon_color } else { inactive });
                gfx.quads_draw_tl(&[QuadItem::new(bx, by, bar_w, bar_h)]);
            }
            gfx.quads_end();
        }
        InfoPanelIcon::Font(glyph) => {
            let icon_font_size = font_size * 0.88;
            let gx = if center_glyph {
                let gw = text.text_width(gfx, icon_font_size, glyph, None, -1.0, 0);
                x + (box_size - gw) * 0.5
            } else {
                x
            };
            text.set_font_preset(FontPreset::IconFont);
            text.set_text_color(icon_color);
            text.text(gfx, gx, y, icon_font_size, glyph, -1.0);
            text.set_font_preset(FontPreset::DefaultFont);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn order_normalization_and_reordering_stay_consistent() {
        assert_eq!(normalize_info_panel_order(""), DEFAULT_INFO_PANEL_ORDER);
        assert_eq!(normalize_info_panel_order("p f z x p"), "pfzlrdcva");
        let moved = move_info_panel_item(DEFAULT_INFO_PANEL_ORDER, InfoPanelItem::Ping, -1);
        assert_eq!(moved, "lrpfdcvaz");
        let unchanged =
            move_info_panel_item(DEFAULT_INFO_PANEL_ORDER, InfoPanelItem::LocalTime, -1);
        assert_eq!(unchanged, DEFAULT_INFO_PANEL_ORDER);
    }

    #[test]
    fn timezone_fps_and_ms_formatting_respect_settings() {
        assert_eq!(format_utc_offset(2 * 3600, INFO_PANEL_TZ_UTC), "UTC+2");
        assert_eq!(
            format_utc_offset(5 * 3600 + 1800, INFO_PANEL_TZ_UTC),
            "UTC+5:30"
        );
        assert_eq!(format_utc_offset(-3 * 3600, INFO_PANEL_TZ_OFFSET), "-03:00");

        let mut cfg = ExtentedConfig::default();
        assert_eq!(format_fps_value(&cfg, 240, 235, 260), "240");
        cfg.info_panel_fps_avg = 1;
        assert_eq!(format_fps_value(&cfg, 240, 235, 260), "240 / 235");
        cfg.info_panel_fps_max = 1;
        assert_eq!(format_fps_value(&cfg, 240, 235, 260), "240 / 235 / 260");
        cfg.info_panel_fps_cur = 0;
        assert_eq!(format_fps_value(&cfg, 240, 235, 260), "235 / 260");

        cfg.info_panel_timezone = 1;
        cfg.info_panel_ping_ms = 0;
        cfg.info_panel_pred_ms = 0;
        cfg.info_panel_show_prediction = 1;
        let sample = InfoPanelSample::preview(false, false);
        let rows = build_info_panel_rows(&cfg, &sample, str::to_owned);
        assert_eq!(rows[0].value, "15:45 (UTC+2)");
        assert_eq!(rows[3].value, "28");
        assert_eq!(rows[4].value, "25");
    }

    #[test]
    fn build_rows_groups_xy_and_marks_group_dividers() {
        let mut cfg = ExtentedConfig::default();
        cfg.info_panel = 1;
        cfg.info_panel_dividers = 1;
        cfg.info_panel_compact = INFO_PANEL_COORDS_SINGLE_LINE;
        let sample = InfoPanelSample::preview(false, false);
        let rows = build_info_panel_rows(&cfg, &sample, str::to_owned);
        assert_eq!(rows.len(), 8);
        assert!(!rows[0].divider_before);
        assert!(!rows[1].divider_before);
        assert!(rows[2].divider_before);
        assert!(!rows[3].divider_before);
        assert!(rows[4].divider_before);
        assert!(rows[7].divider_before);
        assert_eq!(rows[4].label, "Pos");
        assert_eq!(rows[4].value, "142.50, 38.25");

        cfg.info_panel_compact = INFO_PANEL_COORDS_SEPARATE;
        let separate = build_info_panel_rows(&cfg, &sample, str::to_owned);
        assert_eq!(separate.len(), 10);
        assert_eq!(separate[4].label, "Pos X");
        assert!(separate[4].icon.is_some());
        assert_eq!(separate[5].label, "Y");
        assert_eq!(separate[5].indent_prefix.as_deref(), Some("Pos "));
        assert!(separate[5].icon.is_none());
    }

    #[test]
    fn zoom_conversion_matches_tclient_step() {
        let step = (30.0f32 * std::f32::consts::PI / 180.0).cos();
        assert!((camera_zoom_to_console_units(1.0) - 10.0).abs() < 1e-4);
        assert!((camera_zoom_to_console_units(step) - 11.0).abs() < 1e-4);
    }

    #[test]
    fn right_side_icons_preserve_width_and_hidden_label_padding() {
        let left_with_label = info_panel_row_needed_width(10.0, false, 4.0, 4.0, 4.0, 0.0, 24.0, 30.0);
        let right_with_label = info_panel_row_needed_width(10.0, true, 4.0, 4.0, 4.0, 0.0, 24.0, 30.0);
        assert!((left_with_label - right_with_label).abs() < 1e-5);

        let left_hidden = info_panel_row_needed_width(10.0, false, 4.0, 4.0, 4.0, 0.0, 0.0, 30.0);
        let right_hidden = info_panel_row_needed_width(10.0, true, 4.0, 4.0, 4.0, 0.0, 0.0, 30.0);
        assert!((left_hidden - (4.0 + 10.0 + 4.0 + 30.0 + 4.0)).abs() < 1e-5);
        assert!((right_hidden - (4.0 + 30.0 + 10.0 + 4.0)).abs() < 1e-5);
    }
}
