//! Right inspector panel: calm Aero layout for metadata, diff, available values, and snippets.

use renet_console::color::ColorHSLA;
use renet_graphics::{ColorRgba, Corners};
use renet_text::{DEFAULT_TEXT_COLOR, TEXTALIGN_ML, TEXTALIGN_TL};
use renet_ui::{
    LabelProperties, LineInput, ScrollRegion, ScrollRegionParams, UiCtx, UiId, UiRect, font_icon,
};

use super::ConfigEditorHost;
use super::widgets::{
    SECTION_BG, TEXT_MUTED, TEXT_SUBTLE_DANGER, TEXT_SUBTLE_MOD, TEXT_SUBTLE_UNSAVED,
    draw_aero_button, draw_icon_button, draw_panel_heading,
};
use crate::features::{
    EditorEntry, EditorVarDomain, EditorVarValue, ValueChoice, format_domain_summary,
    parse_color_input,
};

/// Persistent UI state for the right inspector panel.
pub struct InspectorUiState {
    pub scroll: ScrollRegion,
    pub value_input: LineInput,
    pub synced_key: String,
    pub apply_btn: UiId,
    pub reset_btn: UiId,
    pub revert_disk_btn: UiId,
    pub clear_str_btn: UiId,
    pub color_picker_id: UiId,
    pub step_minus10_btn: UiId,
    pub step_minus1_btn: UiId,
    pub step_plus1_btn: UiId,
    pub step_plus10_btn: UiId,
    pub copy_cmd_btn: UiId,
    pub run_cmd_btn: UiId,
    pub choice_ids: Vec<UiId>,
}

impl Default for InspectorUiState {
    fn default() -> Self {
        Self {
            scroll: ScrollRegion::new(),
            value_input: LineInput::with_size(512),
            synced_key: String::new(),
            apply_btn: UiId::new_unique(),
            reset_btn: UiId::new_unique(),
            revert_disk_btn: UiId::new_unique(),
            clear_str_btn: UiId::new_unique(),
            color_picker_id: UiId::new_unique(),
            step_minus10_btn: UiId::new_unique(),
            step_minus1_btn: UiId::new_unique(),
            step_plus1_btn: UiId::new_unique(),
            step_plus10_btn: UiId::new_unique(),
            copy_cmd_btn: UiId::new_unique(),
            run_cmd_btn: UiId::new_unique(),
            choice_ids: Vec::new(),
        }
    }
}

/// Action returned from the inspector to the controller.
pub enum InspectorAction {
    None,
    SetValue(EditorVarValue),
    ResetDefault,
    Status(String),
}

/// Renders the right variable inspector panel.
pub fn render_inspector(
    ui: &mut UiCtx<'_>,
    host: &mut dyn ConfigEditorHost,
    rect: UiRect,
    entry: Option<&EditorEntry>,
    reveal_sensitive: bool,
    state: &mut InspectorUiState,
) -> InspectorAction {
    rect.draw(ui.gfx, SECTION_BG, Corners::ALL, 10.0);
    let inner = rect.margin(10.0);

    let Some(entry) = entry else {
        ui.text.set_text_color(TEXT_MUTED);
        ui.do_label(
            &inner,
            &host.localize("Select a variable to inspect its available values, flags, and file diff."),
            12.0,
            renet_text::TEXTALIGN_MC,
            &LabelProperties {
                max_width: inner.w,
                ..LabelProperties::default()
            },
        );
        ui.text.set_text_color(DEFAULT_TEXT_COLOR);
        return InspectorAction::None;
    };

    let (hdr, body) = inner.h_split_top(20.0);
    draw_panel_heading(ui, &hdr, &host.localize("Inspector"));

    let params = ScrollRegionParams {
        scrollbar_thickness: 10.0,
        scrollbar_margin: 3.0,
        scroll_unit: 24.0,
        ..ScrollRegionParams::default()
    };
    let mut content = body.h_split_top(6.0).1;
    state.scroll.begin(ui, &mut content, Some(&params));

    let mut action = InspectorAction::None;
    render_identity_block(ui, host, &mut content, entry, &mut state.scroll);
    render_description_block(ui, &mut content, entry, &mut state.scroll);

    if let Some(a) = render_values_diff_block(ui, host, &mut content, entry, reveal_sensitive, state) {
        action = a;
    }
    if let Some(a) = render_domain_and_choices_block(ui, host, &mut content, entry, reveal_sensitive, state) {
        action = a;
    }
    if let Some(a) = render_console_snippets_block(ui, host, &mut content, entry, reveal_sensitive, state) {
        action = a;
    }

    state.scroll.end(ui);
    action
}

