use renet_console::Config;
use renet_extented::features::gores::{GoresCharacter, GoresInputEnv, GoresSettings};
use renet_gameclient::components::controls::{Controls, InputVar, SnapInputEnv};
use renet_gameclient::state::read_obj;
use renet_net::time::time_freq;
use renet_protocol::game::*;

fn settings() -> GoresSettings {
    GoresSettings {
        enabled: true,
        buffer: true,
        return_delay_ms: 0,
    }
}

fn environment(tick: i32, weapon: i32) -> GoresInputEnv {
    let mut weapons = [false; NUM_WEAPONS as usize];
    weapons[WEAPON_HAMMER as usize] = true;
    weapons[WEAPON_GUN as usize] = true;
    GoresInputEnv {
        tick,
        tick_speed: 50,
        playing: true,
        character: Some(GoresCharacter {
            tick: tick - 1,
            active_weapon: weapon,
            input_weapon: weapon + 1,
            queued_weapon: -1,
            reload_timer: 0,
            attack_tick: 0,
            weapons,
            can_fire: true,
        }),
    }
}

fn snap_env(tick: i32) -> SnapInputEnv {
    SnapInputEnv {
        now: i64::from(tick) * time_freq() / 50,
        ..Default::default()
    }
}

fn raw_input(weapon: i32, fire: i32) -> NetObjPlayerInput {
    NetObjPlayerInput {
        wanted_weapon: weapon + 1,
        fire,
        target_x: 1,
        ..Default::default()
    }
}

fn snap(
    controls: &mut Controls,
    dummy: usize,
    env: GoresInputEnv,
) -> (i32, NetObjPlayerInput, bool) {
    let mut data = [0; 10];
    let (size, fire) = controls.snap_input_with_gores(
        &Config::default(),
        dummy,
        snap_env(env.tick),
        settings(),
        env,
        &mut NetObjPlayerInput::default(),
        &mut data,
    );
    (size, read_obj(&data), fire)
}

fn assert_ordinary_laser_input_across_pause(settings: GoresSettings) {
    let mut ordinary = Controls::default();
    ordinary.input_data[0] = raw_input(WEAPON_LASER, 1);
    let mut extended = ordinary.clone();
    let mut ordinary_dummy = NetObjPlayerInput::default();
    let mut extended_dummy = ordinary_dummy;
    for i in [
        (10, 1, true),
        (13, 1, false),
        (16, 2, false),
        (19, 3, false),
        (22, 3, true),
        (25, 4, true),
    ] {
        let (tick, raw_fire, playing) = i;
        ordinary.input_data[0].fire = raw_fire;
        extended.input_data[0].fire = raw_fire;
        let env = snap_env(tick);
        let mut gores_env = environment(tick, WEAPON_LASER);
        gores_env.playing = playing;
        gores_env.character.as_mut().unwrap().weapons[WEAPON_LASER as usize] = true;
        let mut ordinary_data = [0; 10];
        let mut extended_data = [0; 10];
        let expected = ordinary.snap_input_with(
            &Config::default(),
            0,
            env,
            &mut ordinary_dummy,
            &mut ordinary_data,
        );
        let (actual, fire) = extended.snap_input_with_gores(
            &Config::default(),
            0,
            env,
            settings,
            gores_env,
            &mut extended_dummy,
            &mut extended_data,
        );
        assert!(!fire);
        assert!(expected > 0);
        assert_eq!(actual, expected);
        assert_eq!(extended_data, ordinary_data, "tick {tick}");
        assert_eq!(extended.input_data, ordinary.input_data);
    }
}

#[test]
fn disabled_mode_matches_original_held_laser_fire_across_pause() {
    assert_ordinary_laser_input_across_pause(GoresSettings {
        enabled: false,
        ..settings()
    });
}

#[test]
fn enabled_mode_preserves_ordinary_held_laser_fire_across_pause() {
    assert_ordinary_laser_input_across_pause(settings());
}

