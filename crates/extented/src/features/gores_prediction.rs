use renet_game::prediction::{GameWorld, WorldCtx};
use renet_protocol::game::{NetObjPlayerInput, WEAPON_HAMMER};

use super::gores::GoresCharacter;

/// estimates reload ticks from a prepared hammer input and previous end-of-tick world.
/// returns none without an attack and leaves the source world unchanged.
pub fn predict_gores_shot(
    world: &GameWorld,
    ctx: &mut WorldCtx<'_>,
    cid: i32,
    tick: i32,
    input: &NetObjPlayerInput,
) -> Option<i32> {
    let character = GoresCharacter::from_world(world, cid, ctx.config.sv_deepfly != 0)?;
    if !character.can_fire
        || character.active_weapon != WEAPON_HAMMER
        || character.input_weapon != WEAPON_HAMMER + 1
        || character.reload_timer != 0
        || (character.queued_weapon != -1 && character.queued_weapon != WEAPON_HAMMER)
    {
        return None;
    }

    let direct_tick = tick.checked_sub(1)?;
    let mut predicted = GameWorld::new(ctx.config.sv_team);
    predicted.copy_world_clean(world);
    predicted.local_client_id = world.local_client_id;
    predicted.game_tick = direct_tick;
    predicted.world_config.predict_weapons = true;
    let entity = predicted.character_by_id(cid)?;
    predicted.on_direct_input(ctx, entity, input);
    let result = predicted.character(cid)?;
    (result.core.active_weapon == WEAPON_HAMMER
        && result.attack_tick == direct_tick
        && result.attack_tick != character.attack_tick)
        .then_some(result.reload_timer)
}
