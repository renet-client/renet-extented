//! Lazy state bridge (`$self`, `$dummy`, `$players`, `$spec`, `$cam`, `$server`, `$mode`, `$tuning`, `$vote`, `$map`, `$net`, `$client`, `$<cvar>`).

use super::algebra::CollisionQuery;
use super::gc::Heap;
use super::value::{HostProxy, ReshError, Value};

#[derive(Clone, Debug, Default)]
pub struct PlayerView {
    pub id: i32,
    pub name: String,
    pub clan: String,
    pub country: i32,
    pub skin: String,
    pub ping: i32,
    pub score: i32,
    pub team: i32,
    pub dd_team: i32,
    pub auth_level: i32,
    pub afk: bool,
    pub paused: bool,
    pub spec: bool,
    pub alive: bool,
    pub friend: bool,
    pub foe: bool,
    pub muted: bool,
    pub finish_time: i32,
    pub in_menu: bool,
    pub chatting: bool,

    pub pos: [f64; 2],
    pub vel: [f64; 2],
    pub angle: f64,
    pub direction: i32,
    pub grounded: bool,
    pub on_players: bool,
    pub in_freeze_tile: bool,
    pub tune_zone: i32,

    pub jumps: i32,
    pub jumps_used: i32,
    pub endless_jump: bool,
    pub jetpack: bool,
    pub solo: bool,
    pub super_mode: bool,
    pub invincible: bool,
    pub collision_disabled: bool,

    pub frozen: bool,
    pub deep_frozen: bool,
    pub live_frozen: bool,
    pub freeze_ticks: i32,
    pub freeze_secs: f64,
    pub health: i32,
    pub armor: i32,
    pub ninja_ticks: i32,

    pub weapon: i32,
    pub ammo: i32,
    pub reload_ticks: i32,
    pub weapons: [bool; 6],
    pub has_telegun_gun: bool,
    pub has_telegun_grenade: bool,
    pub has_telegun_laser: bool,
    pub last_unfrozen_weapon: i32,

    pub hook_state: String,
    pub hook_pos: [f64; 2],
    pub hook_dir: [f64; 2],
    pub hook_ticks_left: i32,
    pub hooked_player: i32,
    pub endless_hook: bool,
    pub hook_hit_disabled: bool,

    pub race_active: bool,
    pub race_time: f64,
    pub best_time: f64,
    pub has_flag: bool,
}

#[derive(Clone, Debug, Default)]
pub struct SpecView {
    pub active: bool,
    pub freeview: bool,
    pub follow: bool,
    pub multiview: bool,
    pub target_id: i32,
    pub target_name: String,
    pub pos: [f64; 2],
    pub zoom: f64,
    pub deadzone: i32,
    pub follow_factor: i32,
    pub spectator_count: i32,
}

#[derive(Clone, Debug, Default)]
pub struct CamView {
    pub pos: [f64; 2],
    pub zoom: f64,
    pub mouse_world: [f64; 2],
    pub mouse_rel: [f64; 2],
    pub screen_w: f64,
    pub screen_h: f64,
}

#[derive(Clone, Debug, Default)]
pub struct ServerView {
    pub ip: String,
    pub name: String,
    pub gametype: String,
    pub map: String,
    pub map_description: String,
    pub map_best_time: f64,
    pub num_players: i32,
    pub team_red_size: i32,
    pub team_blue_size: i32,
    pub score_red: i32,
    pub score_blue: i32,
    pub game_paused: bool,
    pub game_over: bool,
    pub tick: i64,
    pub tick_speed: i32,
    pub server_mode: String,
}

#[derive(Clone, Debug, Default)]
pub struct ModeView {
    pub race: bool,
    pub pvp: bool,
    pub ddrace: bool,
    pub ddnet: bool,
    pub fng: bool,
    pub vanilla: bool,
    pub bw: bool,
    pub fddrace: bool,
    pub flag_starts_race: bool,
    pub time_score: bool,
    pub unlimited_ammo: bool,
    pub allow_zoom: bool,
    pub allow_hook_coll: bool,
    pub ddrace_team: bool,
    pub min_team_size: i32,
    pub max_team_size: i32,
    pub num_ddrace_teams: i32,
    pub old_laser: bool,
    pub no_weak_hook_and_bounce: bool,
}

