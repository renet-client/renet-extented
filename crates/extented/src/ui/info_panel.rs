//! Interactive settings editor, drag-and-drop preview, and style controls for the info panel.

use renet_graphics::{ColorRgba, Corners, Vec2};
use renet_text::{FontPreset, TEXTALIGN_MC, TEXTALIGN_ML};
use renet_ui::{
    BUTTONFLAG_LEFT, ButtonContainer, LabelProperties, ScrollRegion, UiCtx, UiId, UiRect, font_icon,
};

use super::widgets::{
    ExtColorPickerState, ExtDropDownState, ExtSliderState, ExtToggleSelectorState, ROW_GAP,
    ROW_HEIGHT, SectionBoxHelp, SectionBoxOptions, ToggleSelectorLayout, begin_section_box,
    ext_checkbox, ext_color_picker, ext_dropdown, ext_slider, ext_toggle_selector, next_row,
};
use super::{ExtentedUiHost, ExtentedUiState};
use crate::commands::{
    CMD_INFO_PANEL, CMD_INFO_PANEL_12H, CMD_INFO_PANEL_ACCENT, CMD_INFO_PANEL_ACCENT_COLOR,
    CMD_INFO_PANEL_ANCHOR, CMD_INFO_PANEL_BG_ALPHA, CMD_INFO_PANEL_BG_COLOR,
    CMD_INFO_PANEL_COMPACT, CMD_INFO_PANEL_DIVIDERS, CMD_INFO_PANEL_DYNAMIC_COLORS,
    CMD_INFO_PANEL_FIT_WIDTH, CMD_INFO_PANEL_FONT_SIZE, CMD_INFO_PANEL_FPS_AVG,
    CMD_INFO_PANEL_FPS_CUR, CMD_INFO_PANEL_FPS_MAX, CMD_INFO_PANEL_ICONS,
    CMD_INFO_PANEL_ICONS_POSITION, CMD_INFO_PANEL_LABEL_COLOR, CMD_INFO_PANEL_LABELS,
    CMD_INFO_PANEL_OFFSET_Y,
    CMD_INFO_PANEL_ORDER, CMD_INFO_PANEL_PING_MS, CMD_INFO_PANEL_PRED_MS, CMD_INFO_PANEL_ROUNDING,
    CMD_INFO_PANEL_SECONDS, CMD_INFO_PANEL_SHOW_ANGLE, CMD_INFO_PANEL_SHOW_FPS,
    CMD_INFO_PANEL_SHOW_LOCAL_TIME, CMD_INFO_PANEL_SHOW_PING, CMD_INFO_PANEL_SHOW_POSITION,
    CMD_INFO_PANEL_SHOW_PREDICTION, CMD_INFO_PANEL_SHOW_RACE_TIME, CMD_INFO_PANEL_SHOW_VELOCITY,
    CMD_INFO_PANEL_SHOW_ZOOM, CMD_INFO_PANEL_TEXT_ALPHA, CMD_INFO_PANEL_TEXT_COLOR,
    CMD_INFO_PANEL_TIMEZONE, CMD_INFO_PANEL_TIMEZONE_FORMAT, CMD_INFO_PANEL_WIDTH, ExtCommandSpec,
    format_command_tooltip,
};
use crate::config::ExtentedConfig;
use crate::features::{
    ALL_INFO_PANEL_ITEMS, DEFAULT_INFO_PANEL_BG_RGBA, DEFAULT_INFO_PANEL_ORDER,
    DEFAULT_INFO_PANEL_TEXT_RGBA, INFO_PANEL_ANCHOR_CENTER, INFO_PANEL_ANCHOR_TOP, InfoPanelItem,
    InfoPanelRow, InfoPanelSample, build_info_panel_rows, compute_info_panel_row_layout,
    decode_info_panel_order, default_info_panel_accent_rgba, default_info_panel_label_rgba,
    measure_info_panel_card, move_info_panel_item, render_info_panel_backdrop,
    render_info_panel_row, unpack_hsla_color,
};

pub(super) struct InfoPanelUiState {
    pub enable_id: UiId,
    pub help_button: ButtonContainer,
    pub icons_id: UiId,
    pub icons_position_toggle: ExtToggleSelectorState,
    pub labels_drop_down: ExtDropDownState,
    pub dividers_id: UiId,
    pub dynamic_colors_id: UiId,
    pub fit_width_drop_down: ExtDropDownState,
    pub compact_toggle: ExtToggleSelectorState,
    pub clock_12h_id: UiId,
    pub seconds_id: UiId,
    pub timezone_id: UiId,
    pub tz_format_toggle: ExtToggleSelectorState,
    pub ping_ms_id: UiId,
    pub pred_ms_id: UiId,
    pub fps_cur_id: UiId,
    pub fps_avg_id: UiId,
    pub fps_max_id: UiId,
    pub reset_order_btn: ButtonContainer,
    pub hide_selected_btn: ButtonContainer,
    pub anchor_drop_down: ExtDropDownState,
    pub offset_y: ExtSliderState,
    pub width: ExtSliderState,
    pub font_size: ExtSliderState,
    pub rounding: ExtSliderState,
    pub bg_color: ExtColorPickerState,
    pub bg_alpha: ExtSliderState,
    pub text_color: ExtColorPickerState,
    pub text_alpha: ExtSliderState,
    pub label_color: ExtColorPickerState,
    pub accent_id: UiId,
    pub accent_color: ExtColorPickerState,
    // Interactive preview state
    pub selected_item: InfoPanelItem,
    pub dragging_item: Option<InfoPanelItem>,
    pub drag_press_mouse: Vec2,
    pub drag_offset_y: f32,
    pub drag_moved: bool,
    pub card_anim_w: f32,
    pub card_anim_h: f32,
    pub item_anim_y: [f32; 9],
    pub item_anim_init: [bool; 9],
    pub item_hover: [f32; 9],
    pub item_select: [f32; 9],
    pub item_presence: [f32; 9],
    pub chip_hover: [f32; 9],
    pub row_ids: [UiId; 9],
    pub remove_ids: [UiId; 9],
    pub chip_ids: [UiId; 9],
}

