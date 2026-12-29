# ReShell (`.resh`) — Console Shell & Scripting Language

ReShell extends the ReNet local console (F1), binds, and external scripts with a C-like scripting language, inline shell expansion, math/2D vector algebra, bitwise operations, live game state telemetry, coroutines, and event hooks—while keeping classic `.cfg` files and standard DDNet commands 100% compatible.

---

## 1. Compatibility & Enabling

- **Toggle:** **Settings → Extented → QoL → Enhanced console → Enable ReShell** (`re_resh 1` by default, `0` disables ReShell completely).
- **Classic configs stay `.cfg`:** `settings_ddnet.cfg`, `settings_extented.cfg`, `autoexec.cfg`, and `<map>.cfg` continue to run line-by-line via `exec`.
- **ReShell scripts use `.resh` (or compiled `RSHB` bytecode):** run them with `resh <file> [args...]`.
- **Zero interference on plain commands:** lines without ReShell syntax (`$var`, `${expr}`, `$(cmd)`, `'...'`, `&&`, `||`, `|`, `>`, `>>`, `var`, `const`, `public`, `define`, `if`, `while`, `for`, `match`, `try`, `{ ... }`) bypass the ReShell VM and run through standard DDNet command dispatch.
- `;` preserves unconditional sequential execution (`bind x "+fire; +jump"`). Conditional status chaining uses `&&` and `||`.

---

## 2. Using ReShell in the Local Console (F1) & Binds

With **Enable ReShell** turned on (`re_resh 1`), you can type single-line ReShell commands directly into the local F1 console or put them inside `bind` strings—no `.resh` file required.

### Inline Expressions & State Queries
Wrap any expression in `${...}` or use `$name` directly inside standard console commands:
```c
echo ${2 ** 10 + gcd(24, 36)}
echo "Pos: ${$self.pos_tile.x:.1f}, ${$self.pos_tile.y:.1f} | Speed: ${$self.speed:.2f}"
say "Team: $self.dd_team | Ping: $net.ping ms"
say 'Raw text without interpolation: $self.pos $(echo 1)'
```
> **Note:** Plain lines without ReShell markers (like `cl_predict 1` or `2 + 2` without `${...}`, `$`, `var`, `public`, `if`, etc.) are sent straight to the standard DDNet console. Use `echo ${...}` or `var`/`public` in F1 when evaluating bare expressions.

### Session Variables & Cvar Assignment
```c
public saved_zoom = $cl_default_zoom
$cl_predict = 1 - $cl_predict
$re_gores_mode = ($self.weapon == 0) ? 1 : 0
echo "Saved zoom is $saved_zoom"
```

### Single-Line Control Flow, `define` & Binds
```c
if ($self.frozen && !$self.paused) { say_team "Frozen!"; } else { echo "Alive"; }
for (var i = 0; i < 3; i++) { echo "step $i"; }
define msg_pos(target) => say "/w \"$target\" (${round($self.pos_tile.x)}, ${round($self.pos_tile.y)})";
bind x msg_pos "Friend"
bind k "if (\$self.frozen) { say /kill; } else { echo 'not frozen'; }"
```
> Escape `\$` inside `"..."` in `bind` strings so `$` expressions are evaluated on keypress rather than when creating the bind (or wrap the logic in a `define` and bind the command name).

### Dynamic BindWheel Labels
When ReShell is enabled, **BindWheel** sector **Name** values also support `$var` / `${expr}` interpolation on render while keeping the raw template saved in settings:
```c
// Name:
${($dummy.connected || $dp_running) ? ":stop: Stop dp" : ":play: Start dp"}

// Command:
resh dp.resh
```

### Chains, Pipelines, Capture & File Redirects
```c
cmdlist | grep "re_" | sort | head 10
echo "Count: $(cmdlist | grep re_ | count)"
cmdlist | grep "re_" > re_commands.txt
exec optional.cfg || echo "optional.cfg missing (status=$?)"
```

---

## 3. Data Types & Strict Semantics

