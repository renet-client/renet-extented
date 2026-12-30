use renet_client::ClientState;
use renet_console::Config;
use renet_extented::features::gores::{
    GoresCharacter, GoresInputEnv, GoresSettings, predict_gores_shot,
};
use renet_game::prediction::WorldCtx;
use renet_protocol::game::NetObjPlayerInput;

use super::{Controls, SnapInputEnv, copy_input};
use crate::component::Ctx;
use crate::state::{GameState, read_obj};

fn regular_world_available(state: &GameState) -> bool {
    state.regular_predicted_world.local_client_id == state.snap.local_client_id
        && state.regular_predicted_world.game_tick >= state.game_world.game_tick
        && state
            .regular_predicted_world
            .character(state.snap.local_client_id)
            .is_some()
}

pub(super) fn character(ctx: &Ctx<'_>) -> Option<GoresCharacter> {
    if ctx.client.state() != ClientState::Online || ctx.gs.snap.local_character().is_none() {
        return None;
    }
    let world = if regular_world_available(ctx.gs) {
        &ctx.gs.regular_predicted_world
    } else {
        &ctx.gs.game_world
    };
    GoresCharacter::from_world(
        world,
        ctx.gs.snap.local_client_id,
        ctx.config().sv_deepfly != 0,
    )
}

pub(super) fn input_env(ctx: &Ctx<'_>, playing: bool) -> GoresInputEnv {
    GoresInputEnv {
        tick: ctx.client.pred_game_tick(ctx.dummy()),
        tick_speed: ctx.client.game_tick_speed(),
        playing: playing
            && ctx.client.state() == ClientState::Online
            && !ctx.gs.snap.spec_info.active
            && !crate::gameclient::is_world_paused(ctx.gs)
            && ctx.config().dbg_stress == 0,
        character: character(ctx),
    }
}

impl Controls {
    pub fn snap_input_with_gores(
        &mut self,
        config: &Config,
        dummy: usize,
        env: SnapInputEnv,
        settings: GoresSettings,
        gores_env: GoresInputEnv,
        dummy_input: &mut NetObjPlayerInput,
        data: &mut [i32],
    ) -> (i32, bool) {
        let size = self.snap_input_with(config, dummy, env, dummy_input, data);
        if !gores_env.playing {
            self.gores[dummy].cancel_hit(&self.input_data[dummy]);
        }
        let output = self.gores[dummy].transform(&self.input_data[dummy], settings, gores_env);
        if size == 0 && !output.changed {
            return (0, false);
        }
        self.last_send_time = env.now;
        copy_input(data, &output.input);
        (std::mem::size_of::<NetObjPlayerInput>() as i32, output.fire)
    }

    pub(super) fn record_gores_shot(&mut self, ctx: &mut Ctx<'_>, tick: i32, data: &[i32]) {
        let dummy = ctx.dummy();
        let config = crate::prediction::game_config(ctx.config());
        let regular = regular_world_available(ctx.gs);
        let world = if regular {
            &ctx.gs.regular_predicted_world
        } else {
            &ctx.gs.game_world
        };
        let input = read_obj(data);
        let mut world_ctx = WorldCtx {
            collision: &mut ctx.gs.collision,
            tuning: &ctx.gs.tuning_list[..],
            config: &config,
        };
        let reload = predict_gores_shot(
            world,
            &mut world_ctx,
            ctx.gs.snap.local_client_id,
            tick,
            &input,
        );
        self.gores[dummy].record_shot(tick, reload);
    }
}
