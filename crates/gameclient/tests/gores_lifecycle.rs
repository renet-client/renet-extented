use std::cell::RefCell;
use std::rc::Rc;
use std::sync::Arc;

use renet_client::{Client, GameClient as EngineGameClient, HeadlessInput};
use renet_console::config::ConfigManager;
use renet_console::{CFGFLAG_CLIENT, Console};
use renet_engine::storage::Storage;
use renet_extented::features::gores::{GoresCharacter, GoresInputEnv, GoresSettings};
use renet_gameclient::headless::{NullBackend, SharedGraphics, SharedSound};
use renet_gameclient::state::read_obj;
use renet_gameclient::{GameClient, Media};
use renet_protocol::game::*;

fn headless_game() -> (Client, GameClient) {
    let storage = Arc::new(Storage::default());
    let mut console = Console::new(CFGFLAG_CLIENT);
    let config_manager = ConfigManager::init(&mut console);
    let graphics = Rc::new(RefCell::new(renet_graphics::Graphics::new(
        renet_graphics::GfxConfig::default(),
        Box::new(NullBackend),
        None,
    )));
    let sound = Rc::new(RefCell::new(renet_sound::Sound::new(
        Box::new(renet_sound::device::NullBackend),
        None,
    )));
    let engine_text = Rc::new(RefCell::new(None));
    let mut client = Client::new(
        console,
        config_manager,
        storage,
        Box::new(SharedGraphics::new(graphics.clone(), engine_text.clone())),
        Box::new(SharedSound {
            sound: sound.clone(),
            device: false,
        }),
        Box::new(HeadlessInput::default()),
    );
    client.config_mut().cl_dummy_resetonswitch = 0;
    let mut game = GameClient::new(Media {
        graphics,
        text: None,
        create_text: false,
        sound,
        render_tools: RefCell::new(None),
        ui: RefCell::new(renet_ui::Ui::new()),
        engine_text,
    });
    game.gs.local_ids = [0, 1];
    game.gs.extented.gores_mode = 1;
    (client, game)
}

fn select_virtual_hammer(game: &mut GameClient) {
    let controls = game.comps.controls();
    controls.input_data[0] = NetObjPlayerInput {
        wanted_weapon: WEAPON_HAMMER + 1,
        fire: 2,
        target_x: 1,
        ..Default::default()
    };
    let mut weapons = [false; NUM_WEAPONS as usize];
    weapons[WEAPON_HAMMER as usize] = true;
    weapons[WEAPON_GUN as usize] = true;
    controls.gores[0].transform(
        &controls.input_data[0],
        GoresSettings {
            enabled: true,
            buffer: true,
            return_delay_ms: 0,
        },
        GoresInputEnv {
            tick: 10,
            tick_speed: 50,
            playing: true,
            character: Some(GoresCharacter {
                tick: 9,
                active_weapon: WEAPON_GUN,
                input_weapon: WEAPON_GUN + 1,
                queued_weapon: -1,
                reload_timer: 0,
                attack_tick: 0,
                weapons,
                can_fire: true,
            }),
        },
    );
}

#[test]
fn swapping_control_sends_the_stationary_gores_return_without_force() {
    let (mut client, mut game) = headless_game();
    select_virtual_hammer(&mut game);
    client.config_mut().cl_dummy = 1;
    EngineGameClient::on_dummy_swap(&mut game, &mut client);
    let mut data = [0; 10];
    for _ in 0..2 {
        let size = EngineGameClient::on_snap_input(&mut game, &mut client, &mut data, true, false);
        assert!(size > 0);
        let input: NetObjPlayerInput = read_obj(&data);
        assert_eq!(input.wanted_weapon, WEAPON_GUN + 1);
        assert_eq!(input.fire & 1, 0);
        assert_eq!(input.direction, 0);
        assert_eq!(input.jump, 0);
        assert_eq!(input.hook, 0);
    }
    assert_eq!(
        EngineGameClient::on_snap_input(&mut game, &mut client, &mut data, true, false),
        0
    );
}

#[test]
fn swapping_normal_weapons_keeps_the_existing_dummy_send_policy() {
    let (mut client, mut game) = headless_game();
    game.comps.controls().input_data[0] = NetObjPlayerInput {
        wanted_weapon: WEAPON_GUN + 1,
        fire: 1,
        target_x: 1,
        ..Default::default()
    };
    client.config_mut().cl_dummy = 1;
    EngineGameClient::on_dummy_swap(&mut game, &mut client);
    let mut data = [0; 10];
    assert_eq!(
        EngineGameClient::on_snap_input(&mut game, &mut client, &mut data, true, false),
        0
    );
    assert!(EngineGameClient::on_snap_input(&mut game, &mut client, &mut data, true, true) > 0);
    assert_eq!(read_obj::<NetObjPlayerInput>(&data).fire, 1);
}

#[test]
fn inactive_dummy_hammer_remains_ordinary_after_a_gores_swap() {
    let (mut client, mut game) = headless_game();
    select_virtual_hammer(&mut game);
    client.config_mut().cl_dummy = 1;
    client.config_mut().cl_dummy_hammer = 1;
    EngineGameClient::on_dummy_swap(&mut game, &mut client);
    let mut data = [0; 10];
    assert!(EngineGameClient::on_snap_input(&mut game, &mut client, &mut data, true, false) > 0);
    let input: NetObjPlayerInput = read_obj(&data);
    assert_eq!(input.wanted_weapon, WEAPON_HAMMER + 1);
    assert_eq!(input.fire & 1, 1);
    assert_eq!(
        EngineGameClient::on_snap_input(&mut game, &mut client, &mut data, true, false),
        0
    );
}

#[test]
fn fast_input_keeps_the_inactive_rebased_counters_and_real_selection() {
    let (mut client, mut game) = headless_game();
    select_virtual_hammer(&mut game);
    game.gs.extented.fast_input = 1;
    client.config_mut().cl_dummy = 1;
    client.config_mut().cl_dummy_copy_moves = 1;
    game.comps.controls().input_data[0].next_weapon = 8;
    EngineGameClient::on_dummy_swap(&mut game, &mut client);
    let raw = game.comps.controls().input_data[0];
    let sent = game.gs.dummy_input;
    assert_ne!(raw.fire, sent.fire);
    assert_ne!(raw.next_weapon, sent.next_weapon);
    assert_ne!(raw.wanted_weapon, sent.wanted_weapon);
    EngineGameClient::check_fast_input(&mut game, &mut client);
    let projected = game.gs.fast_inputs[0];
    assert_eq!(projected.fire, sent.fire);
    assert_eq!(projected.wanted_weapon, sent.wanted_weapon);
    assert_eq!(projected.next_weapon, sent.next_weapon);
    assert_eq!(projected.prev_weapon, sent.prev_weapon);
    assert_eq!(game.comps.controls().input_data[0], raw);
}
