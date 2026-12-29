//! Glue between `renet-extented`'s ReShell runtime and `renet-gameclient`.

use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::io::{Read, Write};
use std::rc::Rc;

use renet_client::ClientState;
use renet_console::config::VarKind;
use renet_console::{
    CFGFLAG_CLIENT, CLIENT_ID_GAME, CLIENT_ID_UNSPECIFIED, CONSOLE_DEFAULT_COLOR,
    OUTPUT_LEVEL_STANDARD,
};
use renet_engine::storage::{IOFLAG_APPEND, IOFLAG_READ, IOFLAG_WRITE, TYPE_ALL, TYPE_SAVE};
use renet_extented::resh::shell::contains_reshell_syntax;
use renet_extented::resh::state_bridge::{
    CamView, ClientView, MapTileInfo, ModeView, NetView, PlayerView, ReShellHost, ServerView,
    SpecView, TuningView, VoteView,
};
use renet_extented::resh::value::{ReshError, Value};
use renet_game::gamecore::{
    HOOK_FLYING, HOOK_GRABBED, HOOK_IDLE, HOOK_RETRACT_END, HOOK_RETRACT_START, HOOK_RETRACTED,
};
use renet_map::mapitems::{TILE_DEATH, TILE_DFREEZE, TILE_FREEZE};
use renet_net::time::{time_freq, time_get};
use renet_protocol::game::{NetMsg, PLAYERFLAG_CHATTING, PLAYERFLAG_IN_MENU};

use crate::component::Ctx;
use crate::state::{MAX, NUM_TUNEZONES, SERVERMODE_MOD, SERVERMODE_PURE};

/// Tracks edge-triggered player/race events between frames for `on(...)` subscriptions.
#[derive(Clone, Debug, Default)]
pub struct ReShellEventTracker {
    pub initialized: bool,
    pub was_frozen: bool,
    pub was_alive: bool,
    pub prev_best_time: i32,
}

pub struct GameClientReShellHost<'a, 'b> {
    pub ctx: &'a mut Ctx<'b>,
    pub untrusted: bool,
    pub fps_avg: f64,
    pub fps_min: f64,
    pub fps_max: f64,
}

impl<'a, 'b> GameClientReShellHost<'a, 'b> {
    pub fn new(ctx: &'a mut Ctx<'b>, untrusted: bool) -> Self {
        let dt = ctx.client.render_frame_time().max(1e-5) as f64;
        let fps = 1.0 / dt;
        Self {
            ctx,
            untrusted,
            fps_avg: fps,
            fps_min: fps,
            fps_max: fps,
        }
    }
}

fn hook_state_str(state: i32) -> &'static str {
    match state {
        HOOK_IDLE => "idle",
        HOOK_FLYING => "flying",
        HOOK_GRABBED => "grabbed",
        HOOK_RETRACTED | HOOK_RETRACT_START..=HOOK_RETRACT_END => "retracted",
        _ => "idle",
    }
}

impl ReShellHost for GameClientReShellHost<'_, '_> {
    fn self_id(&self) -> i32 {
        self.ctx.gs.snap.local_client_id
    }

    fn dummy_connected(&self) -> bool {
        self.ctx.client.dummy_connected()
    }

    fn dummy_active(&self) -> bool {
        self.ctx.config().cl_dummy != 0
    }

    fn dummy_copying(&self) -> bool {
        self.ctx.config().cl_dummy_copy_moves != 0
    }

    fn dummy_hammerfly(&self) -> bool {
        self.ctx.config().cl_dummy_hammer != 0
    }

    fn dummy_id(&self) -> i32 {
        self.ctx.gs.local_ids[1]
    }

    fn player_ids(&self) -> Vec<i32> {
        let mut ids = Vec::new();
        for i in 0..MAX {
            if self.ctx.gs.snap.player_infos[i].is_some() || self.ctx.gs.clients[i].active {
                ids.push(i as i32);
            }
        }
        ids
    }

