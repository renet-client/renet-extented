//! Visuals UI sections for Death & Respawn FX, Hook FX, and Weapon Animations.

use renet_graphics::ColorRgba;
use renet_ui::{ScrollRegion, UiCtx, UiId, UiRect};

use super::ExtentedUiHost;
use super::widgets::{
    ExtColorPickerState, ExtDropDownState, ExtSliderState, ExtToggleSelectorState, ROW_HEIGHT,
    SectionBoxOptions, ToggleSelectorLayout, begin_section_box, begin_vulkan_only_section_box,
    ext_checkbox, ext_color_picker, ext_dropdown, ext_slider, ext_toggle_selector, next_row,
};
use crate::commands::*;
use crate::config::ExtentedConfig;
use crate::features::{
    DEATH_ANIM_OFF, DEFAULT_HOOK_BOLT_COLOR, DEFAULT_HOOK_MAGIC_COLOR, DEFAULT_HOOK_WIND_COLOR,
    DEFAULT_SPAWN_ANIM_COLOR, HOOK_STYLE_LIGHTNING, HOOK_STYLE_MAGIC, HOOK_STYLE_OFF,
    HOOK_STYLE_RAINBOW, HOOK_STYLE_WHIRLWIND, SPAWN_ANIM_OFF, WEAPON_IDLE_DELAY_MAX_S,
    WEAPON_IDLE_DELAY_MIN_S, WEAPON_SWAP_OFF, unpack_hsla_color,
};

pub(super) struct VisualsAnimUiState {
    // Death & Respawn
    death_anim_dd: ExtDropDownState,
    death_target: ExtToggleSelectorState,
    death_duration: ExtSliderState,
    death_hide_particles_id: UiId,
    spawn_anim_dd: ExtDropDownState,
    spawn_target: ExtToggleSelectorState,
    spawn_color: ExtColorPickerState,
    spawn_hide_particles_id: UiId,
    death_spawn_legacy_id: UiId,

    // Hook FX
    hook_style_dd: ExtDropDownState,
    hook_rope_id: UiId,
    hook_tip_id: UiId,
    hook_tee_grab_id: UiId,
    hook_tee_grab_box_id: UiId,
    hook_target: ExtToggleSelectorState,
    hook_charge_time: ExtSliderState,
    hook_size: ExtSliderState,
    hook_wind_burst_id: UiId,
    hook_wind_eye_id: UiId,
    hook_wind_density: ExtSliderState,
    hook_wind_spin: ExtSliderState,
    hook_wind_thickness: ExtSliderState,
    hook_wind_opacity: ExtSliderState,
    hook_wind_leaves: ExtSliderState,
    hook_wind_dust: ExtSliderState,
    hook_wind_color: ExtColorPickerState,
    hook_magic_runes_id: UiId,
    hook_magic_spin: ExtSliderState,
    hook_magic_sparkles: ExtSliderState,
    hook_magic_intensity: ExtSliderState,
    hook_magic_color: ExtColorPickerState,
    hook_rainbow_rays_id: UiId,
    hook_rainbow_speed: ExtSliderState,
    hook_rainbow_glitter: ExtSliderState,
    hook_rainbow_width: ExtSliderState,
    hook_bolt_arc_id: UiId,
    hook_bolt_jitter: ExtSliderState,
    hook_bolt_branches: ExtSliderState,
    hook_bolt_sparks: ExtSliderState,
    hook_bolt_color: ExtColorPickerState,

    // Weapon swap & idle
    weapon_swap_dd: ExtDropDownState,
    weapon_swap_target: ExtToggleSelectorState,
    weapon_idle_id: UiId,
    weapon_idle_others_id: UiId,
    weapon_idle_delay: ExtSliderState,
}

