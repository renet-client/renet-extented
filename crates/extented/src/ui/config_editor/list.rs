//! Center panel: calm Aero variable list with inline editors, Binds tab, and Extra/Raw tab.

use std::collections::HashMap;

use renet_graphics::{ColorRgba, Corners};
use renet_text::{DEFAULT_TEXT_COLOR, FontPreset, TEXTALIGN_ML, TEXTALIGN_MR};
use renet_ui::{
    BUTTONFLAG_LEFT, DropDownState, LabelProperties, LineInput, ScrollRegion, ScrollRegionParams,
    UiCtx, UiId, UiRect, font_icon,
};

use super::ConfigEditorHost;
use super::widgets::{
    ICON_RENDER_FLAGS, ROW_BG, ROW_BG_ALT, ROW_BG_SELECTED, SECTION_BG, TEXT_MUTED,
    TEXT_SUBTLE_DANGER, TEXT_SUBTLE_MOD, TEXT_SUBTLE_UNSAVED, draw_aero_button, draw_bool_toggle,
    draw_icon_button, draw_panel_heading,
};
use crate::features::{
    BindEntry, ConfigEditorSource, ConfigFilterState, EditorEntry, EditorVarDomain, EditorVarValue,
    format_domain_summary,
};

/// Persistent UI state for the center panel.
pub struct ListUiState {
    pub scroll: ScrollRegion,
    pub row_select_ids: HashMap<String, UiId>,
    pub row_toggle_ids: HashMap<String, UiId>,
    pub row_minus_ids: HashMap<String, UiId>,
    pub row_plus_ids: HashMap<String, UiId>,
    pub row_reset_ids: HashMap<String, UiId>,
    pub row_color_ids: HashMap<String, UiId>,
    pub row_dropdowns: HashMap<String, DropDownState>,
    pub row_inputs: HashMap<String, LineInput>,

    // Binds tab
    pub bind_key_input: LineInput,
    pub bind_cmd_input: LineInput,
    pub bind_add_btn: UiId,
    pub bind_row_inputs: HashMap<String, LineInput>,
    pub bind_apply_ids: HashMap<String, UiId>,
    pub bind_delete_ids: HashMap<String, UiId>,
    pub bind_copy_ids: HashMap<String, UiId>,

    // Extra / Raw tab
    pub extra_add_input: LineInput,
    pub extra_add_btn: UiId,
    pub extra_row_inputs: Vec<LineInput>,
    pub extra_apply_ids: Vec<UiId>,
    pub extra_delete_ids: Vec<UiId>,
    pub raw_copy_all_btn: UiId,
    pub raw_scroll: ScrollRegion,
}

impl Default for ListUiState {
    fn default() -> Self {
        Self {
            scroll: ScrollRegion::new(),
            row_select_ids: HashMap::new(),
            row_toggle_ids: HashMap::new(),
            row_minus_ids: HashMap::new(),
            row_plus_ids: HashMap::new(),
            row_reset_ids: HashMap::new(),
            row_color_ids: HashMap::new(),
            row_dropdowns: HashMap::new(),
            row_inputs: HashMap::new(),
            bind_key_input: LineInput::with_size(64),
            bind_cmd_input: LineInput::with_size(256),
            bind_add_btn: UiId::new_unique(),
            bind_row_inputs: HashMap::new(),
            bind_apply_ids: HashMap::new(),
            bind_delete_ids: HashMap::new(),
            bind_copy_ids: HashMap::new(),
            extra_add_input: LineInput::with_size(256),
            extra_add_btn: UiId::new_unique(),
            extra_row_inputs: Vec::new(),
            extra_apply_ids: Vec::new(),
            extra_delete_ids: Vec::new(),
            raw_copy_all_btn: UiId::new_unique(),
            raw_scroll: ScrollRegion::new(),
        }
    }
}

impl ListUiState {
    fn id_for(map: &mut HashMap<String, UiId>, key: &str) -> UiId {
        *map.entry(key.to_owned()).or_insert_with(UiId::new_unique)
    }
}

/// Actions emitted by the center list back to the controller.
pub enum ListAction {
    None,
    SelectVar(String),
    ChangeVar {
        name: String,
        new_value: EditorVarValue,
    },
    ResetVar(String),
}

