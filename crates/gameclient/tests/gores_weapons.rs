use std::fs::{File, OpenOptions};
use std::time::{SystemTime, UNIX_EPOCH};

use renet_console::Config;
use renet_extented::features::gores::{
    GoresCharacter, GoresInputEnv, GoresSettings, predict_gores_shot,
};
use renet_game::gamecore::count_input;
use renet_game::prediction::{ENTTYPE_PROJECTILE, WorldConfig, WorldCtx};
use renet_game::{GameConfig, GameWorld, TuningParams};
use renet_gameclient::components::controls::{Controls, SnapInputEnv};
use renet_gameclient::state::read_obj;
use renet_map::collision::Collision;
use renet_map::datafile::{CompressionLevel, DataFileWriter};
use renet_map::layers::Layers;
use renet_map::map::Map;
use renet_map::mapitems::{
    Color, LAYERTYPE_TILES, MAPITEMTYPE_GROUP, MAPITEMTYPE_LAYER, MAPITEMTYPE_VERSION,
    MapItemGroupV1, MapItemLayer, MapItemLayerTilemapV2, TILESLAYERFLAG_GAME, Tile,
};
use renet_net::time::time_freq;
use renet_protocol::game::{
    CHARACTERFLAG_WEAPON_GUN, CHARACTERFLAG_WEAPON_HAMMER, NETEVENTTYPE_HAMMERHIT, NetObjCharacter,
    NetObjCharacterCore, NetObjDDNetCharacter, NetObjPlayerInput, PLAYERFLAG_CHATTING, TEAM_RED,
    WEAPON_GUN, WEAPON_HAMMER,
};
use renet_protocol::system::tune_zone;

const LOCAL_ID: i32 = 0;
const TARGET_ID: i32 = 1;
const START_TICK: i32 = 100;
const MAP_SIZE: i32 = 32;
const SPAWN_X: i32 = 320;
const SPAWN_Y: i32 = 320;
const TARGET_DISTANCE: i32 = 40;

fn write_empty_map(file: File) {
    let mut writer = DataFileWriter::from_file(file);
    let tiles = vec![Tile::default(); (MAP_SIZE * MAP_SIZE) as usize];
    let data = writer.add_data(bytemuck::cast_slice(&tiles), CompressionLevel::Default);
    let group = MapItemGroupV1 {
        version: 1,
        parallax_x: 100,
        parallax_y: 100,
        num_layers: 1,
        ..MapItemGroupV1::default()
    };
    let layer = MapItemLayerTilemapV2 {
        layer: MapItemLayer {
            type_: LAYERTYPE_TILES,
            ..MapItemLayer::default()
        },
        version: 2,
        width: MAP_SIZE,
        height: MAP_SIZE,
        flags: TILESLAYERFLAG_GAME,
        color: Color::new(255, 255, 255, 255),
        image: -1,
        data,
        ..MapItemLayerTilemapV2::default()
    };
    writer.add_item(MAPITEMTYPE_VERSION, 0, &[1], None);
    writer.add_item(
        MAPITEMTYPE_GROUP,
        0,
        bytemuck::cast_slice(bytemuck::bytes_of(&group)),
        None,
    );
    writer.add_item(
        MAPITEMTYPE_LAYER,
        0,
        bytemuck::cast_slice(bytemuck::bytes_of(&layer)),
        None,
    );
    writer.finish().expect("write synthetic weapon-test map");
}

fn empty_collision() -> Collision {
    let timestamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .expect("system clock after unix epoch")
        .as_nanos();
    let path = std::env::temp_dir().join(format!(
        "renet-gores-weapons-{}-{timestamp}.map",
        std::process::id()
    ));
    let file = OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&path)
        .expect("create synthetic weapon-test map");
    write_empty_map(file);
    let file = File::open(&path).expect("open synthetic weapon-test map");
    let mut map = Map::load_file("gores-weapons", "gores-weapons.map", file)
        .expect("load synthetic weapon-test map");
    let layers = Layers::new(&mut map, false, false);
    let collision = Collision::new(&mut map, &layers);
    drop(map);
    std::fs::remove_file(&path).expect("remove synthetic weapon-test map");
    collision
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct WeaponObservation {
    active_weapon: i32,
    input_weapon: i32,
    reload_timer: i32,
    attack_tick: i32,
    projectiles: usize,
}