    fn player_info(&self, cid: i32) -> Option<PlayerView> {
        let idx = usize::try_from(cid).ok()?;
        if idx >= MAX {
            return None;
        }
        let info = self.ctx.gs.snap.player_infos[idx];
        let c = &self.ctx.gs.clients[idx];
        let char_snap = &self.ctx.gs.snap.characters[idx];
        if info.is_none() && !c.active && cid != self.ctx.gs.snap.local_client_id {
            return None;
        }

        let core = &c.predicted;
        let tick_speed = self.ctx.client.game_tick_speed().max(1) as f64;
        let conn = if cid == self.ctx.gs.local_ids[1] { 1 } else { 0 };
        let cur_tick = self.ctx.client.game_tick(conn);
        let freeze_ticks = if c.freeze_end > cur_tick {
            c.freeze_end - cur_tick
        } else {
            0
        };
        let frozen = c.freeze_end > 0 || core.is_in_freeze || c.deep_frozen || c.live_frozen;
        let tune_zone = self
            .ctx
            .gs
            .collision
            .is_tune(self.ctx.gs.collision.get_pure_map_index(core.pos.x, core.pos.y));
        let tuning = self.ctx.gs.tuning_list[tune_zone.clamp(0, 255) as usize];
        let grounded = self
            .ctx
            .gs
            .collision
            .is_solid(core.pos.x as i32, (core.pos.y + 16.0) as i32)
            != 0;
        let other_positions: Vec<_> = self
            .ctx
            .gs
            .clients
            .iter()
            .enumerate()
            .filter_map(|(i, other)| {
                (i != idx && other.active && !other.paused && !other.spec)
                    .then_some(other.predicted.pos)
            })
            .collect();
        let on_players = renet_extented::is_standing_on_players(core.pos, &other_positions);
        let mut weapons = [false; 6];
        for (w_idx, slot) in weapons.iter_mut().enumerate() {
            *slot = core.weapons[w_idx].got;
        }
        let active_weapon = core.active_weapon;
        let ammo = if (0..6).contains(&active_weapon) {
            core.weapons[active_weapon as usize].ammo
        } else {
            0
        };
        let has_flag = self
            .ctx
            .gs
            .snap
            .game_data_obj
            .is_some_and(|gd| gd.flag_carrier_red == cid || gd.flag_carrier_blue == cid);
        let race_time = if self.ctx.gs.last_race_tick >= 0 && cur_tick >= self.ctx.gs.last_race_tick
        {
            (cur_tick - self.ctx.gs.last_race_tick) as f64 / tick_speed
        } else {
            0.0
        };
        let best_time = if c.finish_time_seconds >= 0 {
            c.finish_time_seconds as f64 + c.finish_time_millis as f64 / 1000.0
        } else {
            -1.0
        };
        let p_flags = char_snap.cur.player_flags;
        let pos = if cid == self.ctx.gs.snap.local_client_id {
            self.ctx.gs.local_character_pos
        } else {
            core.pos
        };

        Some(PlayerView {
            id: cid,
            name: c.name.clone(),
            clan: c.clan.clone(),
            country: c.country,
            skin: c.skin_name.clone(),
            ping: info.map_or(0, |p| p.latency),
            score: info.map_or(0, |p| p.score),
            team: c.team,
            dd_team: self.ctx.gs.teams.team(cid),
            auth_level: c.auth_level,
            afk: c.afk,
            paused: c.paused,
            spec: c.spec,
            alive: char_snap.active,
            friend: c.friend,
            foe: c.foe,
            muted: c.chat_ignore,
            finish_time: c.finish_time_seconds,
            in_menu: (p_flags & PLAYERFLAG_IN_MENU) != 0,
            chatting: (p_flags & PLAYERFLAG_CHATTING) != 0,
            pos: [pos.x as f64, pos.y as f64],
            vel: [core.vel.x as f64, core.vel.y as f64],
            angle: c.angle as f64,
            direction: core.direction,
            grounded,
            on_players,
            in_freeze_tile: core.is_in_freeze,
            tune_zone,
            jumps: core.jumps.max(tuning.air_jump_impulse.get().signum() as i32 + 1),
            jumps_used: core.jumped_total,
            endless_jump: c.endless_jump,
            jetpack: c.jetpack,
            solo: c.solo,
            super_mode: c.super_,
            invincible: c.invincible,
            collision_disabled: c.collision_disabled,
            frozen,
            deep_frozen: c.deep_frozen,
            live_frozen: c.live_frozen,
            freeze_ticks,
            freeze_secs: freeze_ticks as f64 / tick_speed,
            health: char_snap.cur.health,
            armor: char_snap.cur.armor,
            ninja_ticks: (cur_tick - core.ninja.activation_tick).max(0),
            weapon: active_weapon,
            ammo,
            reload_ticks: char_snap.cur.attack_tick,
            weapons,
            has_telegun_gun: c.has_telegun_gun,
            has_telegun_grenade: c.has_telegun_grenade,
            has_telegun_laser: c.has_telegun_laser,
            last_unfrozen_weapon: c.last_unfrozen_weapon,
            hook_state: hook_state_str(core.hook_state).to_owned(),
            hook_pos: [core.hook_pos.x as f64, core.hook_pos.y as f64],
            hook_dir: [core.hook_dir.x as f64, core.hook_dir.y as f64],
            hook_ticks_left: ((tuning.hook_duration.get() * tick_speed as f32) as i32
                - core.hook_tick)
                .max(0),
            hooked_player: core.hooked_player(),
            endless_hook: c.endless_hook,
            hook_hit_disabled: c.hook_hit_disabled,
            race_active: self.ctx.gs.last_race_tick >= 0,
            race_time,
            best_time,
            has_flag,
        })
    }

    fn player_by_name(&self, name: &str) -> Option<i32> {
        for i in 0..MAX {
            let c = &self.ctx.gs.clients[i];
            if (self.ctx.gs.snap.player_infos[i].is_some() || c.active) && c.name == name {
                return Some(i as i32);
            }
        }
        None
    }

    fn switch_state(&self, num: i32) -> bool {
        let idx = usize::try_from(num).ok();
        let self_idx = usize::try_from(self.ctx.gs.snap.local_client_id).ok();
        match (self_idx, idx) {
            (Some(s), Some(n)) if s < MAX && n < 256 => self.ctx.gs.clients[s].switch_states[n],
            _ => false,
        }
    }

