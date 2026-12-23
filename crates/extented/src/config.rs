//! Persistent extended configuration stored in `settings_extented.cfg`.

use std::io::Write;

use renet_engine::storage::{IOFLAG_WRITE, Storage, TYPE_ALL, TYPE_SAVE};

use crate::commands::EXTENTED_COMMANDS;
use crate::features::{
    DEFAULT_INFO_PANEL_ACCENT_COLOR, DEFAULT_INFO_PANEL_BG_COLOR, DEFAULT_INFO_PANEL_LABEL_COLOR,
    DEFAULT_INFO_PANEL_ORDER, DEFAULT_INFO_PANEL_TEXT_COLOR, DEFAULT_JUMP_HEIGHT_COLOR,
    normalize_info_panel_order,
};

pub const EXTENTED_CONFIG_FILE: &str = "settings_extented.cfg";
pub const DEFAULT_CUSTOM_FONT: &str = "DejaVu Sans";

pub const DEFAULT_OUTLINE_COLOR_PACKED: u32 = 0xFF00_0000;
pub const DEFAULT_BG_DRAW_COLOR_PACKED: u32 = 14_024_576;
pub const DEFAULT_INDICATOR_ALIVE_COLOR: u32 = 255;
pub const DEFAULT_INDICATOR_FREEZE_COLOR: u32 = 65_407;
pub const DEFAULT_INDICATOR_SAVED_COLOR: u32 = 0;
pub const DEFAULT_HAMMER_HIT_COLOR: u32 = 1_900_428;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ExtentedConfig {
    pub custom_font: String,
    pub font_size: i32,
    pub hammer_mode: i32,
    pub emote_wheel_anim_ms: i32,
    pub emote_wheel_anim_mode: i32,
    pub emote_wheel_hover_scale: i32,
    pub emote_wheel_hover_anim_ms: i32,
    pub nameplate_ping_circle: i32,
    pub nameplate_ping_position: i32,
    pub nameplate_ping_style: i32,
    pub nameplate_country: i32,
    pub white_feet: i32,
    pub fast_input: i32,
    pub fast_input_amount: i32,
    pub fast_input_others: i32,
    pub fast_input_repredict_hook: i32,
    pub gores_mode: i32,
    pub gores_return_delay_ms: i32,
    pub gores_buffer: i32,
    pub gores_hud_hammer: i32,
    pub remove_anti: i32,
    pub remove_anti_ticks: i32,
    pub remove_anti_delay_ticks: i32,
    pub unpred_others_in_freeze: i32,
    pub pred_margin_in_freeze: i32,
    pub pred_margin_in_freeze_amount: i32,
    pub antiping_improved: i32,
    pub antiping_stable_direction: i32,
    pub antiping_negative_buffer: i32,
    pub antiping_uncertainty_scale: i32,
    pub hide_join_motd: i32,
    pub scoreboard_always_cursor: i32,
    pub jump_height: i32,
    pub jump_height_color: u32,
    pub jump_height_size: i32,
    pub jump_height_alpha: i32,
    pub jump_height_ceiling_stop: i32,
    pub jump_height_hide_no_jump: i32,
    pub info_panel: i32,
    pub info_panel_anchor: i32,
    pub info_panel_offset_y: i32,
    pub info_panel_width: i32,
    pub info_panel_fit_width: i32,
    pub info_panel_font_size: i32,
    pub info_panel_rounding: i32,
    pub info_panel_bg_color: u32,
    pub info_panel_bg_alpha: i32,
    pub info_panel_text_color: u32,
    pub info_panel_text_alpha: i32,
    pub info_panel_label_color: u32,
    pub info_panel_accent: i32,
    pub info_panel_accent_color: u32,
    pub info_panel_labels: i32,
    pub info_panel_icons: i32,
    pub info_panel_dividers: i32,
    pub info_panel_compact: i32,
    pub info_panel_dynamic_colors: i32,
    pub info_panel_12h: i32,
    pub info_panel_seconds: i32,
    pub info_panel_timezone: i32,
    pub info_panel_timezone_format: i32,
    pub info_panel_ping_ms: i32,
    pub info_panel_pred_ms: i32,
    pub info_panel_fps_cur: i32,
    pub info_panel_fps_avg: i32,
    pub info_panel_fps_max: i32,
    pub info_panel_order: String,
    pub info_panel_show_local_time: i32,
    pub info_panel_show_race_time: i32,
    pub info_panel_show_fps: i32,
    pub info_panel_show_ping: i32,
    pub info_panel_show_prediction: i32,
    pub info_panel_show_position: i32,
    pub info_panel_show_velocity: i32,
    pub info_panel_show_angle: i32,
    pub info_panel_show_zoom: i32,
    pub frozen_tees: i32,
    pub frozen_tees_layout: i32,
    pub frozen_tees_skins: i32,
    pub frozen_tees_team_only: i32,
    pub frozen_tees_text: i32,
    pub frozen_tees_size: i32,
    pub frozen_tees_max_rows: i32,
    pub outline: i32,
    pub outline_entities: i32,
    pub outline_solid: i32,
    pub outline_width_solid: i32,
    pub outline_color_solid: u32,
    pub outline_freeze: i32,
    pub outline_width_freeze: i32,
    pub outline_color_freeze: u32,
    pub outline_unfreeze: i32,
    pub outline_width_unfreeze: i32,
    pub outline_color_unfreeze: u32,
    pub outline_kill: i32,
    pub outline_width_kill: i32,
    pub outline_color_kill: u32,
    pub outline_tele: i32,
    pub outline_width_tele: i32,
    pub outline_color_tele: u32,
    pub rgb_tees: i32,
    pub rgb_weapons: i32,
    pub rgb_hook: i32,
    pub rgb_others: i32,
    pub rgb_mode: i32,
    pub rgb_speed: i32,
    pub tee_tail: i32,
    pub tee_tail_others: i32,
    pub tee_tail_fade: i32,
    pub tee_tail_taper: i32,
    pub tee_tail_color_mode: i32,
    pub tee_tail_style: i32,
    pub tee_tail_sparkle_density: i32,
    pub tee_tail_sparkle_size: i32,
    pub tee_tail_sparkle_spread: i32,
    pub tee_tail_sparkle_speed: i32,
    pub tee_tail_helix_count: i32,
    pub tee_tail_color: u32,
    pub tee_tail_width: i32,
    pub tee_tail_length: i32,
    pub tee_tail_alpha: i32,
    pub bg_draw_color: u32,
    pub bg_draw_width: i32,
    pub bg_draw_fade_time: i32,
    pub bg_draw_max_items: i32,
    pub player_indicator: i32,
    pub player_indicator_freeze_only: i32,
    pub player_indicator_team_only: i32,
    pub player_indicator_hide_visible: i32,
    pub player_indicator_tees: i32,
    pub player_indicator_radius: i32,
    pub player_indicator_opacity: i32,
    pub player_indicator_var_dist: i32,
    pub player_indicator_offset: i32,
    pub player_indicator_offset_max: i32,
    pub player_indicator_max_dist: i32,
    pub player_indicator_alive_color: u32,
    pub player_indicator_freeze_color: u32,
    pub player_indicator_saved_color: u32,
    pub player_indicator_smooth: i32,
    pub player_indicator_trail: i32,
    pub player_indicator_events: i32,
    pub hammer_hit: i32,
    pub hammer_hit_style: i32,
    pub hammer_hit_color_mode: i32,
    pub hammer_hit_color: u32,
    pub hammer_hit_size: i32,
    pub detailed_votes_counts: i32,
    pub detailed_votes_bar: i32,
}