#[test]
fn automatic_selection_and_return_are_sent_without_physical_changes() {
    let mut controls = Controls::default();
    controls.input_data[0] = raw_input(WEAPON_HAMMER, 2);
    let (_, prepared, fire) = snap(&mut controls, 0, environment(10, WEAPON_GUN));
    assert_eq!(prepared.wanted_weapon, WEAPON_HAMMER + 1);
    assert!(!fire);
    let mut env = environment(11, WEAPON_GUN);
    env.character.as_mut().unwrap().input_weapon = WEAPON_HAMMER + 1;
    let (size, _, _) = snap(&mut controls, 0, env);
    assert!(size > 0);
    let (_, hammer, fire) = snap(&mut controls, 0, environment(12, WEAPON_HAMMER));
    assert!(fire);
    controls.gores[0].record_shot(12, Some(6));
    for i in 13..17 {
        snap(&mut controls, 0, environment(i, WEAPON_HAMMER));
    }
    let (size, returned, fire) = snap(&mut controls, 0, environment(17, WEAPON_HAMMER));
    assert!(size > 0);
    assert!(!fire);
    assert_eq!(returned.wanted_weapon, WEAPON_GUN + 1);
    assert_eq!(returned.fire, hammer.fire);
    assert_eq!(controls.input_data[0].wanted_weapon, WEAPON_HAMMER + 1);
    assert_eq!(controls.input_data[0].fire, 2);
}

#[test]
fn main_and_dummy_have_independent_selections_and_hit_buffers() {
    let mut controls = Controls::default();
    controls.input_data[0] = raw_input(WEAPON_HAMMER, 2);
    controls.input_data[1] = raw_input(WEAPON_GUN, 0);
    snap(&mut controls, 0, environment(10, WEAPON_GUN));
    let (_, gun, fire) = snap(&mut controls, 1, environment(11, WEAPON_GUN));
    assert!(!fire);
    assert_eq!(gun, controls.input_data[1]);
    let (_, _, fire) = snap(&mut controls, 0, environment(12, WEAPON_HAMMER));
    assert!(fire);
}

#[test]
fn copy_moves_remain_physical_instead_of_copying_the_automatic_gun() {
    let mut controls = Controls::default();
    controls.input_data[0] = raw_input(WEAPON_HAMMER, 2);
    let config = Config {
        cl_dummy_copy_moves: 1,
        ..Default::default()
    };
    let mut dummy = NetObjPlayerInput::default();
    let mut data = [0; 10];
    let (size, fire) = controls.snap_input_with_gores(
        &config,
        0,
        snap_env(10),
        settings(),
        environment(10, WEAPON_GUN),
        &mut dummy,
        &mut data,
    );
    assert!(size > 0);
    assert!(!fire);
    assert_eq!(dummy.wanted_weapon, WEAPON_HAMMER + 1);
    assert_eq!(dummy.fire, 2);
    assert_eq!(read_obj::<NetObjPlayerInput>(&data).fire, 0);
}

#[test]
fn opening_menu_or_chat_cancels_prepared_hit_without_a_gun_fire_edge() {
    for i in [false, true] {
        let mut controls = Controls::default();
        controls.input_data[0] = raw_input(WEAPON_HAMMER, 1);
        snap(&mut controls, 0, environment(10, WEAPON_GUN));
        let mut env = environment(11, WEAPON_HAMMER);
        env.playing = false;
        let menu = SnapInputEnv {
            menus_active: i,
            chat_active: !i,
            ..snap_env(11)
        };
        let mut data = [0; 10];
        let (_, fire) = controls.snap_input_with_gores(
            &Config::default(),
            0,
            menu,
            settings(),
            env,
            &mut NetObjPlayerInput::default(),
            &mut data,
        );
        let input: NetObjPlayerInput = read_obj(&data);
        assert!(!fire);
        assert_eq!(input.wanted_weapon, WEAPON_GUN + 1);
        assert_eq!(input.fire & 1, 0);
        let (_, _, fire) = snap(&mut controls, 0, environment(30, WEAPON_GUN));
        assert!(!fire);
    }
}

#[test]
fn pausing_cancels_prepared_hit_without_replaying_held_fire() {
    let mut controls = Controls::default();
    controls.input_data[0] = raw_input(WEAPON_HAMMER, 1);
    snap(&mut controls, 0, environment(10, WEAPON_GUN));
    let mut env = environment(11, WEAPON_HAMMER);
    env.playing = false;
    let (_, paused, fire) = snap(&mut controls, 0, env);
    assert!(!fire);
    assert_eq!(paused.wanted_weapon, WEAPON_GUN + 1);
    assert_eq!(paused.fire & 1, 0);
    let (_, resumed, fire) = snap(&mut controls, 0, environment(14, WEAPON_HAMMER));
    assert!(!fire);
    assert_eq!(resumed.wanted_weapon, WEAPON_GUN + 1);
    assert_eq!(resumed.fire, paused.fire);
    controls.input_data[0].fire = 2;
    snap(&mut controls, 0, environment(17, WEAPON_GUN));
    controls.input_data[0].fire = 3;
    snap(&mut controls, 0, environment(20, WEAPON_GUN));
    let (_, _, fire) = snap(&mut controls, 0, environment(23, WEAPON_HAMMER));
    assert!(fire);
}

