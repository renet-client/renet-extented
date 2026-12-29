//! Core model, section classification, option parsing, filtering, and disk diff
//! logic for the `re_config_ui_editor` overlay.

use std::collections::{HashMap, HashSet};

use renet_console::color::ColorHSLA;
use renet_console::config::{Config, VarDef, VarKind, VARIABLES};
use renet_console::flags::{
    CFGFLAG_CLIENT, CFGFLAG_ECON, CFGFLAG_GAME, CFGFLAG_INSENSITIVE, CFGFLAG_NONTEEHISTORIC,
    CFGFLAG_SAVE, CFGFLAG_SERVER,
};

use crate::commands::{CommandValueKind, EXTENTED_COMMANDS, ExtCommandSpec};
use crate::config::ExtentedConfig;

/// Active data source inside the Config UI Editor.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum ConfigEditorSource {
    #[default]
    Ddnet,
    Extented,
    Binds,
    Extra,
}

/// Logical sections for DDNet `VARIABLES`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum DdnetSection {
    PlayerTee,
    Dummy,
    Camera,
    PredictionNet,
    HudChat,
    GraphicsUi,
    Sound,
    InputControls,
    Browser,
    DemoGhost,
    Editor,
    ServerRcon,
    SystemDebug,
}

impl DdnetSection {
    pub const ALL: [Self; 13] = [
        Self::PlayerTee,
        Self::Dummy,
        Self::Camera,
        Self::PredictionNet,
        Self::HudChat,
        Self::GraphicsUi,
        Self::Sound,
        Self::InputControls,
        Self::Browser,
        Self::DemoGhost,
        Self::Editor,
        Self::ServerRcon,
        Self::SystemDebug,
    ];

    pub const fn label(self) -> &'static str {
        match self {
            Self::PlayerTee => "Player & Tee",
            Self::Dummy => "Dummy",
            Self::Camera => "Camera & View",
            Self::PredictionNet => "Prediction & Net",
            Self::HudChat => "HUD & Chat",
            Self::GraphicsUi => "Graphics & UI",
            Self::Sound => "Sound",
            Self::InputControls => "Input & Controls",
            Self::Browser => "Server Browser",
            Self::DemoGhost => "Demo & Ghost",
            Self::Editor => "Map Editor",
            Self::ServerRcon => "Server & RCON",
            Self::SystemDebug => "Console & Debug",
        }
    }

    pub const fn bit(self) -> u16 {
        1u16 << (self as u16)
    }

    pub const ALL_MASK: u16 = (1u16 << 13) - 1;
}

/// Logical sections for `Extented` (`re_*`) settings.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum ExtentedSection {
    Visuals,
    Qol,
    BindWheel,
    NetworkInput,
    TabsUi,
}

impl ExtentedSection {
    pub const ALL: [Self; 5] = [
        Self::Visuals,
        Self::Qol,
        Self::BindWheel,
        Self::NetworkInput,
        Self::TabsUi,
    ];

    pub const fn label(self) -> &'static str {
        match self {
            Self::Visuals => "Visuals",
            Self::Qol => "QoL",
            Self::BindWheel => "Bind wheel",
            Self::NetworkInput => "Network & Input",
            Self::TabsUi => "Tabs & UI",
        }
    }

    pub const fn bit(self) -> u8 {
        1u8 << (self as u8)
    }

    pub const ALL_MASK: u8 = (1u8 << 5) - 1;
}

/// Value-type filter in the Config Editor.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum TypeFilter {
    #[default]
    All,
    Bool,
    Int,
    Choice,
    Color,
    String,
}

impl TypeFilter {
    pub const ALL_LIST: [Self; 6] = [
        Self::All,
        Self::Bool,
        Self::Int,
        Self::Choice,
        Self::Color,
        Self::String,
    ];

    pub const fn label(self) -> &'static str {
        match self {
            Self::All => "All types",
            Self::Bool => "Bool (0/1)",
            Self::Int => "Integer",
            Self::Choice => "Choices",
            Self::Color => "Color",
            Self::String => "String",
        }
    }
}

/// Modification-state filter in the Config Editor.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum StateFilter {
    #[default]
    All,
    Modified,
    DefaultOnly,
    Unsaved,
    ReadOnly,
}

impl StateFilter {
    pub const ALL_LIST: [Self; 5] = [
        Self::All,
        Self::Modified,
        Self::DefaultOnly,
        Self::Unsaved,
        Self::ReadOnly,
    ];

    pub const fn label(self) -> &'static str {
        match self {
            Self::All => "All states",
            Self::Modified => "Modified",
            Self::DefaultOnly => "Default only",
            Self::Unsaved => "Unsaved on disk",
            Self::ReadOnly => "Read-only",
        }
    }
}

/// Flag / scope filter for DDNet config variables.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum FlagFilter {
    #[default]
    All,
    ClientOnly,
    SaveableOnly,
    GameSynced,
    HideServer,
}

impl FlagFilter {
    pub const ALL_LIST: [Self; 5] = [
        Self::All,
        Self::ClientOnly,
        Self::SaveableOnly,
        Self::GameSynced,
        Self::HideServer,
    ];

    pub const fn label(self) -> &'static str {
        match self {
            Self::All => "All scopes",
            Self::ClientOnly => "Client",
            Self::SaveableOnly => "Saved to cfg",
            Self::GameSynced => "Game-synced",
            Self::HideServer => "Hide server (sv_*)",
        }
    }
}

/// Sort order for variable rows.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum SortMode {
    #[default]
    DefaultOrder,
    NameAsc,
    NameDesc,
    ModifiedFirst,
    Section,
    Type,
}

impl SortMode {
    pub const ALL_LIST: [Self; 6] = [
        Self::DefaultOrder,
        Self::NameAsc,
        Self::NameDesc,
        Self::ModifiedFirst,
        Self::Section,
        Self::Type,
    ];