#[derive(Clone, Debug, Default)]
pub struct TuningView {
    pub zone: i32,
    pub gravity: f64,
    pub ground_control_speed: f64,
    pub ground_control_accel: f64,
    pub ground_friction: f64,
    pub ground_jump_impulse: f64,
    pub air_jump_impulse: f64,
    pub air_control_speed: f64,
    pub air_control_accel: f64,
    pub air_friction: f64,
    pub hook_length: f64,
    pub hook_fire_speed: f64,
    pub hook_drag_accel: f64,
    pub hook_drag_speed: f64,
    pub hook_duration: f64,
    pub player_collision: f64,
    pub player_hooking: f64,
    pub jetpack_strength: f64,
    pub gun_speed: f64,
    pub shotgun_speed: f64,
    pub grenade_speed: f64,
    pub laser_reach: f64,
    pub laser_bounce_num: f64,
    pub player_speed: f64,
}

#[derive(Clone, Debug, Default)]
pub struct VoteView {
    pub active: bool,
    pub description: String,
    pub command: String,
    pub time_left: f64,
    pub yes: i32,
    pub no: i32,
    pub pass: i32,
    pub total: i32,
    pub my_vote: i32,
    pub queued: bool,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct MapTileInfo {
    pub tile: i32,
    pub front_tile: i32,
    pub is_solid: bool,
    pub is_freeze: bool,
    pub is_death: bool,
    pub is_tele: bool,
}

#[derive(Clone, Debug, Default)]
pub struct NetView {
    pub state: String,
    pub ping: i32,
    pub fps: f64,
    pub fps_avg: f64,
    pub fps_min: f64,
    pub fps_max: f64,
    pub jitter: f64,
    pub pred_margin: i32,
    pub recording_demo: bool,
    pub recording_video: bool,
}

#[derive(Clone, Debug, Default)]
pub struct ClientView {
    pub lang: String,
    pub window_active: bool,
    pub chat_open: bool,
    pub console_open: bool,
    pub menu_open: bool,
    pub scoreboard_open: bool,
    pub time_ms: i64,
    pub unix: i64,
    pub dt: f64,
}

/// Host abstraction separating ReShell VM from `renet-gameclient` internals.
pub trait ReShellHost {
    fn self_id(&self) -> i32;
    fn dummy_connected(&self) -> bool;
    fn dummy_active(&self) -> bool;
    fn dummy_copying(&self) -> bool;
    fn dummy_hammerfly(&self) -> bool;
    fn dummy_id(&self) -> i32;

    fn player_ids(&self) -> Vec<i32>;
    fn player_info(&self, cid: i32) -> Option<PlayerView>;
    fn player_by_name(&self, name: &str) -> Option<i32>;
    fn switch_state(&self, num: i32) -> bool;

    fn spec_view(&self) -> SpecView;
    fn cam_view(&self) -> CamView;
    fn server_view(&self) -> ServerView;
    fn mode_view(&self) -> ModeView;
    fn tuning_view(&self, zone: Option<u8>) -> Option<TuningView>;
    fn vote_view(&self) -> VoteView;
    fn map_dims(&self) -> (i32, i32);
    fn map_tile(&self, x: i32, y: i32) -> MapTileInfo;
    fn net_view(&self) -> NetView;
    fn client_view(&self) -> ClientView;

    fn get_cvar(&self, name: &str) -> Option<Value>;
    fn get_cvar_str(&self, _name: &str) -> Option<String> {
        None
    }
    fn set_cvar(&mut self, name: &str, val: Value) -> Result<(), ReshError>;

    fn exec_console_captured(&mut self, line: &str) -> (bool, Vec<String>);
    fn print_console(&mut self, line: &str);
    fn register_define_command(&mut self, name: &str, is_stroke: bool);

    fn write_sandbox_file(&mut self, rel_path: &str, content: &str, append: bool)
        -> Result<(), ReshError>;
    fn read_script_file(&self, rel_path: &str) -> Option<Vec<u8>>;
    fn read_cache_file(&self, name: &str) -> Option<Vec<u8>>;
    fn write_cache_file(&mut self, name: &str, bytes: &[u8]);