ReShell supports the following types:
- `null`
- `bool` (`true`, `false`)
- `int` (64-bit signed integer `i64`, including `0xFF_FF`, `0b1010_0101`, `0o755`, `1_000_000`)
- `float` (64-bit IEEE-754 `f64`)
- `string` (immutable UTF-8 string)
- `vec2` (`vec2(x, y)` with `.x`, `.y`, and 2D vector algebra)
- `list` (reference-counted arena list `[1, 2, "a"]`)
- `map` (reference-counted arena string-keyed map `#{ key: "value", n: 42 }`)
- `define` / lambda (`(x) => x * 2`)

### 3.1 Type Rules & Conversions
- **No implicit JS-style coercion:** `"1" + 2` is a type error (use `"1" + str(2)` or `"1${2}"`). `"1" == 1` is `false`, while numeric `1 == 1.0` is `true`.
- **Truthiness:** `false`, `null`, `0`, `0.0`, `NAN`, `""`, `[]`, and `#{}` are falsy; all other values are truthy.
- **Introspection:** `typeof(x)` (`"null" | "bool" | "int" | "float" | "string" | "vec2" | "list" | "map" | "define"`), `is_null`, `is_bool`, `is_int`, `is_float`, `is_num`, `is_str`, `is_vec2`, `is_list`, `is_map`, `is_fn`.
- **Explicit conversions:** `int(x)`, `float(x)`, `bool(x)`, `str(x)`, `parse_int(s, base = 10)` (`int` or `null`), `parse_float(s)` (`float` or `null`), `hex(n)`, `bin(n)`, `oct(n)`, `fixed(x, digits = 2)`.

### 3.2 Numbers (`int`, `float`)
- Mixing `int` and `float` promotes to `float`.
- `/` always returns `float` (`1 / 2 == 0.5`); `//` performs floor integer division (`7 // 2 == 3`, `-7 // 2 == -4`).
- Division/modulo by zero and signed `i64` arithmetic overflow raise runtime errors (catchable via `try / catch`). For modular arithmetic use `wrapping_add`, `wrapping_sub`, `wrapping_mul`.

### 3.3 Strings (`string`)
- **Quotes:**
  - `'...'` — raw single-quoted string with **no** `$` interpolation.
  - `"..."` — interpolated string supporting `$var`, `$self.pos.x`, `${expr}`, `${expr:fmt}` (`:.2f`, `:08b`, `:#x`), `$(cmd)`, and escapes (`\$`, `\"`, `\\`, `\n`, `\r`, `\t`).
  - `` `...` `` — multiline interpolated string.
- **Operators & indexing:** `a + b`, `s * n`, `sub in s`, Unicode character indexing `s[i]` and slices `s[start..end]` / `s[start..=end]` (supports negative indices like `s[-1]`).
- **Methods:** `len()`, `byte_len()`, `is_empty()`, `contains(sub)`, `starts_with(p)`, `ends_with(p)`, `index_of(sub)`, `slice(start, end)`, `split(sep?)`, `lines()`, `trim()`, `trim_start()`, `trim_end()`, `to_lower()`, `to_upper()`, `replace(from, to)`, `repeat(n)`, `pad_left(w, ch = " ")`, `pad_right(w, ch = " ")`, `chars()`, `bytes()`, `regex_match(pat)`, `regex_find(pat)`, `regex_replace(pat, repl)`.

### 3.4 Lists (`list`) & Maps (`map`)
- **Reference semantics & structural equality:** `var b = a` shares the same underlying `list`/`map`; call `.clone()` for a shallow copy. `==` compares contents structurally.
- **Lists:** `xs + ys`, `xs * n`, `v in xs`, `xs[i]`, `xs[a..b]` (with negative indices), `range(end)` / `range(start, end, step = 1)`.
  - Methods: `len()`, `is_empty()`, `get(i, default = null)`, `push(v)` / `append(v)`, `pop()`, `insert(i, v)`, `remove(i)`, `clear()`, `clone()`, `reverse()`, `sort()`, `sort_by(fn)`, `contains(v)`, `index_of(v)`, `count(v)`, `any(fn)`, `all(fn)`, `find(fn)`, `map(fn)`, `filter(fn)`, `reduce(init, fn)`, `flatten()`, `slice(start, end)`, `join(sep = "")`, `zip(other)`, `enumerate()`.
