//! Custom visual and gameplay feature modules for ReNet Extented.

pub mod anti_latency;
pub mod antiping_smoothing;
pub mod cursor_draw;
pub mod detailed_votes;
pub mod emote_wheel;
pub mod fast_input;
pub mod fonts;
pub mod frozen_tees;
pub mod gores;
mod gores_prediction;
pub mod hammer;
pub mod hammer_hit;
pub mod info_panel;
pub mod jump_height;
pub mod nameplates;
pub mod outlines;
pub mod player_indicator;
pub mod rgb;
pub mod tee_tail;

pub use anti_latency::{
    compute_freeze_pos, effective_prediction_margin, freeze_mix_amount, smooth_freeze_tick,
    smooth_freeze_tick_at_freq,
};
pub use antiping_smoothing::{ImprovedAntiPingClientState, update_improved_antiping_client};
pub use cursor_draw::{CursorDrawMode, CursorDrawState};
pub use detailed_votes::{
    DetailedVoteBreakdown, VOTE_BAR_BASE_HEIGHT, VOTE_BAR_ENHANCED_HEIGHT,
    render_enhanced_vote_bar, render_vote_counts_panel, vote_panel_height,
};
pub use emote_wheel::{
    EMOTE_WHEEL_ANIM_ONE_BY_ONE, EMOTE_WHEEL_ANIM_STANDARD, EMOTE_WHEEL_NUM_EMOTICONS,
    EMOTE_WHEEL_NUM_EYES, EmoteWheelAnimator, EmoteWheelFrame,
};
pub use fast_input::{
    FastInputState, compute_fast_input_pos, dummy_fast_input, fast_input_subtick,
    fast_input_ticks_ceil,
};
pub use fonts::discover_extra_font_files;
pub use frozen_tees::{
    FROZEN_LAYOUT_HORIZONTAL, FROZEN_LAYOUT_VERTICAL_LEFT, FROZEN_LAYOUT_VERTICAL_RIGHT,
    FROZEN_TEXT_ALIVE, FROZEN_TEXT_FROZEN, FROZEN_TEXT_OFF, FrozenHudLayout, FrozenTeeEntry,
    FrozenTeeSlot, compute_frozen_tees_layout, format_frozen_counter,
};
pub use hammer::{HammerPose, HammerPoseInput, compute_hammer_pose};
pub use hammer_hit::{
    HAMMER_HIT_COLOR_ATTACKER, HAMMER_HIT_COLOR_CUSTOM, HAMMER_HIT_COLOR_VICTIM,
    HAMMER_HIT_STYLE_BLACKHOLE, HAMMER_HIT_STYLE_MAGIC_CIRCLE, HAMMER_HIT_STYLE_NOVA,
    HAMMER_HIT_STYLE_PARTICLES, HAMMER_HIT_STYLE_SLASH, HammerHitFxTracker,
};
pub use info_panel::{
    ALL_INFO_PANEL_ITEMS, DEFAULT_INFO_PANEL_ACCENT_COLOR, DEFAULT_INFO_PANEL_BG_COLOR,
    DEFAULT_INFO_PANEL_BG_RGBA, DEFAULT_INFO_PANEL_LABEL_COLOR, DEFAULT_INFO_PANEL_ORDER,
    DEFAULT_INFO_PANEL_TEXT_COLOR, DEFAULT_INFO_PANEL_TEXT_RGBA, INFO_PANEL_ANCHOR_BOTTOM,
    INFO_PANEL_ANCHOR_CENTER, INFO_PANEL_ANCHOR_TOP, INFO_PANEL_COORDS_SEPARATE,
    INFO_PANEL_COORDS_SINGLE_LINE, INFO_PANEL_FIT_ALWAYS, INFO_PANEL_FIT_OFF,
    INFO_PANEL_FIT_WHEN_HIDDEN, INFO_PANEL_LABELS_FULL, INFO_PANEL_LABELS_HIDDEN,
    INFO_PANEL_LABELS_SHORT, INFO_PANEL_TZ_OFFSET, INFO_PANEL_TZ_UTC, InfoPanelGroup,
    InfoPanelIcon, InfoPanelItem, InfoPanelRow, InfoPanelRowLayout, InfoPanelSample,
    build_info_panel_rows, camera_zoom_to_console_units, compute_info_panel_row_layout,
    decode_info_panel_order, default_info_panel_accent_rgba, default_info_panel_label_rgba,
    format_fps_value, format_utc_offset, measure_info_panel_card, move_info_panel_item,
    normalize_info_panel_order, render_info_panel_backdrop, render_info_panel_card,
    render_info_panel_row, unpack_hsla_color,
};
pub use jump_height::{
    DEFAULT_JUMP_HEIGHT_COLOR, DEFAULT_JUMP_HEIGHT_RGBA, compute_jump_apex_y, jump_line_width,
};
pub use nameplates::{
    NAMEPLATE_PING_POS_LEFT, NAMEPLATE_PING_POS_RIGHT, NAMEPLATE_PING_SIGNAL_BARS,
    NAMEPLATE_PING_STYLE_CIRCLE, NAMEPLATE_PING_STYLE_NUMBERS, NAMEPLATE_PING_STYLE_SIGNAL,
    format_nameplate_ping_ms, nameplate_ping_signal_bars,
};
pub use outlines::{
    OutlineMapGrid, OutlineTileKind, render_tile_outlines, unpack_hsla_alpha_color,
};
pub use player_indicator::{
    PlayerIndicatorFrame, PlayerIndicatorSample, PlayerIndicatorTracker, compute_indicator_marker,
    compute_indicator_offset, draw_indicator_ring, draw_indicator_trail,
};
pub use rgb::{
    RGB_MODE_DARKNESS, RGB_MODE_PULSE, RGB_MODE_RAINBOW, RGB_MODE_RANDOM, RgbColorAnimator,
};
pub use tee_tail::{
    TEE_TAIL_COLOR_RGB, TEE_TAIL_COLOR_SOLID, TEE_TAIL_COLOR_SPEED, TEE_TAIL_COLOR_TEE,
    TEE_TAIL_STYLE_HELIX, TEE_TAIL_STYLE_NEON_GLOW, TEE_TAIL_STYLE_PLASMA_ORBS,
    TEE_TAIL_STYLE_SIMPLE, TEE_TAIL_STYLE_SPARKLE_PIXELS, TeeTailInput, TeeTailTracker, TrailNode,
};