/// Renders the variable list for DDNet / Extented sources.
#[allow(clippy::too_many_arguments)]
pub fn render_variable_list(
    ui: &mut UiCtx<'_>,
    host: &mut dyn ConfigEditorHost,
    rect: UiRect,
    source: ConfigEditorSource,
    entries: &[EditorEntry],
    visible_indices: &[usize],
    selected_name: Option<&str>,
    filters: &ConfigFilterState,
    state: &mut ListUiState,
) -> ListAction {
    rect.draw(ui.gfx, SECTION_BG, Corners::ALL, 10.0);
    let inner = rect.margin(8.0);

    let (hdr, list_rect) = inner.h_split_top(20.0);
    let list_rect = list_rect.h_split_top(4.0).1;
    let summary = format!(
        "{}: {} / {}",
        host.localize("Variables"),
        visible_indices.len(),
        entries.len()
    );
    draw_panel_heading(ui, &hdr, &summary);

    if visible_indices.is_empty() {
        ui.text.set_text_color(TEXT_MUTED);
        ui.do_label(
            &list_rect,
            &host.localize("No config variables match the current filters."),
            12.0,
            renet_text::TEXTALIGN_MC,
            &LabelProperties::default(),
        );
        ui.text.set_text_color(DEFAULT_TEXT_COLOR);
        return ListAction::None;
    }

    let params = ScrollRegionParams {
        scrollbar_thickness: 12.0,
        scrollbar_margin: 4.0,
        scroll_unit: 38.0,
        ..ScrollRegionParams::default()
    };
    let mut content = list_rect;
    state.scroll.begin(ui, &mut content, Some(&params));

    let mut action = ListAction::None;
    for (vis_pos, &entry_idx) in visible_indices.iter().enumerate() {
        let (row, rest) = content.h_split_top(42.0);
        content = rest.h_split_top(3.0).1;
        state.scroll.add_rect(&row, false);
        if state.scroll.rect_clipped(&row) {
            continue;
        }
        let entry = &entries[entry_idx];
        let is_selected = selected_name == Some(entry.name);
        let row_act = render_variable_row(
            ui,
            host,
            &row,
            vis_pos,
            source,
            entry,
            is_selected,
            filters.reveal_sensitive,
            state,
        );
        if !matches!(row_act, ListAction::None) {
            action = row_act;
        }
    }

    state.scroll.end(ui);
    action
}

#[allow(clippy::too_many_arguments)]
fn render_variable_row(
    ui: &mut UiCtx<'_>,
    host: &mut dyn ConfigEditorHost,
    row: &UiRect,
    vis_pos: usize,
    source: ConfigEditorSource,
    entry: &EditorEntry,
    is_selected: bool,
    reveal_sensitive: bool,
    state: &mut ListUiState,
) -> ListAction {
    let hovered = ui.ui.mouse_hovered(row);
    let bg = if is_selected {
        ROW_BG_SELECTED
    } else if hovered {
        ColorRgba::new(1.0, 1.0, 1.0, 0.11)
    } else if vis_pos % 2 == 0 {
        ROW_BG
    } else {
        ROW_BG_ALT
    };
    row.draw(ui.gfx, bg, Corners::ALL, 5.0);

    let inner = row.margin_xy(renet_graphics::Vec2::new(8.0, 4.0));
    let (left_col, right_controls) = inner.v_split_right(230.0);
    let left_col = left_col.v_split_right(8.0).0;

    let (name_line, desc_line) = left_col.h_split_top(17.0);
    render_row_name_line(ui, &name_line, entry);

    ui.text.set_text_color(TEXT_MUTED);
    ui.do_label(
        &desc_line,
        entry.description,
        10.5,
        TEXTALIGN_ML,
        &LabelProperties {
            max_width: desc_line.w.max(1.0),
            ellipsis_at_end: true,
            ..LabelProperties::default()
        },
    );
    ui.text.set_text_color(DEFAULT_TEXT_COLOR);

    let (editor_rect, reset_rect) = right_controls.h_margin(6.0).v_split_right(22.0);
    let editor_rect = editor_rect.v_split_right(4.0).0;
    let mut action = ListAction::None;

    let key_prefix = match source {
        ConfigEditorSource::Ddnet => "d",
        ConfigEditorSource::Extented => "e",
        _ => "x",
    };
    let state_key = format!("{key_prefix}:{}", entry.name);

    if let Some(new_val) = render_inline_editor(
        ui,
        host,
        &editor_rect,
        &state_key,
        entry,
        reveal_sensitive,
        state,
    ) {
        action = ListAction::ChangeVar {
            name: entry.name.to_owned(),
            new_value: new_val,
        };
    }

    let can_reset = entry.is_modified() && !entry.read_only;
    if can_reset {
        let reset_id = ListUiState::id_for(&mut state.row_reset_ids, &state_key);
        if draw_icon_button(
            ui,
            reset_id,
            &reset_rect,
            font_icon::ARROW_ROTATE_LEFT,
            true,
            false,
            Some(TEXT_SUBTLE_MOD),
            Some(&host.localize("Reset to default")),
        ) {
            action = ListAction::ResetVar(entry.name.to_owned());
        }
    }

    let select_rect = UiRect::new(row.x, row.y, (right_controls.x - row.x).max(20.0), row.h);
    let sel_id = ListUiState::id_for(&mut state.row_select_ids, &state_key);
    if ui.do_button_logic(sel_id, i32::from(is_selected), &select_rect, BUTTONFLAG_LEFT) != 0
        && matches!(action, ListAction::None)
    {
        action = ListAction::SelectVar(entry.name.to_owned());
    }

    action
}