impl Default for VisualsAnimUiState {
    fn default() -> Self {
        Self {
            death_anim_dd: ExtDropDownState::default(),
            death_target: ExtToggleSelectorState::default(),
            death_duration: ExtSliderState::default(),
            death_hide_particles_id: UiId::new_unique(),
            spawn_anim_dd: ExtDropDownState::default(),
            spawn_target: ExtToggleSelectorState::default(),
            spawn_color: ExtColorPickerState::default(),
            spawn_hide_particles_id: UiId::new_unique(),
            death_spawn_legacy_id: UiId::new_unique(),
            hook_style_dd: ExtDropDownState::default(),
            hook_rope_id: UiId::new_unique(),
            hook_tip_id: UiId::new_unique(),
            hook_tee_grab_id: UiId::new_unique(),
            hook_tee_grab_box_id: UiId::new_unique(),
            hook_target: ExtToggleSelectorState::default(),
            hook_charge_time: ExtSliderState::default(),
            hook_size: ExtSliderState::default(),
            hook_wind_burst_id: UiId::new_unique(),
            hook_wind_eye_id: UiId::new_unique(),
            hook_wind_density: ExtSliderState::default(),
            hook_wind_spin: ExtSliderState::default(),
            hook_wind_thickness: ExtSliderState::default(),
            hook_wind_opacity: ExtSliderState::default(),
            hook_wind_leaves: ExtSliderState::default(),
            hook_wind_dust: ExtSliderState::default(),
            hook_wind_color: ExtColorPickerState::default(),
            hook_magic_runes_id: UiId::new_unique(),
            hook_magic_spin: ExtSliderState::default(),
            hook_magic_sparkles: ExtSliderState::default(),
            hook_magic_intensity: ExtSliderState::default(),
            hook_magic_color: ExtColorPickerState::default(),
            hook_rainbow_rays_id: UiId::new_unique(),
            hook_rainbow_speed: ExtSliderState::default(),
            hook_rainbow_glitter: ExtSliderState::default(),
            hook_rainbow_width: ExtSliderState::default(),
            hook_bolt_arc_id: UiId::new_unique(),
            hook_bolt_jitter: ExtSliderState::default(),
            hook_bolt_branches: ExtSliderState::default(),
            hook_bolt_sparks: ExtSliderState::default(),
            hook_bolt_color: ExtColorPickerState::default(),
            weapon_swap_dd: ExtDropDownState::default(),
            weapon_swap_target: ExtToggleSelectorState::default(),
            weapon_idle_id: UiId::new_unique(),
            weapon_idle_others_id: UiId::new_unique(),
            weapon_idle_delay: ExtSliderState::default(),
        }
    }
}

