//! Shared layout, section boxes, and tooltip-enforced widgets for `Extented` UI.

use renet_graphics::{ColorRgba, Corners, Vec2};
use renet_text::{TEXTALIGN_MC, TEXTALIGN_ML};
use renet_ui::{
    BUTTONFLAG_LEFT, BUTTONFLAG_NONE, ButtonContainer, DropDownState, LINEAR_SCROLLBAR_SCALE,
    LabelProperties, LineInput, ScrollRegion, UiCtx, UiId, UiRect, font_icon,
};

use super::ExtentedUiHost;
use crate::commands::{CommandHint, format_command_tooltip};

pub const ROW_HEIGHT: f32 = 20.0;
pub(super) const HEADING_HEIGHT: f32 = 22.0;
const HEADING_FONT_SIZE: f32 = 18.0;
pub(super) const HEADING_GAP: f32 = 6.0;
pub(super) const ROW_GAP: f32 = 5.0;
pub(super) const BOX_PAD_X: f32 = 10.0;
pub(super) const BOX_PAD_Y: f32 = 8.0;
pub(super) const SECTION_GAP: f32 = 14.0;
pub(super) const COLUMN_GAP: f32 = 22.0;
pub const VULKAN_ONLY_OPENGL_NOTICE: &str =
    "Unavailable on OpenGL, select Vulkan in graphics settings.";
pub const OPENGL_QUALITY_WARNING: &str =
    "With OpenGL enabled, this effect has reduced visual quality compared to Vulkan. Select Vulkan in graphics settings for full shader effects.";
pub const OPENGL_CURSOR_LEGACY_WARNING: &str =
    "OpenGL uses the legacy cursor effects. Select Vulkan in graphics settings for the new shader cursor effects.";

#[derive(Default)]
pub(super) struct SectionBoxOptions<'a> {
    pub red: bool,
    pub help: Option<SectionBoxHelp<'a>>,
    pub help_link: Option<(&'a str, &'a str)>,
}

pub(super) struct SectionBoxHelp<'a> {
    pub button: &'a renet_ui::ButtonContainer,
    pub text: &'a str,
}

impl SectionBoxOptions<'_> {
    fn background_color(&self) -> ColorRgba {
        let red_channel = if self.red { 0.5 } else { 0.0 };
        ColorRgba::new(red_channel, 0.0, 0.0, 0.25)
    }
}

struct SectionBoxLayout {
    box_rect: UiRect,
    heading: UiRect,
    help: Option<UiRect>,
    content: UiRect,
}

/// Persistent IDs for an extended slider row (track + hoverable label).
pub struct ExtSliderState {
    pub slider: UiId,
    pub label: UiId,
}

impl Default for ExtSliderState {
    fn default() -> Self {
        Self {
            slider: UiId::new_unique(),
            label: UiId::new_unique(),
        }
    }
}

/// Persistent state for an extended dropdown selector (dropdown + hoverable label).
pub struct ExtDropDownState {
    pub drop_down: DropDownState,
    pub label: UiId,
}

impl Default for ExtDropDownState {
    fn default() -> Self {
        Self {
            drop_down: DropDownState::default(),
            label: UiId::new_unique(),
        }
    }
}

/// Persistent state for an extended color picker row.
pub struct ExtColorPickerState {
    pub reset_id: UiId,
    pub value_id: UiId,
    pub label: UiId,
}

impl Default for ExtColorPickerState {
    fn default() -> Self {
        Self {
            reset_id: UiId::new_unique(),
            value_id: UiId::new_unique(),
            label: UiId::new_unique(),
        }
    }
}

/// Persistent state for an extended text input row (line input + hoverable label).
pub struct ExtEditBoxState {
    pub input: LineInput,
    pub label: UiId,
}

impl ExtEditBoxState {
    pub fn with_capacity(max_bytes: usize) -> Self {
        Self {
            input: LineInput::with_size(max_bytes),
            label: UiId::new_unique(),
        }
    }
}

impl Default for ExtEditBoxState {
    fn default() -> Self {
        Self::with_capacity(256)
    }
}

/// Orientation of a two-option [`ext_toggle_selector`] control.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum ToggleSelectorLayout {
    #[default]
    Horizontal,
    Vertical,
}