fn render_row_name_line(ui: &mut UiCtx<'_>, top: &UiRect, entry: &EditorEntry) {
    let mut x = top.x;
    if entry.read_only {
        let lock_r = UiRect::new(x, top.y, 14.0, top.h);
        ui.text.set_font_preset(FontPreset::IconFont);
        ui.text.set_render_flags(ICON_RENDER_FLAGS);
        ui.text.set_text_color(TEXT_SUBTLE_DANGER);
        ui.do_label(&lock_r, font_icon::LOCK, 10.0, TEXTALIGN_ML, &LabelProperties::default());
        ui.text.set_render_flags(0);
        ui.text.set_font_preset(FontPreset::DefaultFont);
        ui.text.set_text_color(DEFAULT_TEXT_COLOR);
        x += 15.0;
    }

    let domain_summary = format_domain_summary(&entry.domain);
    let right_w = 72.0;
    let domain_rect = UiRect::new(top.x + top.w - right_w, top.y, right_w, top.h);

    let mut suffix = String::new();
    if entry.is_modified() {
        suffix.push('*');
    }
    if entry.is_unsaved() {
        suffix.push('•');
    }

    let display_name = if suffix.is_empty() {
        entry.name.to_owned()
    } else {
        format!("{} {suffix}", entry.name)
    };
    let name_color = if entry.is_unsaved() {
        TEXT_SUBTLE_UNSAVED
    } else if entry.is_modified() {
        TEXT_SUBTLE_MOD
    } else {
        DEFAULT_TEXT_COLOR
    };

    let name_rect = UiRect::new(x, top.y, (domain_rect.x - x - 4.0).max(40.0), top.h);
    ui.text.set_text_color(name_color);
    ui.do_label(
        &name_rect,
        &display_name,
        12.0,
        TEXTALIGN_ML,
        &LabelProperties {
            max_width: name_rect.w,
            ellipsis_at_end: true,
            ..LabelProperties::default()
        },
    );
    ui.text.set_text_color(TEXT_MUTED);
    ui.do_label(
        &domain_rect,
        &domain_summary,
        10.0,
        TEXTALIGN_MR,
        &LabelProperties {
            max_width: domain_rect.w,
            ellipsis_at_end: true,
            ..LabelProperties::default()
        },
    );
    ui.text.set_text_color(DEFAULT_TEXT_COLOR);
}