impl WeaponObservation {
    fn from_world(world: &GameWorld) -> Self {
        let character = world.character(LOCAL_ID).expect("local test character");
        Self {
            active_weapon: character.core.active_weapon,
            input_weapon: character.input.wanted_weapon,
            reload_timer: character.reload_timer,
            attack_tick: character.attack_tick,
            projectiles: world.entities(ENTTYPE_PROJECTILE).len(),
        }
    }
}

struct InputFrame {
    tick: i32,
    direct: WeaponObservation,
    after_tick: WeaponObservation,
}

struct WeaponWorld {
    world: GameWorld,
    collision: Collision,
    tuning: [TuningParams; 2],
    config: GameConfig,
}

impl WeaponWorld {
    fn new(weapon: i32, target: bool, tuning: TuningParams) -> Self {
        let mut world = GameWorld::new(1);
        world.game_tick = START_TICK;
        world.world_config = WorldConfig {
            is_ddrace: true,
            infinite_ammo: true,
            predict_weapons: true,
            predict_ddrace: true,
            predict_events: true,
            ..WorldConfig::default()
        };
        let mut fixture = Self {
            world,
            collision: empty_collision(),
            tuning: [tuning; 2],
            config: GameConfig {
                cl_predict_events: 1,
                snd_enable: 0,
                ..GameConfig::default()
            },
        };
        fixture.add_character(LOCAL_ID, weapon, SPAWN_X);
        if target {
            fixture.add_character(TARGET_ID, WEAPON_HAMMER, SPAWN_X + TARGET_DISTANCE);
        }
        fixture.apply(input(0, 0));
        fixture.apply(input(0, 0));
        fixture
    }

    fn add_character(&mut self, id: i32, weapon: i32, x: i32) {
        let snapshot = NetObjCharacter {
            character_core: NetObjCharacterCore {
                tick: self.world.game_tick,
                x,
                y: SPAWN_Y,
                hooked_player: -1,
                ..NetObjCharacterCore::default()
            },
            health: 10,
            ammo_count: 10,
            weapon,
            ..NetObjCharacter::default()
        };
        let extended = NetObjDDNetCharacter {
            flags: CHARACTERFLAG_WEAPON_HAMMER | CHARACTERFLAG_WEAPON_GUN,
            jumps: 2,
            tune_zone_override: tune_zone::OVERRIDE_NONE,
            ..NetObjDDNetCharacter::default()
        };
        let mut ctx = WorldCtx {
            collision: &mut self.collision,
            tuning: &self.tuning,
            config: &self.config,
        };
        self.world.net_char_add(
            &mut ctx,
            id,
            &snapshot,
            Some(&extended),
            TEAM_RED,
            id == LOCAL_ID,
        );
    }

    fn apply(&mut self, input: NetObjPlayerInput) -> InputFrame {
        let character = self
            .world
            .character_by_id(LOCAL_ID)
            .expect("local test character entity");
        let tick = self.world.game_tick + 1;
        let mut ctx = WorldCtx {
            collision: &mut self.collision,
            tuning: &self.tuning,
            config: &self.config,
        };
        self.world.on_direct_input(&mut ctx, character, &input);
        let direct = WeaponObservation::from_world(&self.world);
        // direct input must see the previous tick and previous predicted selection.
        self.world.game_tick = tick;
        self.world.on_predicted_input(character, &input);
        self.world.tick(&mut ctx);
        InputFrame {
            tick,
            direct,
            after_tick: WeaponObservation::from_world(&self.world),
        }
    }

    fn estimate_shot(&mut self, input: &NetObjPlayerInput) -> Option<i32> {
        let mut ctx = WorldCtx {
            collision: &mut self.collision,
            tuning: &self.tuning,
            config: &self.config,
        };
        predict_gores_shot(
            &self.world,
            &mut ctx,
            LOCAL_ID,
            self.world.game_tick + 1,
            input,
        )
    }
}

struct GoresFrame {
    input: NetObjPlayerInput,
    fire: bool,
    estimated_reload: Option<i32>,
    weapons: InputFrame,
}

struct GoresWorld {
    weapons: WeaponWorld,
    controls: Controls,
    sent_input: NetObjPlayerInput,
    settings: GoresSettings,
}

impl GoresWorld {
    fn new(hit: bool, tuning: TuningParams, buffer: bool) -> Self {
        let mut controls = Controls::default();
        controls.gores[0].select_weapon(WEAPON_HAMMER);
        Self {
            weapons: WeaponWorld::new(WEAPON_GUN, hit, tuning),
            controls,
            sent_input: input(0, WEAPON_GUN + 1),
            settings: GoresSettings {
                enabled: true,
                buffer,
                return_delay_ms: 0,
            },
        }
    }