- **Maps:** `m[k]`, `k in m`, `m.has(k)`, `m.get(k, default = null)`, `m.remove(k)`, `m.clear()`, `m.clone()`, `m.len()`, `m.is_empty()`, `m.keys()`, `m.values()`, `m.entries()`.

---

## 4. Variables, Operators, Bitwise & Algebra

### 4.1 Variables & Functions (`define`)
```c
var count = 0;                 // local variable
const MAX_TRIES = 5;           // constant
public saved_team = 12;        // persistent console session variable

define greet(name, count = 1) {
    for (var i = 0; i < count; i++) {
        say "Hello, $name!";
    }
    return count;
}

define sum(...nums) {
    var total = 0;
    for (n in nums) { total += n; }
    return total;
}

// Single-line form for F1 console
define msg_pos(target) => say "/w \"$target\" (${round($self.pos.x / 32)}, ${round($self.pos.y / 32)})";

// Stroke bind (+cmd): $stroke is true on key press, false on release
define +smart_zoom() {
    if ($stroke) {
        public saved_zoom = $cl_default_zoom;
        $cl_default_zoom = 4;
    } else {
        $cl_default_zoom = $saved_zoom;
    }
}
```
Every top-level `define` registers as a console command supporting both C-style (`greet("Bob", 2)`) and shell-style (`greet Bob 2`) calls. Positional script arguments are `$1`, `$2`, ..., `$#` (count), `$@` (`list`), `$*` (joined string), and `$?` (last command exit code).

### 4.2 Operators & Bitwise Operations
- **Arithmetic:** `+`, `-`, `*`, `/`, `//`, `%`, `**`
- **Comparison & logic:** `==`, `!=`, `<`, `<=`, `>`, `>=`, `=~` (regex), `in`, `&&`, `||`, `!`, `cond ? a : b`, `val ?? fallback`
- **Bitwise (strictly `int` only):** `&`, `|`, `^`, `~`, `<<`, `>>` (arithmetic shift), `>>>` (unsigned right shift), plus compound assignments `&=`, `|=`, `^=`, `<<=`, `>>=`, `>>>=`, `//=`, `**=`.
  - Context disambiguation: inside expressions (`${...}`, `(...)`, assignments, function args), `|` and `>>` are bitwise OR and right shift; at top-level shell command boundaries, `|` is a stream pipe and `>>` is an append file redirect.
  - Bitwise helpers: `bit_get(x, i)`, `bit_set(x, i, val = 1)`, `bit_clear(x, i)`, `bit_toggle(x, i)`, `popcount(x)`, `clz(x)`, `ctz(x)`, `rotl(x, n)`, `rotr(x, n)`.

### 4.3 Math, Vector & 2D Algebra
- **Constants:** `PI`, `TAU`, `E`, `INF`, `NAN`.
- **Scalar & discrete math:** `abs`, `sign`, `floor`, `ceil`, `round`, `trunc`, `fract`, `min`, `max`, `clamp`, `lerp`, `mix`, `inv_lerp`, `step`, `smoothstep`, `sqrt`, `cbrt`, `pow`, `exp`, `log`, `log2`, `log10`, `hypot`, `sin`, `cos`, `tan`, `asin`, `acos`, `atan`, `atan2`, `sinh`, `cosh`, `tanh`, `deg`, `rad`, `rand`, `rand_range`, `divmod`, `mod_euclid`, `wrap`, `gcd`, `lcm`, `approx_eq`, `is_nan`, `is_inf`, `is_finite`.
- **Equations & 2D linear systems:** `solve_linear(a, b)`, `solve_quadratic(a, b, c)`, `solve_2x2(a1, b1, c1, a2, b2, c2)`, `line_intersect(p1, p2, p3, p4)`, `map_range(v, in_min, in_max, out_min, out_max)`.
- **Vector2 (`vec2`) & game geometry:** `-v`, `a + b`, `a - b`, `a * k`, `a / k`, `dot`, `cross`, `perp`, `length`, `length_sq`, `normalize`, `clamp_len`, `distance`, `dist_to_segment`, `angle`, `angle_between`, `from_angle`, `rotate`, `proj`, `reflect`, `predict_gravity(pos, vel, gravity, ticks)`, `ray_tile_hit(from, dir, max_dist)`.

