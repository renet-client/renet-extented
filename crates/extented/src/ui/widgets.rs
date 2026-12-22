//! Shared layout, section boxes, and tooltip-enforced widgets for `Extented` UI.

use renet_graphics::{ColorRgba, Corners, Vec2};
use renet_text::TEXTALIGN_ML;
use renet_ui::{
    BUTTONFLAG_NONE, DropDownState, LINEAR_SCROLLBAR_SCALE, LabelProperties, LineInput,
    ScrollRegion, UiCtx, UiId, UiRect,
};

use super::ExtentedUiHost;
use crate::commands::{CommandHint, format_command_tooltip};

pub const ROW_HEIGHT: f32 = 20.0;
pub(super) const HEADING_HEIGHT: f32 = 22.0;
pub(super) const HEADING_GAP: f32 = 6.0;
pub(super) const ROW_GAP: f32 = 5.0;
pub(super) const BOX_PAD_X: f32 = 10.0;
pub(super) const BOX_PAD_Y: f32 = 8.0;
pub(super) const SECTION_GAP: f32 = 14.0;
pub(super) const COLUMN_GAP: f32 = 22.0;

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

impl Default for ExtEditBoxState {
    fn default() -> Self {
        Self {
            input: LineInput::with_size(256),
            label: UiId::new_unique(),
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
) -> (UiRect, bool) {
    let rows_h = if num_rows == 0 {
        0.0
    } else {
        num_rows as f32 * ROW_HEIGHT + (num_rows - 1) as f32 * ROW_GAP
    };
    let box_h = HEADING_HEIGHT + HEADING_GAP + rows_h + BOX_PAD_Y * 2.0;
    let (box_rect, rest) = col.h_split_top(box_h);
    *col = rest.h_split_top(SECTION_GAP).1;

    scroll.add_rect(&box_rect, false);
    let clipped = scroll.rect_clipped(&box_rect);
    if clipped {
        return (UiRect::default(), true);
    }

    box_rect.draw(ui.gfx, ColorRgba::new(0.0, 0.0, 0.0, 0.25), Corners::ALL, 10.0);
    let inner = box_rect.margin_xy(Vec2::new(BOX_PAD_X, BOX_PAD_Y));
    let (heading, rest) = inner.h_split_top(HEADING_HEIGHT);
    ui.do_label(&heading, title, 18.0, TEXTALIGN_ML, &LabelProperties::default());
    (rest.h_split_top(HEADING_GAP).1, false)
}

pub(super) fn next_row(area: &mut UiRect) -> UiRect {
    let (row, rest) = area.h_split_top(ROW_HEIGHT);
    *area = rest.h_split_top(ROW_GAP).1;
    row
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
    let changed = ui.do_scrollbar_option(
        state.slider,
        value,
        rect,
        label,
        min,
        max,
        &LINEAR_SCROLLBAR_SCALE,
        flags,
        suffix,
    );
    let (label_rect, _) = rect.v_split_mid(rect.w.min(10.0).min(rect.w * 0.05));
    let tip = format_command_tooltip(cmd.into(), |k| host.localize(k));
    ui.do_button_logic(state.label, 0, &label_rect, BUTTONFLAG_NONE);
    ui.do_tooltip(state.label, &label_rect, &tip, -1.0);
    if !ui.ui.check_active_item(state.slider) {
        ui.do_tooltip(state.slider, rect, &tip, -1.0);
    }
    changed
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
    let prev = *value;
    host.color_picker_line(
        ui,
        state.reset_id,
        state.value_id,
        rect,
        label,
        value,
        default_color,
    );
    let (left_area, _) = rect.v_split_right(60.0 + 8.0 + rect.h + 8.0);
    let tip = format_command_tooltip(cmd.into(), |k| host.localize(k));
    ui.do_button_logic(state.label, 0, &left_area, BUTTONFLAG_NONE);
    ui.do_tooltip(state.label, &left_area, &tip, -1.0);
    ui.do_tooltip(state.value_id, rect, &tip, -1.0);
    *value != prev
}