fn render_identity_block(
    ui: &mut UiCtx<'_>,
    host: &dyn ConfigEditorHost,
    content: &mut UiRect,
    entry: &EditorEntry,
    scroll: &mut ScrollRegion,
) {
    let (name_r, rest) = content.h_split_top(22.0);
    *content = rest.h_split_top(2.0).1;
    scroll.add_rect(&name_r, false);
    ui.do_label(
        &name_r,
        entry.name,
        14.0,
        TEXTALIGN_ML,
        &LabelProperties {
            max_width: name_r.w,
            ellipsis_at_end: true,
            ..LabelProperties::default()
        },
    );

    let flags_line = entry.flag_badges().join(", ");
    let sub_text = if flags_line.is_empty() {
        format!("{}  •  {}", entry.cpp_name, host.localize(entry.section_label))
    } else {
        format!(
            "{}  •  {}  •  {flags_line}",
            entry.cpp_name,
            host.localize(entry.section_label)
        )
    };
    let (sub_r, rest) = content.h_split_top(16.0);
    *content = rest.h_split_top(8.0).1;
    scroll.add_rect(&sub_r, false);
    ui.text.set_text_color(TEXT_MUTED);
    ui.do_label(
        &sub_r,
        &sub_text,
        10.0,
        TEXTALIGN_ML,
        &LabelProperties {
            max_width: sub_r.w,
            ellipsis_at_end: true,
            ..LabelProperties::default()
        },
    );
    ui.text.set_text_color(DEFAULT_TEXT_COLOR);
}

fn render_description_block(
    ui: &mut UiCtx<'_>,
    content: &mut UiRect,
    entry: &EditorEntry,
    scroll: &mut ScrollRegion,
) {
    let text = if entry.description.is_empty() {
        "—"
    } else {
        entry.description
    };
    let box_h = ui
        .text
        .text_bounding_box(ui.gfx, 11.0, text, None, (content.w - 12.0).max(40.0), 0.0, 0)
        .h
        .max(18.0)
        + 12.0;
    let (box_r, rest) = content.h_split_top(box_h);
    *content = rest.h_split_top(8.0).1;
    scroll.add_rect(&box_r, false);
    if scroll.rect_clipped(&box_r) {
        return;
    }
    box_r.draw(ui.gfx, ColorRgba::new(0.0, 0.0, 0.0, 0.22), Corners::ALL, 6.0);
    let inner = box_r.margin(6.0);
    ui.text.set_text_color(ColorRgba::new(1.0, 1.0, 1.0, 0.88));
    ui.do_label(
        &inner,
        text,
        11.0,
        TEXTALIGN_TL,
        &LabelProperties {
            max_width: inner.w,
            ..LabelProperties::default()
        },
    );
    ui.text.set_text_color(DEFAULT_TEXT_COLOR);
}