    fn apply(&mut self, fire: i32) -> GoresFrame {
        let env = GoresInputEnv {
            tick: self.weapons.world.game_tick + 1,
            tick_speed: self.weapons.world.game_tick_speed(),
            playing: true,
            character: GoresCharacter::from_world(
                &self.weapons.world,
                LOCAL_ID,
                self.weapons.config.sv_deepfly != 0,
            ),
        };
        self.controls.input_data[0] = input(fire, WEAPON_HAMMER + 1);
        let mut data = [0; 10];
        let snap_env = SnapInputEnv {
            now: i64::from(env.tick) * time_freq() / i64::from(env.tick_speed),
            ..Default::default()
        };
        let (size, fired) = self.controls.snap_input_with_gores(
            &Config::default(),
            0,
            snap_env,
            self.settings,
            env,
            &mut NetObjPlayerInput::default(),
            &mut data,
        );
        if size > 0 {
            self.sent_input = read_obj(&data);
        }
        let estimated_reload = if fired {
            assert!(size > 0);
            let reload = self.weapons.estimate_shot(&self.sent_input);
            self.controls.gores[0].record_shot(env.tick, reload);
            reload
        } else {
            None
        };
        GoresFrame {
            input: self.sent_input,
            fire: fired,
            estimated_reload,
            weapons: self.weapons.apply(self.sent_input),
        }
    }

    fn start_hit(&mut self, fire: i32) -> GoresFrame {
        let idle = self.apply(0);
        assert_eq!(idle.weapons.after_tick.active_weapon, WEAPON_GUN);
        assert_eq!(idle.weapons.after_tick.projectiles, 0);
        let prepared = self.apply(fire);
        assert!(!prepared.fire);
        assert_eq!(prepared.input.wanted_weapon, WEAPON_HAMMER + 1);
        assert_eq!(prepared.weapons.after_tick.projectiles, 0);
        let selected = self.apply(fire);
        assert!(!selected.fire);
        assert_eq!(selected.weapons.direct.active_weapon, WEAPON_HAMMER);
        assert_eq!(selected.weapons.after_tick.projectiles, 0);
        let shot = self.apply(fire);
        assert!(shot.fire);
        assert_eq!(count_input(selected.input.fire, shot.input.fire).presses, 1);
        assert_eq!(shot.input.fire & 1, 0);
        assert_eq!(shot.weapons.direct.active_weapon, WEAPON_HAMMER);
        assert_eq!(shot.weapons.after_tick.projectiles, 0);
        shot
    }
}

fn input(fire: i32, wanted_weapon: i32) -> NetObjPlayerInput {
    NetObjPlayerInput {
        target_x: 256,
        fire,
        wanted_weapon,
        ..NetObjPlayerInput::default()
    }
}

fn assert_hammer_cycle(hit: bool, tuning: TuningParams, reload_ticks: i32) {
    let mut fixture = WeaponWorld::new(WEAPON_HAMMER, hit, tuning);
    let swing = fixture.apply(input(1, 0));
    let attack_tick = swing.tick - 1;
    assert_eq!(swing.direct.active_weapon, WEAPON_HAMMER);
    assert_eq!(swing.direct.attack_tick, attack_tick);
    assert_eq!(swing.direct.reload_timer, reload_ticks);
    assert_eq!(swing.after_tick.reload_timer, reload_ticks - 1);
    let hits = fixture
        .world
        .predicted_events
        .iter()
        .filter(|event| event.event_id == NETEVENTTYPE_HAMMERHIT)
        .count();
    assert_eq!(hits, usize::from(hit));

    let wanted_gun = input(2, WEAPON_GUN + 1);
    for i in (0..reload_ticks - 1).rev() {
        let frame = fixture.apply(wanted_gun);
        assert_eq!(frame.direct.active_weapon, WEAPON_HAMMER);
        assert_eq!(frame.direct.reload_timer, i + 1);
        assert_eq!(frame.after_tick.reload_timer, i);
        assert_eq!(frame.after_tick.attack_tick, attack_tick);
        assert_eq!(frame.after_tick.projectiles, 0);
    }

    let returned = fixture.apply(wanted_gun);
    assert_eq!(returned.tick, swing.tick + reload_ticks);
    assert_eq!(returned.direct.active_weapon, WEAPON_GUN);
    assert_eq!(returned.after_tick.active_weapon, WEAPON_GUN);
    assert_eq!(returned.after_tick.attack_tick, attack_tick);
    assert_eq!(returned.after_tick.reload_timer, 0);
    assert_eq!(returned.after_tick.projectiles, 0);
}