    fn spec_view(&self) -> SpecView {
        let spec = &self.ctx.gs.snap.spec_info;
        let tid = spec.spectator_id;
        let target_name = usize::try_from(tid)
            .ok()
            .filter(|&i| i < MAX)
            .map(|i| self.ctx.gs.clients[i].name.clone())
            .unwrap_or_default();
        let mv_active = self
            .ctx
            .comps
            .multi_view
            .as_ref()
            .is_some_and(|m| m.is_activated());
        SpecView {
            active: spec.active,
            freeview: spec.use_position,
            follow: spec.active && !spec.use_position,
            multiview: mv_active,
            target_id: tid,
            target_name,
            pos: [spec.position.x as f64, spec.position.y as f64],
            zoom: spec.zoom as f64,
            deadzone: spec.deadzone,
            follow_factor: spec.follow_factor,
            spectator_count: self
                .ctx
                .gs
                .snap
                .spectator_count
                .map_or(0, |s| s.num_spectators),
        }
    }

    fn cam_view(&self) -> CamView {
        let center = self
            .ctx
            .comps
            .camera
            .as_deref()
            .map_or(Default::default(), |c| c.center);
        let zoom = self
            .ctx
            .comps
            .camera
            .as_deref()
            .map_or(1.0, |c| c.zoom);
        let dummy = self.ctx.dummy();
        let target = self
            .ctx
            .comps
            .controls
            .as_deref()
            .map_or(Default::default(), |c| c.target_pos[dummy]);
        let screen_h = 600.0;
        let screen_w = self.ctx.media.graphics.borrow().screen_aspect() as f64 * screen_h;
        CamView {
            pos: [center.x as f64, center.y as f64],
            zoom: zoom as f64,
            mouse_world: [target.x as f64, target.y as f64],
            mouse_rel: [(target.x - center.x) as f64, (target.y - center.y) as f64],
            screen_w,
            screen_h,
        }
    }

    fn server_view(&self) -> ServerView {
        let info = self.ctx.client.server_info();
        let addr = self.ctx.client.server_address().to_string();
        let gd = self.ctx.gs.snap.game_data_obj;
        let best = if self.ctx.gs.map_best_time_seconds >= 0 {
            self.ctx.gs.map_best_time_seconds as f64
                + self.ctx.gs.map_best_time_millis as f64 / 1000.0
        } else {
            -1.0
        };
        let mode = match self.ctx.gs.server_mode {
            SERVERMODE_PURE => "pure",
            SERVERMODE_MOD => "mod",
            _ => "puremod",
        };
        ServerView {
            ip: addr,
            name: info.name.clone(),
            gametype: info.game_type.clone(),
            map: info.map.clone(),
            map_description: self.ctx.gs.map_description.clone(),
            map_best_time: best,
            num_players: self.ctx.gs.snap.num_players,
            team_red_size: self.ctx.gs.snap.team_size[0],
            team_blue_size: self.ctx.gs.snap.team_size[1],
            score_red: gd.map_or(0, |d| d.teamscore_red),
            score_blue: gd.map_or(0, |d| d.teamscore_blue),
            game_paused: self.ctx.gs.game_paused,
            game_over: self.ctx.gs.game_over,
            tick: self.ctx.client.game_tick(0) as i64,
            tick_speed: self.ctx.client.game_tick_speed(),
            server_mode: mode.to_owned(),
        }
    }

    fn mode_view(&self) -> ModeView {
        let g = &self.ctx.gs.game_info;
        ModeView {
            race: g.race,
            pvp: g.pvp,
            ddrace: g.entities_ddrace,
            ddnet: g.entities_ddnet,
            fng: g.entities_fng,
            vanilla: g.entities_vanilla,
            bw: g.entities_bw,
            fddrace: g.entities_fddrace,
            flag_starts_race: g.flag_starts_race,
            time_score: g.time_score,
            unlimited_ammo: g.unlimited_ammo,
            allow_zoom: g.allow_zoom,
            allow_hook_coll: g.allow_hook_coll,
            ddrace_team: g.ddrace_team,
            min_team_size: g.min_team_size,
            max_team_size: g.max_team_size,
            num_ddrace_teams: g.num_ddrace_teams,
            old_laser: g.old_laser,
            no_weak_hook_and_bounce: g.no_weak_hook_and_bounce,
        }
    }

    fn tuning_view(&self, zone: Option<u8>) -> Option<TuningView> {
        let z = match zone {
            Some(z) => z as usize,
            None => self.ctx.gs.local_tune_zone[self.ctx.dummy()].max(0) as usize,
        };
        if z >= NUM_TUNEZONES {
            return None;
        }
        let t = self.ctx.gs.tuning_list[z];
        Some(TuningView {
            zone: z as i32,
            gravity: t.gravity.get() as f64,
            ground_control_speed: t.ground_control_speed.get() as f64,
            ground_control_accel: t.ground_control_accel.get() as f64,
            ground_friction: t.ground_friction.get() as f64,
            ground_jump_impulse: t.ground_jump_impulse.get() as f64,
            air_jump_impulse: t.air_jump_impulse.get() as f64,
            air_control_speed: t.air_control_speed.get() as f64,
            air_control_accel: t.air_control_accel.get() as f64,
            air_friction: t.air_friction.get() as f64,
            hook_length: t.hook_length.get() as f64,
            hook_fire_speed: t.hook_fire_speed.get() as f64,
            hook_drag_accel: t.hook_drag_accel.get() as f64,
            hook_drag_speed: t.hook_drag_speed.get() as f64,
            hook_duration: t.hook_duration.get() as f64,
            player_collision: t.player_collision.get() as f64,
            player_hooking: t.player_hooking.get() as f64,
            jetpack_strength: t.jetpack_strength.get() as f64,
            gun_speed: t.gun_speed.get() as f64,
            shotgun_speed: t.shotgun_speed.get() as f64,
            grenade_speed: t.grenade_speed.get() as f64,
            laser_reach: t.laser_reach.get() as f64,
            laser_bounce_num: t.laser_bounce_num.get() as f64,
            player_speed: t.ground_control_speed.get() as f64,
        })
    }

