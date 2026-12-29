//! `CGameConsole` (`src/game/client/components/console.{h,cpp}`): the local
//! (F1) and remote (F2, rcon) consoles drawn over the game.
//!
//! The command interpreter itself is the separate `renet-console` crate
//! (like a shell); this component is only its terminal: the backlog, the
//! input line with history and tab completion, search, selection and the
//! rcon login prompt.

use std::cell::RefCell;
use std::rc::Rc;
use std::sync::atomic::{AtomicI32, Ordering};
use std::sync::{Arc, Mutex};

use renet_client::input::{FLAG_PRESS, FLAG_TEXT, InputEvent};
use renet_client::{ClientState, logger};
use renet_console::completion::{
    Completion, CompletionSources, History, argument_completion, argument_completion_around,
    command_segment_around,
};
use renet_console::config::ConfigManager;
use renet_console::console::{CLIENT_ID_UNSPECIFIED, CMDLINE_LENGTH, Console};
use renet_console::keys::*;
use renet_console::ringbuffer::{FLAG_RECYCLE, ItemId, RingBuffer};
use renet_console::{CFGFLAG_CLIENT, CFGFLAG_SERVER, cstr};
use renet_extented::{
    ConsoleBacklogHit, ConsoleCompletionPopupState, ConsoleContextAction, ConsoleContextMenuState,
    ConsoleTokenKind, ConsoleTokenLookup, MAX_CONSOLE_POPUP_ROWS, SmartHistoryState,
    complete_reshell_suggestions, extract_console_command_from_line, find_inline_autocomplete,
    fix_console_command_layout, highlight_console_input_reshell, highlight_console_output,
    load_console_history, merge_color_splits, prepend_console_timestamp,
    resolve_console_completion_query, save_console_history,
};
use renet_graphics::{ColorRgba, Corners, Graphics, QuadItem, Vec2 as GVec2};
use renet_text::{
    DEFAULT_TEXT_COLOR, SelectionMode, TEXTALIGN_BL, TEXTALIGN_ML, TextBoundingBox,
    TextColorSplit, TextCursor, TextRender,
};
use renet_ui::{InputPriority, LineInput, MouseSelection, TouchState, UiCtx, UiRect};

use crate::component::{Component, ComponentId, Ctx, GameConsoleApi};
use crate::localization::localize;
use crate::ui_glue::EngineUiInput;

const FONT_SIZE: f32 = 10.0;
const LINE_SPACING: f32 = 1.0;
const STATE_CHANGE_DURATION: f32 = 0.1;

const CONSOLE_CLOSED: i32 = 0;
const CONSOLE_OPENING: i32 = 1;
const CONSOLE_OPEN: i32 = 2;
const CONSOLE_CLOSING: i32 = 3;

pub const CONSOLETYPE_LOCAL: i32 = 0;
pub const CONSOLETYPE_REMOTE: i32 = 1;

/// `sizeof(CBacklogEntry)` on LP64 (float, int, `ColorRGBA`, `size_t`,
/// `char[1]`, padded to 8): each backlog entry takes this plus its text in
/// the 1 MiB ring buffers, so the oldest lines are recycled at the same
/// moment as upstream.
const BACKLOG_ENTRY_SIZE: usize = 40;
const BACKLOG_SIZE: usize = 1024 * 1024;

const SEARCH_HIGHLIGHT_COLOR: ColorRgba = ColorRgba::new(1.0, 0.0, 0.0, 1.0);
const SEARCH_SELECTED_COLOR: ColorRgba = ColorRgba::new(1.0, 1.0, 0.0, 1.0);

/// `CBacklogEntry`.
#[derive(Clone, Debug)]
struct BacklogEntry {
    y_offset: f32,
    line_count: i32,
    print_color: ColorRgba,
    text: String,
}

type Backlog = RingBuffer<BacklogEntry>;

fn new_backlog() -> Backlog {
    RingBuffer::new(BACKLOG_SIZE, FLAG_RECYCLE)
}

/// `CInstance::SSearchMatch`.
#[derive(Clone, Copy, Debug)]
struct SearchMatch {
    pos: i32,
    start_line: i32,
    end_line: i32,
    entry_line: i32,
}

/// What the text measurements need: `TextRender()` with its graphics and
/// `Ui()->Screen()->w`.
struct Measure<'a> {
    gfx: &'a mut Graphics,
    text: &'a mut TextRender,
    font_size: f32,
}

impl Measure<'_> {
    fn screen_w(&self) -> f32 {
        self.gfx.screen_aspect() * 600.0
    }
}

struct ClientTokenLookup<'a> {
    console: &'a Console,
    config: &'a ConfigManager,
    flag_mask: i32,
    use_temp: bool,
}

impl ConsoleTokenLookup for ClientTokenLookup<'_> {
    fn classify(&self, name: &str) -> ConsoleTokenKind {
        if self.config.find_variable(name).is_some() {
            ConsoleTokenKind::Variable
        } else if self
            .console
            .get_command_info(name, self.flag_mask, self.use_temp)
            .is_some()
            || self.console.find(name, self.flag_mask).is_some()
        {
            ConsoleTokenKind::Command
        } else {
            ConsoleTokenKind::Unknown
        }
    }
}

/// `CGameConsole::CInstance`.
struct Instance {
    backlog: Backlog,
    /// `m_BacklogPending` behind `m_BacklogPendingLock`: the logger writes
    /// here from any thread.
    pending: Arc<Mutex<Backlog>>,
    history: History,
    input: LineInput,
    name: &'static str,
    ty: i32,
    backlog_cur_line: i32,
    backlog_last_active_line: i32,
    lines_rendered: i32,

    bounding_box: TextBoundingBox,
    last_input_height: f32,

    mouse_is_press: bool,
    mouse_press: GVec2,
    mouse_release: GVec2,
    cur_sel_start: i32,
    cur_sel_end: i32,
    has_selection: bool,
    new_line_counter: i32,

    completion: Completion,
    completion_render_offset: f32,
    completion_render_offset_change: f32,

    user: String,
    user_got: bool,
    username_req: bool,

    searching: bool,
    current_match_index: i32,
    current_search_string: String,
    search_matches: Vec<SearchMatch>,

    last_font_size: f32,
    timestamps_enabled: Arc<AtomicI32>,
    smart_history: SmartHistoryState,
    completion_popup: ConsoleCompletionPopupState,
    context_menu: ConsoleContextMenuState,
    backlog_hits: Vec<ConsoleBacklogHit>,
    last_selection_text: String,
    inline_suggestion: Option<String>,
    last_mouse_ui_pos: GVec2,
    layout_suggestions: Vec<String>,

    /// Lines the input's clipboard callback wants executed (`ExecuteLine`
    /// needs the game client, so they run right after the input event).
    clipboard_lines: Rc<RefCell<Vec<String>>>,
}

impl Instance {
    fn new(ty: i32, timestamps_enabled: Arc<AtomicI32>) -> Self {
        let (name, flag_mask) = if ty == CONSOLETYPE_LOCAL {
            ("local_console", CFGFLAG_CLIENT)
        } else {
            ("remote_console", CFGFLAG_SERVER)
        };
        let mut inst = Instance {
            backlog: new_backlog(),
            pending: Arc::new(Mutex::new(new_backlog())),
            history: History::new(),
            input: LineInput::with_size(CMDLINE_LENGTH),
            name,
            ty,
            backlog_cur_line: 0,
            backlog_last_active_line: -1,
            lines_rendered: 0,
            bounding_box: TextBoundingBox {
                x: 0.0,
                y: 0.0,
                w: 0.0,
                h: 0.0,
            },
            last_input_height: 0.0,
            mouse_is_press: false,
            mouse_press: GVec2::new(0.0, 0.0),
            mouse_release: GVec2::new(0.0, 0.0),
            cur_sel_start: 0,
            cur_sel_end: 0,
            has_selection: false,
            new_line_counter: 0,
            completion: Completion::new(flag_mask),
            completion_render_offset: 0.0,
            completion_render_offset_change: 0.0,
            user: String::new(),
            user_got: false,
            username_req: false,
            searching: false,
            current_match_index: -1,
            current_search_string: String::new(),
            search_matches: Vec::new(),
            last_font_size: FONT_SIZE,
            timestamps_enabled,
            smart_history: SmartHistoryState::default(),
            completion_popup: ConsoleCompletionPopupState::default(),
            context_menu: ConsoleContextMenuState::default(),
            backlog_hits: Vec::new(),
            last_selection_text: String::new(),
            inline_suggestion: None,
            last_mouse_ui_pos: GVec2::new(0.0, 0.0),
            layout_suggestions: Vec::new(),
            clipboard_lines: Rc::new(RefCell::new(Vec::new())),
        };
        inst.reset();
        inst.set_execute_clipboard_callback();
        inst
    }

    fn set_execute_clipboard_callback(&self) {
        let q = self.clipboard_lines.clone();
        self.input
            .set_clipboard_line_callback(Some(Box::new(move |s: &str| {
                if !s.is_empty() {
                    q.borrow_mut().push(s.to_string());
                }
            })));
    }

    fn pending(&self) -> std::sync::MutexGuard<'_, Backlog> {
        self.pending.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// `ClearBacklog`.
    fn clear_backlog(&mut self) {
        self.pending().clear();
        self.backlog.clear();
        self.backlog_cur_line = 0;
        self.clear_search();
    }

    /// `UpdateBacklogTextAttributes`.
    fn update_backlog_text_attributes(&mut self, m: &mut Measure<'_>) {
        self.last_font_size = m.font_size;
        let mut cur = self.backlog.first();
        while let Some(id) = cur {
            self.update_entry_text_attributes(m, id);
            cur = self.backlog.next(id);
        }
    }

    /// Allocates an entry in `backlog` with the pop callback of the
    /// constructor (keeps the new-line counter and search matches in step
    /// with recycled lines).
    fn backlog_allocate(&mut self, entry: BacklogEntry) {
        let size = BACKLOG_ENTRY_SIZE + entry.text.len();
        let new_line_counter = &mut self.new_line_counter;
        let matches = &mut self.search_matches;
        self.backlog.allocate_with_pop(size, entry, |popped| {
            if popped.line_count != -1 {
                *new_line_counter -= popped.line_count;
                for m in matches.iter_mut() {
                    m.start_line += popped.line_count;
                    m.end_line += popped.line_count;
                    m.entry_line += popped.line_count;
                }
            }
        });
    }

    /// `PumpBacklogPending` (`Ui()->MapScreen()` is done by the caller).
    fn pump_backlog_pending(&mut self, m: Option<&mut Measure<'_>>) {
        let entries: Vec<BacklogEntry> = {
            let mut p = self.pending();
            let mut v = Vec::new();
            let mut cur = p.first();
            while let Some(id) = cur {
                if let Some(e) = p.get(id) {
                    v.push(e.clone());
                }
                cur = p.next(id);
            }
            p.clear();
            v
        };
        for e in entries {
            self.backlog_allocate(e);
        }
        if let Some(m) = m {
            let mut cur = self.backlog.first();
            while let Some(id) = cur {
                if self.backlog.get(id).is_some_and(|e| e.line_count == -1) {
                    self.update_entry_text_attributes(m, id);
                    self.new_line_counter += self.backlog.get(id).map_or(0, |e| e.line_count);
                }
                cur = self.backlog.next(id);
            }
        }
    }

    /// `ClearHistory`.
    #[allow(dead_code)]
    fn clear_history(&mut self) {
        self.history.clear();
    }

    /// `Reset`.
    fn reset(&mut self) {
        self.completion_render_offset = 0.0;
        self.completion_render_offset_change = 0.0;
        self.completion.reset();
    }

    /// `PrintLine`.
    fn print_line(&self, line: &str, color: ColorRgba) {
        let timestamps = self.timestamps_enabled.load(Ordering::Relaxed) != 0;
        push_pending(&self.pending, line, color, timestamps);
    }

    /// `ExecuteLine`.
    fn execute_line(&mut self, ctx: &mut Ctx<'_>, line: &str) {
        if self.ty == CONSOLETYPE_LOCAL || ctx.client.rcon_authed() {
            self.history.add(line);
            if self.ty == CONSOLETYPE_LOCAL && ctx.gs.extented.console_save_history != 0 {
                save_console_history(&ctx.client.storage, &self.history.entries());
            }
            // print out the user's commands before they get run
            let buf = cstr::copy_trunc_str(&format!("> {line}"), CMDLINE_LENGTH + 3);
            self.print_line(&buf, DEFAULT_TEXT_COLOR);
        }

        if self.ty == CONSOLETYPE_LOCAL {
            ctx.client
                .console
                .execute_line(line, CLIENT_ID_UNSPECIFIED, true);
        } else if ctx.client.rcon_authed() {
            ctx.client.rcon(line);
        } else if !self.user_got && self.username_req {
            self.user_got = true;
            self.user = cstr::copy_trunc_str(line, 64);
        } else {
            let dummy = ctx.dummy();
            let user = self.user.clone();
            ctx.client.rcon_auth(&user, line, dummy);
            self.user_got = false;
        }
    }

    fn run_clipboard_lines(&mut self, ctx: &mut Ctx<'_>) {
        let lines: Vec<String> = std::mem::take(&mut *self.clipboard_lines.borrow_mut());
        for l in lines {
            self.execute_line(ctx, &l);
        }
    }

    fn use_temp(&self, ctx: &Ctx<'_>) -> bool {
        self.ty == CONSOLETYPE_REMOTE
            && ctx.client.rcon_authed()
            && ctx.client.use_temp_rcon_commands()
    }