    pub const fn label(self) -> &'static str {
        match self {
            Self::DefaultOrder => "Default order",
            Self::NameAsc => "Name A-Z",
            Self::NameDesc => "Name Z-A",
            Self::ModifiedFirst => "Modified first",
            Self::Section => "By section",
            Self::Type => "By type",
        }
    }
}

/// Parsed discrete choice for an integer variable.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ValueChoice {
    pub value: i32,
    pub label: String,
}

/// Normalized value representation for editing & inspection.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum EditorVarValue {
    Int(i32),
    Color(u32),
    Str(String),
}

impl EditorVarValue {
    pub fn display_text(&self, sensitive: bool, reveal: bool, alpha: bool, darkest: f32) -> String {
        if sensitive && !reveal {
            return "********".to_owned();
        }
        match self {
            Self::Int(v) => v.to_string(),
            Self::Color(packed) => format_color_hex(*packed, alpha, darkest),
            Self::Str(s) => s.clone(),
        }
    }
}

/// Normalized value domain metadata for any DDNet or Extented variable.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum EditorVarDomain {
    Bool,
    Int {
        min: i32,
        max: i32,
        unit: &'static str,
        choices: Vec<ValueChoice>,
    },
    Choice {
        choices: Vec<ValueChoice>,
    },
    Color {
        alpha: bool,
        darkest_bits: u32,
    },
    Str {
        max_bytes: usize,
    },
}

impl EditorVarDomain {
    pub fn type_tag(&self) -> &'static str {
        match self {
            Self::Bool => "BOOL",
            Self::Int { .. } => "INT",
            Self::Choice { .. } => "ENUM",
            Self::Color { alpha, .. } => {
                if *alpha {
                    "RGBA"
                } else {
                    "COLOR"
                }
            }
            Self::Str { .. } => "STR",
        }
    }

    pub fn matches_type_filter(&self, filter: TypeFilter) -> bool {
        match filter {
            TypeFilter::All => true,
            TypeFilter::Bool => matches!(self, Self::Bool),
            TypeFilter::Int => matches!(self, Self::Int { .. }),
            TypeFilter::Choice => {
                matches!(self, Self::Choice { .. })
                    || matches!(self, Self::Int { choices, .. } if !choices.is_empty())
            }
            TypeFilter::Color => matches!(self, Self::Color { .. }),
            TypeFilter::String => matches!(self, Self::Str { .. }),
        }
    }

    pub fn darkest_lighting(&self) -> f32 {
        match self {
            Self::Color { darkest_bits, .. } => f32::from_bits(*darkest_bits),
            _ => 0.0,
        }
    }
}

/// Unified descriptor of one editable row in either DDNet or Extented config.
#[derive(Clone, Debug)]
pub struct EditorEntry {
    pub index: usize,
    pub name: &'static str,
    pub cpp_name: &'static str,
    pub section_label: &'static str,
    pub ddnet_section: Option<DdnetSection>,
    pub extented_section: Option<ExtentedSection>,
    pub description: &'static str,
    pub flags: i32,
    pub saveable: bool,
    pub read_only: bool,
    pub sensitive: bool,
    pub current: EditorVarValue,
    pub default: EditorVarValue,
    pub disk: Option<EditorVarValue>,
    pub domain: EditorVarDomain,
}

impl EditorEntry {
    pub fn is_modified(&self) -> bool {
        self.current != self.default
    }

    pub fn is_unsaved(&self) -> bool {
        let baseline = self.disk.as_ref().unwrap_or(&self.default);
        self.saveable && &self.current != baseline
    }

    pub fn flag_badges(&self) -> Vec<&'static str> {
        let mut out = Vec::new();
        if self.flags & CFGFLAG_SAVE != 0 {
            out.push("SAVE");
        }
        if self.flags & CFGFLAG_CLIENT != 0 {
            out.push("CLIENT");
        }
        if self.flags & CFGFLAG_SERVER != 0 {
            out.push("SERVER");
        }
        if self.flags & CFGFLAG_GAME != 0 {
            out.push("GAME");
        }
        if self.flags & CFGFLAG_ECON != 0 {
            out.push("ECON");
        }
        if self.flags & CFGFLAG_NONTEEHISTORIC != 0 {
            out.push("NON-TH");
        }
        if self.flags & CFGFLAG_INSENSITIVE != 0 {
            out.push("SENSITIVE");
        }
        if self.read_only {
            out.push("READ-ONLY");
        }
        out
    }

    pub fn command_snippet(&self, reveal_sensitive: bool) -> String {
        let val = match &self.current {
            EditorVarValue::Int(v) => v.to_string(),
            EditorVarValue::Color(c) => {
                if let EditorVarDomain::Color { alpha, .. } = self.domain {
                    format_color_hex(*c, alpha, self.domain.darkest_lighting())
                } else {
                    c.to_string()
                }
            }
            EditorVarValue::Str(s) => {
                let shown = if self.sensitive && !reveal_sensitive {
                    "***"
                } else {
                    s.as_str()
                };
                let escaped = shown.replace('\\', "\\\\").replace('"', "\\\"");
                format!("\"{escaped}\"")
            }
        };
        format!("{} {val}", self.name)
    }
}

/// Snapshot of a config file on disk.
#[derive(Clone, Debug, Default)]
pub struct DiskFileSnapshot {
    pub full_path: String,
    pub exists: bool,
    pub size_bytes: usize,
    pub line_count: usize,
    pub values: HashMap<String, String>,
    pub raw_lines: Vec<String>,
}

