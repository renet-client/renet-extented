//! `QoL` subtab inside `Extented` settings.

use renet_graphics::Corners;
use renet_ui::{ButtonContainer, ScrollRegion, UiCtx, UiId, UiRect};

use super::widgets::{
    COLUMN_GAP, ExtDropDownState, ExtEditBoxState, ExtSliderState, ExtToggleSelectorState,
    ROW_HEIGHT, SectionBoxHelp, SectionBoxOptions, ToggleSelectorLayout, begin_section_box,
    ext_checkbox, ext_dropdown, ext_edit_box, ext_slider, ext_toggle_selector, next_row,
};
use super::{ExtentedUiHost, ExtentedUiState};
use crate::commands::{
    CMD_CHAT_ACCENT_STRIPE, CMD_CHAT_ACTIONS, CMD_CHAT_ANIM_CURSOR, CMD_CHAT_ANIM_MESSAGES,
    CMD_CHAT_ANIM_OPEN, CMD_CHAT_ANIM_TYPING, CMD_CHAT_BUBBLE_CUSTOM_OPACITY,
    CMD_CHAT_BUBBLE_GAP, CMD_CHAT_BUBBLE_OPACITY, CMD_CHAT_BUBBLE_ROUNDING,
    CMD_CHAT_COMMAND_HINTS, CMD_CHAT_FIX_LAYOUT, CMD_CHAT_HIDE_IDS, CMD_CHAT_MULTI_SELECT,
    CMD_CHAT_PLAYER_PICKER, CMD_CHAT_SCROLL, CMD_CHAT_SCROLLBAR_SIDE, CMD_CHAT_SHOW_LAYOUT,
    CMD_CHAT_STRIP_ECHO_DASH, CMD_CHAT_STRIP_SERVER_PREFIX, CMD_CHAT_TEXT_SELECT,
    CMD_CHAT_TRANSLATE_CMD,
    CMD_CHAT_TRANSLATE_INSTANT, CMD_CHAT_TRANSLATE_LIBRE_KEY, CMD_CHAT_TRANSLATE_LIBRE_URL,
    CMD_CHAT_TRANSLATE_PROVIDER, CMD_CHAT_TRANSLATE_TARGET, CMD_AUTO_SELECT_HAMMER,
    CMD_HIDE_JOIN_MOTD, CMD_SCOREBOARD_ALWAYS_CURSOR,
};
use crate::config::ExtentedConfig;
use crate::features::{
    DEFAULT_LIBRE_TRANSLATE_URL, DEFAULT_TRANSLATE_CMD, DEFAULT_TRANSLATE_TARGET,
    TRANSLATE_PROVIDER_LIBRE,
};

/// Persistent widget IDs for the `Enhanced chat` section.
pub(super) struct EnhancedChatUiState {
    pub help_button: ButtonContainer,
    pub strip_prefix_id: UiId,
    pub strip_echo_dash_id: UiId,
    pub hide_ids_id: UiId,
    pub accent_stripe_id: UiId,
    pub bubble_gap: ExtSliderState,
    pub bubble_rounding: ExtSliderState,
    pub bubble_custom_opacity_id: UiId,
    pub bubble_opacity: ExtSliderState,
    pub actions_id: UiId,
    pub text_select_id: UiId,
    pub multi_select_id: UiId,
    pub player_picker_id: UiId,
    pub command_hints_id: UiId,
    pub fix_layout_id: UiId,
    pub show_layout_id: UiId,
    pub scroll_id: UiId,
    pub scrollbar_side_toggle: ExtToggleSelectorState,
    pub anim_open_id: UiId,
    pub anim_messages_id: UiId,
    pub anim_typing_id: UiId,
    pub anim_cursor_id: UiId,
}