    /// `UpdateCompletionSuggestions`.
    fn update_completion_suggestions(&mut self, ctx: &Ctx<'_>) {
        let use_temp = self.use_temp(ctx);
        let input = self.input.string().to_owned();
        let cursor = self.input.cursor_offset() as i32;
        let cfg = ctx.client.config_manager.borrow();
        let maps = |s: &str| possible_maps(ctx, s);
        let tunings = possible_tunings;
        let sources = CompletionSources {
            config: Some(&cfg),
            maps: &maps,
            tunings: &tunings,
        };
        self.completion
            .update_suggestions(&ctx.client.console, &input, cursor, use_temp, &sources);

        if self.ty == CONSOLETYPE_LOCAL && ctx.gs.extented.console_reshell != 0 {
            let up_to_cursor = &input[..(cursor.max(0) as usize).min(input.len())];
            let token = up_to_cursor
                .split(|c: char| c.is_whitespace() || matches!(c, '(' | ')' | ',' | ';'))
                .last()
                .unwrap_or("");
            if token.starts_with('$') {
                let mut reshell_sugs = complete_reshell_suggestions(token);
                if !reshell_sugs.is_empty() {
                    self.completion.argument_suggestions.extend(reshell_sugs.drain(..));
                }
            } else {
                let (seg, _, _) = command_segment_around(&input, cursor);
                if let Some(rest) = seg.strip_prefix("resh ") {
                    let scripts = crate::reshell_glue::possible_resh_scripts(ctx, rest.trim());
                    if !scripts.is_empty() {
                        self.completion.argument_suggestions = scripts;
                    }
                }
            }
        }

        self.layout_suggestions.clear();
        if ctx.gs.extented.console_fix_layout != 0
            && self.completion.command_suggestions.is_empty()
            && !input.is_empty()
        {
            let reverse_map = ctx.client.input.keyboard_layout_reverse_map();
            let flag_mask = if self.ty == CONSOLETYPE_LOCAL {
                CFGFLAG_CLIENT
            } else {
                CFGFLAG_SERVER
            };
            let lookup = ClientTokenLookup {
                console: &ctx.client.console,
                config: &cfg,
                flag_mask,
                use_temp,
            };
            let query = self.completion.get_command(&input, cursor);
            let mapped = resolve_console_completion_query(&query, &lookup, reverse_map, true);
            if mapped != query && !mapped.is_empty() {
                let mut cmds = ctx
                    .client
                    .console
                    .possible_commands(&mapped, flag_mask, use_temp);
                renet_console::completion::sort_completions(&mut cmds, &mapped);
                self.layout_suggestions = cmds;
            }
        }
    }

    fn try_fix_layout_input(&mut self, ctx: &Ctx<'_>) -> bool {
        if ctx.gs.extented.console_fix_layout == 0 {
            return false;
        }
        let input = self.input.string().to_owned();
        let reverse_map = ctx.client.input.keyboard_layout_reverse_map();
        let flag_mask = if self.ty == CONSOLETYPE_LOCAL {
            CFGFLAG_CLIENT
        } else {
            CFGFLAG_SERVER
        };
        let use_temp = self.use_temp(ctx);
        let cfg = ctx.client.config_manager.borrow();
        let lookup = ClientTokenLookup {
            console: &ctx.client.console,
            config: &cfg,
            flag_mask,
            use_temp,
        };
        if let Some(fixed) = fix_console_command_layout(&input, &lookup, reverse_map) {
            self.input.set(&fixed);
            return true;
        }
        false
    }

    fn apply_completion_choice(&mut self, ctx: &Ctx<'_>, index: usize, is_argument: bool) {
        let input = self.input.string().to_owned();
        let cursor = self.input.cursor_offset() as i32;
        if is_argument {
            if let Some(chosen) = self.completion.argument_suggestions.get(index).cloned() {
                let (seg, seg_start, seg_end) = command_segment_around(&input, cursor);
                let (_, local_pos) = argument_completion(seg);
                if local_pos >= 0 {
                    let global_pos = seg_start + local_pos as usize;
                    let prefix = cstr::copy_trunc(
                        input.as_bytes(),
                        global_pos.min(CMDLINE_LENGTH),
                    );
                    let mut line = prefix;
                    line.push(b' ');
                    line.extend_from_slice(chosen.as_bytes());
                    let new_cursor = line.len();
                    if seg_end < input.len() {
                        line.extend_from_slice(&input.as_bytes()[seg_end..]);
                    }
                    let line = cstr::copy_trunc(&line, CMDLINE_LENGTH);
                    let next = String::from_utf8_lossy(&line).into_owned();
                    self.input.set(&next);
                    self.input.set_cursor_offset(new_cursor.min(next.len()));
                    self.completion.completion_chosen_argument = index as i32;
                }
            }
        } else {
            let chosen = self
                .completion
                .command_suggestions
                .get(index)
                .or_else(|| self.layout_suggestions.get(index))
                .cloned();
            if let Some(chosen) = chosen {
                let _ = self.completion.get_command(&input, cursor);
                let buf = input.as_bytes();
                let before = cstr::copy_trunc(
                    buf,
                    (self.completion.completion_command_start as usize + 1).min(CMDLINE_LENGTH),
                );
                let after = buf
                    .get(self.completion.completion_command_end as usize..)
                    .unwrap_or(b"");
                let mut line = before;
                line.extend_from_slice(chosen.as_bytes());
                line.extend_from_slice(cstr::c_bytes(after));
                let line = cstr::copy_trunc(&line, CMDLINE_LENGTH);
                let next = String::from_utf8_lossy(&line).into_owned();
                let new_cursor =
                    ((chosen.len() as i32) + self.completion.completion_command_start)
                        .min(next.len() as i32);
                self.input.set(&next);
                self.input.set_cursor_offset(new_cursor.max(0) as usize);
                if !self.completion.command_suggestions.is_empty() {
                    self.completion.completion_chosen = index as i32;
                }
            }
        }
        let next_input = self.input.string().to_owned();
        let next_cursor = self.input.cursor_offset() as i32;
        let use_temp = self.use_temp(ctx);
        self.completion.on_input_changed(
            &ctx.client.console,
            &next_input,
            next_cursor,
            true,
            use_temp,
        );
        self.smart_history.reset();
    }

    /// `CInstance::OnInput`.
    fn on_input(
        &mut self,
        ctx: &mut Ctx<'_>,
        m: &mut Option<Measure<'_>>,
        event: &InputEvent,
        console_state: i32,
    ) -> bool {
        let mut handled = false;

        // Don't allow input while the console is opening/closing
        if console_state == CONSOLE_OPENING || console_state == CONSOLE_CLOSING {
            return handled;
        }

        let backlog_prev_line = self.backlog_cur_line;
        if event.flags & FLAG_PRESS != 0 {
            let key = event.key;
            if key == KEY_ESCAPE && self.context_menu.open {
                self.context_menu.close();
                return true;
            }
            if key == KEY_MOUSE_2 && ctx.gs.extented.console_context_menu != 0 {
                let pos = self.last_mouse_ui_pos;
                if pos.y < self.bounding_box.y
                    && let Some(hit) = self
                        .backlog_hits
                        .iter()
                        .find(|h| pos.y >= h.y_top && pos.y <= h.y_bottom)
                {
                    let sel = if self.has_selection {
                        self.last_selection_text.clone()
                    } else {
                        String::new()
                    };
                    self.context_menu.open_at(pos, hit.text.clone(), sel);
                    return true;
                }
                self.context_menu.close();
            }
            if key == KEY_RETURN || key == KEY_KP_ENTER {
                self.context_menu.close();
                if !self.searching {
                    if !self.input.is_empty()
                        || (self.username_req && !ctx.client.rcon_authed() && !self.user_got)
                    {
                        self.try_fix_layout_input(ctx);
                        let s = self.input.string().to_owned();
                        self.execute_line(ctx, &s);
                        self.input.clear();
                        self.history.reset_cursor();
                        self.smart_history.reset();
                    }
                } else {
                    let dir = if ctx.client.input.shift_is_pressed() {
                        -1
                    } else {
                        1
                    };
                    self.select_next_search_match(m, dir);
                }
                handled = true;
            } else if key == KEY_UP {
                self.context_menu.close();
                if self.searching {
                    self.select_next_search_match(m, -1);
                } else if self.ty == CONSOLETYPE_LOCAL || ctx.client.rcon_authed() {
                    let entries = self.history.entries();
                    let smart = if ctx.gs.extented.console_history_prefix != 0 {
                        self.smart_history.up(&self.input.string(), &entries)
                    } else {
                        None
                    };
                    if let Some(e) = smart.or_else(|| self.history.up()) {
                        self.input.set(&e);
                    }
                }
                handled = true;
            } else if key == KEY_DOWN {
                self.context_menu.close();
                if self.searching {
                    self.select_next_search_match(m, 1);
                } else if self.ty == CONSOLETYPE_LOCAL || ctx.client.rcon_authed() {
                    if ctx.gs.extented.console_history_prefix != 0
                        && let Some(e) = self.smart_history.down()
                    {
                        self.input.set(&e);
                    } else {
                        match self.history.down() {
                            Some(e) => self.input.set(&e),
                            None => self.input.clear(),
                        }
                    }
                }
                handled = true;
            } else if key == KEY_RIGHT
                && !self.searching
                && ctx.gs.extented.console_inline_autocomplete != 0
                && !ctx.client.input.modifier_is_pressed()
                && !ctx.client.input.shift_is_pressed()
                && !self.input.has_selection()
                && self.input.cursor_offset() == self.input.len()
                && let Some(suffix) = self.inline_suggestion.take()
            {
                let next = format!("{}{}", self.input.string(), suffix);
                let next = cstr::copy_trunc_str(&next, CMDLINE_LENGTH);
                self.input.set(&next);
                self.smart_history.reset();
                handled = true;
            } else if key == KEY_TAB {
                self.context_menu.close();
                let direction = if ctx.client.input.shift_is_pressed() {
                    -1
                } else {
                    1
                };
                if !self.searching {
                    let use_temp = self.use_temp(ctx);
                    if ctx.gs.extented.console_fix_layout != 0
                        && self.completion.command_suggestions.is_empty()
                    {
                        self.try_fix_layout_input(ctx);
                        let fixed_input = self.input.string().to_owned();
                        let fixed_cursor = self.input.cursor_offset() as i32;
                        self.completion.on_input_changed(
                            &ctx.client.console,
                            &fixed_input,
                            fixed_cursor,
                            false,
                            use_temp,
                        );
                    }
                    let input = self.input.string().to_owned();
                    let cursor = self.input.cursor_offset() as i32;
                    let can_complete = self.ty == CONSOLETYPE_LOCAL || ctx.client.rcon_authed();
                    let result = {
                        let cfg = ctx.client.config_manager.borrow();
                        let ctx_ref: &Ctx<'_> = ctx;
                        let maps = |s: &str| possible_maps(ctx_ref, s);
                        let tunings = possible_tunings;
                        let sources = CompletionSources {
                            config: Some(&cfg),
                            maps: &maps,
                            tunings: &tunings,
                        };
                        self.completion.tab(
                            &ctx_ref.client.console,
                            direction,
                            &input,
                            cursor,
                            can_complete,
                            use_temp,
                            &sources,
                        )
                    };
                    if self.completion.completion_dirty {
                        // CInstance::Reset() also resets the animation
                        self.completion_render_offset = 0.0;
                        self.completion_render_offset_change = 0.0;
                    }
                    if let Some((line, cur)) = result {
                        self.input.set(&line);
                        self.input.set_cursor_offset(cur.max(0) as usize);
                        self.smart_history.reset();
                    }
                } else {
                    // Use Tab / Shift-Tab to cycle through search matches
                    self.select_next_search_match(m, direction);
                }
                handled = true;
            } else if key == KEY_PAGEUP {
                self.backlog_cur_line += self.get_lines_to_scroll(m, -1, self.lines_rendered);
                handled = true;
            } else if key == KEY_PAGEDOWN {
                self.backlog_cur_line -= self.get_lines_to_scroll(m, 1, self.lines_rendered);
                if self.backlog_cur_line < 0 {
                    self.backlog_cur_line = 0;
                }
                handled = true;
            } else if key == KEY_MOUSE_WHEEL_UP {
                let over_popup = ctx.gs.extented.console_popup_completion != 0
                    && self
                        .completion_popup
                        .popup_rect
                        .is_some_and(|r| r.inside(self.last_mouse_ui_pos));
                if over_popup {
                    let total = if !self.completion.command_suggestions.is_empty() {
                        self.completion.command_suggestions.len()
                    } else if !self.layout_suggestions.is_empty() {
                        self.layout_suggestions.len()
                    } else {
                        self.completion.argument_suggestions.len()
                    };
                    self.completion_popup
                        .scroll(-1, total, MAX_CONSOLE_POPUP_ROWS);
                } else {
                    self.backlog_cur_line += self.get_lines_to_scroll(m, -1, 1);
                }
                handled = true;
            } else if key == KEY_MOUSE_WHEEL_DOWN {
                let over_popup = ctx.gs.extented.console_popup_completion != 0
                    && self
                        .completion_popup
                        .popup_rect
                        .is_some_and(|r| r.inside(self.last_mouse_ui_pos));
                if over_popup {
                    let total = if !self.completion.command_suggestions.is_empty() {
                        self.completion.command_suggestions.len()
                    } else if !self.layout_suggestions.is_empty() {
                        self.layout_suggestions.len()
                    } else {
                        self.completion.argument_suggestions.len()
                    };
                    self.completion_popup
                        .scroll(1, total, MAX_CONSOLE_POPUP_ROWS);
                } else {
                    self.backlog_cur_line -= 1;
                    if self.backlog_cur_line < 0 {
                        self.backlog_cur_line = 0;
                    }
                }
                handled = true;
            }
            // in order not to conflict with CLineInput's handling of Home/End only
            // react to it when the input is empty
            else if key == KEY_HOME && self.input.is_empty() {
                self.backlog_cur_line += self.get_lines_to_scroll(m, -1, -1);
                self.backlog_last_active_line = self.backlog_cur_line;
                handled = true;
            } else if key == KEY_END && self.input.is_empty() {
                self.backlog_cur_line = 0;
                handled = true;
            } else if key == KEY_ESCAPE && self.searching {
                self.set_searching(m, false);
                handled = true;
            } else if key == KEY_F && ctx.client.input.modifier_is_pressed() {
                self.context_menu.close();
                self.set_searching(m, true);
                handled = true;
            } else if key == KEY_L && ctx.client.input.modifier_is_pressed() {
                self.context_menu.close();
                self.clear_backlog();
                handled = true;
            }
        }

        if self.backlog_cur_line != backlog_prev_line {
            self.has_selection = false;
            self.context_menu.close();
        }

        if !handled {
            let ui_event = renet_ui::InputEvent {
                flags: event.flags,
                key: event.key,
                input_count: event.input_count,
                text: event.text.clone(),
            };
            handled = self
                .input
                .process_input(&mut EngineUiInput(&mut *ctx.client.input), &ui_event);
            self.run_clipboard_lines(ctx);
            if handled {
                self.smart_history.reset();
                self.update_search(m);
            }
        }

        if event.flags & (FLAG_PRESS | FLAG_TEXT) != 0 {
            let key_is_tab_or_shift =
                event.key == KEY_TAB || event.key == KEY_LSHIFT || event.key == KEY_RSHIFT;
            let input = self.input.string().to_owned();
            let cursor = self.input.cursor_offset() as i32;
            let use_temp = self.use_temp(ctx);
            self.completion.on_input_changed(
                &ctx.client.console,
                &input,
                cursor,
                key_is_tab_or_shift,
                use_temp,
            );
            if !key_is_tab_or_shift {
                self.completion_render_offset = 0.0;
                self.completion_render_offset_change = 0.0;
            }
        }

        handled
    }