---

## 5. Live Game State Bridge

All state proxies resolve lazily without copying the entire world state:
- `$self`: `.id`, `.name`, `.clan`, `.country`, `.skin`, `.team`, `.dd_team`, `.auth_level`, `.afk`, `.paused`, `.spec`, `.alive`, `.pos`, `.pos_tile`, `.vel`, `.speed`, `.angle`, `.aim_dir`, `.direction`, `.grounded`, `.on_players`, `.in_freeze_tile`, `.tune_zone`, `.jumps`, `.jumps_used`, `.jumps_left`, `.has_double_jump`, `.endless_jump`, `.jetpack`, `.solo`, `.super`, `.invincible`, `.collision_disabled`, `.frozen`, `.deep_frozen`, `.live_frozen`, `.freeze_ticks`, `.freeze_secs`, `.health`, `.armor`, `.ninja_ticks`, `.weapon`, `.weapon_name`, `.ammo`, `.reload_ticks`, `.weapons`, `.has_weapon(id)`, `.has_telegun_gun`, `.has_telegun_grenade`, `.has_telegun_laser`, `.last_unfrozen_weapon`, `.hook_state`, `.hook_pos`, `.hook_dir`, `.hook_ticks_left`, `.hooked_player`, `.endless_hook`, `.hook_hit_disabled`, `.race_active`, `.race_time`, `.best_time`, `.has_flag`, `.switch_state(num)`
- `$dummy`: `.connected`, `.active_control`, `.copying`, `.hammerfly`, plus player fields (`.id`, `.name`, `.pos`, `.vel`, `.frozen`, `.weapon`, `.jumps_left`, `.hook_state`, etc.)
- `$players`: `.count`, `.highest_id`, `.all`, `.friends`, `.foes`, `.teammates`, `.by_id(cid)`, `.by_name(name)`
- `$spec`: `.active`, `.freeview`, `.follow`, `.multiview`, `.target_id`, `.target_name`, `.pos`, `.zoom`, `.deadzone`, `.follow_factor`, `.spectator_count`
- `$cam`: `.pos`, `.zoom`, `.mouse_world`, `.mouse_rel`, `.screen_w`, `.screen_h`
- `$server`: `.ip`, `.name`, `.gametype`, `.map`, `.map_description`, `.map_best_time`, `.num_players`, `.team_red_size`, `.team_blue_size`, `.score_red`, `.score_blue`, `.game_paused`, `.game_over`, `.tick`, `.tick_speed`, `.server_mode`
- `$mode`: `.race`, `.pvp`, `.ddrace`, `.ddnet`, `.fng`, `.vanilla`, `.bw`, `.fddrace`, `.flag_starts_race`, `.time_score`, `.unlimited_ammo`, `.allow_zoom`, `.allow_hook_coll`, `.ddrace_team`, `.min_team_size`, `.max_team_size`, `.num_ddrace_teams`, `.old_laser`, `.no_weak_hook_and_bounce`
- `$tuning`: `.zone`, `.gravity`, `.ground_control_speed`, ..., `.at(zone_id)`
- `$vote`: `.active`, `.description`, `.command`, `.time_left`, `.yes`, `.no`, `.pass`, `.total`, `.my_vote`, `.queued`
- `$map`: `.width`, `.height`, `.tile(x, y)`, `.front_tile(x, y)`, `.is_solid(x, y)`, `.is_freeze(x, y)`, `.is_death(x, y)`, `.is_tele(x, y)`
- `$net`: `.state`, `.ping`, `.fps`, `.fps_avg`, `.fps_min`, `.fps_max`, `.jitter`, `.pred_margin`, `.recording_demo`, `.recording_video`
- `$client`: `.lang`, `.window_active`, `.chat_open`, `.console_open`, `.menu_open`, `.scoreboard_open`, `.time_ms`, `.unix`, `.dt`
- `$<cvar>`: read and write any DDNet `Config` or `ExtentedConfig` variable (`$cl_predict`, `$re_gores_mode`, `$player_name`, etc.).