impl Default for InfoPanelUiState {
    fn default() -> Self {
        Self {
            enable_id: UiId::new_unique(),
            help_button: ButtonContainer::new(),
            icons_id: UiId::new_unique(),
            icons_position_toggle: ExtToggleSelectorState::default(),
            labels_drop_down: ExtDropDownState::default(),
            dividers_id: UiId::new_unique(),
            dynamic_colors_id: UiId::new_unique(),
            fit_width_drop_down: ExtDropDownState::default(),
            compact_toggle: ExtToggleSelectorState::default(),
            clock_12h_id: UiId::new_unique(),
            seconds_id: UiId::new_unique(),
            timezone_id: UiId::new_unique(),
            tz_format_toggle: ExtToggleSelectorState::default(),
            ping_ms_id: UiId::new_unique(),
            pred_ms_id: UiId::new_unique(),
            fps_cur_id: UiId::new_unique(),
            fps_avg_id: UiId::new_unique(),
            fps_max_id: UiId::new_unique(),
            reset_order_btn: ButtonContainer::new(),
            hide_selected_btn: ButtonContainer::new(),
            anchor_drop_down: ExtDropDownState::default(),
            offset_y: ExtSliderState::default(),
            width: ExtSliderState::default(),
            font_size: ExtSliderState::default(),
            rounding: ExtSliderState::default(),
            bg_color: ExtColorPickerState::default(),
            bg_alpha: ExtSliderState::default(),
            text_color: ExtColorPickerState::default(),
            text_alpha: ExtSliderState::default(),
            label_color: ExtColorPickerState::default(),
            accent_id: UiId::new_unique(),
            accent_color: ExtColorPickerState::default(),
            selected_item: InfoPanelItem::LocalTime,
            dragging_item: None,
            drag_press_mouse: Vec2::new(0.0, 0.0),
            drag_offset_y: 0.0,
            drag_moved: false,
            card_anim_w: 0.0,
            card_anim_h: 0.0,
            item_anim_y: [0.0; 9],
            item_anim_init: [false; 9],
            item_hover: [0.0; 9],
            item_select: [0.0; 9],
            item_presence: [1.0; 9],
            chip_hover: [0.0; 9],
            row_ids: std::array::from_fn(|_| UiId::new_unique()),
            remove_ids: std::array::from_fn(|_| UiId::new_unique()),
            chip_ids: std::array::from_fn(|_| UiId::new_unique()),
        }
    }
}

pub(super) fn render_info_panel_column(
    ui: &mut UiCtx<'_>,
    scroll: &mut ScrollRegion,
    col: &mut UiRect,
    state: &mut ExtentedUiState,
    cfg: &mut ExtentedConfig,
    host: &mut dyn ExtentedUiHost,
) -> bool {
    let enabled = cfg.info_panel != 0;
    let num_rows = if !enabled {
        1
    } else if cfg.info_panel_icons != 0 {
        7
    } else {
        6
    };
    let help = host.localize("Replaces the standard right-side movement info box with a customizable panel showing time, race timer, FPS, ping, prediction, position, velocity, angle, and zoom.");
    let (mut box_area, clipped) = begin_section_box(
        ui,
        scroll,
        col,
        &host.localize("Info panel"),
        num_rows,
        SectionBoxOptions {
            help: Some(SectionBoxHelp {
                button: &state.info_panel.help_button,
                text: &help,
            }),
            ..SectionBoxOptions::default()
        },
        host,
    );
    let mut changed = false;
    if !clipped {
        let enable_row = next_row(&mut box_area);
        changed |= ext_checkbox(
            ui,
            host,
            state.info_panel.enable_id,
            &host.localize("Enable"),
            &mut cfg.info_panel,
            &enable_row,
            ROW_HEIGHT,
            &CMD_INFO_PANEL,
        );
        if cfg.info_panel != 0 {
            changed |= render_general_rows(ui, &mut box_area, &mut state.info_panel, cfg, host);
        }
    }
    if cfg.info_panel != 0 {
        changed |= render_interactive_preview_box(ui, scroll, col, &mut state.info_panel, cfg, host);
        changed |= render_selected_item_box(ui, scroll, col, &mut state.info_panel, cfg, host);
        changed |= render_style_box(ui, scroll, col, &mut state.info_panel, cfg, host);
    }
    changed
}