impl DiskFileSnapshot {
    pub fn from_raw(full_path: String, content: Option<&[u8]>) -> Self {
        let Some(bytes) = content else {
            return Self {
                full_path,
                exists: false,
                ..Self::default()
            };
        };
        let text = String::from_utf8_lossy(bytes);
        let mut raw_lines = Vec::new();
        let mut values = HashMap::new();
        for line in text.lines() {
            let trimmed = line.trim();
            raw_lines.push(line.to_owned());
            if trimmed.is_empty() || trimmed.starts_with('#') {
                continue;
            }
            if let Some((key, val)) = parse_cfg_assignment(trimmed) {
                values.insert(key, val);
            }
        }
        Self {
            full_path,
            exists: true,
            size_bytes: bytes.len(),
            line_count: raw_lines.len(),
            values,
            raw_lines,
        }
    }
}

/// Single bind row displayed inside the Binds tab.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BindEntry {
    pub key: i32,
    pub modifier_mask: i32,
    pub key_combo: String,
    pub command: String,
}

/// One undoable change recorded in the editor session.
#[derive(Clone, Debug)]
pub struct UndoRecord {
    pub source: ConfigEditorSource,
    pub name: String,
    pub prev_value: EditorVarValue,
}

/// Complete filter & query state for the editor.
#[derive(Clone, Debug)]
pub struct ConfigFilterState {
    pub search: String,
    pub type_filter: TypeFilter,
    pub state_filter: StateFilter,
    pub flag_filter: FlagFilter,
    pub sort_mode: SortMode,
    pub ddnet_sections_mask: u16,
    pub extented_sections_mask: u8,
    pub reveal_sensitive: bool,
}

impl Default for ConfigFilterState {
    fn default() -> Self {
        Self {
            search: String::new(),
            type_filter: TypeFilter::All,
            state_filter: StateFilter::All,
            flag_filter: FlagFilter::All,
            sort_mode: SortMode::DefaultOrder,
            ddnet_sections_mask: DdnetSection::ALL_MASK,
            extented_sections_mask: ExtentedSection::ALL_MASK,
            reveal_sensitive: false,
        }
    }
}

impl ConfigFilterState {
    pub fn reset_filters(&mut self) {
        self.search.clear();
        self.type_filter = TypeFilter::All;
        self.state_filter = StateFilter::All;
        self.flag_filter = FlagFilter::All;
        self.sort_mode = SortMode::DefaultOrder;
        self.ddnet_sections_mask = DdnetSection::ALL_MASK;
        self.extented_sections_mask = ExtentedSection::ALL_MASK;
    }

    pub fn active_filter_count(&self) -> usize {
        let mut n = 0;
        if !self.search.trim().is_empty() {
            n += 1;
        }
        if self.type_filter != TypeFilter::All {
            n += 1;
        }
        if self.state_filter != StateFilter::All {
            n += 1;
        }
        if self.flag_filter != FlagFilter::All {
            n += 1;
        }
        if self.sort_mode != SortMode::DefaultOrder {
            n += 1;
        }
        if self.ddnet_sections_mask != DdnetSection::ALL_MASK {
            n += 1;
        }
        if self.extented_sections_mask != ExtentedSection::ALL_MASK {
            n += 1;
        }
        n
    }
}

/// Formats a packed DDNet HSLA color as `#RRGGBB` or `$RRGGBBAA`.
pub fn format_color_hex(packed: u32, alpha: bool, darkest: f32) -> String {
    let rgba = ColorHSLA::from_packed(packed, alpha)
        .unclamp_lighting(darkest)
        .to_rgba();
    if alpha {
        format!("#{:08X}", rgba.pack_alpha_last(true))
    } else {
        format!("#{:06X}", rgba.pack_alpha_last(false))
    }
}

/// Parses a `#RRGGBB`, `#RRGGBBAA`, `$RRGGBB`, or integer into a packed HSLA u32.
pub fn parse_color_input(raw: &str, alpha: bool, darkest: f32) -> Option<u32> {
    let s = raw.trim();
    if s.is_empty() {
        return None;
    }
    if let Some(hex) = s.strip_prefix('#').or_else(|| s.strip_prefix('$')) {
        let val = u32::from_str_radix(hex, 16).ok()?;
        let rgba = match hex.len() {
            6 => {
                let r = ((val >> 16) & 0xFF) as f32 / 255.0;
                let g = ((val >> 8) & 0xFF) as f32 / 255.0;
                let b = (val & 0xFF) as f32 / 255.0;
                renet_console::color::ColorRGBA::new(r, g, b, 1.0)
            }
            8 if alpha => {
                let r = ((val >> 24) & 0xFF) as f32 / 255.0;
                let g = ((val >> 16) & 0xFF) as f32 / 255.0;
                let b = ((val >> 8) & 0xFF) as f32 / 255.0;
                let a = (val & 0xFF) as f32 / 255.0;
                renet_console::color::ColorRGBA::new(r, g, b, a)
            }
            _ => return None,
        };
        let hsla = rgba.to_hsla();
        return Some(hsla.pack_lighting(darkest, alpha));
    }
    s.parse::<u32>().ok()
}

/// Parses a single `key value` or `key "escaped value"` line from a `.cfg` file.
pub fn parse_cfg_assignment(line: &str) -> Option<(String, String)> {
    let trimmed = line.trim();
    let split = trimmed.find(char::is_whitespace)?;
    let key = trimmed[..split].trim();
    if key.is_empty() || key.eq_ignore_ascii_case("bind") || key.eq_ignore_ascii_case("unbind") {
        return None;
    }
    let rest = trimmed[split..].trim();
    if let Some(inner) = rest.strip_prefix('"') {
        let mut out = String::new();
        let mut chars = inner.chars();
        while let Some(c) = chars.next() {
            if c == '\\' {
                if let Some(next) = chars.next() {
                    out.push(next);
                }
            } else if c == '"' {
                break;
            } else {
                out.push(c);
            }
        }
        return Some((key.to_owned(), out));
    }
    Some((key.to_owned(), rest.to_owned()))
}