---

## 6. Shell Pipelines, Redirects & External Processes (`run`)

- **Chains & capture:** `cmd1 && cmd2`, `cmd1 || cmd2`, `$(cmd)` captures console output and sets `$?`.
- **Stream filters (`|`):** `grep [-v] [-i] <pat>`, `replace <from> <to>`, `sed s/from/to/`, `cut -d <delim> -f <n>`, `sort [-r]`, `uniq`, `head [n]`, `tail [n]`, `count` / `wc`.
- **Sandboxed redirects (`>`, `>>`):** writes into `scripts/out/<path>` inside `Storage` (path traversal `..` and absolute paths are rejected).
- **External processes (`run` / `run_async`):**
  ```c
  var res = run("python3", ["scripts/calc.py", $self.pos.x], #{ timeout_ms: 2000 });
  if (res.ok) { echo "${res.stdout}"; }

  run_async("curl", ["-s", "https://example.com"], (r) => {
      if (r.ok) { echo "${r.stdout}"; }
  });
  ```
  - **Security:** disabled by default (`re_resh_allow_run 0`) and **strictly forbidden** inside map configs (`CFGFLAG_GAME`) and rcon.
  - **Android note (root vs non-root):** on unrooted Android (especially Android 10+ with SELinux `untrusted_app` enforcement), `run` / `run_async` **will not work** for user-downloaded scripts/binaries or desktop tools: Android blocks `execve` from writable app/storage folders and does not bundle `python3`/`curl`/`bash` (calling them returns `{ ok: false, code: -1, stderr: "..." }` without crashing). Only `/system/bin/*` utilities or `.so` executables packaged in `nativeLibraryDir` can run without root. On a **rooted Android** device (`su`), `run("su", ["-c", "..."])` works normally and can execute scripts and Termux binaries.

---

## 7. Coroutines, Events, Bytecode Cache & Debugging

- **Coroutines & timers:** `wait_ms(ms)`, `wait_ticks(n)`, `after(ms, fn)`, `every(ms, fn)`, `cancel(id)`.
- **Events (`on` / `off`):** `connect`, `disconnect`, `spawn`, `death`, `freeze`, `unfreeze`, `finish`, `chat`, `vote_start`, `vote_end`, `dummy_swap`, `tick`.
- **Bytecode & caching:** scripts compile to `RSHB` binary bytecode (magic `RSHB`, ABI version, CRC32 checksum, SHA-256 `source_hash`) and cache in memory (LRU) + `Storage` (`cache/reshell/<hash>.rshb` when `re_resh_cache 1`). Passing a pre-compiled `RSHB` file to `resh <file>` skips compilation completely.
- **Safety:** Arena Mark-Sweep GC collects cyclic lists/maps/closures between frames (`64 MiB` sandbox cap), call depth is capped at `64`, and non-yielding infinite loops stop cleanly at `re_resh_frame_budget` (default `50000` ops/frame).
- **Console commands & settings:**
  - `resh <file> [args...]` — execute `.resh` source or `RSHB` bytecode.
  - `resh_ps` — list active fibers, timers, `run_async` tasks, and `on` listeners.
  - `resh_kill <id>` / `resh_kill_all` — stop background tasks.
  - `resh_vars` — inspect `public` variables and `define` commands.
  - `resh_gc` — run garbage collection and print heap stats.
  - `re_resh` (`0/1`, default `1`), `re_resh_allow_run` (`0/1`, default `0`), `re_resh_cache` (`0/1`, default `1`), `re_resh_frame_budget` (`1000..500000`, default `50000`).