/// Persistent IDs and animation state for a two-option toggle selector.
pub struct ExtToggleSelectorState {
    pub label: UiId,
    pub option_ids: [UiId; 2],
    anim_pos: f32,
    initialized: bool,
    hover: [f32; 2],
}

impl Default for ExtToggleSelectorState {
    fn default() -> Self {
        Self {
            label: UiId::new_unique(),
            option_ids: [UiId::new_unique(), UiId::new_unique()],
            anim_pos: 0.0,
            initialized: false,
            hover: [0.0; 2],
        }
    }
}

/// Draws a TClient-style rounded section block and returns `(content_rect, clipped)`.
pub(super) fn begin_section_box(
    ui: &mut UiCtx<'_>,
    scroll: &mut ScrollRegion,
    col: &mut UiRect,
    title: &str,
    num_rows: usize,
    options: SectionBoxOptions<'_>,
    host: &mut dyn ExtentedUiHost,
) -> (UiRect, bool) {
    let layout = section_box_layout(col, num_rows, &options);
    scroll.add_rect(&layout.box_rect, false);
    if scroll.rect_clipped(&layout.box_rect) {
        return (UiRect::default(), true);
    }

    layout
        .box_rect
        .draw(ui.gfx, options.background_color(), Corners::ALL, 10.0);
    render_section_heading(ui, title, &layout, options.help, options.help_link, host);
    (layout.content, false)
}

#[allow(dead_code)]
pub(super) fn vulkan_only_section_rows(supports_vulkan_fx: bool, vulkan_rows: usize) -> usize {
    if supports_vulkan_fx {
        vulkan_rows
    } else {
        2
    }
}

/// Renders a Vulkan-only section block, or replaces its contents on OpenGL
/// with a localized notice asking the user to select Vulkan.
#[allow(dead_code)]
pub(super) fn begin_vulkan_only_section_box(
    ui: &mut UiCtx<'_>,
    scroll: &mut ScrollRegion,
    col: &mut UiRect,
    title: &str,
    vulkan_rows: usize,
    options: SectionBoxOptions<'_>,
    host: &mut dyn ExtentedUiHost,
) -> Option<UiRect> {
    let supports_vulkan_fx = ui.gfx.supports_vulkan_fx();
    let rows = vulkan_only_section_rows(supports_vulkan_fx, vulkan_rows);
    let (content, clipped) = begin_section_box(ui, scroll, col, title, rows, options, host);
    if clipped {
        return None;
    }
    if supports_vulkan_fx {
        return Some(content);
    }
    let notice = host.localize(VULKAN_ONLY_OPENGL_NOTICE);
    let props = LabelProperties {
        max_width: content.w,
        ..LabelProperties::default()
    };
    ui.do_label(&content, &notice, 12.0, TEXTALIGN_ML, &props);
    None
}

/// Renders a standard section block that shows an OpenGL visual quality warning
/// behind the `?` help button whenever OpenGL is active.
#[allow(dead_code)]
pub(super) fn begin_opengl_warn_section_box(
    ui: &mut UiCtx<'_>,
    scroll: &mut ScrollRegion,
    col: &mut UiRect,
    title: &str,
    num_rows: usize,
    help_button: &ButtonContainer,
    host: &mut dyn ExtentedUiHost,
) -> (UiRect, bool) {
    begin_opengl_warn_section_box_with(
        ui,
        scroll,
        col,
        title,
        num_rows,
        help_button,
        OPENGL_QUALITY_WARNING,
        host,
    )
}

pub(super) fn begin_opengl_warn_section_box_with(
    ui: &mut UiCtx<'_>,
    scroll: &mut ScrollRegion,
    col: &mut UiRect,
    title: &str,
    num_rows: usize,
    help_button: &ButtonContainer,
    warning_key: &str,
    host: &mut dyn ExtentedUiHost,
) -> (UiRect, bool) {
    let warn = (!ui.gfx.supports_vulkan_fx()).then(|| host.localize(warning_key));
    let options = SectionBoxOptions {
        help: warn.as_deref().map(|text| SectionBoxHelp {
            button: help_button,
            text,
        }),
        ..SectionBoxOptions::default()
    };
    begin_section_box(ui, scroll, col, title, num_rows, options, host)
}