    fn vote_view(&self) -> VoteView {
        let v = self.ctx.comps.voting.as_deref();
        let closetime = v.map_or(0, |v| v.closetime);
        let active = closetime > 0 && time_get() < closetime;
        let time_left = if active {
            ((closetime - time_get()) as f64 / time_freq().max(1) as f64).max(0.0)
        } else {
            0.0
        };
        VoteView {
            active,
            description: v.map_or_else(String::new, |v| v.description.clone()),
            command: v.map_or_else(String::new, |v| v.reason.clone()),
            time_left,
            yes: v.map_or(0, |v| v.yes),
            no: v.map_or(0, |v| v.no),
            pass: v.map_or(0, |v| v.pass),
            total: v.map_or(0, |v| v.total),
            my_vote: v.map_or(0, |v| v.voted),
            queued: self.ctx.gs.vote_ext.queued.is_some(),
        }
    }

    fn map_dims(&self) -> (i32, i32) {
        (
            self.ctx.gs.collision.width(),
            self.ctx.gs.collision.height(),
        )
    }

    fn map_tile(&self, x: i32, y: i32) -> MapTileInfo {
        let col = &self.ctx.gs.collision;
        let w = col.width();
        let h = col.height();
        if x < 0 || y < 0 || x >= w || y >= h {
            return MapTileInfo::default();
        }
        let idx = y * w + x;
        let tile = col.get_tile_index(idx);
        let front_tile = col.get_front_tile_index(idx);
        MapTileInfo {
            tile,
            front_tile,
            is_solid: col.is_solid(x * 32 + 16, y * 32 + 16) != 0,
            is_freeze: tile == TILE_FREEZE
                || front_tile == TILE_FREEZE
                || tile == TILE_DFREEZE
                || front_tile == TILE_DFREEZE,
            is_death: tile == TILE_DEATH || front_tile == TILE_DEATH,
            is_tele: col.is_teleport(idx) != 0 || col.is_evil_teleport(idx) != 0,
        }
    }

    fn net_view(&self) -> NetView {
        let state = match self.ctx.client.state() {
            ClientState::Offline => "offline",
            ClientState::Connecting => "connecting",
            ClientState::Loading => "loading",
            ClientState::Online => "online",
            ClientState::DemoPlayback => "demo",
            ClientState::Quitting | ClientState::Restarting => "offline",
        };
        let ping = usize::try_from(self.ctx.gs.snap.local_client_id)
            .ok()
            .and_then(|i| self.ctx.gs.snap.player_infos.get(i).copied().flatten())
            .map_or(0, |p| p.latency);
        let fps = 1.0 / self.ctx.client.frame_time_average().max(1e-5) as f64;
        let rec_demo = (0..crate::state::RECORDER_MAX)
            .any(|i| self.ctx.client.demo_recorder(i).is_recording());
        NetView {
            state: state.to_owned(),
            ping,
            fps,
            fps_avg: self.fps_avg,
            fps_min: self.fps_min,
            fps_max: self.fps_max,
            jitter: self.ctx.gs.network_timing.jitter_ms() as f64,
            pred_margin: self.ctx.client.get_prediction_time(),
            recording_demo: rec_demo,
            recording_video: renet_video::is_current(),
        }
    }

