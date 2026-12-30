//! `Keystrokes` and `Key sounds` sections inside `Visuals` settings.

use renet_ui::{ScrollRegion, UiCtx, UiId, UiRect};

use super::ExtentedUiHost;
use super::widgets::{
    ExtDropDownState, ExtSliderState, ROW_HEIGHT, SectionBoxOptions, begin_section_box,
    ext_checkbox, ext_dropdown, ext_slider, next_row,
};
use crate::commands::{
    CMD_KEY_SOUNDS, CMD_KEY_SOUNDS_IN_CHAT, CMD_KEY_SOUNDS_IN_CONSOLE, CMD_KEY_SOUNDS_IN_DEMO,
    CMD_KEY_SOUNDS_IN_GAME, CMD_KEY_SOUNDS_IN_MENU, CMD_KEY_SOUNDS_IN_SPEC,
    CMD_KEY_SOUNDS_VOLUME, CMD_KEYSTROKES_KEYBOARD, CMD_KEYSTROKES_KEYBOARD_PRESET,
    CMD_KEYSTROKES_MOUSE, CMD_KEYSTROKES_MOUSE_FOLLOW, CMD_KEYSTROKES_MOUSE_PRESET,
    CMD_KEYSTROKES_MOUSE_X, CMD_KEYSTROKES_MOUSE_Y, CMD_KEYSTROKES_SCALE, CMD_KEYSTROKES_X,
    CMD_KEYSTROKES_Y,
};
use crate::config::ExtentedConfig;

/// Persistent widget state for `Keystrokes` and `Key sounds`.
pub(super) struct KeystrokesKeysoundsUiState {
    keyboard_id: UiId,
    keyboard_preset: ExtDropDownState,
    mouse_id: UiId,
    mouse_preset: ExtDropDownState,
    scale: ExtSliderState,
    pos_x: ExtSliderState,
    pos_y: ExtSliderState,
    mouse_follow_id: UiId,
    mouse_x: ExtSliderState,
    mouse_y: ExtSliderState,
    key_sounds_id: UiId,
    key_sounds_volume: ExtSliderState,
    key_sounds_in_game_id: UiId,
    key_sounds_in_menu_id: UiId,
    key_sounds_in_chat_id: UiId,
    key_sounds_in_console_id: UiId,
    key_sounds_in_spec_id: UiId,
    key_sounds_in_demo_id: UiId,
}

impl Default for KeystrokesKeysoundsUiState {
    fn default() -> Self {
        Self {
            keyboard_id: UiId::new_unique(),
            keyboard_preset: ExtDropDownState::default(),
            mouse_id: UiId::new_unique(),
            mouse_preset: ExtDropDownState::default(),
            scale: ExtSliderState::default(),
            pos_x: ExtSliderState::default(),
            pos_y: ExtSliderState::default(),
            mouse_follow_id: UiId::new_unique(),
            mouse_x: ExtSliderState::default(),
            mouse_y: ExtSliderState::default(),
            key_sounds_id: UiId::new_unique(),
            key_sounds_volume: ExtSliderState::default(),
            key_sounds_in_game_id: UiId::new_unique(),
            key_sounds_in_menu_id: UiId::new_unique(),
            key_sounds_in_chat_id: UiId::new_unique(),
            key_sounds_in_console_id: UiId::new_unique(),
            key_sounds_in_spec_id: UiId::new_unique(),
            key_sounds_in_demo_id: UiId::new_unique(),
        }
    }
}