fn section_box_layout(
    col: &mut UiRect,
    num_rows: usize,
    options: &SectionBoxOptions<'_>,
) -> SectionBoxLayout {
    let rows_h = if num_rows == 0 {
        0.0
    } else {
        num_rows as f32 * ROW_HEIGHT + (num_rows - 1) as f32 * ROW_GAP
    };
    let box_h = HEADING_HEIGHT + HEADING_GAP + rows_h + BOX_PAD_Y * 2.0;
    let (box_rect, rest) = col.h_split_top(box_h);
    *col = rest.h_split_top(SECTION_GAP).1;

    let inner = box_rect.margin_xy(Vec2::new(BOX_PAD_X, BOX_PAD_Y));
    let (heading, rest) = inner.h_split_top(HEADING_HEIGHT);
    let (heading, help) = if options.help.is_some() {
        let (heading, help) = heading.v_split_right(HEADING_FONT_SIZE);
        let help = help.h_margin((HEADING_HEIGHT - HEADING_FONT_SIZE) / 2.0);
        (heading.v_split_right(HEADING_GAP).0, Some(help))
    } else {
        (heading, None)
    };
    SectionBoxLayout {
        box_rect,
        heading,
        help,
        content: rest.h_split_top(HEADING_GAP).1,
    }
}

fn render_section_heading(
    ui: &mut UiCtx<'_>,
    title: &str,
    layout: &SectionBoxLayout,
    help: Option<SectionBoxHelp<'_>>,
    help_link: Option<(&str, &str)>,
    host: &mut dyn ExtentedUiHost,
) {
    let mut props = LabelProperties::default();
    if help.is_some() {
        props.max_width = layout.heading.w;
        props.stop_at_end = true;
    }
    ui.do_label(
        &layout.heading,
        title,
        HEADING_FONT_SIZE,
        TEXTALIGN_ML,
        &props,
    );
    if let (Some(help), Some(help_rect)) = (help, layout.help)
        && ui.do_button_font_icon(
            help.button,
            font_icon::QUESTION,
            0,
            &help_rect,
            BUTTONFLAG_LEFT,
            Corners::ALL,
            true,
            None,
        ) != 0
    {
        let button = host.localize("OK");
        if let Some((link_label, url)) = help_link {
            host.show_message_with_link(ui, title, help.text, &button, link_label, url);
        } else {
            host.show_message(ui, title, help.text, &button);
        }
    }
}

pub(super) fn next_row(area: &mut UiRect) -> UiRect {
    next_rows(area, 1)
}

#[allow(dead_code)]
pub(super) fn next_rows(area: &mut UiRect, count: usize) -> UiRect {
    let rows_h = if count == 0 {
        0.0
    } else {
        count as f32 * ROW_HEIGHT + (count - 1) as f32 * ROW_GAP
    };
    let (block, rest) = area.h_split_top(rows_h);
    *area = rest.h_split_top(ROW_GAP).1;
    block
}

/// Renders an extended checkbox with a mandatory console command tooltip.
#[allow(clippy::too_many_arguments)]
pub fn ext_checkbox<'a>(
    ui: &mut UiCtx<'_>,
    host: &dyn ExtentedUiHost,
    id: UiId,
    text: &str,
    value: &mut i32,
    rect: &UiRect,
    line_size: f32,
    cmd: impl Into<CommandHint<'a>>,
) -> bool {
    let mut row = *rect;
    let clicked = host.checkbox(ui, id, text, value, &mut row, line_size);
    let tip = format_command_tooltip(cmd.into(), |k| host.localize(k));
    ui.do_tooltip(id, rect, &tip, -1.0);
    clicked
}

/// Returns the default integer value for a slider command (extended or proxied DDNet var).
fn default_slider_value(cmd_name: &str) -> Option<i32> {
    if let Some(v) = crate::config::ExtentedConfig::default_int_for_command(cmd_name) {
        return Some(v);
    }
    match cmd_name {
        "cl_prediction_margin" => Some(10),
        "cl_antiping_limit" => Some(0),
        "cl_antiping_percent" => Some(100),
        _ => None,
    }
}

