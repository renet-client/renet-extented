//! Native DDNet `PopupMenu` implementations for Filters & File actions.

use std::cell::RefCell;
use std::rc::Rc;

use renet_graphics::{ColorRgba, Corners};
use renet_text::{DEFAULT_TEXT_COLOR, FontPreset, TEXTALIGN_ML};
use renet_ui::{
    HOTKEY_ESCAPE, LabelProperties, POPUP_BORDER, POPUP_MARGIN, PopupMenu, PopupResult, UiCtx,
    UiId, UiRect, font_icon,
};

use super::widgets::{ICON_RENDER_FLAGS, TEXT_MUTED, draw_aero_button, draw_panel_heading};
use crate::features::{
    ConfigEditorSource, ConfigFilterState, FlagFilter, SortMode, StateFilter, TypeFilter,
};

const POPUP_OUTER_FRAME: f32 = (POPUP_BORDER + POPUP_MARGIN) * 2.0;
const POPUP_INNER_MARGIN: f32 = 4.0;
const POPUP_TOTAL_FRAME: f32 = POPUP_OUTER_FRAME + POPUP_INNER_MARGIN * 2.0;

const FILTERS_POPUP_WIDTH: f32 = 336.0;
const SECTION_HDR_H: f32 = 16.0;
const SECTION_HDR_GAP: f32 = 2.0;
const GRID_ROW_H: f32 = 20.0;
const GRID_ROW_GAP: f32 = 3.0;
const GRID_AFTER_GAP: f32 = 4.0;
const FILTER_ACTION_ROW_H: f32 = 22.0;
const FILTER_RESET_GAP: f32 = 6.0;

const FILE_POPUP_WIDTH: f32 = 232.0;
const FILE_INFO_H: f32 = 18.0;
const FILE_INFO_GAP: f32 = 4.0;
const FILE_ITEM_H: f32 = 22.0;
const FILE_ITEM_GAP: f32 = 2.0;

const TYPE_GRID_COLS: usize = 2;
const STATE_GRID_COLS: usize = 2;
const FLAG_GRID_COLS: usize = 2;
const SORT_GRID_COLS: usize = 2;

const fn pill_grid_section_height(item_count: usize, cols: usize) -> f32 {
    let rows = item_count.div_ceil(cols);
    let rows_h = if rows == 0 {
        0.0
    } else {
        rows as f32 * GRID_ROW_H + (rows - 1) as f32 * GRID_ROW_GAP
    };
    SECTION_HDR_H + SECTION_HDR_GAP + rows_h + GRID_AFTER_GAP
}

/// Shared filter state edited live by the Filters popup.
pub struct FiltersPopupData {
    pub source: ConfigEditorSource,
    pub filters: ConfigFilterState,
    pub auto_save: bool,
    pub changed: bool,
    pub localize_fn: Option<Rc<dyn Fn(&str) -> String>>,
    type_ids: [UiId; TypeFilter::ALL_LIST.len()],
    state_ids: [UiId; StateFilter::ALL_LIST.len()],
    flag_ids: [UiId; FlagFilter::ALL_LIST.len()],
    sort_ids: [UiId; SortMode::ALL_LIST.len()],
    reveal_id: UiId,
    autosave_id: UiId,
    reset_id: UiId,
}

impl Default for FiltersPopupData {
    fn default() -> Self {
        Self::new()
    }
}

impl FiltersPopupData {
    pub fn new() -> Self {
        Self {
            source: ConfigEditorSource::Ddnet,
            filters: ConfigFilterState::default(),
            auto_save: false,
            changed: false,
            localize_fn: None,
            type_ids: std::array::from_fn(|_| UiId::new_unique()),
            state_ids: std::array::from_fn(|_| UiId::new_unique()),
            flag_ids: std::array::from_fn(|_| UiId::new_unique()),
            sort_ids: std::array::from_fn(|_| UiId::new_unique()),
            reveal_id: UiId::new_unique(),
            autosave_id: UiId::new_unique(),
            reset_id: UiId::new_unique(),
        }
    }