fn render_values_diff_block(
    ui: &mut UiCtx<'_>,
    host: &dyn ConfigEditorHost,
    content: &mut UiRect,
    entry: &EditorEntry,
    reveal_sensitive: bool,
    state: &mut InspectorUiState,
) -> Option<InspectorAction> {
    let alpha = matches!(entry.domain, EditorVarDomain::Color { alpha: true, .. });
    let darkest = entry.domain.darkest_lighting();

    let (box_r, rest) = content.h_split_top(86.0);
    *content = rest.h_split_top(8.0).1;
    state.scroll.add_rect(&box_r, false);
    if state.scroll.rect_clipped(&box_r) {
        return None;
    }
    box_r.draw(ui.gfx, ColorRgba::new(0.0, 0.0, 0.0, 0.22), Corners::ALL, 6.0);
    let inner = box_r.margin(7.0);

    let cur_str = entry.current.display_text(entry.sensitive, reveal_sensitive, alpha, darkest);
    let def_str = entry.default.display_text(entry.sensitive, reveal_sensitive, alpha, darkest);
    let disk_str = match &entry.disk {
        Some(v) => v.display_text(entry.sensitive, reveal_sensitive, alpha, darkest),
        None => format!("{} ({})", host.localize("default / omitted"), def_str),
    };

    let (r1, rem) = inner.h_split_top(22.0);
    let (r2, r3) = rem.h_split_top(3.0).1.h_split_top(22.0);
    let r3 = r3.h_split_top(3.0).1;

    render_kv_row(ui, &r1, &host.localize("Current"), &cur_str, DEFAULT_TEXT_COLOR);
    let (r2_kv, r2_btn) = r2.v_split_right(22.0);
    render_kv_row(
        ui,
        &r2_kv,
        &host.localize("Default"),
        &def_str,
        if entry.is_modified() { TEXT_SUBTLE_MOD } else { TEXT_MUTED },
    );
    if entry.is_modified()
        && !entry.read_only
        && draw_icon_button(
            ui,
            state.reset_btn,
            &r2_btn,
            font_icon::ARROW_ROTATE_LEFT,
            true,
            false,
            Some(TEXT_SUBTLE_MOD),
            Some(&host.localize("Reset to default")),
        )
    {
        return Some(InspectorAction::ResetDefault);
    }

    let (r3_kv, r3_btn) = r3.v_split_right(22.0);
    render_kv_row(
        ui,
        &r3_kv,
        &host.localize("On disk"),
        &disk_str,
        if entry.is_unsaved() { TEXT_SUBTLE_UNSAVED } else { TEXT_MUTED },
    );
    if entry.is_unsaved() && !entry.read_only {
        let disk_val = entry.disk.clone().unwrap_or_else(|| entry.default.clone());
        if draw_icon_button(
            ui,
            state.revert_disk_btn,
            &r3_btn,
            font_icon::UNDO,
            true,
            false,
            Some(TEXT_SUBTLE_UNSAVED),
            Some(&host.localize("Revert")),
        ) {
            return Some(InspectorAction::SetValue(disk_val));
        }
    }
    None
}

fn render_kv_row(ui: &mut UiCtx<'_>, rect: &UiRect, key: &str, val: &str, val_color: ColorRgba) {
    let (k_r, v_r) = rect.v_split_left(64.0);
    ui.text.set_text_color(TEXT_MUTED);
    ui.do_label(&k_r, key, 10.5, TEXTALIGN_ML, &LabelProperties::default());
    ui.text.set_text_color(val_color);
    ui.do_label(
        &v_r,
        val,
        11.0,
        TEXTALIGN_ML,
        &LabelProperties {
            max_width: v_r.w,
            ellipsis_at_end: true,
            ..LabelProperties::default()
        },
    );
    ui.text.set_text_color(DEFAULT_TEXT_COLOR);
}