impl Default for ExtentedConfig {
    fn default() -> Self {
        Self {
            custom_font: DEFAULT_CUSTOM_FONT.to_owned(),
            font_size: 100,
            hammer_mode: 0,
            emote_wheel_anim_ms: 80,
            emote_wheel_anim_mode: 0,
            emote_wheel_hover_scale: 1,
            emote_wheel_hover_anim_ms: 40,
            nameplate_ping_circle: 0,
            nameplate_ping_position: 0,
            nameplate_ping_style: 0,
            nameplate_country: 0,
            white_feet: 0,
            fast_input: 0,
            fast_input_amount: 20,
            fast_input_others: 0,
            fast_input_repredict_hook: 0,
            gores_mode: 0,
            gores_return_delay_ms: 0,
            gores_buffer: 1,
            gores_hud_hammer: 1,
            remove_anti: 0,
            remove_anti_ticks: 5,
            remove_anti_delay_ticks: 25,
            unpred_others_in_freeze: 0,
            pred_margin_in_freeze: 0,
            pred_margin_in_freeze_amount: 15,
            antiping_improved: 0,
            antiping_stable_direction: 1,
            antiping_negative_buffer: 0,
            antiping_uncertainty_scale: 150,
            hide_join_motd: 0,
            scoreboard_always_cursor: 0,
            jump_height: 0,
            jump_height_color: DEFAULT_JUMP_HEIGHT_COLOR,
            jump_height_size: 2,
            jump_height_alpha: 75,
            jump_height_ceiling_stop: 0,
            jump_height_hide_no_jump: 1,
            info_panel: 0,
            info_panel_anchor: 0,
            info_panel_offset_y: 0,
            info_panel_width: 78,
            info_panel_fit_width: 1,
            info_panel_font_size: 60,
            info_panel_rounding: 5,
            info_panel_bg_color: DEFAULT_INFO_PANEL_BG_COLOR,
            info_panel_bg_alpha: 55,
            info_panel_text_color: DEFAULT_INFO_PANEL_TEXT_COLOR,
            info_panel_text_alpha: 100,
            info_panel_label_color: DEFAULT_INFO_PANEL_LABEL_COLOR,
            info_panel_accent: 0,
            info_panel_accent_color: DEFAULT_INFO_PANEL_ACCENT_COLOR,
            info_panel_labels: 0,
            info_panel_icons: 1,
            info_panel_dividers: 0,
            info_panel_compact: 1,
            info_panel_dynamic_colors: 1,
            info_panel_12h: 0,
            info_panel_seconds: 0,
            info_panel_timezone: 0,
            info_panel_timezone_format: 0,
            info_panel_ping_ms: 1,
            info_panel_pred_ms: 1,
            info_panel_fps_cur: 1,
            info_panel_fps_avg: 0,
            info_panel_fps_max: 0,
            info_panel_order: DEFAULT_INFO_PANEL_ORDER.to_owned(),
            info_panel_show_local_time: 1,
            info_panel_show_race_time: 1,
            info_panel_show_fps: 1,
            info_panel_show_ping: 1,
            info_panel_show_prediction: 0,
            info_panel_show_position: 1,
            info_panel_show_velocity: 1,
            info_panel_show_angle: 1,
            info_panel_show_zoom: 1,
            frozen_tees: 0,
            frozen_tees_layout: 0,
            frozen_tees_skins: 1,
            frozen_tees_team_only: 0,
            frozen_tees_text: 0,
            frozen_tees_size: 15,
            frozen_tees_max_rows: 1,
            outline: 0,
            outline_entities: 0,
            outline_solid: 0,
            outline_width_solid: 2,
            outline_color_solid: DEFAULT_OUTLINE_COLOR_PACKED,
            outline_freeze: 0,
            outline_width_freeze: 2,
            outline_color_freeze: DEFAULT_OUTLINE_COLOR_PACKED,
            outline_unfreeze: 0,
            outline_width_unfreeze: 2,
            outline_color_unfreeze: DEFAULT_OUTLINE_COLOR_PACKED,
            outline_kill: 0,
            outline_width_kill: 2,
            outline_color_kill: DEFAULT_OUTLINE_COLOR_PACKED,
            outline_tele: 0,
            outline_width_tele: 2,
            outline_color_tele: DEFAULT_OUTLINE_COLOR_PACKED,
            rgb_tees: 0,
            rgb_weapons: 0,
            rgb_hook: 0,
            rgb_others: 0,
            rgb_mode: 0,
            rgb_speed: 100,
            tee_tail: 0,
            tee_tail_others: 1,
            tee_tail_fade: 0,
            tee_tail_taper: 1,
            tee_tail_color_mode: 0,
            tee_tail_style: 0,
            tee_tail_sparkle_density: 3,
            tee_tail_sparkle_size: 100,
            tee_tail_sparkle_spread: 100,
            tee_tail_sparkle_speed: 100,
            tee_tail_helix_count: 2,
            tee_tail_color: 255,
            tee_tail_width: 15,
            tee_tail_length: 25,
            tee_tail_alpha: 80,
            bg_draw_color: DEFAULT_BG_DRAW_COLOR_PACKED,
            bg_draw_width: 5,
            bg_draw_fade_time: 0,
            bg_draw_max_items: 128,
            player_indicator: 0,
            player_indicator_freeze_only: 0,
            player_indicator_team_only: 0,
            player_indicator_hide_visible: 0,
            player_indicator_tees: 0,
            player_indicator_radius: 4,
            player_indicator_opacity: 50,
            player_indicator_var_dist: 0,
            player_indicator_offset: 42,
            player_indicator_offset_max: 100,
            player_indicator_max_dist: 1000,
            player_indicator_alive_color: DEFAULT_INDICATOR_ALIVE_COLOR,
            player_indicator_freeze_color: DEFAULT_INDICATOR_FREEZE_COLOR,
            player_indicator_saved_color: DEFAULT_INDICATOR_SAVED_COLOR,
            player_indicator_smooth: 1,
            player_indicator_trail: 0,
            player_indicator_events: 1,
            hammer_hit: 0,
            hammer_hit_style: 0,
            hammer_hit_color_mode: 0,
            hammer_hit_color: DEFAULT_HAMMER_HIT_COLOR,
            hammer_hit_size: 100,
            detailed_votes_counts: 0,
            detailed_votes_bar: 0,
        }
    }
}

impl ExtentedConfig {
    /// Loads `settings_extented.cfg` from storage, returning defaults if absent.
    pub fn load(storage: &Storage) -> Self {
        let mut cfg = Self::default();
        if let Some(contents) = storage.read_file_str(EXTENTED_CONFIG_FILE, TYPE_ALL) {
            let text = String::from_utf8_lossy(&contents);
            cfg.parse_str(&text);
        }
        cfg
    }

    /// Saves the configuration to `settings_extented.cfg` in save storage.
    pub fn save(&self, storage: &Storage) -> bool {
        let Some((mut file, _)) = storage.open_file(EXTENTED_CONFIG_FILE, IOFLAG_WRITE, TYPE_SAVE)
        else {
            return false;
        };
        let body = self.to_cfg_string();
        file.write_all(body.as_bytes()).is_ok()
    }

    pub fn parse_str(&mut self, text: &str) {
        for raw_line in text.lines() {
            let line = raw_line.trim();
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            let Some((key, rest)) = split_key_value(line) else {
                continue;
            };
            let _ = self.apply_key_value(key, rest);
        }
    }

