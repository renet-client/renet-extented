//! `Visuals` settings section for Freeze Frost screen overlay, Tee Freeze animations, and Ice Block.

use renet_ui::{ButtonContainer, ScrollRegion, UiCtx, UiId, UiRect};

use super::ExtentedUiHost;
use super::widgets::{
    ExtColorPickerState, ExtDropDownState, ExtSliderState, ExtToggleSelectorState, ROW_HEIGHT,
    ToggleSelectorLayout, begin_opengl_warn_section_box, ext_checkbox, ext_color_picker,
    ext_dropdown, ext_slider, ext_toggle_selector, next_row,
};
use crate::commands::*;
use crate::config::ExtentedConfig;
use crate::features::{DEFAULT_ICE_BLOCK_COLOR, FREEZE_ANIM_OFF, unpack_hsla_color};

pub(super) struct VisualsFreezeUiState {
    help_btn: ButtonContainer,
    freeze_frost_id: UiId,
    freeze_frost_intensity: ExtSliderState,
    freeze_frost_speed: ExtSliderState,
    freeze_frost_fov: ExtSliderState,
    freeze_frost_snowflakes_id: UiId,

    freeze_anim_dd: ExtDropDownState,
    freeze_anim_target: ExtToggleSelectorState,
    freeze_anim_intensity: ExtSliderState,
    freeze_anim_hide_vanilla_id: UiId,

    ice_block_id: UiId,
    ice_block_target: ExtToggleSelectorState,
    ice_block_alpha: ExtSliderState,
    ice_block_size: ExtSliderState,
    ice_block_cracks_id: UiId,
    ice_block_anim_id: UiId,
    ice_block_color: ExtColorPickerState,
}

impl Default for VisualsFreezeUiState {
    fn default() -> Self {
        Self {
            help_btn: ButtonContainer::new(),
            freeze_frost_id: UiId::new_unique(),
            freeze_frost_intensity: ExtSliderState::default(),
            freeze_frost_speed: ExtSliderState::default(),
            freeze_frost_fov: ExtSliderState::default(),
            freeze_frost_snowflakes_id: UiId::new_unique(),

            freeze_anim_dd: ExtDropDownState::default(),
            freeze_anim_target: ExtToggleSelectorState::default(),
            freeze_anim_intensity: ExtSliderState::default(),
            freeze_anim_hide_vanilla_id: UiId::new_unique(),

            ice_block_id: UiId::new_unique(),
            ice_block_target: ExtToggleSelectorState::default(),
            ice_block_alpha: ExtSliderState::default(),
            ice_block_size: ExtSliderState::default(),
            ice_block_cracks_id: UiId::new_unique(),
            ice_block_anim_id: UiId::new_unique(),
            ice_block_color: ExtColorPickerState::default(),
        }
    }
}