impl Default for EnhancedChatUiState {
    fn default() -> Self {
        Self {
            help_button: ButtonContainer::new(),
            strip_prefix_id: UiId::new_unique(),
            strip_echo_dash_id: UiId::new_unique(),
            hide_ids_id: UiId::new_unique(),
            accent_stripe_id: UiId::new_unique(),
            bubble_gap: ExtSliderState::default(),
            bubble_rounding: ExtSliderState::default(),
            bubble_custom_opacity_id: UiId::new_unique(),
            bubble_opacity: ExtSliderState::default(),
            actions_id: UiId::new_unique(),
            text_select_id: UiId::new_unique(),
            multi_select_id: UiId::new_unique(),
            player_picker_id: UiId::new_unique(),
            command_hints_id: UiId::new_unique(),
            fix_layout_id: UiId::new_unique(),
            show_layout_id: UiId::new_unique(),
            scroll_id: UiId::new_unique(),
            scrollbar_side_toggle: ExtToggleSelectorState::default(),
            anim_open_id: UiId::new_unique(),
            anim_messages_id: UiId::new_unique(),
            anim_typing_id: UiId::new_unique(),
            anim_cursor_id: UiId::new_unique(),
        }
    }
}

/// Persistent widget states for the `Enhanced chat: Translation` section.
pub(super) struct ChatTranslationUiState {
    pub help_button: ButtonContainer,
    pub provider: ExtToggleSelectorState,
    pub target_lang: ExtDropDownState,
    pub cmd_edit: ExtEditBoxState,
    pub instant_send_id: UiId,
    pub libre_url_edit: ExtEditBoxState,
    pub libre_key_edit: ExtEditBoxState,
}

impl Default for ChatTranslationUiState {
    fn default() -> Self {
        let cmd_edit = ExtEditBoxState::default();
        cmd_edit.input.set_empty_text(Some(DEFAULT_TRANSLATE_CMD));
        let libre_url_edit = ExtEditBoxState::default();
        libre_url_edit
            .input
            .set_empty_text(Some(DEFAULT_LIBRE_TRANSLATE_URL));
        let libre_key_edit = ExtEditBoxState::default();
        libre_key_edit.input.set_empty_text(Some("Optional"));
        Self {
            help_button: ButtonContainer::new(),
            provider: ExtToggleSelectorState::default(),
            target_lang: ExtDropDownState::default(),
            cmd_edit,
            instant_send_id: UiId::new_unique(),
            libre_url_edit,
            libre_key_edit,
        }
    }
}

pub(super) fn render_qol_tab(
    ui: &mut UiCtx<'_>,
    scroll: &mut ScrollRegion,
    content: UiRect,
    state: &mut ExtentedUiState,
    cfg: &mut ExtentedConfig,
    host: &mut dyn ExtentedUiHost,
) -> bool {
    let col_width = ((content.w - COLUMN_GAP) / 2.0).max(160.0);
    let (mut left, mut right) = content.v_split_left(col_width);
    right = right.v_split_left(COLUMN_GAP).1;

    let mut changed = render_misc_box(ui, scroll, &mut left, state, cfg, host);
    changed |= render_enhanced_chat_box(ui, scroll, &mut left, state, cfg, host);
    changed |= render_chat_translation_box(ui, scroll, &mut left, state, cfg, host);
    changed |= super::info_panel::render_info_panel_column(
        ui,
        scroll,
        &mut right,
        state,
        cfg,
        host,
    );
    changed
}

fn render_misc_box(
    ui: &mut UiCtx<'_>,
    scroll: &mut ScrollRegion,
    col: &mut UiRect,
    state: &mut ExtentedUiState,
    cfg: &mut ExtentedConfig,
    host: &mut dyn ExtentedUiHost,
) -> bool {
    let (mut box_area, clipped) = begin_section_box(
        ui,
        scroll,
        col,
        &host.localize("Misc"),
        3,
        SectionBoxOptions::default(),
        host,
    );
    if clipped {
        return false;
    }

    let mut changed = false;

    let motd_row = next_row(&mut box_area);
    if ext_checkbox(
        ui,
        host,
        state.hide_join_motd_id,
        &host.localize("Hide join info"),
        &mut cfg.hide_join_motd,
        &motd_row,
        ROW_HEIGHT,
        &CMD_HIDE_JOIN_MOTD,
    ) {
        changed = true;
    }

    let cursor_row = next_row(&mut box_area);
    if ext_checkbox(
        ui,
        host,
        state.scoreboard_always_cursor_id,
        &host.localize("Always show cursor in TAB"),
        &mut cfg.scoreboard_always_cursor,
        &cursor_row,
        ROW_HEIGHT,
        &CMD_SCOREBOARD_ALWAYS_CURSOR,
    ) {
        changed = true;
    }

    let hammer_row = next_row(&mut box_area);
    if ext_checkbox(
        ui,
        host,
        state.auto_select_hammer_id,
        &host.localize("Select hammer on connect"),
        &mut cfg.auto_select_hammer,
        &hammer_row,
        ROW_HEIGHT,
        &CMD_AUTO_SELECT_HAMMER,
    ) {
        changed = true;
    }

    changed
}