    /// Sets an extended setting by `re_*` name (or legacy `ext_*` alias) and
    /// clamps it to its valid domain.
    pub fn apply_key_value(&mut self, key: &str, raw_value: &str) -> Result<(), String> {
        let canonical = EXTENTED_COMMANDS
            .iter()
            .find(|c| c.name == key || c.legacy_name == key)
            .map(|c| c.name)
            .ok_or_else(|| format!("unknown extended setting '{key}'"))?;

        if canonical == "re_custom_font" {
            let parsed = unquote(raw_value);
            if parsed.is_empty() {
                return Err("font name cannot be empty".to_owned());
            }
            self.custom_font = parsed;
            return Ok(());
        }

        if canonical == "re_info_panel_order" {
            let parsed = unquote(raw_value);
            self.info_panel_order = normalize_info_panel_order(&parsed);
            return Ok(());
        }

        if let Some((target, has_alpha)) = self.color_field_mut(canonical) {
            *target = parse_color_u32(raw_value, canonical, has_alpha)?;
            return Ok(());
        }

        let val = raw_value
            .trim()
            .parse::<i32>()
            .map_err(|_| format!("expected integer value for '{canonical}'"))?;

        match canonical {
            "re_font_size" => self.font_size = val.clamp(70, 150),
            "re_hammer_mode" => self.hammer_mode = val.clamp(0, 2),
            "re_emote_wheel_anim_ms" => self.emote_wheel_anim_ms = val.clamp(0, 1000),
            "re_emote_wheel_anim_mode" => self.emote_wheel_anim_mode = val.clamp(0, 1),
            "re_emote_wheel_hover_scale" => self.emote_wheel_hover_scale = i32::from(val != 0),
            "re_emote_wheel_hover_anim_ms" => self.emote_wheel_hover_anim_ms = val.clamp(0, 1000),
            "re_nameplate_ping_circle" => self.nameplate_ping_circle = i32::from(val != 0),
            "re_nameplate_ping_position" => self.nameplate_ping_position = val.clamp(0, 1),
            "re_nameplate_ping_style" => self.nameplate_ping_style = val.clamp(0, 2),
            "re_nameplate_country" => self.nameplate_country = i32::from(val != 0),
            "re_white_feet" => self.white_feet = i32::from(val != 0),
            "re_fast_input" => self.fast_input = i32::from(val != 0),
            "re_fast_input_amount" => self.fast_input_amount = val.clamp(1, 100),
            "re_fast_input_others" => self.fast_input_others = i32::from(val != 0),
            "re_fast_input_repredict_hook" => self.fast_input_repredict_hook = i32::from(val != 0),
            "re_gores_mode" => self.gores_mode = i32::from(val != 0),
            "re_gores_return_delay_ms" => self.gores_return_delay_ms = val.clamp(0, 500),
            "re_gores_buffer" => self.gores_buffer = i32::from(val != 0),
            "re_gores_hud_hammer" => self.gores_hud_hammer = i32::from(val != 0),
            "re_remove_anti" => self.remove_anti = i32::from(val != 0),
            "re_remove_anti_ticks" => self.remove_anti_ticks = val.clamp(0, 20),
            "re_remove_anti_delay_ticks" => self.remove_anti_delay_ticks = val.clamp(5, 150),
            "re_unpred_others_in_freeze" => self.unpred_others_in_freeze = i32::from(val != 0),
            "re_pred_margin_in_freeze" => self.pred_margin_in_freeze = i32::from(val != 0),
            "re_pred_margin_in_freeze_amount" => {
                self.pred_margin_in_freeze_amount = val.clamp(0, 2000);
            }
            "re_antiping_improved" => self.antiping_improved = i32::from(val != 0),
            "re_antiping_stable_direction" => self.antiping_stable_direction = i32::from(val != 0),
            "re_antiping_negative_buffer" => self.antiping_negative_buffer = i32::from(val != 0),
            "re_antiping_uncertainty_scale" => {
                self.antiping_uncertainty_scale = val.clamp(25, 400);
            }
            "re_hide_join_motd" => self.hide_join_motd = i32::from(val != 0),
            "re_scoreboard_always_cursor" => {
                self.scoreboard_always_cursor = i32::from(val != 0);
            }
            "re_jump_height" => self.jump_height = i32::from(val != 0),
            "re_jump_height_size" => self.jump_height_size = val.clamp(0, 20),
            "re_jump_height_alpha" => self.jump_height_alpha = val.clamp(0, 100),
            "re_jump_height_ceiling_stop" => {
                self.jump_height_ceiling_stop = i32::from(val != 0);
            }
            "re_jump_height_hide_no_jump" => {
                self.jump_height_hide_no_jump = i32::from(val != 0);
            }
            "re_info_panel" => self.info_panel = i32::from(val != 0),
            "re_info_panel_anchor" => self.info_panel_anchor = val.clamp(0, 2),
            "re_info_panel_offset_y" => self.info_panel_offset_y = val.clamp(-150, 150),
            "re_info_panel_width" => self.info_panel_width = val.clamp(55, 140),
            "re_info_panel_fit_width" => self.info_panel_fit_width = val.clamp(0, 2),
            "re_info_panel_font_size" => self.info_panel_font_size = val.clamp(45, 100),
            "re_info_panel_rounding" => self.info_panel_rounding = val.clamp(0, 10),
            "re_info_panel_bg_alpha" => self.info_panel_bg_alpha = val.clamp(0, 100),
            "re_info_panel_text_alpha" => self.info_panel_text_alpha = val.clamp(0, 100),
            "re_info_panel_accent" => self.info_panel_accent = i32::from(val != 0),
            "re_info_panel_labels" => self.info_panel_labels = val.clamp(0, 2),
            "re_info_panel_icons" => self.info_panel_icons = i32::from(val != 0),
            "re_info_panel_dividers" => self.info_panel_dividers = i32::from(val != 0),
            "re_info_panel_compact" => self.info_panel_compact = val.clamp(0, 1),
            "re_info_panel_dynamic_colors" => {
                self.info_panel_dynamic_colors = i32::from(val != 0);
            }
            "re_info_panel_12h" => self.info_panel_12h = i32::from(val != 0),
            "re_info_panel_seconds" => self.info_panel_seconds = i32::from(val != 0),
            "re_info_panel_timezone" => self.info_panel_timezone = i32::from(val != 0),
            "re_info_panel_timezone_format" => {
                self.info_panel_timezone_format = val.clamp(0, 1);
            }
            "re_info_panel_ping_ms" => self.info_panel_ping_ms = i32::from(val != 0),
            "re_info_panel_pred_ms" => self.info_panel_pred_ms = i32::from(val != 0),
            "re_info_panel_fps_cur" => self.info_panel_fps_cur = i32::from(val != 0),
            "re_info_panel_fps_avg" => self.info_panel_fps_avg = i32::from(val != 0),
            "re_info_panel_fps_max" => self.info_panel_fps_max = i32::from(val != 0),
            "re_info_panel_show_local_time" => {
                self.info_panel_show_local_time = i32::from(val != 0);
            }
            "re_info_panel_show_race_time" => {
                self.info_panel_show_race_time = i32::from(val != 0);
            }
            "re_info_panel_show_fps" => self.info_panel_show_fps = i32::from(val != 0),
            "re_info_panel_show_ping" => self.info_panel_show_ping = i32::from(val != 0),
            "re_info_panel_show_prediction" => {
                self.info_panel_show_prediction = i32::from(val != 0);
            }
            "re_info_panel_show_position" => {
                self.info_panel_show_position = i32::from(val != 0);
            }
            "re_info_panel_show_velocity" => {
                self.info_panel_show_velocity = i32::from(val != 0);
            }
            "re_info_panel_show_angle" => self.info_panel_show_angle = i32::from(val != 0),
            "re_info_panel_show_zoom" => self.info_panel_show_zoom = i32::from(val != 0),
            "re_frozen_tees" => self.frozen_tees = i32::from(val != 0),
            "re_frozen_tees_layout" => self.frozen_tees_layout = val.clamp(0, 2),
            "re_frozen_tees_skins" => self.frozen_tees_skins = i32::from(val != 0),
            "re_frozen_tees_team_only" => self.frozen_tees_team_only = i32::from(val != 0),
            "re_frozen_tees_text" => self.frozen_tees_text = val.clamp(0, 2),
            "re_frozen_tees_size" => self.frozen_tees_size = val.clamp(8, 27),
            "re_frozen_tees_max_rows" => self.frozen_tees_max_rows = val.clamp(1, 6),
            "re_outline" => self.outline = i32::from(val != 0),
            "re_outline_entities" => self.outline_entities = i32::from(val != 0),
            "re_outline_solid" => self.outline_solid = i32::from(val != 0),
            "re_outline_width_solid" => self.outline_width_solid = val.clamp(1, 16),
            "re_outline_freeze" => self.outline_freeze = i32::from(val != 0),
            "re_outline_width_freeze" => self.outline_width_freeze = val.clamp(1, 16),
            "re_outline_unfreeze" => self.outline_unfreeze = i32::from(val != 0),
            "re_outline_width_unfreeze" => self.outline_width_unfreeze = val.clamp(1, 16),
            "re_outline_kill" => self.outline_kill = i32::from(val != 0),
            "re_outline_width_kill" => self.outline_width_kill = val.clamp(1, 16),
            "re_outline_tele" => self.outline_tele = i32::from(val != 0),
            "re_outline_width_tele" => self.outline_width_tele = val.clamp(1, 16),
            "re_rgb_tees" => self.rgb_tees = i32::from(val != 0),
            "re_rgb_weapons" => self.rgb_weapons = i32::from(val != 0),
            "re_rgb_hook" => self.rgb_hook = i32::from(val != 0),
            "re_rgb_others" => self.rgb_others = i32::from(val != 0),
            "re_rgb_mode" => self.rgb_mode = val.clamp(0, 3),
            "re_rgb_speed" => self.rgb_speed = val.clamp(0, 1000),
            "re_tee_tail" => self.tee_tail = i32::from(val != 0),
            "re_tee_tail_others" => self.tee_tail_others = i32::from(val != 0),
            "re_tee_tail_fade" => self.tee_tail_fade = i32::from(val != 0),
            "re_tee_tail_taper" => self.tee_tail_taper = i32::from(val != 0),
            "re_tee_tail_color_mode" => self.tee_tail_color_mode = val.clamp(0, 3),
            "re_tee_tail_style" => self.tee_tail_style = val.clamp(0, 4),
            "re_tee_tail_sparkle_density" => self.tee_tail_sparkle_density = val.clamp(1, 8),
            "re_tee_tail_sparkle_size" => self.tee_tail_sparkle_size = val.clamp(50, 250),
            "re_tee_tail_sparkle_spread" => self.tee_tail_sparkle_spread = val.clamp(20, 250),
            "re_tee_tail_sparkle_speed" => self.tee_tail_sparkle_speed = val.clamp(0, 300),
            "re_tee_tail_helix_count" => self.tee_tail_helix_count = val.clamp(2, 4),
            "re_tee_tail_width" => self.tee_tail_width = val.clamp(0, 20),
            "re_tee_tail_length" => self.tee_tail_length = val.clamp(5, 200),
            "re_tee_tail_alpha" => self.tee_tail_alpha = val.clamp(1, 100),
            "re_bg_draw_width" => self.bg_draw_width = val.clamp(1, 50),
            "re_bg_draw_fade_time" => self.bg_draw_fade_time = val.clamp(0, 600),
            "re_bg_draw_max_items" => self.bg_draw_max_items = val.clamp(0, 2048),
            "re_player_indicator" => self.player_indicator = i32::from(val != 0),
            "re_player_indicator_freeze_only" => {
                self.player_indicator_freeze_only = i32::from(val != 0);
            }
            "re_player_indicator_team_only" => {
                self.player_indicator_team_only = i32::from(val != 0);
            }
            "re_player_indicator_hide_visible" => {
                self.player_indicator_hide_visible = i32::from(val != 0);
            }
            "re_player_indicator_tees" => self.player_indicator_tees = i32::from(val != 0),
            "re_player_indicator_radius" => self.player_indicator_radius = val.clamp(1, 16),
            "re_player_indicator_opacity" => self.player_indicator_opacity = val.clamp(0, 100),
            "re_player_indicator_var_dist" => {
                self.player_indicator_var_dist = i32::from(val != 0);
            }
            "re_player_indicator_offset" => self.player_indicator_offset = val.clamp(16, 200),
            "re_player_indicator_offset_max" => {
                self.player_indicator_offset_max = val.clamp(16, 200);
            }
            "re_player_indicator_max_dist" => {
                self.player_indicator_max_dist = val.clamp(500, 7000);
            }
            "re_player_indicator_smooth" => self.player_indicator_smooth = i32::from(val != 0),
            "re_player_indicator_trail" => self.player_indicator_trail = i32::from(val != 0),
            "re_player_indicator_events" => self.player_indicator_events = i32::from(val != 0),
            "re_hammer_hit" => self.hammer_hit = i32::from(val != 0),
            "re_hammer_hit_style" => self.hammer_hit_style = val.clamp(0, 4),
            "re_hammer_hit_color_mode" => self.hammer_hit_color_mode = val.clamp(0, 2),
            "re_hammer_hit_size" => self.hammer_hit_size = val.clamp(50, 200),
            "re_detailed_votes_counts" => self.detailed_votes_counts = i32::from(val != 0),
            "re_detailed_votes_bar" => self.detailed_votes_bar = i32::from(val != 0),
            _ => unreachable!(),
        }
        Ok(())
    }