/// Classifies a DDNet `VARIABLES` script name into a logical [`DdnetSection`].
pub fn classify_ddnet_section(name: &str) -> DdnetSection {
    if name.starts_with("ed_") {
        return DdnetSection::Editor;
    }
    if name.starts_with("br_") {
        return DdnetSection::Browser;
    }
    if name.starts_with("sv_") || name.starts_with("ec_") || name == "password" {
        return DdnetSection::ServerRcon;
    }
    if name.starts_with("snd_") || name == "cl_threadsoundloading" {
        return DdnetSection::Sound;
    }
    if name.starts_with("dummy") || name.starts_with("cl_dummy") || name == "cl_predict_dummy" {
        return DdnetSection::Dummy;
    }
    if name.starts_with("gh_")
        || name.starts_with("cl_race_")
        || name.starts_with("cl_demo_")
        || name.starts_with("cl_auto_")
        || matches!(
            name,
            "cl_replays" | "cl_replay_length" | "cl_video_recorder_fps"
        )
    {
        return DdnetSection::DemoGhost;
    }
    if name.starts_with("inp_")
        || name.starts_with("cl_back_button")
        || name.starts_with("cl_autoswitch")
        || matches!(name, "cl_touch_controls" | "cl_old_gun_position" | "cl_run_on_join")
    {
        return DdnetSection::InputControls;
    }
    if name.starts_with("cl_dyncam")
        || name.starts_with("cl_mouse_")
        || name.starts_with("cl_multiview")
        || name.starts_with("cl_spec_")
        || matches!(
            name,
            "cl_smooth_spectating_time"
                | "cl_spectator_mouseclicks"
                | "cl_camera_speed"
                | "cl_rotation_radius"
                | "cl_rotation_speed"
                | "cl_default_zoom"
        )
    {
        return DdnetSection::Camera;
    }
    if name.starts_with("conn_")
        || name.starts_with("cl_antiping")
        || name.starts_with("cl_predict")
        || name.starts_with("cl_map_download")
        || name.starts_with("cl_reconnect")
        || name.starts_with("cl_unpredicted_shadow")
        || name.starts_with("http_")
        || matches!(name, "cl_sub_tick_aiming" | "cl_timeout_seed")
    {
        return DdnetSection::PredictionNet;
    }
    if name.starts_with("player")
        || name.starts_with("cl_nameplates")
        || name.starts_with("cl_skin")
        || name.starts_with("cl_freezebars")
        || matches!(
            name,
            "cl_afk_emote"
                | "cl_show_ninja"
                | "cl_show_freeze_bars"
                | "cl_freeze_stars"
                | "cl_showemotes"
                | "cl_eye_wheel"
                | "cl_eye_duration"
                | "cl_default_eyes"
                | "cl_vanilla_skins_only"
                | "cl_download_skins"
                | "cl_download_community_skins"
                | "cl_fat_skins"
                | "cl_skins_loaded_max"
        )
    {
        return DdnetSection::PlayerTee;
    }
    if name.starts_with("cl_showhud")
        || name.starts_with("cl_chat")
        || name.starts_with("cl_message")
        || name.starts_with("cl_kill_message")
        || name.starts_with("cl_laser_")
        || name.starts_with("cl_hook_coll")
        || name.starts_with("cl_show_hook_coll")
        || name.starts_with("cl_text_entities")
        || name.starts_with("cl_scoreboard")
        || name.starts_with("cl_show_")
        || matches!(
            name,
            "cl_showfps"
                | "cl_showpred"
                | "cl_showrecord"
                | "cl_shownotifications"
                | "cl_showkillmessages"
                | "cl_airjumpindicator"
                | "cl_motd_time"
                | "cl_warning_teambalance"
                | "cl_authed_player_color"
                | "cl_same_clan_color"
                | "cl_enable_ping_color"
                | "cl_friends_ignore_clan"
                | "cl_show_direction"
                | "cl_direction_size"
                | "cl_show_others"
                | "cl_show_others_alpha"
        )
    {
        return DdnetSection::HudChat;
    }
    if name.starts_with("gfx_")
        || name.starts_with("ui_")
        || name.starts_with("cl_background")
        || name.starts_with("cl_refresh_rate")
        || name.starts_with("cl_confirm_")
        || matches!(
            name,
            "cl_overlay_entities"
                | "cl_showquads"
                | "cl_menu_map"
                | "cl_languagefile"
                | "cl_show_welcome"
                | "cl_skip_start_menu"
                | "cl_streamer_mode"
                | "cl_save_settings"
                | "cl_config_version"
                | "cl_assets_entities"
                | "cl_new_recorder"
        )
    {
        return DdnetSection::GraphicsUi;
    }
    if name.starts_with("console_")
        || name.starts_with("dbg_")
        || matches!(
            name,
            "debug"
                | "logfile"
                | "logappend"
                | "loglevel"
                | "stdout"
                | "events"
                | "steam"
                | "bindaddr"
                | "cl_input_fifo"
        )
    {
        return DdnetSection::SystemDebug;
    }
    if name.starts_with("cl_") {
        return DdnetSection::GraphicsUi;
    }
    DdnetSection::SystemDebug
}