    fn select_next_search_match(&mut self, m: &mut Option<Measure<'_>>, direction: i32) {
        if !self.search_matches.is_empty() {
            self.current_match_index += direction;
            if self.current_match_index >= self.search_matches.len() as i32 {
                self.current_match_index = 0;
            }
            if self.current_match_index < 0 {
                self.current_match_index = self.search_matches.len() as i32 - 1;
            }
            self.has_selection = false;
            // Also scroll to the correct line
            let sm = self.search_matches[self.current_match_index as usize];
            self.scroll_to_center(m, sm.start_line, sm.end_line);
        }
    }

    /// `GetLinesToScroll`.
    fn get_lines_to_scroll(
        &mut self,
        m: &mut Option<Measure<'_>>,
        direction: i32,
        lines_to_scroll: i32,
    ) -> i32 {
        let mut entry = self.backlog.last();
        let mut line = 0;
        let lines_to_skip = if direction == -1 {
            self.backlog_cur_line + self.lines_rendered
        } else {
            self.backlog_cur_line - 1
        };
        while line < lines_to_skip
            && let Some(id) = entry
        {
            line += self.entry_line_count(m, id);
            entry = self.backlog.prev(id);
        }

        let mut amount = (line - lines_to_skip).max(0);
        while let Some(id) = entry {
            if !(lines_to_scroll <= 0 || amount < lines_to_scroll) {
                break;
            }
            amount += self.entry_line_count(m, id);
            entry = if direction == -1 {
                self.backlog.prev(id)
            } else {
                self.backlog.next(id)
            };
        }

        if lines_to_scroll > 0 {
            amount.min(lines_to_scroll)
        } else {
            amount
        }
    }

    /// The `m_LineCount == -1` check plus `UpdateEntryTextAttributes`.
    fn entry_line_count(&mut self, m: &mut Option<Measure<'_>>, id: ItemId) -> i32 {
        if self.backlog.get(id).is_some_and(|e| e.line_count == -1)
            && let Some(m) = m.as_mut()
        {
            self.update_entry_text_attributes(m, id);
        }
        self.backlog.get(id).map_or(0, |e| e.line_count)
    }

    /// `ScrollToCenter`.
    fn scroll_to_center(&mut self, m: &mut Option<Measure<'_>>, start_line: i32, end_line: i32) {
        // This method is used to scroll lines from `StartLine` to `EndLine` to the center of the screen, if possible.

        // Find target line
        let target = 0.max(
            ((start_line - (start_line - end_line).min(self.lines_rendered) / 2) as f32).ceil()
                as i32
                - self.lines_rendered / 2,
        );
        if self.backlog_cur_line == target {
            return;
        }

        // Compute actual amount of lines to scroll to make sure lines fit in viewport and we don't have empty space
        let direction = if self.backlog_cur_line - target < 0 {
            -1
        } else {
            1
        };
        let lines_to_scroll = (target - self.backlog_cur_line).abs();
        let computed = self.get_lines_to_scroll(m, direction, lines_to_scroll);

        if direction == -1 {
            self.backlog_cur_line += computed;
        } else {
            self.backlog_cur_line -= computed;
        }
    }

    /// `UpdateEntryTextAttributes`.
    fn update_entry_text_attributes(&mut self, m: &mut Measure<'_>, id: ItemId) {
        let line_width = m.screen_w() - 10.0;
        let Some(e) = self.backlog.get_mut(id) else {
            return;
        };
        let mut cursor = TextCursor {
            font_size: m.font_size,
            flags: 0,
            line_width,
            max_lines: 10,
            line_spacing: LINE_SPACING,
            ..TextCursor::default()
        };
        m.text.text_ex(m.gfx, &mut cursor, &e.text, None);
        e.y_offset = cursor.height();
        e.line_count = cursor.line_count;
    }

    /// `IsInputHidden`.
    fn is_input_hidden(&self, ctx: &Ctx<'_>) -> bool {
        if self.ty != CONSOLETYPE_REMOTE {
            return false;
        }
        if ctx.client.state() != ClientState::Online || self.searching {
            return false;
        }
        if ctx.client.rcon_authed() {
            return false;
        }
        self.user_got || !self.username_req
    }

    /// `SetSearching`.
    fn set_searching(&mut self, m: &mut Option<Measure<'_>>, searching: bool) {
        self.searching = searching;
        if searching {
            self.input.set_clipboard_line_callback(None); // restore default behavior (replace newlines with spaces)
            self.input.set(&self.current_search_string.clone());
            self.input.select_all();
            self.update_search(m);
        } else {
            self.set_execute_clipboard_callback();
            self.input.clear();
        }
    }

    /// `ClearSearch`.
    fn clear_search(&mut self) {
        self.search_matches.clear();
        self.current_match_index = -1;
        self.input.clear();
        self.current_search_string.clear();
    }

    /// `UpdateSearch`.
    fn update_search(&mut self, m: &mut Option<Measure<'_>>) {
        if !self.searching {
            return;
        }

        let search_text = self.input.string().to_owned();
        let search_changed = crate::util::str_utf8_comp_nocase_num(
            search_text.as_bytes(),
            self.current_search_string.as_bytes(),
            usize::MAX,
        ) != 0;

        let search_length = self.input.len();
        self.current_search_string = search_text.clone();

        self.search_matches.clear();
        if search_text.is_empty() {
            self.current_match_index = -1;
            return;
        }

        if search_changed {
            self.current_match_index = -1;
            self.has_selection = false;
        }

        let Some(mm) = m.as_mut() else { return };
        let line_width = (mm.screen_w() - 10.0) as i32;

        let mut entry = self.backlog.last();
        let mut entry_line = 0;
        let mut line_to_scroll_start = 0;
        let mut line_to_scroll_end = 0;

        while let Some(id) = entry {
            let (text, entry_line_count) = match self.backlog.get(id) {
                Some(e) => (e.text.clone(), e.line_count),
                None => break,
            };
            let bytes = text.as_bytes();
            let mut search_pos =
                renet_engine::strutil::utf8_find_nocase(bytes, search_text.as_bytes());

            // Find all occurrences of the search string and save their positions
            let mut base = 0usize;
            while let Some(found) = search_pos {
                let pos = (base + found) as i32;

                if entry_line_count == 1 {
                    self.search_matches.push(SearchMatch {
                        pos,
                        start_line: entry_line,
                        end_line: entry_line,
                        entry_line,
                    });
                    if entry_line > line_to_scroll_start {
                        line_to_scroll_start = entry_line;
                        line_to_scroll_end = entry_line;
                    }
                } else {
                    // A match can span multiple lines in case of a multiline entry, so we need to know which line the match starts at
                    // and which line it ends at in order to put it in viewport properly

                    // Compute line of end match
                    let line_count = mm
                        .text
                        .text_size(
                            mm.gfx,
                            mm.font_size,
                            &text,
                            Some(pos as usize + search_length),
                            line_width as f32,
                            0,
                        )
                        .line_count;
                    let end_line = entry_line_count - line_count;
                    let match_end_line = entry_line + end_line;

                    // Compute line of start of match
                    let mut match_start_line = match_end_line;
                    if line_count > 1 {
                        let line_count2 = mm
                            .text
                            .text_size(
                                mm.gfx,
                                mm.font_size,
                                &text,
                                Some(pos as usize),
                                line_width as f32,
                                0,
                            )
                            .line_count;
                        let start_line = entry_line_count - line_count2;
                        match_start_line = entry_line + start_line;
                    }

                    if match_start_line > line_to_scroll_start {
                        line_to_scroll_start = match_start_line;
                        line_to_scroll_end = match_end_line;
                    }

                    self.search_matches.push(SearchMatch {
                        pos,
                        start_line: match_start_line,
                        end_line: match_end_line,
                        entry_line,
                    });
                }

                base = pos as usize + search_length;
                search_pos = if base <= bytes.len() {
                    renet_engine::strutil::utf8_find_nocase(&bytes[base..], search_text.as_bytes())
                } else {
                    None
                };
            }

            entry_line += entry_line_count;
            entry = self.backlog.prev(id);
        }

        if !self.search_matches.is_empty() && search_changed {
            self.current_match_index = 0;
        } else {
            self.current_match_index = self
                .current_match_index
                .clamp(-1, self.search_matches.len() as i32 - 1);
        }

        // Reverse order of lines by sorting so we have matches from top to bottom instead of bottom to top
        self.search_matches.sort_by(|a, b| {
            if a.start_line == b.start_line {
                a.pos.cmp(&b.pos) // Make sure to keep position order
            } else {
                b.start_line.cmp(&a.start_line)
            }
        });

        if !self.search_matches.is_empty() && search_changed {
            self.scroll_to_center(m, line_to_scroll_start, line_to_scroll_end);
        }
    }

    /// `Dump`.
    fn dump(&mut self, ctx: &mut Ctx<'_>) {
        let timestamp = renet_client::util::str_timestamp();
        let filename = format!("dumps/{}_dump_{}.txt", self.name, timestamp);
        match ctx.client.storage.open_file(
            &filename,
            renet_engine::storage::IOFLAG_WRITE,
            renet_engine::storage::TYPE_SAVE,
        ) {
            Some((mut file, _)) => {
                use std::io::Write;
                self.pump_backlog_pending(None);
                let mut cur = self.backlog.first();
                while let Some(id) = cur {
                    if let Some(e) = self.backlog.get(id) {
                        let _ = file.write_all(e.text.as_bytes());
                        let _ = file.write_all(b"\n");
                    }
                    cur = self.backlog.next(id);
                }
                logger::info(
                    "console",
                    &format!("{} contents were written to '{}'", self.name, filename),
                );
            }
            None => logger::error("console", &format!("Failed to open '{filename}'")),
        }
    }
}

/// `m_BacklogPending.Allocate` + fill (`PrintLine`).
fn push_pending(pending: &Mutex<Backlog>, line: &str, color: ColorRgba, timestamps: bool) {
    let text = if timestamps {
        let ts = chrono::Local::now().format("%H:%M:%S").to_string();
        prepend_console_timestamp(line, &ts)
    } else {
        line.to_string()
    };
    let mut p = pending.lock().unwrap_or_else(|e| e.into_inner());
    p.allocate(
        BACKLOG_ENTRY_SIZE + text.len(),
        BacklogEntry {
            y_offset: -1.0,
            line_count: -1,
            print_color: color,
            text,
        },
    );
}

/// `PossibleTunings`.
fn possible_tunings(s: &str) -> Vec<String> {
    use renet_game::tuning::TuningParams;
    (0..TuningParams::num())
        .map(TuningParams::name)
        .filter(|n| cstr::find_nocase(n.as_bytes(), s.as_bytes()).is_some())
        .map(str::to_string)
        .collect()
}

/// `CGameConsole::PossibleMaps`.
fn possible_maps(ctx: &Ctx<'_>, s: &str) -> Vec<String> {
    ctx.client
        .maplist_entries()
        .iter()
        .filter(|e| cstr::find_nocase(e.as_bytes(), s.as_bytes()).is_some())
        .cloned()
        .collect()
}

/// `Prompt`.
fn prompt_text(con: &Instance, console_type: i32, ctx: &Ctx<'_>) -> String {
    let p = if con.searching {
        format!("{}: ", localize("Searching"))
    } else if console_type == CONSOLETYPE_REMOTE {
        let state = ctx.client.state();
        if state == ClientState::Loading || state == ClientState::Online {
            if ctx.client.rcon_authed() {
                "rcon> ".to_string()
            } else if con.username_req && !con.user_got {
                format!("{}> ", localize("Enter Username"))
            } else {
                format!("{}> ", localize("Enter Password"))
            }
        } else {
            format!("{}> ", localize("NOT CONNECTED"))
        }
    } else {
        "> ".to_string()
    };
    cstr::copy_trunc_str(&p, 32)
}

/// `ConsoleScaleFunc`: only defined for 0<=t<=1.
fn console_scale_func(t: f32) -> f32 {
    (1.0 - t).acos().sin()
}

/// The open/close animation (`m_ConsoleType`, `m_ConsoleState`,
/// `m_StateChangeStart/End`).
struct ToggleState {
    console_type: i32,
    console_state: i32,
    state_change_start: f32,
    state_change_end: f32,
}

