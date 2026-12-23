//! Declarative `re_*` console command and setting registry for ReNet Extented.

use std::fmt::Write;

/// Allowed value domain for an extended setting or console command.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CommandValueKind {
    Bool,
    Int {
        min: i32,
        max: i32,
        unit: &'static str,
    },
    Choice {
        choices: &'static [&'static str],
    },
    Color,
    Text,
}

/// Specification of a `re_*` extended setting exposed to console and UI tooltips.
#[derive(Clone, Copy, Debug)]
pub struct ExtCommandSpec {
    pub name: &'static str,
    pub legacy_name: &'static str,
    pub kind: CommandValueKind,
    pub help: &'static str,
}

/// Tooltip descriptor required by every UI widget in `renet-extented`.
#[derive(Clone, Copy, Debug)]
pub struct CommandHint<'a> {
    pub name: &'a str,
    pub kind: CommandValueKind,
}

impl<'a> CommandHint<'a> {
    /// Creates an explicit tooltip hint descriptor for a console command.
    pub const fn new(name: &'a str, kind: CommandValueKind) -> Self {
        Self { name, kind }
    }
}

impl From<&'static ExtCommandSpec> for CommandHint<'static> {
    fn from(spec: &'static ExtCommandSpec) -> Self {
        Self {
            name: spec.name,
            kind: spec.kind,
        }
    }
}

impl ExtCommandSpec {
    /// Returns the `Console::register` parameter format string.
    pub fn console_params(&self) -> &'static str {
        match self.kind {
            CommandValueKind::Bool => "?i[0|1]",
            CommandValueKind::Int { .. }
            | CommandValueKind::Choice { .. }
            | CommandValueKind::Color => "?i[value]",
            CommandValueKind::Text => "?r[value]",
        }
    }
}

/// Formats a localized hover tooltip showing the console command and valid input.
pub fn format_command_tooltip(hint: CommandHint<'_>, localize: impl Fn(&str) -> String) -> String {
    let mut out = format!("{}: {}", localize("Command"), hint.name);
    match hint.kind {
        CommandValueKind::Bool => {
            let _ = write!(out, "\n{}: 0 / 1", localize("Input"));
        }
        CommandValueKind::Int { min, max, unit } => {
            let _ = write!(out, "\n{}: {}..{}", localize("Range"), min, max);
            if !unit.is_empty() {
                let _ = write!(out, " {unit}");
            }
        }
        CommandValueKind::Choice { choices } => {
            let _ = write!(out, "\n{}: ", localize("Options"));
            for (i, label) in choices.iter().enumerate() {
                if i > 0 {
                    out.push_str(", ");
                }
                let _ = write!(out, "{}: {}", i, localize(label));
            }
        }
        CommandValueKind::Color => {
            let _ = write!(out, "\n{}: <packed-hsl>", localize("Input"));
        }
        CommandValueKind::Text => {
            let _ = write!(out, "\n{}: <{}>", localize("Input"), localize("text"));
        }
    }
    out
}

/// Formats a short English domain summary for console output.
pub fn format_console_domain(kind: CommandValueKind) -> String {
    match kind {
        CommandValueKind::Bool => "0 / 1".to_owned(),
        CommandValueKind::Int { min, max, unit } => {
            if unit.is_empty() {
                format!("{min}..{max}")
            } else {
                format!("{min}..{max} {unit}")
            }
        }
        CommandValueKind::Choice { choices } => {
            let mut out = String::new();
            for (i, label) in choices.iter().enumerate() {
                if i > 0 {
                    out.push_str(", ");
                }
                let _ = write!(out, "{i}: {label}");
            }
            out
        }
        CommandValueKind::Color => "<packed-hsl>".to_owned(),
        CommandValueKind::Text => "<text>".to_owned(),
    }
}