pub(super) fn render_keystrokes_box(
    ui: &mut UiCtx<'_>,
    scroll: &mut ScrollRegion,
    col: &mut UiRect,
    state: &mut KeystrokesKeysoundsUiState,
    cfg: &mut ExtentedConfig,
    host: &mut dyn ExtentedUiHost,
) -> bool {
    let kb_on = cfg.keystrokes_keyboard != 0;
    let mouse_on = cfg.keystrokes_mouse != 0;
    let any_on = kb_on || mouse_on;
    let mouse_custom_pos = mouse_on && cfg.keystrokes_mouse_follow == 0;
    let num_rows = 2
        + usize::from(kb_on) * 3
        + usize::from(mouse_on) * 2
        + usize::from(any_on)
        + usize::from(mouse_custom_pos) * 2;

    let (mut area, clipped) = begin_section_box(
        ui,
        scroll,
        col,
        &host.localize("Keystrokes"),
        num_rows,
        SectionBoxOptions::default(),
        host,
    );
    if clipped {
        return false;
    }

    let kb_row = next_row(&mut area);
    let mut changed = ext_checkbox(
        ui,
        host,
        state.keyboard_id,
        &host.localize("Enable keyboard"),
        &mut cfg.keystrokes_keyboard,
        &kb_row,
        ROW_HEIGHT,
        &CMD_KEYSTROKES_KEYBOARD,
    );

    if kb_on {
        let preset_row = next_row(&mut area);
        let opt_strs = [
            host.localize("Minimal"),
            host.localize("Full"),
            host.localize("Micro"),
        ];
        let opts = [opt_strs[0].as_str(), opt_strs[1].as_str(), opt_strs[2].as_str()];
        let next = ext_dropdown(
            ui,
            host,
            &mut state.keyboard_preset,
            &preset_row,
            &host.localize("Keyboard preset"),
            cfg.keystrokes_keyboard_preset.clamp(0, 2),
            &opts,
            &CMD_KEYSTROKES_KEYBOARD_PRESET,
        );
        if next != cfg.keystrokes_keyboard_preset {
            cfg.keystrokes_keyboard_preset = next.clamp(0, 2);
            changed = true;
        }
    }

    let mouse_row = next_row(&mut area);
    changed |= ext_checkbox(
        ui,
        host,
        state.mouse_id,
        &host.localize("Enable mouse"),
        &mut cfg.keystrokes_mouse,
        &mouse_row,
        ROW_HEIGHT,
        &CMD_KEYSTROKES_MOUSE,
    );

    if mouse_on {
        let style_row = next_row(&mut area);
        let opt_strs = [
            host.localize("Arrow"),
            host.localize("Dot"),
            host.localize("Plain"),
        ];
        let opts = [opt_strs[0].as_str(), opt_strs[1].as_str(), opt_strs[2].as_str()];
        let next = ext_dropdown(
            ui,
            host,
            &mut state.mouse_preset,
            &style_row,
            &host.localize("Mouse style"),
            cfg.keystrokes_mouse_preset.clamp(0, 2),
            &opts,
            &CMD_KEYSTROKES_MOUSE_PRESET,
        );
        if next != cfg.keystrokes_mouse_preset {
            cfg.keystrokes_mouse_preset = next.clamp(0, 2);
            changed = true;
        }
    }

    if any_on {
        let scale_row = next_row(&mut area);
        if ext_slider(
            ui,
            host,
            &state.scale,
            &mut cfg.keystrokes_scale,
            &scale_row,
            &host.localize("Scale"),
            25,
            300,
            0,
            "%",
            &CMD_KEYSTROKES_SCALE,
        ) {
            cfg.keystrokes_scale = cfg.keystrokes_scale.clamp(25, 300);
            changed = true;
        }
    }

    if kb_on {
        let x_row = next_row(&mut area);
        if ext_slider(
            ui,
            host,
            &state.pos_x,
            &mut cfg.keystrokes_x,
            &x_row,
            &host.localize("Position X"),
            0,
            100,
            0,
            "%",
            &CMD_KEYSTROKES_X,
        ) {
            cfg.keystrokes_x = cfg.keystrokes_x.clamp(0, 100);
            changed = true;
        }

        let y_row = next_row(&mut area);
        if ext_slider(
            ui,
            host,
            &state.pos_y,
            &mut cfg.keystrokes_y,
            &y_row,
            &host.localize("Position Y"),
            0,
            100,
            0,
            "%",
            &CMD_KEYSTROKES_Y,
        ) {
            cfg.keystrokes_y = cfg.keystrokes_y.clamp(0, 100);
            changed = true;
        }
    }

    if mouse_on {
        let follow_row = next_row(&mut area);
        changed |= ext_checkbox(
            ui,
            host,
            state.mouse_follow_id,
            &host.localize("Next to keyboard"),
            &mut cfg.keystrokes_mouse_follow,
            &follow_row,
            ROW_HEIGHT,
            &CMD_KEYSTROKES_MOUSE_FOLLOW,
        );

        if mouse_custom_pos {
            let mx_row = next_row(&mut area);
            if ext_slider(
                ui,
                host,
                &state.mouse_x,
                &mut cfg.keystrokes_mouse_x,
                &mx_row,
                &host.localize("Mouse X"),
                0,
                100,
                0,
                "%",
                &CMD_KEYSTROKES_MOUSE_X,
            ) {
                cfg.keystrokes_mouse_x = cfg.keystrokes_mouse_x.clamp(0, 100);
                changed = true;
            }

            let my_row = next_row(&mut area);
            if ext_slider(
                ui,
                host,
                &state.mouse_y,
                &mut cfg.keystrokes_mouse_y,
                &my_row,
                &host.localize("Mouse Y"),
                0,
                100,
                0,
                "%",
                &CMD_KEYSTROKES_MOUSE_Y,
            ) {
                cfg.keystrokes_mouse_y = cfg.keystrokes_mouse_y.clamp(0, 100);
                changed = true;
            }
        }
    }

    changed
}

