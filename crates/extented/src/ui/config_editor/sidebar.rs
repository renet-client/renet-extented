//! Left sidebar: clean Aero section selector (`All`, `None`, `Invert`, and right-click/hover `Only`).

use std::collections::HashMap;

use renet_graphics::{ColorRgba, Corners};
use renet_text::{DEFAULT_TEXT_COLOR, FontPreset, TEXTALIGN_MC, TEXTALIGN_ML, TEXTALIGN_MR};
use renet_ui::{
    BUTTONFLAG_LEFT, BUTTONFLAG_RIGHT, LabelProperties, ScrollRegion, ScrollRegionParams, UiCtx,
    UiId, UiRect, font_icon,
};

use super::ConfigEditorHost;
use super::widgets::{
    ICON_RENDER_FLAGS, SECTION_BG, TEXT_MUTED, TEXT_SUBTLE_MOD, draw_aero_button,
    draw_icon_button, draw_panel_heading,
};
use crate::features::{
    ConfigEditorSource, ConfigFilterState, DdnetSection, EditorEntry, ExtentedSection,
    ddnet_section_counts, extented_section_counts,
};

/// Persistent UI state for the left sections sidebar.
pub struct SidebarUiState {
    pub scroll: ScrollRegion,
    pub all_btn: UiId,
    pub none_btn: UiId,
    pub inv_btn: UiId,
    pub ddnet_check_ids: [UiId; DdnetSection::ALL.len()],
    pub ddnet_only_ids: [UiId; DdnetSection::ALL.len()],
    pub extented_check_ids: [UiId; ExtentedSection::ALL.len()],
    pub extented_only_ids: [UiId; ExtentedSection::ALL.len()],
}

impl Default for SidebarUiState {
    fn default() -> Self {
        Self {
            scroll: ScrollRegion::new(),
            all_btn: UiId::new_unique(),
            none_btn: UiId::new_unique(),
            inv_btn: UiId::new_unique(),
            ddnet_check_ids: std::array::from_fn(|_| UiId::new_unique()),
            ddnet_only_ids: std::array::from_fn(|_| UiId::new_unique()),
            extented_check_ids: std::array::from_fn(|_| UiId::new_unique()),
            extented_only_ids: std::array::from_fn(|_| UiId::new_unique()),
        }
    }
}