    /// Formats the current value of `name` for console output.
    pub fn get_value_string(&self, name: &str) -> Option<String> {
        let val = match name {
            "re_custom_font" => return Some(self.custom_font.clone()),
            "re_font_size" => self.font_size,
            "re_hammer_mode" => self.hammer_mode,
            "re_emote_wheel_anim_ms" => self.emote_wheel_anim_ms,
            "re_emote_wheel_anim_mode" => self.emote_wheel_anim_mode,
            "re_emote_wheel_hover_scale" => self.emote_wheel_hover_scale,
            "re_emote_wheel_hover_anim_ms" => self.emote_wheel_hover_anim_ms,
            "re_nameplate_ping_circle" => self.nameplate_ping_circle,
            "re_nameplate_ping_position" => self.nameplate_ping_position,
            "re_nameplate_ping_style" => self.nameplate_ping_style,
            "re_nameplate_country" => self.nameplate_country,
            "re_white_feet" => self.white_feet,
            "re_fast_input" => self.fast_input,
            "re_fast_input_amount" => self.fast_input_amount,
            "re_fast_input_others" => self.fast_input_others,
            "re_fast_input_repredict_hook" => self.fast_input_repredict_hook,
            "re_gores_mode" => self.gores_mode,
            "re_gores_return_delay_ms" => self.gores_return_delay_ms,
            "re_gores_buffer" => self.gores_buffer,
            "re_gores_hud_hammer" => self.gores_hud_hammer,
            "re_remove_anti" => self.remove_anti,
            "re_remove_anti_ticks" => self.remove_anti_ticks,
            "re_remove_anti_delay_ticks" => self.remove_anti_delay_ticks,
            "re_unpred_others_in_freeze" => self.unpred_others_in_freeze,
            "re_pred_margin_in_freeze" => self.pred_margin_in_freeze,
            "re_pred_margin_in_freeze_amount" => self.pred_margin_in_freeze_amount,
            "re_antiping_improved" => self.antiping_improved,
            "re_antiping_stable_direction" => self.antiping_stable_direction,
            "re_antiping_negative_buffer" => self.antiping_negative_buffer,
            "re_antiping_uncertainty_scale" => self.antiping_uncertainty_scale,
            "re_hide_join_motd" => self.hide_join_motd,
            "re_scoreboard_always_cursor" => self.scoreboard_always_cursor,
            "re_jump_height" => self.jump_height,
            "re_jump_height_color" => return Some(self.jump_height_color.to_string()),
            "re_jump_height_size" => self.jump_height_size,
            "re_jump_height_alpha" => self.jump_height_alpha,
            "re_jump_height_ceiling_stop" => self.jump_height_ceiling_stop,
            "re_jump_height_hide_no_jump" => self.jump_height_hide_no_jump,
            "re_info_panel" => self.info_panel,
            "re_info_panel_anchor" => self.info_panel_anchor,
            "re_info_panel_offset_y" => self.info_panel_offset_y,
            "re_info_panel_width" => self.info_panel_width,
            "re_info_panel_fit_width" => self.info_panel_fit_width,
            "re_info_panel_font_size" => self.info_panel_font_size,
            "re_info_panel_rounding" => self.info_panel_rounding,
            "re_info_panel_bg_color" => return Some(self.info_panel_bg_color.to_string()),
            "re_info_panel_bg_alpha" => self.info_panel_bg_alpha,
            "re_info_panel_text_color" => return Some(self.info_panel_text_color.to_string()),
            "re_info_panel_text_alpha" => self.info_panel_text_alpha,
            "re_info_panel_label_color" => return Some(self.info_panel_label_color.to_string()),
            "re_info_panel_accent" => self.info_panel_accent,
            "re_info_panel_accent_color" => return Some(self.info_panel_accent_color.to_string()),
            "re_info_panel_labels" => self.info_panel_labels,
            "re_info_panel_icons" => self.info_panel_icons,
            "re_info_panel_dividers" => self.info_panel_dividers,
            "re_info_panel_compact" => self.info_panel_compact,
            "re_info_panel_dynamic_colors" => self.info_panel_dynamic_colors,
            "re_info_panel_12h" => self.info_panel_12h,
            "re_info_panel_seconds" => self.info_panel_seconds,
            "re_info_panel_timezone" => self.info_panel_timezone,
            "re_info_panel_timezone_format" => self.info_panel_timezone_format,
            "re_info_panel_ping_ms" => self.info_panel_ping_ms,
            "re_info_panel_pred_ms" => self.info_panel_pred_ms,
            "re_info_panel_fps_cur" => self.info_panel_fps_cur,
            "re_info_panel_fps_avg" => self.info_panel_fps_avg,
            "re_info_panel_fps_max" => self.info_panel_fps_max,
            "re_info_panel_order" => {
                return Some(normalize_info_panel_order(&self.info_panel_order));
            }
            "re_info_panel_show_local_time" => self.info_panel_show_local_time,
            "re_info_panel_show_race_time" => self.info_panel_show_race_time,
            "re_info_panel_show_fps" => self.info_panel_show_fps,
            "re_info_panel_show_ping" => self.info_panel_show_ping,
            "re_info_panel_show_prediction" => self.info_panel_show_prediction,
            "re_info_panel_show_position" => self.info_panel_show_position,
            "re_info_panel_show_velocity" => self.info_panel_show_velocity,
            "re_info_panel_show_angle" => self.info_panel_show_angle,
            "re_info_panel_show_zoom" => self.info_panel_show_zoom,
            "re_frozen_tees" => self.frozen_tees,
            "re_frozen_tees_layout" => self.frozen_tees_layout,
            "re_frozen_tees_skins" => self.frozen_tees_skins,
            "re_frozen_tees_team_only" => self.frozen_tees_team_only,
            "re_frozen_tees_text" => self.frozen_tees_text,
            "re_frozen_tees_size" => self.frozen_tees_size,
            "re_frozen_tees_max_rows" => self.frozen_tees_max_rows,
            "re_outline" => self.outline,
            "re_outline_entities" => self.outline_entities,
            "re_outline_solid" => self.outline_solid,
            "re_outline_width_solid" => self.outline_width_solid,
            "re_outline_color_solid" => return Some(self.outline_color_solid.to_string()),
            "re_outline_freeze" => self.outline_freeze,
            "re_outline_width_freeze" => self.outline_width_freeze,
            "re_outline_color_freeze" => return Some(self.outline_color_freeze.to_string()),
            "re_outline_unfreeze" => self.outline_unfreeze,
            "re_outline_width_unfreeze" => self.outline_width_unfreeze,
            "re_outline_color_unfreeze" => return Some(self.outline_color_unfreeze.to_string()),
            "re_outline_kill" => self.outline_kill,
            "re_outline_width_kill" => self.outline_width_kill,
            "re_outline_color_kill" => return Some(self.outline_color_kill.to_string()),
            "re_outline_tele" => self.outline_tele,
            "re_outline_width_tele" => self.outline_width_tele,
            "re_outline_color_tele" => return Some(self.outline_color_tele.to_string()),
            "re_rgb_tees" => self.rgb_tees,
            "re_rgb_weapons" => self.rgb_weapons,
            "re_rgb_hook" => self.rgb_hook,
            "re_rgb_others" => self.rgb_others,
            "re_rgb_mode" => self.rgb_mode,
            "re_rgb_speed" => self.rgb_speed,
            "re_tee_tail" => self.tee_tail,
            "re_tee_tail_others" => self.tee_tail_others,
            "re_tee_tail_fade" => self.tee_tail_fade,
            "re_tee_tail_taper" => self.tee_tail_taper,
            "re_tee_tail_color_mode" => self.tee_tail_color_mode,
            "re_tee_tail_style" => self.tee_tail_style,
            "re_tee_tail_sparkle_density" => self.tee_tail_sparkle_density,
            "re_tee_tail_sparkle_size" => self.tee_tail_sparkle_size,
            "re_tee_tail_sparkle_spread" => self.tee_tail_sparkle_spread,
            "re_tee_tail_sparkle_speed" => self.tee_tail_sparkle_speed,
            "re_tee_tail_helix_count" => self.tee_tail_helix_count,
            "re_tee_tail_color" => return Some(self.tee_tail_color.to_string()),
            "re_tee_tail_width" => self.tee_tail_width,
            "re_tee_tail_length" => self.tee_tail_length,
            "re_tee_tail_alpha" => self.tee_tail_alpha,
            "re_bg_draw_color" => return Some(self.bg_draw_color.to_string()),
            "re_bg_draw_width" => self.bg_draw_width,
            "re_bg_draw_fade_time" => self.bg_draw_fade_time,
            "re_bg_draw_max_items" => self.bg_draw_max_items,
            "re_player_indicator" => self.player_indicator,
            "re_player_indicator_freeze_only" => self.player_indicator_freeze_only,
            "re_player_indicator_team_only" => self.player_indicator_team_only,
            "re_player_indicator_hide_visible" => self.player_indicator_hide_visible,
            "re_player_indicator_tees" => self.player_indicator_tees,
            "re_player_indicator_radius" => self.player_indicator_radius,
            "re_player_indicator_opacity" => self.player_indicator_opacity,
            "re_player_indicator_var_dist" => self.player_indicator_var_dist,
            "re_player_indicator_offset" => self.player_indicator_offset,
            "re_player_indicator_offset_max" => self.player_indicator_offset_max,
            "re_player_indicator_max_dist" => self.player_indicator_max_dist,
            "re_player_indicator_smooth" => self.player_indicator_smooth,
            "re_player_indicator_trail" => self.player_indicator_trail,
            "re_player_indicator_events" => self.player_indicator_events,
            "re_hammer_hit" => self.hammer_hit,
            "re_hammer_hit_style" => self.hammer_hit_style,
            "re_hammer_hit_color_mode" => self.hammer_hit_color_mode,
            "re_hammer_hit_color" => return Some(self.hammer_hit_color.to_string()),
            "re_hammer_hit_size" => self.hammer_hit_size,
            "re_detailed_votes_counts" => self.detailed_votes_counts,
            "re_detailed_votes_bar" => self.detailed_votes_bar,
            "re_player_indicator_alive_color" => {
                return Some(self.player_indicator_alive_color.to_string());
            }
            "re_player_indicator_freeze_color" => {
                return Some(self.player_indicator_freeze_color.to_string());
            }
            "re_player_indicator_saved_color" => {
                return Some(self.player_indicator_saved_color.to_string());
            }
            _ => return None,
        };
        Some(val.to_string())
    }

