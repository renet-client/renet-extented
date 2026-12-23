//! Persistent extended configuration stored in `settings_extented.cfg`.

use std::io::Write;

use renet_engine::storage::{IOFLAG_WRITE, Storage, TYPE_ALL, TYPE_SAVE};

use crate::commands::EXTENTED_COMMANDS;
use crate::features::DEFAULT_JUMP_HEIGHT_COLOR;

pub const EXTENTED_CONFIG_FILE: &str = "settings_extented.cfg";
pub const DEFAULT_CUSTOM_FONT: &str = "DejaVu Sans";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ExtentedConfig {
    pub custom_font: String,
    pub font_size: i32,
    pub hammer_mode: i32,
    pub emote_wheel_anim_ms: i32,
    pub emote_wheel_anim_mode: i32,
    pub emote_wheel_hover_scale: i32,
    pub nameplate_ping_circle: i32,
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
            nameplate_ping_circle: 0,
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

        if canonical == "re_jump_height_color" {
            let trimmed = raw_value.trim();
            let parsed = trimmed
                .parse::<u32>()
                .or_else(|_| trimmed.parse::<i32>().map(|v| v as u32))
                .map_err(|_| format!("expected color integer for '{canonical}'"))?;
            self.jump_height_color = parsed & 0x00FF_FFFF;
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
            "re_nameplate_ping_circle" => self.nameplate_ping_circle = i32::from(val != 0),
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
            "re_nameplate_ping_circle" => self.nameplate_ping_circle,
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
re_nameplate_ping_circle {}\n\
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
re_jump_height_hide_no_jump {}\n",
            escape_quotes(&self.custom_font),
            self.font_size.clamp(70, 150),
            self.hammer_mode.clamp(0, 2),
            self.emote_wheel_anim_ms.clamp(0, 1000),
            self.emote_wheel_anim_mode.clamp(0, 1),
            i32::from(self.emote_wheel_hover_scale != 0),
            i32::from(self.nameplate_ping_circle != 0),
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
        )
    }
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
    fn round_trip_and_clamping() {
        let cfg = ExtentedConfig {
            custom_font: "Inter 24pt SemiBold".to_owned(),
            font_size: 115,
            hammer_mode: 2,
            emote_wheel_anim_ms: 150,
            emote_wheel_anim_mode: 1,
            emote_wheel_hover_scale: 0,
            nameplate_ping_circle: 1,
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
        };
        let serialized = cfg.to_cfg_string();
        let mut parsed = ExtentedConfig::default();
        parsed.parse_str(&serialized);
        assert_eq!(parsed, cfg);

        let mut clamped = ExtentedConfig::default();
        clamped.parse_str(
            "ext_font_size 250\nre_hammer_mode 99\nre_emote_wheel_anim_ms -5\next_emote_wheel_anim_mode 9\nre_emote_wheel_hover_scale 0\nre_white_feet 42\nunknown 1\n",
        );
        assert_eq!(clamped.font_size, 150);
        assert_eq!(clamped.hammer_mode, 2);
        assert_eq!(clamped.emote_wheel_anim_ms, 0);
        assert_eq!(clamped.emote_wheel_anim_mode, 1);
        assert_eq!(clamped.emote_wheel_hover_scale, 0);
        assert_eq!(clamped.white_feet, 1);

        assert!(clamped.apply_key_value("re_fast_input_amount", "999").is_ok());
        assert_eq!(clamped.fast_input_amount, 100);
        assert!(clamped.apply_key_value("re_fast_input", "abc").is_err());
    }
}