pub(super) fn render_death_spawn_box(
    ui: &mut UiCtx<'_>,
    scroll: &mut ScrollRegion,
    col: &mut UiRect,
    state: &mut VisualsAnimUiState,
    cfg: &mut ExtentedConfig,
    host: &mut dyn ExtentedUiHost,
) -> bool {
    let death_on = cfg.death_anim != DEATH_ANIM_OFF;
    let spawn_on = cfg.spawn_anim != SPAWN_ANIM_OFF;
    let show_legacy = ui.gfx.supports_vulkan_fx() && (death_on || spawn_on);
    let rows = 2 + if death_on { 3 } else { 0 } + if spawn_on { 3 } else { 0 } + usize::from(show_legacy);
    let (mut area, clipped) = begin_section_box(
        ui,
        scroll,
        col,
        &host.localize("Death & Respawn FX"),
        rows,
        SectionBoxOptions::default(),
        host,
    );
    if clipped {
        return false;
    }

    let mut changed = false;
    let own = host.localize("Own");
    let all = host.localize("All");

    let r_death = next_row(&mut area);
    let death_modes = [
        host.localize("Off"),
        host.localize("Shatter"),
        host.localize("Dissolve"),
    ];
    let death_refs: Vec<&str> = death_modes.iter().map(String::as_str).collect();
    let new_death = ext_dropdown(
        ui,
        host,
        &mut state.death_anim_dd,
        &r_death,
        &host.localize("Death animation"),
        cfg.death_anim.clamp(0, 2),
        &death_refs,
        &CMD_DEATH_ANIM,
    );
    if new_death != cfg.death_anim {
        cfg.death_anim = new_death;
        changed = true;
    }
    if death_on {
        let r = next_row(&mut area);
        changed |= ext_toggle_selector(
            ui,
            host,
            &mut state.death_target,
            &r,
            &host.localize("Death target"),
            &mut cfg.death_anim_target,
            [own.as_str(), all.as_str()],
            ToggleSelectorLayout::default(),
            &CMD_DEATH_ANIM_TARGET,
        );
        let r = next_row(&mut area);
        changed |= ext_slider(
            ui,
            host,
            &state.death_duration,
            &mut cfg.death_anim_duration,
            &r,
            &host.localize("Death duration"),
            200,
            2000,
            0,
            "ms",
            &CMD_DEATH_ANIM_DURATION,
        );
        let r = next_row(&mut area);
        changed |= ext_checkbox(
            ui,
            host,
            state.death_hide_particles_id,
            &host.localize("Hide vanilla blood"),
            &mut cfg.death_anim_hide_particles,
            &r,
            ROW_HEIGHT,
            &CMD_DEATH_ANIM_HIDE_PARTICLES,
        );
    }

    let r_spawn = next_row(&mut area);
    let spawn_modes = [
        host.localize("Off"),
        host.localize("Divine beam"),
        host.localize("White flash"),
    ];
    let spawn_refs: Vec<&str> = spawn_modes.iter().map(String::as_str).collect();
    let new_spawn = ext_dropdown(
        ui,
        host,
        &mut state.spawn_anim_dd,
        &r_spawn,
        &host.localize("Respawn animation"),
        cfg.spawn_anim.clamp(0, 2),
        &spawn_refs,
        &CMD_SPAWN_ANIM,
    );
    if new_spawn != cfg.spawn_anim {
        cfg.spawn_anim = new_spawn;
        changed = true;
    }
    if spawn_on {
        let r = next_row(&mut area);
        changed |= ext_toggle_selector(
            ui,
            host,
            &mut state.spawn_target,
            &r,
            &host.localize("Respawn target"),
            &mut cfg.spawn_anim_target,
            [own.as_str(), all.as_str()],
            ToggleSelectorLayout::default(),
            &CMD_SPAWN_ANIM_TARGET,
        );
        let r = next_row(&mut area);
        let lbl = host.localize("Beam color");
        changed |= ext_color_picker(
            ui,
            host,
            &state.spawn_color,
            &r,
            &lbl,
            &mut cfg.spawn_anim_color,
            unpack_hsla_color(DEFAULT_SPAWN_ANIM_COLOR, 1.0),
            &CMD_SPAWN_ANIM_COLOR,
        );
        let r = next_row(&mut area);
        changed |= ext_checkbox(
            ui,
            host,
            state.spawn_hide_particles_id,
            &host.localize("Hide vanilla spawn FX"),
            &mut cfg.spawn_anim_hide_particles,
            &r,
            ROW_HEIGHT,
            &CMD_SPAWN_ANIM_HIDE_PARTICLES,
        );
    }

    if show_legacy {
        let r = next_row(&mut area);
        changed |= ext_checkbox(
            ui,
            host,
            state.death_spawn_legacy_id,
            &host.localize("Legacy effects"),
            &mut cfg.death_spawn_legacy_fx,
            &r,
            ROW_HEIGHT,
            &CMD_DEATH_SPAWN_LEGACY_FX,
        );
    }

    changed
}

