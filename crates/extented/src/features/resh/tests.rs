use std::collections::HashMap;

use super::state_bridge::{
    CamView, ClientView, MapTileInfo, ModeView, NetView, PlayerView, ReShellHost, ServerView,
    SpecView, TuningView, VoteView,
};
use super::value::Value;
use super::ReShellRuntime;

struct MockHost {
    tick: i64,
    time_ms: u64,
    allow_run: bool,
    cache_enabled: bool,
    frame_budget: usize,
    untrusted: bool,
    cvars: HashMap<String, Value>,
    scripts: HashMap<String, Vec<u8>>,
    cache: HashMap<String, Vec<u8>>,
    sandbox_files: HashMap<String, String>,
    prints: Vec<String>,
    executed: Vec<String>,
    registered_defines: Vec<(String, bool)>,
    player_pos: [f64; 2],
    player_frozen: bool,
    dummy_connected: bool,
}

impl Default for MockHost {
    fn default() -> Self {
        let mut cvars = HashMap::new();
        cvars.insert("cl_predict".to_owned(), Value::Int(1));
        cvars.insert("cl_default_zoom".to_owned(), Value::Int(1));
        Self {
            tick: 100,
            time_ms: 1000,
            allow_run: false,
            cache_enabled: true,
            frame_budget: 50_000,
            untrusted: false,
            cvars,
            scripts: HashMap::new(),
            cache: HashMap::new(),
            sandbox_files: HashMap::new(),
            prints: Vec::new(),
            executed: Vec::new(),
            registered_defines: Vec::new(),
            player_pos: [640.0, 320.0],
            player_frozen: false,
            dummy_connected: true,
        }
    }
}