fn render_domain_and_choices_block(
    ui: &mut UiCtx<'_>,
    host: &mut dyn ConfigEditorHost,
    content: &mut UiRect,
    entry: &EditorEntry,
    reveal_sensitive: bool,
    state: &mut InspectorUiState,
) -> Option<InspectorAction> {
    let (hdr, rest) = content.h_split_top(18.0);
    *content = rest.h_split_top(4.0).1;
    state.scroll.add_rect(&hdr, false);
    draw_panel_heading(
        ui,
        &hdr,
        &format!("{}: {}", host.localize("Available values"), format_domain_summary(&entry.domain)),
    );

    if entry.read_only {
        let (ro_r, rest) = content.h_split_top(24.0);
        *content = rest.h_split_top(8.0).1;
        state.scroll.add_rect(&ro_r, false);
        ui.text.set_text_color(TEXT_SUBTLE_DANGER);
        ui.do_label(&ro_r, &host.localize("Variable is currently read-only."), 11.0, TEXTALIGN_ML, &LabelProperties::default());
        ui.text.set_text_color(DEFAULT_TEXT_COLOR);
        return None;
    }

    let mut action = None;

    if let (EditorVarDomain::Color { alpha, .. }, EditorVarValue::Color(packed)) =
        (&entry.domain, &entry.current)
    {
        let darkest = entry.domain.darkest_lighting();
        let hsla = ColorHSLA::from_packed(*packed, *alpha).unclamp_lighting(darkest);
        let rgba = hsla.to_rgba();
        let (pick_r, rest) = content.h_split_top(22.0);
        *content = rest.h_split_top(4.0).1;
        state.scroll.add_rect(&pick_r, false);
        let (info_r, swatch_r) = pick_r.v_split_right(44.0);
        let info_str = format!(
            "H:{}° S:{}% L:{}%  RGB({},{},{})",
            (hsla.x * 360.0).round() as i32,
            (hsla.y * 100.0).round() as i32,
            (hsla.z * 100.0).round() as i32,
            (rgba.x * 255.0).round() as i32,
            (rgba.y * 255.0).round() as i32,
            (rgba.z * 255.0).round() as i32,
        );
        ui.text.set_text_color(TEXT_MUTED);
        ui.do_label(&info_r, &info_str, 10.0, TEXTALIGN_ML, &LabelProperties::default());
        ui.text.set_text_color(DEFAULT_TEXT_COLOR);
        let mut next = *packed;
        host.color_picker_button(ui, &swatch_r, &mut next, state.color_picker_id, *alpha);
        if next != *packed {
            action = Some(InspectorAction::SetValue(EditorVarValue::Color(next)));
        }
    }

    let alpha = matches!(entry.domain, EditorVarDomain::Color { alpha: true, .. });
    let darkest = entry.domain.darkest_lighting();
    let current_text = entry.current.display_text(entry.sensitive, reveal_sensitive, alpha, darkest);
    let key_tag = format!("{}:{current_text}", entry.name);
    if !state.value_input.is_active() && state.synced_key != key_tag {
        state.value_input.set(&current_text);
        state.synced_key = key_tag;
    }
    state.value_input.set_hidden(entry.sensitive && !reveal_sensitive);

    let (edit_row, rest) = content.h_split_top(22.0);
    *content = rest.h_split_top(6.0).1;
    state.scroll.add_rect(&edit_row, false);
    let (inp_r, apply_r) = edit_row.v_split_right(26.0);
    let inp_r = inp_r.v_split_right(4.0).0;
    ui.do_edit_box(&state.value_input, &inp_r, 11.0, Corners::ALL, &[]);
    if draw_icon_button(
        ui,
        state.apply_btn,
        &apply_r,
        font_icon::PLAY,
        true,
        false,
        None,
        Some(&host.localize("Apply")),
    ) {
        let raw = state.value_input.string().to_owned();
        if let Some(parsed) = parse_editor_input(&entry.domain, &raw) {
            action = Some(InspectorAction::SetValue(parsed));
        } else {
            action = Some(InspectorAction::Status(host.localize("Invalid value for this variable")));
        }
    }

    if let (EditorVarDomain::Int { min, max, .. }, EditorVarValue::Int(cur)) =
        (&entry.domain, &entry.current)
    {
        let (step_row, rest) = content.h_split_top(20.0);
        *content = rest.h_split_top(6.0).1;
        state.scroll.add_rect(&step_row, false);
        let bw = (step_row.w - 12.0) / 4.0;
        let steps = [
            (state.step_minus10_btn, "-10", -10),
            (state.step_minus1_btn, "-1", -1),
            (state.step_plus1_btn, "+1", 1),
            (state.step_plus10_btn, "+10", 10),
        ];
        for (i, (bid, lbl, delta)) in steps.into_iter().enumerate() {
            let r = UiRect::new(step_row.x + i as f32 * (bw + 4.0), step_row.y, bw, 20.0);
            if draw_aero_button(ui, bid, &r, lbl, false, 10.5, Corners::ALL) {
                let mut next = cur.saturating_add(delta);
                if *min != *max {
                    next = next.max(*min);
                    if *max != 0 {
                        next = next.min(*max);
                    }
                }
                action = Some(InspectorAction::SetValue(EditorVarValue::Int(next)));
            }
        }
    }

    if let (EditorVarDomain::Str { max_bytes }, EditorVarValue::Str(s)) = (&entry.domain, &entry.current) {
        let (str_row, rest) = content.h_split_top(20.0);
        *content = rest.h_split_top(6.0).1;
        state.scroll.add_rect(&str_row, false);
        let (len_r, clr_r) = str_row.v_split_right(22.0);
        ui.text.set_text_color(TEXT_MUTED);
        ui.do_label(&len_r, &format!("{} / {} bytes", s.len(), max_bytes), 10.0, TEXTALIGN_ML, &LabelProperties::default());
        ui.text.set_text_color(DEFAULT_TEXT_COLOR);
        if !s.is_empty()
            && draw_icon_button(
                ui,
                state.clear_str_btn,
                &clr_r,
                font_icon::TRASH,
                true,
                false,
                Some(TEXT_SUBTLE_DANGER),
                Some(&host.localize("Clear")),
            )
        {
            action = Some(InspectorAction::SetValue(EditorVarValue::Str(String::new())));
        }
    }

    let choices: Vec<ValueChoice> = match &entry.domain {
        EditorVarDomain::Bool => vec![
            ValueChoice { value: 0, label: host.localize("Off") },
            ValueChoice { value: 1, label: host.localize("On") },
        ],
        EditorVarDomain::Int { choices, .. } | EditorVarDomain::Choice { choices } => choices.clone(),
        _ => Vec::new(),
    };
    if !choices.is_empty() {
        while state.choice_ids.len() < choices.len() {
            state.choice_ids.push(UiId::new_unique());
        }
        let cur_int = match entry.current {
            EditorVarValue::Int(v) => v,
            _ => i32::MIN,
        };
        for (i, ch) in choices.iter().enumerate() {
            let (c_r, rest) = content.h_split_top(21.0);
            *content = rest.h_split_top(3.0).1;
            state.scroll.add_rect(&c_r, false);
            if state.scroll.rect_clipped(&c_r) {
                continue;
            }
            let active = cur_int == ch.value;
            let text = format!("{} = {}", ch.value, host.localize(&ch.label));
            if draw_aero_button(ui, state.choice_ids[i], &c_r, &text, active, 10.5, Corners::ALL) {
                action = Some(InspectorAction::SetValue(EditorVarValue::Int(ch.value)));
            }
        }
        *content = content.h_split_top(6.0).1;
    }

    action
}