/// Renders an extended integer slider with a mandatory console command tooltip.
#[allow(clippy::too_many_arguments)]
pub fn ext_slider<'a>(
    ui: &mut UiCtx<'_>,
    host: &dyn ExtentedUiHost,
    state: &ExtSliderState,
    value: &mut i32,
    rect: &UiRect,
    label: &str,
    min: i32,
    max: i32,
    flags: u32,
    suffix: &str,
    cmd: impl Into<CommandHint<'a>>,
) -> bool {
    let hint = cmd.into();
    let changed = if let Some(default_val) = default_slider_value(hint.name) {
        ui.do_scrollbar_option_with_reset(
            state.slider,
            value,
            rect,
            label,
            min,
            max,
            default_val,
            &LINEAR_SCROLLBAR_SCALE,
            flags,
            suffix,
        )
    } else {
        ui.do_scrollbar_option(
            state.slider,
            value,
            rect,
            label,
            min,
            max,
            &LINEAR_SCROLLBAR_SCALE,
            flags,
            suffix,
        )
    };
    let (label_rect, _) = rect.v_split_mid(rect.w.min(10.0).min(rect.w * 0.05));
    let tip = format_command_tooltip(hint, |k| host.localize(k));
    ui.do_button_logic(state.label, 0, &label_rect, BUTTONFLAG_NONE);
    ui.do_tooltip(state.label, &label_rect, &tip, -1.0);
    let reset_id = ui.ui.scrollbar_reset_id(state.slider);
    if !ui.ui.check_active_item(state.slider) && ui.ui.hot_item() != Some(reset_id) {
        ui.do_tooltip(state.slider, rect, &tip, -1.0);
    }
    changed
}

/// Renders a two-option animated segmented toggle selector with command tooltip.
#[allow(clippy::too_many_arguments)]
pub fn ext_toggle_selector<'a>(
    ui: &mut UiCtx<'_>,
    host: &dyn ExtentedUiHost,
    state: &mut ExtToggleSelectorState,
    rect: &UiRect,
    label: &str,
    value: &mut i32,
    options: [&str; 2],
    layout: ToggleSelectorLayout,
    cmd: impl Into<CommandHint<'a>>,
) -> bool {
    let active = usize::from(*value != 0);
    let target = active as f32;
    if !state.initialized {
        state.anim_pos = target;
        state.initialized = true;
    }

    let dt = ui.client.render_frame_time().clamp(0.0, 0.05);
    let smooth = 1.0 - (-20.0 * dt).exp();
    state.anim_pos += (target - state.anim_pos) * smooth;

    let (lbl_rect, track_rect, opt_rects) = compute_toggle_selector_geometry(rect, layout);
    ui.do_label(&lbl_rect, label, 13.0, TEXTALIGN_ML, &LabelProperties::default());

    track_rect.draw(ui.gfx, ColorRgba::new(0.0, 0.0, 0.0, 0.28), Corners::ALL, 5.0);

    let mouse = ui.ui.mouse_pos();
    let mut changed = false;
    for i in 0..2 {
        let hot = opt_rects[i].inside(mouse);
        state.hover[i] += (if hot { 1.0 } else { 0.0 } - state.hover[i]) * smooth;
        if i != active && state.hover[i] > 0.01 {
            opt_rects[i].draw(
                ui.gfx,
                ColorRgba::new(1.0, 1.0, 1.0, 0.14 * state.hover[i]),
                Corners::ALL,
                4.0,
            );
        }
    }

    let pill_x = opt_rects[0].x + (opt_rects[1].x - opt_rects[0].x) * state.anim_pos;
    let pill = UiRect::new(pill_x, opt_rects[0].y, opt_rects[0].w, opt_rects[0].h);
    pill.draw(
        ui.gfx,
        ColorRgba::new(1.0, 1.0, 1.0, 0.26 + 0.06 * state.hover[active]),
        Corners::ALL,
        4.0,
    );

    let tip = format_command_tooltip(cmd.into(), |k| host.localize(k));
    ui.do_button_logic(state.label, 0, &lbl_rect, BUTTONFLAG_NONE);
    ui.do_tooltip(state.label, &lbl_rect, &tip, -1.0);

    for i in 0..2 {
        let alpha = if i == active {
            1.0
        } else {
            0.55 + 0.30 * state.hover[i]
        };
        ui.text.set_text_color(ColorRgba::new(1.0, 1.0, 1.0, alpha));
        let props = LabelProperties {
            max_width: (opt_rects[i].w - 6.0).max(1.0),
            stop_at_end: true,
            ..LabelProperties::default()
        };
        ui.do_label(&opt_rects[i], options[i], 12.0, TEXTALIGN_MC, &props);
        ui.do_tooltip(state.option_ids[i], &opt_rects[i], &tip, -1.0);
        if ui.do_button_logic(
            state.option_ids[i],
            i32::from(active == i),
            &opt_rects[i],
            BUTTONFLAG_LEFT,
        ) != 0
            && *value != i as i32
        {
            *value = i as i32;
            changed = true;
        }
    }
    ui.text.set_text_color(ColorRgba::new(1.0, 1.0, 1.0, 1.0));
    changed
}

