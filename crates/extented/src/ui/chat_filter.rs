//! `Chat filter` settings section inside the `QoL` subtab.

use renet_graphics::{ColorRgba, Corners};
use renet_text::{DEFAULT_TEXT_COLOR, TEXTALIGN_ML, TEXTALIGN_TL};
use renet_ui::{
    BUTTONFLAG_LEFT, ButtonContainer, LabelProperties, ScrollRegion, UiCtx, UiId, UiRect,
    font_icon,
};

use super::ExtentedUiHost;
use super::widgets::{
    ExtEditBoxState, ExtToggleSelectorState, ROW_HEIGHT, SectionBoxHelp, SectionBoxOptions,
    ToggleSelectorLayout, begin_section_box, ext_checkbox, ext_edit_box, ext_toggle_selector,
    next_row,
};
use crate::commands::{
    CMD_CHAT_FILTER, CMD_CHAT_FILTER_CHAR, CMD_CHAT_FILTER_CONSOLE, CMD_CHAT_FILTER_NAMES,
    CMD_CHAT_FILTER_SERVER, CMD_CHAT_FILTER_WHOLE_WORDS, CMD_CHAT_FILTER_WORDS,
};
use crate::config::ExtentedConfig;

/// Persistent widget states for the `Chat filter` section in `QoL`.
pub(super) struct ChatFilterUiState {
    pub help_button: ButtonContainer,
    pub enable_id: UiId,
    pub char_toggle: ExtToggleSelectorState,
    pub whole_words_id: UiId,
    pub console_id: UiId,
    pub server_id: UiId,
    pub names_id: UiId,
    pub words_input: ExtEditBoxState,
    pub open_dir_btn: ButtonContainer,
    pub reload_btn: ButtonContainer,
}

impl Default for ChatFilterUiState {
    fn default() -> Self {
        let words_input = ExtEditBoxState::with_capacity(2048);
        words_input
            .input
            .set_empty_text(Some("word1, word2, word3"));
        Self {
            help_button: ButtonContainer::new(),
            enable_id: UiId::new_unique(),
            char_toggle: ExtToggleSelectorState::default(),
            whole_words_id: UiId::new_unique(),
            console_id: UiId::new_unique(),
            server_id: UiId::new_unique(),
            names_id: UiId::new_unique(),
            words_input,
            open_dir_btn: ButtonContainer::new(),
            reload_btn: ButtonContainer::new(),
        }
    }
}