impl ToggleState {
    /// `Toggle(Type)` without its side effects on the line input, the mouse
    /// mode and the other components: returns whether the console started
    /// closing.
    fn toggle(&mut self, ty: i32, now: f32, ui: &mut renet_ui::Ui) -> bool {
        let mut closing = false;
        if self.console_type != ty
            && (self.console_state == CONSOLE_OPEN || self.console_state == CONSOLE_OPENING)
        {
            // don't toggle console, just switch what console to use
        } else {
            if self.console_state == CONSOLE_CLOSED || self.console_state == CONSOLE_OPEN {
                self.state_change_start = now;
                self.state_change_end = self.state_change_start + STATE_CHANGE_DURATION;
            } else {
                let progress = (now - self.state_change_start).min(STATE_CHANGE_DURATION);
                let reversed_progress =
                    (STATE_CHANGE_DURATION - progress).max(STATE_CHANGE_DURATION * 0.01);
                self.state_change_start = now;
                self.state_change_end = self.state_change_start + reversed_progress;
            }

            if self.console_state == CONSOLE_CLOSED || self.console_state == CONSOLE_CLOSING {
                ui.set_enabled(false);
                self.console_state = CONSOLE_OPENING;
            } else {
                ui.set_enabled(true);
                closing = true;
                self.console_state = CONSOLE_CLOSING;
            }
        }
        self.console_type = ty;
        closing
    }
}

/// The engine state `OnRender` reads before lending the input to the UI.
struct FrameInput {
    native_mouse_pos: GVec2,
    native_mouse_pressed: bool,
    window_size: GVec2,
    layout_code: String,
    reverse_map: Vec<(char, char)>,
}

/// `CGameConsole`.
pub struct GameConsole {
    inst: [Instance; 2],
    st: ToggleState,
    wants_selection_copy: bool,
    touch_state: TouchState,
    button_press_position: GVec2,
    button_pressed: bool,
    /// `CConsoleLogger::m_Filter`.
    log_filter: Arc<AtomicI32>,
    timestamps_enabled: Arc<AtomicI32>,
    /// `Toggle` closed the console inside the UI pass: the mouse mode and
    /// `GameClient()->OnRelease()` follow once the input is back.
    pending_release: bool,
}

impl Default for GameConsole {
    fn default() -> Self {
        Self::new()
    }
}

impl GameConsole {
    pub fn new() -> Self {
        let timestamps_enabled = Arc::new(AtomicI32::new(0));
        GameConsole {
            inst: [
                Instance::new(CONSOLETYPE_LOCAL, timestamps_enabled.clone()),
                Instance::new(CONSOLETYPE_REMOTE, timestamps_enabled.clone()),
            ],
            st: ToggleState {
                console_type: CONSOLETYPE_LOCAL,
                console_state: CONSOLE_CLOSED,
                state_change_start: 0.0,
                state_change_end: 0.0,
            },
            wants_selection_copy: false,
            touch_state: TouchState::default(),
            button_press_position: GVec2::new(0.0, 0.0),
            button_pressed: false,
            log_filter: Arc::new(AtomicI32::new(renet_console::to_log_level_filter(0))),
            timestamps_enabled,
            pending_release: false,
        }
    }

    fn console_for_type(&mut self, ty: i32) -> &mut Instance {
        &mut self.inst[if ty == CONSOLETYPE_REMOTE { 1 } else { 0 }]
    }

    fn current_console(&mut self) -> &mut Instance {
        let t = self.st.console_type;
        self.console_for_type(t)
    }