    /// Exact popup `(width, height)` including outer `do_popup_menu` frame and inner padding.
    pub const fn popup_size(source: ConfigEditorSource) -> (f32, f32) {
        let mut content_h = pill_grid_section_height(TypeFilter::ALL_LIST.len(), TYPE_GRID_COLS)
            + pill_grid_section_height(StateFilter::ALL_LIST.len(), STATE_GRID_COLS)
            + pill_grid_section_height(SortMode::ALL_LIST.len(), SORT_GRID_COLS)
            + FILTER_ACTION_ROW_H
            + FILTER_RESET_GAP
            + FILTER_ACTION_ROW_H;
        if matches!(source, ConfigEditorSource::Ddnet) {
            content_h += pill_grid_section_height(FlagFilter::ALL_LIST.len(), FLAG_GRID_COLS);
        }
        (FILTERS_POPUP_WIDTH, content_h + POPUP_TOTAL_FRAME)
    }
}

impl PopupMenu for FiltersPopupData {
    fn render(&mut self, ui: &mut UiCtx<'_>, view: UiRect, active: bool) -> PopupResult {
        if active && ui.ui.consume_hotkey(HOTKEY_ESCAPE) {
            return PopupResult::CloseCurrent;
        }
        let loc_fn = self.localize_fn.clone();
        let loc = |k: &str| -> String {
            if let Some(f) = &loc_fn {
                f(k)
            } else {
                k.to_owned()
            }
        };
        let mut area = view.margin(POPUP_INNER_MARGIN);

        let (hdr, rest) = area.h_split_top(SECTION_HDR_H);
        draw_panel_heading(ui, &hdr, &loc("Type"));
        let (next_area, picked_type) = render_pill_grid(
            ui,
            rest.h_split_top(SECTION_HDR_GAP).1,
            TYPE_GRID_COLS,
            &TypeFilter::ALL_LIST,
            |t| loc(t.label()),
            |t| self.filters.type_filter == *t,
            &self.type_ids,
        );
        area = next_area;
        if let Some(t) = picked_type {
            self.filters.type_filter = t;
            self.changed = true;
        }

        let (hdr, rest) = area.h_split_top(SECTION_HDR_H);
        draw_panel_heading(ui, &hdr, &loc("State"));
        let (next_area, picked_state) = render_pill_grid(
            ui,
            rest.h_split_top(SECTION_HDR_GAP).1,
            STATE_GRID_COLS,
            &StateFilter::ALL_LIST,
            |s| loc(s.label()),
            |s| self.filters.state_filter == *s,
            &self.state_ids,
        );
        area = next_area;
        if let Some(s) = picked_state {
            self.filters.state_filter = s;
            self.changed = true;
        }

        if self.source == ConfigEditorSource::Ddnet {
            let (hdr, rest) = area.h_split_top(SECTION_HDR_H);
            draw_panel_heading(ui, &hdr, &loc("Scope"));
            let (next_area, picked_flag) = render_pill_grid(
                ui,
                rest.h_split_top(SECTION_HDR_GAP).1,
                FLAG_GRID_COLS,
                &FlagFilter::ALL_LIST,
                |f| loc(f.label()),
                |f| self.filters.flag_filter == *f,
                &self.flag_ids,
            );
            area = next_area;
            if let Some(f) = picked_flag {
                self.filters.flag_filter = f;
                self.changed = true;
            }
        }

        let (hdr, rest) = area.h_split_top(SECTION_HDR_H);
        draw_panel_heading(ui, &hdr, &loc("Sort"));
        let (next_area, picked_sort) = render_pill_grid(
            ui,
            rest.h_split_top(SECTION_HDR_GAP).1,
            SORT_GRID_COLS,
            &SortMode::ALL_LIST,
            |s| loc(s.label()),
            |s| self.filters.sort_mode == *s,
            &self.sort_ids,
        );
        area = next_area;
        if let Some(s) = picked_sort {
            self.filters.sort_mode = s;
            self.changed = true;
        }

        let (tog_row, rest) = area.h_split_top(FILTER_ACTION_ROW_H);
        let (left_t, right_t) = tog_row.v_split_mid(4.0);
        if draw_aero_button(
            ui,
            self.reveal_id,
            &left_t,
            &loc("Reveal ***"),
            self.filters.reveal_sensitive,
            10.5,
            Corners::ALL,
        ) {
            self.filters.reveal_sensitive = !self.filters.reveal_sensitive;
            self.changed = true;
        }
        if draw_aero_button(
            ui,
            self.autosave_id,
            &right_t,
            &loc("Auto-save"),
            self.auto_save,
            10.5,
            Corners::ALL,
        ) {
            self.auto_save = !self.auto_save;
            self.changed = true;
        }

        let (rst_row, _) = rest
            .h_split_top(FILTER_RESET_GAP)
            .1
            .h_split_top(FILTER_ACTION_ROW_H);
        if draw_aero_button(
            ui,
            self.reset_id,
            &rst_row,
            &loc("Reset all filters"),
            false,
            10.5,
            Corners::ALL,
        ) {
            self.filters.reset_filters();
            self.changed = true;
        }

        PopupResult::KeepOpen
    }
}