/// Renders the left Aero sidebar listing config sections.
pub fn render_sidebar(
    ui: &mut UiCtx<'_>,
    host: &dyn ConfigEditorHost,
    rect: UiRect,
    source: ConfigEditorSource,
    entries: &[EditorEntry],
    filters: &mut ConfigFilterState,
    state: &mut SidebarUiState,
) {
    rect.draw(ui.gfx, SECTION_BG, Corners::ALL, 10.0);
    let inner = rect.margin(8.0);

    let is_var_source = matches!(source, ConfigEditorSource::Ddnet | ConfigEditorSource::Extented);
    if !is_var_source {
        let (hdr, body) = inner.h_split_top(20.0);
        draw_panel_heading(ui, &hdr, &host.localize("Sections"));
        let msg = match source {
            ConfigEditorSource::Binds => {
                host.localize("Binds mode: use the top search bar to filter key combos or commands.")
            }
            ConfigEditorSource::Extra => {
                host.localize("Extra mode: manage custom lines and inspect full config output.")
            }
            _ => String::new(),
        };
        ui.text.set_text_color(TEXT_MUTED);
        ui.do_label(
            &body.h_split_top(8.0).1,
            &msg,
            11.0,
            renet_text::TEXTALIGN_TL,
            &LabelProperties {
                max_width: body.w,
                ..LabelProperties::default()
            },
        );
        ui.text.set_text_color(DEFAULT_TEXT_COLOR);
        return;
    }

    let (hdr_row, list_rect) = inner.h_split_top(22.0);
    let list_rect = list_rect.h_split_top(6.0).1;

    let (hdr, btns) = hdr_row.v_split_right(82.0);
    draw_panel_heading(ui, &hdr, &host.localize("Sections"));

    let bw = ((btns.w - 4.0) / 3.0).max(22.0);
    let b_all = UiRect::new(btns.x, btns.y + 1.0, bw, 20.0);
    let b_none = UiRect::new(btns.x + bw + 2.0, btns.y + 1.0, bw, 20.0);
    let b_inv = UiRect::new(btns.x + (bw + 2.0) * 2.0, btns.y + 1.0, bw, 20.0);

    if draw_aero_button(ui, state.all_btn, &b_all, &host.localize("All"), false, 10.0, Corners::ALL) {
        match source {
            ConfigEditorSource::Ddnet => filters.ddnet_sections_mask = DdnetSection::ALL_MASK,
            ConfigEditorSource::Extented => filters.extented_sections_mask = ExtentedSection::ALL_MASK,
            _ => {}
        }
    }
    if draw_aero_button(ui, state.none_btn, &b_none, &host.localize("None"), false, 10.0, Corners::ALL) {
        match source {
            ConfigEditorSource::Ddnet => filters.ddnet_sections_mask = 0,
            ConfigEditorSource::Extented => filters.extented_sections_mask = 0,
            _ => {}
        }
    }
    if draw_icon_button(
        ui,
        state.inv_btn,
        &b_inv,
        font_icon::ARROWS_ROTATE,
        true,
        false,
        None,
        Some(&host.localize("Invert")),
    ) {
        match source {
            ConfigEditorSource::Ddnet => {
                filters.ddnet_sections_mask = !filters.ddnet_sections_mask & DdnetSection::ALL_MASK;
            }
            ConfigEditorSource::Extented => {
                filters.extented_sections_mask =
                    !filters.extented_sections_mask & ExtentedSection::ALL_MASK;
            }
            _ => {}
        }
    }

    let params = ScrollRegionParams {
        scrollbar_thickness: 10.0,
        scrollbar_margin: 3.0,
        scroll_unit: 22.0,
        ..ScrollRegionParams::default()
    };
    let mut content = list_rect;
    state.scroll.begin(ui, &mut content, Some(&params));

    match source {
        ConfigEditorSource::Ddnet => {
            let counts = ddnet_section_counts(entries);
            render_ddnet_section_rows(ui, host, &mut content, &counts, filters, state);
        }
        ConfigEditorSource::Extented => {
            let counts = extented_section_counts(entries);
            render_extented_section_rows(ui, host, &mut content, &counts, filters, state);
        }
        _ => {}
    }

    state.scroll.end(ui);
}

fn render_ddnet_section_rows(
    ui: &mut UiCtx<'_>,
    host: &dyn ConfigEditorHost,
    content: &mut UiRect,
    counts: &HashMap<DdnetSection, (usize, usize, usize)>,
    filters: &mut ConfigFilterState,
    state: &mut SidebarUiState,
) {
    for (idx, sec) in DdnetSection::ALL.iter().enumerate() {
        let (row, rest) = content.h_split_top(23.0);
        *content = rest.h_split_top(2.0).1;
        state.scroll.add_rect(&row, false);
        if state.scroll.rect_clipped(&row) {
            continue;
        }
        let bit = sec.bit();
        let checked = (filters.ddnet_sections_mask & bit) != 0;
        let solo = filters.ddnet_sections_mask == bit;
        let (total, modified, _) = counts.get(sec).copied().unwrap_or((0, 0, 0));
        match render_section_row(
            ui,
            &row,
            state.ddnet_check_ids[idx],
            state.ddnet_only_ids[idx],
            &host.localize(sec.label()),
            checked,
            solo,
            total,
            modified,
            &host.localize("Only"),
        ) {
            SectionRowAction::Toggle => filters.ddnet_sections_mask ^= bit,
            SectionRowAction::Solo => {
                filters.ddnet_sections_mask = if solo { DdnetSection::ALL_MASK } else { bit };
            }
            SectionRowAction::None => {}
        }
    }
}