    pub fn to_cfg_string(&self) -> String {
        format!(
            "re_custom_font \"{}\"\n\
re_font_size {}\n\
re_hammer_mode {}\n\
re_emote_wheel_anim_ms {}\n\
re_emote_wheel_anim_mode {}\n\
re_emote_wheel_hover_scale {}\n\
re_emote_wheel_hover_anim_ms {}\n\
re_nameplate_ping_circle {}\n\
re_nameplate_ping_position {}\n\
re_nameplate_ping_style {}\n\
re_nameplate_country {}\n\
re_white_feet {}\n\
re_fast_input {}\n\
re_fast_input_amount {}\n\
re_fast_input_others {}\n\
re_fast_input_repredict_hook {}\n\
re_gores_mode {}\n\
re_gores_return_delay_ms {}\n\
re_gores_buffer {}\n\
re_gores_hud_hammer {}\n\
re_remove_anti {}\n\
re_remove_anti_ticks {}\n\
re_remove_anti_delay_ticks {}\n\
re_unpred_others_in_freeze {}\n\
re_pred_margin_in_freeze {}\n\
re_pred_margin_in_freeze_amount {}\n\
re_antiping_improved {}\n\
re_antiping_stable_direction {}\n\
re_antiping_negative_buffer {}\n\
re_antiping_uncertainty_scale {}\n\
re_hide_join_motd {}\n\
re_scoreboard_always_cursor {}\n\
re_jump_height {}\n\
re_jump_height_color {}\n\
re_jump_height_size {}\n\
re_jump_height_alpha {}\n\
re_jump_height_ceiling_stop {}\n\
re_jump_height_hide_no_jump {}\n\
re_info_panel {}\n\
re_info_panel_anchor {}\n\
re_info_panel_offset_y {}\n\
re_info_panel_width {}\n\
re_info_panel_fit_width {}\n\
re_info_panel_font_size {}\n\
re_info_panel_rounding {}\n\
re_info_panel_bg_color {}\n\
re_info_panel_bg_alpha {}\n\
re_info_panel_text_color {}\n\
re_info_panel_text_alpha {}\n\
re_info_panel_label_color {}\n\
re_info_panel_accent {}\n\
re_info_panel_accent_color {}\n\
re_info_panel_labels {}\n\
re_info_panel_icons {}\n\
re_info_panel_dividers {}\n\
re_info_panel_compact {}\n\
re_info_panel_dynamic_colors {}\n\
re_info_panel_12h {}\n\
re_info_panel_seconds {}\n\
re_info_panel_timezone {}\n\
re_info_panel_timezone_format {}\n\
re_info_panel_ping_ms {}\n\
re_info_panel_pred_ms {}\n\
re_info_panel_fps_cur {}\n\
re_info_panel_fps_avg {}\n\
re_info_panel_fps_max {}\n\
re_info_panel_order \"{}\"\n\
re_info_panel_show_local_time {}\n\
re_info_panel_show_race_time {}\n\
re_info_panel_show_fps {}\n\
re_info_panel_show_ping {}\n\
re_info_panel_show_prediction {}\n\
re_info_panel_show_position {}\n\
re_info_panel_show_velocity {}\n\
re_info_panel_show_angle {}\n\
re_info_panel_show_zoom {}\n\
re_frozen_tees {}\n\
re_frozen_tees_layout {}\n\
re_frozen_tees_skins {}\n\
re_frozen_tees_team_only {}\n\
re_frozen_tees_text {}\n\
re_frozen_tees_size {}\n\
re_frozen_tees_max_rows {}\n\
re_outline {}\n\
re_outline_entities {}\n\
re_outline_solid {}\n\
re_outline_width_solid {}\n\
re_outline_color_solid {}\n\
re_outline_freeze {}\n\
re_outline_width_freeze {}\n\
re_outline_color_freeze {}\n\
re_outline_unfreeze {}\n\
re_outline_width_unfreeze {}\n\
re_outline_color_unfreeze {}\n\
re_outline_kill {}\n\
re_outline_width_kill {}\n\
re_outline_color_kill {}\n\
re_outline_tele {}\n\
re_outline_width_tele {}\n\
re_outline_color_tele {}\n\
re_rgb_tees {}\n\
re_rgb_weapons {}\n\
re_rgb_hook {}\n\
re_rgb_others {}\n\
re_rgb_mode {}\n\
re_rgb_speed {}\n\
re_tee_tail {}\n\
re_tee_tail_others {}\n\
re_tee_tail_fade {}\n\
re_tee_tail_taper {}\n\
re_tee_tail_color_mode {}\n\
re_tee_tail_style {}\n\
re_tee_tail_sparkle_density {}\n\
re_tee_tail_sparkle_size {}\n\
re_tee_tail_sparkle_spread {}\n\
re_tee_tail_sparkle_speed {}\n\
re_tee_tail_helix_count {}\n\
re_tee_tail_color {}\n\
re_tee_tail_width {}\n\
re_tee_tail_length {}\n\
re_tee_tail_alpha {}\n\
re_bg_draw_color {}\n\
re_bg_draw_width {}\n\
re_bg_draw_fade_time {}\n\
re_bg_draw_max_items {}\n\
re_player_indicator {}\n\
re_player_indicator_freeze_only {}\n\
re_player_indicator_team_only {}\n\
re_player_indicator_hide_visible {}\n\
re_player_indicator_tees {}\n\
re_player_indicator_radius {}\n\
re_player_indicator_opacity {}\n\
re_player_indicator_var_dist {}\n\
re_player_indicator_offset {}\n\
re_player_indicator_offset_max {}\n\
re_player_indicator_max_dist {}\n\
re_player_indicator_alive_color {}\n\
re_player_indicator_freeze_color {}\n\
re_player_indicator_saved_color {}\n\
re_player_indicator_smooth {}\n\
re_player_indicator_trail {}\n\
re_player_indicator_events {}\n\
re_hammer_hit {}\n\
re_hammer_hit_style {}\n\
re_hammer_hit_color_mode {}\n\
re_hammer_hit_color {}\n\
re_hammer_hit_size {}\n\
re_detailed_votes_counts {}\n\
re_detailed_votes_bar {}\n",
            escape_quotes(&self.custom_font),
            self.font_size.clamp(70, 150),
            self.hammer_mode.clamp(0, 2),
            self.emote_wheel_anim_ms.clamp(0, 1000),
            self.emote_wheel_anim_mode.clamp(0, 1),
            i32::from(self.emote_wheel_hover_scale != 0),
            self.emote_wheel_hover_anim_ms.clamp(0, 1000),
            i32::from(self.nameplate_ping_circle != 0),
            self.nameplate_ping_position.clamp(0, 1),
            self.nameplate_ping_style.clamp(0, 2),
            i32::from(self.nameplate_country != 0),
            i32::from(self.white_feet != 0),
            i32::from(self.fast_input != 0),
            self.fast_input_amount.clamp(1, 100),
            i32::from(self.fast_input_others != 0),
            i32::from(self.fast_input_repredict_hook != 0),
            i32::from(self.gores_mode != 0),
            self.gores_return_delay_ms.clamp(0, 500),
            i32::from(self.gores_buffer != 0),
            i32::from(self.gores_hud_hammer != 0),
            i32::from(self.remove_anti != 0),
            self.remove_anti_ticks.clamp(0, 20),
            self.remove_anti_delay_ticks.clamp(5, 150),
            i32::from(self.unpred_others_in_freeze != 0),
            i32::from(self.pred_margin_in_freeze != 0),
            self.pred_margin_in_freeze_amount.clamp(0, 2000),
            i32::from(self.antiping_improved != 0),
            i32::from(self.antiping_stable_direction != 0),
            i32::from(self.antiping_negative_buffer != 0),
            self.antiping_uncertainty_scale.clamp(25, 400),
            i32::from(self.hide_join_motd != 0),
            i32::from(self.scoreboard_always_cursor != 0),
            i32::from(self.jump_height != 0),
            self.jump_height_color & 0x00FF_FFFF,
            self.jump_height_size.clamp(0, 20),
            self.jump_height_alpha.clamp(0, 100),
            i32::from(self.jump_height_ceiling_stop != 0),
            i32::from(self.jump_height_hide_no_jump != 0),
            i32::from(self.info_panel != 0),
            self.info_panel_anchor.clamp(0, 2),
            self.info_panel_offset_y.clamp(-150, 150),
            self.info_panel_width.clamp(55, 140),
            self.info_panel_fit_width.clamp(0, 2),
            self.info_panel_font_size.clamp(45, 100),
            self.info_panel_rounding.clamp(0, 10),
            self.info_panel_bg_color & 0x00FF_FFFF,
            self.info_panel_bg_alpha.clamp(0, 100),
            self.info_panel_text_color & 0x00FF_FFFF,
            self.info_panel_text_alpha.clamp(0, 100),
            self.info_panel_label_color & 0x00FF_FFFF,
            i32::from(self.info_panel_accent != 0),
            self.info_panel_accent_color & 0x00FF_FFFF,
            self.info_panel_labels.clamp(0, 2),
            i32::from(self.info_panel_icons != 0),
            i32::from(self.info_panel_dividers != 0),
            self.info_panel_compact.clamp(0, 1),
            i32::from(self.info_panel_dynamic_colors != 0),
            i32::from(self.info_panel_12h != 0),
            i32::from(self.info_panel_seconds != 0),
            i32::from(self.info_panel_timezone != 0),
            self.info_panel_timezone_format.clamp(0, 1),
            i32::from(self.info_panel_ping_ms != 0),
            i32::from(self.info_panel_pred_ms != 0),
            i32::from(self.info_panel_fps_cur != 0),
            i32::from(self.info_panel_fps_avg != 0),
            i32::from(self.info_panel_fps_max != 0),
            escape_quotes(&normalize_info_panel_order(&self.info_panel_order)),
            i32::from(self.info_panel_show_local_time != 0),
            i32::from(self.info_panel_show_race_time != 0),
            i32::from(self.info_panel_show_fps != 0),
            i32::from(self.info_panel_show_ping != 0),
            i32::from(self.info_panel_show_prediction != 0),
            i32::from(self.info_panel_show_position != 0),
            i32::from(self.info_panel_show_velocity != 0),
            i32::from(self.info_panel_show_angle != 0),
            i32::from(self.info_panel_show_zoom != 0),
            i32::from(self.frozen_tees != 0),
            self.frozen_tees_layout.clamp(0, 2),
            i32::from(self.frozen_tees_skins != 0),
            i32::from(self.frozen_tees_team_only != 0),
            self.frozen_tees_text.clamp(0, 2),
            self.frozen_tees_size.clamp(8, 27),
            self.frozen_tees_max_rows.clamp(1, 6),
            i32::from(self.outline != 0),
            i32::from(self.outline_entities != 0),
            i32::from(self.outline_solid != 0),
            self.outline_width_solid.clamp(1, 16),
            self.outline_color_solid,
            i32::from(self.outline_freeze != 0),
            self.outline_width_freeze.clamp(1, 16),
            self.outline_color_freeze,
            i32::from(self.outline_unfreeze != 0),
            self.outline_width_unfreeze.clamp(1, 16),
            self.outline_color_unfreeze,
            i32::from(self.outline_kill != 0),
            self.outline_width_kill.clamp(1, 16),
            self.outline_color_kill,
            i32::from(self.outline_tele != 0),
            self.outline_width_tele.clamp(1, 16),
            self.outline_color_tele,
            i32::from(self.rgb_tees != 0),
            i32::from(self.rgb_weapons != 0),
            i32::from(self.rgb_hook != 0),
            i32::from(self.rgb_others != 0),
            self.rgb_mode.clamp(0, 3),
            self.rgb_speed.clamp(0, 1000),
            i32::from(self.tee_tail != 0),
            i32::from(self.tee_tail_others != 0),
            i32::from(self.tee_tail_fade != 0),
            i32::from(self.tee_tail_taper != 0),
            self.tee_tail_color_mode.clamp(0, 3),
            self.tee_tail_style.clamp(0, 4),
            self.tee_tail_sparkle_density.clamp(1, 8),
            self.tee_tail_sparkle_size.clamp(50, 250),
            self.tee_tail_sparkle_spread.clamp(20, 250),
            self.tee_tail_sparkle_speed.clamp(0, 300),
            self.tee_tail_helix_count.clamp(2, 4),
            self.tee_tail_color & 0x00FF_FFFF,
            self.tee_tail_width.clamp(0, 20),
            self.tee_tail_length.clamp(5, 200),
            self.tee_tail_alpha.clamp(1, 100),
            self.bg_draw_color & 0x00FF_FFFF,
            self.bg_draw_width.clamp(1, 50),
            self.bg_draw_fade_time.clamp(0, 600),
            self.bg_draw_max_items.clamp(0, 2048),
            i32::from(self.player_indicator != 0),
            i32::from(self.player_indicator_freeze_only != 0),
            i32::from(self.player_indicator_team_only != 0),
            i32::from(self.player_indicator_hide_visible != 0),
            i32::from(self.player_indicator_tees != 0),
            self.player_indicator_radius.clamp(1, 16),
            self.player_indicator_opacity.clamp(0, 100),
            i32::from(self.player_indicator_var_dist != 0),
            self.player_indicator_offset.clamp(16, 200),
            self.player_indicator_offset_max.clamp(16, 200),
            self.player_indicator_max_dist.clamp(500, 7000),
            self.player_indicator_alive_color & 0x00FF_FFFF,
            self.player_indicator_freeze_color & 0x00FF_FFFF,
            self.player_indicator_saved_color & 0x00FF_FFFF,
            i32::from(self.player_indicator_smooth != 0),
            i32::from(self.player_indicator_trail != 0),
            i32::from(self.player_indicator_events != 0),
            i32::from(self.hammer_hit != 0),
            self.hammer_hit_style.clamp(0, 4),
            self.hammer_hit_color_mode.clamp(0, 2),
            self.hammer_hit_color & 0x00FF_FFFF,
            self.hammer_hit_size.clamp(50, 200),
            i32::from(self.detailed_votes_counts != 0),
            i32::from(self.detailed_votes_bar != 0),
        )
    }