    fn current_tick(&self) -> i64;
    fn current_time_ms(&self) -> u64;
    fn allow_run(&self) -> bool;
    fn cache_enabled(&self) -> bool;
    fn frame_budget(&self) -> usize;
    fn is_untrusted_context(&self) -> bool;
}

pub fn weapon_name(id: i32) -> &'static str {
    match id {
        0 => "Hammer",
        1 => "Gun",
        2 => "Shotgun",
        3 => "Grenade",
        4 => "Laser",
        5 => "Ninja",
        _ => "Unknown",
    }
}

pub fn resolve_root_proxy(name: &str) -> Option<HostProxy> {
    Some(match name {
        "self" => HostProxy::SelfPlayer,
        "dummy" => HostProxy::DummyPlayer,
        "players" => HostProxy::Players,
        "spec" => HostProxy::Spec,
        "cam" => HostProxy::Cam,
        "server" => HostProxy::Server,
        "mode" => HostProxy::Mode,
        "tuning" => HostProxy::Tuning(None),
        "vote" => HostProxy::Vote,
        "map" => HostProxy::Map,
        "net" => HostProxy::Net,
        "client" => HostProxy::Client,
        _ => return None,
    })
}

pub fn get_proxy_prop(
    proxy: HostProxy,
    field: &str,
    host: &dyn ReShellHost,
    heap: &mut Heap,
) -> Result<Value, ReshError> {
    match proxy {
        HostProxy::SelfPlayer => {
            let p = host.player_info(host.self_id()).unwrap_or(PlayerView {
                id: -1,
                hook_state: "idle".to_owned(),
                ..PlayerView::default()
            });
            player_prop(&p, field, heap)
        }
        HostProxy::DummyPlayer => match field {
            "connected" => Ok(Value::Bool(host.dummy_connected())),
            "active_control" => Ok(Value::Bool(host.dummy_active())),
            "copying" => Ok(Value::Bool(host.dummy_copying())),
            "hammerfly" => Ok(Value::Bool(host.dummy_hammerfly())),
            _ => {
                let p = host.player_info(host.dummy_id()).unwrap_or(PlayerView {
                    id: -1,
                    hook_state: "idle".to_owned(),
                    ..PlayerView::default()
                });
                player_prop(&p, field, heap)
            }
        },
        HostProxy::PlayerById(cid) => {
            let p = host.player_info(cid).ok_or_else(|| {
                ReshError::new(format!("player id {cid} is no longer active"))
            })?;
            player_prop(&p, field, heap)
        }
        HostProxy::Players => {
            let ids = host.player_ids();
            let self_info = host.player_info(host.self_id());
            let self_dd_team = self_info.as_ref().map_or(0, |s| s.dd_team);
            match field {
                "count" => Ok(Value::Int(ids.len() as i64)),
                "highest_id" => Ok(Value::Int(ids.iter().copied().max().unwrap_or(-1) as i64)),
                "all" => Ok(Value::Obj(
                    heap.alloc_list(
                        ids.into_iter()
                            .map(|id| Value::HostProxy(HostProxy::PlayerById(id)))
                            .collect(),
                    )?,
                )),
                "friends" => {
                    let list: Vec<Value> = ids
                        .into_iter()
                        .filter(|&id| host.player_info(id).is_some_and(|p| p.friend))
                        .map(|id| Value::HostProxy(HostProxy::PlayerById(id)))
                        .collect();
                    Ok(Value::Obj(heap.alloc_list(list)?))
                }
                "foes" => {
                    let list: Vec<Value> = ids
                        .into_iter()
                        .filter(|&id| host.player_info(id).is_some_and(|p| p.foe))
                        .map(|id| Value::HostProxy(HostProxy::PlayerById(id)))
                        .collect();
                    Ok(Value::Obj(heap.alloc_list(list)?))
                }
                "teammates" => {
                    let list: Vec<Value> = ids
                        .into_iter()
                        .filter(|&id| {
                            id != host.self_id()
                                && host
                                    .player_info(id)
                                    .is_some_and(|p| p.dd_team == self_dd_team)
                        })
                        .map(|id| Value::HostProxy(HostProxy::PlayerById(id)))
                        .collect();
                    Ok(Value::Obj(heap.alloc_list(list)?))
                }
                _ => Err(ReshError::new(format!("unknown $players field '{field}'"))),
            }
        }
        HostProxy::Spec => {
            let s = host.spec_view();
            Ok(match field {
                "active" => Value::Bool(s.active),
                "freeview" => Value::Bool(s.freeview),
                "follow" => Value::Bool(s.follow),
                "multiview" => Value::Bool(s.multiview),
                "target_id" => Value::Int(s.target_id as i64),
                "target_name" => Value::Obj(heap.alloc_string(s.target_name)?),
                "pos" => Value::Vec2(s.pos),
                "zoom" => Value::Float(s.zoom),
                "deadzone" => Value::Int(s.deadzone as i64),
                "follow_factor" => Value::Int(s.follow_factor as i64),
                "spectator_count" => Value::Int(s.spectator_count as i64),
                _ => return Err(ReshError::new(format!("unknown $spec field '{field}'"))),
            })
        }
        HostProxy::Cam => {
            let c = host.cam_view();
            Ok(match field {
                "pos" => Value::Vec2(c.pos),
                "zoom" => Value::Float(c.zoom),
                "mouse_world" => Value::Vec2(c.mouse_world),
                "mouse_rel" => Value::Vec2(c.mouse_rel),
                "screen_w" => Value::Float(c.screen_w),
                "screen_h" => Value::Float(c.screen_h),
                _ => return Err(ReshError::new(format!("unknown $cam field '{field}'"))),
            })
        }
        HostProxy::Server => {
            let sv = host.server_view();
            Ok(match field {
                "ip" => Value::Obj(heap.alloc_string(sv.ip)?),
                "name" => Value::Obj(heap.alloc_string(sv.name)?),
                "gametype" => Value::Obj(heap.alloc_string(sv.gametype)?),
                "map" => Value::Obj(heap.alloc_string(sv.map)?),
                "map_description" => Value::Obj(heap.alloc_string(sv.map_description)?),
                "map_best_time" => Value::Float(sv.map_best_time),
                "num_players" => Value::Int(sv.num_players as i64),
                "team_red_size" => Value::Int(sv.team_red_size as i64),
                "team_blue_size" => Value::Int(sv.team_blue_size as i64),
                "score_red" => Value::Int(sv.score_red as i64),
                "score_blue" => Value::Int(sv.score_blue as i64),
                "game_paused" => Value::Bool(sv.game_paused),
                "game_over" => Value::Bool(sv.game_over),
                "tick" => Value::Int(sv.tick),
                "tick_speed" => Value::Int(sv.tick_speed as i64),
                "server_mode" => Value::Obj(heap.alloc_string(sv.server_mode)?),
                _ => return Err(ReshError::new(format!("unknown $server field '{field}'"))),
            })
        }
        HostProxy::Mode => {
            let m = host.mode_view();
            Ok(match field {
                "race" => Value::Bool(m.race),
                "pvp" => Value::Bool(m.pvp),
                "ddrace" => Value::Bool(m.ddrace),
                "ddnet" => Value::Bool(m.ddnet),
                "fng" => Value::Bool(m.fng),
                "vanilla" => Value::Bool(m.vanilla),
                "bw" => Value::Bool(m.bw),
                "fddrace" => Value::Bool(m.fddrace),
                "flag_starts_race" => Value::Bool(m.flag_starts_race),
                "time_score" => Value::Bool(m.time_score),
                "unlimited_ammo" => Value::Bool(m.unlimited_ammo),
                "allow_zoom" => Value::Bool(m.allow_zoom),
                "allow_hook_coll" => Value::Bool(m.allow_hook_coll),
                "ddrace_team" => Value::Bool(m.ddrace_team),
                "min_team_size" => Value::Int(m.min_team_size as i64),
                "max_team_size" => Value::Int(m.max_team_size as i64),
                "num_ddrace_teams" => Value::Int(m.num_ddrace_teams as i64),
                "old_laser" => Value::Bool(m.old_laser),
                "no_weak_hook_and_bounce" => Value::Bool(m.no_weak_hook_and_bounce),
                _ => return Err(ReshError::new(format!("unknown $mode field '{field}'"))),
            })
        }
        HostProxy::Tuning(zone) => {
            let t = host.tuning_view(zone).unwrap_or_default();
            Ok(match field {
                "zone" => Value::Int(t.zone as i64),
                "gravity" => Value::Float(t.gravity),
                "ground_control_speed" => Value::Float(t.ground_control_speed),
                "ground_control_accel" => Value::Float(t.ground_control_accel),
                "ground_friction" => Value::Float(t.ground_friction),
                "ground_jump_impulse" => Value::Float(t.ground_jump_impulse),
                "air_jump_impulse" => Value::Float(t.air_jump_impulse),
                "air_control_speed" => Value::Float(t.air_control_speed),
                "air_control_accel" => Value::Float(t.air_control_accel),
                "air_friction" => Value::Float(t.air_friction),
                "hook_length" => Value::Float(t.hook_length),
                "hook_fire_speed" => Value::Float(t.hook_fire_speed),
                "hook_drag_accel" => Value::Float(t.hook_drag_accel),
                "hook_drag_speed" => Value::Float(t.hook_drag_speed),
                "hook_duration" => Value::Float(t.hook_duration),
                "player_collision" => Value::Float(t.player_collision),
                "player_hooking" => Value::Float(t.player_hooking),
                "jetpack_strength" => Value::Float(t.jetpack_strength),
                "gun_speed" => Value::Float(t.gun_speed),
                "shotgun_speed" => Value::Float(t.shotgun_speed),
                "grenade_speed" => Value::Float(t.grenade_speed),
                "laser_reach" => Value::Float(t.laser_reach),
                "laser_bounce_num" => Value::Float(t.laser_bounce_num),
                "player_speed" => Value::Float(t.player_speed),
                _ => return Err(ReshError::new(format!("unknown $tuning field '{field}'"))),
            })
        }
        HostProxy::Vote => {
            let v = host.vote_view();
            Ok(match field {
                "active" => Value::Bool(v.active),
                "description" => Value::Obj(heap.alloc_string(v.description)?),
                "command" => Value::Obj(heap.alloc_string(v.command)?),
                "time_left" => Value::Float(v.time_left),
                "yes" => Value::Int(v.yes as i64),
                "no" => Value::Int(v.no as i64),
                "pass" => Value::Int(v.pass as i64),
                "total" => Value::Int(v.total as i64),
                "my_vote" => Value::Int(v.my_vote as i64),
                "queued" => Value::Bool(v.queued),
                _ => return Err(ReshError::new(format!("unknown $vote field '{field}'"))),
            })
        }
        HostProxy::Map => {
            let (w, h) = host.map_dims();
            Ok(match field {
                "width" => Value::Int(w as i64),
                "height" => Value::Int(h as i64),
                _ => return Err(ReshError::new(format!("unknown $map field '{field}'"))),
            })
        }
        HostProxy::Net => {
            let n = host.net_view();
            Ok(match field {
                "state" => Value::Obj(heap.alloc_string(n.state)?),
                "ping" => Value::Int(n.ping as i64),
                "fps" => Value::Float(n.fps),
                "fps_avg" => Value::Float(n.fps_avg),
                "fps_min" => Value::Float(n.fps_min),
                "fps_max" => Value::Float(n.fps_max),
                "jitter" => Value::Float(n.jitter),
                "pred_margin" => Value::Int(n.pred_margin as i64),
                "recording_demo" => Value::Bool(n.recording_demo),
                "recording_video" => Value::Bool(n.recording_video),
                _ => return Err(ReshError::new(format!("unknown $net field '{field}'"))),
            })
        }
        HostProxy::Client => {
            let c = host.client_view();
            Ok(match field {
                "lang" => Value::Obj(heap.alloc_string(c.lang)?),
                "window_active" => Value::Bool(c.window_active),
                "chat_open" => Value::Bool(c.chat_open),
                "console_open" => Value::Bool(c.console_open),
                "menu_open" => Value::Bool(c.menu_open),
                "scoreboard_open" => Value::Bool(c.scoreboard_open),
                "time_ms" => Value::Int(c.time_ms),
                "unix" => Value::Int(c.unix),
                "dt" => Value::Float(c.dt),
                _ => return Err(ReshError::new(format!("unknown $client field '{field}'"))),
            })
        }
    }
}

