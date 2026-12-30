//! Settings UI for the `Enhanced console` section in `QoL`.

use renet_text::TEXTALIGN_ML;
use renet_ui::{ButtonContainer, LabelProperties, ScrollRegion, UiCtx, UiId, UiRect};

use super::widgets::{
    ExtSliderState, ROW_HEIGHT, SectionBoxHelp, SectionBoxOptions, begin_section_box, ext_checkbox,
    ext_slider, next_row,
};
use super::ExtentedUiHost;
use crate::commands::{
    CMD_CONSOLE_ACTION_BUTTONS, CMD_CONSOLE_BG_OPACITY, CMD_CONSOLE_CONTEXT_MENU,
    CMD_CONSOLE_FIX_LAYOUT, CMD_CONSOLE_FONT_SIZE, CMD_CONSOLE_HEIGHT_PCT,
    CMD_CONSOLE_HISTORY_PREFIX, CMD_CONSOLE_INLINE_AUTOCOMPLETE, CMD_CONSOLE_OUTPUT_HIGHLIGHT,
    CMD_CONSOLE_POPUP_COMPLETION, CMD_CONSOLE_RESHELL, CMD_CONSOLE_SAVE_HISTORY,
    CMD_CONSOLE_SEARCH_BUTTON, CMD_CONSOLE_SHOW_LAYOUT, CMD_CONSOLE_SYNTAX_HIGHLIGHT,
    CMD_CONSOLE_TIMESTAMPS,
};
use crate::config::ExtentedConfig;

/// Persistent widget IDs and states for the `Enhanced console` section.
pub(super) struct EnhancedConsoleUiState {
    pub help_button: ButtonContainer,
    pub syntax_highlight_id: UiId,
    pub output_highlight_id: UiId,
    pub search_button_id: UiId,
    pub action_buttons_id: UiId,
    pub popup_completion_id: UiId,
    pub inline_autocomplete_id: UiId,
    pub history_prefix_id: UiId,
    pub save_history_id: UiId,
    pub fix_layout_id: UiId,
    pub show_layout_id: UiId,
    pub timestamps_id: UiId,
    pub context_menu_id: UiId,
    pub reshell_id: UiId,
    pub font_size: ExtSliderState,
    pub height_pct: ExtSliderState,
    pub bg_opacity: ExtSliderState,
}

impl Default for EnhancedConsoleUiState {
    fn default() -> Self {
        Self {
            help_button: ButtonContainer::new(),
            syntax_highlight_id: UiId::new_unique(),
            output_highlight_id: UiId::new_unique(),
            search_button_id: UiId::new_unique(),
            action_buttons_id: UiId::new_unique(),
            popup_completion_id: UiId::new_unique(),
            inline_autocomplete_id: UiId::new_unique(),
            history_prefix_id: UiId::new_unique(),
            save_history_id: UiId::new_unique(),
            fix_layout_id: UiId::new_unique(),
            show_layout_id: UiId::new_unique(),
            timestamps_id: UiId::new_unique(),
            context_menu_id: UiId::new_unique(),
            reshell_id: UiId::new_unique(),
            font_size: ExtSliderState::default(),
            height_pct: ExtSliderState::default(),
            bg_opacity: ExtSliderState::default(),
        }
    }
}

fn draw_subheading(ui: &mut UiCtx<'_>, rect: UiRect, title: &str) {
    ui.do_label(&rect, title, 12.0, TEXTALIGN_ML, &LabelProperties::default());
}

const RESHELL_DOCS_URL: &str =
    "https://github.com/renet-client/renet-extented/blob/main/docs/reshell.md";

