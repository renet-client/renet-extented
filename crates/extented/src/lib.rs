//! Extended client features and UI tabs built on top of ReNet.

pub mod commands;
pub mod config;
pub mod features;
pub mod ui;

pub use commands::{
    CMD_JUMP_HEIGHT_HOLD_NAME, CommandHint, CommandValueKind, EXTENTED_COMMANDS, ExtCommandSpec,
    format_command_tooltip, format_console_domain,
};
pub use config::{DEFAULT_CUSTOM_FONT, EXTENTED_CONFIG_FILE, ExtentedConfig};
pub use features::{
    DEFAULT_JUMP_HEIGHT_COLOR, DEFAULT_JUMP_HEIGHT_RGBA, EMOTE_WHEEL_ANIM_ONE_BY_ONE,
    EMOTE_WHEEL_ANIM_STANDARD, EMOTE_WHEEL_NUM_EMOTICONS, EMOTE_WHEEL_NUM_EYES, EmoteWheelAnimator,
    EmoteWheelFrame, FastInputState, HammerPose, HammerPoseInput, ImprovedAntiPingClientState,
    compute_fast_input_pos, compute_freeze_pos, compute_hammer_pose, compute_jump_apex_y,
    discover_extra_font_files, dummy_fast_input, effective_prediction_margin, fast_input_subtick,
    fast_input_ticks_ceil, freeze_mix_amount, jump_line_width, smooth_freeze_tick,
    update_improved_antiping_client,
};
pub use ui::{ExtentedUiHost, ExtentedUiState, render_settings_extented};