pub const CMD_CUSTOM_FONT: ExtCommandSpec = ExtCommandSpec {
    name: "re_custom_font",
    legacy_name: "ext_custom_font",
    kind: CommandValueKind::Text,
    help: "Custom UI font face name",
};
pub const CMD_FONT_SIZE: ExtCommandSpec = ExtCommandSpec {
    name: "re_font_size",
    legacy_name: "ext_font_size",
    kind: CommandValueKind::Int {
        min: 70,
        max: 150,
        unit: "%",
    },
    help: "UI font scale percentage",
};
pub const CMD_HAMMER_MODE: ExtCommandSpec = ExtCommandSpec {
    name: "re_hammer_mode",
    legacy_name: "ext_hammer_mode",
    kind: CommandValueKind::Choice {
        choices: &["Normal", "Rotate with cursor", "Rotate with cursor like gun"],
    },
    help: "Hammer rendering mode",
};
pub const CMD_EMOTE_WHEEL_ANIM_MS: ExtCommandSpec = ExtCommandSpec {
    name: "re_emote_wheel_anim_ms",
    legacy_name: "ext_emote_wheel_anim_ms",
    kind: CommandValueKind::Int {
        min: 0,
        max: 1000,
        unit: "ms",
    },
    help: "Emote wheel animation duration in ms (0 disables)",
};
pub const CMD_EMOTE_WHEEL_ANIM_MODE: ExtCommandSpec = ExtCommandSpec {
    name: "re_emote_wheel_anim_mode",
    legacy_name: "ext_emote_wheel_anim_mode",
    kind: CommandValueKind::Choice {
        choices: &["Standard", "One by one"],
    },
    help: "Emote wheel opening animation style",
};
pub const CMD_EMOTE_WHEEL_HOVER_SCALE: ExtCommandSpec = ExtCommandSpec {
    name: "re_emote_wheel_hover_scale",
    legacy_name: "ext_emote_wheel_hover_scale",
    kind: CommandValueKind::Bool,
    help: "Enlarge hovered emote wheel icon",
};
pub const CMD_NAMEPLATE_PING_CIRCLE: ExtCommandSpec = ExtCommandSpec {
    name: "re_nameplate_ping_circle",
    legacy_name: "ext_nameplate_ping_circle",
    kind: CommandValueKind::Bool,
    help: "Show ping indicator circle next to player names",
};
pub const CMD_NAMEPLATE_COUNTRY: ExtCommandSpec = ExtCommandSpec {
    name: "re_nameplate_country",
    legacy_name: "ext_nameplate_country",
    kind: CommandValueKind::Bool,
    help: "Show country flag next to player names",
};
pub const CMD_WHITE_FEET: ExtCommandSpec = ExtCommandSpec {
    name: "re_white_feet",
    legacy_name: "ext_white_feet",
    kind: CommandValueKind::Bool,
    help: "Use white feet texture variant for custom-colored tees",
};
pub const CMD_FAST_INPUT: ExtCommandSpec = ExtCommandSpec {
    name: "re_fast_input",
    legacy_name: "ext_fast_input",
    kind: CommandValueKind::Bool,
    help: "Enable fast input prediction to reduce visual delay",
};
pub const CMD_FAST_INPUT_AMOUNT: ExtCommandSpec = ExtCommandSpec {
    name: "re_fast_input_amount",
    legacy_name: "ext_fast_input_amount",
    kind: CommandValueKind::Int {
        min: 1,
        max: 100,
        unit: "ms",
    },
    help: "Fast input lookahead window in milliseconds",
};
pub const CMD_FAST_INPUT_OTHERS: ExtCommandSpec = ExtCommandSpec {
    name: "re_fast_input_others",
    legacy_name: "ext_fast_input_others",
    kind: CommandValueKind::Bool,
    help: "Apply fast input lookahead to other players",
};
pub const CMD_FAST_INPUT_REPREDICT_HOOK: ExtCommandSpec = ExtCommandSpec {
    name: "re_fast_input_repredict_hook",
    legacy_name: "ext_fast_input_repredict_hook",
    kind: CommandValueKind::Bool,
    help: "Repredict on mid-tick hook aim change (may lag)",
};
pub const CMD_GORES_MODE: ExtCommandSpec = ExtCommandSpec {
    name: "re_gores_mode",
    legacy_name: "re_gores_mode",
    kind: CommandValueKind::Bool,
    help: "Enable Gores mode",
};
pub const CMD_GORES_RETURN_DELAY_MS: ExtCommandSpec = ExtCommandSpec {
    name: "re_gores_return_delay_ms",
    legacy_name: "re_gores_return_delay_ms",
    kind: CommandValueKind::Int {
        min: 0,
        max: 500,
        unit: "ms",
    },
    help: "Extra delay in milliseconds after the actual hammer reload completes before returning to the previous weapon",
};
pub const CMD_GORES_BUFFER: ExtCommandSpec = ExtCommandSpec {
    name: "re_gores_buffer",
    legacy_name: "re_gores_buffer",
    kind: CommandValueKind::Bool,
    help: "Buffer the next hammer hit during reload (0 discards extra clicks, but keeps the initial switch-and-hit click)",
};
pub const CMD_GORES_HUD_HAMMER: ExtCommandSpec = ExtCommandSpec {
    name: "re_gores_hud_hammer",
    legacy_name: "re_gores_hud_hammer",
    kind: CommandValueKind::Bool,
    help: "Keep the virtual hammer highlighted in the HUD (0 shows the actual weapon, including hammer during attack and reload)",
};
pub const CMD_REMOVE_ANTI: ExtCommandSpec = ExtCommandSpec {
    name: "re_remove_anti",
    legacy_name: "ext_remove_anti",
    kind: CommandValueKind::Bool,
    help: "Smoothly remove prediction and antiping while frozen",
};
pub const CMD_REMOVE_ANTI_TICKS: ExtCommandSpec = ExtCommandSpec {
    name: "re_remove_anti_ticks",
    legacy_name: "ext_remove_anti_ticks",
    kind: CommandValueKind::Int {
        min: 0,
        max: 20,
        unit: "ticks (20ms/tick)",
    },
    help: "Freeze ticks before disabling prediction",
};
pub const CMD_REMOVE_ANTI_DELAY_TICKS: ExtCommandSpec = ExtCommandSpec {
    name: "re_remove_anti_delay_ticks",
    legacy_name: "ext_remove_anti_delay_ticks",
    kind: CommandValueKind::Int {
        min: 5,
        max: 150,
        unit: "ticks (20ms/tick)",
    },
    help: "Freeze transition duration in ticks",
};
pub const CMD_UNPRED_OTHERS_IN_FREEZE: ExtCommandSpec = ExtCommandSpec {
    name: "re_unpred_others_in_freeze",
    legacy_name: "ext_unpred_others_in_freeze",
    kind: CommandValueKind::Bool,
    help: "Render other players unpredicted while you are frozen",
};
pub const CMD_PRED_MARGIN_IN_FREEZE: ExtCommandSpec = ExtCommandSpec {
    name: "re_pred_margin_in_freeze",
    legacy_name: "ext_pred_margin_in_freeze",
    kind: CommandValueKind::Bool,
    help: "Override prediction margin while frozen",
};
pub const CMD_PRED_MARGIN_IN_FREEZE_AMOUNT: ExtCommandSpec = ExtCommandSpec {
    name: "re_pred_margin_in_freeze_amount",
    legacy_name: "ext_pred_margin_in_freeze_amount",
    kind: CommandValueKind::Int {
        min: 0,
        max: 2000,
        unit: "ms",
    },
    help: "Prediction margin in milliseconds while frozen",
};
pub const CMD_ANTIPING_IMPROVED: ExtCommandSpec = ExtCommandSpec {
    name: "re_antiping_improved",
    legacy_name: "ext_antiping_improved",
    kind: CommandValueKind::Bool,
    help: "Use improved antiping directional smoothing algorithm",
};
pub const CMD_ANTIPING_STABLE_DIRECTION: ExtCommandSpec = ExtCommandSpec {
    name: "re_antiping_stable_direction",
    legacy_name: "ext_antiping_stable_direction",
    kind: CommandValueKind::Bool,
    help: "Trust stable movement direction in antiping smoothing",
};
pub const CMD_ANTIPING_NEGATIVE_BUFFER: ExtCommandSpec = ExtCommandSpec {
    name: "re_antiping_negative_buffer",
    legacy_name: "ext_antiping_negative_buffer",
    kind: CommandValueKind::Bool,
    help: "Remember movement instability for longer",
};
pub const CMD_ANTIPING_UNCERTAINTY_SCALE: ExtCommandSpec = ExtCommandSpec {
    name: "re_antiping_uncertainty_scale",
    legacy_name: "ext_antiping_uncertainty_scale",
    kind: CommandValueKind::Int {
        min: 25,
        max: 400,
        unit: "%",
    },
    help: "Uncertainty decay duration scale percentage",
};
pub const CMD_HIDE_JOIN_MOTD: ExtCommandSpec = ExtCommandSpec {
    name: "re_hide_join_motd",
    legacy_name: "re_hide_join_motd",
    kind: CommandValueKind::Bool,
    help: "Hide server MOTD popup on join",
};
pub const CMD_SCOREBOARD_ALWAYS_CURSOR: ExtCommandSpec = ExtCommandSpec {
    name: "re_scoreboard_always_cursor",
    legacy_name: "re_scoreboard_always_cursor",
    kind: CommandValueKind::Bool,
    help: "Automatically unlock cursor when opening scoreboard",
};
pub const CMD_JUMP_HEIGHT: ExtCommandSpec = ExtCommandSpec {
    name: "re_jump_height",
    legacy_name: "re_jump_height",
    kind: CommandValueKind::Bool,
    help: "Draw a vertical line showing maximum jump height",
};
pub const CMD_JUMP_HEIGHT_COLOR: ExtCommandSpec = ExtCommandSpec {
    name: "re_jump_height_color",
    legacy_name: "re_jump_height_color",
    kind: CommandValueKind::Color,
    help: "Color of the jump height line (packed HSLA)",
};
pub const CMD_JUMP_HEIGHT_SIZE: ExtCommandSpec = ExtCommandSpec {
    name: "re_jump_height_size",
    legacy_name: "re_jump_height_size",
    kind: CommandValueKind::Int {
        min: 0,
        max: 20,
        unit: "",
    },
    help: "Thickness of the jump height line",
};
pub const CMD_JUMP_HEIGHT_ALPHA: ExtCommandSpec = ExtCommandSpec {
    name: "re_jump_height_alpha",
    legacy_name: "re_jump_height_alpha",
    kind: CommandValueKind::Int {
        min: 0,
        max: 100,
        unit: "%",
    },
    help: "Opacity of the jump height line",
};
pub const CMD_JUMP_HEIGHT_CEILING_STOP: ExtCommandSpec = ExtCommandSpec {
    name: "re_jump_height_ceiling_stop",
    legacy_name: "re_jump_height_ceiling_stop",
    kind: CommandValueKind::Bool,
    help: "Stop jump height indicator at solid ceilings",
};
pub const CMD_JUMP_HEIGHT_HIDE_NO_JUMP: ExtCommandSpec = ExtCommandSpec {
    name: "re_jump_height_hide_no_jump",
    legacy_name: "re_jump_height_hide_no_jump",
    kind: CommandValueKind::Bool,
    help: "Hide jump height indicator when air jump is unavailable",
};