impl ReShellHost for MockHost {
    fn self_id(&self) -> i32 {
        0
    }
    fn dummy_connected(&self) -> bool {
        self.dummy_connected
    }
    fn dummy_active(&self) -> bool {
        false
    }
    fn dummy_copying(&self) -> bool {
        false
    }
    fn dummy_hammerfly(&self) -> bool {
        false
    }
    fn dummy_id(&self) -> i32 {
        1
    }
    fn player_ids(&self) -> Vec<i32> {
        vec![0, 1]
    }
    fn player_info(&self, cid: i32) -> Option<PlayerView> {
        match cid {
            0 => Some(PlayerView {
                id: 0,
                name: "PlayerOne".to_owned(),
                pos: self.player_pos,
                vel: [3.0, 4.0],
                frozen: self.player_frozen,
                alive: true,
                jumps: 2,
                jumps_used: 0,
                weapon: 4,
                weapons: [true, true, false, false, true, false],
                hook_state: "idle".to_owned(),
                hooked_player: -1,
                race_time: 12.345,
                ..PlayerView::default()
            }),
            1 => Some(PlayerView {
                id: 1,
                name: "DummyTee".to_owned(),
                pos: [700.0, 320.0],
                friend: true,
                frozen: true,
                alive: true,
                hook_state: "grabbed".to_owned(),
                hooked_player: 0,
                ..PlayerView::default()
            }),
            _ => None,
        }
    }
    fn player_by_name(&self, name: &str) -> Option<i32> {
        if name == "PlayerOne" {
            Some(0)
        } else if name == "DummyTee" {
            Some(1)
        } else {
            None
        }
    }
    fn switch_state(&self, num: i32) -> bool {
        num == 7
    }
    fn spec_view(&self) -> SpecView {
        SpecView {
            target_id: 1,
            target_name: "DummyTee".to_owned(),
            ..SpecView::default()
        }
    }
    fn cam_view(&self) -> CamView {
        CamView {
            pos: self.player_pos,
            zoom: 1.0,
            screen_w: 1920.0,
            screen_h: 1080.0,
            ..CamView::default()
        }
    }
    fn server_view(&self) -> ServerView {
        ServerView {
            map: "Kobra 2".to_owned(),
            tick: self.tick,
            tick_speed: 50,
            server_mode: "mod".to_owned(),
            ..ServerView::default()
        }
    }
    fn mode_view(&self) -> ModeView {
        ModeView {
            ddnet: true,
            ddrace: true,
            ..ModeView::default()
        }
    }
    fn tuning_view(&self, zone: Option<u8>) -> Option<TuningView> {
        Some(TuningView {
            zone: zone.unwrap_or(0) as i32,
            gravity: 0.5,
            ..TuningView::default()
        })
    }
    fn vote_view(&self) -> VoteView {
        VoteView::default()
    }
    fn map_dims(&self) -> (i32, i32) {
        (50, 50)
    }
    fn map_tile(&self, x: i32, y: i32) -> MapTileInfo {
        let solid = x == 10 && y >= 0 && y < 50;
        MapTileInfo {
            tile: i32::from(solid),
            is_solid: solid,
            ..MapTileInfo::default()
        }
    }
    fn net_view(&self) -> NetView {
        NetView {
            state: "online".to_owned(),
            ping: 24,
            fps: 144.0,
            ..NetView::default()
        }
    }
    fn client_view(&self) -> ClientView {
        ClientView {
            lang: "en".to_owned(),
            window_active: true,
            ..ClientView::default()
        }
    }
    fn get_cvar(&self, name: &str) -> Option<Value> {
        self.cvars.get(name).copied()
    }
    fn set_cvar(&mut self, name: &str, val: Value) -> Result<(), super::value::ReshError> {
        self.cvars.insert(name.to_owned(), val);
        Ok(())
    }
    fn exec_console_captured(&mut self, line: &str) -> (bool, Vec<String>) {
        self.executed.push(line.to_owned());
        if line == "cmdlist" {
            return (
                true,
                vec![
                    "re_resh".to_owned(),
                    "cl_predict".to_owned(),
                    "re_gores_mode".to_owned(),
                    "re_resh".to_owned(),
                ],
            );
        }
        if line == "bind e" {
            return (true, vec!["bind e \"+hook\"".to_owned()]);
        }
        if line == "dummy_connect" {
            return (true, Vec::new());
        }
        if let Some(rest) = line.strip_prefix("echo ") {
            return (true, vec![rest.trim_matches('"').to_owned()]);
        }
        if line == "fail_cmd" {
            return (false, vec!["No such command: fail_cmd.".to_owned()]);
        }
        (true, Vec::new())
    }
    fn print_console(&mut self, line: &str) {
        self.prints.push(line.to_owned());
    }
    fn register_define_command(&mut self, name: &str, is_stroke: bool) {
        self.registered_defines.push((name.to_owned(), is_stroke));
    }
    fn write_sandbox_file(
        &mut self,
        rel_path: &str,
        content: &str,
        append: bool,
    ) -> Result<(), super::value::ReshError> {
        if append {
            self.sandbox_files
                .entry(rel_path.to_owned())
                .or_default()
                .push_str(content);
        } else {
            self.sandbox_files
                .insert(rel_path.to_owned(), content.to_owned());
        }
        Ok(())
    }
    fn read_script_file(&self, rel_path: &str) -> Option<Vec<u8>> {
        self.scripts.get(rel_path).cloned()
    }
    fn read_cache_file(&self, name: &str) -> Option<Vec<u8>> {
        self.cache.get(name).cloned()
    }
    fn write_cache_file(&mut self, name: &str, bytes: &[u8]) {
        self.cache.insert(name.to_owned(), bytes.to_vec());
    }
    fn current_tick(&self) -> i64 {
        self.tick
    }
    fn current_time_ms(&self) -> u64 {
        self.time_ms
    }
    fn allow_run(&self) -> bool {
        self.allow_run
    }
    fn cache_enabled(&self) -> bool {
        self.cache_enabled
    }
    fn frame_budget(&self) -> usize {
        self.frame_budget
    }
    fn is_untrusted_context(&self) -> bool {
        self.untrusted
    }
}

#[test]
fn vanilla_commands_pass_through_untouched() {
    let mut rt = ReShellRuntime::new();
    let mut host = MockHost::default();
    assert!(!rt.execute_console_line(&mut host, true, "cl_predict 1"));
    assert!(!rt.execute_console_line(&mut host, true, "bind x \"+fire; +jump\""));
    assert!(!rt.execute_console_line(&mut host, true, "mc;echo 1;echo 2"));
}