fn compute_toggle_selector_geometry(
    rect: &UiRect,
    layout: ToggleSelectorLayout,
) -> (UiRect, UiRect, [UiRect; 2]) {
    let (lbl_rect, track_rect) = match layout {
        ToggleSelectorLayout::Horizontal => {
            let lbl_w = 120.0f32.min(rect.w * 0.44);
            rect.v_split_left(lbl_w)
        }
        ToggleSelectorLayout::Vertical => {
            let (lbl, rest) = rect.h_split_top(ROW_HEIGHT);
            (lbl, rest.h_split_top(ROW_GAP).1)
        }
    };
    let inner = track_rect.margin(2.0);
    let seg_gap = 2.0;
    let seg_w = ((inner.w - seg_gap) * 0.5).max(1.0);
    let opt0 = UiRect::new(inner.x, inner.y, seg_w, inner.h);
    let opt1 = UiRect::new(inner.x + seg_w + seg_gap, inner.y, seg_w, inner.h);
    (lbl_rect, track_rect, [opt0, opt1])
}

/// Renders an extended dropdown selector with a mandatory console command tooltip.
#[allow(clippy::too_many_arguments)]
pub fn ext_dropdown<'a>(
    ui: &mut UiCtx<'_>,
    host: &dyn ExtentedUiHost,
    state: &mut ExtDropDownState,
    rect: &UiRect,
    label: &str,
    cur_selection: i32,
    options: &[&str],
    cmd: impl Into<CommandHint<'a>>,
) -> i32 {
    let (lbl_rect, drop_rect) = rect.v_split_left(120.0);
    ui.do_label(&lbl_rect, label, 13.0, TEXTALIGN_ML, &LabelProperties::default());
    let selected = ui.do_drop_down(&drop_rect, cur_selection, options, &mut state.drop_down);
    let tip = format_command_tooltip(cmd.into(), |k| host.localize(k));
    ui.do_button_logic(state.label, 0, &lbl_rect, BUTTONFLAG_NONE);
    ui.do_tooltip(state.label, &lbl_rect, &tip, -1.0);
    ui.do_tooltip(state.drop_down.button_container.id(), &drop_rect, &tip, -1.0);
    selected
}

/// Renders an extended text input box with a mandatory console command tooltip.
#[allow(clippy::too_many_arguments)]
pub fn ext_edit_box<'a>(
    ui: &mut UiCtx<'_>,
    host: &dyn ExtentedUiHost,
    state: &ExtEditBoxState,
    rect: &UiRect,
    label: &str,
    value: &mut String,
    corners: i32,
    cmd: impl Into<CommandHint<'a>>,
) -> bool {
    let (lbl_rect, edit_rect) = rect.v_split_left(120.0);
    ui.do_label(&lbl_rect, label, 13.0, TEXTALIGN_ML, &LabelProperties::default());
    if !state.input.is_active() && &*state.input.string() != value.as_str() {
        state.input.set(value);
    }
    let changed = ui.do_edit_box(&state.input, &edit_rect, 13.0, corners, &[]);
    if changed {
        *value = state.input.string().to_owned();
    }
    let tip = format_command_tooltip(cmd.into(), |k| host.localize(k));
    ui.do_button_logic(state.label, 0, &lbl_rect, BUTTONFLAG_NONE);
    ui.do_tooltip(state.label, &lbl_rect, &tip, -1.0);
    ui.do_tooltip(state.input.id(), &edit_rect, &tip, -1.0);
    changed
}

