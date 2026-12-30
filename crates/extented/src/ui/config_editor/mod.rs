//! Native DDNet Aero modal Config UI Editor (`re_config_ui_editor`).

mod inspector;
mod list;
mod popups;
mod sidebar;
mod widgets;

use std::cell::RefCell;
use std::rc::Rc;

use renet_console::config::Config;
use renet_graphics::{ColorRgba, Corners};
use renet_text::{DEFAULT_TEXT_COLOR, FontPreset, TEXTALIGN_ML, TEXTALIGN_MR};
use renet_ui::{
    HOTKEY_ESCAPE, LabelProperties, LineInput, PopupMenuProperties, UiCtx, UiId, UiRect, font_icon,
};

use self::inspector::{InspectorAction, InspectorUiState, render_inspector};
use self::list::{ListAction, ListUiState, render_binds_panel, render_extra_panel, render_variable_list};
use self::popups::{
    FilePopupAction, FilePopupData, FiltersPopupData, SharedFilePopup, SharedFiltersPopup,
};
use self::sidebar::{SidebarUiState, render_sidebar};
use self::widgets::{ICON_RENDER_FLAGS, TEXT_MUTED, draw_aero_button, draw_icon_button};
use crate::config::ExtentedConfig;
use crate::features::{
    BindEntry, ConfigEditorSource, ConfigFilterState, DiskFileSnapshot, EditorEntry,
    EditorVarValue, UndoRecord, build_ddnet_entries, build_extented_entries,
    filter_and_sort_entries, filter_binds, format_byte_size,
};

const MAX_UNDO_HISTORY: usize = 64;

/// Host callbacks implemented by `gameclient` so `ConfigEditor` stays decoupled.
pub trait ConfigEditorHost {
    fn localize(&self, key: &str) -> String;
    fn localize_fn(&self) -> Option<Rc<dyn Fn(&str) -> String>> {
        None
    }
    fn tabbar_color(&self) -> ColorRgba {
        ColorRgba::new(0.0, 0.0, 0.0, 0.5)
    }
    fn ddnet_snapshot(&self) -> DiskFileSnapshot;
    fn extented_snapshot(&self) -> DiskFileSnapshot;
    fn ddnet_config(&self) -> &Config;
    fn is_ddnet_read_only(&self, name: &str) -> bool;
    fn set_ddnet_var(&mut self, name: &str, value: EditorVarValue);
    fn reset_ddnet_var(&mut self, name: &str);
    fn set_extented_var(&mut self, cfg: &mut ExtentedConfig, name: &str, value: EditorVarValue);
    fn reset_extented_var(&mut self, cfg: &mut ExtentedConfig, name: &str);
    fn save_ddnet(&mut self) -> bool;
    fn reload_ddnet(&mut self) -> bool;
    fn save_extented(&self, cfg: &ExtentedConfig);
    fn reload_extented(&mut self, cfg: &mut ExtentedConfig);
    fn list_binds(&self) -> Vec<BindEntry>;
    fn set_bind(&mut self, key_combo: &str, command: &str) -> bool;
    fn unbind_slot(&mut self, key: i32, modifier_mask: i32);
    fn unknown_commands(&self) -> Vec<String>;
    fn set_unknown_command(&mut self, index: usize, value: String) -> bool;
    fn remove_unknown_command(&mut self, index: usize) -> bool;
    fn add_unknown_command(&mut self, line: String);
    fn save_lines_preview(&self) -> Vec<String>;
    fn execute_console_line(&mut self, line: &str);
    fn copy_to_clipboard(&mut self, ui: &mut UiCtx<'_>, text: &str);
    fn open_path(&self, path: &str);
    fn open_parent_dir(&self, path: &str);
    fn color_picker_button(
        &mut self,
        ui: &mut UiCtx<'_>,
        rect: &UiRect,
        value: &mut u32,
        value_id: UiId,
        alpha: bool,
    );
}

/// Persistent overlay state for `re_config_ui_editor`.
pub struct ConfigEditorUiState {
    pub open: bool,
    pub source: ConfigEditorSource,
    pub filters: ConfigFilterState,
    pub selected_ddnet: Option<String>,
    pub selected_extented: Option<String>,
    pub auto_save: bool,
    pub status_message: String,
    pub undo_stack: Vec<UndoRecord>,
    pub cached_ddnet_disk: DiskFileSnapshot,
    pub cached_extented_disk: DiskFileSnapshot,
    pub disk_dirty: bool,