    fn color_field_mut(&mut self, canonical: &str) -> Option<(&mut u32, bool)> {
        match canonical {
            "re_jump_height_color" => Some((&mut self.jump_height_color, false)),
            "re_info_panel_bg_color" => Some((&mut self.info_panel_bg_color, false)),
            "re_info_panel_text_color" => Some((&mut self.info_panel_text_color, false)),
            "re_info_panel_label_color" => Some((&mut self.info_panel_label_color, false)),
            "re_info_panel_accent_color" => Some((&mut self.info_panel_accent_color, false)),
            "re_outline_color_solid" => Some((&mut self.outline_color_solid, true)),
            "re_outline_color_freeze" => Some((&mut self.outline_color_freeze, true)),
            "re_outline_color_unfreeze" => Some((&mut self.outline_color_unfreeze, true)),
            "re_outline_color_kill" => Some((&mut self.outline_color_kill, true)),
            "re_outline_color_tele" => Some((&mut self.outline_color_tele, true)),
            "re_tee_tail_color" => Some((&mut self.tee_tail_color, false)),
            "re_bg_draw_color" => Some((&mut self.bg_draw_color, false)),
            "re_hammer_hit_color" => Some((&mut self.hammer_hit_color, false)),
            "re_player_indicator_alive_color" => {
                Some((&mut self.player_indicator_alive_color, false))
            }
            "re_player_indicator_freeze_color" => {
                Some((&mut self.player_indicator_freeze_color, false))
            }
            "re_player_indicator_saved_color" => {
                Some((&mut self.player_indicator_saved_color, false))
            }
            _ => None,
        }
    }
}