/// Renders an extended color picker with reset button and command tooltip.
#[allow(clippy::too_many_arguments)]
pub fn ext_color_picker<'a>(
    ui: &mut UiCtx<'_>,
    host: &mut dyn ExtentedUiHost,
    state: &ExtColorPickerState,
    rect: &UiRect,
    label: &str,
    value: &mut u32,
    default_color: ColorRgba,
    cmd: impl Into<CommandHint<'a>>,
) -> bool {
    ext_color_picker_inner(ui, host, state, rect, label, value, default_color, false, cmd)
}

/// Renders an extended color picker with alpha channel support.
#[allow(clippy::too_many_arguments)]
pub fn ext_color_picker_alpha<'a>(
    ui: &mut UiCtx<'_>,
    host: &mut dyn ExtentedUiHost,
    state: &ExtColorPickerState,
    rect: &UiRect,
    label: &str,
    value: &mut u32,
    default_color: ColorRgba,
    cmd: impl Into<CommandHint<'a>>,
) -> bool {
    ext_color_picker_inner(ui, host, state, rect, label, value, default_color, true, cmd)
}

#[allow(clippy::too_many_arguments)]
fn ext_color_picker_inner<'a>(
    ui: &mut UiCtx<'_>,
    host: &mut dyn ExtentedUiHost,
    state: &ExtColorPickerState,
    rect: &UiRect,
    label: &str,
    value: &mut u32,
    default_color: ColorRgba,
    alpha: bool,
    cmd: impl Into<CommandHint<'a>>,
) -> bool {
    let prev = *value;
    host.color_picker_line(
        ui,
        state.reset_id,
        state.value_id,
        rect,
        label,
        value,
        default_color,
        alpha,
    );
    let (left_area, _) = rect.v_split_right(60.0 + 8.0 + rect.h + 8.0);
    let tip = format_command_tooltip(cmd.into(), |k| host.localize(k));
    ui.do_button_logic(state.label, 0, &left_area, BUTTONFLAG_NONE);
    ui.do_tooltip(state.label, &left_area, &tip, -1.0);
    ui.do_tooltip(state.value_id, rect, &tip, -1.0);
    *value != prev
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn toggle_selector_geometry_supports_horizontal_and_vertical() {
        let h_rect = UiRect::new(10.0, 20.0, 300.0, ROW_HEIGHT);
        let (h_lbl, h_track, h_opts) =
            compute_toggle_selector_geometry(&h_rect, ToggleSelectorLayout::Horizontal);
        assert_eq!(h_lbl, UiRect::new(10.0, 20.0, 120.0, ROW_HEIGHT));
        assert_eq!(h_track, UiRect::new(130.0, 20.0, 180.0, ROW_HEIGHT));
        assert_eq!(h_opts[0].h, ROW_HEIGHT - 4.0);
        assert!((h_opts[0].w - h_opts[1].w).abs() < 1e-4);
        assert!(h_opts[1].x > h_opts[0].x + h_opts[0].w);

        let v_h = ROW_HEIGHT * 2.0 + ROW_GAP;
        let v_rect = UiRect::new(10.0, 20.0, 300.0, v_h);
        let (v_lbl, v_track, v_opts) =
            compute_toggle_selector_geometry(&v_rect, ToggleSelectorLayout::Vertical);
        assert_eq!(v_lbl, UiRect::new(10.0, 20.0, 300.0, ROW_HEIGHT));
        assert_eq!(
            v_track,
            UiRect::new(10.0, 20.0 + ROW_HEIGHT + ROW_GAP, 300.0, ROW_HEIGHT)
        );
        assert_eq!(v_opts[0].y, v_track.y + 2.0);
        assert!((v_opts[0].w - v_opts[1].w).abs() < 1e-4);
    }

    #[test]
    fn section_box_defaults_keep_black_translucent_background() {
        let options = SectionBoxOptions::default();
        assert!(!options.red);
        assert!(options.help.is_none());
        assert_eq!(
            options.background_color(),
            ColorRgba::new(0.0, 0.0, 0.0, 0.25),
        );
    }

    #[test]
    fn section_box_red_background_preserves_opacity() {
        let options = SectionBoxOptions {
            red: true,
            ..SectionBoxOptions::default()
        };
        assert_eq!(
            options.background_color(),
            ColorRgba::new(0.5, 0.0, 0.0, 0.25),
        );
    }

    #[test]
    fn section_box_help_reserves_heading_width() {
        let button = renet_ui::ButtonContainer::new();
        let options = SectionBoxOptions {
            help: Some(SectionBoxHelp {
                button: &button,
                text: "help",
            }),
            ..SectionBoxOptions::default()
        };
        let mut plain_column = UiRect::new(20.0, 30.0, 320.0, 600.0);
        let mut help_column = plain_column;
        let plain = section_box_layout(&mut plain_column, 4, &SectionBoxOptions::default());
        let layout = section_box_layout(&mut help_column, 4, &options);
        let help = layout.help.expect("help button");
        assert_eq!(layout.heading.x, plain.heading.x);
        assert_eq!(layout.heading.y, plain.heading.y);
        assert_eq!(layout.heading.h, plain.heading.h);
        assert_eq!(
            layout.heading.w,
            plain.heading.w - HEADING_FONT_SIZE - HEADING_GAP,
        );
        assert_eq!(help.x, layout.heading.x + layout.heading.w + HEADING_GAP);
        assert_eq!(help.x + help.w, plain.heading.x + plain.heading.w);
    }

    #[test]
    fn section_box_help_matches_heading_font_size_and_center() {
        let button = renet_ui::ButtonContainer::new();
        let options = SectionBoxOptions {
            help: Some(SectionBoxHelp {
                button: &button,
                text: "help",
            }),
            ..SectionBoxOptions::default()
        };
        let mut column = UiRect::new(20.0, 30.0, 160.0, 600.0);
        let layout = section_box_layout(&mut column, 4, &options);
        let help = layout.help.expect("help button");
        assert_eq!(help.w, 18.0);
        assert_eq!(help.h, HEADING_FONT_SIZE);
        assert_eq!(help.center().y, layout.heading.center().y);
        assert!(help.y >= layout.heading.y);
        assert!(help.y + help.h <= layout.heading.y + layout.heading.h);
    }

    #[test]
    fn section_box_options_keep_content_and_box_geometry() {
        let button = renet_ui::ButtonContainer::new();
        for (num_rows, box_height, content_height) in
            [(0, 44.0, 0.0), (1, 64.0, 20.0), (4, 139.0, 95.0)]
        {
            for (red, has_help) in [(false, false), (true, false), (false, true), (true, true)] {
                let options = SectionBoxOptions {
                    red,
                    help: has_help.then_some(SectionBoxHelp {
                        button: &button,
                        text: "help",
                    }),
                    ..SectionBoxOptions::default()
                };
                let mut column = UiRect::new(10.0, 20.0, 320.0, 1000.0);
                let layout = section_box_layout(&mut column, num_rows, &options);
                assert_eq!(layout.box_rect, UiRect::new(10.0, 20.0, 320.0, box_height));
                assert_eq!(
                    layout.content,
                    UiRect::new(20.0, 56.0, 300.0, content_height)
                );
                assert_eq!(
                    column,
                    UiRect::new(10.0, 34.0 + box_height, 320.0, 986.0 - box_height),
                );
                assert_eq!(layout.help.is_some(), has_help);
            }
        }
    }

    #[test]
    fn vulkan_only_section_uses_two_row_notice_when_unavailable() {
        assert_eq!(
            VULKAN_ONLY_OPENGL_NOTICE,
            "Unavailable on OpenGL, select Vulkan in graphics settings."
        );
        assert!(OPENGL_QUALITY_WARNING.contains("OpenGL"));
        assert!(OPENGL_QUALITY_WARNING.contains("Vulkan"));
        assert_eq!(vulkan_only_section_rows(true, 6), 6);
        assert_eq!(vulkan_only_section_rows(false, 6), 2);
    }
}