/// Hold-to-show stroke console command name for the jump height indicator.
pub const CMD_JUMP_HEIGHT_HOLD_NAME: &str = "+re_jump_height";

/// All extended commands registered into `Console` during client startup.
pub const EXTENTED_COMMANDS: &[ExtCommandSpec] = &[
    CMD_CUSTOM_FONT,
    CMD_FONT_SIZE,
    CMD_HAMMER_MODE,
    CMD_EMOTE_WHEEL_ANIM_MS,
    CMD_EMOTE_WHEEL_ANIM_MODE,
    CMD_EMOTE_WHEEL_HOVER_SCALE,
    CMD_NAMEPLATE_PING_CIRCLE,
    CMD_NAMEPLATE_COUNTRY,
    CMD_WHITE_FEET,
    CMD_FAST_INPUT,
    CMD_FAST_INPUT_AMOUNT,
    CMD_FAST_INPUT_OTHERS,
    CMD_FAST_INPUT_REPREDICT_HOOK,
    CMD_GORES_MODE,
    CMD_GORES_RETURN_DELAY_MS,
    CMD_GORES_BUFFER,
    CMD_GORES_HUD_HAMMER,
    CMD_REMOVE_ANTI,
    CMD_REMOVE_ANTI_TICKS,
    CMD_REMOVE_ANTI_DELAY_TICKS,
    CMD_UNPRED_OTHERS_IN_FREEZE,
    CMD_PRED_MARGIN_IN_FREEZE,
    CMD_PRED_MARGIN_IN_FREEZE_AMOUNT,
    CMD_ANTIPING_IMPROVED,
    CMD_ANTIPING_STABLE_DIRECTION,
    CMD_ANTIPING_NEGATIVE_BUFFER,
    CMD_ANTIPING_UNCERTAINTY_SCALE,
    CMD_HIDE_JOIN_MOTD,
    CMD_SCOREBOARD_ALWAYS_CURSOR,
    CMD_JUMP_HEIGHT,
    CMD_JUMP_HEIGHT_COLOR,
    CMD_JUMP_HEIGHT_SIZE,
    CMD_JUMP_HEIGHT_ALPHA,
    CMD_JUMP_HEIGHT_CEILING_STOP,
    CMD_JUMP_HEIGHT_HIDE_NO_JUMP,
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gores_commands_have_expected_domains() {
        for i in [
            ("re_gores_mode", CommandValueKind::Bool, "?i[0|1]", "0 / 1"),
            (
                "re_gores_return_delay_ms",
                CommandValueKind::Int {
                    min: 0,
                    max: 500,
                    unit: "ms",
                },
                "?i[value]",
                "0..500 ms",
            ),
            (
                "re_gores_buffer",
                CommandValueKind::Bool,
                "?i[0|1]",
                "0 / 1",
            ),
            (
                "re_gores_hud_hammer",
                CommandValueKind::Bool,
                "?i[0|1]",
                "0 / 1",
            ),
        ] {
            let (name, kind, params, domain) = i;
            let command = EXTENTED_COMMANDS
                .iter()
                .find(|command| command.name == name)
                .expect("registered gores setting");
            assert_eq!(command.legacy_name, name);
            assert_eq!(command.kind, kind);
            assert_eq!(command.console_params(), params);
            assert_eq!(format_console_domain(command.kind), domain);
            let tooltip = format_command_tooltip(command.into(), str::to_owned);
            assert!(tooltip.contains(name));
            assert!(tooltip.contains(domain));
        }
    }

    #[test]
    fn all_extended_commands_enforce_re_prefix_and_unique_names() {
        let mut seen = std::collections::HashSet::new();
        for cmd in EXTENTED_COMMANDS {
            assert!(
                cmd.name.starts_with("re_"),
                "command '{}' must start with re_",
                cmd.name
            );
            assert!(seen.insert(cmd.name), "duplicate command '{}'", cmd.name);
        }
    }

    #[test]
    fn tooltip_formats_all_widget_kinds() {
        let loc = |s: &str| s.to_owned();
        let bool_tip = format_command_tooltip((&CMD_FAST_INPUT).into(), loc);
        assert!(bool_tip.contains("re_fast_input"));
        assert!(bool_tip.contains("0 / 1"));

        let range_tip = format_command_tooltip((&CMD_FAST_INPUT_AMOUNT).into(), loc);
        assert!(range_tip.contains("1..100 ms"));

        let choice_tip = format_command_tooltip((&CMD_HAMMER_MODE).into(), loc);
        assert!(choice_tip.contains("0: Normal"));
        assert!(choice_tip.contains("2: Rotate with cursor like gun"));

        let text_tip = format_command_tooltip((&CMD_CUSTOM_FONT).into(), loc);
        assert!(text_tip.contains("<text>"));
    }
}