/// Classifies an `Extented` (`re_*`) setting into an [`ExtentedSection`].
pub fn classify_extented_section(name: &str) -> ExtentedSection {
    if name.starts_with("re_ext_tab") {
        return ExtentedSection::TabsUi;
    }
    if name.starts_with("re_bindwheel") {
        return ExtentedSection::BindWheel;
    }
    if name.starts_with("re_fast_input")
        || name.starts_with("re_input_")
        || name.starts_with("re_always_repredict")
        || name.starts_with("re_snap_tap")
        || name.starts_with("re_micro_tap")
        || name.starts_with("re_auto_margin")
        || name.starts_with("re_fast_map_download")
        || name.starts_with("re_remove_pred")
        || name.starts_with("re_no_pred_")
        || name.starts_with("re_frozen_margin")
        || name.starts_with("re_improved_antiping")
        || name.starts_with("re_predict_")
        || name.starts_with("re_vanilla_hammer")
        || name.starts_with("re_gores_")
    {
        return ExtentedSection::NetworkInput;
    }
    if name.starts_with("re_hide_")
        || name.starts_with("re_scoreboard_")
        || name.starts_with("re_unpause_")
        || name.starts_with("re_close_")
        || name.starts_with("re_log_muted")
        || name.starts_with("re_freeze_kill")
        || name.starts_with("re_auto_refresh")
        || name.starts_with("re_block_")
        || name.starts_with("re_keep_vote")
        || name.starts_with("re_vote_")
        || name.starts_with("re_auto_vote")
        || name.starts_with("re_desktop_")
        || name.starts_with("re_auto_reply")
        || name.starts_with("re_chat_")
        || name.starts_with("re_notify_")
        || name.starts_with("re_info_panel")
        || name.starts_with("re_enhanced_chat")
        || name.starts_with("re_translate_")
        || name.starts_with("re_console_")
        || name == "re_resh"
        || name == "re_profile"
    {
        return ExtentedSection::Qol;
    }
    ExtentedSection::Visuals
}

/// Extracts discrete `value = label` / `value - label` hints from a DDNet description.
pub fn parse_desc_choices(desc: &str, min: i32, max: i32) -> Vec<ValueChoice> {
    let mut choices: Vec<ValueChoice> = Vec::new();
    let mut search_from = 0usize;
    while let Some(rel_open) = desc[search_from..].find('(') {
        let start = search_from + rel_open + 1;
        let Some(rel_close) = desc[start..].find(')') else {
            break;
        };
        let group = &desc[start..start + rel_close];
        parse_choice_group(group, min, max, &mut choices);
        search_from = start + rel_close + 1;
    }
    choices.sort_by_key(|c| c.value);
    choices.dedup_by_key(|c| c.value);
    if choices.len() < 2 {
        return Vec::new();
    }
    choices
}

fn parse_choice_group(group: &str, min: i32, max: i32, out: &mut Vec<ValueChoice>) {
    for raw_part in group.split([',', ';']) {
        let part = raw_part.trim();
        let Some((num, label)) = parse_single_choice_part(part) else {
            continue;
        };
        if min != max && (num < min || (max != 0 && num > max)) {
            continue;
        }
        if !label.is_empty() && !out.iter().any(|c| c.value == num) {
            out.push(ValueChoice {
                value: num,
                label: label.to_owned(),
            });
        }
    }
}

fn parse_single_choice_part(part: &str) -> Option<(i32, &str)> {
    let bytes = part.as_bytes();
    let mut end = 0usize;
    if bytes.first() == Some(&b'-') {
        end = 1;
    }
    while end < bytes.len() && bytes[end].is_ascii_digit() {
        end += 1;
    }
    if end == 0 || (end == 1 && bytes[0] == b'-') {
        return None;
    }
    let num = part[..end].parse::<i32>().ok()?;
    let rest = part[end..].trim();
    let label = rest
        .strip_prefix('=')
        .or_else(|| rest.strip_prefix('-'))
        .or_else(|| rest.strip_prefix(':'))
        .map(str::trim)?;
    if label.is_empty() {
        return None;
    }
    Some((num, label))
}

/// Builds the full DDNet entries list from live `Config`, `DiskFileSnapshot`, and read-only lookup.
pub fn build_ddnet_entries(
    config: &Config,
    disk: &DiskFileSnapshot,
    is_read_only: impl Fn(&str) -> bool,
) -> Vec<EditorEntry> {
    VARIABLES
        .iter()
        .enumerate()
        .map(|(index, var)| build_one_ddnet_entry(index, var, config, disk, is_read_only(var.script_name)))
        .collect()
}

fn build_one_ddnet_entry(
    index: usize,
    var: &'static VarDef,
    config: &Config,
    disk: &DiskFileSnapshot,
    read_only: bool,
) -> EditorEntry {
    let section = classify_ddnet_section(var.script_name);
    let saveable = var.flags & CFGFLAG_SAVE != 0;
    let sensitive = var.flags & CFGFLAG_INSENSITIVE != 0;
    let darkest = var.darkest_lighting();
    let alpha = var.alpha();
    let (current, default, domain) = match var.kind {
        VarKind::Int {
            default,
            min,
            max,
            get,
            ..
        } => {
            let cur = EditorVarValue::Int(get(config));
            let def = EditorVarValue::Int(default);
            let choices = parse_desc_choices(var.desc, min, max);
            let dom = if min == 0 && max == 1 && choices.is_empty() {
                EditorVarDomain::Bool
            } else {
                EditorVarDomain::Int {
                    min,
                    max,
                    unit: "",
                    choices,
                }
            };
            (cur, def, dom)
        }
        VarKind::Color { default, get, .. } => (
            EditorVarValue::Color(get(config)),
            EditorVarValue::Color(default),
            EditorVarDomain::Color {
                alpha,
                darkest_bits: darkest.to_bits(),
            },
        ),
        VarKind::Str {
            default, len, get, ..
        } => (
            EditorVarValue::Str(get(config).to_owned()),
            EditorVarValue::Str(default.to_owned()),
            EditorVarDomain::Str {
                max_bytes: len.saturating_sub(1),
            },
        ),
    };
    let disk_val = disk
        .values
        .get(var.script_name)
        .and_then(|raw| parse_disk_value(&domain, raw));

    EditorEntry {
        index,
        name: var.script_name,
        cpp_name: var.cpp_name,
        section_label: section.label(),
        ddnet_section: Some(section),
        extented_section: None,
        description: var.desc,
        flags: var.flags,
        saveable,
        read_only,
        sensitive,
        current,
        default,
        disk: disk_val,
        domain,
    }
}