#[test]
fn ordinary_hammer_miss_uses_six_reload_ticks() {
    assert_hammer_cycle(false, TuningParams::default(), 6);
}

#[test]
fn ordinary_hammer_hit_uses_sixteen_reload_ticks() {
    assert_hammer_cycle(true, TuningParams::default(), 16);
}

#[test]
fn ordinary_hammer_uses_tuned_hit_and_miss_delays() {
    let mut tuning = TuningParams::default();
    tuning.hammer_fire_delay.set(175.0);
    tuning.hammer_hit_fire_delay.set(415.0);
    assert_hammer_cycle(false, tuning, 8);
    assert_hammer_cycle(true, tuning, 20);
}

#[test]
fn direct_selection_uses_previous_predicted_wanted_weapon() {
    let mut fixture = WeaponWorld::new(WEAPON_GUN, false, TuningParams::default());
    let wanted_hammer = input(0, WEAPON_HAMMER + 1);
    let prepared = fixture.apply(wanted_hammer);
    assert_eq!(prepared.direct.active_weapon, WEAPON_GUN);
    assert_eq!(prepared.direct.input_weapon, 0);
    assert_eq!(prepared.after_tick.active_weapon, WEAPON_GUN);
    assert_eq!(prepared.after_tick.input_weapon, WEAPON_HAMMER + 1);

    let switched = fixture.apply(wanted_hammer);
    assert_eq!(switched.direct.active_weapon, WEAPON_HAMMER);
    assert_eq!(switched.direct.input_weapon, WEAPON_HAMMER + 1);
    assert_eq!(switched.after_tick.active_weapon, WEAPON_HAMMER);
    assert_eq!(switched.after_tick.attack_tick, 0);
    assert_eq!(switched.after_tick.reload_timer, 0);
    assert_eq!(switched.after_tick.projectiles, 0);
}

fn prepared_hammer(hit: bool, tuning: TuningParams) -> WeaponWorld {
    let mut fixture = WeaponWorld::new(WEAPON_HAMMER, hit, tuning);
    fixture.apply(input(0, WEAPON_HAMMER + 1));
    fixture
}

fn assert_estimated_reload(hit: bool, tuning: TuningParams, reload: i32) {
    let mut fixture = prepared_hammer(hit, tuning);
    let mut child = GameWorld::new(1);
    child.copy_world(&mut fixture.world);
    let source = format!("{:?}", fixture.world);
    assert_eq!(
        fixture.estimate_shot(&input(2, WEAPON_HAMMER + 1)),
        Some(reload)
    );
    assert_eq!(format!("{:?}", fixture.world), source);
    assert!(child.is_valid_copy());
    let actual = fixture.apply(input(2, WEAPON_HAMMER + 1));
    assert_eq!(actual.direct.reload_timer, reload);
    assert_eq!(actual.direct.attack_tick, actual.tick - 1);
    assert_eq!(actual.direct.projectiles, 0);
}

#[test]
fn gores_estimator_matches_ordinary_hit_and_miss_without_touching_source() {
    assert_estimated_reload(false, TuningParams::default(), 6);
    assert_estimated_reload(true, TuningParams::default(), 16);
    let mut tuning = TuningParams::default();
    tuning.hammer_fire_delay.set(175.0);
    tuning.hammer_hit_fire_delay.set(415.0);
    assert_estimated_reload(false, tuning, 8);
    assert_estimated_reload(true, tuning, 20);
}

#[test]
fn gores_estimator_predicts_when_normal_weapon_prediction_is_disabled() {
    let mut fixture = prepared_hammer(true, TuningParams::default());
    fixture.world.world_config.predict_weapons = false;
    let source = format!("{:?}", fixture.world);
    assert_eq!(
        fixture.estimate_shot(&input(2, WEAPON_HAMMER + 1)),
        Some(16)
    );
    assert_eq!(format!("{:?}", fixture.world), source);
}