pub(super) fn render_custom_hook_box(
    ui: &mut UiCtx<'_>,
    scroll: &mut ScrollRegion,
    col: &mut UiRect,
    state: &mut VisualsAnimUiState,
    cfg: &mut ExtentedConfig,
    host: &mut dyn ExtentedUiHost,
) -> bool {
    let style_on = cfg.hook_style != HOOK_STYLE_OFF;
    let style_rows = match cfg.hook_style {
        HOOK_STYLE_WHIRLWIND => 9,
        HOOK_STYLE_RAINBOW => 4,
        HOOK_STYLE_MAGIC | HOOK_STYLE_LIGHTNING => 5,
        _ => 0,
    };
    let rows = 1 + if style_on { 7 + style_rows } else { 0 };
    let Some(mut area) = begin_vulkan_only_section_box(
        ui,
        scroll,
        col,
        &host.localize("Hook FX"),
        rows,
        SectionBoxOptions::default(),
        host,
    ) else {
        return false;
    };

    let mut changed = false;

    let r_style = next_row(&mut area);
    let styles = [
        host.localize("Off"),
        host.localize("Whirlwind"),
        host.localize("Magic"),
        host.localize("Rainbow"),
        host.localize("Lightning"),
    ];
    let style_refs: Vec<&str> = styles.iter().map(String::as_str).collect();
    let next_style = ext_dropdown(
        ui,
        host,
        &mut state.hook_style_dd,
        &r_style,
        &host.localize("Hook style"),
        cfg.hook_style.clamp(0, 4),
        &style_refs,
        &CMD_HOOK_STYLE,
    );
    if next_style != cfg.hook_style {
        cfg.hook_style = next_style;
        changed = true;
    }

    if !style_on {
        return changed;
    }

    let own = host.localize("Own");
    let all = host.localize("All");
    let r = next_row(&mut area);
    changed |= ext_toggle_selector(
        ui,
        host,
        &mut state.hook_target,
        &r,
        &host.localize("Show for"),
        &mut cfg.hook_target,
        [own.as_str(), all.as_str()],
        ToggleSelectorLayout::default(),
        &CMD_HOOK_TARGET,
    );

    let r = next_row(&mut area);
    changed |= ext_checkbox(
        ui,
        host,
        state.hook_rope_id,
        &host.localize("Style the hook"),
        &mut cfg.hook_rope,
        &r,
        ROW_HEIGHT,
        &CMD_HOOK_ROPE,
    );
    let r = next_row(&mut area);
    changed |= ext_checkbox(
        ui,
        host,
        state.hook_tip_id,
        &host.localize("Style the tip"),
        &mut cfg.hook_tip,
        &r,
        ROW_HEIGHT,
        &CMD_HOOK_TIP,
    );
    let r = next_row(&mut area);
    changed |= ext_checkbox(
        ui,
        host,
        state.hook_tee_grab_id,
        &host.localize("Tee grab tether"),
        &mut cfg.hook_tee_grab,
        &r,
        ROW_HEIGHT,
        &CMD_HOOK_TEE_GRAB,
    );
    let r = next_row(&mut area);
    changed |= ext_checkbox(
        ui,
        host,
        state.hook_tee_grab_box_id,
        &host.localize("Tee grab brackets"),
        &mut cfg.hook_tee_grab_box,
        &r,
        ROW_HEIGHT,
        &CMD_HOOK_TEE_GRAB_BOX,
    );
    let r = next_row(&mut area);
    changed |= ext_slider(
        ui,
        host,
        &state.hook_charge_time,
        &mut cfg.hook_charge_time,
        &r,
        &host.localize("Grow time"),
        200,
        4000,
        0,
        "ms",
        &CMD_HOOK_CHARGE_TIME,
    );
    let r = next_row(&mut area);
    changed |= ext_slider(
        ui,
        host,
        &state.hook_size,
        &mut cfg.hook_size,
        &r,
        &host.localize("Size"),
        50,
        200,
        0,
        "%",
        &CMD_HOOK_SIZE,
    );

    changed |= render_hook_style_details(ui, &mut area, state, cfg, host);
    changed
}