fn parse_color_u32(raw_value: &str, canonical: &str, has_alpha: bool) -> Result<u32, String> {
    let trimmed = raw_value.trim();
    let parsed = trimmed
        .parse::<u32>()
        .or_else(|_| trimmed.parse::<i32>().map(|v| v as u32))
        .map_err(|_| format!("expected color integer for '{canonical}'"))?;
    Ok(if has_alpha {
        parsed
    } else {
        parsed & 0x00FF_FFFF
    })
}

fn split_key_value(line: &str) -> Option<(&str, &str)> {
    let idx = line.find(char::is_whitespace)?;
    let key = &line[..idx];
    let val = line[idx..].trim();
    if key.is_empty() || val.is_empty() {
        return None;
    }
    Some((key, val))
}

fn escape_quotes(s: &str) -> String {
    s.replace('\\', "\\\\").replace('"', "\\\"")
}

fn unquote(raw: &str) -> String {
    let trimmed = raw.trim();
    let inner = trimmed
        .strip_prefix('"')
        .and_then(|s| s.strip_suffix('"'))
        .unwrap_or(trimmed);
    let mut out = String::with_capacity(inner.len());
    let mut chars = inner.chars();
    while let Some(c) = chars.next() {
        if c == '\\'
            && let Some(next) = chars.next()
        {
            out.push(next);
            continue;
        }
        out.push(c);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gores_settings_have_expected_defaults() {
        let cfg = ExtentedConfig::default();
        let serialized = cfg.to_cfg_string();
        for i in [
            ("re_gores_mode", "0"),
            ("re_gores_return_delay_ms", "0"),
            ("re_gores_buffer", "1"),
            ("re_gores_hud_hammer", "1"),
        ] {
            let (name, expected) = i;
            assert_eq!(cfg.get_value_string(name).as_deref(), Some(expected));
            let expected_line = format!("{name} {expected}");
            assert!(serialized.lines().any(|line| line == expected_line));
        }
    }

    #[test]
    fn gores_settings_save_and_load_round_trip() {
        let mut cfg = ExtentedConfig::default();
        for i in [
            ("re_gores_mode", "1"),
            ("re_gores_return_delay_ms", "237"),
            ("re_gores_buffer", "0"),
            ("re_gores_hud_hammer", "0"),
        ] {
            let (name, value) = i;
            cfg.apply_key_value(name, value)
                .expect("valid gores setting");
            assert_eq!(cfg.get_value_string(name).as_deref(), Some(value));
        }
        let serialized = cfg.to_cfg_string();
        let mut parsed = ExtentedConfig::default();
        parsed.parse_str(&serialized);
        assert_eq!(parsed, cfg);

        let directory = std::env::temp_dir().join(format!(
            "renet-extented-gores-config-{}",
            std::process::id()
        ));
        std::fs::create_dir(&directory).expect("create config test directory");
        let mut storage = Storage::default();
        assert!(storage.add_path(directory.to_str().expect("utf8 test path")));
        assert_eq!(ExtentedConfig::load(&storage), ExtentedConfig::default());
        assert!(cfg.save(&storage));
        assert_eq!(ExtentedConfig::load(&storage), cfg);
        assert_eq!(
            std::fs::read_to_string(directory.join(EXTENTED_CONFIG_FILE))
                .expect("read saved config"),
            serialized,
        );
        std::fs::remove_file(directory.join(EXTENTED_CONFIG_FILE)).expect("remove test config");
        std::fs::remove_dir(directory).expect("remove config test directory");
    }

    #[test]
    fn gores_return_delay_clamps_both_bounds() {
        let mut cfg = ExtentedConfig::default();
        for i in [
            ("-2147483648", "0"),
            ("-1", "0"),
            ("0", "0"),
            ("250", "250"),
            ("500", "500"),
            ("501", "500"),
            ("2147483647", "500"),
        ] {
            let (raw, expected) = i;
            cfg.apply_key_value("re_gores_return_delay_ms", raw)
                .expect("integer delay");
            assert_eq!(
                cfg.get_value_string("re_gores_return_delay_ms").as_deref(),
                Some(expected),
            );
        }
    }

    #[test]
    fn gores_boolean_settings_normalize_integers() {
        let mut cfg = ExtentedConfig::default();
        for i in ["re_gores_mode", "re_gores_buffer", "re_gores_hud_hammer"] {
            let name = i;
            for i in [("0", "0"), ("1", "1"), ("-1", "1"), ("2", "1")] {
                let (raw, expected) = i;
                cfg.apply_key_value(name, raw).expect("integer boolean");
                assert_eq!(cfg.get_value_string(name).as_deref(), Some(expected));
            }
        }
    }

    #[test]
    fn gores_settings_reject_invalid_input_without_mutation() {
        let mut cfg = ExtentedConfig::default();
        for i in [
            "re_gores_mode",
            "re_gores_return_delay_ms",
            "re_gores_buffer",
            "re_gores_hud_hammer",
        ] {
            let name = i;
            cfg.apply_key_value(name, "1").expect("valid gores setting");
            let before = cfg.clone();
            for i in ["", "abc", "1.5", "2147483648", "-2147483649"] {
                let raw = i;
                assert!(cfg.apply_key_value(name, raw).is_err());
                assert_eq!(cfg, before);
                cfg.parse_str(&format!("{name} {raw}"));
                assert_eq!(cfg, before);
            }
        }
    }

    #[test]
    fn jump_height_defaults_disabled_and_round_trips() {
        assert_eq!(ExtentedConfig::default().jump_height, 0);
        for i in [0, 1] {
            let cfg = ExtentedConfig {
                jump_height: i,
                jump_height_color: 65407,
                jump_height_size: 4,
                jump_height_alpha: 60,
                jump_height_ceiling_stop: 1,
                jump_height_hide_no_jump: 0,
                ..ExtentedConfig::default()
            };
            let mut parsed = ExtentedConfig::default();
            parsed.parse_str(&cfg.to_cfg_string());
            assert_eq!(parsed, cfg);
        }
    }

    #[test]
    fn info_panel_defaults_disabled_and_round_trips() {
        let def = ExtentedConfig::default();
        assert_eq!(def.info_panel, 0);
        assert_eq!(def.info_panel_accent, 0);
        assert_eq!(def.info_panel_icons, 1);
        assert_eq!(def.info_panel_dividers, 0);
        assert_eq!(def.info_panel_compact, 1);
        assert_eq!(def.info_panel_fit_width, 1);
        assert_eq!(def.info_panel_timezone, 0);
        assert_eq!(def.info_panel_timezone_format, 0);
        assert_eq!(def.info_panel_ping_ms, 1);
        assert_eq!(def.info_panel_pred_ms, 1);
        assert_eq!(def.info_panel_fps_cur, 1);
        assert_eq!(def.info_panel_fps_avg, 0);
        assert_eq!(def.info_panel_fps_max, 0);
        assert_eq!(def.info_panel_order, DEFAULT_INFO_PANEL_ORDER);

        let cfg = ExtentedConfig {
            info_panel: 1,
            info_panel_anchor: 2,
            info_panel_offset_y: -35,
            info_panel_width: 96,
            info_panel_fit_width: 2,
            info_panel_font_size: 72,
            info_panel_rounding: 8,
            info_panel_bg_color: 123_456,
            info_panel_bg_alpha: 75,
            info_panel_text_color: 65_535,
            info_panel_text_alpha: 90,
            info_panel_label_color: 333_333,
            info_panel_accent: 1,
            info_panel_accent_color: 444_444,
            info_panel_labels: 2,
            info_panel_icons: 0,
            info_panel_dividers: 0,
            info_panel_compact: 1,
            info_panel_dynamic_colors: 0,
            info_panel_12h: 1,
            info_panel_seconds: 1,
            info_panel_timezone: 1,
            info_panel_timezone_format: 1,
            info_panel_ping_ms: 0,
            info_panel_pred_ms: 0,
            info_panel_fps_cur: 0,
            info_panel_fps_avg: 1,
            info_panel_fps_max: 1,
            info_panel_order: "pfrlcvazd".to_owned(),
            info_panel_show_local_time: 0,
            info_panel_show_race_time: 1,
            info_panel_show_fps: 1,
            info_panel_show_ping: 1,
            info_panel_show_prediction: 1,
            info_panel_show_position: 0,
            info_panel_show_velocity: 1,
            info_panel_show_angle: 0,
            info_panel_show_zoom: 1,
            ..ExtentedConfig::default()
        };
        let mut parsed = ExtentedConfig::default();
        parsed.parse_str(&cfg.to_cfg_string());
        assert_eq!(parsed, cfg);

        let mut clamped = ExtentedConfig::default();
        clamped.parse_str(
            "re_info_panel_anchor 9\nre_info_panel_offset_y -999\nre_info_panel_width 10\nre_info_panel_font_size 500\nre_info_panel_order \"z p ? z\"\n",
        );
        assert_eq!(clamped.info_panel_anchor, 2);
        assert_eq!(clamped.info_panel_offset_y, -150);
        assert_eq!(clamped.info_panel_width, 55);
        assert_eq!(clamped.info_panel_font_size, 100);
        assert_eq!(clamped.info_panel_order, "zplrfdcva");
    }

    #[test]
    fn round_trip_and_clamping() {
        let cfg = ExtentedConfig {
            custom_font: "Inter 24pt SemiBold".to_owned(),
            font_size: 115,
            hammer_mode: 2,
            emote_wheel_anim_ms: 150,
            emote_wheel_anim_mode: 1,
            emote_wheel_hover_scale: 0,
            emote_wheel_hover_anim_ms: 120,
            nameplate_ping_circle: 1,
            nameplate_ping_position: 1,
            nameplate_ping_style: 2,
            nameplate_country: 1,
            white_feet: 1,
            fast_input: 1,
            fast_input_amount: 32,
            fast_input_others: 1,
            fast_input_repredict_hook: 1,
            gores_mode: 1,
            gores_return_delay_ms: 250,
            gores_buffer: 0,
            gores_hud_hammer: 0,
            remove_anti: 1,
            remove_anti_ticks: 8,
            remove_anti_delay_ticks: 40,
            unpred_others_in_freeze: 1,
            pred_margin_in_freeze: 1,
            pred_margin_in_freeze_amount: 25,
            antiping_improved: 1,
            antiping_stable_direction: 0,
            antiping_negative_buffer: 1,
            antiping_uncertainty_scale: 210,
            hide_join_motd: 1,
            scoreboard_always_cursor: 1,
            jump_height: 1,
            jump_height_color: 65407,
            jump_height_size: 4,
            jump_height_alpha: 60,
            jump_height_ceiling_stop: 1,
            jump_height_hide_no_jump: 0,
            ..ExtentedConfig::default()
        };
        let serialized = cfg.to_cfg_string();
        let mut parsed = ExtentedConfig::default();
        parsed.parse_str(&serialized);
        assert_eq!(parsed, cfg);

        let mut clamped = ExtentedConfig::default();
        clamped.parse_str(
            "ext_font_size 250\nre_hammer_mode 99\nre_emote_wheel_anim_ms -5\next_emote_wheel_anim_mode 9\nre_emote_wheel_hover_scale 0\nre_emote_wheel_hover_anim_ms 2000\nre_nameplate_ping_position 9\nre_nameplate_ping_style -2\nre_white_feet 42\nunknown 1\n",
        );
        assert_eq!(clamped.font_size, 150);
        assert_eq!(clamped.hammer_mode, 2);
        assert_eq!(clamped.emote_wheel_anim_ms, 0);
        assert_eq!(clamped.emote_wheel_anim_mode, 1);
        assert_eq!(clamped.emote_wheel_hover_scale, 0);
        assert_eq!(clamped.emote_wheel_hover_anim_ms, 1000);
        assert_eq!(clamped.nameplate_ping_position, 1);
        assert_eq!(clamped.nameplate_ping_style, 0);
        assert_eq!(clamped.white_feet, 1);

        assert!(clamped.apply_key_value("re_fast_input_amount", "999").is_ok());
        assert_eq!(clamped.fast_input_amount, 100);
        assert!(clamped.apply_key_value("re_fast_input", "abc").is_err());
    }

    #[test]
    fn tclient_visuals_defaults_and_round_trip() {
        let def = ExtentedConfig::default();
        assert_eq!(def.frozen_tees, 0);
        assert_eq!(def.frozen_tees_layout, 0);
        assert_eq!(def.frozen_tees_skins, 1);
        assert_eq!(def.frozen_tees_team_only, 0);
        assert_eq!(def.frozen_tees_text, 0);
        assert_eq!(def.frozen_tees_size, 15);
        assert_eq!(def.frozen_tees_max_rows, 1);
        assert_eq!(def.outline, 0);
        assert_eq!(def.outline_color_solid, DEFAULT_OUTLINE_COLOR_PACKED);
        assert_eq!(def.rgb_tees, 0);
        assert_eq!(def.rgb_speed, 100);
        assert_eq!(def.tee_tail, 0);
        assert_eq!(def.bg_draw_width, 5);
        assert_eq!(def.player_indicator, 0);

        let cfg = ExtentedConfig {
            frozen_tees: 1,
            frozen_tees_layout: 2,
            frozen_tees_skins: 0,
            frozen_tees_team_only: 1,
            frozen_tees_text: 2,
            frozen_tees_size: 20,
            frozen_tees_max_rows: 4,
            outline: 1,
            outline_entities: 1,
            outline_solid: 1,
            outline_width_solid: 6,
            outline_color_solid: 0x8011_2233,
            outline_freeze: 1,
            outline_width_freeze: 4,
            outline_color_freeze: 0x4022_3344,
            outline_unfreeze: 1,
            outline_width_unfreeze: 3,
            outline_color_unfreeze: 0xAA33_4455,
            outline_kill: 1,
            outline_width_kill: 5,
            outline_color_kill: 0xCC44_5566,
            outline_tele: 1,
            outline_width_tele: 7,
            outline_color_tele: 0xFF55_6677,
            rgb_tees: 1,
            rgb_weapons: 1,
            rgb_hook: 1,
            rgb_others: 1,
            rgb_mode: 3,
            rgb_speed: 250,
            tee_tail: 1,
            tee_tail_others: 0,
            tee_tail_fade: 1,
            tee_tail_taper: 0,
            tee_tail_color_mode: 2,
            tee_tail_style: 3,
            tee_tail_sparkle_density: 6,
            tee_tail_sparkle_size: 140,
            tee_tail_sparkle_spread: 180,
            tee_tail_sparkle_speed: 150,
            tee_tail_helix_count: 4,
            tee_tail_color: 123_456,
            tee_tail_width: 18,
            tee_tail_length: 80,
            tee_tail_alpha: 65,
            bg_draw_color: 654_321,
            bg_draw_width: 12,
            bg_draw_fade_time: 15,
            bg_draw_max_items: 256,
            player_indicator: 1,
            player_indicator_freeze_only: 1,
            player_indicator_team_only: 1,
            player_indicator_hide_visible: 1,
            player_indicator_tees: 1,
            player_indicator_radius: 10,
            player_indicator_opacity: 75,
            player_indicator_var_dist: 1,
            player_indicator_offset: 60,
            player_indicator_offset_max: 150,
            player_indicator_max_dist: 3500,
            player_indicator_alive_color: 111_111,
            player_indicator_freeze_color: 222_222,
            player_indicator_saved_color: 333_333,
            player_indicator_smooth: 0,
            player_indicator_trail: 1,
            player_indicator_events: 0,
            hammer_hit: 1,
            hammer_hit_style: 3,
            hammer_hit_color_mode: 2,
            hammer_hit_color: 444_555,
            hammer_hit_size: 145,
            detailed_votes_counts: 1,
            detailed_votes_bar: 1,
            ..ExtentedConfig::default()
        };
        let mut parsed = ExtentedConfig::default();
        parsed.parse_str(&cfg.to_cfg_string());
        assert_eq!(parsed, cfg);

        let mut clamped = ExtentedConfig::default();
        clamped.parse_str(
            "re_frozen_tees_layout 9\nre_frozen_tees_size 2\nre_frozen_tees_max_rows 99\nre_outline_width_solid 50\nre_rgb_speed 9999\nre_tee_tail_length 0\nre_tee_tail_style 99\nre_tee_tail_sparkle_density 99\nre_tee_tail_helix_count 9\nre_bg_draw_max_items 99999\nre_player_indicator_max_dist 99999\nre_hammer_hit_style 99\nre_hammer_hit_color_mode 9\nre_hammer_hit_size 999\n",
        );
        assert_eq!(clamped.frozen_tees_layout, 2);
        assert_eq!(clamped.frozen_tees_size, 8);
        assert_eq!(clamped.frozen_tees_max_rows, 6);
        assert_eq!(clamped.outline_width_solid, 16);
        assert_eq!(clamped.rgb_speed, 1000);
        assert_eq!(clamped.tee_tail_length, 5);
        assert_eq!(clamped.tee_tail_style, 4);
        assert_eq!(clamped.tee_tail_sparkle_density, 8);
        assert_eq!(clamped.tee_tail_helix_count, 4);
        assert_eq!(clamped.bg_draw_max_items, 2048);
        assert_eq!(clamped.player_indicator_max_dist, 7000);
        assert_eq!(clamped.hammer_hit_style, 4);
        assert_eq!(clamped.hammer_hit_color_mode, 2);
        assert_eq!(clamped.hammer_hit_size, 200);
    }
}