#[test]
fn gores_estimator_requires_a_ready_and_prepared_actual_hammer() {
    let mut fixture = WeaponWorld::new(WEAPON_GUN, false, TuningParams::default());
    let shot = input(2, WEAPON_HAMMER + 1);
    assert_eq!(fixture.estimate_shot(&shot), None);
    let character = fixture.world.character_mut(LOCAL_ID).unwrap();
    character.core.active_weapon = WEAPON_HAMMER;
    assert_eq!(fixture.estimate_shot(&shot), None);
    fixture.apply(input(0, WEAPON_HAMMER + 1));
    fixture.world.character_mut(LOCAL_ID).unwrap().reload_timer = 1;
    assert_eq!(fixture.estimate_shot(&shot), None);
    fixture.world.character_mut(LOCAL_ID).unwrap().reload_timer = 0;
    fixture.world.character_mut(LOCAL_ID).unwrap().num_inputs = 0;
    assert_eq!(fixture.estimate_shot(&shot), None);
}

#[test]
fn gores_estimator_returns_none_without_an_ordinary_attack() {
    let mut fixture = prepared_hammer(false, TuningParams::default());
    assert_eq!(fixture.estimate_shot(&input(0, WEAPON_HAMMER + 1)), None);
    let shot = input(2, WEAPON_HAMMER + 1);
    let chatting = NetObjPlayerInput {
        player_flags: PLAYERFLAG_CHATTING,
        ..shot
    };
    assert_eq!(fixture.estimate_shot(&chatting), None);
    fixture.world.character_mut(LOCAL_ID).unwrap().freeze_time = 10;
    assert_eq!(fixture.estimate_shot(&shot), None);
    let character = fixture.world.character_mut(LOCAL_ID).unwrap();
    character.freeze_time = 0;
    character.core.deep_frozen = true;
    fixture.config.sv_deepfly = 0;
    assert_eq!(fixture.estimate_shot(&shot), None);
    let character = fixture.world.character_mut(LOCAL_ID).unwrap();
    character.core.deep_frozen = false;
    character.core.weapons[WEAPON_HAMMER as usize].ammo = 0;
    assert_eq!(fixture.estimate_shot(&shot), None);
}

#[test]
fn gores_estimator_uses_the_active_tune_zone() {
    let mut fixture = prepared_hammer(true, TuningParams::default());
    fixture.tuning[1].hammer_hit_fire_delay.set(415.0);
    fixture.world.world_config.use_tune_zones = true;
    let character = fixture.world.character_mut(LOCAL_ID).unwrap();
    character.tune_zone_override = 1;
    let shot = input(2, WEAPON_HAMMER + 1);
    assert_eq!(fixture.estimate_shot(&shot), Some(20));
    assert_eq!(fixture.apply(shot).direct.reload_timer, 20);
}

#[test]
fn gores_estimator_does_not_unfreeze_or_move_the_source_target() {
    let mut fixture = prepared_hammer(true, TuningParams::default());
    fixture.world.character_mut(TARGET_ID).unwrap().freeze_time = 50;
    let source = format!("{:?}", fixture.world);
    assert_eq!(
        fixture.estimate_shot(&input(2, WEAPON_HAMMER + 1)),
        Some(16)
    );
    assert_eq!(format!("{:?}", fixture.world), source);
}

fn assert_gores_cycle(hit: bool, tuning: TuningParams, reload: i32, fire: i32, delay_ms: i32) {
    let mut fixture = GoresWorld::new(hit, tuning, true);
    fixture.settings.return_delay_ms = delay_ms;
    let shot = fixture.start_hit(fire);
    assert_eq!(shot.estimated_reload, Some(reload));
    assert_eq!(shot.weapons.direct.reload_timer, reload);
    let attack_tick = shot.weapons.direct.attack_tick;
    let delay_ticks = (delay_ms * fixture.weapons.world.game_tick_speed() + 999) / 1000;
    for i in 1..reload + delay_ticks {
        let waiting = fixture.apply(fire);
        assert_eq!(waiting.weapons.tick, shot.weapons.tick + i);
        assert!(!waiting.fire);
        assert_eq!(waiting.weapons.after_tick.active_weapon, WEAPON_HAMMER);
        assert_eq!(waiting.weapons.after_tick.attack_tick, attack_tick);
        assert_eq!(waiting.weapons.after_tick.projectiles, 0);
    }
    let returned = fixture.apply(fire);
    assert_eq!(
        returned.weapons.tick,
        shot.weapons.tick + reload + delay_ticks
    );
    assert!(!returned.fire);
    assert_eq!(returned.input.wanted_weapon, WEAPON_GUN + 1);
    assert_eq!(returned.weapons.direct.active_weapon, WEAPON_GUN);
    assert_eq!(returned.weapons.after_tick.active_weapon, WEAPON_GUN);
    for i in 0..reload + 2 {
        let idle = fixture.apply(fire);
        assert_eq!(idle.weapons.tick, returned.weapons.tick + i + 1);
        assert!(!idle.fire);
        assert_eq!(idle.weapons.after_tick.active_weapon, WEAPON_GUN);
        assert_eq!(idle.weapons.after_tick.attack_tick, attack_tick);
        assert_eq!(idle.weapons.after_tick.projectiles, 0);
    }
}