    /// Runs `f` with the text measurements (`None` headless).
    fn with_measure<R>(ctx: &Ctx<'_>, f: impl FnOnce(&mut Option<Measure<'_>>) -> R) -> R {
        let font_size = (ctx.gs.extented.console_font_size as f32).clamp(7.0, 16.0);
        match ctx.media.text.clone() {
            Some(text_rc) => {
                let mut gfx = ctx.media.graphics.borrow_mut();
                let mut text = text_rc.borrow_mut();
                let mut m = Some(Measure {
                    gfx: &mut gfx,
                    text: &mut text,
                    font_size,
                });
                f(&mut m)
            }
            None => f(&mut None),
        }
    }

    /// `Toggle(Type)` from outside the UI pass.
    pub fn toggle(&mut self, ctx: &mut Ctx<'_>, ty: i32) {
        let now = ctx.client.global_time();
        let closing = {
            let mut ui = ctx.media.ui.borrow_mut();
            self.st.toggle(ty, now, &mut ui)
        };
        if closing {
            self.console_for_type(ty)
                .input
                .deactivate(&mut EngineUiInput(&mut *ctx.client.input));
            Self::after_close(ctx);
        }
    }

    /// The part of `Toggle` that closes: `Input()->MouseModeRelative()` and
    /// `GameClient()->OnRelease()`.
    fn after_close(ctx: &mut Ctx<'_>) {
        ctx.client.input.mouse_mode_relative();
        ctx.cmds
            .push_ctx(|ctx| ctx.for_all(|c, ctx| c.on_release(ctx)));
    }

    /// `PrintLine(Type, pLine)`.
    pub fn print_line(&self, ty: i32, line: &str) {
        if ty == CONSOLETYPE_LOCAL {
            self.inst[0].print_line(line, DEFAULT_TEXT_COLOR);
        } else if ty == CONSOLETYPE_REMOTE {
            self.inst[1].print_line(line, DEFAULT_TEXT_COLOR);
        }
    }

    fn with_self(ctx: &mut Ctx<'_>, f: impl FnOnce(&mut GameConsole, &mut Ctx<'_>)) {
        ctx.with_component(ComponentId::GameConsole, |c, ctx| {
            if let Some(gc) = c.as_any_mut().downcast_mut::<GameConsole>() {
                f(gc, ctx);
            }
        });
    }

    /// The `OnRender` part drawn with the UI.
    fn render(&mut self, ui: &mut UiCtx<'_>, ctx: &mut Ctx<'_>, fi: &FrameInput) {
        let screen = ui.screen();
        let ci = if self.st.console_type == CONSOLETYPE_REMOTE {
            1
        } else {
            0
        };
        let now = ctx.client.global_time();
        let GameConsole {
            inst,
            st,
            wants_selection_copy,
            touch_state,
            button_press_position,
            button_pressed,
            timestamps_enabled,
            pending_release,
            ..
        } = self;
        timestamps_enabled.store(
            i32::from(ctx.gs.extented.console_timestamps != 0),
            Ordering::Relaxed,
        );
        let con = &mut inst[ci];
        let ext = ctx.gs.extented.clone();
        let font_size = (ext.console_font_size as f32).clamp(7.0, 16.0);
        let height_frac = (ext.console_height_pct as f32).clamp(30.0, 90.0) / 100.0;
        let bg_alpha = (ext.console_bg_opacity as f32).clamp(20.0, 100.0) / 100.0;

        let max_console_height = screen.h * height_frac;
        let mut progress =
            (now - st.state_change_start) / (st.state_change_end - st.state_change_start);
        if progress >= 1.0 {
            progress = 1.0;
        }

        let console_height_scale = if st.console_state == CONSOLE_OPENING {
            console_scale_func(progress)
        } else if st.console_state == CONSOLE_CLOSING {
            console_scale_func(1.0 - progress)
        } else {
            console_scale_func(1.0)
        };

        let console_height = console_height_scale * max_console_height;

        let shadow_color = ColorRgba::new(0.0, 0.0, 0.0, 0.4);
        let transparent_color = ColorRgba::new(0.0, 0.0, 0.0, 0.0);
        let background_colors = [
            ColorRgba::new(0.2, 0.2, 0.2, bg_alpha),
            ColorRgba::new(0.4, 0.2, 0.2, bg_alpha),
        ];
        let border_colors = [
            ColorRgba::new(0.1, 0.1, 0.1, bg_alpha),
            ColorRgba::new(0.2, 0.1, 0.1, bg_alpha),
        ];

        ui.map_screen();

        if (con.last_font_size - font_size).abs() > f32::EPSILON {
            let mut m = Measure {
                gfx: &mut *ui.gfx,
                text: &mut *ui.text,
                font_size,
            };
            con.update_backlog_text_attributes(&mut m);
            con.has_selection = false;
        }

        {
            let gfx = &mut *ui.gfx;
            // background
            let noise = ctx
                .gs
                .image_textures
                .get(renet_protocol::data::IMAGE_BACKGROUND_NOISE as usize)
                .copied()
                .unwrap_or_default();
            gfx.texture_set(noise);
            gfx.quads_begin();
            gfx.set_color(background_colors[ci]);
            gfx.quads_set_subset(0.0, 0.0, screen.w / 80.0, console_height / 80.0);
            gfx.quads_draw_tl(&[QuadItem::new(0.0, 0.0, screen.w, console_height)]);
            gfx.quads_end();

            // bottom border
            gfx.texture_clear();
            gfx.quads_begin();
            gfx.set_color(border_colors[ci]);
            gfx.quads_draw_tl(&[QuadItem::new(0.0, console_height, screen.w, 1.0)]);
            gfx.quads_end();

            // bottom shadow
            gfx.texture_clear();
            gfx.quads_begin();
            gfx.set_color4(
                shadow_color,
                shadow_color,
                transparent_color,
                transparent_color,
            );
            gfx.quads_draw_tl(&[QuadItem::new(0.0, console_height + 1.0, screen.w, 10.0)]);
            gfx.quads_end();
        }

        // Get height of 1 line
        let line_height = ui
            .text
            .text_bounding_box(ui.gfx, font_size, " ", None, -1.0, LINE_SPACING, 0)
            .h;

        let row_height = (font_size * 2.0).max(16.0);

        let mut x = 3.0;
        let mut y = console_height - row_height - 18.0;

        let initial_x = x;
        let initial_y = y;

        if ext.console_show_layout != 0 && !con.searching {
            let badge = if fi.layout_code.is_empty() {
                "EN"
            } else {
                fi.layout_code.as_str()
            };
            x += draw_console_layout_badge(ui, x, y + font_size / 2.0, font_size, badge);
        }

        // render prompt
        let mut prompt_cursor = TextCursor::default();
        prompt_cursor.set_position(GVec2::new(x, y + font_size / 2.0));
        prompt_cursor.font_size = font_size;

        let prompt = prompt_text(con, st.console_type, ctx);
        ui.text.text_ex(ui.gfx, &mut prompt_cursor, &prompt, None);

        // check if mouse is pressed
        let screen_size = GVec2::new(screen.w, screen.h);
        ui.update_touch_state(touch_state);
        let get_mouse_position = |ts: &TouchState| -> GVec2 {
            if ts.primary_pressed {
                GVec2::new(
                    ts.primary_position.x * screen_size.x,
                    ts.primary_position.y * screen_size.y,
                )
            } else {
                GVec2::new(
                    fi.native_mouse_pos.x / fi.window_size.x * screen_size.x,
                    fi.native_mouse_pos.y / fi.window_size.y * screen_size.y,
                )
            }
        };
        let mut button_released = false;
        if !con.mouse_is_press {
            // Keep the text selection suppressed until the frame after the buttons were released.
            *button_pressed = false;
        }
        if !con.mouse_is_press && (touch_state.primary_pressed || fi.native_mouse_pressed) {
            con.mouse_is_press = true;
            con.mouse_press = get_mouse_position(touch_state);
            *button_press_position = con.mouse_press;
        }
        if con.mouse_is_press && !touch_state.primary_pressed && !fi.native_mouse_pressed {
            con.mouse_is_press = false;
            button_released = *button_pressed;
            if st.console_state == CONSOLE_OPEN
                && con.mouse_press.y > console_height + 1.0
                && con.mouse_release.y > console_height + 1.0
            // for border
                && st.toggle(st.console_type, now, ui.ui)
            {
                con.input.deactivate(ui.input);
                con.context_menu.close();
                *pending_release = true;
            }
        }
        if con.mouse_is_press {
            con.mouse_release = get_mouse_position(touch_state);
        }
        // The touch fingers are already gone when the buttons are released, so use the last position while pressed.
        let button_mouse_position = if button_released {
            con.mouse_release
        } else {
            get_mouse_position(touch_state)
        };
        con.last_mouse_ui_pos = button_mouse_position;

        let mut hover_tooltip: Option<(UiRect, String)> = None;

        // Buttons in the top row of the console, handled before the text selection below.
        // Add another button by splitting one more rect from the button bar.
        let (button_bar, _) = screen.h_split_top(row_height);
        let (button_bar, _) = button_bar.v_split_right(10.0);
        let (mut button_bar, close_btn) = button_bar.v_split_right(row_height);
        if do_console_icon_button(
            ui,
            &close_btn,
            renet_ui::font_icon::XMARK,
            false,
            true,
            con.mouse_is_press,
            *button_press_position,
            button_mouse_position,
            button_released,
            button_pressed,
            None,
        ) && st.console_state == CONSOLE_OPEN
            && st.toggle(st.console_type, now, ui.ui)
        {
            con.input.deactivate(ui.input);
            con.context_menu.close();
            *pending_release = true;
        }

        if ext.console_search_button != 0 {
            let (next_bar, _) = button_bar.v_split_right(2.0);
            let (next_bar, search_btn) = next_bar.v_split_right(row_height);
            button_bar = next_bar;
            if search_btn.inside(button_mouse_position) {
                hover_tooltip = Some((search_btn, localize("Search (Ctrl+F)")));
            }
            if do_console_icon_button(
                ui,
                &search_btn,
                renet_ui::font_icon::MAGNIFYING_GLASS,
                con.searching,
                true,
                con.mouse_is_press,
                *button_press_position,
                button_mouse_position,
                button_released,
                button_pressed,
                None,
            ) && st.console_state == CONSOLE_OPEN
            {
                let mut m = Some(Measure {
                    gfx: &mut *ui.gfx,
                    text: &mut *ui.text,
                    font_size,
                });
                let next_search = !con.searching;
                con.set_searching(&mut m, next_search);
            }
        }

        if ext.console_action_buttons != 0 {
            let (next_bar, _) = button_bar.v_split_right(2.0);
            let (next_bar, dump_btn) = next_bar.v_split_right(row_height);
            let (next_bar, _) = next_bar.v_split_right(2.0);
            let (next_bar, bottom_btn) = next_bar.v_split_right(row_height);
            let (next_bar, _) = next_bar.v_split_right(2.0);
            let (next_bar, clear_btn) = next_bar.v_split_right(row_height);
            button_bar = next_bar;

            if dump_btn.inside(button_mouse_position) {
                hover_tooltip = Some((dump_btn, localize("Save console dump")));
            } else if bottom_btn.inside(button_mouse_position) {
                hover_tooltip = Some((bottom_btn, localize("Scroll to bottom")));
            } else if clear_btn.inside(button_mouse_position) {
                hover_tooltip = Some((clear_btn, localize("Clear console (Ctrl+L)")));
            }

            if do_console_icon_button(
                ui,
                &dump_btn,
                renet_ui::font_icon::FILE,
                false,
                true,
                con.mouse_is_press,
                *button_press_position,
                button_mouse_position,
                button_released,
                button_pressed,
                None,
            ) && st.console_state == CONSOLE_OPEN
            {
                con.dump(ctx);
            }

            let can_jump_bottom = con.backlog_cur_line > 0;
            if do_console_icon_button(
                ui,
                &bottom_btn,
                renet_ui::font_icon::CHEVRON_DOWN,
                can_jump_bottom,
                can_jump_bottom,
                con.mouse_is_press,
                *button_press_position,
                button_mouse_position,
                button_released,
                button_pressed,
                None,
            ) && st.console_state == CONSOLE_OPEN
                && can_jump_bottom
            {
                con.backlog_cur_line = 0;
                con.has_selection = false;
            }

            if do_console_icon_button(
                ui,
                &clear_btn,
                renet_ui::font_icon::TRASH,
                false,
                true,
                con.mouse_is_press,
                *button_press_position,
                button_mouse_position,
                button_released,
                button_pressed,
                None,
            ) && st.console_state == CONSOLE_OPEN
            {
                con.clear_backlog();
            }
        }

        let mut m = Some(Measure {
            gfx: &mut *ui.gfx,
            text: &mut *ui.text,
            font_size,
        });

        let scaled_line_height = line_height / screen_size.y;
        if touch_state.scroll_amount.y.abs() >= scaled_line_height {
            if touch_state.scroll_amount.y > 0.0 {
                con.backlog_cur_line += con.get_lines_to_scroll(&mut m, -1, 1);
                touch_state.scroll_amount.y -= scaled_line_height;
            } else {
                con.backlog_cur_line -= 1;
                if con.backlog_cur_line < 0 {
                    con.backlog_cur_line = 0;
                }
                touch_state.scroll_amount.y += scaled_line_height;
            }
            con.has_selection = false;
        }
        drop(m);

        x = prompt_cursor.x;

        if st.console_state == CONSOLE_OPEN && !*button_pressed {
            if con.mouse_press.y >= con.bounding_box.y
                && con.mouse_press.y < con.bounding_box.y + con.bounding_box.h
            {
                ui.input.ensure_screen_keyboard_shown();
                let mut sel: MouseSelection = con.input.mouse_selection();
                sel.selecting = con.mouse_is_press;
                sel.press_mouse = con.mouse_press;
                sel.release_mouse = con.mouse_release;
                con.input.set_mouse_selection(sel);
            } else if con.mouse_is_press {
                con.input.select_nothing();
            }
        }

        // render console input (wrap line)
        let input_hidden = con.is_input_hidden(ctx);
        con.input.set_hidden(input_hidden);
        if st.console_state == CONSOLE_OPEN {
            con.input.activate(ui.input, InputPriority::Console); // Ensure that the input is active
        }
        let flag_mask = if st.console_type == CONSOLETYPE_LOCAL {
            CFGFLAG_CLIENT
        } else {
            CFGFLAG_SERVER
        };
        let use_temp = con.use_temp(ctx);
        let input_splits = if ext.console_syntax_highlight != 0 && !con.searching && !input_hidden
        {
            let cfg_mgr = ctx.client.config_manager.borrow();
            let lookup = ClientTokenLookup {
                console: &ctx.client.console,
                config: &cfg_mgr,
                flag_mask,
                use_temp,
            };
            highlight_console_input_reshell(
                &con.input.string(),
                &lookup,
                &fi.reverse_map,
                ext.console_fix_layout != 0,
                st.console_type == CONSOLETYPE_LOCAL && ext.console_reshell != 0,
            )
        } else {
            Vec::new()
        };

        let input_cursor_rect = UiRect::new(x, y + font_size * 1.5, 0.0, 0.0);
        let was_changed = con.input.was_changed();
        let was_cursor_changed = con.input.was_cursor_changed();
        let changed = was_changed || was_cursor_changed;
        con.bounding_box = con.input.render(
            ui.gfx,
            ui.text,
            ui.input,
            &input_cursor_rect,
            font_size,
            TEXTALIGN_BL,
            changed,
            screen.w - 10.0 - x,
            LINE_SPACING,
            &input_splits,
        );
        if con.last_input_height == 0.0 && con.bounding_box.h != 0.0 {
            con.last_input_height = con.bounding_box.h;
        }
        if con.input.has_selection() {
            con.has_selection = false; // Clear console selection if we have a line input selection
        }

        y -= con.bounding_box.h - font_size;

        if con.last_input_height != con.bounding_box.h {
            con.has_selection = false;
            con.mouse_is_press = false;
            con.last_input_height = con.bounding_box.h;
        }

        // render possible commands and inline autocomplete
        con.inline_suggestion = None;
        let mut pending_popup: Option<(Vec<(String, String)>, String, i32, bool)> = None;
        if !con.searching
            && (st.console_type == CONSOLETYPE_LOCAL || ctx.client.rcon_authed())
            && !con.input.is_empty()
        {
            con.update_completion_suggestions(ctx);

            if ext.console_inline_autocomplete != 0
                && !input_hidden
                && !con.input.has_selection()
            {
                let input_str = con.input.string();
                let cursor_at_end = con.input.cursor_offset() == con.input.len();
                let cursor_pos = con.input.cursor_offset() as i32;
                let (_, arg_pos, _) = argument_completion_around(&input_str, cursor_pos);
                let history_entries = con.history.entries();
                let cmd_list = if !con.completion.command_suggestions.is_empty() {
                    &con.completion.command_suggestions
                } else {
                    &con.layout_suggestions
                };
                if let Some(suffix) = find_inline_autocomplete(
                    &input_str,
                    cursor_at_end,
                    &history_entries,
                    cmd_list,
                    &con.completion.argument_suggestions,
                    arg_pos,
                ) {
                    let caret = con.input.caret_position();
                    let avail_w = (screen.w - 10.0 - caret.x).max(0.0);
                    if avail_w > font_size * 0.5 && caret.y >= 0.0 {
                        let mut ghost_cursor = TextCursor::default();
                        ghost_cursor.set_position(caret);
                        ghost_cursor.font_size = font_size;
                        ghost_cursor.line_width = avail_w;
                        ghost_cursor.max_lines = 1;
                        ui.text
                            .set_text_color(ColorRgba::new(0.62, 0.66, 0.72, 0.70));
                        ui.text.text_ex(ui.gfx, &mut ghost_cursor, &suffix, None);
                        ui.text.set_text_color(DEFAULT_TEXT_COLOR);
                    }
                    con.inline_suggestion = Some(suffix);
                }
            }

            if ext.console_popup_completion != 0 {
                if con.mouse_is_press
                    && con
                        .completion_popup
                        .popup_rect
                        .is_some_and(|r| r.inside(*button_press_position))
                {
                    *button_pressed = true;
                }

                let is_arg = con.completion.command_suggestions.is_empty()
                    && con.layout_suggestions.is_empty()
                    && con.completion.is_command
                    && !con.completion.argument_suggestions.is_empty();
                let buffer = con.completion.completion_buffer.clone();
                let cursor = con.input.cursor_offset() as i32;
                let query = if is_arg {
                    con.completion.completion_buffer_argument.clone()
                } else {
                    con.completion.get_command(&buffer, cursor)
                };
                let chosen_idx = if is_arg {
                    con.completion.completion_chosen_argument
                } else if !con.completion.command_suggestions.is_empty() {
                    con.completion.completion_chosen
                } else {
                    -1
                };
                let items: Vec<(String, String)> = if is_arg {
                    con.completion
                        .argument_suggestions
                        .iter()
                        .map(|s| (s.clone(), String::new()))
                        .collect()
                } else if !con.completion.command_suggestions.is_empty() {
                    con.completion
                        .command_suggestions
                        .iter()
                        .map(|name| {
                            let meta = ctx
                                .client
                                .console
                                .get_command_info(name, flag_mask, use_temp)
                                .map(|i| {
                                    if i.params.is_empty() {
                                        i.help
                                    } else if i.help.is_empty() {
                                        i.params
                                    } else {
                                        format!("{}  —  {}", i.params, i.help)
                                    }
                                })
                                .unwrap_or_default();
                            (name.clone(), meta)
                        })
                        .collect()
                } else {
                    con.layout_suggestions
                        .iter()
                        .map(|name| {
                            let meta = ctx
                                .client
                                .console
                                .get_command_info(name, flag_mask, use_temp)
                                .map(|i| i.params)
                                .unwrap_or_default();
                            (name.clone(), meta)
                        })
                        .collect()
                };

                // Keep compact usage line at the bottom when a single command is active
                if items.is_empty() && con.completion.is_command {
                    con.completion_popup.clear_rects();
                    let mut info_cursor = TextCursor::default();
                    info_cursor.set_position(GVec2::new(initial_x, initial_y + row_height + 2.0));
                    info_cursor.font_size = font_size;
                    ui.text.set_text_color(ColorRgba::new(0.85, 0.85, 0.88, 1.0));
                    let buf = cstr::copy_trunc_str(
                        &format!(
                            "Usage: {} {}  |  {}",
                            con.completion.command_name,
                            con.completion.command_params,
                            con.completion.command_help
                        ),
                        1024,
                    );
                    ui.text.text_ex(ui.gfx, &mut info_cursor, &buf, None);
                    ui.text.set_text_color(DEFAULT_TEXT_COLOR);
                } else {
                    pending_popup = Some((items, query, chosen_idx, is_arg));
                }
            } else {
                con.completion_popup.clear_rects();
                let width = screen.w;
                let mut info = CompletionRenderInfo {
                    cursor: TextCursor::default(),
                    current_cmd: String::new(),
                    wanted_completion: con.completion.completion_chosen,
                    offset: con.completion_render_offset,
                    width,
                    total_width: 0.0,
                };
                let buffer = con.completion.completion_buffer.clone();
                let cursor = con.input.cursor_offset() as i32;
                info.current_cmd = con.completion.get_command(&buffer, cursor);

                info.cursor.set_position(GVec2::new(
                    initial_x - info.offset,
                    initial_y + row_height + 2.0,
                ));
                info.cursor.font_size = font_size;

                let mut offset_change = con.completion_render_offset_change;
                for (i, s) in con.completion.command_suggestions.iter().enumerate() {
                    info.render(ui.gfx, ui.text, i as i32, s, &mut offset_change);
                }
                let num_commands = con.completion.command_suggestions.len();
                info.total_width = info.cursor.x + info.offset;
                con.completion_render_offset = info.offset;

                if num_commands == 0 && con.completion.is_command {
                    let mut num_arguments = 0;
                    if !con.completion.argument_suggestions.is_empty() {
                        info.wanted_completion = con.completion.completion_chosen_argument;
                        info.total_width = 0.0;
                        info.current_cmd = con.completion.completion_buffer_argument.clone();

                        for (i, s) in con.completion.argument_suggestions.iter().enumerate() {
                            info.render(ui.gfx, ui.text, i as i32, s, &mut offset_change);
                        }
                        num_arguments = con.completion.argument_suggestions.len();
                        info.total_width = info.cursor.x + info.offset;
                        con.completion_render_offset = info.offset;
                    }

                    if num_arguments == 0 && con.completion.is_command {
                        let buf = cstr::copy_trunc_str(
                            &format!("Help: {} ", con.completion.command_help),
                            1024,
                        );
                        ui.text.text_ex(ui.gfx, &mut info.cursor, &buf, None);
                        ui.text
                            .set_text_color(ColorRgba::new(0.75, 0.75, 0.75, 1.0));
                        let buf = cstr::copy_trunc_str(
                            &format!(
                                "Usage: {} {}",
                                con.completion.command_name, con.completion.command_params
                            ),
                            1024,
                        );
                        ui.text.text_ex(ui.gfx, &mut info.cursor, &buf, None);
                    }
                }
                con.completion_render_offset_change = offset_change;

                // Reset animation offset in case our chosen completion index changed due to new commands being added/removed
                if con.completion.queue_reset_animation {
                    con.completion_render_offset += con.completion_render_offset_change;
                    con.completion_render_offset_change = 0.0;
                    con.completion.queue_reset_animation = false;
                }
                ui.do_smooth_scroll_logic(
                    &mut con.completion_render_offset,
                    &mut con.completion_render_offset_change,
                    info.width,
                    info.total_width,
                    false,
                    10.0,
                );
            }
        } else if con.searching && !con.input.is_empty() {
            con.completion_popup.clear_rects();
            // Render current match and match count
            let mut match_info_cursor = TextCursor::default();
            match_info_cursor.set_position(GVec2::new(initial_x, initial_y + row_height + 2.0));
            match_info_cursor.font_size = font_size;
            ui.text.set_text_color(ColorRgba::new(0.8, 0.8, 0.8, 1.0));
            if !con.search_matches.is_empty() {
                let buf = localize("Match %d of %d")
                    .replacen("%d", &(con.current_match_index + 1).to_string(), 1)
                    .replacen("%d", &con.search_matches.len().to_string(), 1);
                let buf = cstr::copy_trunc_str(&buf, 64);
                ui.text.text_ex(ui.gfx, &mut match_info_cursor, &buf, None);
            } else {
                ui.text.text_ex(
                    ui.gfx,
                    &mut match_info_cursor,
                    &localize("No results"),
                    None,
                );
            }
            if ext.console_search_button != 0 {
                let btn_size = (font_size + 4.0).max(13.0);
                let btn_y = initial_y + row_height + 0.5;
                let mut bx = match_info_cursor.x + 8.0;
                let prev_rect = UiRect::new(bx, btn_y, btn_size, btn_size);
                bx += btn_size + 2.0;
                let next_rect = UiRect::new(bx, btn_y, btn_size, btn_size);
                bx += btn_size + 2.0;
                let close_search_rect = UiRect::new(bx, btn_y, btn_size, btn_size);

                let has_matches = !con.search_matches.is_empty();
                let prev_clicked = do_console_icon_button(
                    ui,
                    &prev_rect,
                    renet_ui::font_icon::CHEVRON_UP,
                    false,
                    has_matches,
                    con.mouse_is_press,
                    *button_press_position,
                    button_mouse_position,
                    button_released,
                    button_pressed,
                    Some(Corners::ALL),
                );
                let next_clicked = do_console_icon_button(
                    ui,
                    &next_rect,
                    renet_ui::font_icon::CHEVRON_DOWN,
                    false,
                    has_matches,
                    con.mouse_is_press,
                    *button_press_position,
                    button_mouse_position,
                    button_released,
                    button_pressed,
                    Some(Corners::ALL),
                );
                let close_clicked = do_console_icon_button(
                    ui,
                    &close_search_rect,
                    renet_ui::font_icon::XMARK,
                    false,
                    true,
                    con.mouse_is_press,
                    *button_press_position,
                    button_mouse_position,
                    button_released,
                    button_pressed,
                    Some(Corners::ALL),
                );
                if (prev_clicked && has_matches) || (next_clicked && has_matches) || close_clicked {
                    let mut m_nav = Some(Measure {
                        gfx: &mut *ui.gfx,
                        text: &mut *ui.text,
                        font_size,
                    });
                    if close_clicked {
                        con.set_searching(&mut m_nav, false);
                    } else if prev_clicked && has_matches {
                        con.select_next_search_match(&mut m_nav, -1);
                    } else if next_clicked && has_matches {
                        con.select_next_search_match(&mut m_nav, 1);
                    }
                }
                if prev_rect.inside(button_mouse_position) {
                    hover_tooltip = Some((prev_rect, localize("Previous match")));
                } else if next_rect.inside(button_mouse_position) {
                    hover_tooltip = Some((next_rect, localize("Next match")));
                } else if close_search_rect.inside(button_mouse_position) {
                    hover_tooltip = Some((close_search_rect, localize("Close search (Esc)")));
                }
            }
        } else {
            con.completion_popup.clear_rects();
        }

        {
            let mut m = Some(Measure {
                gfx: &mut *ui.gfx,
                text: &mut *ui.text,
                font_size,
            });
            // PumpBacklogPending maps the UI screen first
            let w = screen.w;
            if let Some(mm) = m.as_mut() {
                mm.gfx.map_screen_to_size(w, screen.h);
            }
            con.pump_backlog_pending(m.as_mut());
            if con.new_line_counter != 0 {
                con.update_search(&mut m);

                // keep scroll position when new entries are printed.
                if con.backlog_cur_line != 0 || con.has_selection {
                    con.backlog_cur_line += con.new_line_counter;
                    con.backlog_last_active_line += con.new_line_counter;
                }
                if con.new_line_counter < 0 {
                    con.new_line_counter = 0;
                }
            }
        }

        // render console log (current entry, status, wrap lines)
        con.backlog_hits.clear();
        let mut live_selection_string = String::new();
        let mut entry = con.backlog.last();
        let mut offset_y = 0.0f32;

        let mut selection_string = String::new();

        if con.backlog_last_active_line < 0 {
            con.backlog_last_active_line = con.backlog_cur_line;
        }

        let mut line_num = -1;
        con.lines_rendered = 0;

        let mut skipped_lines = 0;
        let mut first = true;

        let x_scale = ui.gfx.screen_width() as f32 / screen.w;
        let y_scale = ui.gfx.screen_height() as f32 / screen.h;
        let calc_offset_y = line_height * ((y - row_height) / line_height).floor();
        let clip_start_y = (y - calc_offset_y) * y_scale;
        ui.gfx.clip_enable(
            0,
            clip_start_y as i32,
            (screen.w * x_scale) as i32,
            ((y + 2.0) * y_scale - clip_start_y) as i32,
        );

        while let Some(id) = entry {
            {
                let mut m = Some(Measure {
                    gfx: &mut *ui.gfx,
                    text: &mut *ui.text,
                    font_size,
                });
                con.entry_line_count(&mut m, id);
            }
            let Some(e) = con.backlog.get(id).cloned() else {
                break;
            };

            line_num += e.line_count;
            if line_num < con.backlog_last_active_line {
                skipped_lines += e.line_count;
                entry = con.backlog.prev(id);
                continue;
            }
            ui.text.set_text_color(e.print_color);

            if first {
                offset_y -= (con.backlog_last_active_line - skipped_lines) as f32 * line_height;
            }

            let local_offset_y = offset_y + e.y_offset / e.line_count as f32;
            offset_y += e.y_offset;

            // Only apply offset if we do not keep scroll position (m_BacklogCurLine == 0)
            if (con.has_selection || con.mouse_is_press)
                && con.new_line_counter > 0
                && con.backlog_cur_line == 0
            {
                con.mouse_press.y -= e.y_offset;
                if !con.mouse_is_press {
                    con.mouse_release.y -= e.y_offset;
                }
            }

            // stop rendering when lines reach the top
            let outside = y - offset_y <= row_height;
            let can_render_one_line = y - local_offset_y > row_height;
            if outside && !can_render_one_line {
                break;
            }

            let lines_not_rendered = e.line_count
                - (((y - local_offset_y) / row_height).floor() as i32).min(e.line_count);
            con.lines_rendered -= lines_not_rendered;

            let y_top = y - offset_y;
            con.backlog_hits.push(ConsoleBacklogHit {
                y_top,
                y_bottom: y_top + e.y_offset,
                text: e.text.clone(),
            });

            let mut entry_cursor = TextCursor::default();
            entry_cursor.set_position(GVec2::new(0.0, y_top));
            entry_cursor.font_size = font_size;
            entry_cursor.line_width = screen.w - 10.0;
            entry_cursor.max_lines = e.line_count;
            entry_cursor.line_spacing = LINE_SPACING;
            entry_cursor.calculate_selection_mode = if st.console_state == CONSOLE_OPEN
                && !*button_pressed
                && !con.context_menu.open
                && con.completion_popup.popup_rect.is_none_or(|r| !r.inside(con.mouse_press))
                && con.mouse_press.y < con.bounding_box.y
                && (con.mouse_is_press
                    || (con.cur_sel_start != con.cur_sel_end)
                    || con.has_selection)
            {
                SelectionMode::Calculate
            } else {
                SelectionMode::None
            };
            entry_cursor.press_mouse = con.mouse_press;
            entry_cursor.release_mouse = con.mouse_release;

            let base_splits = if ext.console_output_highlight != 0 {
                let cfg_mgr = ctx.client.config_manager.borrow();
                let lookup = ClientTokenLookup {
                    console: &ctx.client.console,
                    config: &cfg_mgr,
                    flag_mask,
                    use_temp,
                };
                highlight_console_output(&e.text, &lookup)
            } else {
                Vec::new()
            };

            let search_splits: Vec<TextColorSplit> =
                if con.searching && con.current_match_index != -1 {
                    let entry_line = line_num + 1 - e.line_count;
                    let current = con.search_matches[con.current_match_index as usize];
                    let input_len = con.input.len() as i32;
                    con.search_matches
                        .iter()
                        .filter(|m| m.entry_line == entry_line)
                        .map(|m| {
                            let is_selected =
                                current.entry_line == m.entry_line && current.pos == m.pos;
                            TextColorSplit {
                                char_index: m.pos,
                                length: input_len,
                                color: if is_selected {
                                    SEARCH_SELECTED_COLOR
                                } else {
                                    SEARCH_HIGHLIGHT_COLOR
                                },
                            }
                        })
                        .collect()
                } else {
                    Vec::new()
                };

            entry_cursor.color_splits = merge_color_splits(&base_splits, &search_splits);

            ui.text.text_ex(ui.gfx, &mut entry_cursor, &e.text, None);
            entry_cursor.color_splits = Vec::new();

            if entry_cursor.calculate_selection_mode == SelectionMode::Calculate {
                con.cur_sel_start = entry_cursor.selection_start.min(entry_cursor.selection_end);
                con.cur_sel_end = entry_cursor.selection_start.max(entry_cursor.selection_end);
            }
            con.lines_rendered += if first {
                e.line_count - (con.backlog_last_active_line - skipped_lines)
            } else {
                e.line_count
            };

            if con.cur_sel_start != con.cur_sel_end {
                let b = e.text.as_bytes();
                let off_start = renet_ui::util::utf8_offset_chars_to_bytes(
                    b,
                    con.cur_sel_start.max(0) as usize,
                );
                let off_end = renet_ui::util::utf8_offset_chars_to_bytes(
                    b,
                    con.cur_sel_end.max(0) as usize,
                );
                let part = String::from_utf8_lossy(
                    &b[off_start.min(b.len())..off_end.min(b.len())],
                )
                .into_owned();
                if !live_selection_string.is_empty() {
                    live_selection_string.insert(0, '\n');
                }
                live_selection_string.insert_str(0, &part);
                if *wants_selection_copy {
                    let has_new_line = !selection_string.is_empty();
                    let mut copy_part = part;
                    if has_new_line {
                        copy_part.push('\n');
                    }
                    selection_string.insert_str(0, &copy_part);
                }
                con.has_selection = true;
            }

            if con.new_line_counter > 0 {
                // Decrease by the entry line count since we can have multiline entries
                con.new_line_counter -= e.line_count;
            }

            entry = con.backlog.prev(id);

            // reset color
            ui.text.set_text_color(DEFAULT_TEXT_COLOR);
            first = false;

            if entry.is_none() {
                break;
            }
        }
        con.last_selection_text = live_selection_string;

        // Make sure to reset m_NewLineCounter when we are done drawing
        // This is because otherwise, if many entries are printed at once while console is
        // hidden, m_NewLineCounter will always be > 0 since the console won't be able to render
        // them all, thus wont be able to decrease m_NewLineCounter to 0.
        // This leads to an infinite increase of m_BacklogCurLine and m_BacklogLastActiveLine
        // when we want to keep scroll position.
        con.new_line_counter = 0;

        ui.gfx.clip_disable();

        con.backlog_last_active_line = con.backlog_cur_line;

        if *wants_selection_copy && !selection_string.is_empty() {
            con.has_selection = false;
            con.cur_sel_start = -1;
            con.cur_sel_end = -1;
            ui.input.set_clipboard_text(&selection_string);
            *wants_selection_copy = false;
        }

        ui.text.set_text_color(DEFAULT_TEXT_COLOR);

        // render current lines and status (locked, following)
        let status = if con.backlog_cur_line != 0 {
            localize("Locked")
        } else {
            localize("Following")
        };
        let buf = localize("Lines %d - %d (%s)")
            .replacen("%d", &(con.backlog_cur_line + 1).to_string(), 1)
            .replacen(
                "%d",
                &(con.backlog_cur_line + con.lines_rendered).to_string(),
                1,
            )
            .replacen("%s", &status, 1);
        let buf = cstr::copy_trunc_str(&buf, 128);
        ui.text
            .text(ui.gfx, 10.0, font_size / 2.0, font_size, &buf, -1.0);

        if st.console_type == CONSOLETYPE_REMOTE
            && (ctx.client.receiving_rcon_commands() || ctx.client.receiving_maplist())
        {
            let percentage = if ctx.client.receiving_rcon_commands() {
                ctx.client.got_rcon_commands_percentage()
            } else {
                ctx.client.got_maplist_percentage()
            };
            let props = renet_ui::ProgressSpinnerProperties {
                progress: percentage,
                ..Default::default()
            };
            ui.render_progress_spinner(
                GVec2::new(screen.w / 4.0 + font_size / 2.0, font_size),
                font_size / 2.0,
                &props,
            );

            let mut loading = if ctx.client.receiving_rcon_commands() {
                localize("Loading commands…")
            } else {
                localize("Loading maps…")
            };
            loading = cstr::copy_trunc_str(&loading, 128);
            if percentage > 0.0 {
                let pct = cstr::copy_trunc_str(&format!(" {}%", (percentage * 100.0) as i32), 8);
                loading = cstr::copy_trunc_str(&format!("{loading}{pct}"), 128);
            }
            ui.text.text(
                ui.gfx,
                screen.w / 4.0 + font_size + 2.0,
                font_size / 2.0,
                font_size,
                &loading,
                -1.0,
            );
        }

        // render version
        let buf = format!(
            "v{} on {} {}",
            renet_protocol::version::GAME_VERSION,
            renet_engine::http::CONF_PLATFORM_STRING,
            renet_engine::http::CONF_ARCH_STRING
        );
        let w = ui.text.text_width(ui.gfx, font_size, &buf, None, -1.0, 0);
        ui.text.text(
            ui.gfx,
            button_bar.x + button_bar.w - w - 10.0,
            font_size / 2.0,
            font_size,
            &buf,
            -1.0,
        );

        if let Some((items, query, chosen_idx, is_arg)) = pending_popup {
            con.completion_popup.clear_rects();
            if let Some(clicked) = render_console_completion_popup(
                ui,
                &mut con.completion_popup,
                &items,
                &query,
                chosen_idx,
                con.completion.is_command,
                &con.completion.command_name,
                &con.completion.command_params,
                &con.completion.command_help,
                initial_x,
                y - 2.0,
                screen.w - 16.0,
                font_size,
                con.mouse_is_press,
                *button_press_position,
                button_mouse_position,
                button_released,
                button_pressed,
            ) {
                con.apply_completion_choice(ctx, clicked, is_arg);
            }
        }

        if con.context_menu.open {
            if let Some(action) = render_console_context_menu(
                ui,
                &mut con.context_menu,
                screen.w,
                console_height,
                font_size,
                con.mouse_is_press,
                *button_press_position,
                button_mouse_position,
                button_released,
                button_pressed,
            ) {
                match action {
                    ConsoleContextAction::CopySelection => {
                        let text = con.context_menu.selected_text.clone();
                        if !text.is_empty() {
                            ui.input.set_clipboard_text(&text);
                        }
                    }
                    ConsoleContextAction::CopyLine => {
                        let text = con.context_menu.line_text.clone();
                        if !text.is_empty() {
                            ui.input.set_clipboard_text(&text);
                        }
                    }
                    ConsoleContextAction::InsertCommand => {
                        if let Some(cmd) = extract_console_command_from_line(&con.context_menu.line_text)
                        {
                            con.searching = false;
                            con.input.set(&cmd);
                            con.smart_history.reset();
                        }
                    }
                    ConsoleContextAction::SearchText => {
                        let query = if !con.context_menu.selected_text.is_empty() {
                            con.context_menu.selected_text.clone()
                        } else {
                            extract_console_command_from_line(&con.context_menu.line_text)
                                .unwrap_or_else(|| con.context_menu.line_text.trim().to_owned())
                        };
                        let mut m_ctx = Some(Measure {
                            gfx: &mut *ui.gfx,
                            text: &mut *ui.text,
                            font_size,
                        });
                        con.current_search_string = query;
                        con.set_searching(&mut m_ctx, true);
                    }
                }
                con.context_menu.close();
            } else if button_released
                && !*button_pressed
                && con
                    .context_menu
                    .menu_rect
                    .is_some_and(|r| !r.inside(button_mouse_position))
            {
                con.context_menu.close();
            }
        }

        if let Some((anchor, tip)) = hover_tooltip {
            draw_console_tooltip(ui, &anchor, &tip, screen.w, font_size);
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn do_console_icon_button(
    ui: &mut UiCtx<'_>,
    rect: &UiRect,
    icon: &str,
    highlighted: bool,
    enabled: bool,
    mouse_is_press: bool,
    press_pos: GVec2,
    mouse_pos: GVec2,
    button_released: bool,
    button_pressed: &mut bool,
    corners: Option<i32>,
) -> bool {
    let pressed_inside = enabled && rect.inside(press_pos);
    let mouse_inside = enabled && rect.inside(mouse_pos);
    let active = mouse_is_press && pressed_inside;
    if active {
        *button_pressed = true;
    }
    let color_mul = if !enabled {
        0.35
    } else if active {
        ui.ui.button_color_mul_active()
    } else if mouse_inside {
        ui.ui.button_color_mul_hot()
    } else {
        ui.ui.button_color_mul_default()
    };
    let bg_color = if highlighted {
        ColorRgba::new(0.24, 0.56, 0.92, 0.52 * color_mul)
    } else {
        ColorRgba::new(1.0, 1.0, 1.0, 0.45 * color_mul)
    };
    ui.draw_button_font_icon(
        icon,
        rect,
        bg_color,
        corners.unwrap_or(Corners::B),
        enabled,
    );
    button_released && pressed_inside && mouse_inside
}

fn draw_console_layout_badge(
    ui: &mut UiCtx<'_>,
    x: f32,
    y: f32,
    font_size: f32,
    code: &str,
) -> f32 {
    let badge_fs = (font_size * 0.85).max(7.0);
    let tw = ui.text.text_width(ui.gfx, badge_fs, code, None, -1.0, 0);
    let w = tw + 6.0;
    let h = font_size + 2.0;
    let rect = UiRect::new(x, y - 1.0, w, h);
    rect.draw(ui.gfx, ColorRgba::new(0.12, 0.14, 0.18, 0.85), Corners::ALL, 2.0);
    ui.text.set_text_color(ColorRgba::new(0.76, 0.84, 0.96, 0.95));
    let mut cur = TextCursor::default();
    cur.set_position(GVec2::new(x + 3.0, y + (font_size - badge_fs) * 0.5));
    cur.font_size = badge_fs;
    ui.text.text_ex(ui.gfx, &mut cur, code, None);
    ui.text.set_text_color(DEFAULT_TEXT_COLOR);
    w + 4.0
}

fn draw_console_tooltip(
    ui: &mut UiCtx<'_>,
    anchor: &UiRect,
    text: &str,
    screen_w: f32,
    font_size: f32,
) {
    let tip_fs = (font_size * 0.9).max(8.0);
    let tw = ui.text.text_width(ui.gfx, tip_fs, text, None, -1.0, 0);
    let w = tw + 10.0;
    let h = tip_fs + 6.0;
    let x = (anchor.x + anchor.w * 0.5 - w * 0.5).clamp(4.0, (screen_w - w - 4.0).max(4.0));
    let y = anchor.y + anchor.h + 4.0;
    let rect = UiRect::new(x, y, w, h);
    rect.draw(ui.gfx, ColorRgba::new(0.08, 0.09, 0.11, 0.95), Corners::ALL, 3.0);
    ui.text.set_text_color(ColorRgba::new(0.94, 0.96, 0.98, 1.0));
    ui.text.text(ui.gfx, x + 5.0, y + 3.0, tip_fs, text, -1.0);
    ui.text.set_text_color(DEFAULT_TEXT_COLOR);
}

#[allow(clippy::too_many_arguments)]
fn render_console_completion_popup(
    ui: &mut UiCtx<'_>,
    state: &mut ConsoleCompletionPopupState,
    items: &[(String, String)],
    query: &str,
    chosen_idx: i32,
    is_command: bool,
    cmd_name: &str,
    cmd_params: &str,
    cmd_help: &str,
    anchor_x: f32,
    anchor_bottom_y: f32,
    max_width: f32,
    font_size: f32,
    mouse_is_press: bool,
    press_pos: GVec2,
    mouse_pos: GVec2,
    button_released: bool,
    button_pressed: &mut bool,
) -> Option<usize> {
    if items.is_empty() {
        return None;
    }

    let total = items.len();
    state.sync(total, chosen_idx, MAX_CONSOLE_POPUP_ROWS);
    let visible = total.min(MAX_CONSOLE_POPUP_ROWS);
    let row_h = font_size + 5.0;
    let footer_h = if is_command { row_h + 2.0 } else { 0.0 };
    let pad = 4.0;
    let popup_w = (max_width * 0.65).clamp(240.0, max_width.max(240.0));
    let popup_h = visible as f32 * row_h + pad * 2.0 + footer_h;
    let popup_y = (anchor_bottom_y - popup_h).max(24.0);
    let popup_rect = UiRect::new(anchor_x, popup_y, popup_w, popup_h);
    state.popup_rect = Some(popup_rect);

    if mouse_is_press && popup_rect.inside(press_pos) {
        *button_pressed = true;
    }

    let border_rect = UiRect::new(
        popup_rect.x - 1.0,
        popup_rect.y - 1.0,
        popup_rect.w + 2.0,
        popup_rect.h + 2.0,
    );
    border_rect.draw(
        ui.gfx,
        ColorRgba::new(0.28, 0.34, 0.44, 0.85),
        Corners::ALL,
        4.5,
    );
    popup_rect.draw(ui.gfx, ColorRgba::new(0.08, 0.09, 0.12, 0.96), Corners::ALL, 4.0);

    let start = state.scroll_offset.min(total.saturating_sub(visible));
    let end = (start + visible).min(total);
    let list_w = if total > visible {
        popup_w - 10.0
    } else {
        popup_w
    };

    let mut clicked = None;
    for (row_i, idx) in (start..end).enumerate() {
        let (ref name, ref meta) = items[idx];
        let row_rect = UiRect::new(
            popup_rect.x + 2.0,
            popup_rect.y + pad + row_i as f32 * row_h,
            list_w - 4.0,
            row_h,
        );
        state.item_rects.push((idx, row_rect));

        let is_chosen = chosen_idx == idx as i32;
        let is_hovered = row_rect.inside(mouse_pos);
        if is_chosen || is_hovered {
            let bg = if is_chosen {
                ColorRgba::new(0.20, 0.45, 0.78, 0.70)
            } else {
                ColorRgba::new(1.0, 1.0, 1.0, 0.12)
            };
            row_rect.draw(ui.gfx, bg, Corners::ALL, 2.0);
        }

        let mut cur = TextCursor::default();
        cur.set_position(GVec2::new(row_rect.x + 5.0, row_rect.y + 2.5));
        cur.font_size = font_size;
        let base_color = if is_chosen {
            ColorRgba::new(1.0, 1.0, 1.0, 1.0)
        } else {
            ColorRgba::new(0.86, 0.89, 0.93, 1.0)
        };
        if !query.is_empty()
            && let Some(match_start) = cstr::find_nocase(name.as_bytes(), query.as_bytes())
        {
            let mlen = query.len().min(name.len() - match_start);
            ui.text.set_text_color(base_color);
            ui.text.text_ex(ui.gfx, &mut cur, name, Some(match_start));
            ui.text.set_text_color(ColorRgba::new(1.0, 0.78, 0.25, 1.0));
            ui.text
                .text_ex(ui.gfx, &mut cur, &name[match_start..], Some(mlen));
            ui.text.set_text_color(base_color);
            ui.text
                .text_ex(ui.gfx, &mut cur, &name[match_start + mlen..], None);
        } else {
            ui.text.set_text_color(base_color);
            ui.text.text_ex(ui.gfx, &mut cur, name, None);
        }

        if !meta.is_empty() {
            let meta_x = (cur.x + 8.0).max(row_rect.x + popup_w * 0.36);
            let meta_avail = (row_rect.x + row_rect.w - meta_x - 4.0).max(0.0);
            if meta_avail > font_size * 2.0 {
                let meta_fs = (font_size * 0.9).max(7.5);
                let mut mcur = TextCursor::default();
                mcur.set_position(GVec2::new(meta_x, row_rect.y + 2.5 + (font_size - meta_fs) * 0.5));
                mcur.font_size = meta_fs;
                mcur.line_width = meta_avail;
                mcur.max_lines = 1;
                ui.text.set_text_color(ColorRgba::new(0.62, 0.66, 0.72, 0.95));
                ui.text.text_ex(ui.gfx, &mut mcur, meta, None);
            }
        }

        if button_released && row_rect.inside(press_pos) && is_hovered {
            clicked = Some(idx);
        }
    }

    if total > visible {
        let track = UiRect::new(
            popup_rect.x + popup_w - 6.0,
            popup_rect.y + pad,
            3.0,
            visible as f32 * row_h,
        );
        track.draw(ui.gfx, ColorRgba::new(1.0, 1.0, 1.0, 0.10), Corners::ALL, 1.5);
        let frac_h = (visible as f32 / total as f32).clamp(0.15, 1.0);
        let thumb_h = track.h * frac_h;
        let max_off = (total - visible).max(1) as f32;
        let thumb_y = track.y + (start as f32 / max_off) * (track.h - thumb_h);
        UiRect::new(track.x, thumb_y, track.w, thumb_h).draw(
            ui.gfx,
            ColorRgba::new(0.7, 0.75, 0.85, 0.55),
            Corners::ALL,
            1.5,
        );
    }

    if is_command {
        let footer_y = popup_rect.y + pad + visible as f32 * row_h + 2.0;
        let usage_fs = (font_size * 0.9).max(7.5);
        let info = cstr::copy_trunc_str(
            &format!("Usage: {} {}  —  {}", cmd_name, cmd_params, cmd_help),
            256,
        );
        let mut fcur = TextCursor::default();
        fcur.set_position(GVec2::new(popup_rect.x + 6.0, footer_y));
        fcur.font_size = usage_fs;
        fcur.line_width = popup_w - 12.0;
        fcur.max_lines = 1;
        ui.text.set_text_color(ColorRgba::new(0.68, 0.82, 0.96, 0.95));
        ui.text.text_ex(ui.gfx, &mut fcur, &info, None);
    }

    ui.text.set_text_color(DEFAULT_TEXT_COLOR);
    clicked
}

#[allow(clippy::too_many_arguments)]
fn render_console_context_menu(
    ui: &mut UiCtx<'_>,
    menu: &mut ConsoleContextMenuState,
    screen_w: f32,
    console_height: f32,
    font_size: f32,
    mouse_is_press: bool,
    press_pos: GVec2,
    mouse_pos: GVec2,
    button_released: bool,
    button_pressed: &mut bool,
) -> Option<ConsoleContextAction> {
    let mut entries: Vec<(ConsoleContextAction, String)> = Vec::new();
    if !menu.selected_text.is_empty() {
        entries.push((ConsoleContextAction::CopySelection, localize("Copy selection")));
    }
    entries.push((ConsoleContextAction::CopyLine, localize("Copy line")));
    if extract_console_command_from_line(&menu.line_text).is_some() {
        entries.push((
            ConsoleContextAction::InsertCommand,
            localize("Insert command"),
        ));
    }
    entries.push((ConsoleContextAction::SearchText, localize("Search in console")));

    let item_fs = font_size.max(9.0);
    let row_h = item_fs + 7.0;
    let pad = 4.0;
    let max_label_w = entries
        .iter()
        .map(|(_, l)| ui.text.text_width(ui.gfx, item_fs, l, None, -1.0, 0))
        .fold(0.0f32, f32::max);
    let menu_w = (max_label_w + 20.0).max(110.0);
    let menu_h = entries.len() as f32 * row_h + pad * 2.0;
    let mx = menu.pos.x.clamp(4.0, (screen_w - menu_w - 4.0).max(4.0));
    let my = menu
        .pos
        .y
        .clamp(22.0, (console_height - menu_h - 4.0).max(22.0));
    let menu_rect = UiRect::new(mx, my, menu_w, menu_h);
    menu.menu_rect = Some(menu_rect);
    menu.actions.clear();

    if mouse_is_press && menu_rect.inside(press_pos) {
        *button_pressed = true;
    }

    menu_rect.draw(ui.gfx, ColorRgba::new(0.10, 0.11, 0.14, 0.96), Corners::ALL, 4.0);

    let mut chosen = None;
    for (i, (action, label)) in entries.into_iter().enumerate() {
        let rect = UiRect::new(
            menu_rect.x + 2.0,
            menu_rect.y + pad + i as f32 * row_h,
            menu_w - 4.0,
            row_h,
        );
        menu.actions.push((action, rect));
        let hovered = rect.inside(mouse_pos);
        if hovered {
            rect.draw(
                ui.gfx,
                ColorRgba::new(0.24, 0.50, 0.85, 0.65),
                Corners::ALL,
                2.0,
            );
        }
        ui.text.set_text_color(ColorRgba::new(0.95, 0.96, 0.98, 1.0));
        ui.label(&rect.v_split_left(8.0).1, &label, item_fs, TEXTALIGN_ML);
        if button_released && rect.inside(press_pos) && hovered {
            chosen = Some(action);
        }
    }
    ui.text.set_text_color(DEFAULT_TEXT_COLOR);
    chosen
}

/// `CCompletionOptionRenderInfo` with `PossibleCommandsRenderCallback`.
struct CompletionRenderInfo {
    cursor: TextCursor,
    current_cmd: String,
    wanted_completion: i32,
    offset: f32,
    width: f32,
    total_width: f32,
}

impl CompletionRenderInfo {
    fn render(
        &mut self,
        gfx: &mut Graphics,
        text: &mut TextRender,
        index: i32,
        s: &str,
        offset_change: &mut f32,
    ) {
        let text_color = if index == self.wanted_completion {
            let text_width = text.text_width(gfx, self.cursor.font_size, s, None, -1.0, 0);
            let rect = UiRect::new(
                self.cursor.x - 2.0,
                self.cursor.y - 2.0,
                text_width + 4.0,
                self.cursor.font_size + 4.0,
            );
            rect.draw(gfx, ColorRgba::new(0.0, 0.0, 0.0, 0.85), Corners::ALL, 2.0);

            // scroll when out of sight
            let move_left = rect.x - *offset_change < 0.0;
            let move_right = rect.x + rect.w - *offset_change > self.width;
            if move_left && !move_right {
                *offset_change -= -rect.x + self.width / 4.0;
            } else if !move_left && move_right {
                *offset_change += rect.x + rect.w - self.width + self.width / 4.0;
            }
            ColorRgba::new(1.0, 1.0, 1.0, 1.0)
        } else {
            ColorRgba::new(0.75, 0.75, 0.75, 1.0)
        };

        match cstr::find_nocase(s.as_bytes(), self.current_cmd.as_bytes()) {
            Some(match_start) => {
                let cmd_len = self.current_cmd.len();
                text.set_text_color(text_color);
                text.text_ex(gfx, &mut self.cursor, s, Some(match_start));
                text.set_text_color(ColorRgba::new(1.0, 0.75, 0.0, 1.0));
                text.text_ex(gfx, &mut self.cursor, &s[match_start..], Some(cmd_len));
                text.set_text_color(text_color);
                let rest = (match_start + cmd_len).min(s.len());
                text.text_ex(gfx, &mut self.cursor, &s[rest..], None);
            }
            None => {
                text.set_text_color(text_color);
                text.text_ex(gfx, &mut self.cursor, s, None);
            }
        }

        self.cursor.x += 7.0;
        self.total_width = self.cursor.x + self.offset;
    }
}

impl Component for GameConsole {
    crate::component_any!();

    fn on_state_change(&mut self, _ctx: &mut Ctx<'_>, new: ClientState, old: ClientState) {
        if old as i32 <= ClientState::Online as i32 && new == ClientState::Offline {
            let r = &mut self.inst[1];
            r.user_got = false;
            r.user.clear();
            r.input.clear();
            r.username_req = false;
        }
    }

    fn on_console_init(&mut self, ctx: &mut Ctx<'_>) {
        fn reg(ctx: &mut Ctx<'_>, name: &str, help: &str, f: fn(&mut GameConsole, &mut Ctx<'_>)) {
            ctx.register(name, "", CFGFLAG_CLIENT, help, move |_c, _r| {
                Some(Box::new(move |ctx: &mut Ctx<'_>| {
                    GameConsole::with_self(ctx, f)
                }))
            });
        }
        reg(
            ctx,
            "toggle_local_console",
            "Toggle local console",
            |gc, ctx| gc.toggle(ctx, CONSOLETYPE_LOCAL),
        );
        reg(
            ctx,
            "toggle_remote_console",
            "Toggle remote console",
            |gc, ctx| gc.toggle(ctx, CONSOLETYPE_REMOTE),
        );
        reg(
            ctx,
            "clear_local_console",
            "Clear local console",
            |gc, _| gc.inst[0].clear_backlog(),
        );
        reg(
            ctx,
            "clear_remote_console",
            "Clear remote console",
            |gc, _| gc.inst[1].clear_backlog(),
        );
        reg(
            ctx,
            "dump_local_console",
            "Write local console contents to a text file",
            |gc, ctx| gc.inst[0].dump(ctx),
        );
        reg(
            ctx,
            "dump_remote_console",
            "Write remote console contents to a text file",
            |gc, ctx| gc.inst[1].dump(ctx),
        );

        reg(
            ctx,
            "console_page_up",
            "Previous page in console",
            |gc, ctx| {
                let con = gc.current_console();
                Self::with_measure(ctx, |m| {
                    con.backlog_cur_line += con.get_lines_to_scroll(m, -1, con.lines_rendered);
                });
                con.has_selection = false;
            },
        );
        reg(
            ctx,
            "console_page_down",
            "Next page in console",
            |gc, ctx| {
                let con = gc.current_console();
                Self::with_measure(ctx, |m| {
                    con.backlog_cur_line -= con.get_lines_to_scroll(m, 1, con.lines_rendered);
                });
                con.has_selection = false;
                if con.backlog_cur_line < 0 {
                    con.backlog_cur_line = 0;
                }
            },
        );
        reg(
            ctx,
            "console_page_top",
            "Last page in console",
            |gc, ctx| {
                let con = gc.current_console();
                Self::with_measure(ctx, |m| {
                    con.backlog_cur_line += con.get_lines_to_scroll(m, -1, -1);
                });
                con.has_selection = false;
            },
        );
        reg(
            ctx,
            "console_page_bottom",
            "First page in console",
            |gc, _| {
                let con = gc.current_console();
                con.backlog_cur_line = 0;
                con.has_selection = false;
            },
        );

        let filter = self.log_filter.clone();
        ctx.chain("console_output_level", move |_c, r| {
            if r.num_arguments() == 0 {
                return None;
            }
            let filter = filter.clone();
            Some(Box::new(move |ctx: &mut Ctx<'_>| {
                filter.store(
                    renet_console::to_log_level_filter(ctx.config().console_output_level),
                    Ordering::Relaxed,
                );
            }))
        });
    }

    fn on_init(&mut self, ctx: &mut Ctx<'_>) {
        self.timestamps_enabled.store(
            i32::from(ctx.gs.extented.console_timestamps != 0),
            Ordering::Relaxed,
        );
        if ctx.gs.extented.console_save_history != 0 {
            for entry in load_console_history(&ctx.client.storage) {
                self.inst[0].history.add(&entry);
            }
        }
        // Engine()->SetAdditionalLogger(m_pConsoleLogger)
        let pending = self.inst[0].pending.clone();
        let filter = self.log_filter.clone();
        let timestamps_enabled = self.timestamps_enabled.clone();
        logger::set_hook(Some(Box::new(move |msg: &logger::HookMessage<'_>| {
            if msg.level as i32 > filter.load(Ordering::Relaxed) {
                return;
            }
            let color = match msg.color {
                Some([r, g, b]) => {
                    ColorRgba::new(r as f32 / 255.0, g as f32 / 255.0, b as f32 / 255.0, 1.0)
                }
                None => ColorRgba::new(1.0, 1.0, 1.0, 1.0), // CONSOLE_DEFAULT_COLOR
            };
            push_pending(
                &pending,
                msg.line,
                color,
                timestamps_enabled.load(Ordering::Relaxed) != 0,
            );
        })));
    }

    fn on_shutdown(&mut self, ctx: &mut Ctx<'_>) {
        if ctx.gs.extented.console_save_history != 0 {
            save_console_history(&ctx.client.storage, &self.inst[0].history.entries());
        }
        // CConsoleLogger::OnConsoleDeletion
        logger::set_hook(None);
    }

    fn on_window_resize(&mut self, ctx: &mut Ctx<'_>) {
        Self::with_measure(ctx, |m| {
            if let Some(m) = m.as_mut() {
                for i in 0..2 {
                    self.inst[i].update_backlog_text_attributes(m);
                    self.inst[i].has_selection = false;
                }
            }
        });
    }

    fn on_reset(&mut self, _ctx: &mut Ctx<'_>) {
        self.inst[1].reset();
    }

    fn on_render(&mut self, ctx: &mut Ctx<'_>) {
        let now = ctx.client.global_time();
        let progress = (now - self.st.state_change_start)
            / (self.st.state_change_end - self.st.state_change_start);
        // dbg_assert(Progress >= 0.0f): 0/0 on the very first frames (the
        // clock still at 0) is NaN, which upstream never sees
        debug_assert!(
            progress.is_nan() || progress >= 0.0,
            "Invalid Progress: {progress}"
        );
        if progress >= 1.0 {
            if self.st.console_state == CONSOLE_CLOSING {
                self.st.console_state = CONSOLE_CLOSED;
                self.current_console().backlog_last_active_line = -1;
            } else if self.st.console_state == CONSOLE_OPENING {
                self.st.console_state = CONSOLE_OPEN;
                let mut ui_input = EngineUiInput(&mut *ctx.client.input);
                let t = self.st.console_type;
                self.console_for_type(t)
                    .input
                    .activate(&mut ui_input, InputPriority::Console);
            }
        }

        if self.st.console_state == CONSOLE_OPEN && ctx.config().cl_editor != 0 {
            self.toggle(ctx, CONSOLETYPE_LOCAL);
        }

        if self.st.console_state == CONSOLE_CLOSED {
            return;
        }

        if self.st.console_state == CONSOLE_OPEN {
            ctx.client.input.mouse_mode_absolute();
        }

        let (mx, my) = ctx.client.input.native_mouse_pos();
        let layout_code = ctx.client.input.keyboard_layout_code();
        let reverse_map = ctx.client.input.keyboard_layout_reverse_map().to_vec();
        let fi = {
            let gfx = ctx.media.graphics.borrow();
            FrameInput {
                native_mouse_pos: GVec2::new(mx, my),
                native_mouse_pressed: ctx.client.input.native_mouse_pressed(1),
                window_size: GVec2::new(gfx.window_width() as f32, gfx.window_height() as f32),
                layout_code,
                reverse_map,
            }
        };
        crate::ui_glue::with_ui(ctx, |ui, ctx| self.render(ui, ctx, &fi));
        if std::mem::take(&mut self.pending_release) {
            Self::after_close(ctx);
        }
    }

    fn on_input(&mut self, ctx: &mut Ctx<'_>, event: &InputEvent) -> bool {
        // accept input when opening, but not at first frame to discard the input that caused the console to open
        if self.st.console_state != CONSOLE_OPEN
            && (self.st.console_state != CONSOLE_OPENING
                || self.st.state_change_start == ctx.client.global_time())
        {
            return false;
        }
        if (KEY_F1..=KEY_F12).contains(&event.key) || (KEY_F13..=KEY_F24).contains(&event.key) {
            return false;
        }

        if event.key == KEY_ESCAPE
            && event.flags & FLAG_PRESS != 0
            && !self.current_console().searching
            && !self.current_console().context_menu.open
        {
            let t = self.st.console_type;
            self.toggle(ctx, t);
        } else {
            let state = self.st.console_state;
            let ci = if self.st.console_type == CONSOLETYPE_REMOTE {
                1
            } else {
                0
            };
            let font_size = (ctx.gs.extented.console_font_size as f32).clamp(7.0, 16.0);
            let handled = {
                let con = &mut self.inst[ci];
                // the line input reads the engine input, so the measurements
                // borrow only the graphics and the text renderer
                match ctx.media.text.clone() {
                    Some(text_rc) => {
                        let gfx_rc = ctx.media.graphics.clone();
                        let mut gfx = gfx_rc.borrow_mut();
                        let mut text = text_rc.borrow_mut();
                        let mut m = Some(Measure {
                            gfx: &mut gfx,
                            text: &mut text,
                            font_size,
                        });
                        con.on_input(ctx, &mut m, event, state)
                    }
                    None => con.on_input(ctx, &mut None, event, state),
                }
            };
            if !handled
                && ctx.client.input.modifier_is_pressed()
                && event.flags & FLAG_PRESS != 0
                && event.key == KEY_C
            {
                self.wants_selection_copy = true;
            }
        }

        true
    }
}

impl GameConsoleApi for GameConsole {
    fn toggle_console(&mut self, ctx: &mut Ctx<'_>, ty: i32) {
        self.toggle(ctx, ty);
    }

    fn close_console(&mut self, ctx: &mut Ctx<'_>) {
        if self.st.console_state == CONSOLE_OPEN || self.st.console_state == CONSOLE_OPENING {
            let ty = self.st.console_type;
            self.toggle(ctx, ty);
        }
    }

    fn force_update_remote_completion_suggestions(&mut self, ctx: &mut Ctx<'_>) {
        self.inst[1].completion.completion_dirty = true;
        self.inst[1].update_completion_suggestions(ctx);
    }

    fn require_username(&mut self, _ctx: &mut Ctx<'_>, username_req: bool) {
        let r = &mut self.inst[1];
        r.username_req = username_req;
        if username_req {
            r.user.clear();
            r.user_got = false;
        }
    }

    fn print_remote_line(&mut self, _ctx: &mut Ctx<'_>, line: &str) {
        self.print_line(CONSOLETYPE_REMOTE, line);
    }

    fn is_active(&self) -> bool {
        self.st.console_state != CONSOLE_CLOSED
    }
}