fn player_prop(p: &PlayerView, field: &str, heap: &mut Heap) -> Result<Value, ReshError> {
    let jumps_left = (p.jumps - p.jumps_used).max(0);
    let aim_dir = [p.angle.cos(), p.angle.sin()];
    let speed = p.vel[0].hypot(p.vel[1]);
    Ok(match field {
        "id" => Value::Int(p.id as i64),
        "name" => Value::Obj(heap.alloc_string(&p.name)?),
        "clan" => Value::Obj(heap.alloc_string(&p.clan)?),
        "country" => Value::Int(p.country as i64),
        "skin" => Value::Obj(heap.alloc_string(&p.skin)?),
        "ping" => Value::Int(p.ping as i64),
        "score" => Value::Int(p.score as i64),
        "team" => Value::Int(p.team as i64),
        "dd_team" => Value::Int(p.dd_team as i64),
        "auth_level" => Value::Int(p.auth_level as i64),
        "afk" => Value::Bool(p.afk),
        "paused" => Value::Bool(p.paused),
        "spec" => Value::Bool(p.spec),
        "alive" => Value::Bool(p.alive),
        "friend" => Value::Bool(p.friend),
        "foe" => Value::Bool(p.foe),
        "muted" => Value::Bool(p.muted),
        "finish_time" => Value::Int(p.finish_time as i64),
        "in_menu" => Value::Bool(p.in_menu),
        "chatting" => Value::Bool(p.chatting),
        "pos" => Value::Vec2(p.pos),
        "pos_tile" => Value::Vec2([p.pos[0] / 32.0, p.pos[1] / 32.0]),
        "vel" => Value::Vec2(p.vel),
        "speed" => Value::Float(speed),
        "angle" => Value::Float(p.angle),
        "aim_dir" => Value::Vec2(aim_dir),
        "direction" => Value::Int(p.direction as i64),
        "grounded" => Value::Bool(p.grounded),
        "on_players" => Value::Bool(p.on_players),
        "in_freeze_tile" => Value::Bool(p.in_freeze_tile),
        "tune_zone" => Value::Int(p.tune_zone as i64),
        "jumps" => Value::Int(p.jumps as i64),
        "jumps_used" => Value::Int(p.jumps_used as i64),
        "jumps_left" => Value::Int(jumps_left as i64),
        "has_double_jump" => Value::Bool(jumps_left > 0),
        "endless_jump" => Value::Bool(p.endless_jump),
        "jetpack" => Value::Bool(p.jetpack),
        "solo" => Value::Bool(p.solo),
        "super" => Value::Bool(p.super_mode),
        "invincible" => Value::Bool(p.invincible),
        "collision_disabled" => Value::Bool(p.collision_disabled),
        "frozen" => Value::Bool(p.frozen),
        "deep_frozen" => Value::Bool(p.deep_frozen),
        "live_frozen" => Value::Bool(p.live_frozen),
        "freeze_ticks" => Value::Int(p.freeze_ticks as i64),
        "freeze_secs" => Value::Float(p.freeze_secs),
        "health" => Value::Int(p.health as i64),
        "armor" => Value::Int(p.armor as i64),
        "ninja_ticks" => Value::Int(p.ninja_ticks as i64),
        "weapon" => Value::Int(p.weapon as i64),
        "weapon_name" => Value::Obj(heap.alloc_string(weapon_name(p.weapon))?),
        "ammo" => Value::Int(p.ammo as i64),
        "reload_ticks" => Value::Int(p.reload_ticks as i64),
        "weapons" => {
            let list: Vec<Value> = p.weapons.iter().map(|&w| Value::Bool(w)).collect();
            Value::Obj(heap.alloc_list(list)?)
        }
        "has_telegun_gun" => Value::Bool(p.has_telegun_gun),
        "has_telegun_grenade" => Value::Bool(p.has_telegun_grenade),
        "has_telegun_laser" => Value::Bool(p.has_telegun_laser),
        "last_unfrozen_weapon" => Value::Int(p.last_unfrozen_weapon as i64),
        "hook_state" => Value::Obj(heap.alloc_string(&p.hook_state)?),
        "hook_pos" => Value::Vec2(p.hook_pos),
        "hook_dir" => Value::Vec2(p.hook_dir),
        "hook_ticks_left" => Value::Int(p.hook_ticks_left as i64),
        "hooked_player" => Value::Int(p.hooked_player as i64),
        "endless_hook" => Value::Bool(p.endless_hook),
        "hook_hit_disabled" => Value::Bool(p.hook_hit_disabled),
        "race_active" => Value::Bool(p.race_active),
        "race_time" => Value::Float(p.race_time),
        "best_time" => Value::Float(p.best_time),
        "has_flag" => Value::Bool(p.has_flag),
        _ => return Err(ReshError::new(format!("unknown player field '{field}'"))),
    })
}