#[test]
fn arithmetic_bitwise_and_algebra() {
    let mut rt = ReShellRuntime::new();
    let mut host = MockHost::default();
    host.scripts.insert(
        "alg.resh".to_owned(),
        br#"
            var a = 2 ** 10;
            var div_f = 7 / 2;
            var div_i = 7 // 2;
            var div_neg = -7 // 2;
            var mask = (0b1010_0101 & 0x0F) | (1 << 6);
            mask ^= 0b11;
            var pop = popcount(0xFF);
            var bset = bit_set(0, 4);
            var ushr = (-1) >>> 60;
            var q = solve_quadratic(1, -5, 6);
            var lin = solve_2x2(2, 1, 5, 1, -1, 1);
            var inter = line_intersect(vec2(0, 0), vec2(4, 4), vec2(0, 4), vec2(4, 0));
            var v = rotate(vec2(1, 0), PI / 2);
            var g = gcd(48, 18);
            var l = lcm(12, 18);
            var hit = ray_tile_hit(vec2(0, 16), vec2(1, 0), 500);
            [a, div_f, div_i, div_neg, mask, pop, bset, ushr, q, lin, approx_eq(v, vec2(0, 1)), g, l, hit != null];
        "#
        .to_vec(),
    );
    let val = rt.run_script(&mut host, "alg.resh", &[]).unwrap();
    assert_eq!(
        rt.heap.format_repr(val),
        "[1024, 3.5, 3, -4, 70, 8, 16, 15, [2.0, 3.0], [2.0, 1.0], true, 6, 36, true]"
    );
}

#[test]
fn data_types_numbers_strings_lists_maps() {
    let mut rt = ReShellRuntime::new();
    let mut host = MockHost::default();
    host.scripts.insert(
        "types.resh".to_owned(),
        r#"
            var strict_eq = ("1" == 1);
            var num_eq = (1 == 1.0);
            var p1 = parse_int("0xFF");
            var p2 = parse_int("bad");
            var s = "  Привет, ReNet!  ".trim();
            var last_ch = s[-1];
            var slice_s = s[0..6];
            var has_sub = ("ReNet" in s);
            var fmt_s = "${12.345:.2f}:${0b101:05b}";
            var rx = ("kick player 42" =~ "^kick\\s+\\w+\\s+\\d+$");

            var xs = range(1, 6);
            var mapped = xs.map((x) => x * x).filter((x) => x > 5);
            var sum = mapped.reduce(0, (acc, x) => acc + x);
            var clone_xs = xs.clone();
            clone_xs.push(99);

            var m = #{ a: 1, b: "ok" };
            var has_b = m.has("b") && ("a" in m);
            [strict_eq, num_eq, p1, p2, last_ch, slice_s, has_sub, fmt_s, rx, xs.len(), sum, clone_xs[-1], has_b];
        "#
        .as_bytes()
        .to_vec(),
    );
    let val = rt.run_script(&mut host, "types.resh", &[]).unwrap();
    assert_eq!(
        rt.heap.format_repr(val),
        "[false, true, 255, null, \"!\", \"Привет\", true, \"12.35:00101\", true, 5, 50, 99, true]"
    );
}