pub(super) fn render_key_sounds_box(
    ui: &mut UiCtx<'_>,
    scroll: &mut ScrollRegion,
    col: &mut UiRect,
    state: &mut KeystrokesKeysoundsUiState,
    cfg: &mut ExtentedConfig,
    host: &mut dyn ExtentedUiHost,
) -> bool {
    let enabled = cfg.key_sounds != 0;
    let (mut area, clipped) = begin_section_box(
        ui,
        scroll,
        col,
        &host.localize("Key sounds"),
        if enabled { 8 } else { 1 },
        SectionBoxOptions::default(),
        host,
    );
    if clipped {
        return false;
    }

    let enable_row = next_row(&mut area);
    let mut changed = ext_checkbox(
        ui,
        host,
        state.key_sounds_id,
        &host.localize("Enable"),
        &mut cfg.key_sounds,
        &enable_row,
        ROW_HEIGHT,
        &CMD_KEY_SOUNDS,
    );
    if !enabled {
        return changed;
    }

    let vol_row = next_row(&mut area);
    if ext_slider(
        ui,
        host,
        &state.key_sounds_volume,
        &mut cfg.key_sounds_volume,
        &vol_row,
        &host.localize("Volume"),
        10,
        500,
        0,
        "%",
        &CMD_KEY_SOUNDS_VOLUME,
    ) {
        cfg.key_sounds_volume = cfg.key_sounds_volume.clamp(10, 500);
        changed = true;
    }

    let contexts = [
        (
            state.key_sounds_in_game_id,
            "In game",
            &mut cfg.key_sounds_in_game,
            &CMD_KEY_SOUNDS_IN_GAME,
        ),
        (
            state.key_sounds_in_menu_id,
            "In menu",
            &mut cfg.key_sounds_in_menu,
            &CMD_KEY_SOUNDS_IN_MENU,
        ),
        (
            state.key_sounds_in_chat_id,
            "In chat",
            &mut cfg.key_sounds_in_chat,
            &CMD_KEY_SOUNDS_IN_CHAT,
        ),
        (
            state.key_sounds_in_console_id,
            "In console",
            &mut cfg.key_sounds_in_console,
            &CMD_KEY_SOUNDS_IN_CONSOLE,
        ),
        (
            state.key_sounds_in_spec_id,
            "In spectator",
            &mut cfg.key_sounds_in_spec,
            &CMD_KEY_SOUNDS_IN_SPEC,
        ),
        (
            state.key_sounds_in_demo_id,
            "In demo",
            &mut cfg.key_sounds_in_demo,
            &CMD_KEY_SOUNDS_IN_DEMO,
        ),
    ];
    for (id, label, field, cmd) in contexts {
        let row = next_row(&mut area);
        changed |= ext_checkbox(
            ui,
            host,
            id,
            &host.localize(label),
            field,
            &row,
            ROW_HEIGHT,
            cmd,
        );
    }

    changed
}