    search_input: LineInput,
    tab_ids: [UiId; 4],
    filters_btn: UiId,
    filters_popup_id: UiId,
    filters_popup: SharedFiltersPopup,
    file_btn: UiId,
    file_popup_id: UiId,
    file_popup: SharedFilePopup,
    undo_btn: UiId,
    save_btn: UiId,
    close_btn: UiId,
    clear_filters_btn: UiId,
    path_copy_btn: UiId,
    backdrop_blocker_id: UiId,

    sidebar: SidebarUiState,
    list: ListUiState,
    inspector: InspectorUiState,
}

impl Default for ConfigEditorUiState {
    fn default() -> Self {
        Self {
            open: false,
            source: ConfigEditorSource::Ddnet,
            filters: ConfigFilterState::default(),
            selected_ddnet: None,
            selected_extented: None,
            auto_save: false,
            status_message: String::new(),
            undo_stack: Vec::new(),
            cached_ddnet_disk: DiskFileSnapshot::default(),
            cached_extented_disk: DiskFileSnapshot::default(),
            disk_dirty: true,
            search_input: LineInput::with_size(128),
            tab_ids: std::array::from_fn(|_| UiId::new_unique()),
            filters_btn: UiId::new_unique(),
            filters_popup_id: UiId::new_unique(),
            filters_popup: Rc::new(RefCell::new(FiltersPopupData::new())),
            file_btn: UiId::new_unique(),
            file_popup_id: UiId::new_unique(),
            file_popup: Rc::new(RefCell::new(FilePopupData::default())),
            undo_btn: UiId::new_unique(),
            save_btn: UiId::new_unique(),
            close_btn: UiId::new_unique(),
            clear_filters_btn: UiId::new_unique(),
            path_copy_btn: UiId::new_unique(),
            backdrop_blocker_id: UiId::new_unique(),
            sidebar: SidebarUiState::default(),
            list: ListUiState::default(),
            inspector: InspectorUiState::default(),
        }
    }
}

impl ConfigEditorUiState {
    /// Marks disk snapshots for refresh on next render.
    pub fn mark_disk_dirty(&mut self) {
        self.disk_dirty = true;
    }

    /// Applies an initial search query from the console command.
    pub fn set_search_query(&mut self, query: &str) {
        self.filters.search = query.to_owned();
        self.search_input.set(query);
    }

    fn push_undo(&mut self, source: ConfigEditorSource, name: &str, prev_value: EditorVarValue) {
        self.undo_stack.push(UndoRecord {
            source,
            name: name.to_owned(),
            prev_value,
        });
        if self.undo_stack.len() > MAX_UNDO_HISTORY {
            self.undo_stack.remove(0);
        }
    }

    fn selected_name(&self) -> Option<&str> {
        match self.source {
            ConfigEditorSource::Ddnet => self.selected_ddnet.as_deref(),
            ConfigEditorSource::Extented => self.selected_extented.as_deref(),
            _ => None,
        }
    }