fn render_inline_editor(
    ui: &mut UiCtx<'_>,
    host: &mut dyn ConfigEditorHost,
    rect: &UiRect,
    state_key: &str,
    entry: &EditorEntry,
    reveal_sensitive: bool,
    state: &mut ListUiState,
) -> Option<EditorVarValue> {
    if entry.read_only {
        let txt = entry.current.display_text(
            entry.sensitive,
            reveal_sensitive,
            matches!(entry.domain, EditorVarDomain::Color { alpha: true, .. }),
            entry.domain.darkest_lighting(),
        );
        ui.text.set_text_color(TEXT_MUTED);
        ui.do_label(rect, &txt, 11.0, TEXTALIGN_MR, &LabelProperties::default());
        ui.text.set_text_color(DEFAULT_TEXT_COLOR);
        return None;
    }

    match (&entry.domain, &entry.current) {
        (EditorVarDomain::Bool, EditorVarValue::Int(val)) => {
            let tid = ListUiState::id_for(&mut state.row_toggle_ids, state_key);
            let on_lbl = host.localize("On");
            let off_lbl = host.localize("Off");
            draw_bool_toggle(ui, tid, rect, *val, &on_lbl, &off_lbl).map(EditorVarValue::Int)
        }
        (EditorVarDomain::Choice { choices }, EditorVarValue::Int(val))
        | (EditorVarDomain::Int { choices, .. }, EditorVarValue::Int(val))
            if !choices.is_empty() =>
        {
            let dd = state.row_dropdowns.entry(state_key.to_owned()).or_default();
            let labels: Vec<String> = choices
                .iter()
                .map(|c| format!("{}: {}", c.value, host.localize(&c.label)))
                .collect();
            let refs: Vec<&str> = labels.iter().map(String::as_str).collect();
            let cur_idx = choices
                .iter()
                .position(|c| c.value == *val)
                .map(|i| i as i32)
                .unwrap_or(-1);
            let picked = ui.do_drop_down(rect, cur_idx, &refs, dd);
            if picked >= 0 && picked != cur_idx {
                choices
                    .get(picked as usize)
                    .map(|c| EditorVarValue::Int(c.value))
            } else {
                None
            }
        }
        (EditorVarDomain::Int { min, max, .. }, EditorVarValue::Int(val)) => {
            render_inline_int_editor(ui, rect, state_key, *val, *min, *max, state)
        }
        (EditorVarDomain::Color { alpha, .. }, EditorVarValue::Color(packed)) => {
            let cid = ListUiState::id_for(&mut state.row_color_ids, state_key);
            let (hex_rect, swatch_rect) = rect.v_split_right(36.0);
            let hex = entry
                .current
                .display_text(false, true, *alpha, entry.domain.darkest_lighting());
            ui.text.set_text_color(TEXT_MUTED);
            ui.do_label(
                &hex_rect.v_split_right(6.0).0,
                &hex,
                10.5,
                TEXTALIGN_MR,
                &LabelProperties::default(),
            );
            ui.text.set_text_color(DEFAULT_TEXT_COLOR);
            let mut next = *packed;
            host.color_picker_button(ui, &swatch_rect, &mut next, cid, *alpha);
            if next != *packed {
                Some(EditorVarValue::Color(next))
            } else {
                None
            }
        }
        (EditorVarDomain::Str { max_bytes }, EditorVarValue::Str(s)) => {
            let max_bytes = *max_bytes;
            let input = state
                .row_inputs
                .entry(state_key.to_owned())
                .or_insert_with(|| LineInput::with_size(max_bytes.clamp(16, 512) + 1));
            input.set_hidden(entry.sensitive && !reveal_sensitive);
            if !input.is_active() && *input.string() != *s {
                input.set(s);
            }
            if ui.do_edit_box(input, rect, 11.0, Corners::ALL, &[]) {
                Some(EditorVarValue::Str(input.string().to_owned()))
            } else {
                None
            }
        }
        _ => None,
    }
}