    fn client_view(&self) -> ClientView {
        let now_ms = (time_get() * 1000 / time_freq().max(1)) as i64;
        let unix = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| d.as_secs() as i64);
        ClientView {
            lang: self.ctx.config().cl_languagefile.clone(),
            window_active: self.ctx.client.graphics.window_active(),
            chat_open: self.ctx.comps.chat.as_deref().is_some_and(|c| c.is_active()),
            console_open: self
                .ctx
                .comps
                .game_console
                .as_deref()
                .is_some_and(|c| c.is_active()),
            menu_open: self.ctx.comps.menus.as_deref().is_some_and(|m| m.is_active()),
            scoreboard_open: self
                .ctx
                .comps
                .scoreboard
                .as_deref()
                .is_some_and(|s| s.is_raw_active()),
            time_ms: now_ms,
            unix,
            dt: self.ctx.client.render_frame_time() as f64,
        }
    }

    fn get_cvar(&self, name: &str) -> Option<Value> {
        if let Some(raw) = self.ctx.gs.extented.get_value_string(name) {
            if let Ok(n) = raw.parse::<i64>() {
                return Some(Value::Int(n));
            }
            return None;
        }
        let cm = self.ctx.client.config_manager.borrow();
        let def = cm.find_variable(name)?;
        let cfg = self.ctx.client.config();
        match &def.kind {
            VarKind::Int { get, .. } => Some(Value::Int(get(cfg) as i64)),
            VarKind::Color { get, .. } => Some(Value::Int(get(cfg) as i64)),
            VarKind::Str { .. } => None,
        }
    }

    fn get_cvar_str(&self, name: &str) -> Option<String> {
        if let Some(raw) = self.ctx.gs.extented.get_value_string(name) {
            return Some(raw);
        }
        let cm = self.ctx.client.config_manager.borrow();
        let def = cm.find_variable(name)?;
        let cfg = self.ctx.client.config();
        match &def.kind {
            VarKind::Str { get, .. } => Some(get(cfg).to_owned()),
            _ => None,
        }
    }

    fn set_cvar(&mut self, name: &str, val: Value) -> Result<(), ReshError> {
        if self.ctx.gs.extented.get_value_string(name).is_some() {
            let text = match val {
                Value::Bool(b) => i32::from(b).to_string(),
                Value::Int(n) => n.to_string(),
                Value::Float(f) => (f as i64).to_string(),
                _ => return Err(ReshError::new(format!("invalid value for '{name}'"))),
            };
            self.ctx
                .gs
                .extented
                .apply_key_value(name, &text)
                .map_err(ReshError::new)?;
            self.ctx.gs.extented.save(&self.ctx.client.storage);
            return Ok(());
        }
        let kind: &'static VarKind = {
            let cm = self.ctx.client.config_manager.borrow();
            let Some(def) = cm.find_variable(name) else {
                return Err(ReshError::new(format!("unknown cvar '{name}'")));
            };
            &def.kind
        };
        match kind {
            VarKind::Int { set, min, max, .. } => {
                let raw = val
                    .as_i64()
                    .or_else(|| val.as_f64().map(|f| f as i64))
                    .ok_or_else(|| ReshError::new(format!("cvar '{name}' expects int")))?;
                set(self.ctx.client.config_mut(), (raw as i32).clamp(*min, *max));
                Ok(())
            }
            VarKind::Color { set, .. } => {
                let raw = val
                    .as_i64()
                    .ok_or_else(|| ReshError::new(format!("cvar '{name}' expects int color")))?;
                set(self.ctx.client.config_mut(), raw as u32);
                Ok(())
            }
            VarKind::Str { .. } => {
                let text = match val {
                    Value::Int(n) => n.to_string(),
                    Value::Float(f) => f.to_string(),
                    Value::Bool(b) => i32::from(b).to_string(),
                    _ => String::new(),
                };
                self.ctx.client.console.execute_line_direct_stroked(
                    true,
                    &format!("{name} \"{text}\""),
                    CLIENT_ID_UNSPECIFIED,
                    false,
                );
                Ok(())
            }
        }
    }

    fn exec_console_captured(&mut self, line: &str) -> (bool, Vec<String>) {
        let prev_sink = self.ctx.client.console.log_sink();
        let buf: Rc<RefCell<Vec<String>>> = Rc::new(RefCell::new(Vec::new()));
        let buf_clone = buf.clone();
        self.ctx.client.console.set_log_sink(Rc::new(move |msg| {
            buf_clone.borrow_mut().push(msg.line.clone());
        }));
        let client_id = if self.untrusted {
            CLIENT_ID_GAME
        } else {
            CLIENT_ID_UNSPECIFIED
        };
        let ok1 = self
            .ctx
            .client
            .console
            .execute_line_direct_stroked(true, line, client_id, true);
        let ok2 = self
            .ctx
            .client
            .console
            .execute_line_direct_stroked(false, line, client_id, true);
        self.ctx.client.console.set_log_sink(prev_sink);
        self.ctx.run_pending();
        let lines = buf.borrow().clone();
        (ok1 && ok2, lines)
    }

    fn print_console(&mut self, line: &str) {
        self.ctx.client.console.print(
            OUTPUT_LEVEL_STANDARD,
            "reshell",
            &crate::util::str_copy(line, 1024),
            CONSOLE_DEFAULT_COLOR,
        );
    }

    fn register_define_command(&mut self, name: &str, is_stroke: bool) {
        let help = if is_stroke {
            "ReShell stroke define (+cmd)"
        } else {
            "ReShell define function"
        };
        self.ctx
            .client
            .console
            .register_temp(name, "", CFGFLAG_CLIENT, help);
    }

    fn write_sandbox_file(
        &mut self,
        rel_path: &str,
        content: &str,
        append: bool,
    ) -> Result<(), ReshError> {
        if rel_path.contains("..") || rel_path.starts_with('/') || rel_path.starts_with('\\') {
            return Err(ReshError::new(
                "redirect path must stay inside Storage scripts/out/",
            ));
        }
        let clean = rel_path.trim_start_matches("./");
        let full = format!("scripts/out/{clean}");
        let flags = if append {
            IOFLAG_WRITE | IOFLAG_APPEND
        } else {
            IOFLAG_WRITE
        };
        let Some((mut file, _)) = self.ctx.client.storage.open_file(&full, flags, TYPE_SAVE)
        else {
            return Err(ReshError::new(format!("failed to open '{full}' for writing")));
        };
        file.write_all(content.as_bytes())
            .map_err(|e| ReshError::new(format!("write failed: {e}")))
    }

    fn read_script_file(&self, rel_path: &str) -> Option<Vec<u8>> {
        let (mut file, _) = self
            .ctx
            .client
            .storage
            .open_file(rel_path, IOFLAG_READ, TYPE_ALL)?;
        let mut out = Vec::new();
        file.read_to_end(&mut out).ok()?;
        Some(out)
    }

    fn read_cache_file(&self, name: &str) -> Option<Vec<u8>> {
        let path = format!("cache/reshell/{name}");
        let (mut file, _) = self
            .ctx
            .client
            .storage
            .open_file(&path, IOFLAG_READ, TYPE_SAVE)?;
        let mut out = Vec::new();
        file.read_to_end(&mut out).ok()?;
        Some(out)
    }

    fn write_cache_file(&mut self, name: &str, bytes: &[u8]) {
        let path = format!("cache/reshell/{name}");
        if let Some((mut file, _)) = self.ctx.client.storage.open_file(&path, IOFLAG_WRITE, TYPE_SAVE)
        {
            let _ = file.write_all(bytes);
        }
    }

    fn current_tick(&self) -> i64 {
        self.ctx.client.game_tick(0) as i64
    }

    fn current_time_ms(&self) -> u64 {
        (time_get() * 1000 / time_freq().max(1)) as u64
    }

    fn allow_run(&self) -> bool {
        self.ctx.gs.extented.resh_allow_run != 0
    }

    fn cache_enabled(&self) -> bool {
        self.ctx.gs.extented.resh_cache != 0
    }

    fn frame_budget(&self) -> usize {
        self.ctx.gs.extented.resh_frame_budget.clamp(1_000, 500_000) as usize
    }

    fn is_untrusted_context(&self) -> bool {
        self.untrusted
    }
}