fn render_general_rows(
    ui: &mut UiCtx<'_>,
    area: &mut UiRect,
    state: &mut InfoPanelUiState,
    cfg: &mut ExtentedConfig,
    host: &dyn ExtentedUiHost,
) -> bool {
    let mut changed = false;

    let icons_row = next_row(area);
    changed |= ext_checkbox(
        ui,
        host,
        state.icons_id,
        &host.localize("Icons"),
        &mut cfg.info_panel_icons,
        &icons_row,
        ROW_HEIGHT,
        &CMD_INFO_PANEL_ICONS,
    );

    if cfg.info_panel_icons != 0 {
        let pos_left = host.localize("Left");
        let pos_right = host.localize("Right");
        let pos_lbl = host.localize("Icon position");
        let pos_row = next_row(area);
        changed |= ext_toggle_selector(
            ui,
            host,
            &mut state.icons_position_toggle,
            &pos_row,
            &pos_lbl,
            &mut cfg.info_panel_icons_position,
            [&pos_left, &pos_right],
            ToggleSelectorLayout::Horizontal,
            &CMD_INFO_PANEL_ICONS_POSITION,
        );
    }

    let label_options = [
        host.localize("Short"),
        host.localize("Full"),
        host.localize("Hidden"),
    ];
    let label_refs: Vec<&str> = label_options.iter().map(String::as_str).collect();
    let label_row = next_row(area);
    let cur_labels = cfg.info_panel_labels.clamp(0, 2);
    let next_labels = ext_dropdown(
        ui,
        host,
        &mut state.labels_drop_down,
        &label_row,
        &host.localize("Labels"),
        cur_labels,
        &label_refs,
        &CMD_INFO_PANEL_LABELS,
    );
    if next_labels != cur_labels {
        cfg.info_panel_labels = next_labels.clamp(0, 2);
        changed = true;
    }

    let fit_options = [
        host.localize("Off"),
        host.localize("When labels hidden"),
        host.localize("Always"),
    ];
    let fit_refs: Vec<&str> = fit_options.iter().map(String::as_str).collect();
    let fit_row = next_row(area);
    let cur_fit = cfg.info_panel_fit_width.clamp(0, 2);
    let next_fit = ext_dropdown(
        ui,
        host,
        &mut state.fit_width_drop_down,
        &fit_row,
        &host.localize("Auto-fit width"),
        cur_fit,
        &fit_refs,
        &CMD_INFO_PANEL_FIT_WIDTH,
    );
    if next_fit != cur_fit {
        cfg.info_panel_fit_width = next_fit.clamp(0, 2);
        changed = true;
    }

    let dividers_row = next_row(area);
    changed |= ext_checkbox(
        ui,
        host,
        state.dividers_id,
        &host.localize("Group dividers"),
        &mut cfg.info_panel_dividers,
        &dividers_row,
        ROW_HEIGHT,
        &CMD_INFO_PANEL_DIVIDERS,
    );

    let dyn_row = next_row(area);
    changed |= ext_checkbox(
        ui,
        host,
        state.dynamic_colors_id,
        &host.localize("Dynamic colors"),
        &mut cfg.info_panel_dynamic_colors,
        &dyn_row,
        ROW_HEIGHT,
        &CMD_INFO_PANEL_DYNAMIC_COLORS,
    );

    changed
}

struct ItemSlot<'a> {
    item: InfoPanelItem,
    rows: &'a [InfoPanelRow],
    y: f32,
    h: f32,
    divider_y: Option<f32>,
}

fn render_interactive_preview_box(
    ui: &mut UiCtx<'_>,
    scroll: &mut ScrollRegion,
    col: &mut UiRect,
    state: &mut InfoPanelUiState,
    cfg: &mut ExtentedConfig,
    host: &mut dyn ExtentedUiHost,
) -> bool {
    let disabled_items: Vec<InfoPanelItem> = decode_info_panel_order(&cfg.info_panel_order)
        .into_iter()
        .filter(|item| !item.is_enabled(cfg))
        .collect();
    let chips_rows = if disabled_items.is_empty() {
        1
    } else {
        (disabled_items.len() + 2) / 3
    };
    let stage_rows = 11usize;
    let total_rows = stage_rows + 1 + chips_rows;

    let (mut area, clipped) = begin_section_box(
        ui,
        scroll,
        col,
        &host.localize("Info panel: Preview"),
        total_rows,
        SectionBoxOptions::default(),
        host,
    );
    if clipped {
        return false;
    }

    let stage_h = stage_rows as f32 * ROW_HEIGHT + (stage_rows - 1) as f32 * ROW_GAP;
    let (stage, rest) = area.h_split_top(stage_h);
    area = rest.h_split_top(ROW_GAP).1;

    stage.draw(
        ui.gfx,
        ColorRgba::new(0.07, 0.10, 0.15, 0.72),
        Corners::ALL,
        6.0,
    );

    let mut changed = false;
    let dt = ui.client.render_frame_time().clamp(0.0, 0.05);
    let smooth = 1.0 - (-18.0 * dt).exp();

    let sample = InfoPanelSample::preview(cfg.info_panel_12h != 0, cfg.info_panel_seconds != 0);
    let rows = build_info_panel_rows(cfg, &sample, |k| host.localize(k));
    if !rows.is_empty() && !state.selected_item.is_enabled(cfg) {
        state.selected_item = rows[0].item;
    }

    if rows.is_empty() {
        state.dragging_item = None;
        ui.do_label(
            &stage,
            &host.localize("No items selected"),
            13.0,
            TEXTALIGN_MC,
            &LabelProperties::default(),
        );
    } else {
        changed |= render_interactive_card_stage(ui, stage, state, cfg, &rows, smooth, host);
    }

    let hint_row = next_row(&mut area);
    let (hint_lbl, reset_btn) = hint_row.v_split_right(ROW_HEIGHT);
    ui.do_label(
        &hint_lbl,
        &host.localize("Drag rows to reorder, click to configure"),
        11.5,
        TEXTALIGN_ML,
        &LabelProperties::default(),
    );
    if ui.do_button_font_icon(
        &state.reset_order_btn,
        font_icon::ARROW_ROTATE_LEFT,
        0,
        &reset_btn,
        BUTTONFLAG_LEFT,
        Corners::ALL,
        true,
        None,
    ) != 0
    {
        cfg.info_panel_order = DEFAULT_INFO_PANEL_ORDER.to_owned();
        changed = true;
    }
    let order_tip = format!(
        "{}\n{}",
        host.localize("Reset order"),
        format_command_tooltip((&CMD_INFO_PANEL_ORDER).into(), |k| host.localize(k))
    );
    ui.do_tooltip(state.reset_order_btn.id(), &reset_btn, &order_tip, -1.0);

    changed |= render_add_item_chips(ui, &mut area, state, cfg, &disabled_items, smooth, host);
    changed
}