pub(super) fn render_enhanced_console_box(
    ui: &mut UiCtx<'_>,
    scroll: &mut ScrollRegion,
    col: &mut UiRect,
    st: &mut EnhancedConsoleUiState,
    cfg: &mut ExtentedConfig,
    host: &mut dyn ExtentedUiHost,
) -> bool {
    let help = format!(
        "{}\n\n{}: {RESHELL_DOCS_URL}",
        host.localize(
            "ReShell is a built-in scripting and expression language for the local console (F1), binds, and dynamic labels. It supports variables, math, live game state queries, and .resh scripts while keeping standard DDNet commands untouched."
        ),
        host.localize("Documentation"),
    );
    let doc_btn_label = host.localize("Open documentation");
    // 5 subheadings + 13 checkboxes + 3 sliders = 21 rows
    let rows = 21;
    let (mut area, clipped) = begin_section_box(
        ui,
        scroll,
        col,
        &host.localize("Enhanced console"),
        rows,
        SectionBoxOptions {
            help: Some(SectionBoxHelp {
                button: &st.help_button,
                text: &help,
            }),
            help_link: Some((&doc_btn_label, RESHELL_DOCS_URL)),
            ..SectionBoxOptions::default()
        },
        host,
    );
    if clipped {
        return false;
    }

    let mut changed = false;

    draw_subheading(ui, next_row(&mut area), &host.localize("Syntax & Readability"));
    for (id, label, val, cmd) in [
        (
            st.syntax_highlight_id,
            "Syntax highlighting in input",
            &mut cfg.console_syntax_highlight,
            &CMD_CONSOLE_SYNTAX_HIGHLIGHT,
        ),
        (
            st.output_highlight_id,
            "Highlight output & log levels",
            &mut cfg.console_output_highlight,
            &CMD_CONSOLE_OUTPUT_HIGHLIGHT,
        ),
        (
            st.timestamps_id,
            "Show timestamps [HH:MM:SS]",
            &mut cfg.console_timestamps,
            &CMD_CONSOLE_TIMESTAMPS,
        ),
    ] {
        let row = next_row(&mut area);
        changed |= ext_checkbox(ui, host, id, &host.localize(label), val, &row, ROW_HEIGHT, cmd);
    }

    draw_subheading(ui, next_row(&mut area), &host.localize("Toolbar & Actions"));
    for (id, label, val, cmd) in [
        (
            st.search_button_id,
            "Search button in console",
            &mut cfg.console_search_button,
            &CMD_CONSOLE_SEARCH_BUTTON,
        ),
        (
            st.action_buttons_id,
            "Top bar action buttons (Clear / Bottom / Dump)",
            &mut cfg.console_action_buttons,
            &CMD_CONSOLE_ACTION_BUTTONS,
        ),
        (
            st.context_menu_id,
            "Right-click backlog context menu",
            &mut cfg.console_context_menu,
            &CMD_CONSOLE_CONTEXT_MENU,
        ),
    ] {
        let row = next_row(&mut area);
        changed |= ext_checkbox(ui, host, id, &host.localize(label), val, &row, ROW_HEIGHT, cmd);
    }

    draw_subheading(
        ui,
        next_row(&mut area),
        &host.localize("Completion & History"),
    );
    for (id, label, val, cmd) in [
        (
            st.popup_completion_id,
            "Vertical clickable completion list",
            &mut cfg.console_popup_completion,
            &CMD_CONSOLE_POPUP_COMPLETION,
        ),
        (
            st.inline_autocomplete_id,
            "Inline autocomplete (Right arrow)",
            &mut cfg.console_inline_autocomplete,
            &CMD_CONSOLE_INLINE_AUTOCOMPLETE,
        ),
        (
            st.history_prefix_id,
            "Filter history by typed prefix (Up/Down)",
            &mut cfg.console_history_prefix,
            &CMD_CONSOLE_HISTORY_PREFIX,
        ),
        (
            st.save_history_id,
            "Save command history across restarts",
            &mut cfg.console_save_history,
            &CMD_CONSOLE_SAVE_HISTORY,
        ),
        (
            st.fix_layout_id,
            "Fix wrong layout in commands",
            &mut cfg.console_fix_layout,
            &CMD_CONSOLE_FIX_LAYOUT,
        ),
        (
            st.show_layout_id,
            "Show active keyboard layout",
            &mut cfg.console_show_layout,
            &CMD_CONSOLE_SHOW_LAYOUT,
        ),
    ] {
        let row = next_row(&mut area);
        changed |= ext_checkbox(ui, host, id, &host.localize(label), val, &row, ROW_HEIGHT, cmd);
    }

    draw_subheading(ui, next_row(&mut area), &host.localize("ReShell"));
    let reshell_row = next_row(&mut area);
    changed |= ext_checkbox(
        ui,
        host,
        st.reshell_id,
        &host.localize("Enable ReShell"),
        &mut cfg.console_reshell,
        &reshell_row,
        ROW_HEIGHT,
        &CMD_CONSOLE_RESHELL,
    );

    draw_subheading(ui, next_row(&mut area), &host.localize("Appearance"));
    let font_row = next_row(&mut area);
    changed |= ext_slider(
        ui,
        host,
        &st.font_size,
        &mut cfg.console_font_size,
        &font_row,
        &host.localize("Console font size"),
        7,
        16,
        0,
        "px",
        &CMD_CONSOLE_FONT_SIZE,
    );

    let height_row = next_row(&mut area);
    changed |= ext_slider(
        ui,
        host,
        &st.height_pct,
        &mut cfg.console_height_pct,
        &height_row,
        &host.localize("Console height"),
        30,
        90,
        0,
        "%",
        &CMD_CONSOLE_HEIGHT_PCT,
    );

    let opacity_row = next_row(&mut area);
    changed |= ext_slider(
        ui,
        host,
        &st.bg_opacity,
        &mut cfg.console_bg_opacity,
        &opacity_row,
        &host.localize("Background opacity"),
        20,
        100,
        0,
        "%",
        &CMD_CONSOLE_BG_OPACITY,
    );

    changed
}