pub(super) fn render_freeze_frost_box(
    ui: &mut UiCtx<'_>,
    scroll: &mut ScrollRegion,
    col: &mut UiRect,
    state: &mut VisualsFreezeUiState,
    cfg: &mut ExtentedConfig,
    host: &mut dyn ExtentedUiHost,
) -> bool {
    let frost_on = cfg.freeze_frost != 0;
    let anim_on = cfg.freeze_anim_style != FREEZE_ANIM_OFF;
    let ice_on = cfg.frozen_ice_block != 0;
    let rows = (if frost_on { 5 } else { 1 })
        + (if anim_on { 4 } else { 1 })
        + (if ice_on { 7 } else { 1 });

    let (mut area, clipped) = begin_opengl_warn_section_box(
        ui,
        scroll,
        col,
        &host.localize("Freeze & Frost FX"),
        rows,
        &state.help_btn,
        host,
    );
    if clipped {
        return false;
    }

    let own = host.localize("Own");
    let all = host.localize("All");
    let mut changed = false;

    let r_frost = next_row(&mut area);
    changed |= ext_checkbox(
        ui,
        host,
        state.freeze_frost_id,
        &host.localize("Screen frost overlay"),
        &mut cfg.freeze_frost,
        &r_frost,
        ROW_HEIGHT,
        &CMD_FREEZE_FROST,
    );
    if frost_on {
        let r = next_row(&mut area);
        changed |= ext_slider(
            ui,
            host,
            &state.freeze_frost_intensity,
            &mut cfg.freeze_frost_intensity,
            &r,
            &host.localize("Frost intensity"),
            20,
            100,
            0,
            "%",
            &CMD_FREEZE_FROST_INTENSITY,
        );
        let r = next_row(&mut area);
        changed |= ext_slider(
            ui,
            host,
            &state.freeze_frost_speed,
            &mut cfg.freeze_frost_speed,
            &r,
            &host.localize("Frost speed"),
            25,
            250,
            0,
            "%",
            &CMD_FREEZE_FROST_SPEED,
        );
        let r = next_row(&mut area);
        changed |= ext_slider(
            ui,
            host,
            &state.freeze_frost_fov,
            &mut cfg.freeze_frost_fov,
            &r,
            &host.localize("Freeze FOV zoom-in"),
            0,
            40,
            0,
            "%",
            &CMD_FREEZE_FROST_FOV,
        );
        let r = next_row(&mut area);
        changed |= ext_checkbox(
            ui,
            host,
            state.freeze_frost_snowflakes_id,
            &host.localize("Edge snowflakes"),
            &mut cfg.freeze_frost_snowflakes,
            &r,
            ROW_HEIGHT,
            &CMD_FREEZE_FROST_SNOWFLAKES,
        );
    }

    let r_anim = next_row(&mut area);
    let anim_styles = [
        host.localize("Off"),
        host.localize("Snowflakes"),
        host.localize("Ice crystals"),
        host.localize("Frost nova"),
    ];
    let anim_refs: Vec<&str> = anim_styles.iter().map(String::as_str).collect();
    let new_anim = ext_dropdown(
        ui,
        host,
        &mut state.freeze_anim_dd,
        &r_anim,
        &host.localize("Freeze animation"),
        cfg.freeze_anim_style.clamp(0, 3),
        &anim_refs,
        &CMD_FREEZE_ANIM_STYLE,
    );
    if new_anim != cfg.freeze_anim_style {
        cfg.freeze_anim_style = new_anim.clamp(0, 3);
        changed = true;
    }
    if anim_on {
        let r = next_row(&mut area);
        changed |= ext_toggle_selector(
            ui,
            host,
            &mut state.freeze_anim_target,
            &r,
            &host.localize("Animation target"),
            &mut cfg.freeze_anim_target,
            [own.as_str(), all.as_str()],
            ToggleSelectorLayout::default(),
            &CMD_FREEZE_ANIM_TARGET,
        );
        let r = next_row(&mut area);
        changed |= ext_slider(
            ui,
            host,
            &state.freeze_anim_intensity,
            &mut cfg.freeze_anim_intensity,
            &r,
            &host.localize("Particle intensity"),
            30,
            200,
            0,
            "%",
            &CMD_FREEZE_ANIM_INTENSITY,
        );
        let r = next_row(&mut area);
        changed |= ext_checkbox(
            ui,
            host,
            state.freeze_anim_hide_vanilla_id,
            &host.localize("Hide vanilla freeze flakes"),
            &mut cfg.freeze_anim_hide_vanilla,
            &r,
            ROW_HEIGHT,
            &CMD_FREEZE_ANIM_HIDE_VANILLA,
        );
    }

    let r_ice = next_row(&mut area);
    changed |= ext_checkbox(
        ui,
        host,
        state.ice_block_id,
        &host.localize("Custom frozen ninja (Ice cubes)"),
        &mut cfg.frozen_ice_block,
        &r_ice,
        ROW_HEIGHT,
        &CMD_FROZEN_ICE_BLOCK,
    );
    if ice_on {
        let r = next_row(&mut area);
        changed |= ext_toggle_selector(
            ui,
            host,
            &mut state.ice_block_target,
            &r,
            &host.localize("Ice cube target"),
            &mut cfg.frozen_ice_block_target,
            [own.as_str(), all.as_str()],
            ToggleSelectorLayout::default(),
            &CMD_FROZEN_ICE_BLOCK_TARGET,
        );
        let r = next_row(&mut area);
        changed |= ext_checkbox(
            ui,
            host,
            state.ice_block_anim_id,
            &host.localize("Ice cube appear animation"),
            &mut cfg.frozen_ice_block_anim,
            &r,
            ROW_HEIGHT,
            &CMD_FROZEN_ICE_BLOCK_ANIM,
        );
        let r = next_row(&mut area);
        changed |= ext_slider(
            ui,
            host,
            &state.ice_block_alpha,
            &mut cfg.frozen_ice_block_alpha,
            &r,
            &host.localize("Ice cube opacity"),
            25,
            95,
            0,
            "%",
            &CMD_FROZEN_ICE_BLOCK_ALPHA,
        );
        let r = next_row(&mut area);
        changed |= ext_slider(
            ui,
            host,
            &state.ice_block_size,
            &mut cfg.frozen_ice_block_size,
            &r,
            &host.localize("Ice cube size"),
            85,
            140,
            0,
            "%",
            &CMD_FROZEN_ICE_BLOCK_SIZE,
        );
        let r = next_row(&mut area);
        changed |= ext_checkbox(
            ui,
            host,
            state.ice_block_cracks_id,
            &host.localize("Show ice cracks"),
            &mut cfg.frozen_ice_block_cracks,
            &r,
            ROW_HEIGHT,
            &CMD_FROZEN_ICE_BLOCK_CRACKS,
        );
        let r = next_row(&mut area);
        let color_lbl = host.localize("Ice cube color");
        changed |= ext_color_picker(
            ui,
            host,
            &state.ice_block_color,
            &r,
            &color_lbl,
            &mut cfg.frozen_ice_block_color,
            unpack_hsla_color(DEFAULT_ICE_BLOCK_COLOR, 1.0),
            &CMD_FROZEN_ICE_BLOCK_COLOR,
        );
    }

    changed
}
