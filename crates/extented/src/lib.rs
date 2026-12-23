//! Extended client features and UI tabs built on top of ReNet.

pub mod commands;
pub mod config;
pub mod features;
pub mod ui;

pub use commands::{
    CMD_BG_DRAW_CLEAR_NAME, CMD_BG_DRAW_ERASE_NAME, CMD_BG_DRAW_HOLD_NAME,
    CMD_JUMP_HEIGHT_HOLD_NAME, CommandHint, CommandValueKind, EXTENTED_COMMANDS, ExtCommandSpec,
    format_command_tooltip, format_console_domain,
};
pub use config::{
    DEFAULT_BG_DRAW_COLOR_PACKED, DEFAULT_CUSTOM_FONT, DEFAULT_HAMMER_HIT_COLOR,
    DEFAULT_INDICATOR_ALIVE_COLOR, DEFAULT_INDICATOR_FREEZE_COLOR, DEFAULT_INDICATOR_SAVED_COLOR,
    DEFAULT_OUTLINE_COLOR_PACKED, EXTENTED_CONFIG_FILE, ExtentedConfig,
};
pub use features::{
    ALL_INFO_PANEL_ITEMS, CursorDrawMode, CursorDrawState, DEFAULT_INFO_PANEL_ACCENT_COLOR,
    DEFAULT_INFO_PANEL_BG_COLOR, DEFAULT_INFO_PANEL_BG_RGBA, DEFAULT_INFO_PANEL_LABEL_COLOR,
    DEFAULT_INFO_PANEL_ORDER, DEFAULT_INFO_PANEL_TEXT_COLOR, DEFAULT_INFO_PANEL_TEXT_RGBA,
    DEFAULT_JUMP_HEIGHT_COLOR, DEFAULT_JUMP_HEIGHT_RGBA, DetailedVoteBreakdown,
    EMOTE_WHEEL_ANIM_ONE_BY_ONE,
    EMOTE_WHEEL_ANIM_STANDARD, EMOTE_WHEEL_NUM_EMOTICONS, EMOTE_WHEEL_NUM_EYES,
    EmoteWheelAnimator, EmoteWheelFrame, FROZEN_LAYOUT_HORIZONTAL, FROZEN_LAYOUT_VERTICAL_LEFT,
    FROZEN_LAYOUT_VERTICAL_RIGHT, FROZEN_TEXT_ALIVE, FROZEN_TEXT_FROZEN, FROZEN_TEXT_OFF,
    FastInputState, FrozenHudLayout, FrozenTeeEntry, FrozenTeeSlot, HAMMER_HIT_COLOR_ATTACKER,
    HAMMER_HIT_COLOR_CUSTOM, HAMMER_HIT_COLOR_VICTIM, HAMMER_HIT_STYLE_BLACKHOLE,
    HAMMER_HIT_STYLE_MAGIC_CIRCLE, HAMMER_HIT_STYLE_NOVA, HAMMER_HIT_STYLE_PARTICLES,
    HAMMER_HIT_STYLE_SLASH, HammerHitFxTracker, HammerPose, HammerPoseInput,
    INFO_PANEL_ANCHOR_BOTTOM, INFO_PANEL_ANCHOR_CENTER, INFO_PANEL_ANCHOR_TOP,
    INFO_PANEL_COORDS_SEPARATE, INFO_PANEL_COORDS_SINGLE_LINE, INFO_PANEL_FIT_ALWAYS,
    INFO_PANEL_FIT_OFF, INFO_PANEL_FIT_WHEN_HIDDEN, INFO_PANEL_LABELS_FULL,
    INFO_PANEL_LABELS_HIDDEN, INFO_PANEL_LABELS_SHORT, INFO_PANEL_TZ_OFFSET, INFO_PANEL_TZ_UTC,
    ImprovedAntiPingClientState, InfoPanelGroup, InfoPanelIcon, InfoPanelItem, InfoPanelRow,
    InfoPanelRowLayout, InfoPanelSample, NAMEPLATE_PING_POS_LEFT, NAMEPLATE_PING_POS_RIGHT,
    NAMEPLATE_PING_SIGNAL_BARS, NAMEPLATE_PING_STYLE_CIRCLE, NAMEPLATE_PING_STYLE_NUMBERS,
    NAMEPLATE_PING_STYLE_SIGNAL, OutlineMapGrid, OutlineTileKind, PlayerIndicatorFrame,
    PlayerIndicatorSample, PlayerIndicatorTracker, RGB_MODE_DARKNESS, RGB_MODE_PULSE,
    RGB_MODE_RAINBOW, RGB_MODE_RANDOM, RgbColorAnimator, TEE_TAIL_COLOR_RGB,
    TEE_TAIL_COLOR_SOLID, TEE_TAIL_COLOR_SPEED, TEE_TAIL_COLOR_TEE, TEE_TAIL_STYLE_HELIX,
    TEE_TAIL_STYLE_NEON_GLOW, TEE_TAIL_STYLE_PLASMA_ORBS, TEE_TAIL_STYLE_SIMPLE,
    TEE_TAIL_STYLE_SPARKLE_PIXELS, TeeTailInput, TeeTailTracker, TrailNode, VOTE_BAR_BASE_HEIGHT,
    VOTE_BAR_ENHANCED_HEIGHT, build_info_panel_rows,
    camera_zoom_to_console_units, compute_fast_input_pos, compute_freeze_pos,
    compute_frozen_tees_layout, compute_hammer_pose, compute_indicator_marker,
    compute_indicator_offset, compute_info_panel_row_layout, compute_jump_apex_y,
    decode_info_panel_order, default_info_panel_accent_rgba, default_info_panel_label_rgba,
    discover_extra_font_files, draw_indicator_ring, draw_indicator_trail, dummy_fast_input,
    effective_prediction_margin, fast_input_subtick, fast_input_ticks_ceil, format_fps_value,
    format_frozen_counter, format_nameplate_ping_ms, format_utc_offset, freeze_mix_amount,
    jump_line_width, measure_info_panel_card, move_info_panel_item, nameplate_ping_signal_bars,
    normalize_info_panel_order, render_enhanced_vote_bar, render_info_panel_backdrop,
    render_info_panel_card, render_info_panel_row, render_tile_outlines, render_vote_counts_panel,
    smooth_freeze_tick, unpack_hsla_alpha_color, unpack_hsla_color,
    update_improved_antiping_client, vote_panel_height,
};
pub use ui::{ExtentedUiHost, ExtentedUiState, render_settings_extented};