pub fn install_reshell_hooks(ctx: &mut Ctx<'_>, enabled_flag: Rc<Cell<bool>>) {
    let q = ctx.cmds.clone();
    let flag = enabled_flag;
    ctx.client.console.set_line_interceptor(Some(Rc::new(
        move |console, stroke, line, client_id, _interpret_semicolons| {
            if !flag.get() {
                return false;
            }
            let head = renet_extented::resh::shell::split_shell_words(line)
                .into_iter()
                .next()
                .unwrap_or_default();
            let is_reshell_define = !head.is_empty()
                && console
                    .get_command_info(&head, CFGFLAG_CLIENT, true)
                    .is_some_and(|info| info.help.starts_with("ReShell "));
            if !contains_reshell_syntax(line) && !is_reshell_define {
                return false;
            }
            let owned = line.to_owned();
            let untrusted = client_id == CLIENT_ID_GAME;
            q.push_ctx(move |ctx| {
                let mut rt = std::mem::take(&mut ctx.gs.reshell);
                let mut host = GameClientReShellHost::new(ctx, untrusted);
                if !rt.execute_console_line(&mut host, stroke, &owned) {
                    host.ctx.client.console.execute_line_direct_stroked(
                        stroke,
                        &owned,
                        client_id,
                        true,
                    );
                }
                ctx.gs.reshell = rt;
            });
            true
        },
    )));
}

