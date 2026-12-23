//! Custom visual and gameplay feature modules for ReNet Extented.

pub mod anti_latency;
pub mod antiping_smoothing;
pub mod emote_wheel;
pub mod fast_input;
pub mod fonts;
pub mod gores;
mod gores_prediction;
pub mod hammer;
pub mod jump_height;

pub use anti_latency::{
    compute_freeze_pos, effective_prediction_margin, freeze_mix_amount, smooth_freeze_tick,
    smooth_freeze_tick_at_freq,
};
pub use antiping_smoothing::{ImprovedAntiPingClientState, update_improved_antiping_client};
pub use emote_wheel::{
    EMOTE_WHEEL_ANIM_ONE_BY_ONE, EMOTE_WHEEL_ANIM_STANDARD, EMOTE_WHEEL_NUM_EMOTICONS,
    EMOTE_WHEEL_NUM_EYES, EmoteWheelAnimator, EmoteWheelFrame,
};
pub use fast_input::{
    FastInputState, compute_fast_input_pos, dummy_fast_input, fast_input_subtick,
    fast_input_ticks_ceil,
};
pub use fonts::discover_extra_font_files;
pub use hammer::{HammerPose, HammerPoseInput, compute_hammer_pose};
pub use jump_height::{
    DEFAULT_JUMP_HEIGHT_COLOR, DEFAULT_JUMP_HEIGHT_RGBA, compute_jump_apex_y, jump_line_width,
};