fn render_enhanced_chat_box(
    ui: &mut UiCtx<'_>,
    scroll: &mut ScrollRegion,
    col: &mut UiRect,
    state: &mut ExtentedUiState,
    cfg: &mut ExtentedConfig,
    host: &mut dyn ExtentedUiHost,
) -> bool {
    let help = host.localize("Enhanced chat improves server/echo messages, separates bubbles with custom opacity and left color bars, adds RMB bubble actions, mouse text selection (Ctrl+C), multi-select and player mention key binds, /command suggestions, and smooth animations.");
    let rows = 19
        + usize::from(cfg.chat_bubble_custom_opacity != 0)
        + usize::from(cfg.chat_scroll != 0);
    let (mut area, clipped) = begin_section_box(
        ui,
        scroll,
        col,
        &host.localize("Enhanced chat"),
        rows,
        SectionBoxOptions {
            help: Some(SectionBoxHelp {
                button: &state.enhanced_chat.help_button,
                text: &help,
            }),
            ..SectionBoxOptions::default()
        },
        host,
    );
    if clipped {
        return false;
    }

    let st = &mut state.enhanced_chat;
    let top_checks = [
        (
            st.strip_prefix_id,
            "Remove *** prefix from server messages",
            &mut cfg.chat_strip_server_prefix,
            &CMD_CHAT_STRIP_SERVER_PREFIX,
        ),
        (
            st.strip_echo_dash_id,
            "Remove — prefix from echo messages",
            &mut cfg.chat_strip_echo_dash,
            &CMD_CHAT_STRIP_ECHO_DASH,
        ),
        (
            st.hide_ids_id,
            "Hide client IDs in chat",
            &mut cfg.chat_hide_ids,
            &CMD_CHAT_HIDE_IDS,
        ),
        (
            st.accent_stripe_id,
            "Message-type colored bar on left",
            &mut cfg.chat_accent_stripe,
            &CMD_CHAT_ACCENT_STRIPE,
        ),
    ];

    let mut changed = false;
    for (id, label, val, cmd) in top_checks {
        let row = next_row(&mut area);
        changed |= ext_checkbox(ui, host, id, &host.localize(label), val, &row, ROW_HEIGHT, cmd);
    }

    let gap_row = next_row(&mut area);
    changed |= ext_slider(
        ui,
        host,
        &st.bubble_gap,
        &mut cfg.chat_bubble_gap,
        &gap_row,
        &host.localize("Gap between bubbles"),
        0,
        6,
        0,
        "px",
        &CMD_CHAT_BUBBLE_GAP,
    );

    let rounding_row = next_row(&mut area);
    changed |= ext_slider(
        ui,
        host,
        &st.bubble_rounding,
        &mut cfg.chat_bubble_rounding,
        &rounding_row,
        &host.localize("Bubble rounding"),
        0,
        100,
        0,
        "%",
        &CMD_CHAT_BUBBLE_ROUNDING,
    );

    let custom_op_row = next_row(&mut area);
    changed |= ext_checkbox(
        ui,
        host,
        st.bubble_custom_opacity_id,
        &host.localize("Custom bubble opacity"),
        &mut cfg.chat_bubble_custom_opacity,
        &custom_op_row,
        ROW_HEIGHT,
        &CMD_CHAT_BUBBLE_CUSTOM_OPACITY,
    );
    if cfg.chat_bubble_custom_opacity != 0 {
        let op_row = next_row(&mut area);
        changed |= ext_slider(
            ui,
            host,
            &st.bubble_opacity,
            &mut cfg.chat_bubble_opacity,
            &op_row,
            &host.localize("Bubble opacity"),
            0,
            100,
            0,
            "%",
            &CMD_CHAT_BUBBLE_OPACITY,
        );
    }

    let bottom_checks = [
        (
            st.actions_id,
            "Right-click message actions",
            &mut cfg.chat_actions,
            &CMD_CHAT_ACTIONS,
        ),
        (
            st.text_select_id,
            "Select chat text (Ctrl+C)",
            &mut cfg.chat_text_select,
            &CMD_CHAT_TEXT_SELECT,
        ),
        (
            st.multi_select_id,
            "Multi-select messages (key bind)",
            &mut cfg.chat_multi_select,
            &CMD_CHAT_MULTI_SELECT,
        ),
        (
            st.player_picker_id,
            "Player mention picker (key bind)",
            &mut cfg.chat_player_picker,
            &CMD_CHAT_PLAYER_PICKER,
        ),
        (
            st.command_hints_id,
            "Command suggestions on /",
            &mut cfg.chat_command_hints,
            &CMD_CHAT_COMMAND_HINTS,
        ),
        (
            st.fix_layout_id,
            "Fix wrong layout in /commands",
            &mut cfg.chat_fix_layout,
            &CMD_CHAT_FIX_LAYOUT,
        ),
        (
            st.show_layout_id,
            "Show active keyboard layout",
            &mut cfg.chat_show_layout,
            &CMD_CHAT_SHOW_LAYOUT,
        ),
    ];

    for (id, label, val, cmd) in bottom_checks {
        let row = next_row(&mut area);
        changed |= ext_checkbox(ui, host, id, &host.localize(label), val, &row, ROW_HEIGHT, cmd);
    }

    let scroll_row = next_row(&mut area);
    changed |= ext_checkbox(
        ui,
        host,
        st.scroll_id,
        &host.localize("Chat scroll"),
        &mut cfg.chat_scroll,
        &scroll_row,
        ROW_HEIGHT,
        &CMD_CHAT_SCROLL,
    );
    if cfg.chat_scroll != 0 {
        let side_left = host.localize("Left");
        let side_right = host.localize("Right");
        let side_lbl = host.localize("Scrollbar position");
        let side_row = next_row(&mut area);
        changed |= ext_toggle_selector(
            ui,
            host,
            &mut st.scrollbar_side_toggle,
            &side_row,
            &side_lbl,
            &mut cfg.chat_scrollbar_side,
            [&side_left, &side_right],
            ToggleSelectorLayout::Horizontal,
            &CMD_CHAT_SCROLLBAR_SIDE,
        );
    }

    let anim_checks = [
        (
            st.anim_open_id,
            "Animate chat open and close",
            &mut cfg.chat_anim_open,
            &CMD_CHAT_ANIM_OPEN,
        ),
        (
            st.anim_messages_id,
            "Animate chat feed messages",
            &mut cfg.chat_anim_messages,
            &CMD_CHAT_ANIM_MESSAGES,
        ),
        (
            st.anim_typing_id,
            "Animate typing and erasing text",
            &mut cfg.chat_anim_typing,
            &CMD_CHAT_ANIM_TYPING,
        ),
        (
            st.anim_cursor_id,
            "Smooth input cursor",
            &mut cfg.chat_anim_cursor,
            &CMD_CHAT_ANIM_CURSOR,
        ),
    ];

    for (id, label, val, cmd) in anim_checks {
        let row = next_row(&mut area);
        changed |= ext_checkbox(ui, host, id, &host.localize(label), val, &row, ROW_HEIGHT, cmd);
    }
    changed
}

