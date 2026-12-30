use renet_game::gamecore::count_input;
use renet_game::prediction::GameWorld;
use renet_protocol::game::*;

use crate::config::ExtentedConfig;

pub use super::gores_prediction::predict_gores_shot;

const WEAPON_SELECTION_INPUTS: u8 = 2;

#[derive(Clone, Copy, Debug, Default)]
pub struct GoresSettings {
    pub enabled: bool,
    pub buffer: bool,
    pub return_delay_ms: i32,
}

impl From<&ExtentedConfig> for GoresSettings {
    fn from(config: &ExtentedConfig) -> Self {
        Self {
            enabled: config.gores_mode != 0,
            buffer: config.gores_buffer != 0,
            return_delay_ms: config.gores_return_delay_ms,
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct GoresCharacter {
    pub tick: i32,
    pub active_weapon: i32,
    pub input_weapon: i32,
    pub queued_weapon: i32,
    pub reload_timer: i32,
    pub attack_tick: i32,
    pub weapons: [bool; NUM_WEAPONS as usize],
    pub can_fire: bool,
}

impl GoresCharacter {
    pub fn from_world(world: &GameWorld, client_id: i32, deepfly: bool) -> Option<Self> {
        let character = world.character(client_id)?;
        Some(Self {
            tick: world.game_tick,
            active_weapon: character.core.active_weapon,
            input_weapon: character.input.wanted_weapon,
            queued_weapon: character.queued_weapon,
            reload_timer: character.reload_timer,
            attack_tick: character.attack_tick,
            weapons: character.core.weapons.map(|weapon| weapon.got),
            can_fire: character.freeze_time == 0
                && !character.core.is_in_freeze
                && (!character.core.deep_frozen || deepfly)
                && character.num_inputs >= 2
                && character.core.weapons[WEAPON_HAMMER as usize].ammo != 0,
        })
    }

    pub fn supports_gores(&self) -> bool {
        self.weapons[WEAPON_HAMMER as usize]
            && self.weapons[WEAPON_GUN as usize]
            && !self.weapons[WEAPON_NINJA as usize]
    }

    fn hammer_ready(&self) -> bool {
        self.can_fire
            && self.active_weapon == WEAPON_HAMMER
            && self.input_weapon == WEAPON_HAMMER + 1
            && (self.queued_weapon == -1 || self.queued_weapon == WEAPON_HAMMER)
            && self.reload_timer == 0
    }
}

#[derive(Clone, Copy, Debug, Default)]
pub struct GoresInputEnv {
    pub tick: i32,
    pub tick_speed: i32,
    pub playing: bool,
    pub character: Option<GoresCharacter>,
}

#[derive(Clone, Copy, Debug)]
pub struct GoresOutput {
    pub input: NetObjPlayerInput,
    pub changed: bool,
    pub fire: bool,
}

#[derive(Clone, Copy, Debug, Default)]
enum HitPhase {
    #[default]
    Idle,
    Preparing,
    Reload {
        shot_tick: i32,
        ready_tick: i32,
    },
}

#[derive(Clone, Debug, Default)]
pub struct GoresState {
    selected_weapon: Option<i32>,
    last_wanted_weapon: i32,
    last_raw_fire: i32,
    last_raw_cycle: [i32; 2],
    outgoing_fire: i32,
    suppress_hold: bool,
    virtual_hammer: bool,
    suspended_selection_inputs: u8,
    phase: HitPhase,
    next_hit: bool,
    last_tick: Option<i32>,
    output: NetObjPlayerInput,
}

impl GoresState {
    pub fn select_weapon(&mut self, weapon: i32) {
        assert!((0..NUM_WEAPONS).contains(&weapon));
        self.last_wanted_weapon = 0;
        if self.selected_weapon == Some(weapon) {
            return;
        }
        self.selected_weapon = Some(weapon);
        self.phase = HitPhase::Idle;
        self.next_hit = false;
    }

    pub fn cycle_weapon(&mut self, next: bool, character: &GoresCharacter) -> Option<i32> {
        let selected = self.selected_weapon.unwrap_or(character.active_weapon);
        let step = if next { 1 } else { -1 };
        for i in 1..=NUM_WEAPONS {
            let weapon = (selected + step * i).rem_euclid(NUM_WEAPONS);
            if character.weapons[weapon as usize] {
                self.select_weapon(weapon);
                return Some(weapon);
            }
        }
        None
    }

    pub fn reset(&mut self, raw: &NetObjPlayerInput) {
        self.phase = HitPhase::Idle;
        self.next_hit = false;
        self.last_raw_fire = raw.fire;
        self.suspended_selection_inputs = 0;
        self.last_raw_cycle = [raw.next_weapon, raw.prev_weapon];
        self.outgoing_fire = released_fire(self.outgoing_fire);
        self.suppress_hold = raw.fire & 1 != 0;
        self.last_tick = None;
    }

    pub fn suspend(&mut self, raw: &NetObjPlayerInput) -> NetObjPlayerInput {
        let mut input = *raw;
        if self.virtual_hammer {
            self.reset(raw);
            // prepare predicted selection, then apply it through direct input.
            self.suspended_selection_inputs = WEAPON_SELECTION_INPUTS;
            input.wanted_weapon = WEAPON_GUN + 1;
            input.next_weapon = self.output.next_weapon;
            input.prev_weapon = self.output.prev_weapon;
        } else {
            self.advance_normal_fire(raw.fire.wrapping_sub(self.last_raw_fire) & INPUT_STATE_MASK);
            let cycle = self.update_wheel(raw, None, false);
            input.next_weapon = cycle[0];
            input.prev_weapon = cycle[1];
            self.last_raw_fire = raw.fire;
            self.phase = HitPhase::Idle;
            self.next_hit = false;
        }
        input.fire = self.outgoing_fire;
        self.virtual_hammer = false;
        self.output = input;
        input
    }

    pub fn take_suspended_send(&mut self) -> bool {
        let pending = self.suspended_selection_inputs > 0;
        self.suspended_selection_inputs = self.suspended_selection_inputs.saturating_sub(1);
        pending
    }

    pub fn cancel_hit(&mut self, raw: &NetObjPlayerInput) {
        if self.virtual_hammer || !matches!(self.phase, HitPhase::Idle) {
            self.reset(raw);
        }
    }

    pub fn resume(&mut self, raw: &NetObjPlayerInput, sent: &NetObjPlayerInput) {
        self.reset(raw);
        self.outgoing_fire = sent.fire & INPUT_STATE_MASK;
        self.suppress_hold = false;
        self.output.next_weapon = sent.next_weapon;
        self.output.prev_weapon = sent.prev_weapon;
        self.output.fire = self.outgoing_fire;
    }

    pub fn hud_weapon(&self, actual: i32, show_hammer: bool) -> i32 {
        if show_hammer && self.virtual_hammer && self.selected_weapon == Some(WEAPON_HAMMER) {
            WEAPON_HAMMER
        } else {
            actual
        }
    }

    pub fn logical_hammer_selected(&self) -> bool {
        self.selected_weapon == Some(WEAPON_HAMMER)
    }

    pub fn transform(
        &mut self,
        raw: &NetObjPlayerInput,
        settings: GoresSettings,
        env: GoresInputEnv,
    ) -> GoresOutput {
        let delta = raw.fire.wrapping_sub(self.last_raw_fire) & INPUT_STATE_MASK;
        let presses = count_input(self.last_raw_fire, raw.fire).presses;
        let eligible = settings.enabled
            && env
                .character
                .is_some_and(|character| character.supports_gores());
        self.reconcile_selection(env.character, eligible);
        let cycle = self.update_wheel(raw, env.character, eligible);
        self.update_selection(raw, env.character);
        self.last_raw_fire = raw.fire;
        let virtual_hammer = eligible && self.selected_weapon == Some(WEAPON_HAMMER);
        let mut input = *raw;
        input.next_weapon = cycle[0];
        input.prev_weapon = cycle[1];
        let mut fire = false;
        if virtual_hammer {
            self.outgoing_fire = released_fire(self.outgoing_fire);
            self.suppress_hold = raw.fire & 1 != 0;
            fire = self.transform_hammer(&mut input, settings, env, presses);
        } else {
            self.phase = HitPhase::Idle;
            self.next_hit = false;
            self.advance_normal_fire(delta);
            if eligible && let Some(weapon) = self.selected_weapon {
                input.wanted_weapon = weapon + 1;
            }
        }
        self.virtual_hammer = virtual_hammer;
        input.fire = self.outgoing_fire;
        let selecting = eligible
            && env.character.is_some_and(|character| {
                character.active_weapon != input.wanted_weapon - 1
                    || character.input_weapon != input.wanted_weapon
            });
        let changed = weapon_input_changed(&self.output, &input) || selecting;
        self.output = input;
        self.last_tick = Some(env.tick);
        GoresOutput {
            input,
            changed,
            fire,
        }
    }

    pub fn record_shot(&mut self, tick: i32, reload: Option<i32>) {
        let Some(reload) = reload else {
            self.phase = HitPhase::Idle;
            self.next_hit = false;
            return;
        };
        assert!(reload >= 0);
        self.phase = HitPhase::Reload {
            shot_tick: tick,
            ready_tick: tick.saturating_add(reload),
        };
    }

    pub fn prediction_input(
        &self,
        raw: &NetObjPlayerInput,
        enabled: bool,
        character: Option<GoresCharacter>,
    ) -> NetObjPlayerInput {
        let mut input = *raw;
        let mut projected = self.clone();
        let eligible = enabled && character.is_some_and(|character| character.supports_gores());
        projected.reconcile_selection(character, eligible);
        let cycle = projected.update_wheel(raw, character, eligible);
        projected.update_selection(raw, character);
        input.next_weapon = cycle[0];
        input.prev_weapon = cycle[1];
        if eligible && projected.selected_weapon == Some(WEAPON_HAMMER) {
            input.wanted_weapon = if self.virtual_hammer {
                self.output.wanted_weapon
            } else {
                WEAPON_GUN + 1
            };
            input.fire = released_fire(self.outgoing_fire);
        } else {
            projected
                .advance_normal_fire(raw.fire.wrapping_sub(self.last_raw_fire) & INPUT_STATE_MASK);
            input.fire = projected.outgoing_fire;
            if eligible && let Some(weapon) = projected.selected_weapon {
                input.wanted_weapon = weapon + 1;
            }
        }
        input
    }

    fn reconcile_selection(&mut self, character: Option<GoresCharacter>, eligible: bool) {
        let Some(character) = character else {
            return;
        };
        if !eligible {
            self.selected_weapon = Some(character.active_weapon);
            self.last_wanted_weapon = 0;
        } else if self
            .selected_weapon
            .is_some_and(|weapon| !character.weapons[weapon as usize])
        {
            self.selected_weapon = Some(character.active_weapon);
        }
    }

    fn update_selection(&mut self, raw: &NetObjPlayerInput, character: Option<GoresCharacter>) {
        if raw.wanted_weapon != self.last_wanted_weapon && raw.wanted_weapon > 0 {
            let weapon = raw.wanted_weapon - 1;
            if (0..NUM_WEAPONS).contains(&weapon)
                && character.is_some_and(|character| character.weapons[weapon as usize])
            {
                self.select_weapon(weapon);
                self.last_wanted_weapon = raw.wanted_weapon;
            }
        }
        if raw.wanted_weapon == 0 {
            self.last_wanted_weapon = 0;
        }
        if self.selected_weapon.is_none() {
            self.selected_weapon = character.map(|character| character.active_weapon);
        }
    }

    fn update_wheel(
        &mut self,
        raw: &NetObjPlayerInput,
        character: Option<GoresCharacter>,
        eligible: bool,
    ) -> [i32; 2] {
        let raw_cycle = [raw.next_weapon, raw.prev_weapon];
        let mut outgoing = [self.output.next_weapon, self.output.prev_weapon];
        for i in 0..2 {
            let previous = self.last_raw_cycle[i];
            if let Some(character) = character {
                for _ in 0..count_input(previous, raw_cycle[i]).presses {
                    self.cycle_weapon(i == 0, &character);
                }
            }
            if !eligible {
                outgoing[i] = outgoing[i].wrapping_add(raw_cycle[i].wrapping_sub(previous))
                    & INPUT_STATE_MASK;
            }
        }
        self.last_raw_cycle = raw_cycle;
        outgoing
    }

    fn advance_normal_fire(&mut self, mut delta: i32) {
        if self.suppress_hold && delta > 0 {
            delta -= 1;
            self.suppress_hold = false;
        }
        self.outgoing_fire = self.outgoing_fire.wrapping_add(delta) & INPUT_STATE_MASK;
    }

    fn transform_hammer(
        &mut self,
        input: &mut NetObjPlayerInput,
        settings: GoresSettings,
        env: GoresInputEnv,
        presses: i32,
    ) -> bool {
        let character = env.character.expect("gores character available");
        self.update_reload(character);
        if !settings.buffer {
            self.next_hit = false;
        }
        if !env.playing || !character.can_fire {
            self.phase = HitPhase::Idle;
            self.next_hit = false;
        } else {
            self.accept_clicks(presses, settings.buffer, env.tick);
        }
        if self.last_tick == Some(env.tick) {
            input.wanted_weapon = self.output.wanted_weapon;
            return false;
        }
        self.advance_phase(env, settings.return_delay_ms);
        input.wanted_weapon = if self.return_requested(env, settings.return_delay_ms) {
            WEAPON_GUN + 1
        } else {
            WEAPON_HAMMER + 1
        };
        if matches!(self.phase, HitPhase::Preparing) && character.hammer_ready() {
            self.outgoing_fire = self.outgoing_fire.wrapping_add(2) & INPUT_STATE_MASK;
            return true;
        }
        false
    }

    fn accept_clicks(&mut self, presses: i32, buffer: bool, tick: i32) {
        if presses == 0 {
            return;
        }
        match self.phase {
            HitPhase::Idle => {
                self.phase = HitPhase::Preparing;
                self.next_hit = buffer && presses > 1;
            }
            HitPhase::Preparing => self.next_hit |= buffer,
            HitPhase::Reload { ready_tick, .. } => {
                self.next_hit |= buffer || tick >= ready_tick;
            }
        }
    }

    fn update_reload(&mut self, character: GoresCharacter) {
        if let HitPhase::Reload {
            shot_tick,
            ready_tick,
        } = &mut self.phase
            && character.attack_tick >= *shot_tick - 1
            && character.reload_timer > 0
        {
            *ready_tick = (*ready_tick).max(character.tick + character.reload_timer + 1);
        }
    }

    fn advance_phase(&mut self, env: GoresInputEnv, delay_ms: i32) {
        let HitPhase::Reload { ready_tick, .. } = self.phase else {
            return;
        };
        if env.tick < ready_tick
            || env
                .character
                .is_some_and(|character| character.reload_timer > 0)
        {
            return;
        }
        if self.next_hit {
            self.next_hit = false;
            self.phase = HitPhase::Preparing;
        } else {
            if i64::from(env.tick) >= i64::from(ready_tick) + delay_ticks(delay_ms, env.tick_speed)
            {
                self.phase = HitPhase::Idle;
            }
        }
    }

    fn return_requested(&self, env: GoresInputEnv, delay_ms: i32) -> bool {
        match self.phase {
            HitPhase::Idle => true,
            HitPhase::Preparing => false,
            HitPhase::Reload { ready_tick, .. } => {
                // direct selection reads the previous predicted input.
                !self.next_hit
                    && i64::from(env.tick) + 1
                        >= i64::from(ready_tick) + delay_ticks(delay_ms, env.tick_speed)
            }
        }
    }
}

fn delay_ticks(delay_ms: i32, tick_speed: i32) -> i64 {
    (i64::from(delay_ms.clamp(0, 500)) * i64::from(tick_speed.max(1)) + 999) / 1000
}

fn released_fire(fire: i32) -> i32 {
    fire.wrapping_add(fire & 1) & INPUT_STATE_MASK
}

fn weapon_input_changed(previous: &NetObjPlayerInput, current: &NetObjPlayerInput) -> bool {
    previous.fire != current.fire
        || previous.wanted_weapon != current.wanted_weapon
        || previous.next_weapon != current.next_weapon
        || previous.prev_weapon != current.prev_weapon
}

const GORES_TOAST_IN_SECS: f32 = 0.08;
const GORES_TOAST_OUT_SECS: f32 = 0.14;

/// Animated toast state shown when switching logical Gores hammer state.
#[derive(Clone, Debug)]
pub struct GoresHammerToastState {
    last_active: Option<bool>,
    active: bool,
    elapsed: f32,
    hold_secs: f32,
}

impl Default for GoresHammerToastState {
    fn default() -> Self {
        Self {
            last_active: None,
            active: false,
            elapsed: 10.0,
            hold_secs: 0.2,
        }
    }
}

impl GoresHammerToastState {
    pub fn reset(&mut self) {
        *self = Self::default();
    }

    pub fn update(&mut self, current: Option<bool>, duration_ms: i32, dt: f32) {
        let dt = dt.clamp(0.0, 0.05);
        let hold_secs = (duration_ms.clamp(50, 2000) as f32) / 1000.0;
        let cur_total = GORES_TOAST_IN_SECS + self.hold_secs + GORES_TOAST_OUT_SECS;
        if let Some(next) = current {
            if let Some(prev) = self.last_active
                && prev != next
            {
                let was_visible = self.elapsed < cur_total;
                self.active = next;
                self.hold_secs = hold_secs;
                self.elapsed = if was_visible { GORES_TOAST_IN_SECS * 0.5 } else { 0.0 };
            }
            self.last_active = Some(next);
        } else {
            self.last_active = None;
        }
        let total = GORES_TOAST_IN_SECS + self.hold_secs + GORES_TOAST_OUT_SECS;
        if self.elapsed < total {
            self.elapsed += dt;
        }
    }

    /// Returns `(hammer_active, anim_factor)` while visible, where `anim_factor` is in `(0.0, 1.0]`.
    pub fn frame(&self) -> Option<(bool, f32)> {
        let fade_out_start = GORES_TOAST_IN_SECS + self.hold_secs;
        let total = fade_out_start + GORES_TOAST_OUT_SECS;
        if self.elapsed < 0.0 || self.elapsed >= total {
            return None;
        }
        let factor = if self.elapsed < GORES_TOAST_IN_SECS {
            let t = (self.elapsed / GORES_TOAST_IN_SECS).clamp(0.0, 1.0);
            1.0 - (1.0 - t).powi(3)
        } else if self.elapsed <= fade_out_start {
            1.0
        } else {
            let t = ((self.elapsed - fade_out_start) / GORES_TOAST_OUT_SECS).clamp(0.0, 1.0);
            1.0 - t * t
        };
        (factor > 0.005).then_some((self.active, factor))
    }
}

#[cfg(test)]
mod toast_tests {
    use super::*;

    #[test]
    fn initial_state_is_silent_and_switch_animates_in_and_out() {
        let mut toast = GoresHammerToastState::default();
        toast.update(Some(false), 200, 0.016);
        assert_eq!(toast.frame(), None);

        toast.update(Some(true), 200, 0.016);
        assert!(matches!(toast.frame(), Some((true, f)) if f > 0.0));

        toast.update(Some(true), 200, 0.04);
        toast.update(Some(true), 200, 0.04);
        assert!(matches!(toast.frame(), Some((true, f)) if (f - 1.0).abs() < 1e-4));

        for _ in 0..10 {
            toast.update(Some(true), 200, 0.04);
        }
        assert_eq!(toast.frame(), None);

        toast.update(Some(false), 200, 0.016);
        assert!(matches!(toast.frame(), Some((false, f)) if f > 0.0));
    }
}