pub fn register_reshell_commands(ctx: &mut Ctx<'_>) {
    ctx.register(
        "resh",
        "r[file]",
        CFGFLAG_CLIENT,
        "Run a ReShell (.resh or RSHB bytecode) script",
        |_, r| {
            let raw = r.get_string(0).to_owned();
            Some(Box::new(move |ctx: &mut Ctx<'_>| {
                if ctx.gs.extented.console_reshell == 0 {
                    ctx.client.console.print(
                        OUTPUT_LEVEL_STANDARD,
                        "reshell",
                        "ReShell is disabled (enable with re_resh 1).",
                        CONSOLE_DEFAULT_COLOR,
                    );
                    return;
                }
                let words = renet_extented::resh::shell::split_shell_words(&raw);
                let Some(path) = words.first().cloned() else {
                    return;
                };
                let args = words[1..].to_vec();
                let mut rt = std::mem::take(&mut ctx.gs.reshell);
                let mut host = GameClientReShellHost::new(ctx, false);
                if let Err(err) = rt.run_script(&mut host, &path, &args) {
                    host.print_console(&format!("[reshell] {err}"));
                }
                ctx.gs.reshell = rt;
            }))
        },
    );

    ctx.register(
        "resh_ps",
        "",
        CFGFLAG_CLIENT,
        "List active ReShell fibers, timers, async jobs, and event listeners",
        |_, _| {
            Some(Box::new(|ctx: &mut Ctx<'_>| {
                let tasks = ctx.gs.reshell.ps();
                if tasks.is_empty() {
                    ctx.client.console.print(
                        OUTPUT_LEVEL_STANDARD,
                        "reshell",
                        "No active ReShell tasks.",
                        CONSOLE_DEFAULT_COLOR,
                    );
                    return;
                }
                for t in tasks {
                    let line = format!("#{} [{}] {}", t.id, t.kind, t.label);
                    ctx.client.console.print(
                        OUTPUT_LEVEL_STANDARD,
                        "reshell",
                        &crate::util::str_copy(&line, 256),
                        CONSOLE_DEFAULT_COLOR,
                    );
                }
            }))
        },
    );

    ctx.register(
        "resh_kill",
        "i[id]",
        CFGFLAG_CLIENT,
        "Stop a ReShell fiber, timer, async job, or event listener by ID",
        |_, r| {
            let id = r.get_integer(0);
            Some(Box::new(move |ctx: &mut Ctx<'_>| {
                let ok = id > 0 && ctx.gs.reshell.kill(id as u64);
                let msg = if ok {
                    format!("Stopped ReShell task #{id}.")
                } else {
                    format!("No ReShell task #{id} found.")
                };
                ctx.client.console.print(
                    OUTPUT_LEVEL_STANDARD,
                    "reshell",
                    &msg,
                    CONSOLE_DEFAULT_COLOR,
                );
            }))
        },
    );

    ctx.register(
        "resh_kill_all",
        "",
        CFGFLAG_CLIENT,
        "Stop all active ReShell tasks, timers, and event listeners",
        |_, _| {
            Some(Box::new(|ctx: &mut Ctx<'_>| {
                let n = ctx.gs.reshell.kill_all();
                let msg = format!("Stopped {n} ReShell task(s).");
                ctx.client.console.print(
                    OUTPUT_LEVEL_STANDARD,
                    "reshell",
                    &msg,
                    CONSOLE_DEFAULT_COLOR,
                );
            }))
        },
    );

    ctx.register(
        "resh_vars",
        "",
        CFGFLAG_CLIENT,
        "List ReShell public variables and registered define commands",
        |_, _| {
            Some(Box::new(|ctx: &mut Ctx<'_>| {
                for (k, v) in ctx.gs.reshell.vars() {
                    let line = format!("public {k} = {v}");
                    ctx.client.console.print(
                        OUTPUT_LEVEL_STANDARD,
                        "reshell",
                        &crate::util::str_copy(&line, 256),
                        CONSOLE_DEFAULT_COLOR,
                    );
                }
                for (name, is_stroke) in ctx.gs.reshell.define_names() {
                    let tag = if is_stroke { "stroke define" } else { "define" };
                    let line = format!("{tag}: {name}");
                    ctx.client.console.print(
                        OUTPUT_LEVEL_STANDARD,
                        "reshell",
                        &crate::util::str_copy(&line, 256),
                        CONSOLE_DEFAULT_COLOR,
                    );
                }
            }))
        },
    );

    ctx.register(
        "resh_gc",
        "",
        CFGFLAG_CLIENT,
        "Run ReShell garbage collection and print heap statistics",
        |_, _| {
            Some(Box::new(|ctx: &mut Ctx<'_>| {
                let freed = ctx.gs.reshell.collect_garbage();
                let (live, bytes, next_gc) = ctx.gs.reshell.gc_stats();
                let msg = format!(
                    "GC freed {freed} object(s); live={live}, bytes={bytes}, next_gc={next_gc}"
                );
                ctx.client.console.print(
                    OUTPUT_LEVEL_STANDARD,
                    "reshell",
                    &msg,
                    CONSOLE_DEFAULT_COLOR,
                );
            }))
        },
    );
}

pub fn step_reshell_frame(ctx: &mut Ctx<'_>, was_new_tick: bool) {
    ctx.gs
        .reshell_enabled_flag
        .set(ctx.gs.extented.console_reshell != 0);
    if ctx.gs.extented.console_reshell == 0 {
        return;
    }

    // Track local player state transitions for events
    if let Some(lid) = usize::try_from(ctx.gs.snap.local_client_id).ok()
        && lid < MAX
        && ctx.client.state() == ClientState::Online
    {
        let c = &ctx.gs.clients[lid];
        let core = &c.predicted;
        let frozen = c.freeze_end > 0 || core.is_in_freeze || c.deep_frozen || c.live_frozen;
        let alive = ctx.gs.snap.characters[lid].active;
        let best = c.finish_time_seconds;

        if !ctx.gs.reshell_events.initialized {
            ctx.gs.reshell_events.initialized = true;
            ctx.gs.reshell_events.was_frozen = frozen;
            ctx.gs.reshell_events.was_alive = alive;
            ctx.gs.reshell_events.prev_best_time = best;
        } else {
            if frozen && !ctx.gs.reshell_events.was_frozen {
                ctx.gs.reshell.emit_event("freeze", HashMap::new());
            } else if !frozen && ctx.gs.reshell_events.was_frozen {
                ctx.gs.reshell.emit_event("unfreeze", HashMap::new());
            }
            if alive && !ctx.gs.reshell_events.was_alive {
                ctx.gs.reshell.emit_event("spawn", HashMap::new());
            } else if !alive && ctx.gs.reshell_events.was_alive {
                ctx.gs.reshell.emit_event("death", HashMap::new());
            }
            if best >= 0 && best != ctx.gs.reshell_events.prev_best_time {
                let mut payload = HashMap::new();
                payload.insert("seconds".to_owned(), Value::Int(best as i64));
                ctx.gs.reshell.emit_event("finish", payload);
            }
            ctx.gs.reshell_events.was_frozen = frozen;
            ctx.gs.reshell_events.was_alive = alive;
            ctx.gs.reshell_events.prev_best_time = best;
        }
    } else {
        ctx.gs.reshell_events.initialized = false;
    }

    if was_new_tick {
        let mut payload = HashMap::new();
        payload.insert("tick".to_owned(), Value::Int(ctx.client.game_tick(0) as i64));
        ctx.gs.reshell.emit_event("tick", payload);
    }

    let mut rt = std::mem::take(&mut ctx.gs.reshell);
    let mut host = GameClientReShellHost::new(ctx, false);
    rt.step_frame(&mut host);
    ctx.gs.reshell = rt;
}