fn render_inline_int_editor(
    ui: &mut UiCtx<'_>,
    rect: &UiRect,
    state_key: &str,
    val: i32,
    min: i32,
    max: i32,
    state: &mut ListUiState,
) -> Option<EditorVarValue> {
    let (minus_rect, rest) = rect.v_split_left(20.0);
    let (edit_rect, plus_rect) = rest.v_margin(3.0).v_split_right(20.0);
    let edit_rect = edit_rect.v_split_right(3.0).0;

    let minus_id = ListUiState::id_for(&mut state.row_minus_ids, state_key);
    let plus_id = ListUiState::id_for(&mut state.row_plus_ids, state_key);
    let bounded = min != max;

    if draw_aero_button(ui, minus_id, &minus_rect, "-", false, 11.0, Corners::ALL) {
        let next = clamp_int(val.saturating_sub(1), min, max, bounded);
        return Some(EditorVarValue::Int(next));
    }
    if draw_aero_button(ui, plus_id, &plus_rect, "+", false, 11.0, Corners::ALL) {
        let next = clamp_int(val.saturating_add(1), min, max, bounded);
        return Some(EditorVarValue::Int(next));
    }

    let input = state
        .row_inputs
        .entry(state_key.to_owned())
        .or_insert_with(|| LineInput::with_size(24));
    let val_str = val.to_string();
    if !input.is_active() && *input.string() != val_str {
        input.set(&val_str);
    }
    if ui.do_edit_box(input, &edit_rect, 11.0, Corners::ALL, &[])
        && let Ok(parsed) = input.string().trim().parse::<i32>()
    {
        let in_range = !bounded || (parsed >= min && (max == 0 || parsed <= max));
        if in_range && parsed != val {
            return Some(EditorVarValue::Int(parsed));
        }
    }
    None
}

fn clamp_int(val: i32, min: i32, max: i32, bounded: bool) -> i32 {
    if !bounded {
        return val;
    }
    let mut out = val.max(min);
    if max != 0 {
        out = out.min(max);
    }
    out
}