#[test]
fn gores_quick_click_matches_standard_hit_and_miss_reload() {
    assert_gores_cycle(false, TuningParams::default(), 6, 2, 0);
    assert_gores_cycle(true, TuningParams::default(), 16, 2, 0);
}

#[test]
fn gores_quick_click_matches_mutated_tuning() {
    let mut tuning = TuningParams::default();
    tuning.hammer_fire_delay.set(175.0);
    tuning.hammer_hit_fire_delay.set(415.0);
    assert_gores_cycle(false, tuning, 8, 2, 0);
    assert_gores_cycle(true, tuning, 20, 2, 0);
}

#[test]
fn gores_holding_fire_neither_repeats_nor_fires_the_idle_gun() {
    assert_gores_cycle(false, TuningParams::default(), 6, 1, 0);
    assert_gores_cycle(true, TuningParams::default(), 16, 1, 0);
}

#[test]
fn gores_return_delay_is_applied_after_physical_reload() {
    assert_gores_cycle(false, TuningParams::default(), 6, 2, 50);
    assert_gores_cycle(true, TuningParams::default(), 16, 2, 50);
}

#[test]
fn gores_cycle_keeps_estimated_reload_when_normal_prediction_is_disabled() {
    let mut fixture = GoresWorld::new(true, TuningParams::default(), true);
    fixture.weapons.world.world_config.predict_weapons = false;
    let shot = fixture.start_hit(2);
    assert_eq!(shot.estimated_reload, Some(16));
    assert_eq!(shot.weapons.direct.reload_timer, 0);
    assert_eq!(shot.weapons.direct.attack_tick, 0);
    for i in 1..16 {
        let waiting = fixture.apply(2);
        assert_eq!(waiting.weapons.tick, shot.weapons.tick + i);
        assert!(!waiting.fire);
        assert_eq!(waiting.weapons.after_tick.active_weapon, WEAPON_HAMMER);
        assert_eq!(waiting.weapons.after_tick.projectiles, 0);
    }
    let returned = fixture.apply(2);
    assert_eq!(returned.weapons.tick, shot.weapons.tick + 16);
    assert!(!returned.fire);
    assert_eq!(returned.input.wanted_weapon, WEAPON_GUN + 1);
    assert_eq!(returned.weapons.direct.active_weapon, WEAPON_GUN);
    assert!(!fixture.weapons.world.world_config.predict_weapons);
    assert!(fixture.weapons.world.predicted_events.is_empty());
}

fn assert_gores_rapid_clicks(buffer: bool) {
    let mut fixture = GoresWorld::new(false, TuningParams::default(), buffer);
    let first = fixture.start_hit(2);
    let reload = first.estimated_reload.unwrap();
    for i in 1..reload {
        let waiting = fixture.apply(2 + 2 * i);
        assert!(!waiting.fire);
        assert_eq!(
            waiting.weapons.after_tick.attack_tick,
            first.weapons.direct.attack_tick
        );
        assert_eq!(waiting.weapons.after_tick.projectiles, 0);
    }
    let next = fixture.apply(2 * reload);
    assert_eq!(next.fire, buffer);
    let attack_tick = if buffer {
        assert_eq!(next.estimated_reload, Some(reload));
        assert_eq!(next.weapons.direct.attack_tick, next.weapons.tick - 1);
        next.weapons.direct.attack_tick
    } else {
        first.weapons.direct.attack_tick
    };
    for i in 0..reload * 3 {
        let idle = fixture.apply(2 * reload);
        assert_eq!(idle.weapons.tick, next.weapons.tick + i + 1);
        assert!(!idle.fire);
        assert_eq!(idle.weapons.after_tick.attack_tick, attack_tick);
        assert_eq!(idle.weapons.after_tick.projectiles, 0);
    }
    assert_eq!(
        WeaponObservation::from_world(&fixture.weapons.world).active_weapon,
        WEAPON_GUN
    );
}

#[test]
fn gores_rapid_clicks_buffer_exactly_one_pending_hit() {
    assert_gores_rapid_clicks(true);
}

#[test]
fn gores_rapid_clicks_are_discarded_when_buffer_is_off() {
    assert_gores_rapid_clicks(false);
}