#[test]
fn closures_define_stroke_and_try_catch() {
    let mut rt = ReShellRuntime::new();
    let mut host = MockHost::default();
    host.scripts.insert(
        "defs.resh".to_owned(),
        br#"
            define make_counter(start) {
                var n = start;
                return () => { n += 1; return n; };
            }
            var c = make_counter(10);
            public r1 = c();
            public r2 = c();

            define +smart_zoom() {
                if ($stroke) {
                    public saved_zoom = $cl_default_zoom;
                    $cl_default_zoom = 4;
                } else {
                    $cl_default_zoom = $saved_zoom;
                }
            }

            public err_msg = "";
            try {
                var boom = 10 / 0;
            } catch (e) {
                err_msg = e;
            }
        "#
        .to_vec(),
    );
    rt.run_script(&mut host, "defs.resh", &[]).unwrap();
    assert_eq!(rt.public_vars.get("r1"), Some(&Value::Int(11)));
    assert_eq!(rt.public_vars.get("r2"), Some(&Value::Int(12)));
    assert!(matches!(rt.public_vars.get("err_msg"), Some(Value::Obj(_))));

    assert!(rt.execute_console_line(&mut host, true, "+smart_zoom"));
    assert_eq!(host.cvars.get("cl_default_zoom"), Some(&Value::Int(4)));
    assert!(rt.execute_console_line(&mut host, false, "+smart_zoom"));
    assert_eq!(host.cvars.get("cl_default_zoom"), Some(&Value::Int(1)));
}

#[test]
fn inline_shell_pipes_chains_redirects_and_raw_strings() {
    let mut rt = ReShellRuntime::new();
    let mut host = MockHost::default();

    assert!(rt.execute_console_line(&mut host, true, "say 'raw $self.pos $(echo 1)'"));
    assert_eq!(
        host.executed.last().map(String::as_str),
        Some("say 'raw $self.pos $(echo 1)'")
    );

    assert!(rt.execute_console_line(&mut host, true, "say \"pos=${round($self.pos.x / 32)}\""));
    assert_eq!(host.executed.last().map(String::as_str), Some("say \"pos=20\""));

    assert!(rt.execute_console_line(&mut host, true, "cmdlist | grep \"re_\" | sort | uniq > out.txt"));
    assert_eq!(
        host.sandbox_files.get("out.txt").map(String::as_str),
        Some("re_gores_mode\nre_resh\n")
    );

    assert!(rt.execute_console_line(&mut host, true, "fail_cmd || echo fallback"));
    assert_eq!(host.prints.last().map(String::as_str), Some("fallback"));

    // Capturing command output that itself contains double quotes inside `"..."` escapes inner quotes cleanly.
    host.executed.clear();
    assert!(rt.execute_console_line(&mut host, true, "echo \"Bind: $(bind e)\""));
    assert_eq!(
        host.executed.last().map(String::as_str),
        Some("echo \"Bind: bind e \\\"+hook\\\"\"")
    );
}

#[test]
fn state_bridge_and_rshb_cache() {
    let mut rt = ReShellRuntime::new();
    let mut host = MockHost::default();
    let src = br#"
        var d = $players.by_name("DummyTee");
        var res = [$self.pos_tile.x, $self.has_double_jump, $self.switch_state(7), d.friend, $mode.ddnet, $tuning.at(0).gravity, $map.is_solid(10, 5)];
        res;
    "#;
    host.scripts.insert("state.resh".to_owned(), src.to_vec());
    let val = rt.run_script(&mut host, "state.resh", &[]).unwrap();
    assert_eq!(
        rt.heap.format_repr(val),
        "[20.0, true, true, true, true, 0.5, true]"
    );
    // Disk cache must now hold one `.rshb` module and load directly when executed as binary bytecode
    assert_eq!(host.cache.len(), 1);
    let rshb_bytes = host.cache.values().next().unwrap().clone();
    host.scripts.insert("compiled.rshb".to_owned(), rshb_bytes);
    let val2 = rt.run_script(&mut host, "compiled.rshb", &[]).unwrap();
    assert_eq!(
        rt.heap.format_repr(val2),
        "[20.0, true, true, true, true, 0.5, true]"
    );
}

#[test]
fn gc_collects_cyclic_lists_and_closures() {
    let mut rt = ReShellRuntime::new();
    let mut host = MockHost::default();
    host.scripts.insert(
        "cycles.resh".to_owned(),
        br#"
            for (var i = 0; i < 40; i++) {
                var a = [1, 2];
                a.push(a);
                var m = #{ self_ref: a };
            }
        "#
        .to_vec(),
    );
    rt.run_script(&mut host, "cycles.resh", &[]).unwrap();
    let freed = rt.collect_garbage();
    assert!(freed >= 40);
}