/// Renders the Binds editor tab inside the center panel.
pub fn render_binds_panel(
    ui: &mut UiCtx<'_>,
    host: &mut dyn ConfigEditorHost,
    rect: UiRect,
    binds: &[BindEntry],
    visible_indices: &[usize],
    state: &mut ListUiState,
) -> Option<String> {
    rect.draw(ui.gfx, SECTION_BG, Corners::ALL, 10.0);
    let inner = rect.margin(8.0);
    let mut status_msg = None;

    let (add_bar, rest) = inner.h_split_top(24.0);
    let rest = rest.h_split_top(8.0).1;
    let (key_box, rest_add) = add_bar.v_split_left(140.0);
    let (cmd_box, add_btn_rect) = rest_add.v_split_left(6.0).1.v_split_right(26.0);
    let cmd_box = cmd_box.v_split_right(6.0).0;

    let key_ph = host.localize("Key (e.g. ctrl+x)");
    let cmd_ph = host.localize("Command (e.g. +hook)");
    state.bind_key_input.set_empty_text(Some(&key_ph));
    state.bind_cmd_input.set_empty_text(Some(&cmd_ph));
    ui.do_edit_box(&state.bind_key_input, &key_box, 11.5, Corners::ALL, &[]);
    ui.do_edit_box(&state.bind_cmd_input, &cmd_box, 11.5, Corners::ALL, &[]);

    if draw_icon_button(
        ui,
        state.bind_add_btn,
        &add_btn_rect,
        font_icon::PLUS,
        true,
        false,
        None,
        Some(&host.localize("Bind")),
    ) {
        let key_str = state.bind_key_input.string().trim().to_owned();
        let cmd_str = state.bind_cmd_input.string().trim().to_owned();
        if !key_str.is_empty() && !cmd_str.is_empty() && host.set_bind(&key_str, &cmd_str) {
            status_msg = Some(format!("Bound {key_str} -> {cmd_str}"));
            state.bind_key_input.clear();
            state.bind_cmd_input.clear();
        } else {
            status_msg = Some(host.localize("Invalid key name or empty command"));
        }
    }

    let (hdr, list_rect) = rest.h_split_top(20.0);
    draw_panel_heading(
        ui,
        &hdr,
        &format!("{}: {} / {}", host.localize("Binds"), visible_indices.len(), binds.len()),
    );

    let params = ScrollRegionParams {
        scrollbar_thickness: 12.0,
        scrollbar_margin: 4.0,
        scroll_unit: 26.0,
        ..ScrollRegionParams::default()
    };
    let mut content = list_rect.h_split_top(4.0).1;
    state.scroll.begin(ui, &mut content, Some(&params));

    for (pos, &idx) in visible_indices.iter().enumerate() {
        let (row, tail) = content.h_split_top(26.0);
        content = tail.h_split_top(3.0).1;
        state.scroll.add_rect(&row, false);
        if state.scroll.rect_clipped(&row) {
            continue;
        }
        let b = &binds[idx];
        row.draw(ui.gfx, if pos % 2 == 0 { ROW_BG } else { ROW_BG_ALT }, Corners::ALL, 5.0);
        let r = row.margin_xy(renet_graphics::Vec2::new(6.0, 3.0));
        let (key_r, right_r) = r.v_split_left(128.0);
        let (cmd_r, btns_r) = right_r.v_split_left(6.0).1.v_split_right(72.0);
        let cmd_r = cmd_r.v_split_right(6.0).0;

        ui.do_label(
            &key_r,
            &b.key_combo,
            11.0,
            TEXTALIGN_ML,
            &LabelProperties {
                max_width: key_r.w,
                ellipsis_at_end: true,
                ..LabelProperties::default()
            },
        );

        let input = state
            .bind_row_inputs
            .entry(b.key_combo.clone())
            .or_insert_with(|| LineInput::with_size(256));
        if !input.is_active() && *input.string() != b.command {
            input.set(&b.command);
        }
        ui.do_edit_box(input, &cmd_r, 11.0, Corners::ALL, &[]);

        let bw = 22.0;
        let apply_r = UiRect::new(btns_r.x, btns_r.y, bw, btns_r.h);
        let copy_r = UiRect::new(btns_r.x + bw + 3.0, btns_r.y, bw, btns_r.h);
        let del_r = UiRect::new(btns_r.x + (bw + 3.0) * 2.0, btns_r.y, bw, btns_r.h);
        let apply_id = ListUiState::id_for(&mut state.bind_apply_ids, &b.key_combo);
        let copy_id = ListUiState::id_for(&mut state.bind_copy_ids, &b.key_combo);
        let del_id = ListUiState::id_for(&mut state.bind_delete_ids, &b.key_combo);

        if draw_icon_button(ui, apply_id, &apply_r, font_icon::PLAY, true, false, None, Some(&host.localize("Apply"))) {
            let new_cmd = input.string().trim().to_owned();
            if host.set_bind(&b.key_combo, &new_cmd) {
                status_msg = Some(format!("Updated bind {}", b.key_combo));
            }
        }
        if draw_icon_button(ui, copy_id, &copy_r, font_icon::COPY, true, false, None, Some(&host.localize("Copy bind"))) {
            let escaped = b.command.replace('"', "\\\"");
            host.copy_to_clipboard(ui, &format!("bind {} \"{escaped}\"", b.key_combo));
            status_msg = Some(format!("Copied bind {}", b.key_combo));
        }
        if draw_icon_button(ui, del_id, &del_r, font_icon::TRASH, true, false, Some(TEXT_SUBTLE_DANGER), Some(&host.localize("Unbind"))) {
            host.unbind_slot(b.key, b.modifier_mask);
            status_msg = Some(format!("Unbound {}", b.key_combo));
        }
    }

    state.scroll.end(ui);
    status_msg
}