fn render_pill_grid<T: Copy>(
    ui: &mut UiCtx<'_>,
    mut area: UiRect,
    cols: usize,
    items: &[T],
    label_fn: impl Fn(&T) -> String,
    active_fn: impl Fn(&T) -> bool,
    ids: &[UiId],
) -> (UiRect, Option<T>) {
    let mut picked = None;
    let row_count = items.len().div_ceil(cols);
    for (row_idx, chunk) in items.chunks(cols).enumerate() {
        let (row_r, rest) = area.h_split_top(GRID_ROW_H);
        area = if row_idx + 1 < row_count {
            rest.h_split_top(GRID_ROW_GAP).1
        } else {
            rest
        };
        let w = (row_r.w - GRID_ROW_GAP * (cols - 1) as f32) / cols as f32;
        for (col_idx, item) in chunk.iter().enumerate() {
            let idx = row_idx * cols + col_idx;
            let r = UiRect::new(
                row_r.x + col_idx as f32 * (w + GRID_ROW_GAP),
                row_r.y,
                w,
                GRID_ROW_H,
            );
            if draw_aero_button(
                ui,
                ids[idx],
                &r,
                &label_fn(item),
                active_fn(item),
                10.0,
                Corners::ALL,
            ) {
                picked = Some(*item);
            }
        }
    }
    (area.h_split_top(GRID_AFTER_GAP).1, picked)
}

/// Actions triggered from the File popup menu.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FilePopupAction {
    CopyPath,
    OpenFile,
    OpenFolder,
    Reload,
    Save,
    ResetVisible,
}

/// Popup menu for file & batch actions (`Copy path`, `Open`, `Reload`, `Save`, `Reset visible`).
pub struct FilePopupData {
    pub file_info: String,
    pub picked: Option<FilePopupAction>,
    pub show_reset_visible: bool,
    pub localize_fn: Option<Rc<dyn Fn(&str) -> String>>,
    item_ids: [UiId; 6],
}

impl Default for FilePopupData {
    fn default() -> Self {
        Self {
            file_info: String::new(),
            picked: None,
            show_reset_visible: true,
            localize_fn: None,
            item_ids: std::array::from_fn(|_| UiId::new_unique()),
        }
    }
}

impl FilePopupData {
    /// Exact popup `(width, height)` including outer `do_popup_menu` frame and inner padding.
    pub const fn popup_size(show_reset_visible: bool) -> (f32, f32) {
        let items = if show_reset_visible { 6 } else { 5 };
        let items_h = items as f32 * FILE_ITEM_H + (items - 1) as f32 * FILE_ITEM_GAP;
        let content_h = FILE_INFO_H + FILE_INFO_GAP + items_h;
        (FILE_POPUP_WIDTH, content_h + POPUP_TOTAL_FRAME)
    }
}