fn render_interactive_card_stage(
    ui: &mut UiCtx<'_>,
    stage: UiRect,
    state: &mut InfoPanelUiState,
    cfg: &mut ExtentedConfig,
    rows: &[InfoPanelRow],
    smooth: f32,
    host: &dyn ExtentedUiHost,
) -> bool {
    let mut changed = false;
    let mut scale = 1.65;
    let (mut target_w, mut target_h) =
        measure_info_panel_card(ui.gfx, ui.text, cfg, rows, scale);
    let max_w = (stage.w - 32.0).max(40.0);
    let max_h = (stage.h - 14.0).max(20.0);
    let fit = (max_w / target_w.max(1.0))
        .min(max_h / target_h.max(1.0))
        .min(1.0);
    if fit < 1.0 {
        scale *= fit;
        (target_w, target_h) = measure_info_panel_card(ui.gfx, ui.text, cfg, rows, scale);
    }

    if state.card_anim_w <= 0.0 || state.card_anim_h <= 0.0 {
        state.card_anim_w = target_w;
        state.card_anim_h = target_h;
    } else {
        state.card_anim_w += (target_w - state.card_anim_w) * smooth;
        state.card_anim_h += (target_h - state.card_anim_h) * smooth;
    }

    let card_w = state.card_anim_w;
    let card_h = state.card_anim_h;
    let card_x = stage.x + stage.w - card_w;
    let card_y = match cfg.info_panel_anchor.clamp(0, 2) {
        INFO_PANEL_ANCHOR_TOP => stage.y + 7.0,
        INFO_PANEL_ANCHOR_CENTER => stage.y + (stage.h - card_h) * 0.5,
        _ => stage.y + stage.h - card_h - 7.0,
    };

    let layout = compute_info_panel_row_layout(cfg, rows, card_y, scale);
    let slots = group_rows_into_slots(rows, &layout);

    let mouse = ui.ui.mouse_pos();
    let mut drag_top_y = 0.0f32;

    if let Some(drag_item) = state.dragging_item {
        ui.ui.check_active_item(state.row_ids[item_index(drag_item)]);
        if let Some(drag_slot) = slots.iter().find(|s| s.item == drag_item) {
            drag_top_y = (mouse.y - state.drag_offset_y)
                .clamp(card_y, (card_y + card_h - drag_slot.h).max(card_y));
            if (mouse - state.drag_press_mouse).length() > 3.0 {
                state.drag_moved = true;
                state.selected_item = drag_item;
            }
            if state.drag_moved {
                let drag_center = drag_top_y + drag_slot.h * 0.5;
                let pos_idx = slots.iter().position(|s| s.item == drag_item).unwrap_or(0);
                if pos_idx > 0 {
                    let prev = &slots[pos_idx - 1];
                    if drag_center < prev.y + prev.h * 0.5 {
                        cfg.info_panel_order =
                            move_info_panel_item(&cfg.info_panel_order, drag_item, -1);
                        changed = true;
                    }
                }
                if pos_idx + 1 < slots.len() {
                    let next = &slots[pos_idx + 1];
                    if drag_center > next.y + next.h * 0.5 {
                        cfg.info_panel_order =
                            move_info_panel_item(&cfg.info_panel_order, drag_item, 1);
                        changed = true;
                    }
                }
            }
        } else {
            state.dragging_item = None;
        }

        if !ui.ui.mouse_button(0) {
            if !state.drag_moved
                && let Some(item) = state.dragging_item
            {
                state.selected_item = item;
            }
            state.dragging_item = None;
            state.drag_moved = false;
            ui.ui.set_active_item(None);
        }
    }

    // Hover/remove/grab interactions when not actively dragging
    let mut hovered_item: Option<InfoPanelItem> = None;
    let rm_size = (12.0 * scale * 0.72).clamp(11.0, 16.0);
    if state.dragging_item.is_none() {
        for slot in &slots {
            let idx = item_index(slot.item);
            let slot_rect = UiRect::new(card_x, slot.y, card_w, slot.h);
            let rm_rect = UiRect::new(
                card_x - rm_size - 4.0,
                slot.y + (slot.h - rm_size) * 0.5,
                rm_size,
                rm_size,
            );
            let hot_zone = UiRect::new(
                rm_rect.x - 2.0,
                slot.y,
                card_w + rm_size + 8.0,
                slot.h,
            );

            if hot_zone.inside(mouse) {
                hovered_item = Some(slot.item);
            }
            if rm_rect.inside(mouse) {
                ui.ui.set_hot_item(Some(state.remove_ids[idx]));
                let cmd = item_command(slot.item);
                let tip = format!(
                    "{}\n{}",
                    host.localize("Hide item"),
                    format_command_tooltip(cmd.into(), |k| host.localize(k))
                );
                ui.do_tooltip(state.remove_ids[idx], &rm_rect, &tip, -1.0);
                if ui.ui.mouse_button_clicked(0) {
                    *slot.item.enabled_mut(cfg) = 0;
                    state.item_presence[idx] = 0.0;
                    changed = true;
                    break;
                }
            } else if slot_rect.inside(mouse) {
                ui.ui.set_hot_item(Some(state.row_ids[idx]));
                let tip = format!(
                    "{}\n{}",
                    host.localize(slot.item.label_key()),
                    format_command_tooltip((&CMD_INFO_PANEL_ORDER).into(), |k| host.localize(k))
                );
                ui.do_tooltip(state.row_ids[idx], &slot_rect, &tip, -1.0);
                if ui.ui.mouse_button_clicked(0) {
                    state.dragging_item = Some(slot.item);
                    state.drag_press_mouse = mouse;
                    state.drag_offset_y = mouse.y - slot.y;
                    state.drag_moved = false;
                    drag_top_y = slot.y;
                    ui.ui.set_active_item(Some(state.row_ids[idx]));
                    break;
                }
            }
        }
    }

    // Update smooth per-item animations
    for slot in &slots {
        let idx = item_index(slot.item);
        if !state.item_anim_init[idx] {
            state.item_anim_y[idx] = slot.y;
            state.item_anim_init[idx] = true;
        } else if state.dragging_item == Some(slot.item) && state.drag_moved {
            state.item_anim_y[idx] = drag_top_y;
        } else {
            state.item_anim_y[idx] += (slot.y - state.item_anim_y[idx]) * smooth;
        }

        let target_hover = if hovered_item == Some(slot.item) || state.dragging_item == Some(slot.item) {
            1.0
        } else {
            0.0
        };
        let target_select = if state.selected_item == slot.item {
            1.0
        } else {
            0.0
        };
        state.item_hover[idx] += (target_hover - state.item_hover[idx]) * smooth;
        state.item_select[idx] += (target_select - state.item_select[idx]) * smooth;
        state.item_presence[idx] += (1.0 - state.item_presence[idx]) * smooth;
    }

    // Render card backdrop
    render_info_panel_backdrop(ui.gfx, cfg, card_x, card_y, card_w, card_h, scale, Corners::L);

    let text_alpha = cfg.info_panel_text_alpha.clamp(0, 100) as f32 / 100.0;
    let label_color = unpack_hsla_color(cfg.info_panel_label_color, text_alpha);
    let accent_color = unpack_hsla_color(cfg.info_panel_accent_color, 1.0);
    let divider_color = ColorRgba::new(label_color.r, label_color.g, label_color.b, 0.22 * text_alpha);
    let pad_x = 4.0 * scale;
    let left_pad = if cfg.info_panel_accent != 0 {
        5.5 * scale
    } else {
        pad_x
    };
    let line_h_px = (0.75 * scale).max(1.0);
    let font_size = (cfg.info_panel_font_size.clamp(45, 100) as f32 / 10.0) * scale;
    let line_h = font_size * 1.35;

    // Draw non-dragged items first, then dragged item on top
    for pass in 0..2 {
        let drawing_drag = pass == 1;
        for slot in &slots {
            let is_drag = state.dragging_item == Some(slot.item) && state.drag_moved;
            if is_drag != drawing_drag {
                continue;
            }
            let idx = item_index(slot.item);
            let draw_y = if is_drag {
                drag_top_y
            } else {
                state.item_anim_y[idx]
            };

            if !is_drag && let Some(div_y) = slot.divider_y {
                ui.gfx.draw_rect(
                    card_x + left_pad,
                    div_y,
                    (card_w - left_pad - pad_x).max(1.0),
                    line_h_px,
                    divider_color,
                    Corners::NONE,
                    0.0,
                );
            }

            let hover = state.item_hover[idx];
            let select = state.item_select[idx];
            let presence = state.item_presence[idx];

            if is_drag {
                ui.gfx.draw_rect(
                    card_x - 2.0,
                    draw_y - 1.0,
                    card_w + 2.0,
                    slot.h + 2.0,
                    ColorRgba::new(0.05, 0.08, 0.12, 0.85),
                    Corners::L,
                    3.0,
                );
            }
            let highlight_a = (hover * 0.10 + select * 0.14 + if is_drag { 0.12 } else { 0.0 }).min(0.32);
            if highlight_a > 0.005 {
                let hl_col = if select > 0.1 || is_drag {
                    ColorRgba::new(accent_color.r, accent_color.g, accent_color.b, highlight_a)
                } else {
                    ColorRgba::new(1.0, 1.0, 1.0, highlight_a)
                };
                ui.gfx.draw_rect(
                    card_x + 1.0,
                    draw_y,
                    (card_w - 2.0).max(2.0),
                    slot.h,
                    hl_col,
                    Corners::ALL,
                    2.5,
                );
            }
            if select > 0.05 {
                ui.gfx.draw_rect(
                    card_x + card_w - 2.0,
                    draw_y + 2.0,
                    2.0,
                    (slot.h - 4.0).max(2.0),
                    ColorRgba::new(accent_color.r, accent_color.g, accent_color.b, select * 0.9),
                    Corners::ALL,
                    1.0,
                );
            }

            let shift = (hover * 2.0 + (1.0 - presence) * 6.0) * scale;
            for (r_i, row) in slot.rows.iter().enumerate() {
                let row_y = draw_y + r_i as f32 * line_h;
                render_info_panel_row(
                    ui.gfx,
                    ui.text,
                    cfg,
                    row,
                    card_x,
                    row_y,
                    card_w,
                    scale,
                    shift,
                    presence,
                );
            }

            if hover > 0.05 && state.dragging_item.is_none() {
                let rm_rect = UiRect::new(
                    card_x - rm_size - 4.0,
                    draw_y + (slot.h - rm_size) * 0.5,
                    rm_size,
                    rm_size,
                );
                let rm_hot = rm_rect.inside(mouse);
                let bg = if rm_hot {
                    ColorRgba::new(0.85, 0.25, 0.25, 0.85 * hover)
                } else {
                    ColorRgba::new(0.15, 0.18, 0.22, 0.78 * hover)
                };
                rm_rect.draw(ui.gfx, bg, Corners::ALL, 3.0);
                ui.text.set_font_preset(FontPreset::IconFont);
                ui.text.set_text_color(ColorRgba::new(1.0, 1.0, 1.0, hover));
                ui.do_label(
                    &rm_rect,
                    font_icon::XMARK,
                    rm_size * 0.72,
                    TEXTALIGN_MC,
                    &LabelProperties::default(),
                );
                ui.text.set_font_preset(FontPreset::DefaultFont);
                ui.text.set_text_color(ColorRgba::new(1.0, 1.0, 1.0, 1.0));
            }
        }
    }

    changed
}