    fn set_selected_name(&mut self, name: String) {
        match self.source {
            ConfigEditorSource::Ddnet => self.selected_ddnet = Some(name),
            ConfigEditorSource::Extented => self.selected_extented = Some(name),
            _ => {}
        }
    }
}

/// Renders the `re_config_ui_editor` Aero modal overlay.
pub fn render_config_editor_overlay(
    ui: &mut UiCtx<'_>,
    cfg: &mut ExtentedConfig,
    state: &mut ConfigEditorUiState,
    host: &mut dyn ConfigEditorHost,
) {
    if !state.open {
        return;
    }

    if state.disk_dirty {
        state.cached_ddnet_disk = host.ddnet_snapshot();
        state.cached_extented_disk = host.extented_snapshot();
        state.disk_dirty = false;
    }

    sync_popup_state(cfg, state, host);

    let screen = ui.screen();
    screen.draw(ui.gfx, ColorRgba::new(0.0, 0.0, 0.0, 0.45), Corners::NONE, 0.0);
    let _ = ui.do_button_logic(state.backdrop_blocker_id, 0, &screen, 0);

    let win = screen.margin(30.0);
    let mut win_bg = host.tabbar_color();
    win_bg.a = win_bg.a.max(0.76);
    win.draw(ui.gfx, win_bg, Corners::ALL, 10.0);
    let inner = win.margin(12.0);

    let ddnet_entries = build_ddnet_entries(host.ddnet_config(), &state.cached_ddnet_disk, |n| {
        host.is_ddnet_read_only(n)
    });
    let extented_entries = build_extented_entries(cfg, &state.cached_extented_disk);
    let binds = host.list_binds();

    let (top_area, body_and_status) = inner.h_split_top(58.0);
    let (body_area, status_bar) = body_and_status.h_split_top(8.0).1.h_split_bottom(16.0);
    let body_area = body_area.h_split_bottom(6.0).0;

    let active_entries = match state.source {
        ConfigEditorSource::Extented => &extented_entries,
        _ => &ddnet_entries,
    };
    let visible = filter_and_sort_entries(active_entries, &state.filters);

    let pending_file_act = state.file_popup.borrow_mut().picked.take();
    if let Some(pending_file_act) = pending_file_act {
        apply_file_action(
            ui,
            pending_file_act,
            cfg,
            state,
            host,
            active_entries,
            &visible,
        );
    }

    render_header(
        ui,
        cfg,
        state,
        host,
        top_area,
        &ddnet_entries,
        &extented_entries,
        binds.len(),
    );

    let (sidebar_rect, center_and_right) = body_area.v_split_left(192.0);
    let center_and_right = center_and_right.v_split_left(8.0).1;

    render_sidebar(
        ui,
        host,
        sidebar_rect,
        state.source,
        active_entries,
        &mut state.filters,
        &mut state.sidebar,
    );

    match state.source {
        ConfigEditorSource::Ddnet | ConfigEditorSource::Extented => {
            render_variables_workspace(
                ui,
                cfg,
                state,
                host,
                center_and_right,
                &ddnet_entries,
                &extented_entries,
                &visible,
            );
        }
        ConfigEditorSource::Binds => {
            let visible_binds = filter_binds(&binds, &state.filters.search);
            if let Some(msg) = render_binds_panel(
                ui,
                host,
                center_and_right,
                &binds,
                &visible_binds,
                &mut state.list,
            ) {
                state.status_message = msg;
                if state.auto_save {
                    let _ = host.save_ddnet();
                    state.disk_dirty = true;
                }
            }
        }
        ConfigEditorSource::Extra => {
            let unknown = host.unknown_commands();
            let raw_lines = host.save_lines_preview();
            if let Some(msg) = render_extra_panel(
                ui,
                host,
                center_and_right,
                &unknown,
                &raw_lines,
                &mut state.list,
            ) {
                state.status_message = msg;
                if state.auto_save {
                    let _ = host.save_ddnet();
                    state.disk_dirty = true;
                }
            }
        }
    }

    render_status_bar(ui, host, state, active_entries, &status_bar);

    if !ui.ui.is_popup_open() && ui.ui.consume_hotkey(HOTKEY_ESCAPE) {
        ui.ui.set_active_item(None);
        state.open = false;
    }
}

fn sync_popup_state(
    cfg: &mut ExtentedConfig,
    state: &mut ConfigEditorUiState,
    host: &mut dyn ConfigEditorHost,
) {
    if ui_is_filters_dirty(&state.filters_popup) {
        let mut p = state.filters_popup.borrow_mut();
        state.filters = p.filters.clone();
        state.auto_save = p.auto_save;
        p.changed = false;
    }
    let _ = (cfg, host);
}

fn ui_is_filters_dirty(popup: &SharedFiltersPopup) -> bool {
    popup.borrow().changed
}

#[allow(clippy::too_many_arguments)]
fn render_header(
    ui: &mut UiCtx<'_>,
    cfg: &mut ExtentedConfig,
    state: &mut ConfigEditorUiState,
    host: &mut dyn ConfigEditorHost,
    area: UiRect,
    ddnet_entries: &[EditorEntry],
    extented_entries: &[EditorEntry],
    bind_count: usize,
) {
    let (row1, row2) = area.h_split_top(26.0);
    let row2 = row2.h_split_top(6.0).1;

    // Row 1: Title + 4 source tabs + icon toolbar (Filters popup, File popup, Undo, Save, Close)
    let (left1, right1) = row1.v_split_right(264.0);
    let (title_r, tabs_r) = left1.v_split_left(130.0);
    ui.do_label(
        &title_r,
        &host.localize("Config UI Editor"),
        14.0,
        TEXTALIGN_ML,
        &LabelProperties::default(),
    );

    let sources = [
        (ConfigEditorSource::Ddnet, format!("DDNet ({})", ddnet_entries.len())),
        (ConfigEditorSource::Extented, format!("Extented ({})", extented_entries.len())),
        (ConfigEditorSource::Binds, format!("{} ({bind_count})", host.localize("Binds"))),
        (ConfigEditorSource::Extra, host.localize("Extra / Raw")),
    ];
    let mut tx = tabs_r.x;
    for (i, (src, lbl)) in sources.into_iter().enumerate() {
        let w = (ui.text.text_width(ui.gfx, 11.0, &lbl, None, -1.0, 0) + 18.0).clamp(60.0, 124.0);
        let r = UiRect::new(tx, tabs_r.y + 1.0, w, 24.0);
        if draw_aero_button(ui, state.tab_ids[i], &r, &lbl, state.source == src, 11.0, Corners::ALL) {
            state.source = src;
        }
        tx += w + 4.0;
    }

    let is_extented = state.source == ConfigEditorSource::Extented;
    let active_entries = if is_extented { extented_entries } else { ddnet_entries };
    let unsaved_count = active_entries.iter().filter(|e| e.is_unsaved()).count();
    let filter_count = state.filters.active_filter_count();

    let (filters_r, rest) = right1.v_split_left(76.0);
    let (file_r, rest) = rest.v_split_left(4.0).1.v_split_left(58.0);
    let (undo_r, rest) = rest.v_split_left(4.0).1.v_split_left(26.0);
    let (save_r, close_r) = rest.v_split_left(4.0).1.v_split_right(26.0);
    let save_r = save_r.v_split_right(4.0).0;

    let filters_lbl = if filter_count > 0 {
        format!("{} ({filter_count})", host.localize("Filters"))
    } else {
        host.localize("Filters")
    };
    if draw_aero_button(
        ui,
        state.filters_btn,
        &filters_r.h_margin(1.0),
        &filters_lbl,
        ui.ui.is_popup_open_id(state.filters_popup_id) || filter_count > 0,
        10.5,
        Corners::ALL,
    ) {
        let loc_fn = host.localize_fn();
        {
            let mut p = state.filters_popup.borrow_mut();
            p.source = state.source;
            p.filters = state.filters.clone();
            p.auto_save = state.auto_save;
            p.changed = false;
            p.localize_fn = loc_fn;
        }
        let (w, h) = FiltersPopupData::popup_size(state.source);
        ui.do_popup_menu(
            state.filters_popup_id,
            filters_r.x,
            filters_r.y + filters_r.h + 2.0,
            w,
            h,
            state.filters_popup.clone(),
            PopupMenuProperties::default(),
        );
    }

    if draw_aero_button(
        ui,
        state.file_btn,
        &file_r.h_margin(1.0),
        &host.localize("File"),
        ui.ui.is_popup_open_id(state.file_popup_id),
        10.5,
        Corners::ALL,
    ) {
        let snap = if is_extented {
            &state.cached_extented_disk
        } else {
            &state.cached_ddnet_disk
        };
        let info = if snap.exists {
            format!(
                "{} ({}, {} {})",
                snap.full_path,
                format_byte_size(snap.size_bytes),
                snap.line_count,
                host.localize("lines")
            )
        } else {
            format!("{} ({})", snap.full_path, host.localize("not created yet"))
        };
        let loc_fn = host.localize_fn();
        let show_reset_visible =
            matches!(state.source, ConfigEditorSource::Ddnet | ConfigEditorSource::Extented);
        {
            let mut p = state.file_popup.borrow_mut();
            p.file_info = info;
            p.picked = None;
            p.localize_fn = loc_fn;
            p.show_reset_visible = show_reset_visible;
        }
        let (w, h) = FilePopupData::popup_size(show_reset_visible);
        ui.do_popup_menu(
            state.file_popup_id,
            file_r.x,
            file_r.y + file_r.h + 2.0,
            w,
            h,
            state.file_popup.clone(),
            PopupMenuProperties::default(),
        );
    }

    let undo_tip = if state.undo_stack.is_empty() {
        host.localize("Undo")
    } else {
        format!("{} ({})", host.localize("Undo"), state.undo_stack.len())
    };
    if draw_icon_button(
        ui,
        state.undo_btn,
        &undo_r,
        font_icon::UNDO,
        !state.undo_stack.is_empty(),
        false,
        None,
        Some(&undo_tip),
    ) && let Some(rec) = state.undo_stack.pop()
    {
        match rec.source {
            ConfigEditorSource::Ddnet => {
                host.set_ddnet_var(&rec.name, rec.prev_value);
                if state.auto_save {
                    let _ = host.save_ddnet();
                    state.disk_dirty = true;
                }
            }
            ConfigEditorSource::Extented => {
                host.set_extented_var(cfg, &rec.name, rec.prev_value);
                if state.auto_save {
                    host.save_extented(cfg);
                    state.disk_dirty = true;
                }
            }
            _ => {}
        }
        state.status_message = format!("Undid {}", rec.name);
    }

    let save_lbl = if unsaved_count > 0 {
        format!("{}*", host.localize("Save"))
    } else {
        host.localize("Save")
    };
    if draw_aero_button(
        ui,
        state.save_btn,
        &save_r.h_margin(1.0),
        &save_lbl,
        unsaved_count > 0,
        10.5,
        Corners::ALL,
    ) {
        save_active_source(cfg, state, host);
        state.status_message = if is_extented {
            host.localize("Saved settings_extented.cfg")
        } else {
            host.localize("Saved settings_ddnet.cfg")
        };
    }

    if draw_icon_button(
        ui,
        state.close_btn,
        &close_r,
        font_icon::XMARK,
        true,
        false,
        None,
        Some(&host.localize("Close (Esc)")),
    ) {
        ui.ui.set_active_item(None);
        state.open = false;
    }

    // Row 2: Search input + clear filters icon + clickable File Path pill
    let (search_area, path_area) = row2.v_split_left((row2.w * 0.44).clamp(210.0, 380.0));
    let path_area = path_area.v_split_left(8.0).1;

    let (search_r, clr_r) = if filter_count > 0 {
        let (s, c) = search_area.v_split_right(26.0);
        (s.v_split_right(4.0).0, Some(c))
    } else {
        (search_area, None)
    };
    if *state.search_input.string() != state.filters.search && !state.search_input.is_active() {
        state.search_input.set(&state.filters.search);
    }
    if ui.do_edit_box_search(&state.search_input, &search_r, 11.5, true) {
        state.filters.search = state.search_input.string().to_owned();
    }
    if let Some(cr) = clr_r
        && draw_icon_button(
            ui,
            state.clear_filters_btn,
            &cr,
            font_icon::XMARK,
            true,
            false,
            None,
            Some(&host.localize("Reset all filters")),
        )
    {
        state.filters.reset_filters();
        state.search_input.clear();
    }

    render_path_pill(ui, state, host, path_area, is_extented);
}

fn render_path_pill(
    ui: &mut UiCtx<'_>,
    state: &mut ConfigEditorUiState,
    host: &mut dyn ConfigEditorHost,
    rect: UiRect,
    is_extented: bool,
) {
    let snap = if is_extented {
        &state.cached_extented_disk
    } else {
        &state.cached_ddnet_disk
    };
    let hovered = ui.ui.mouse_hovered(&rect);
    rect.draw(
        ui.gfx,
        ColorRgba::new(0.0, 0.0, 0.0, if hovered { 0.34 } else { 0.22 }),
        Corners::ALL,
        5.0,
    );
    let inner = rect.v_margin(6.0);
    let (icon_r, text_r) = inner.v_split_left(16.0);
    ui.text.set_font_preset(FontPreset::IconFont);
    ui.text.set_render_flags(ICON_RENDER_FLAGS);
    ui.text.set_text_color(TEXT_MUTED);
    ui.do_label(&icon_r, font_icon::FILE, 10.5, renet_text::TEXTALIGN_MC, &LabelProperties::default());
    ui.text.set_render_flags(0);
    ui.text.set_font_preset(FontPreset::DefaultFont);

    let meta = if snap.exists {
        format!(
            "{}  ({} • {} {})",
            snap.full_path,
            format_byte_size(snap.size_bytes),
            snap.line_count,
            host.localize("lines")
        )
    } else {
        format!("{}  ({})", snap.full_path, host.localize("not created yet"))
    };
    ui.do_label(
        &text_r,
        &meta,
        10.5,
        TEXTALIGN_ML,
        &LabelProperties {
            max_width: (text_r.w - 4.0).max(1.0),
            ellipsis_at_end: true,
            ..LabelProperties::default()
        },
    );
    ui.text.set_text_color(DEFAULT_TEXT_COLOR);

    let tip = format!("{}\n({})", snap.full_path, host.localize("Copy path"));
    ui.do_tooltip(state.path_copy_btn, &rect, &tip, -1.0);
    let full_path = snap.full_path.clone();
    if ui.do_button_logic(state.path_copy_btn, 0, &rect, renet_ui::BUTTONFLAG_LEFT) != 0 {
        host.copy_to_clipboard(ui, &full_path);
        state.status_message = format!("Copied path: {full_path}");
    }
}

fn apply_file_action(
    ui: &mut UiCtx<'_>,
    act: FilePopupAction,
    cfg: &mut ExtentedConfig,
    state: &mut ConfigEditorUiState,
    host: &mut dyn ConfigEditorHost,
    entries: &[EditorEntry],
    visible: &[usize],
) {
    let is_extented = state.source == ConfigEditorSource::Extented;
    let full_path = if is_extented {
        state.cached_extented_disk.full_path.clone()
    } else {
        state.cached_ddnet_disk.full_path.clone()
    };
    match act {
        FilePopupAction::CopyPath => {
            host.copy_to_clipboard(ui, &full_path);
            state.status_message = format!("Copied path: {full_path}");
        }
        FilePopupAction::OpenFile => host.open_path(&full_path),
        FilePopupAction::OpenFolder => host.open_parent_dir(&full_path),
        FilePopupAction::Reload => {
            if is_extented {
                host.reload_extented(cfg);
                state.status_message = host.localize("Reloaded settings_extented.cfg");
            } else {
                let _ = host.reload_ddnet();
                state.status_message = host.localize("Reloaded settings_ddnet.cfg");
            }
            state.disk_dirty = true;
        }
        FilePopupAction::Save => {
            save_active_source(cfg, state, host);
            state.status_message = if is_extented {
                host.localize("Saved settings_extented.cfg")
            } else {
                host.localize("Saved settings_ddnet.cfg")
            };
        }
        FilePopupAction::ResetVisible => {
            let mut count = 0usize;
            for &idx in visible {
                let entry = &entries[idx];
                if entry.is_modified() && !entry.read_only {
                    state.push_undo(state.source, entry.name, entry.current.clone());
                    match state.source {
                        ConfigEditorSource::Ddnet => host.reset_ddnet_var(entry.name),
                        ConfigEditorSource::Extented => host.reset_extented_var(cfg, entry.name),
                        _ => {}
                    }
                    count += 1;
                }
            }
            if count > 0 {
                if state.auto_save {
                    save_active_source(cfg, state, host);
                }
                state.status_message = format!("Reset {count} visible variable(s) to default");
            }
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn render_variables_workspace(
    ui: &mut UiCtx<'_>,
    cfg: &mut ExtentedConfig,
    state: &mut ConfigEditorUiState,
    host: &mut dyn ConfigEditorHost,
    area: UiRect,
    ddnet_entries: &[EditorEntry],
    extented_entries: &[EditorEntry],
    visible: &[usize],
) {
    let entries = match state.source {
        ConfigEditorSource::Extented => extented_entries,
        _ => ddnet_entries,
    };

    if state.selected_name().is_none()
        && let Some(&first_idx) = visible.first()
    {
        state.set_selected_name(entries[first_idx].name.to_owned());
    }

    let (list_rect, inspector_rect) = area.v_split_right(276.0);
    let list_rect = list_rect.v_split_right(8.0).0;

    let selected_name = state.selected_name().map(str::to_owned);
    let list_action = render_variable_list(
        ui,
        host,
        list_rect,
        state.source,
        entries,
        visible,
        selected_name.as_deref(),
        &state.filters,
        &mut state.list,
    );

    match list_action {
        ListAction::None => {}
        ListAction::SelectVar(name) => {
            state.set_selected_name(name);
        }
        ListAction::ChangeVar { name, new_value } => {
            state.set_selected_name(name.clone());
            apply_var_change(cfg, state, host, entries, &name, new_value);
        }
        ListAction::ResetVar(name) => {
            state.set_selected_name(name.clone());
            apply_var_reset(cfg, state, host, entries, &name);
        }
    }

    let selected_entry = state
        .selected_name()
        .and_then(|name| entries.iter().find(|e| e.name == name));

    let insp_action = render_inspector(
        ui,
        host,
        inspector_rect,
        selected_entry,
        state.filters.reveal_sensitive,
        &mut state.inspector,
    );

    match insp_action {
        InspectorAction::None => {}
        InspectorAction::SetValue(new_val) => {
            if let Some(name) = state.selected_name().map(str::to_owned) {
                apply_var_change(cfg, state, host, entries, &name, new_val);
            }
        }
        InspectorAction::ResetDefault => {
            if let Some(name) = state.selected_name().map(str::to_owned) {
                apply_var_reset(cfg, state, host, entries, &name);
            }
        }
        InspectorAction::Status(msg) => {
            state.status_message = msg;
        }
    }
}

fn apply_var_change(
    cfg: &mut ExtentedConfig,
    state: &mut ConfigEditorUiState,
    host: &mut dyn ConfigEditorHost,
    entries: &[EditorEntry],
    name: &str,
    new_value: EditorVarValue,
) {
    if let Some(entry) = entries.iter().find(|e| e.name == name)
        && entry.current != new_value
    {
        state.push_undo(state.source, name, entry.current.clone());
    }
    match state.source {
        ConfigEditorSource::Ddnet => host.set_ddnet_var(name, new_value),
        ConfigEditorSource::Extented => host.set_extented_var(cfg, name, new_value),
        _ => {}
    }
    if state.auto_save {
        save_active_source(cfg, state, host);
    }
    state.status_message = format!("Updated {name}");
}

fn apply_var_reset(
    cfg: &mut ExtentedConfig,
    state: &mut ConfigEditorUiState,
    host: &mut dyn ConfigEditorHost,
    entries: &[EditorEntry],
    name: &str,
) {
    if let Some(entry) = entries.iter().find(|e| e.name == name)
        && entry.is_modified()
    {
        state.push_undo(state.source, name, entry.current.clone());
    }
    match state.source {
        ConfigEditorSource::Ddnet => host.reset_ddnet_var(name),
        ConfigEditorSource::Extented => host.reset_extented_var(cfg, name),
        _ => {}
    }
    if state.auto_save {
        save_active_source(cfg, state, host);
    }
    state.status_message = format!("Reset {name} to default");
}

fn save_active_source(
    cfg: &ExtentedConfig,
    state: &mut ConfigEditorUiState,
    host: &mut dyn ConfigEditorHost,
) {
    match state.source {
        ConfigEditorSource::Extented => host.save_extented(cfg),
        _ => {
            let _ = host.save_ddnet();
        }
    }
    state.disk_dirty = true;
}

fn render_status_bar(
    ui: &mut UiCtx<'_>,
    host: &dyn ConfigEditorHost,
    state: &ConfigEditorUiState,
    active_entries: &[EditorEntry],
    bar: &UiRect,
) {
    let mod_count = active_entries.iter().filter(|e| e.is_modified()).count();
    let unsaved_count = active_entries.iter().filter(|e| e.is_unsaved()).count();
    let (left, right) = bar.v_split_right(320.0);
    let msg = if state.status_message.is_empty() {
        host.localize("Click any row to inspect available values and domain constraints.")
    } else {
        state.status_message.clone()
    };
    ui.text.set_text_color(TEXT_MUTED);
    ui.do_label(
        &left,
        &msg,
        10.0,
        TEXTALIGN_ML,
        &LabelProperties {
            max_width: left.w,
            ellipsis_at_end: true,
            ..LabelProperties::default()
        },
    );
    let summary = format!(
        "{}: {mod_count}  •  {}: {unsaved_count}  •  Esc: {}",
        host.localize("Mod"),
        host.localize("Unsaved"),
        host.localize("Close (Esc)")
    );
    ui.do_label(
        &right,
        &summary,
        10.0,
        TEXTALIGN_MR,
        &LabelProperties {
            max_width: right.w,
            ellipsis_at_end: true,
            ..LabelProperties::default()
        },
    );
    ui.text.set_text_color(DEFAULT_TEXT_COLOR);
}
