//! Settings UI box for world-space `Floating chat` bubbles in the `Visuals` subtab.

use renet_graphics::ColorRgba;
use renet_ui::{ButtonContainer, ScrollRegion, UiCtx, UiId, UiRect};

use super::widgets::{
    ExtColorPickerState, ExtDropDownState, ExtSliderState, ROW_HEIGHT, SectionBoxHelp,
    SectionBoxOptions, begin_section_box, ext_checkbox, ext_color_picker, ext_dropdown,
    ext_slider, next_row,
};
use super::ExtentedUiHost;
use crate::commands::{
    CMD_FLOATING_CHAT, CMD_FLOATING_CHAT_ANIM, CMD_FLOATING_CHAT_BG_ALPHA,
    CMD_FLOATING_CHAT_BG_COLOR, CMD_FLOATING_CHAT_DURATION, CMD_FLOATING_CHAT_FONT_SIZE,
    CMD_FLOATING_CHAT_GAP, CMD_FLOATING_CHAT_MAX_COUNT, CMD_FLOATING_CHAT_OFFSET_Y,
    CMD_FLOATING_CHAT_PADDING, CMD_FLOATING_CHAT_REPLACE_EMOTE, CMD_FLOATING_CHAT_ROUNDING,
    CMD_FLOATING_CHAT_SELF, CMD_FLOATING_CHAT_SELF_ALPHA, CMD_FLOATING_CHAT_STATUS_DOTS_ONLY,
    CMD_FLOATING_CHAT_TEXT_ALPHA, CMD_FLOATING_CHAT_WIDTH,
};
use crate::config::ExtentedConfig;

/// Persistent widget IDs and controls for the `Floating chat` settings box.
pub(super) struct FloatingChatUiState {
    pub help_button: ButtonContainer,
    pub enable_id: UiId,
    pub self_id: UiId,
    pub replace_emote_id: UiId,
    pub status_dots_only_id: UiId,
    pub anim_drop_down: ExtDropDownState,
    pub duration: ExtSliderState,
    pub max_count: ExtSliderState,
    pub width: ExtSliderState,
    pub font_size: ExtSliderState,
    pub padding: ExtSliderState,
    pub rounding: ExtSliderState,
    pub gap: ExtSliderState,
    pub offset_y: ExtSliderState,
    pub bg_color: ExtColorPickerState,
    pub bg_alpha: ExtSliderState,
    pub text_alpha: ExtSliderState,
    pub self_alpha: ExtSliderState,
}

impl Default for FloatingChatUiState {
    fn default() -> Self {
        Self {
            help_button: ButtonContainer::new(),
            enable_id: UiId::new_unique(),
            self_id: UiId::new_unique(),
            replace_emote_id: UiId::new_unique(),
            status_dots_only_id: UiId::new_unique(),
            anim_drop_down: ExtDropDownState::default(),
            duration: ExtSliderState::default(),
            max_count: ExtSliderState::default(),
            width: ExtSliderState::default(),
            font_size: ExtSliderState::default(),
            padding: ExtSliderState::default(),
            rounding: ExtSliderState::default(),
            gap: ExtSliderState::default(),
            offset_y: ExtSliderState::default(),
            bg_color: ExtColorPickerState::default(),
            bg_alpha: ExtSliderState::default(),
            text_alpha: ExtSliderState::default(),
            self_alpha: ExtSliderState::default(),
        }
    }
}