fn render_hook_style_details(
    ui: &mut UiCtx<'_>,
    area: &mut UiRect,
    state: &mut VisualsAnimUiState,
    cfg: &mut ExtentedConfig,
    host: &mut dyn ExtentedUiHost,
) -> bool {
    let mut changed = false;
    match cfg.hook_style {
        HOOK_STYLE_WHIRLWIND => {
            let r = next_row(area);
            changed |= ext_checkbox(ui, host, state.hook_wind_burst_id, &host.localize("Grab gust"), &mut cfg.hook_wind_burst, &r, ROW_HEIGHT, &CMD_HOOK_WIND_BURST);
            let r = next_row(area);
            changed |= ext_checkbox(ui, host, state.hook_wind_eye_id, &host.localize("Vortex eye"), &mut cfg.hook_wind_eye, &r, ROW_HEIGHT, &CMD_HOOK_WIND_EYE);
            let r = next_row(area);
            changed |= ext_slider(ui, host, &state.hook_wind_density, &mut cfg.hook_wind_density, &r, &host.localize("Wind lines"), 25, 300, 0, "%", &CMD_HOOK_WIND_DENSITY);
            let r = next_row(area);
            changed |= ext_slider(ui, host, &state.hook_wind_spin, &mut cfg.hook_wind_spin, &r, &host.localize("Spin speed"), 25, 300, 0, "%", &CMD_HOOK_WIND_SPIN);
            let r = next_row(area);
            changed |= ext_slider(ui, host, &state.hook_wind_thickness, &mut cfg.hook_wind_thickness, &r, &host.localize("Line thickness"), 25, 300, 0, "%", &CMD_HOOK_WIND_THICKNESS);
            let r = next_row(area);
            changed |= ext_slider(ui, host, &state.hook_wind_opacity, &mut cfg.hook_wind_opacity, &r, &host.localize("Wind opacity"), 10, 100, 0, "%", &CMD_HOOK_WIND_OPACITY);
            let r = next_row(area);
            changed |= ext_slider(ui, host, &state.hook_wind_leaves, &mut cfg.hook_wind_leaf_amount, &r, &host.localize("Leaves"), 0, 300, 0, "%", &CMD_HOOK_WIND_LEAF_AMOUNT);
            let r = next_row(area);
            changed |= ext_slider(ui, host, &state.hook_wind_dust, &mut cfg.hook_wind_dust, &r, &host.localize("Dust"), 0, 300, 0, "%", &CMD_HOOK_WIND_DUST);
            let r = next_row(area);
            let lbl = host.localize("Wind color");
            changed |= ext_color_picker(ui, host, &state.hook_wind_color, &r, &lbl, &mut cfg.hook_wind_color, unpack_hsla_color(DEFAULT_HOOK_WIND_COLOR, 1.0), &CMD_HOOK_WIND_COLOR);
        }
        HOOK_STYLE_MAGIC => {
            let r = next_row(area);
            changed |= ext_checkbox(ui, host, state.hook_magic_runes_id, &host.localize("Runes"), &mut cfg.hook_magic_runes, &r, ROW_HEIGHT, &CMD_HOOK_MAGIC_RUNES);
            let r = next_row(area);
            changed |= ext_slider(ui, host, &state.hook_magic_intensity, &mut cfg.hook_magic_intensity, &r, &host.localize("Brightness"), 50, 250, 0, "%", &CMD_HOOK_MAGIC_INTENSITY);
            let r = next_row(area);
            changed |= ext_slider(ui, host, &state.hook_magic_spin, &mut cfg.hook_magic_spin, &r, &host.localize("Spin"), 25, 300, 0, "%", &CMD_HOOK_MAGIC_SPIN);
            let r = next_row(area);
            changed |= ext_slider(ui, host, &state.hook_magic_sparkles, &mut cfg.hook_magic_sparkles, &r, &host.localize("Sparkles"), 0, 300, 0, "%", &CMD_HOOK_MAGIC_SPARKLES);
            let r = next_row(area);
            let lbl = host.localize("Spell color");
            changed |= ext_color_picker(ui, host, &state.hook_magic_color, &r, &lbl, &mut cfg.hook_magic_color, unpack_hsla_color(DEFAULT_HOOK_MAGIC_COLOR, 1.0), &CMD_HOOK_MAGIC_COLOR);
        }
        HOOK_STYLE_RAINBOW => {
            let r = next_row(area);
            changed |= ext_checkbox(ui, host, state.hook_rainbow_rays_id, &host.localize("Rays"), &mut cfg.hook_rainbow_rays, &r, ROW_HEIGHT, &CMD_HOOK_RAINBOW_RAYS);
            let r = next_row(area);
            changed |= ext_slider(ui, host, &state.hook_rainbow_speed, &mut cfg.hook_rainbow_speed, &r, &host.localize("Flow"), 25, 300, 0, "%", &CMD_HOOK_RAINBOW_SPEED);
            let r = next_row(area);
            changed |= ext_slider(ui, host, &state.hook_rainbow_glitter, &mut cfg.hook_rainbow_glitter, &r, &host.localize("Glitter"), 0, 300, 0, "%", &CMD_HOOK_RAINBOW_GLITTER);
            let r = next_row(area);
            changed |= ext_slider(ui, host, &state.hook_rainbow_width, &mut cfg.hook_rainbow_width, &r, &host.localize("Ribbon width"), 50, 250, 0, "%", &CMD_HOOK_RAINBOW_WIDTH);
        }
        HOOK_STYLE_LIGHTNING => {
            let r = next_row(area);
            changed |= ext_checkbox(ui, host, state.hook_bolt_arc_id, &host.localize("Wall arcs"), &mut cfg.hook_bolt_arc, &r, ROW_HEIGHT, &CMD_HOOK_BOLT_ARC);
            let r = next_row(area);
            changed |= ext_slider(ui, host, &state.hook_bolt_jitter, &mut cfg.hook_bolt_jitter, &r, &host.localize("Jitter"), 25, 300, 0, "%", &CMD_HOOK_BOLT_JITTER);
            let r = next_row(area);
            changed |= ext_slider(ui, host, &state.hook_bolt_branches, &mut cfg.hook_bolt_branches, &r, &host.localize("Forks"), 0, 6, 0, "", &CMD_HOOK_BOLT_BRANCHES);
            let r = next_row(area);
            changed |= ext_slider(ui, host, &state.hook_bolt_sparks, &mut cfg.hook_bolt_sparks, &r, &host.localize("Sparks"), 0, 300, 0, "%", &CMD_HOOK_BOLT_SPARKS);
            let r = next_row(area);
            let lbl = host.localize("Lightning color");
            changed |= ext_color_picker(ui, host, &state.hook_bolt_color, &r, &lbl, &mut cfg.hook_bolt_color, unpack_hsla_color(DEFAULT_HOOK_BOLT_COLOR, 1.0), &CMD_HOOK_BOLT_COLOR);
        }
        _ => {}
    }
    let _ = ColorRgba::new(1.0, 1.0, 1.0, 1.0);
    changed
}

