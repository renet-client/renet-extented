use renet_extented::features::gores::{GoresCharacter, GoresInputEnv, GoresSettings, GoresState};
use renet_game::gamecore::count_input;
use renet_protocol::game::*;

fn settings(buffer: bool) -> GoresSettings {
    GoresSettings {
        enabled: true,
        buffer,
        return_delay_ms: 0,
    }
}

fn environment(tick: i32, weapon: i32) -> GoresInputEnv {
    let mut weapons = [false; NUM_WEAPONS as usize];
    weapons[WEAPON_HAMMER as usize] = true;
    weapons[WEAPON_GUN as usize] = true;
    weapons[WEAPON_LASER as usize] = true;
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

fn hammer_input(fire: i32) -> NetObjPlayerInput {
    NetObjPlayerInput {
        wanted_weapon: WEAPON_HAMMER + 1,
        fire,
        target_x: 1,
        ..Default::default()
    }
}

fn start_hit(state: &mut GoresState, buffer: bool) -> i32 {
    state.select_weapon(WEAPON_HAMMER);
    let prepare = state.transform(
        &hammer_input(2),
        settings(buffer),
        environment(10, WEAPON_GUN),
    );
    assert_eq!(prepare.input.wanted_weapon, WEAPON_HAMMER + 1);
    assert_eq!(prepare.input.fire, 0);
    let shot = state.transform(
        &hammer_input(2),
        settings(buffer),
        environment(11, WEAPON_HAMMER),
    );
    assert!(shot.fire);
    assert_eq!(count_input(prepare.input.fire, shot.input.fire).presses, 1);
    assert_eq!(shot.input.fire & 1, 0);
    state.record_shot(11, Some(6));
    shot.input.fire
}

#[test]
fn quick_click_survives_preparation_without_gun_fire() {
    let mut state = GoresState::default();
    let fire = start_hit(&mut state, true);
    let waiting = state.transform(
        &hammer_input(2),
        settings(true),
        environment(16, WEAPON_HAMMER),
    );
    assert_eq!(waiting.input.wanted_weapon, WEAPON_GUN + 1);
    let returned = state.transform(
        &hammer_input(2),
        settings(true),
        environment(17, WEAPON_HAMMER),
    );
    assert_eq!(returned.input.wanted_weapon, WEAPON_GUN + 1);
    assert_eq!(count_input(fire, returned.input.fire).presses, 0);
}

#[test]
fn return_delay_is_added_after_reload_and_rounded_up() {
    let mut state = GoresState::default();
    start_hit(&mut state, true);
    let cfg = GoresSettings {
        return_delay_ms: 50,
        ..settings(true)
    };
    let waiting = state.transform(&hammer_input(2), cfg, environment(19, WEAPON_HAMMER));
    assert_eq!(waiting.input.wanted_weapon, WEAPON_GUN + 1);
    let returned = state.transform(&hammer_input(2), cfg, environment(20, WEAPON_HAMMER));
    assert_eq!(returned.input.wanted_weapon, WEAPON_GUN + 1);
}

#[test]
fn buffer_keeps_only_one_extra_hit() {
    let mut state = GoresState::default();
    let first = start_hit(&mut state, true);
    state.transform(
        &hammer_input(8),
        settings(true),
        environment(12, WEAPON_HAMMER),
    );
    let second = state.transform(
        &hammer_input(8),
        settings(true),
        environment(17, WEAPON_HAMMER),
    );
    assert!(second.fire);
    assert_eq!(count_input(first, second.input.fire).presses, 1);
    state.record_shot(17, Some(16));
    let returned = state.transform(
        &hammer_input(8),
        settings(true),
        environment(33, WEAPON_HAMMER),
    );
    assert!(!returned.fire);
    assert_eq!(returned.input.wanted_weapon, WEAPON_GUN + 1);
}

#[test]
fn disabled_buffer_discards_cooldown_clicks_but_not_initial_hit() {
    let mut state = GoresState::default();
    start_hit(&mut state, false);
    state.transform(
        &hammer_input(4),
        settings(false),
        environment(12, WEAPON_HAMMER),
    );
    let returned = state.transform(
        &hammer_input(4),
        settings(false),
        environment(17, WEAPON_HAMMER),
    );
    assert!(!returned.fire);
    assert_eq!(returned.input.wanted_weapon, WEAPON_GUN + 1);
}

#[test]
fn disabling_buffer_clears_an_already_buffered_hit() {
    let mut state = GoresState::default();
    start_hit(&mut state, true);
    state.transform(
        &hammer_input(4),
        settings(true),
        environment(12, WEAPON_HAMMER),
    );
    let returned = state.transform(
        &hammer_input(4),
        settings(false),
        environment(17, WEAPON_HAMMER),
    );
    assert!(!returned.fire);
    assert_eq!(returned.input.wanted_weapon, WEAPON_GUN + 1);
}

#[test]
fn held_fire_does_not_repeat_or_leak_into_the_gun() {
    let mut state = GoresState::default();
    state.select_weapon(WEAPON_HAMMER);
    let held = hammer_input(1);
    state.transform(&held, settings(true), environment(10, WEAPON_GUN));
    let shot = state.transform(&held, settings(true), environment(11, WEAPON_HAMMER));
    assert!(shot.fire);
    state.record_shot(11, Some(6));
    let returned = state.transform(&held, settings(true), environment(20, WEAPON_HAMMER));
    assert!(!returned.fire);
    assert_eq!(returned.input.fire & 1, 0);
    state.select_weapon(WEAPON_GUN);
    let raw = NetObjPlayerInput {
        wanted_weapon: WEAPON_GUN + 1,
        ..held
    };
    let normal = state.transform(&raw, settings(true), environment(21, WEAPON_GUN));
    assert_eq!(
        count_input(returned.input.fire, normal.input.fire).presses,
        0
    );
    assert_eq!(normal.input.fire & 1, 0);
}

#[test]
fn manual_selection_cancels_pending_and_hud_off_uses_real_weapon() {
    let mut state = GoresState::default();
    start_hit(&mut state, true);
    state.transform(
        &hammer_input(4),
        settings(true),
        environment(12, WEAPON_HAMMER),
    );
    assert_eq!(state.hud_weapon(WEAPON_GUN, true), WEAPON_HAMMER);
    assert_eq!(state.hud_weapon(WEAPON_GUN, false), WEAPON_GUN);
    assert_eq!(state.hud_weapon(WEAPON_HAMMER, false), WEAPON_HAMMER);
    state.select_weapon(WEAPON_LASER);
    let raw = NetObjPlayerInput {
        wanted_weapon: WEAPON_LASER + 1,
        ..hammer_input(4)
    };
    let output = state.transform(&raw, settings(true), environment(17, WEAPON_HAMMER));
    assert!(!output.fire);
    assert_eq!(output.input.wanted_weapon, WEAPON_LASER + 1);
}

#[test]
fn wheel_uses_logical_selection_and_skips_unowned_weapons() {
    let mut state = GoresState::default();
    state.select_weapon(WEAPON_HAMMER);
    let character = environment(10, WEAPON_GUN).character.unwrap();
    assert_eq!(state.cycle_weapon(true, &character), Some(WEAPON_GUN));
    assert_eq!(state.cycle_weapon(true, &character), Some(WEAPON_LASER));
    assert_eq!(state.cycle_weapon(true, &character), Some(WEAPON_HAMMER));
    assert_eq!(state.cycle_weapon(false, &character), Some(WEAPON_LASER));
}

#[test]
fn frozen_input_is_not_deferred_until_unfreeze() {
    let mut state = GoresState::default();
    let mut frozen = environment(10, WEAPON_GUN);
    frozen.character.as_mut().unwrap().can_fire = false;
    state.transform(&hammer_input(2), settings(true), frozen);
    let output = state.transform(
        &hammer_input(2),
        settings(true),
        environment(30, WEAPON_HAMMER),
    );
    assert!(!output.fire);
    assert_eq!(output.input.wanted_weapon, WEAPON_GUN + 1);
}

#[test]
fn reset_cancels_buffer_without_replaying_physical_edges() {
    let mut state = GoresState::default();
    start_hit(&mut state, true);
    state.transform(
        &hammer_input(4),
        settings(true),
        environment(12, WEAPON_HAMMER),
    );
    state.reset(&hammer_input(4));
    let output = state.transform(
        &hammer_input(4),
        settings(true),
        environment(30, WEAPON_HAMMER),
    );
    assert!(!output.fire);
    assert_eq!(output.input.wanted_weapon, WEAPON_GUN + 1);
}

#[test]
fn menu_cancels_the_hit_and_keeps_the_idle_gun() {
    let mut state = GoresState::default();
    start_hit(&mut state, true);
    let mut env = environment(12, WEAPON_HAMMER);
    env.playing = false;
    let cancelled = state.transform(&hammer_input(4), settings(true), env);
    assert!(!cancelled.fire);
    assert_eq!(cancelled.input.wanted_weapon, WEAPON_GUN + 1);
    let resumed = state.transform(
        &hammer_input(4),
        settings(true),
        environment(30, WEAPON_GUN),
    );
    assert!(!resumed.fire);
    assert_eq!(resumed.input.wanted_weapon, WEAPON_GUN + 1);
}

#[test]
fn inactive_connection_gets_a_released_real_weapon_input() {
    let mut state = GoresState::default();
    let first = start_hit(&mut state, true);
    let inactive = state.suspend(&hammer_input(3));
    assert_eq!(inactive.wanted_weapon, WEAPON_GUN + 1);
    assert_eq!(inactive.fire & 1, 0);
    assert_eq!(count_input(first, inactive.fire).presses, 0);
    state.resume(&hammer_input(42), &hammer_input(42));
    let resumed = state.transform(
        &hammer_input(42),
        settings(true),
        environment(30, WEAPON_GUN),
    );
    assert_eq!(resumed.input.fire, 42);
    assert!(!resumed.fire);
}

#[test]
fn same_tick_snapshots_do_not_emit_multiple_hit_phases() {
    let mut state = GoresState::default();
    state.select_weapon(WEAPON_HAMMER);
    let first = state.transform(
        &hammer_input(2),
        settings(true),
        environment(10, WEAPON_GUN),
    );
    let repeated = state.transform(
        &hammer_input(2),
        settings(true),
        environment(10, WEAPON_HAMMER),
    );
    assert_eq!(first.input, repeated.input);
    assert!(!repeated.fire);
}

#[test]
fn normal_weapons_and_disabled_mode_preserve_input() {
    for i in [WEAPON_GUN, WEAPON_LASER] {
        let mut state = GoresState::default();
        let raw = NetObjPlayerInput {
            wanted_weapon: i + 1,
            fire: 1,
            ..hammer_input(0)
        };
        let output = state.transform(&raw, settings(true), environment(10, i));
        assert_eq!(output.input, raw);
        assert!(!output.fire);
    }
    let mut state = GoresState::default();
    let raw = hammer_input(2);
    let disabled = GoresSettings {
        enabled: false,
        ..settings(true)
    };
    assert_eq!(
        state
            .transform(&raw, disabled, environment(10, WEAPON_HAMMER))
            .input,
        raw
    );
}

#[test]
fn fast_input_projection_does_not_restore_suppressed_clicks() {
    let mut state = GoresState::default();
    start_hit(&mut state, true);
    let output = state.transform(
        &hammer_input(2),
        settings(true),
        environment(30, WEAPON_GUN),
    );
    let projected = state.prediction_input(
        &hammer_input(4),
        true,
        environment(31, WEAPON_GUN).character,
    );
    assert_eq!(projected.wanted_weapon, WEAPON_GUN + 1);
    assert_eq!(projected.fire, output.input.fire);
}

#[test]
fn prepared_selection_is_sent_until_the_real_weapon_switches() {
    let mut state = GoresState::default();
    state.select_weapon(WEAPON_HAMMER);
    state.transform(
        &hammer_input(2),
        settings(true),
        environment(10, WEAPON_GUN),
    );
    let mut env = environment(11, WEAPON_GUN);
    env.character.as_mut().unwrap().input_weapon = WEAPON_HAMMER + 1;
    let selecting = state.transform(&hammer_input(2), settings(true), env);
    assert!(selecting.changed);
    assert!(!selecting.fire);
}

#[test]
fn switching_control_preserves_ordinary_held_fire_and_new_edges() {
    let mut state = GoresState::default();
    let raw = NetObjPlayerInput {
        wanted_weapon: WEAPON_GUN + 1,
        ..hammer_input(1)
    };
    state.transform(&raw, settings(true), environment(10, WEAPON_GUN));
    assert_eq!(state.suspend(&raw).fire, 1);
    state.resume(&raw, &NetObjPlayerInput { fire: 7, ..raw });
    let resumed = state.transform(&raw, settings(true), environment(20, WEAPON_GUN));
    assert_eq!(resumed.input.fire, 7);
    let release = NetObjPlayerInput { fire: 2, ..raw };
    assert_eq!(state.suspend(&release).fire, 8);
}

#[test]
fn same_hammer_reselection_does_not_bypass_disabled_buffer() {
    let mut state = GoresState::default();
    start_hit(&mut state, false);
    state.select_weapon(WEAPON_HAMMER);
    let mut env = environment(12, WEAPON_HAMMER);
    env.character.as_mut().unwrap().reload_timer = 5;
    let waiting = state.transform(&hammer_input(4), settings(false), env);
    assert!(!waiting.fire);
    let output = state.transform(
        &hammer_input(4),
        settings(false),
        environment(17, WEAPON_HAMMER),
    );
    assert!(!output.fire);
    assert_eq!(output.input.wanted_weapon, WEAPON_GUN + 1);
}

#[test]
fn selection_is_reconsidered_when_predicted_inventory_catches_up() {
    let mut state = GoresState::default();
    start_hit(&mut state, true);
    let laser = NetObjPlayerInput {
        wanted_weapon: WEAPON_LASER + 1,
        ..hammer_input(2)
    };
    let mut env = environment(12, WEAPON_HAMMER);
    env.character.as_mut().unwrap().weapons[WEAPON_LASER as usize] = false;
    state.transform(&laser, settings(true), env);
    let output = state.transform(&laser, settings(true), environment(13, WEAPON_HAMMER));
    assert_eq!(output.input.wanted_weapon, WEAPON_LASER + 1);
    assert!(!output.fire);
}

#[test]
fn wheel_selection_while_disabled_is_preserved_when_enabling_gores() {
    let mut state = GoresState::default();
    let disabled = GoresSettings {
        enabled: false,
        ..settings(true)
    };
    let initial = NetObjPlayerInput {
        wanted_weapon: 0,
        ..hammer_input(0)
    };
    state.transform(&initial, disabled, environment(10, WEAPON_HAMMER));
    let wheel = NetObjPlayerInput {
        next_weapon: 2,
        ..initial
    };
    state.transform(&wheel, disabled, environment(11, WEAPON_HAMMER));
    state.transform(&wheel, disabled, environment(12, WEAPON_GUN));
    let clicked = NetObjPlayerInput { fire: 2, ..wheel };
    let enabled = state.transform(&clicked, settings(true), environment(13, WEAPON_GUN));
    assert_eq!(enabled.input.wanted_weapon, WEAPON_GUN + 1);
    assert!(!enabled.fire);
}

#[test]
fn consumed_wheel_edges_are_not_replayed_when_disabling_gores() {
    let mut state = GoresState::default();
    state.select_weapon(WEAPON_HAMMER);
    let raw = NetObjPlayerInput {
        next_weapon: 2,
        wanted_weapon: 0,
        ..hammer_input(0)
    };
    let selected = state.transform(&raw, settings(true), environment(10, WEAPON_GUN));
    assert_eq!(selected.input.next_weapon, 0);
    assert_eq!(selected.input.wanted_weapon, WEAPON_GUN + 1);
    let disabled = GoresSettings {
        enabled: false,
        ..settings(true)
    };
    let normal = state.transform(&raw, disabled, environment(11, WEAPON_GUN));
    assert_eq!(normal.input.next_weapon, 0);
    let next = NetObjPlayerInput {
        next_weapon: 4,
        ..raw
    };
    let next = state.transform(&next, disabled, environment(12, WEAPON_GUN));
    assert_eq!(
        count_input(normal.input.next_weapon, next.input.next_weapon).presses,
        1
    );
}

#[test]
fn switching_control_rebases_wheel_counters_to_the_inactive_connection() {
    let mut state = GoresState::default();
    let raw = NetObjPlayerInput {
        wanted_weapon: WEAPON_GUN + 1,
        ..hammer_input(0)
    };
    let sent = NetObjPlayerInput {
        next_weapon: 8,
        prev_weapon: 4,
        ..raw
    };
    state.resume(&raw, &sent);
    let output = state.transform(&raw, settings(true), environment(10, WEAPON_GUN));
    assert_eq!(output.input.next_weapon, 8);
    assert_eq!(output.input.prev_weapon, 4);
}

#[test]
fn fast_input_leaves_unsupported_weapon_input_ordinary() {
    let mut state = GoresState::default();
    start_hit(&mut state, true);
    let mut env = environment(12, WEAPON_NINJA);
    env.character.as_mut().unwrap().weapons[WEAPON_NINJA as usize] = true;
    let output = state.transform(&hammer_input(2), settings(true), env);
    let raw = hammer_input(4);
    let projected = state.prediction_input(&raw, true, env.character);
    assert_eq!(projected.wanted_weapon, raw.wanted_weapon);
    assert_eq!(count_input(output.input.fire, projected.fire).presses, 1);
}

#[test]
fn mid_tick_wheel_to_hammer_does_not_predict_a_gun_shot() {
    let mut state = GoresState::default();
    let gun = NetObjPlayerInput {
        wanted_weapon: WEAPON_GUN + 1,
        ..hammer_input(0)
    };
    let env = environment(10, WEAPON_GUN);
    state.transform(&gun, settings(true), env);
    let wheel = NetObjPlayerInput {
        wanted_weapon: 0,
        prev_weapon: 2,
        fire: 2,
        ..gun
    };
    let projected = state.prediction_input(&wheel, true, env.character);
    assert_eq!(projected.fire, 0);
    assert_eq!(projected.prev_weapon, 0);
    assert_eq!(projected.wanted_weapon, WEAPON_GUN + 1);
}

#[test]
fn rejected_shot_cancels_pending_hits_instead_of_inventing_a_reload() {
    let mut state = GoresState::default();
    state.select_weapon(WEAPON_HAMMER);
    state.transform(
        &hammer_input(4),
        settings(true),
        environment(10, WEAPON_GUN),
    );
    let shot = state.transform(
        &hammer_input(4),
        settings(true),
        environment(11, WEAPON_HAMMER),
    );
    assert!(shot.fire);
    state.record_shot(11, None);
    let rejected = state.transform(
        &hammer_input(4),
        settings(true),
        environment(12, WEAPON_HAMMER),
    );
    assert!(!rejected.fire);
    assert_eq!(rejected.input.wanted_weapon, WEAPON_GUN + 1);
}

#[test]
fn hammer_command_after_wheel_overrides_the_earlier_relative_selection() {
    let mut state = GoresState::default();
    state.transform(
        &hammer_input(0),
        settings(true),
        environment(10, WEAPON_GUN),
    );
    let raw = NetObjPlayerInput {
        next_weapon: 2,
        ..hammer_input(2)
    };
    state.select_weapon(WEAPON_HAMMER);
    let output = state.transform(&raw, settings(true), environment(11, WEAPON_GUN));
    assert_eq!(output.input.wanted_weapon, WEAPON_HAMMER + 1);
    assert!(!output.fire);
    assert_eq!(output.input.fire, 0);
}

#[test]
fn wheel_while_disabling_starts_from_the_actual_gun() {
    let mut state = GoresState::default();
    state.select_weapon(WEAPON_HAMMER);
    let raw = NetObjPlayerInput {
        wanted_weapon: 0,
        ..hammer_input(0)
    };
    state.transform(&raw, settings(true), environment(10, WEAPON_GUN));
    let wheel = NetObjPlayerInput {
        next_weapon: 2,
        ..raw
    };
    let disabled = GoresSettings {
        enabled: false,
        ..settings(true)
    };
    let mut env = environment(11, WEAPON_GUN);
    env.character.as_mut().unwrap().weapons[WEAPON_LASER as usize] = false;
    state.transform(&wheel, disabled, env);
    env.tick = 12;
    env.character.as_mut().unwrap().active_weapon = WEAPON_HAMMER;
    env.character.as_mut().unwrap().input_weapon = WEAPON_HAMMER + 1;
    let click = NetObjPlayerInput { fire: 2, ..wheel };
    let output = state.transform(&click, settings(true), env);
    assert_eq!(output.input.wanted_weapon, WEAPON_HAMMER + 1);
    assert!(output.fire);
}

#[test]
fn respawn_wheel_does_not_start_from_an_unowned_old_weapon() {
    let mut state = GoresState::default();
    state.select_weapon(WEAPON_LASER);
    let laser = NetObjPlayerInput {
        wanted_weapon: WEAPON_LASER + 1,
        ..hammer_input(0)
    };
    state.transform(&laser, settings(true), environment(10, WEAPON_LASER));
    state.reset(&laser);
    let wheel = NetObjPlayerInput {
        wanted_weapon: 0,
        prev_weapon: 2,
        fire: 2,
        ..laser
    };
    let mut env = environment(20, WEAPON_GUN);
    env.character.as_mut().unwrap().weapons[WEAPON_LASER as usize] = false;
    let output = state.transform(&wheel, settings(true), env);
    assert_eq!(output.input.wanted_weapon, WEAPON_HAMMER + 1);
    assert_eq!(state.hud_weapon(WEAPON_GUN, true), WEAPON_HAMMER);
}
