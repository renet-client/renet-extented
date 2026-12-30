//! Native DDNet Aero drawing primitives, icon buttons, and subtle badges for Config UI Editor.

use renet_graphics::{ColorRgba, Corners};
use renet_text::{DEFAULT_TEXT_COLOR, FontPreset, TEXTALIGN_MC, TEXTALIGN_ML};
use renet_ui::{BUTTONFLAG_LEFT, LabelProperties, UiCtx, UiId, UiRect};

pub const ICON_RENDER_FLAGS: u32 = renet_text::TEXT_RENDER_FLAG_ONLY_ADVANCE_WIDTH
    | renet_text::TEXT_RENDER_FLAG_NO_X_BEARING
    | renet_text::TEXT_RENDER_FLAG_NO_Y_BEARING
    | renet_text::TEXT_RENDER_FLAG_NO_PIXEL_ALIGNMENT
    | renet_text::TEXT_RENDER_FLAG_NO_OVERSIZE;

pub const SECTION_BG: ColorRgba = ColorRgba::new(0.0, 0.0, 0.0, 0.25);
pub const ROW_BG: ColorRgba = ColorRgba::new(1.0, 1.0, 1.0, 0.04);
pub const ROW_BG_ALT: ColorRgba = ColorRgba::new(1.0, 1.0, 1.0, 0.07);
pub const ROW_BG_SELECTED: ColorRgba = ColorRgba::new(1.0, 1.0, 1.0, 0.17);
pub const TEXT_MUTED: ColorRgba = ColorRgba::new(1.0, 1.0, 1.0, 0.62);
pub const TEXT_SUBTLE_MOD: ColorRgba = ColorRgba::new(1.0, 0.86, 0.55, 0.95);
pub const TEXT_SUBTLE_UNSAVED: ColorRgba = ColorRgba::new(0.68, 0.94, 0.78, 0.95);
pub const TEXT_SUBTLE_DANGER: ColorRgba = ColorRgba::new(1.0, 0.52, 0.52, 0.95);

/// Draws a DDNet Aero translucent button (`DoButton_Menu` feel) and returns `true` on click.
pub fn draw_aero_button(
    ui: &mut UiCtx<'_>,
    id: UiId,
    rect: &UiRect,
    label: &str,
    checked: bool,
    font_size: f32,
    corners: i32,
) -> bool {
    let mul = ui.ui.button_color_mul(id);
    let base_alpha = if checked { 0.34 } else { 0.15 };
    let color = ColorRgba::new(1.0, 1.0, 1.0, (base_alpha * mul).clamp(0.08, 0.55));
    rect.draw(ui.gfx, color, corners, 5.0);

    ui.text.set_text_color(if checked {
        DEFAULT_TEXT_COLOR
    } else {
        ColorRgba::new(1.0, 1.0, 1.0, 0.90)
    });
    let props = LabelProperties {
        max_width: (rect.w - 8.0).max(1.0),
        ellipsis_at_end: true,
        ..LabelProperties::default()
    };
    ui.do_label(rect, label, font_size, TEXTALIGN_MC, &props);
    ui.text.set_text_color(DEFAULT_TEXT_COLOR);
    ui.do_button_logic(id, i32::from(checked), rect, BUTTONFLAG_LEFT) != 0
}

/// Draws a compact DDNet Aero icon button with optional tooltip and active tint.
#[allow(clippy::too_many_arguments)]
pub fn draw_icon_button(
    ui: &mut UiCtx<'_>,
    id: UiId,
    rect: &UiRect,
    icon: &str,
    enabled: bool,
    checked: bool,
    fg_tint: Option<ColorRgba>,
    tooltip: Option<&str>,
) -> bool {
    let mul = if enabled { ui.ui.button_color_mul(id) } else { 0.5 };
    let bg_alpha = if !enabled {
        0.05
    } else if checked {
        (0.32 * mul).clamp(0.15, 0.52)
    } else {
        (0.14 * mul).clamp(0.08, 0.42)
    };
    rect.draw(ui.gfx, ColorRgba::new(1.0, 1.0, 1.0, bg_alpha), Corners::ALL, 5.0);

    let fg = if !enabled {
        ColorRgba::new(1.0, 1.0, 1.0, 0.28)
    } else if let Some(c) = fg_tint {
        c
    } else if checked {
        DEFAULT_TEXT_COLOR
    } else {
        ColorRgba::new(1.0, 1.0, 1.0, 0.88)
    };

    ui.text.set_font_preset(FontPreset::IconFont);
    ui.text.set_render_flags(ICON_RENDER_FLAGS);
    ui.text.set_text_color(fg);
    ui.do_label(
        rect,
        icon,
        (rect.h * 0.56).clamp(9.5, 13.0),
        TEXTALIGN_MC,
        &LabelProperties::default(),
    );
    ui.text.set_render_flags(0);
    ui.text.set_font_preset(FontPreset::DefaultFont);
    ui.text.set_text_color(DEFAULT_TEXT_COLOR);

    if let Some(tip) = tooltip {
        ui.do_tooltip(id, rect, tip, -1.0);
    }
    enabled && ui.do_button_logic(id, i32::from(checked), rect, BUTTONFLAG_LEFT) != 0
}

/// Draws a clean DDNet-style two-state toggle pill (`0: Off` / `1: On`).
pub fn draw_bool_toggle(
    ui: &mut UiCtx<'_>,
    id: UiId,
    rect: &UiRect,
    value: i32,
    on_label: &str,
    off_label: &str,
) -> Option<i32> {
    let is_on = value != 0;
    let mul = ui.ui.button_color_mul(id);
    let bg = if is_on {
        ColorRgba::new(1.0, 1.0, 1.0, (0.30 * mul).clamp(0.18, 0.50))
    } else {
        ColorRgba::new(0.0, 0.0, 0.0, 0.28)
    };
    rect.draw(ui.gfx, bg, Corners::ALL, 5.0);
    let label = if is_on { on_label } else { off_label };
    ui.text.set_text_color(if is_on {
        DEFAULT_TEXT_COLOR
    } else {
        TEXT_MUTED
    });
    ui.do_label(rect, label, 11.0, TEXTALIGN_MC, &LabelProperties::default());
    ui.text.set_text_color(DEFAULT_TEXT_COLOR);
    if ui.do_button_logic(id, i32::from(is_on), rect, BUTTONFLAG_LEFT) != 0 {
        Some(i32::from(!is_on))
    } else {
        None
    }
}

/// Draws a calm section heading inside an Aero panel.
pub fn draw_panel_heading(ui: &mut UiCtx<'_>, rect: &UiRect, text: &str) {
    ui.text.set_text_color(ColorRgba::new(1.0, 1.0, 1.0, 0.85));
    ui.do_label(
        rect,
        text,
        12.0,
        TEXTALIGN_ML,
        &LabelProperties {
            max_width: rect.w,
            ellipsis_at_end: true,
            ..LabelProperties::default()
        },
    );
    ui.text.set_text_color(DEFAULT_TEXT_COLOR);
}