pub fn call_proxy_method(
    proxy: HostProxy,
    method: &str,
    args: &[Value],
    host: &dyn ReShellHost,
    heap: &Heap,
) -> Result<Value, ReshError> {
    match (proxy, method) {
        (HostProxy::SelfPlayer, "has_weapon") => {
            let id = args
                .first()
                .and_then(|v| v.as_i64())
                .ok_or_else(|| ReshError::new("$self.has_weapon: expected int id"))?;
            let p = host.player_info(host.self_id()).unwrap_or_default();
            Ok(Value::Bool(
                (0..6).contains(&id) && p.weapons[id as usize],
            ))
        }
        (HostProxy::SelfPlayer, "switch_state") => {
            let num = args
                .first()
                .and_then(|v| v.as_i64())
                .ok_or_else(|| ReshError::new("$self.switch_state: expected int switch id"))?;
            Ok(Value::Bool(host.switch_state(num as i32)))
        }
        (HostProxy::Players, "by_id") => {
            let cid = args
                .first()
                .and_then(|v| v.as_i64())
                .ok_or_else(|| ReshError::new("$players.by_id: expected int id"))?
                as i32;
            Ok(match host.player_info(cid) {
                Some(_) => Value::HostProxy(HostProxy::PlayerById(cid)),
                None => Value::Null,
            })
        }
        (HostProxy::Players, "by_name") => {
            let name = args
                .first()
                .and_then(|v| match v {
                    Value::Obj(r) => heap.as_str(*r),
                    _ => None,
                })
                .ok_or_else(|| ReshError::new("$players.by_name: expected string"))?;
            Ok(match host.player_by_name(name) {
                Some(cid) => Value::HostProxy(HostProxy::PlayerById(cid)),
                None => Value::Null,
            })
        }
        (HostProxy::Tuning(_), "at") => {
            let z = args
                .first()
                .and_then(|v| v.as_i64())
                .ok_or_else(|| ReshError::new("$tuning.at: expected zone id"))?;
            if !(0..=255).contains(&z) {
                return Err(ReshError::new("$tuning.at: zone must be in 0..=255"));
            }
            Ok(Value::HostProxy(HostProxy::Tuning(Some(z as u8))))
        }
        (HostProxy::Map, "tile" | "front_tile" | "is_solid" | "is_freeze" | "is_death" | "is_tele") => {
            if args.len() != 2 {
                return Err(ReshError::new(format!("$map.{method}: expected (x, y)")));
            }
            let x = args[0]
                .as_i64()
                .or_else(|| args[0].as_f64().map(|f| f.floor() as i64))
                .ok_or_else(|| ReshError::new(format!("$map.{method}: expected x")))? as i32;
            let y = args[1]
                .as_i64()
                .or_else(|| args[1].as_f64().map(|f| f.floor() as i64))
                .ok_or_else(|| ReshError::new(format!("$map.{method}: expected y")))? as i32;
            let info = host.map_tile(x, y);
            Ok(match method {
                "tile" => Value::Int(info.tile as i64),
                "front_tile" => Value::Int(info.front_tile as i64),
                "is_solid" => Value::Bool(info.is_solid),
                "is_freeze" => Value::Bool(info.is_freeze),
                "is_death" => Value::Bool(info.is_death),
                "is_tele" => Value::Bool(info.is_tele),
                _ => unreachable!(),
            })
        }
        _ => Err(ReshError::new(format!(
            "unknown method '{method}' on proxy"
        ))),
    }
}

pub fn with_collision_query<R>(
    host: &dyn ReShellHost,
    f: impl FnOnce(Option<CollisionQuery<'_>>) -> R,
) -> R {
    let (width, height) = host.map_dims();
    if width <= 0 || height <= 0 {
        f(None)
    } else {
        let query_fn = |x: i32, y: i32| host.map_tile(x, y).is_solid;
        f(Some(CollisionQuery {
            width,
            height,
            is_solid_tile: &query_fn,
        }))
    }
}