#[test]
fn coroutines_events_and_watchdog() {
    let mut rt = ReShellRuntime::new();
    let mut host = MockHost::default();
    host.scripts.insert(
        "async.resh".to_owned(),
        br#"
            public hits = 0;
            on("freeze", () => { hits += 1; });
            after(50, () => { hits += 10; });
            wait_ticks(2);
            hits += 100;
        "#
        .to_vec(),
    );
    rt.run_script(&mut host, "async.resh", &[]).unwrap();
    assert_eq!(rt.public_vars.get("hits"), Some(&Value::Int(0)));

    rt.emit_event("freeze", HashMap::new());
    host.tick = 102;
    host.time_ms = 1050;
    rt.step_frame(&mut host);
    assert_eq!(rt.public_vars.get("hits"), Some(&Value::Int(111)));

    // Watchdog stops infinite loop without hanging
    host.frame_budget = 200;
    host.scripts
        .insert("inf.resh".to_owned(), b"while (true) { }".to_vec());
    let err = rt.run_script(&mut host, "inf.resh", &[]).unwrap_err();
    assert!(err.message.contains("watchdog"));
}

#[test]
fn zero_arg_shell_command_and_multi_yield_while_loop() {
    let mut rt = ReShellRuntime::new();
    let mut host = MockHost::default();
    host.scripts.insert(
        "multi_wait.resh".to_owned(),
        br#"
            dummy_connect;
            var tries = 0;
            while ($self.frozen == false && tries < 3) {
                wait_ms(20);
                tries += 1;
            }
            wait_ticks(2);
            say /team 86;
            cl_dummy 0;
            echo "done";
        "#
        .to_vec(),
    );
    rt.run_script(&mut host, "multi_wait.resh", &[]).unwrap();
    assert!(host.executed.contains(&"dummy_connect".to_owned()));
    assert!(!host.executed.contains(&"say /team 86".to_owned()));

    // Step through the 3 `wait_ms(20)` iterations, then freeze self and step `wait_ticks(2)`.
    host.time_ms += 20;
    rt.step_frame(&mut host);
    host.time_ms += 20;
    rt.step_frame(&mut host);
    host.player_frozen = true;
    host.time_ms += 20;
    rt.step_frame(&mut host);

    host.tick += 2;
    rt.step_frame(&mut host);
    assert!(host.executed.contains(&"say /team 86".to_owned()));
    assert!(host.executed.contains(&"cl_dummy 0".to_owned()));
    assert_eq!(host.prints.last().map(String::as_str), Some("done"));
}

#[test]
fn run_respects_permission_and_untrusted_context() {
    let mut rt = ReShellRuntime::new();
    let mut host = MockHost::default();
    host.scripts
        .insert("proc.resh".to_owned(), br#"run("echo", ["hi"]);"#.to_vec());
    assert!(rt.run_script(&mut host, "proc.resh", &[]).is_err());

    host.allow_run = true;
    host.untrusted = true;
    assert!(rt.run_script(&mut host, "proc.resh", &[]).is_err());
}

#[test]
fn eval_interp_text_evaluates_dynamic_labels_and_uses_cache() {
    let mut rt = ReShellRuntime::new();
    let mut host = MockHost::default();
    host.dummy_connected = false;

    assert_eq!(rt.eval_interp_text(&mut host, "Static Label").unwrap(), "Static Label");

    let template = "${($dummy.connected || $dp_running) ? \":stop: Stop dp\" : \":play: Start dp\"}";
    assert_eq!(rt.eval_interp_text(&mut host, template).unwrap(), ":play: Start dp");

    rt.eval_inline_line(&mut host, "public dp_running = true;").unwrap();
    assert_eq!(rt.eval_interp_text(&mut host, template).unwrap(), ":stop: Stop dp");

    rt.eval_inline_line(&mut host, "dp_running = false;").unwrap();
    host.dummy_connected = true;
    assert_eq!(rt.eval_interp_text(&mut host, template).unwrap(), ":stop: Stop dp");

    host.dummy_connected = false;
    assert_eq!(rt.eval_interp_text(&mut host, template).unwrap(), ":play: Start dp");
}