fn render_chat_translation_box(
    ui: &mut UiCtx<'_>,
    scroll: &mut ScrollRegion,
    col: &mut UiRect,
    state: &mut ExtentedUiState,
    cfg: &mut ExtentedConfig,
    host: &mut dyn ExtentedUiHost,
) -> bool {
    let is_libre = cfg.chat_translate_provider == TRANSLATE_PROVIDER_LIBRE;
    let rows = 4 + if is_libre { 2 } else { 0 };
    let help = host.localize("Use ISO 639-1 two-letter language codes after the command (for example: !t ru Привет, !t en Hello, !t de Hallo), or regional tags like zh-CN, zh-TW, pt-BR. Enable Instant send to post immediately, or edit the result and undo with Ctrl+Z (or the bind in Controls).");
    let (mut area, clipped) = begin_section_box(
        ui,
        scroll,
        col,
        &host.localize("Enhanced chat: Translation"),
        rows,
        SectionBoxOptions {
            help: Some(SectionBoxHelp {
                button: &state.chat_translation.help_button,
                text: &help,
            }),
            ..SectionBoxOptions::default()
        },
        host,
    );
    if clipped {
        return false;
    }

    let mut changed = false;
    let st = &mut state.chat_translation;

    let prov_lbl = host.localize("Provider");
    let prov_row = next_row(&mut area);
    changed |= ext_toggle_selector(
        ui,
        host,
        &mut st.provider,
        &prov_row,
        &prov_lbl,
        &mut cfg.chat_translate_provider,
        ["Google", "LibreTranslate"],
        ToggleSelectorLayout::Horizontal,
        &CMD_CHAT_TRANSLATE_PROVIDER,
    );

    let mut lang_labels = vec![host.localize("As in client")];
    let mut lang_codes = vec![DEFAULT_TRANSLATE_TARGET.to_owned()];
    for opt in host.translation_languages() {
        if !opt.code.is_empty() {
            lang_labels.push(opt.label);
            lang_codes.push(opt.code);
        }
    }
    let lang_refs: Vec<&str> = lang_labels.iter().map(String::as_str).collect();
    let cur_lang_idx = lang_codes
        .iter()
        .position(|c| c.eq_ignore_ascii_case(&cfg.chat_translate_target))
        .unwrap_or(0) as i32;
    let lang_row = next_row(&mut area);
    let next_lang_idx = ext_dropdown(
        ui,
        host,
        &mut st.target_lang,
        &lang_row,
        &host.localize("Your language"),
        cur_lang_idx,
        &lang_refs,
        &CMD_CHAT_TRANSLATE_TARGET,
    );
    if next_lang_idx != cur_lang_idx
        && let Some(code) = lang_codes.get(next_lang_idx as usize)
    {
        cfg.chat_translate_target = code.clone();
        changed = true;
    }

    let cmd_row = next_row(&mut area);
    changed |= ext_edit_box(
        ui,
        host,
        &st.cmd_edit,
        &cmd_row,
        &host.localize("Translate command"),
        &mut cfg.chat_translate_cmd,
        Corners::ALL,
        &CMD_CHAT_TRANSLATE_CMD,
    );

    let instant_row = next_row(&mut area);
    changed |= ext_checkbox(
        ui,
        host,
        st.instant_send_id,
        &host.localize("Instant send"),
        &mut cfg.chat_translate_instant,
        &instant_row,
        ROW_HEIGHT,
        &CMD_CHAT_TRANSLATE_INSTANT,
    );

    if is_libre {
        let url_row = next_row(&mut area);
        changed |= ext_edit_box(
            ui,
            host,
            &st.libre_url_edit,
            &url_row,
            &host.localize("LibreTranslate URL"),
            &mut cfg.chat_translate_libre_url,
            Corners::ALL,
            &CMD_CHAT_TRANSLATE_LIBRE_URL,
        );
        let key_row = next_row(&mut area);
        let key_opt = host.localize("Optional");
        st.libre_key_edit.input.set_empty_text(Some(&key_opt));
        changed |= ext_edit_box(
            ui,
            host,
            &st.libre_key_edit,
            &key_row,
            &host.localize("LibreTranslate API key"),
            &mut cfg.chat_translate_libre_key,
            Corners::ALL,
            &CMD_CHAT_TRANSLATE_LIBRE_KEY,
        );
    }

    changed
}