/// Builds the full Extented (`re_*`) entries list from `ExtentedConfig` and disk snapshot.
pub fn build_extented_entries(
    cfg: &ExtentedConfig,
    disk: &DiskFileSnapshot,
) -> Vec<EditorEntry> {
    let defaults = ExtentedConfig::default();
    EXTENTED_COMMANDS
        .iter()
        .enumerate()
        .filter_map(|(index, spec)| build_one_extented_entry(index, spec, cfg, &defaults, disk))
        .collect()
}

fn build_one_extented_entry(
    index: usize,
    spec: &'static ExtCommandSpec,
    cfg: &ExtentedConfig,
    defaults: &ExtentedConfig,
    disk: &DiskFileSnapshot,
) -> Option<EditorEntry> {
    let cur_raw = cfg.get_value_string(spec.name)?;
    let def_raw = defaults.get_value_string(spec.name)?;
    let section = classify_extented_section(spec.name);
    let domain = match spec.kind {
        CommandValueKind::Bool => EditorVarDomain::Bool,
        CommandValueKind::Int { min, max, unit } => EditorVarDomain::Int {
            min,
            max,
            unit,
            choices: Vec::new(),
        },
        CommandValueKind::Choice { choices } => EditorVarDomain::Choice {
            choices: choices
                .iter()
                .enumerate()
                .map(|(i, label)| ValueChoice {
                    value: i as i32,
                    label: (*label).to_owned(),
                })
                .collect(),
        },
        CommandValueKind::Color => EditorVarDomain::Color {
            alpha: false,
            darkest_bits: 0.0f32.to_bits(),
        },
        CommandValueKind::Text => EditorVarDomain::Str { max_bytes: 512 },
    };
    let current = parse_disk_value(&domain, &cur_raw)?;
    let default = parse_disk_value(&domain, &def_raw)?;
    let disk_val = disk
        .values
        .get(spec.name)
        .and_then(|raw| parse_disk_value(&domain, raw));
    Some(EditorEntry {
        index,
        name: spec.name,
        cpp_name: spec.legacy_name,
        section_label: section.label(),
        ddnet_section: None,
        extented_section: Some(section),
        description: spec.help,
        flags: CFGFLAG_SAVE | CFGFLAG_CLIENT,
        saveable: true,
        read_only: false,
        sensitive: spec.name.contains("api_key"),
        current,
        default,
        disk: disk_val,
        domain,
    })
}

fn parse_disk_value(domain: &EditorVarDomain, raw: &str) -> Option<EditorVarValue> {
    match domain {
        EditorVarDomain::Bool
        | EditorVarDomain::Int { .. }
        | EditorVarDomain::Choice { .. } => raw.trim().parse::<i32>().ok().map(EditorVarValue::Int),
        EditorVarDomain::Color { alpha, .. } => {
            parse_color_input(raw, *alpha, domain.darkest_lighting()).map(EditorVarValue::Color)
        }
        EditorVarDomain::Str { .. } => Some(EditorVarValue::Str(raw.to_owned())),
    }
}

/// Filters and sorts entry indices according to [`ConfigFilterState`].
pub fn filter_and_sort_entries(entries: &[EditorEntry], filters: &ConfigFilterState) -> Vec<usize> {
    let tokens: Vec<String> = filters
        .search
        .split_whitespace()
        .map(|t| t.to_ascii_lowercase())
        .collect();

    let mut out: Vec<usize> = entries
        .iter()
        .enumerate()
        .filter(|(_, e)| entry_matches_filters(e, filters, &tokens))
        .map(|(idx, _)| idx)
        .collect();

    match filters.sort_mode {
        SortMode::DefaultOrder => {}
        SortMode::NameAsc => out.sort_by(|&a, &b| entries[a].name.cmp(entries[b].name)),
        SortMode::NameDesc => out.sort_by(|&a, &b| entries[b].name.cmp(entries[a].name)),
        SortMode::ModifiedFirst => out.sort_by(|&a, &b| {
            entries[b]
                .is_modified()
                .cmp(&entries[a].is_modified())
                .then_with(|| entries[b].is_unsaved().cmp(&entries[a].is_unsaved()))
                .then_with(|| entries[a].name.cmp(entries[b].name))
        }),
        SortMode::Section => out.sort_by(|&a, &b| {
            entries[a]
                .section_label
                .cmp(entries[b].section_label)
                .then_with(|| entries[a].name.cmp(entries[b].name))
        }),
        SortMode::Type => out.sort_by(|&a, &b| {
            entries[a]
                .domain
                .type_tag()
                .cmp(entries[b].domain.type_tag())
                .then_with(|| entries[a].name.cmp(entries[b].name))
        }),
    }
    out
}