fn render_console_snippets_block(
    ui: &mut UiCtx<'_>,
    host: &mut dyn ConfigEditorHost,
    content: &mut UiRect,
    entry: &EditorEntry,
    reveal_sensitive: bool,
    state: &mut InspectorUiState,
) -> Option<InspectorAction> {
    let (hdr, rest) = content.h_split_top(18.0);
    *content = rest.h_split_top(4.0).1;
    state.scroll.add_rect(&hdr, false);
    draw_panel_heading(ui, &hdr, &host.localize("Console command"));

    let snippet = entry.command_snippet(reveal_sensitive);
    let (cmd_r, _) = content.h_split_top(22.0);
    state.scroll.add_rect(&cmd_r, false);
    cmd_r.draw(ui.gfx, ColorRgba::new(0.0, 0.0, 0.0, 0.25), Corners::ALL, 5.0);
    let (txt_r, btns_r) = cmd_r.v_split_right(46.0);
    ui.do_label(
        &txt_r.v_margin(5.0),
        &snippet,
        10.5,
        TEXTALIGN_ML,
        &LabelProperties {
            max_width: (txt_r.w - 8.0).max(1.0),
            ellipsis_at_end: true,
            ..LabelProperties::default()
        },
    );
    let (cp_r, run_r) = btns_r.v_split_mid(2.0);
    if draw_icon_button(ui, state.copy_cmd_btn, &cp_r, font_icon::COPY, true, false, None, Some(&host.localize("Copy command"))) {
        host.copy_to_clipboard(ui, &snippet);
        return Some(InspectorAction::Status(format!("Copied: {snippet}")));
    }
    if draw_icon_button(ui, state.run_cmd_btn, &run_r, font_icon::PLAY, !entry.read_only, false, None, Some(&host.localize("Execute in console"))) {
        host.execute_console_line(&snippet);
        return Some(InspectorAction::Status(format!("Executed: {snippet}")));
    }
    None
}

fn parse_editor_input(domain: &EditorVarDomain, raw: &str) -> Option<EditorVarValue> {
    match domain {
        EditorVarDomain::Bool => {
            let v = raw.trim().parse::<i32>().ok()?;
            Some(EditorVarValue::Int(i32::from(v != 0)))
        }
        EditorVarDomain::Int { min, max, .. } => {
            let mut v = raw.trim().parse::<i32>().ok()?;
            if *min != *max {
                v = v.max(*min);
                if *max != 0 {
                    v = v.min(*max);
                }
            }
            Some(EditorVarValue::Int(v))
        }
        EditorVarDomain::Choice { choices } => {
            let v = raw.trim().parse::<i32>().ok()?;
            let max_i = choices.len().saturating_sub(1) as i32;
            Some(EditorVarValue::Int(v.clamp(0, max_i)))
        }
        EditorVarDomain::Color { alpha, .. } => {
            parse_color_input(raw, *alpha, domain.darkest_lighting()).map(EditorVarValue::Color)
        }
        EditorVarDomain::Str { max_bytes } => {
            let mut s = raw.to_owned();
            while s.len() > *max_bytes {
                s.pop();
            }
            Some(EditorVarValue::Str(s))
        }
    }
}