pub fn emit_reshell_message_events(ctx: &mut Ctx<'_>, msg: &NetMsg) {
    if ctx.gs.extented.console_reshell == 0 {
        return;
    }
    match msg {
        NetMsg::SvChat(m) => {
            let mut rt = std::mem::take(&mut ctx.gs.reshell);
            let mut payload = HashMap::new();
            payload.insert("client_id".to_owned(), Value::Int(m.client_id as i64));
            payload.insert("team".to_owned(), Value::Int(m.team as i64));
            if let Ok(s) = rt.heap.alloc_string(&m.message) {
                payload.insert("text".to_owned(), Value::Obj(s));
            }
            rt.emit_event("chat", payload);
            ctx.gs.reshell = rt;
        }
        NetMsg::SvVoteSet(m) => {
            let mut rt = std::mem::take(&mut ctx.gs.reshell);
            if m.timeout > 0 {
                let mut payload = HashMap::new();
                payload.insert("timeout".to_owned(), Value::Int(m.timeout as i64));
                if let Ok(d) = rt.heap.alloc_string(&m.description) {
                    payload.insert("description".to_owned(), Value::Obj(d));
                }
                if let Ok(r) = rt.heap.alloc_string(&m.reason) {
                    payload.insert("command".to_owned(), Value::Obj(r));
                }
                rt.emit_event("vote_start", payload);
            } else {
                rt.emit_event("vote_end", HashMap::new());
            }
            ctx.gs.reshell = rt;
        }
        _ => {}
    }
}

pub fn emit_reshell_state_event(ctx: &mut Ctx<'_>, new: ClientState, old: ClientState) {
    if ctx.gs.extented.console_reshell == 0 {
        return;
    }
    if new == ClientState::Online && old != ClientState::Online {
        ctx.gs.reshell.emit_event("connect", HashMap::new());
    } else if old == ClientState::Online && new < ClientState::Online {
        ctx.gs.reshell.emit_event("disconnect", HashMap::new());
    }
}

pub fn emit_reshell_dummy_swap(ctx: &mut Ctx<'_>) {
    if ctx.gs.extented.console_reshell != 0 {
        ctx.gs.reshell.emit_event("dummy_swap", HashMap::new());
    }
}

/// Evaluates ReShell `$var` / `${expr}` templates in BindWheel sector names for rendering.
pub fn resolve_bindwheel_entries<'a>(
    ctx: &mut Ctx<'_>,
    entries: &'a [renet_extented::BindWheelEntry],
) -> std::borrow::Cow<'a, [renet_extented::BindWheelEntry]> {
    if ctx.gs.extented.console_reshell == 0 || !entries.iter().any(|e| e.name.contains('$')) {
        return std::borrow::Cow::Borrowed(entries);
    }
    let mut rt = std::mem::take(&mut ctx.gs.reshell);
    let mut resolved = entries.to_vec();
    {
        let mut host = GameClientReShellHost::new(ctx, false);
        for entry in &mut resolved {
            if entry.name.contains('$')
                && let Ok(text) = rt.eval_interp_text(&mut host, &entry.name)
            {
                entry.name = text;
            }
        }
    }
    ctx.gs.reshell = rt;
    std::borrow::Cow::Owned(resolved)
}

/// Lists `.resh` / `.rshb` files from Storage for console completion.
pub fn possible_resh_scripts(ctx: &Ctx<'_>, prefix: &str) -> Vec<String> {
    let mut files = Vec::new();
    let lower = prefix.to_ascii_lowercase();
    ctx.client.storage.list_directory(TYPE_ALL, "", &mut |name, is_dir, _| {
        if !is_dir
            && (name.ends_with(".resh") || name.ends_with(".rshb"))
            && name.to_ascii_lowercase().starts_with(&lower)
        {
            files.push(name.to_owned());
        }
        false
    });
    ctx.client
        .storage
        .list_directory(TYPE_ALL, "scripts", &mut |name, is_dir, _| {
            if !is_dir && (name.ends_with(".resh") || name.ends_with(".rshb")) {
                let rel = format!("scripts/{name}");
                if rel.to_ascii_lowercase().starts_with(&lower)
                    || name.to_ascii_lowercase().starts_with(&lower)
                {
                    files.push(rel);
                }
            }
            false
        });
    files.sort();
    files.dedup();
    files
}