pub(super) fn render_floating_chat_box(
    ui: &mut UiCtx<'_>,
    scroll: &mut ScrollRegion,
    col: &mut UiRect,
    state: &mut FloatingChatUiState,
    cfg: &mut ExtentedConfig,
    host: &mut dyn ExtentedUiHost,
) -> bool {
    let enabled = cfg.floating_chat != 0;
    let rows = if !enabled {
        1
    } else {
        15 + usize::from(cfg.floating_chat_self != 0)
            + usize::from(cfg.floating_chat_replace_emote != 0)
    };
    let help = host.localize(
        "Displays sent chat messages in rounded rectangles above players with chat colors. Enabling Show above self also displays your live typing (including !t translation) in a dimmed bubble above your tee.",
    );
    let (mut area, clipped) = begin_section_box(
        ui,
        scroll,
        col,
        &host.localize("Floating chat"),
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
    changed |= ext_checkbox(
        ui,
        host,
        state.enable_id,
        &host.localize("Enable"),
        &mut cfg.floating_chat,
        &enable_row,
        ROW_HEIGHT,
        &CMD_FLOATING_CHAT,
    );
    if !enabled {
        return changed;
    }

    let self_row = next_row(&mut area);
    changed |= ext_checkbox(
        ui,
        host,
        state.self_id,
        &host.localize("Show above self"),
        &mut cfg.floating_chat_self,
        &self_row,
        ROW_HEIGHT,
        &CMD_FLOATING_CHAT_SELF,
    );

    let replace_row = next_row(&mut area);
    changed |= ext_checkbox(
        ui,
        host,
        state.replace_emote_id,
        &host.localize("Replace typing emote with status"),
        &mut cfg.floating_chat_replace_emote,
        &replace_row,
        ROW_HEIGHT,
        &CMD_FLOATING_CHAT_REPLACE_EMOTE,
    );
    if cfg.floating_chat_replace_emote != 0 {
        let dots_row = next_row(&mut area).v_split_left(14.0).1;
        changed |= ext_checkbox(
            ui,
            host,
            state.status_dots_only_id,
            &host.localize("Animation only"),
            &mut cfg.floating_chat_status_dots_only,
            &dots_row,
            ROW_HEIGHT,
            &CMD_FLOATING_CHAT_STATUS_DOTS_ONLY,
        );
    }

    let anim_labels = [
        host.localize("Slide & fade"),
        host.localize("Fade"),
        host.localize("Pop & slide"),
        host.localize("Off"),
    ];
    let anim_refs = [
        anim_labels[0].as_str(),
        anim_labels[1].as_str(),
        anim_labels[2].as_str(),
        anim_labels[3].as_str(),
    ];
    let anim_row = next_row(&mut area);
    let anim_lbl = host.localize("Animation");
    let new_anim = ext_dropdown(
        ui,
        host,
        &mut state.anim_drop_down,
        &anim_row,
        &anim_lbl,
        cfg.floating_chat_anim,
        &anim_refs,
        &CMD_FLOATING_CHAT_ANIM,
    );
    if new_anim != cfg.floating_chat_anim {
        cfg.floating_chat_anim = new_anim;
        changed = true;
    }

    let int_sliders = [
        (
            &mut state.duration,
            &mut cfg.floating_chat_duration,
            "Message duration",
            1,
            30,
            " s",
            &CMD_FLOATING_CHAT_DURATION,
        ),
        (
            &mut state.max_count,
            &mut cfg.floating_chat_max_count,
            "Max messages per player",
            1,
            6,
            "",
            &CMD_FLOATING_CHAT_MAX_COUNT,
        ),
        (
            &mut state.width,
            &mut cfg.floating_chat_width,
            "Max width",
            120,
            500,
            "",
            &CMD_FLOATING_CHAT_WIDTH,
        ),
        (
            &mut state.font_size,
            &mut cfg.floating_chat_font_size,
            "Font size",
            12,
            40,
            "",
            &CMD_FLOATING_CHAT_FONT_SIZE,
        ),
        (
            &mut state.padding,
            &mut cfg.floating_chat_padding,
            "Padding",
            2,
            16,
            "",
            &CMD_FLOATING_CHAT_PADDING,
        ),
        (
            &mut state.rounding,
            &mut cfg.floating_chat_rounding,
            "Corner rounding",
            0,
            10,
            "",
            &CMD_FLOATING_CHAT_ROUNDING,
        ),
        (
            &mut state.gap,
            &mut cfg.floating_chat_gap,
            "Gap",
            0,
            16,
            "",
            &CMD_FLOATING_CHAT_GAP,
        ),
        (
            &mut state.offset_y,
            &mut cfg.floating_chat_offset_y,
            "Vertical offset",
            0,
            60,
            "",
            &CMD_FLOATING_CHAT_OFFSET_Y,
        ),
    ];
    for (slider, val, label, min, max, suffix, cmd) in int_sliders {
        let row = next_row(&mut area);
        changed |= ext_slider(
            ui,
            host,
            slider,
            val,
            &row,
            &host.localize(label),
            min,
            max,
            0,
            suffix,
            cmd,
        );
    }

    let bg_color_row = next_row(&mut area);
    let bg_color_lbl = host.localize("Background color");
    changed |= ext_color_picker(
        ui,
        host,
        &state.bg_color,
        &bg_color_row,
        &bg_color_lbl,
        &mut cfg.floating_chat_bg_color,
        ColorRgba::new(0.0, 0.0, 0.0, 1.0),
        &CMD_FLOATING_CHAT_BG_COLOR,
    );

    let bg_alpha_row = next_row(&mut area);
    changed |= ext_slider(
        ui,
        host,
        &state.bg_alpha,
        &mut cfg.floating_chat_bg_alpha,
        &bg_alpha_row,
        &host.localize("Background opacity"),
        0,
        100,
        0,
        "%",
        &CMD_FLOATING_CHAT_BG_ALPHA,
    );

    let text_alpha_row = next_row(&mut area);
    changed |= ext_slider(
        ui,
        host,
        &state.text_alpha,
        &mut cfg.floating_chat_text_alpha,
        &text_alpha_row,
        &host.localize("Text opacity"),
        10,
        100,
        0,
        "%",
        &CMD_FLOATING_CHAT_TEXT_ALPHA,
    );

    if cfg.floating_chat_self != 0 {
        let self_alpha_row = next_row(&mut area);
        changed |= ext_slider(
            ui,
            host,
            &state.self_alpha,
            &mut cfg.floating_chat_self_alpha,
            &self_alpha_row,
            &host.localize("Typing preview opacity"),
            15,
            95,
            0,
            "%",
            &CMD_FLOATING_CHAT_SELF_ALPHA,
        );
    }

    changed
}