fn entry_matches_filters(
    entry: &EditorEntry,
    filters: &ConfigFilterState,
    tokens: &[String],
) -> bool {
    if let Some(sec) = entry.ddnet_section
        && (filters.ddnet_sections_mask & sec.bit()) == 0
    {
        return false;
    }
    if let Some(sec) = entry.extented_section
        && (filters.extented_sections_mask & sec.bit()) == 0
    {
        return false;
    }
    if !entry.domain.matches_type_filter(filters.type_filter) {
        return false;
    }
    match filters.state_filter {
        StateFilter::All => {}
        StateFilter::Modified => {
            if !entry.is_modified() {
                return false;
            }
        }
        StateFilter::DefaultOnly => {
            if entry.is_modified() {
                return false;
            }
        }
        StateFilter::Unsaved => {
            if !entry.is_unsaved() {
                return false;
            }
        }
        StateFilter::ReadOnly => {
            if !entry.read_only {
                return false;
            }
        }
    }
    match filters.flag_filter {
        FlagFilter::All => {}
        FlagFilter::ClientOnly => {
            if entry.flags & CFGFLAG_CLIENT == 0 {
                return false;
            }
        }
        FlagFilter::SaveableOnly => {
            if !entry.saveable {
                return false;
            }
        }
        FlagFilter::GameSynced => {
            if entry.flags & CFGFLAG_GAME == 0 {
                return false;
            }
        }
        FlagFilter::HideServer => {
            if entry.flags & CFGFLAG_SERVER != 0 && entry.flags & CFGFLAG_CLIENT == 0 {
                return false;
            }
        }
    }
    if tokens.is_empty() {
        return true;
    }
    tokens.iter().all(|tok| entry_matches_token(entry, tok, filters.reveal_sensitive))
}

fn entry_matches_token(entry: &EditorEntry, tok: &str, reveal_sensitive: bool) -> bool {
    if entry.name.to_ascii_lowercase().contains(tok)
        || entry.cpp_name.to_ascii_lowercase().contains(tok)
        || entry.description.to_ascii_lowercase().contains(tok)
        || entry.section_label.to_ascii_lowercase().contains(tok)
        || entry.domain.type_tag().to_ascii_lowercase().contains(tok)
    {
        return true;
    }
    if !(entry.sensitive && !reveal_sensitive) {
        let cur_text = match &entry.current {
            EditorVarValue::Int(v) => v.to_string(),
            EditorVarValue::Color(c) => {
                if let EditorVarDomain::Color { alpha, .. } = entry.domain {
                    format_color_hex(*c, alpha, entry.domain.darkest_lighting())
                } else {
                    c.to_string()
                }
            }
            EditorVarValue::Str(s) => s.to_ascii_lowercase(),
        };
        if cur_text.to_ascii_lowercase().contains(tok) {
            return true;
        }
    }
    match &entry.domain {
        EditorVarDomain::Int { choices, .. } | EditorVarDomain::Choice { choices } => choices
            .iter()
            .any(|c| c.label.to_ascii_lowercase().contains(tok)),
        _ => false,
    }
}

/// Counts `(total, modified, unsaved)` across entries grouped by DDNet section.
pub fn ddnet_section_counts(entries: &[EditorEntry]) -> HashMap<DdnetSection, (usize, usize, usize)> {
    let mut map: HashMap<DdnetSection, (usize, usize, usize)> = HashMap::new();
    for entry in entries {
        if let Some(sec) = entry.ddnet_section {
            let slot = map.entry(sec).or_insert((0, 0, 0));
            slot.0 += 1;
            if entry.is_modified() {
                slot.1 += 1;
            }
            if entry.is_unsaved() {
                slot.2 += 1;
            }
        }
    }
    map
}

/// Counts `(total, modified, unsaved)` across entries grouped by Extented section.
pub fn extented_section_counts(
    entries: &[EditorEntry],
) -> HashMap<ExtentedSection, (usize, usize, usize)> {
    let mut map: HashMap<ExtentedSection, (usize, usize, usize)> = HashMap::new();
    for entry in entries {
        if let Some(sec) = entry.extented_section {
            let slot = map.entry(sec).or_insert((0, 0, 0));
            slot.0 += 1;
            if entry.is_modified() {
                slot.1 += 1;
            }
            if entry.is_unsaved() {
                slot.2 += 1;
            }
        }
    }
    map
}

/// Filters binds by multi-token query across key combo and bound command.
pub fn filter_binds(binds: &[BindEntry], search: &str) -> Vec<usize> {
    let tokens: Vec<String> = search
        .split_whitespace()
        .map(|t| t.to_ascii_lowercase())
        .collect();
    binds
        .iter()
        .enumerate()
        .filter(|(_, b)| {
            tokens.iter().all(|tok| {
                b.key_combo.to_ascii_lowercase().contains(tok)
                    || b.command.to_ascii_lowercase().contains(tok)
            })
        })
        .map(|(i, _)| i)
        .collect()
}

/// Formats human-readable byte size (`1.4 KB`, `512 B`).
pub fn format_byte_size(bytes: usize) -> String {
    if bytes < 1024 {
        format!("{bytes} B")
    } else if bytes < 1024 * 1024 {
        format!("{:.1} KB", bytes as f64 / 1024.0)
    } else {
        format!("{:.2} MB", bytes as f64 / (1024.0 * 1024.0))
    }
}

/// Builds a compact domain summary string (range, choices, or max length).
pub fn format_domain_summary(domain: &EditorVarDomain) -> String {
    match domain {
        EditorVarDomain::Bool => "0 / 1".to_owned(),
        EditorVarDomain::Int { min, max, unit, .. } => {
            let range = if *min == 0 && *max == 0 {
                "any int".to_owned()
            } else if *max == 0 {
                format!(">= {min}")
            } else {
                format!("{min}..{max}")
            };
            if unit.is_empty() {
                range
            } else {
                format!("{range} {unit}")
            }
        }
        EditorVarDomain::Choice { choices } => format!("0..{}", choices.len().saturating_sub(1)),
        EditorVarDomain::Color { alpha, .. } => {
            if *alpha {
                "#RRGGBBAA".to_owned()
            } else {
                "#RRGGBB".to_owned()
            }
        }
        EditorVarDomain::Str { max_bytes } => format!("max {max_bytes}"),
    }
}