pub(super) fn render_weapon_anim_box(
    ui: &mut UiCtx<'_>,
    scroll: &mut ScrollRegion,
    col: &mut UiRect,
    state: &mut VisualsAnimUiState,
    cfg: &mut ExtentedConfig,
    host: &mut dyn ExtentedUiHost,
) -> bool {
    let swap_on = cfg.weapon_swap_anim != WEAPON_SWAP_OFF;
    let idle_on = cfg.weapon_idle_anim != 0;
    let rows = 2 + usize::from(swap_on) + if idle_on { 2 } else { 0 };
    let (mut area, clipped) = begin_section_box(
        ui,
        scroll,
        col,
        &host.localize("Weapon Animations"),
        rows,
        SectionBoxOptions::default(),
        host,
    );
    if clipped {
        return false;
    }

    let mut changed = false;
    let own = host.localize("Own");
    let all = host.localize("All");

    let r_swap = next_row(&mut area);
    let swap_modes = [
        host.localize("Off"),
        host.localize("Brief"),
        host.localize("Normal"),
        host.localize("Full"),
    ];
    let swap_refs: Vec<&str> = swap_modes.iter().map(String::as_str).collect();
    let new_swap = ext_dropdown(
        ui,
        host,
        &mut state.weapon_swap_dd,
        &r_swap,
        &host.localize("Swap animation"),
        cfg.weapon_swap_anim.clamp(0, 3),
        &swap_refs,
        &CMD_WEAPON_SWAP_ANIM,
    );
    if new_swap != cfg.weapon_swap_anim {
        cfg.weapon_swap_anim = new_swap;
        changed = true;
    }
    if swap_on {
        let r = next_row(&mut area);
        changed |= ext_toggle_selector(
            ui,
            host,
            &mut state.weapon_swap_target,
            &r,
            &host.localize("Swap target"),
            &mut cfg.weapon_swap_target,
            [own.as_str(), all.as_str()],
            ToggleSelectorLayout::default(),
            &CMD_WEAPON_SWAP_TARGET,
        );
    }

    let r_idle = next_row(&mut area);
    changed |= ext_checkbox(
        ui,
        host,
        state.weapon_idle_id,
        &host.localize("Weapon idle animations"),
        &mut cfg.weapon_idle_anim,
        &r_idle,
        ROW_HEIGHT,
        &CMD_WEAPON_IDLE_ANIM,
    );
    if idle_on {
        let r = next_row(&mut area);
        changed |= ext_checkbox(
            ui,
            host,
            state.weapon_idle_others_id,
            &host.localize("Idle for other players"),
            &mut cfg.weapon_idle_others,
            &r,
            ROW_HEIGHT,
            &CMD_WEAPON_IDLE_OTHERS,
        );
        let r = next_row(&mut area);
        changed |= ext_slider(
            ui,
            host,
            &state.weapon_idle_delay,
            &mut cfg.weapon_idle_delay,
            &r,
            &host.localize("Idle delay"),
            WEAPON_IDLE_DELAY_MIN_S,
            WEAPON_IDLE_DELAY_MAX_S,
            0,
            "s",
            &CMD_WEAPON_IDLE_DELAY,
        );
    }

    changed
}