fn group_rows_into_slots<'a>(
    rows: &'a [InfoPanelRow],
    layout: &[crate::features::InfoPanelRowLayout],
) -> Vec<ItemSlot<'a>> {
    let mut slots = Vec::new();
    let mut i = 0;
    while i < rows.len() {
        let item = rows[i].item;
        let start = i;
        let mut h = layout[i].height;
        i += 1;
        while i < rows.len() && rows[i].item == item {
            h += layout[i].height;
            i += 1;
        }
        slots.push(ItemSlot {
            item,
            rows: &rows[start..i],
            y: layout[start].y,
            h,
            divider_y: layout[start].divider_y,
        });
    }
    slots
}

fn render_add_item_chips(
    ui: &mut UiCtx<'_>,
    area: &mut UiRect,
    state: &mut InfoPanelUiState,
    cfg: &mut ExtentedConfig,
    disabled_items: &[InfoPanelItem],
    smooth: f32,
    host: &dyn ExtentedUiHost,
) -> bool {
    if disabled_items.is_empty() {
        let row = next_row(area);
        ui.do_label(
            &row,
            &host.localize("All items active"),
            11.5,
            TEXTALIGN_MC,
            &LabelProperties::default(),
        );
        return false;
    }

    let mut changed = false;
    let mouse = ui.ui.mouse_pos();
    let gap = 5.0;
    for chunk in disabled_items.chunks(3) {
        let row = next_row(area);
        let chip_w = ((row.w - gap * 2.0) / 3.0).max(40.0);
        let mut cursor = row;
        for &item in chunk {
            let (chip_rect, rest) = cursor.v_split_left(chip_w);
            cursor = rest.v_split_left(gap).1;

            let idx = item_index(item);
            let hot = chip_rect.inside(mouse);
            state.chip_hover[idx] += (if hot { 1.0 } else { 0.0 } - state.chip_hover[idx]) * smooth;
            let h = state.chip_hover[idx];

            let bg = ColorRgba::new(0.18 + h * 0.14, 0.22 + h * 0.18, 0.28 + h * 0.24, 0.72);
            chip_rect.draw(ui.gfx, bg, Corners::ALL, 4.0);

            let label = format!("+ {}", host.localize(item.short_label_key()));
            ui.do_label(
                &chip_rect,
                &label,
                11.5,
                TEXTALIGN_MC,
                &LabelProperties::default(),
            );

            let cmd = item_command(item);
            let tip = format!(
                "{}\n{}",
                host.localize(item.label_key()),
                format_command_tooltip(cmd.into(), |k| host.localize(k))
            );
            ui.do_tooltip(state.chip_ids[idx], &chip_rect, &tip, -1.0);
            if ui.do_button_logic(state.chip_ids[idx], 0, &chip_rect, BUTTONFLAG_LEFT) != 0 {
                *item.enabled_mut(cfg) = 1;
                state.selected_item = item;
                state.item_presence[idx] = 0.0;
                state.item_anim_init[idx] = false;
                changed = true;
            }
        }
    }
    changed
}