pub(super) fn render_chat_filter_box(
    ui: &mut UiCtx<'_>,
    scroll: &mut ScrollRegion,
    col: &mut UiRect,
    state: &mut ChatFilterUiState,
    cfg: &mut ExtentedConfig,
    host: &mut dyn ExtentedUiHost,
) -> bool {
    let is_android = cfg!(target_os = "android");
    let enabled = cfg.chat_filter != 0;
    let rows = 1 + 5 * usize::from(enabled) + 4;
    let file_path = host.banned_words_path();
    let help = if is_android {
        host.localize(
            "Replaces comma-separated banned words entered below (e.g.: word1, word2, word3).",
        )
    } else {
        host.localize(
            "Replaces banned words loaded from %s inside your user config directory (not next to the binary). Create the file and write words separated by commas (e.g.: word1, word2, word3).",
        )
        .replacen("%s", &file_path, 1)
    };

    let (mut area, clipped) = begin_section_box(
        ui,
        scroll,
        col,
        &host.localize("Chat filter"),
        rows,
        SectionBoxOptions {
            help: Some(SectionBoxHelp {
                button: &state.help_button,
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
    let enable_row = next_row(&mut area);
    if ext_checkbox(
        ui,
        host,
        state.enable_id,
        &host.localize("Enable"),
        &mut cfg.chat_filter,
        &enable_row,
        ROW_HEIGHT,
        &CMD_CHAT_FILTER,
    ) {
        if cfg.chat_filter != 0 {
            host.reload_banned_words(&cfg.chat_filter_words);
        }
        changed = true;
    }

    if enabled {
        let char_row = next_row(&mut area);
        let char_lbl = host.localize("Replacement character");
        changed |= ext_toggle_selector(
            ui,
            host,
            &mut state.char_toggle,
            &char_row,
            &char_lbl,
            &mut cfg.chat_filter_char,
            ["*", "#"],
            ToggleSelectorLayout::Horizontal,
            &CMD_CHAT_FILTER_CHAR,
        );

        let whole_row = next_row(&mut area);
        changed |= ext_checkbox(
            ui,
            host,
            state.whole_words_id,
            &host.localize("Whole words only"),
            &mut cfg.chat_filter_whole_words,
            &whole_row,
            ROW_HEIGHT,
            &CMD_CHAT_FILTER_WHOLE_WORDS,
        );

        let console_row = next_row(&mut area);
        changed |= ext_checkbox(
            ui,
            host,
            state.console_id,
            &host.localize("Filter console"),
            &mut cfg.chat_filter_console,
            &console_row,
            ROW_HEIGHT,
            &CMD_CHAT_FILTER_CONSOLE,
        );

        let server_row = next_row(&mut area);
        changed |= ext_checkbox(
            ui,
            host,
            state.server_id,
            &host.localize("Filter server messages"),
            &mut cfg.chat_filter_server,
            &server_row,
            ROW_HEIGHT,
            &CMD_CHAT_FILTER_SERVER,
        );

        let names_row = next_row(&mut area);
        changed |= ext_checkbox(
            ui,
            host,
            state.names_id,
            &host.localize("Filter sender names"),
            &mut cfg.chat_filter_names,
            &names_row,
            ROW_HEIGHT,
            &CMD_CHAT_FILTER_NAMES,
        );
    }

    if is_android {
        let words_row = next_row(&mut area);
        if ext_edit_box(
            ui,
            host,
            &state.words_input,
            &words_row,
            &host.localize("Banned words"),
            &mut cfg.chat_filter_words,
            Corners::ALL,
            &CMD_CHAT_FILTER_WORDS,
        ) {
            host.reload_banned_words(&cfg.chat_filter_words);
            changed = true;
        }

        let status_row = next_row(&mut area);
        let (_, count) = host.banned_words_status();
        let status_text = host
            .localize("Loaded words: %d")
            .replacen("%d", &count.to_string(), 1);
        ui.do_label(
            &status_row,
            &status_text,
            12.0,
            TEXTALIGN_ML,
            &LabelProperties::default(),
        );

        let r1 = next_row(&mut area);
        let r2 = next_row(&mut area);
        let desc_rect = UiRect::new(r1.x, r1.y, r1.w, (r2.y + r2.h) - r1.y);
        let desc = host.localize(
            "Enter banned words separated by commas (e.g.: word1, word2, word3).",
        );
        ui.text
            .set_text_color(ColorRgba::new(0.84, 0.84, 0.84, 0.92));
        ui.do_label(
            &desc_rect,
            &desc,
            11.0,
            TEXTALIGN_TL,
            &LabelProperties {
                max_width: desc_rect.w,
                ..LabelProperties::default()
            },
        );
        ui.text.set_text_color(DEFAULT_TEXT_COLOR);
        return changed;
    }

    let status_row = next_row(&mut area);
    let (status_left, reload_btn) = status_row.v_split_right(ROW_HEIGHT);
    let (status_left, _) = status_left.v_split_right(4.0);
    let (status_left, folder_btn) = status_left.v_split_right(ROW_HEIGHT);
    let (status_lbl, _) = status_left.v_split_right(4.0);

    let (found, count) = host.banned_words_status();
    let status_text = if found {
        host.localize("Loaded words: %d")
            .replacen("%d", &count.to_string(), 1)
    } else {
        host.localize("File not found")
    };
    ui.do_label(
        &status_lbl,
        &status_text,
        12.0,
        TEXTALIGN_ML,
        &LabelProperties::default(),
    );

    if ui.do_button_font_icon(
        &state.open_dir_btn,
        font_icon::FOLDER,
        0,
        &folder_btn,
        BUTTONFLAG_LEFT,
        Corners::ALL,
        true,
        None,
    ) != 0
    {
        host.open_save_dir();
    }
    ui.do_tooltip(
        state.open_dir_btn.id(),
        &folder_btn,
        &host.localize("Open user config folder"),
        -1.0,
    );

    if ui.do_button_font_icon(
        &state.reload_btn,
        font_icon::ARROW_ROTATE_LEFT,
        0,
        &reload_btn,
        BUTTONFLAG_LEFT,
        Corners::ALL,
        true,
        None,
    ) != 0
    {
        host.reload_banned_words(&cfg.chat_filter_words);
    }
    ui.do_tooltip(
        state.reload_btn.id(),
        &reload_btn,
        &host.localize("Reload banned words file"),
        -1.0,
    );

    let r1 = next_row(&mut area);
    let _r2 = next_row(&mut area);
    let r3 = next_row(&mut area);
    let desc_rect = UiRect::new(r1.x, r1.y, r1.w, (r3.y + r3.h) - r1.y);
    let desc = host
        .localize("Create %s and write banned words separated by commas (e.g.: word1, word2, word3).")
        .replacen("%s", &file_path, 1);
    ui.text
        .set_text_color(ColorRgba::new(0.84, 0.84, 0.84, 0.92));
    ui.do_label(
        &desc_rect,
        &desc,
        11.0,
        TEXTALIGN_TL,
        &LabelProperties {
            max_width: desc_rect.w,
            ..LabelProperties::default()
        },
    );
    ui.text.set_text_color(DEFAULT_TEXT_COLOR);

    changed
}