#[test]
fn pausing_cancels_buffered_hit_during_reload() {
    let mut controls = Controls::default();
    controls.input_data[0] = raw_input(WEAPON_HAMMER, 2);
    snap(&mut controls, 0, environment(10, WEAPON_GUN));
    let (_, _, fire) = snap(&mut controls, 0, environment(11, WEAPON_HAMMER));
    assert!(fire);
    controls.gores[0].record_shot(11, Some(6));
    controls.input_data[0].fire = 3;
    snap(&mut controls, 0, environment(12, WEAPON_HAMMER));
    let mut env = environment(13, WEAPON_HAMMER);
    env.playing = false;
    let (_, paused, fire) = snap(&mut controls, 0, env);
    assert!(!fire);
    assert_eq!(paused.wanted_weapon, WEAPON_GUN + 1);
    let (_, resumed, fire) = snap(&mut controls, 0, environment(20, WEAPON_HAMMER));
    assert!(!fire);
    assert_eq!(resumed.wanted_weapon, WEAPON_GUN + 1);
    assert_eq!(resumed.fire, paused.fire);
}

#[test]
fn player_death_does_not_change_normal_fire_when_mode_is_disabled() {
    let mut controls = Controls::default();
    controls.input_data[0] = raw_input(WEAPON_GUN, 1);
    let disabled = GoresSettings {
        enabled: false,
        ..settings()
    };
    let mut data = [0; 10];
    let mut dummy = NetObjPlayerInput::default();
    controls.snap_input_with_gores(
        &Config::default(),
        0,
        snap_env(10),
        disabled,
        environment(10, WEAPON_GUN),
        &mut dummy,
        &mut data,
    );
    controls.on_player_death();
    controls.snap_input_with_gores(
        &Config::default(),
        0,
        snap_env(13),
        disabled,
        environment(13, WEAPON_GUN),
        &mut dummy,
        &mut data,
    );
    assert_eq!(read_obj::<NetObjPlayerInput>(&data).fire, 1);
}

#[test]
fn disabled_mode_matches_original_snap_input_across_menu_reset() {
    let mut ordinary = Controls::default();
    let mut extended = ordinary.clone();
    let disabled = GoresSettings {
        enabled: false,
        ..settings()
    };
    let mut ordinary_dummy = NetObjPlayerInput::default();
    let mut extended_dummy = ordinary_dummy;
    for i in 1..10 {
        ordinary.input_data[0].fire = i;
        extended.input_data[0].fire = i;
        let env = SnapInputEnv {
            chat_active: i == 5,
            menus_active: i == 7,
            ..snap_env(i + 10)
        };
        let mut ordinary_data = [0; 10];
        let mut extended_data = [0; 10];
        let expected = ordinary.snap_input_with(
            &Config::default(),
            0,
            env,
            &mut ordinary_dummy,
            &mut ordinary_data,
        );
        let gores_env = GoresInputEnv {
            playing: !env.chat_active && !env.menus_active,
            ..environment(i + 10, WEAPON_GUN)
        };
        let (actual, fire) = extended.snap_input_with_gores(
            &Config::default(),
            0,
            env,
            disabled,
            gores_env,
            &mut extended_dummy,
            &mut extended_data,
        );
        assert!(!fire);
        assert_eq!(actual, expected);
        if actual > 0 {
            assert_eq!(extended_data, ordinary_data);
        }
    }
}

#[test]
fn wheel_keeps_relative_copy_moves_but_uses_logical_selection_locally() {
    let mut controls = Controls::default();
    controls.gores[0].select_weapon(WEAPON_HAMMER);
    controls.input_data[0] = raw_input(WEAPON_HAMMER, 0);
    controls.key_input_counter(false, InputVar::NextWeapon, 0, 1, false, false, false);
    controls.key_input_counter(false, InputVar::NextWeapon, 0, 0, false, false, false);
    controls.input_data[0].wanted_weapon = 0;
    let config = Config {
        cl_dummy_copy_moves: 1,
        ..Default::default()
    };
    let mut dummy = NetObjPlayerInput::default();
    let mut data = [0; 10];
    controls.snap_input_with_gores(
        &config,
        0,
        snap_env(10),
        settings(),
        environment(10, WEAPON_GUN),
        &mut dummy,
        &mut data,
    );
    let input: NetObjPlayerInput = read_obj(&data);
    assert_eq!(input.next_weapon, 0);
    assert_eq!(input.wanted_weapon, WEAPON_GUN + 1);
    assert_eq!(dummy.wanted_weapon, 0);
    assert_eq!(dummy.next_weapon, 2);
}