fn render_selected_item_box(
    ui: &mut UiCtx<'_>,
    scroll: &mut ScrollRegion,
    col: &mut UiRect,
    state: &mut InfoPanelUiState,
    cfg: &mut ExtentedConfig,
    host: &mut dyn ExtentedUiHost,
) -> bool {
    let item = state.selected_item;
    let enabled = item.is_enabled(cfg);
    let extra_rows = if !enabled {
        1
    } else {
        match item {
            InfoPanelItem::LocalTime => {
                if cfg.info_panel_timezone != 0 {
                    4
                } else {
                    3
                }
            }
            InfoPanelItem::Fps => 3,
            InfoPanelItem::Ping | InfoPanelItem::Prediction => 1,
            InfoPanelItem::Position | InfoPanelItem::Velocity => 1,
            InfoPanelItem::RaceTime | InfoPanelItem::Angle | InfoPanelItem::Zoom => 1,
        }
    };
    let num_rows = 1 + extra_rows;

    let title = format!(
        "{}: {}",
        host.localize("Item"),
        host.localize(item.label_key())
    );
    let (mut box_area, clipped) = begin_section_box(
        ui,
        scroll,
        col,
        &title,
        num_rows,
        SectionBoxOptions::default(),
        host,
    );
    if clipped {
        return false;
    }

    let mut changed = false;
    let toggle_row = next_row(&mut box_area);
    let cmd = item_command(item);
    changed |= ext_checkbox(
        ui,
        host,
        state.hide_selected_btn.id(),
        &host.localize("Show in panel"),
        item.enabled_mut(cfg),
        &toggle_row,
        ROW_HEIGHT,
        cmd,
    );
    if !item.is_enabled(cfg) {
        let info_row = next_row(&mut box_area);
        ui.do_label(
            &info_row,
            &host.localize("Click an item in the preview to edit"),
            11.5,
            TEXTALIGN_ML,
            &LabelProperties::default(),
        );
        return changed;
    }

    match item {
        InfoPanelItem::LocalTime => {
            let r1 = next_row(&mut box_area);
            changed |= ext_checkbox(
                ui,
                host,
                state.clock_12h_id,
                &host.localize("Use 12 hour clock"),
                &mut cfg.info_panel_12h,
                &r1,
                ROW_HEIGHT,
                &CMD_INFO_PANEL_12H,
            );
            let r2 = next_row(&mut box_area);
            changed |= ext_checkbox(
                ui,
                host,
                state.seconds_id,
                &host.localize("Show seconds on clock"),
                &mut cfg.info_panel_seconds,
                &r2,
                ROW_HEIGHT,
                &CMD_INFO_PANEL_SECONDS,
            );
            let r3 = next_row(&mut box_area);
            changed |= ext_checkbox(
                ui,
                host,
                state.timezone_id,
                &host.localize("Show timezone"),
                &mut cfg.info_panel_timezone,
                &r3,
                ROW_HEIGHT,
                &CMD_INFO_PANEL_TIMEZONE,
            );
            if cfg.info_panel_timezone != 0 {
                let tz_utc = host.localize("UTC+X");
                let tz_offset = host.localize("+XX:XX");
                let tz_lbl = host.localize("Format");
                let r4 = next_row(&mut box_area);
                changed |= ext_toggle_selector(
                    ui,
                    host,
                    &mut state.tz_format_toggle,
                    &r4,
                    &tz_lbl,
                    &mut cfg.info_panel_timezone_format,
                    [&tz_utc, &tz_offset],
                    ToggleSelectorLayout::Horizontal,
                    &CMD_INFO_PANEL_TIMEZONE_FORMAT,
                );
            }
        }
        InfoPanelItem::Fps => {
            let r1 = next_row(&mut box_area);
            changed |= ext_checkbox(
                ui,
                host,
                state.fps_cur_id,
                &host.localize("Current FPS"),
                &mut cfg.info_panel_fps_cur,
                &r1,
                ROW_HEIGHT,
                &CMD_INFO_PANEL_FPS_CUR,
            );
            let r2 = next_row(&mut box_area);
            changed |= ext_checkbox(
                ui,
                host,
                state.fps_avg_id,
                &host.localize("Average FPS"),
                &mut cfg.info_panel_fps_avg,
                &r2,
                ROW_HEIGHT,
                &CMD_INFO_PANEL_FPS_AVG,
            );
            let r3 = next_row(&mut box_area);
            changed |= ext_checkbox(
                ui,
                host,
                state.fps_max_id,
                &host.localize("Max FPS"),
                &mut cfg.info_panel_fps_max,
                &r3,
                ROW_HEIGHT,
                &CMD_INFO_PANEL_FPS_MAX,
            );
        }
        InfoPanelItem::Ping => {
            let r1 = next_row(&mut box_area);
            changed |= ext_checkbox(
                ui,
                host,
                state.ping_ms_id,
                &host.localize("Show \"ms\" suffix"),
                &mut cfg.info_panel_ping_ms,
                &r1,
                ROW_HEIGHT,
                &CMD_INFO_PANEL_PING_MS,
            );
        }
        InfoPanelItem::Prediction => {
            let r1 = next_row(&mut box_area);
            changed |= ext_checkbox(
                ui,
                host,
                state.pred_ms_id,
                &host.localize("Show \"ms\" suffix"),
                &mut cfg.info_panel_pred_ms,
                &r1,
                ROW_HEIGHT,
                &CMD_INFO_PANEL_PRED_MS,
            );
        }
        InfoPanelItem::Position | InfoPanelItem::Velocity => {
            let opt_sep = host.localize("Separate X/Y");
            let opt_single = host.localize("Single line");
            let coord_lbl = host.localize("Coordinates");
            let r1 = next_row(&mut box_area);
            changed |= ext_toggle_selector(
                ui,
                host,
                &mut state.compact_toggle,
                &r1,
                &coord_lbl,
                &mut cfg.info_panel_compact,
                [&opt_sep, &opt_single],
                ToggleSelectorLayout::Horizontal,
                &CMD_INFO_PANEL_COMPACT,
            );
        }
        InfoPanelItem::RaceTime | InfoPanelItem::Angle | InfoPanelItem::Zoom => {
            let info_row = next_row(&mut box_area);
            ui.do_label(
                &info_row,
                &host.localize("Drag in preview to reorder"),
                11.5,
                TEXTALIGN_ML,
                &LabelProperties::default(),
            );
        }
    }

    changed
}