fn render_extented_section_rows(
    ui: &mut UiCtx<'_>,
    host: &dyn ConfigEditorHost,
    content: &mut UiRect,
    counts: &HashMap<ExtentedSection, (usize, usize, usize)>,
    filters: &mut ConfigFilterState,
    state: &mut SidebarUiState,
) {
    for (idx, sec) in ExtentedSection::ALL.iter().enumerate() {
        let (row, rest) = content.h_split_top(23.0);
        *content = rest.h_split_top(2.0).1;
        state.scroll.add_rect(&row, false);
        if state.scroll.rect_clipped(&row) {
            continue;
        }
        let bit = sec.bit();
        let checked = (filters.extented_sections_mask & bit) != 0;
        let solo = filters.extented_sections_mask == bit;
        let (total, modified, _) = counts.get(sec).copied().unwrap_or((0, 0, 0));
        match render_section_row(
            ui,
            &row,
            state.extented_check_ids[idx],
            state.extented_only_ids[idx],
            &host.localize(sec.label()),
            checked,
            solo,
            total,
            modified,
            &host.localize("Only"),
        ) {
            SectionRowAction::Toggle => filters.extented_sections_mask ^= bit,
            SectionRowAction::Solo => {
                filters.extented_sections_mask =
                    if solo { ExtentedSection::ALL_MASK } else { bit };
            }
            SectionRowAction::None => {}
        }
    }
}

enum SectionRowAction {
    None,
    Toggle,
    Solo,
}

#[allow(clippy::too_many_arguments)]
fn render_section_row(
    ui: &mut UiCtx<'_>,
    row: &UiRect,
    check_id: UiId,
    only_id: UiId,
    label: &str,
    checked: bool,
    solo: bool,
    total: usize,
    modified: usize,
    only_tip: &str,
) -> SectionRowAction {
    let hovered = ui.ui.mouse_hovered(row);
    let bg = if checked {
        ColorRgba::new(1.0, 1.0, 1.0, if hovered { 0.14 } else { 0.08 })
    } else {
        ColorRgba::new(1.0, 1.0, 1.0, if hovered { 0.07 } else { 0.02 })
    };
    row.draw(ui.gfx, bg, Corners::ALL, 5.0);

    let (main_rect, only_rect) = row.v_split_right(22.0);
    let (box_rect, label_area) = main_rect.v_split_left(18.0);
    let box_sq = UiRect::new(box_rect.x + 4.0, box_rect.y + (box_rect.h - 12.0) * 0.5, 12.0, 12.0);
    box_sq.draw(
        ui.gfx,
        ColorRgba::new(1.0, 1.0, 1.0, if checked { 0.28 } else { 0.10 }),
        Corners::ALL,
        3.0,
    );
    if checked {
        ui.do_label(&box_sq, "X", 9.0, TEXTALIGN_MC, &LabelProperties::default());
    }

    let (text_rect, count_rect) = label_area.v_split_right(34.0);
    ui.text.set_text_color(if checked {
        DEFAULT_TEXT_COLOR
    } else {
        ColorRgba::new(1.0, 1.0, 1.0, 0.42)
    });
    ui.do_label(
        &text_rect.v_margin(2.0),
        label,
        11.0,
        TEXTALIGN_ML,
        &LabelProperties {
            max_width: (text_rect.w - 4.0).max(1.0),
            ellipsis_at_end: true,
            ..LabelProperties::default()
        },
    );

    let count_text = if modified > 0 {
        format!("{total}*")
    } else {
        total.to_string()
    };
    ui.text.set_text_color(if modified > 0 {
        TEXT_SUBTLE_MOD
    } else {
        TEXT_MUTED
    });
    ui.do_label(&count_rect, &count_text, 10.0, TEXTALIGN_MR, &LabelProperties::default());
    ui.text.set_text_color(DEFAULT_TEXT_COLOR);

    let mut action = SectionRowAction::None;
    let only_btn = only_rect.margin(2.0);
    if (hovered || solo)
        && draw_icon_button(
            ui,
            only_id,
            &only_btn,
            font_icon::EYE,
            true,
            solo,
            None,
            Some(only_tip),
        )
    {
        action = SectionRowAction::Solo;
    }

    // Also render tiny indicator dot when solo if icon font was skipped? No, draw_icon_button handles it cleanly.
    let _ = (FontPreset::IconFont, ICON_RENDER_FLAGS);

    let click = ui.do_button_logic(check_id, i32::from(checked), &main_rect, BUTTONFLAG_LEFT | BUTTONFLAG_RIGHT);
    if click == 1 {
        action = SectionRowAction::Toggle;
    } else if click == 2 {
        action = SectionRowAction::Solo;
    }
    action
}