/// Parses a `re_config_ui_editor` command argument (`""` toggle, `1`/`open`, `0`/`close`, or search filter).
pub fn parse_editor_command_arg(arg: Option<&str>) -> ConfigEditorCommandAction {
    let Some(raw) = arg.map(str::trim).filter(|s| !s.is_empty()) else {
        return ConfigEditorCommandAction::Toggle;
    };
    match raw.to_ascii_lowercase().as_str() {
        "1" | "open" | "on" | "show" => ConfigEditorCommandAction::Open,
        "0" | "close" | "off" | "hide" => ConfigEditorCommandAction::Close,
        "toggle" => ConfigEditorCommandAction::Toggle,
        "ddnet" => ConfigEditorCommandAction::OpenSource(ConfigEditorSource::Ddnet),
        "extented" | "ext" => ConfigEditorCommandAction::OpenSource(ConfigEditorSource::Extented),
        "binds" => ConfigEditorCommandAction::OpenSource(ConfigEditorSource::Binds),
        "extra" | "raw" => ConfigEditorCommandAction::OpenSource(ConfigEditorSource::Extra),
        _ => ConfigEditorCommandAction::OpenWithSearch(raw.to_owned()),
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ConfigEditorCommandAction {
    Toggle,
    Open,
    Close,
    OpenSource(ConfigEditorSource),
    OpenWithSearch(String),
}

/// Helper to keep unused `HashSet` import cleanly avoided if not needed; validates section uniqueness.
#[allow(dead_code)]
fn ensure_unique_ddnet_sections() -> bool {
    let set: HashSet<DdnetSection> = DdnetSection::ALL.iter().copied().collect();
    set.len() == DdnetSection::ALL.len()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_ddnet_variables_map_to_nonempty_sections() {
        let cfg = Config::default();
        let disk = DiskFileSnapshot::default();
        let entries = build_ddnet_entries(&cfg, &disk, |_| false);
        assert_eq!(entries.len(), VARIABLES.len());
        let counts = ddnet_section_counts(&entries);
        for section in DdnetSection::ALL {
            assert!(
                counts.get(&section).is_some_and(|(total, _, _)| *total > 0),
                "section {:?} should have at least one DDNet variable",
                section
            );
        }
        assert!(ensure_unique_ddnet_sections());
    }

    #[test]
    fn all_extented_commands_build_cleanly() {
        let cfg = ExtentedConfig::default();
        let disk = DiskFileSnapshot::default();
        let entries = build_extented_entries(&cfg, &disk);
        assert!(!entries.is_empty());
        let counts = extented_section_counts(&entries);
        for section in ExtentedSection::ALL {
            assert!(
                counts.get(&section).is_some_and(|(total, _, _)| *total > 0),
                "extented section {:?} should be populated",
                section
            );
        }
    }

    #[test]
    fn parses_inline_enum_choices_from_ddnet_descriptions() {
        let c1 = parse_desc_choices(
            "Show strong/weak in name plates (0 - off, 1 - icons, 2 - icons + numbers)",
            0,
            2,
        );
        assert_eq!(
            c1,
            vec![
                ValueChoice { value: 0, label: "off".to_owned() },
                ValueChoice { value: 1, label: "icons".to_owned() },
                ValueChoice { value: 2, label: "icons + numbers".to_owned() },
            ]
        );
        let c2 = parse_desc_choices(
            "Predict other player's movement (1 = always on, 2 = interaction only, 3 = 2 and frozen tees always)",
            0,
            3,
        );
        assert_eq!(c2.len(), 3);
        assert_eq!(c2[0].value, 1);
    }

    #[test]
    fn disk_snapshot_and_unsaved_diff_detect_changes() {
        let raw = b"cl_antiping 1\nplayer_name \"Alice\\\"Bob\"\nbind x +hook\n";
        let disk = DiskFileSnapshot::from_raw("/tmp/settings_ddnet.cfg".to_owned(), Some(raw));
        assert!(disk.exists);
        assert_eq!(disk.values.get("cl_antiping").map(String::as_str), Some("1"));
        assert_eq!(
            disk.values.get("player_name").map(String::as_str),
            Some("Alice\"Bob")
        );
        assert!(!disk.values.contains_key("bind"));

        let mut cfg = Config::default();
        cfg.cl_antiping = 1;
        cfg.cl_predict = 0; // default is 1, not on disk -> unsaved!
        let entries = build_ddnet_entries(&cfg, &disk, |_| false);
        let antiping = entries.iter().find(|e| e.name == "cl_antiping").unwrap();
        assert!(antiping.is_modified());
        assert!(!antiping.is_unsaved());

        let predict = entries.iter().find(|e| e.name == "cl_predict").unwrap();
        assert!(predict.is_modified());
        assert!(predict.is_unsaved());
    }

    #[test]
    fn section_mask_and_search_filters_narrow_results() {
        let cfg = Config::default();
        let disk = DiskFileSnapshot::default();
        let entries = build_ddnet_entries(&cfg, &disk, |_| false);

        let mut filters = ConfigFilterState::default();
        filters.ddnet_sections_mask = DdnetSection::Sound.bit();
        filters.search = "volume".to_owned();
        let hits = filter_and_sort_entries(&entries, &filters);
        assert!(!hits.is_empty());
        assert!(hits.iter().all(|&i| entries[i].ddnet_section == Some(DdnetSection::Sound)));
    }

    #[test]
    fn command_arg_parser_handles_actions_sources_and_queries() {
        assert_eq!(parse_editor_command_arg(None), ConfigEditorCommandAction::Toggle);
        assert_eq!(parse_editor_command_arg(Some("1")), ConfigEditorCommandAction::Open);
        assert_eq!(parse_editor_command_arg(Some("0")), ConfigEditorCommandAction::Close);
        assert_eq!(
            parse_editor_command_arg(Some("binds")),
            ConfigEditorCommandAction::OpenSource(ConfigEditorSource::Binds)
        );
        assert_eq!(
            parse_editor_command_arg(Some("antiping")),
            ConfigEditorCommandAction::OpenWithSearch("antiping".to_owned())
        );
    }
}