fn render_style_box(
    ui: &mut UiCtx<'_>,
    scroll: &mut ScrollRegion,
    col: &mut UiRect,
    state: &mut InfoPanelUiState,
    cfg: &mut ExtentedConfig,
    host: &mut dyn ExtentedUiHost,
) -> bool {
    let accent_enabled = cfg.info_panel_accent != 0;
    let (mut box_area, clipped) = begin_section_box(
        ui,
        scroll,
        col,
        &host.localize("Info panel: Style & Layout"),
        if accent_enabled { 12 } else { 11 },
        SectionBoxOptions::default(),
        host,
    );
    if clipped {
        return false;
    }

    let mut changed = false;

    let anchor_options = [
        host.localize("Bottom"),
        host.localize("Center"),
        host.localize("Top"),
    ];
    let anchor_refs: Vec<&str> = anchor_options.iter().map(String::as_str).collect();
    let anchor_row = next_row(&mut box_area);
    let cur_anchor = cfg.info_panel_anchor.clamp(0, 2);
    let next_anchor = ext_dropdown(
        ui,
        host,
        &mut state.anchor_drop_down,
        &anchor_row,
        &host.localize("Anchor"),
        cur_anchor,
        &anchor_refs,
        &CMD_INFO_PANEL_ANCHOR,
    );
    if next_anchor != cur_anchor {
        cfg.info_panel_anchor = next_anchor.clamp(0, 2);
        changed = true;
    }

    let offset_row = next_row(&mut box_area);
    changed |= ext_slider(
        ui,
        host,
        &state.offset_y,
        &mut cfg.info_panel_offset_y,
        &offset_row,
        &host.localize("Vertical offset"),
        -150,
        150,
        0,
        "",
        &CMD_INFO_PANEL_OFFSET_Y,
    );

    let width_row = next_row(&mut box_area);
    changed |= ext_slider(
        ui,
        host,
        &state.width,
        &mut cfg.info_panel_width,
        &width_row,
        &host.localize("Width"),
        55,
        140,
        0,
        "",
        &CMD_INFO_PANEL_WIDTH,
    );

    let font_row = next_row(&mut box_area);
    changed |= ext_slider(
        ui,
        host,
        &state.font_size,
        &mut cfg.info_panel_font_size,
        &font_row,
        &host.localize("Font size"),
        45,
        100,
        0,
        "",
        &CMD_INFO_PANEL_FONT_SIZE,
    );

    let round_row = next_row(&mut box_area);
    changed |= ext_slider(
        ui,
        host,
        &state.rounding,
        &mut cfg.info_panel_rounding,
        &round_row,
        &host.localize("Corner rounding"),
        0,
        10,
        0,
        "",
        &CMD_INFO_PANEL_ROUNDING,
    );

    let bg_col_row = next_row(&mut box_area);
    let bg_lbl = host.localize("Background color");
    changed |= ext_color_picker(
        ui,
        host,
        &state.bg_color,
        &bg_col_row,
        &bg_lbl,
        &mut cfg.info_panel_bg_color,
        DEFAULT_INFO_PANEL_BG_RGBA,
        &CMD_INFO_PANEL_BG_COLOR,
    );

    let bg_alpha_row = next_row(&mut box_area);
    changed |= ext_slider(
        ui,
        host,
        &state.bg_alpha,
        &mut cfg.info_panel_bg_alpha,
        &bg_alpha_row,
        &host.localize("Background alpha"),
        0,
        100,
        0,
        "%",
        &CMD_INFO_PANEL_BG_ALPHA,
    );

    let text_col_row = next_row(&mut box_area);
    let text_lbl = host.localize("Text color");
    changed |= ext_color_picker(
        ui,
        host,
        &state.text_color,
        &text_col_row,
        &text_lbl,
        &mut cfg.info_panel_text_color,
        DEFAULT_INFO_PANEL_TEXT_RGBA,
        &CMD_INFO_PANEL_TEXT_COLOR,
    );

    let text_alpha_row = next_row(&mut box_area);
    changed |= ext_slider(
        ui,
        host,
        &state.text_alpha,
        &mut cfg.info_panel_text_alpha,
        &text_alpha_row,
        &host.localize("Text alpha"),
        0,
        100,
        0,
        "%",
        &CMD_INFO_PANEL_TEXT_ALPHA,
    );

    let label_col_row = next_row(&mut box_area);
    let label_lbl = host.localize("Label color");
    changed |= ext_color_picker(
        ui,
        host,
        &state.label_color,
        &label_col_row,
        &label_lbl,
        &mut cfg.info_panel_label_color,
        default_info_panel_label_rgba(),
        &CMD_INFO_PANEL_LABEL_COLOR,
    );

    let accent_row = next_row(&mut box_area);
    changed |= ext_checkbox(
        ui,
        host,
        state.accent_id,
        &host.localize("Accent bar"),
        &mut cfg.info_panel_accent,
        &accent_row,
        ROW_HEIGHT,
        &CMD_INFO_PANEL_ACCENT,
    );

    if accent_enabled {
        let accent_col_row = next_row(&mut box_area);
        let accent_lbl = host.localize("Accent color");
        changed |= ext_color_picker(
            ui,
            host,
            &state.accent_color,
            &accent_col_row,
            &accent_lbl,
            &mut cfg.info_panel_accent_color,
            default_info_panel_accent_rgba(),
            &CMD_INFO_PANEL_ACCENT_COLOR,
        );
    }

    changed
}

fn item_index(item: InfoPanelItem) -> usize {
    ALL_INFO_PANEL_ITEMS
        .iter()
        .position(|&candidate| candidate == item)
        .unwrap_or(0)
}

fn item_command(item: InfoPanelItem) -> &'static ExtCommandSpec {
    match item {
        InfoPanelItem::LocalTime => &CMD_INFO_PANEL_SHOW_LOCAL_TIME,
        InfoPanelItem::RaceTime => &CMD_INFO_PANEL_SHOW_RACE_TIME,
        InfoPanelItem::Fps => &CMD_INFO_PANEL_SHOW_FPS,
        InfoPanelItem::Ping => &CMD_INFO_PANEL_SHOW_PING,
        InfoPanelItem::Prediction => &CMD_INFO_PANEL_SHOW_PREDICTION,
        InfoPanelItem::Position => &CMD_INFO_PANEL_SHOW_POSITION,
        InfoPanelItem::Velocity => &CMD_INFO_PANEL_SHOW_VELOCITY,
        InfoPanelItem::Angle => &CMD_INFO_PANEL_SHOW_ANGLE,
        InfoPanelItem::Zoom => &CMD_INFO_PANEL_SHOW_ZOOM,
    }
}