/// Renders the Extra lines & full `save_lines()` raw preview panel.
pub fn render_extra_panel(
    ui: &mut UiCtx<'_>,
    host: &mut dyn ConfigEditorHost,
    rect: UiRect,
    unknown_lines: &[String],
    raw_lines: &[String],
    state: &mut ListUiState,
) -> Option<String> {
    rect.draw(ui.gfx, SECTION_BG, Corners::ALL, 10.0);
    let inner = rect.margin(8.0);
    let mut status_msg = None;

    let (top_half, bottom_half) = inner.h_split_mid(10.0);

    let (hdr1, rest1) = top_half.h_split_top(20.0);
    draw_panel_heading(
        ui,
        &hdr1,
        &format!("{} ({})", host.localize("Custom / unknown cfg lines"), unknown_lines.len()),
    );
    let (add_row, list1) = rest1.h_split_top(24.0);
    let (add_box, add_btn) = add_row.v_split_right(26.0);
    let add_box = add_box.v_split_right(6.0).0;
    let ph = host.localize("Add custom cfg line...");
    state.extra_add_input.set_empty_text(Some(&ph));
    ui.do_edit_box(&state.extra_add_input, &add_box, 11.0, Corners::ALL, &[]);
    if draw_icon_button(
        ui,
        state.extra_add_btn,
        &add_btn,
        font_icon::PLUS,
        true,
        false,
        None,
        Some(&host.localize("Add")),
    ) {
        let line = state.extra_add_input.string().trim().to_owned();
        if !line.is_empty() {
            host.add_unknown_command(line);
            state.extra_add_input.clear();
            status_msg = Some(host.localize("Added custom cfg line"));
        }
    }

    while state.extra_row_inputs.len() < unknown_lines.len() {
        state.extra_row_inputs.push(LineInput::with_size(256));
        state.extra_apply_ids.push(UiId::new_unique());
        state.extra_delete_ids.push(UiId::new_unique());
    }
    let params = ScrollRegionParams {
        scrollbar_thickness: 10.0,
        scrollbar_margin: 3.0,
        scroll_unit: 24.0,
        ..ScrollRegionParams::default()
    };
    let mut c1 = list1.h_split_top(6.0).1;
    state.scroll.begin(ui, &mut c1, Some(&params));
    for (i, line) in unknown_lines.iter().enumerate() {
        let (row, tail) = c1.h_split_top(24.0);
        c1 = tail.h_split_top(3.0).1;
        state.scroll.add_rect(&row, false);
        if state.scroll.rect_clipped(&row) {
            continue;
        }
        let (box_r, btns) = row.v_split_right(50.0);
        let box_r = box_r.v_split_right(6.0).0;
        let inp = &state.extra_row_inputs[i];
        if !inp.is_active() && *inp.string() != *line {
            inp.set(line);
        }
        ui.do_edit_box(inp, &box_r, 11.0, Corners::ALL, &[]);
        let (ap_r, del_r) = btns.v_split_mid(4.0);
        if draw_icon_button(ui, state.extra_apply_ids[i], &ap_r, font_icon::PLAY, true, false, None, Some(&host.localize("Apply"))) {
            let updated = inp.string().trim().to_owned();
            if host.set_unknown_command(i, updated) {
                status_msg = Some(host.localize("Updated custom line"));
            }
        }
        if draw_icon_button(ui, state.extra_delete_ids[i], &del_r, font_icon::TRASH, true, false, Some(TEXT_SUBTLE_DANGER), None) {
            host.remove_unknown_command(i);
            status_msg = Some(host.localize("Removed custom line"));
        }
    }
    state.scroll.end(ui);

    let (hdr2, list2) = bottom_half.h_split_top(22.0);
    let (hdr2_lbl, copy_all_r) = hdr2.v_split_right(26.0);
    draw_panel_heading(
        ui,
        &hdr2_lbl,
        &format!("{} ({})", host.localize("Generated settings_ddnet.cfg output"), raw_lines.len()),
    );
    if draw_icon_button(
        ui,
        state.raw_copy_all_btn,
        &copy_all_r,
        font_icon::COPY,
        true,
        false,
        None,
        Some(&host.localize("Copy all")),
    ) {
        host.copy_to_clipboard(ui, &raw_lines.join("\n"));
        status_msg = Some(host.localize("Copied full cfg output to clipboard"));
    }

    let mut c2 = list2.h_split_top(4.0).1;
    state.raw_scroll.begin(ui, &mut c2, Some(&params));
    for line in raw_lines {
        let (row, tail) = c2.h_split_top(16.0);
        c2 = tail;
        state.raw_scroll.add_rect(&row, false);
        if state.raw_scroll.rect_clipped(&row) {
            continue;
        }
        ui.text.set_text_color(TEXT_MUTED);
        ui.do_label(
            &row,
            line,
            10.5,
            TEXTALIGN_ML,
            &LabelProperties {
                max_width: row.w,
                ellipsis_at_end: true,
                ..LabelProperties::default()
            },
        );
        ui.text.set_text_color(DEFAULT_TEXT_COLOR);
    }
    state.raw_scroll.end(ui);
    status_msg
}