impl PopupMenu for FilePopupData {
    fn render(&mut self, ui: &mut UiCtx<'_>, view: UiRect, active: bool) -> PopupResult {
        if active && ui.ui.consume_hotkey(HOTKEY_ESCAPE) {
            return PopupResult::CloseCurrent;
        }
        let loc = |k: &str| -> String {
            if let Some(f) = &self.localize_fn {
                f(k)
            } else {
                k.to_owned()
            }
        };

        let mut area = view.margin(POPUP_INNER_MARGIN);
        let (info_r, rest) = area.h_split_top(FILE_INFO_H);
        ui.text.set_text_color(TEXT_MUTED);
        ui.do_label(
            &info_r,
            &self.file_info,
            10.0,
            TEXTALIGN_ML,
            &LabelProperties {
                max_width: info_r.w,
                ellipsis_at_end: true,
                ..LabelProperties::default()
            },
        );
        ui.text.set_text_color(DEFAULT_TEXT_COLOR);
        area = rest.h_split_top(FILE_INFO_GAP).1;

        let actions: [(FilePopupAction, &str, &str); 6] = [
            (FilePopupAction::CopyPath, font_icon::COPY, "Copy path"),
            (FilePopupAction::OpenFile, font_icon::FILE, "Open file"),
            (FilePopupAction::OpenFolder, font_icon::FOLDER_OPEN, "Folder"),
            (FilePopupAction::Reload, font_icon::ARROWS_ROTATE, "Reload"),
            (FilePopupAction::Save, font_icon::PLAY, "Save"),
            (FilePopupAction::ResetVisible, font_icon::ARROW_ROTATE_LEFT, "Reset visible"),
        ];

        let visible_count = actions
            .iter()
            .filter(|(act, _, _)| !(*act == FilePopupAction::ResetVisible && !self.show_reset_visible))
            .count();
        let mut rendered_idx = 0usize;
        for (i, (act, icon, label)) in actions.into_iter().enumerate() {
            if act == FilePopupAction::ResetVisible && !self.show_reset_visible {
                continue;
            }
            let (row, tail) = area.h_split_top(FILE_ITEM_H);
            area = if rendered_idx + 1 < visible_count {
                tail.h_split_top(FILE_ITEM_GAP).1
            } else {
                tail
            };
            rendered_idx += 1;
            let hovered = ui.ui.mouse_hovered(&row);
            if hovered {
                row.draw(ui.gfx, ColorRgba::new(1.0, 1.0, 1.0, 0.16), Corners::ALL, 4.0);
            }
            let (ic_r, tx_r) = row.v_split_left(22.0);
            ui.text.set_font_preset(FontPreset::IconFont);
            ui.text.set_render_flags(ICON_RENDER_FLAGS);
            ui.do_label(&ic_r, icon, 10.5, renet_text::TEXTALIGN_MC, &LabelProperties::default());
            ui.text.set_render_flags(0);
            ui.text.set_font_preset(FontPreset::DefaultFont);
            ui.do_label(
                &tx_r,
                &loc(label),
                11.0,
                TEXTALIGN_ML,
                &LabelProperties {
                    max_width: tx_r.w,
                    ellipsis_at_end: true,
                    ..LabelProperties::default()
                },
            );
            if ui.do_button_logic(self.item_ids[i], 0, &row, renet_ui::BUTTONFLAG_LEFT) != 0 {
                self.picked = Some(act);
                return PopupResult::CloseCurrent;
            }
        }
        PopupResult::KeepOpen
    }
}

pub type SharedFiltersPopup = Rc<RefCell<FiltersPopupData>>;
pub type SharedFilePopup = Rc<RefCell<FilePopupData>>;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn filters_popup_size_covers_all_rows_and_frame_padding() {
        let (dd_w, dd_h) = FiltersPopupData::popup_size(ConfigEditorSource::Ddnet);
        let (ex_w, ex_h) = FiltersPopupData::popup_size(ConfigEditorSource::Extented);
        assert!(dd_w >= 320.0);
        assert_eq!(dd_w, ex_w);
        assert_eq!(dd_h - ex_h, pill_grid_section_height(FlagFilter::ALL_LIST.len(), FLAG_GRID_COLS));

        // Verify exact usable inner height matches rendered rows for DDNet.
        let inner_h = dd_h - POPUP_TOTAL_FRAME;
        let expected_h = 4.0 * (SECTION_HDR_H + SECTION_HDR_GAP + 3.0 * GRID_ROW_H + 2.0 * GRID_ROW_GAP + GRID_AFTER_GAP)
            + FILTER_ACTION_ROW_H
            + FILTER_RESET_GAP
            + FILTER_ACTION_ROW_H;
        assert!((inner_h - expected_h).abs() < 0.01);
        assert!(dd_h < 500.0);
    }

    #[test]
    fn file_popup_size_covers_items_with_and_without_reset() {
        let (w6, h6) = FilePopupData::popup_size(true);
        let (w5, h5) = FilePopupData::popup_size(false);
        assert_eq!(w6, w5);
        assert!((h6 - h5 - (FILE_ITEM_H + FILE_ITEM_GAP)).abs() < 0.01);

        let inner6 = h6 - POPUP_TOTAL_FRAME;
        assert!((inner6 - (FILE_INFO_H + FILE_INFO_GAP + 6.0 * FILE_ITEM_H + 5.0 * FILE_ITEM_GAP)).abs() < 0.01);
    }
}
