//! Live keyboard layout code detection and active-keymap reverse mapping via SDL2.

use crate::ffi::SDL_GetKeyFromScancode;

const KMOD_SHIFT_MASK: u16 = 0x0001 | 0x0002;
const POLL_INTERVAL_FRAMES: u8 = 15;

const QWERTY_SCANCODES: &[(i32, char, char)] = &[
    (4, 'a', 'A'),
    (5, 'b', 'B'),
    (6, 'c', 'C'),
    (7, 'd', 'D'),
    (8, 'e', 'E'),
    (9, 'f', 'F'),
    (10, 'g', 'G'),
    (11, 'h', 'H'),
    (12, 'i', 'I'),
    (13, 'j', 'J'),
    (14, 'k', 'K'),
    (15, 'l', 'L'),
    (16, 'm', 'M'),
    (17, 'n', 'N'),
    (18, 'o', 'O'),
    (19, 'p', 'P'),
    (20, 'q', 'Q'),
    (21, 'r', 'R'),
    (22, 's', 'S'),
    (23, 't', 'T'),
    (24, 'u', 'U'),
    (25, 'v', 'V'),
    (26, 'w', 'W'),
    (27, 'x', 'X'),
    (28, 'y', 'Y'),
    (29, 'z', 'Z'),
    (30, '1', '!'),
    (31, '2', '@'),
    (32, '3', '#'),
    (33, '4', '$'),
    (34, '5', '%'),
    (35, '6', '^'),
    (36, '7', '&'),
    (37, '8', '*'),
    (38, '9', '('),
    (39, '0', ')'),
    (45, '-', '_'),
    (46, '=', '+'),
    (47, '[', '{'),
    (48, ']', '}'),
    (49, '\\', '|'),
    (51, ';', ':'),
    (52, '\'', '"'),
    (53, '`', '~'),
    (54, ',', '<'),
    (55, '.', '>'),
    (56, '/', '?'),
];

/// Tracks the current OS/SDL keyboard layout code and reverse char mapping.
#[derive(Default)]
pub struct LayoutTracker {
    code: String,
    reverse_map: Vec<(char, char)>,
    last_keydown: Option<(i32, u16)>,
    last_sdl_pairs: Vec<(i32, char)>,
    poll_tick: u8,
    #[cfg(target_os = "linux")]
    hyprland: HyprlandLayoutProbe,
    #[cfg(target_os = "linux")]
    x11: LinuxXkbProbe,
}

impl LayoutTracker {
    pub fn code(&self) -> &str {
        if self.code.is_empty() {
            "EN"
        } else {
            &self.code
        }
    }

    pub fn reverse_map(&self) -> &[(char, char)] {
        &self.reverse_map
    }

    pub fn on_keydown(&mut self, scancode: i32, keymod: u16, repeat: bool) {
        if !repeat {
            self.last_keydown = Some((scancode, keymod));
        }
    }

    pub fn on_text_input(&mut self, text: &str) {
        let mut chars = text.chars();
        let Some(ch) = chars.next() else {
            self.last_keydown = None;
            return;
        };
        if chars.next().is_some() || ch.is_control() {
            self.last_keydown = None;
            return;
        }
        if let Some((sc, mods)) = self.last_keydown.take()
            && let Some((base, shifted)) = qwerty_for_scancode(sc)
        {
            let qwerty = if mods & KMOD_SHIFT_MASK != 0 {
                shifted
            } else {
                base
            };
            if ch != qwerty {
                self.push_pair(ch, base);
            }
            if let Some(inferred) = infer_code_from_pair(sc, ch) {
                self.code = inferred.to_owned();
            }
        }
    }

    pub fn poll_periodic(&mut self) {
        #[cfg(target_os = "linux")]
        if let Some(code) = self.hyprland.poll_event() {
            self.code = code;
        }
        self.poll_tick = self.poll_tick.wrapping_add(1);
        if self.poll_tick >= POLL_INTERVAL_FRAMES {
            self.poll_tick = 0;
            self.refresh();
        }
    }

    pub fn refresh(&mut self) {
        self.poll_tick = 0;
        let sdl_pairs = read_sdl_keymap();
        for &(sc, ch) in &sdl_pairs {
            if let Some((base, _)) = qwerty_for_scancode(sc)
                && ch != base
            {
                self.push_pair(ch, base);
            }
        }
        let sdl_changed = sdl_pairs != self.last_sdl_pairs;
        self.last_sdl_pairs = sdl_pairs;
        let sdl_code = classify_sdl_keymap(&self.last_sdl_pairs);
        if cfg!(target_os = "windows") {
            if let Some(os_code) = self.query_os_layout(true) {
                self.code = os_code;
                return;
            }
        } else if let Some(code) = sdl_code
            && code != "EN"
        {
            self.code = code.to_owned();
            return;
        }
        if let Some(os_code) = self.query_os_layout(self.code.is_empty()) {
            self.code = os_code;
        } else if sdl_changed && let Some(code) = sdl_code {
            self.code = code.to_owned();
        }
    }

    fn push_pair(&mut self, from: char, to: char) {
        upsert_pair(&mut self.reverse_map, from, to);
        let mut lower = from.to_lowercase();
        if let (Some(lc), None) = (lower.next(), lower.next()) {
            upsert_pair(&mut self.reverse_map, lc, to);
        }
    }

    fn query_os_layout(&mut self, force: bool) -> Option<String> {
        #[cfg(target_os = "windows")]
        {
            let _ = force;
            return query_windows_layout_code();
        }
        #[cfg(target_os = "linux")]
        {
            if let Some(code) = self.hyprland.query_or_poll(force) {
                return Some(code);
            }
            if self.hyprland.is_active() {
                return None;
            }
            return self.x11.query_layout_code(force);
        }
        #[cfg(not(any(target_os = "windows", target_os = "linux")))]
        {
            let _ = force;
            None
        }
    }
}

fn upsert_pair(map: &mut Vec<(char, char)>, from: char, to: char) {
    if let Some(entry) = map.iter_mut().find(|(k, _)| *k == from) {
        entry.1 = to;
    } else if map.len() < 512 {
        map.push((from, to));
    }
}

fn qwerty_for_scancode(scancode: i32) -> Option<(char, char)> {
    QWERTY_SCANCODES
        .iter()
        .find(|&&(sc, _, _)| sc == scancode)
        .map(|&(_, base, shifted)| (base, shifted))
}

fn read_sdl_keymap() -> Vec<(i32, char)> {
    let mut pairs = Vec::with_capacity(QWERTY_SCANCODES.len());
    for &(sc, _, _) in QWERTY_SCANCODES {
        // SAFETY: plain SDL query for active keymap entry.
        let kc = unsafe { SDL_GetKeyFromScancode(sc) };
        if kc > 0
            && (kc & (1 << 30)) == 0
            && let Some(ch) = char::from_u32(kc as u32)
            && !ch.is_control()
        {
            pairs.push((sc, ch));
        }
    }
    pairs
}

fn classify_sdl_keymap(pairs: &[(i32, char)]) -> Option<&'static str> {
    let find_sc = |target: i32| pairs.iter().find(|&&(sc, _)| sc == target).map(|&(_, c)| c);
    let q = find_sc(20);
    let w = find_sc(26);
    let y = find_sc(28);
    let z = find_sc(29);
    let s = find_sc(22);
    let o = find_sc(18);
    let semi = find_sc(51);

    if q == Some('й') {
        if s == Some('і') {
            return Some(if o == Some('щ') && find_sc(47) == Some('ў') {
                "BE"
            } else {
                "UK"
            });
        }
        return Some("RU");
    }
    if q == Some('a') && w == Some('z') {
        return Some("FR");
    }
    if y == Some('z') && z == Some('y') {
        return Some(match semi {
            Some('ő') | Some('é') => "HU",
            Some('ů') => "CS",
            _ => "DE",
        });
    }
    if q == Some('ς') || w == Some('ς') {
        return Some("EL");
    }
    if q == Some('/') && w == Some('\'') && find_sc(8) == Some('ק') {
        return Some("HE");
    }
    if q == Some('ض') || w == Some('ص') {
        return Some("AR");
    }
    if q == Some('q') && w == Some('w') && y == Some('y') {
        return Some(match semi {
            Some('ñ') => "ES",
            Some('ç') => "PT",
            Some('ş') => "TR",
            _ => "EN",
        });
    }
    None
}

fn infer_code_from_pair(scancode: i32, ch: char) -> Option<&'static str> {
    let low = ch.to_lowercase().next()?;
    if matches!(low, 'і' | 'ї' | 'є' | 'ґ') {
        return Some("UK");
    }
    if low == 'ў' {
        return Some("BE");
    }
    if matches!(low, 'қ' | 'ә' | 'ң' | 'ғ' | 'ү' | 'ұ' | 'һ' | 'ө') {
        return Some("KK");
    }
    if matches!(low, 'а'..='я' | 'ё') {
        return Some("RU");
    }
    if matches!(low, 'α'..='ω') {
        return Some("EL");
    }
    if matches!(low, '\u{05D0}'..='\u{05EA}') {
        return Some("HE");
    }
    if matches!(low, '\u{0621}'..='\u{064A}') {
        return Some("AR");
    }
    if scancode == 20 && low == 'a' {
        return Some("FR");
    }
    if (scancode == 28 && low == 'z') || low == 'ß' {
        return Some("DE");
    }
    if low.is_ascii_alphabetic()
        && qwerty_for_scancode(scancode).is_some_and(|(b, _)| b == low)
    {
        return Some("EN");
    }
    None
}

#[cfg(target_os = "windows")]
fn query_windows_layout_code() -> Option<String> {
    #[link(name = "user32")]
    unsafe extern "system" {
        fn GetKeyboardLayout(id_thread: u32) -> *mut std::ffi::c_void;
    }
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn GetLocaleInfoW(locale: u32, lc_type: u32, data: *mut u16, len: i32) -> i32;
    }
    const LOCALE_SISO639LANGNAME: u32 = 0x0059;
    // SAFETY: plain Win32 thread locale query.
    let hkl = unsafe { GetKeyboardLayout(0) } as usize;
    let lang_id = (hkl & 0xFFFF) as u32;
    if lang_id == 0 {
        return None;
    }
    let mut buf = [0u16; 16];
    // SAFETY: valid buffer length passed to Win32 API.
    let written = unsafe { GetLocaleInfoW(lang_id, LOCALE_SISO639LANGNAME, buf.as_mut_ptr(), 16) };
    if written <= 1 {
        return None;
    }
    let s = String::from_utf16_lossy(&buf[..(written as usize - 1)]);
    let code = s.trim().to_ascii_uppercase();
    (!code.is_empty()).then_some(code)
}

#[cfg(target_os = "linux")]
#[derive(Default)]
struct HyprlandLayoutProbe {
    initialized: bool,
    sock_dir: Option<std::path::PathBuf>,
    main_keyboard: Option<String>,
    events_stream: Option<std::os::unix::net::UnixStream>,
    events_buf: String,
    cached_code: Option<String>,
}

#[cfg(target_os = "linux")]
impl HyprlandLayoutProbe {
    fn ensure_init(&mut self) {
        if self.initialized {
            return;
        }
        self.initialized = true;
        let Some(sig) = std::env::var_os("HYPRLAND_INSTANCE_SIGNATURE") else {
            return;
        };
        let Some(runtime) = std::env::var_os("XDG_RUNTIME_DIR") else {
            return;
        };
        let dir = std::path::PathBuf::from(runtime).join("hypr").join(sig);
        if !dir.exists() {
            return;
        }
        self.sock_dir = Some(dir);
        self.query_devices();
        self.connect_events();
    }

    fn is_active(&self) -> bool {
        self.sock_dir.is_some()
    }

    fn connect_events(&mut self) {
        let Some(dir) = &self.sock_dir else {
            return;
        };
        let path = dir.join(".socket2.sock");
        if let Ok(stream) = std::os::unix::net::UnixStream::connect(path)
            && stream.set_nonblocking(true).is_ok()
        {
            self.events_stream = Some(stream);
        }
    }

    fn query_devices(&mut self) -> Option<String> {
        use std::io::{Read, Write};
        let dir = self.sock_dir.as_ref()?;
        let mut stream = std::os::unix::net::UnixStream::connect(dir.join(".socket.sock")).ok()?;
        let _ = stream.set_read_timeout(Some(std::time::Duration::from_millis(50)));
        stream.write_all(b"j/devices").ok()?;
        let mut json = String::new();
        let _ = stream.read_to_string(&mut json);
        let (kb, code) = parse_hyprland_devices_json(&json)?;
        if let Some(name) = kb {
            self.main_keyboard = Some(name);
        }
        self.cached_code = Some(code.clone());
        Some(code)
    }

    fn poll_event(&mut self) -> Option<String> {
        use std::io::Read;
        self.ensure_init();
        let stream = self.events_stream.as_mut()?;
        let mut buf = [0u8; 1024];
        loop {
            match stream.read(&mut buf) {
                Ok(0) => {
                    self.events_stream = None;
                    break;
                }
                Ok(n) => {
                    self.events_buf.push_str(&String::from_utf8_lossy(&buf[..n]));
                }
                Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => break,
                Err(_) => {
                    self.events_stream = None;
                    break;
                }
            }
        }
        let mut latest = None;
        while let Some(pos) = self.events_buf.find('\n') {
            let line = self.events_buf[..pos].trim_end_matches('\r').to_owned();
            self.events_buf.drain(..=pos);
            if let Some((kb, code)) = parse_hyprland_activelayout(&line) {
                let matches_main = self
                    .main_keyboard
                    .as_deref()
                    .is_none_or(|m| m == kb);
                if matches_main {
                    latest = Some(code);
                }
            }
        }
        if let Some(code) = &latest {
            self.cached_code = Some(code.clone());
        }
        latest
    }

    fn query_or_poll(&mut self, force: bool) -> Option<String> {
        self.ensure_init();
        if let Some(code) = self.poll_event() {
            return Some(code);
        }
        if force || self.cached_code.is_none() {
            return self.query_devices();
        }
        if self.events_stream.is_none() && self.sock_dir.is_some() {
            self.connect_events();
            return self.query_devices();
        }
        None
    }
}

#[cfg(target_os = "linux")]
fn parse_hyprland_activelayout(line: &str) -> Option<(&str, String)> {
    let rest = line.strip_prefix("activelayout>>")?;
    let (kb, keymap) = rest.split_once(',')?;
    let code = map_xkb_group_name(keymap)?;
    Some((kb, code))
}

#[cfg(target_os = "linux")]
fn parse_hyprland_devices_json(json: &str) -> Option<(Option<String>, String)> {
    let kb_pos = json.find("\"keyboards\"")?;
    let after_key = &json[kb_pos..];
    let arr_start = after_key.find('[')?;
    let section = &after_key[arr_start..];
    let mut fallback: Option<(Option<String>, String)> = None;
    let mut depth = 0usize;
    let mut obj_start = None;
    for (idx, b) in section.bytes().enumerate() {
        match b {
            b'{' => {
                if depth == 0 {
                    obj_start = Some(idx);
                }
                depth += 1;
            }
            b'}' if depth > 0 => {
                depth -= 1;
                if depth == 0
                    && let Some(s) = obj_start.take()
                {
                    let obj = &section[s..=idx];
                    let is_main = obj.contains("\"main\": true") || obj.contains("\"main\":true");
                    let name = extract_json_str_field(obj, "name");
                    if let Some(keymap) = extract_json_str_field(obj, "active_keymap")
                        && let Some(code) = map_xkb_group_name(&keymap)
                    {
                        if is_main {
                            return Some((name, code));
                        }
                        if fallback.is_none() {
                            fallback = Some((name, code));
                        }
                    }
                }
            }
            b']' if depth == 0 => break,
            _ => {}
        }
    }
    fallback
}

#[cfg(target_os = "linux")]
fn extract_json_str_field(obj: &str, key: &str) -> Option<String> {
    let pat = format!("\"{key}\"");
    let pos = obj.find(&pat)?;
    let rest = obj[pos + pat.len()..].trim_start();
    let rest = rest.strip_prefix(':')?.trim_start();
    let rest = rest.strip_prefix('"')?;
    let mut out = String::new();
    let mut escaped = false;
    for ch in rest.chars() {
        if escaped {
            out.push(ch);
            escaped = false;
        } else if ch == '\\' {
            escaped = true;
        } else if ch == '"' {
            return Some(out);
        } else {
            out.push(ch);
        }
    }
    None
}

#[cfg(target_os = "linux")]
struct LinuxXkbProbe {
    lib: *mut std::ffi::c_void,
    dpy: *mut std::ffi::c_void,
    checked: bool,
    last_group: u8,
    cached_code: Option<String>,
    x_open_display: Option<unsafe extern "C" fn(*const std::ffi::c_char) -> *mut std::ffi::c_void>,
    x_close_display: Option<unsafe extern "C" fn(*mut std::ffi::c_void) -> i32>,
    x_free: Option<unsafe extern "C" fn(*mut std::ffi::c_void) -> i32>,
    x_get_atom_name:
        Option<unsafe extern "C" fn(*mut std::ffi::c_void, usize) -> *mut std::ffi::c_char>,
    xkb_alloc_keyboard: Option<unsafe extern "C" fn() -> *mut XkbDescRec>,
    xkb_get_state: Option<unsafe extern "C" fn(*mut std::ffi::c_void, u32, *mut XkbStateRec) -> i32>,
    xkb_get_names: Option<unsafe extern "C" fn(*mut std::ffi::c_void, u32, *mut XkbDescRec) -> i32>,
    xkb_free_keyboard: Option<unsafe extern "C" fn(*mut XkbDescRec, u32, i32)>,
    dlclose: Option<unsafe extern "C" fn(*mut std::ffi::c_void) -> i32>,
}

#[cfg(target_os = "linux")]
impl Default for LinuxXkbProbe {
    fn default() -> Self {
        Self {
            lib: std::ptr::null_mut(),
            dpy: std::ptr::null_mut(),
            checked: false,
            last_group: u8::MAX,
            cached_code: None,
            x_open_display: None,
            x_close_display: None,
            x_free: None,
            x_get_atom_name: None,
            xkb_alloc_keyboard: None,
            xkb_get_state: None,
            xkb_get_names: None,
            xkb_free_keyboard: None,
            dlclose: None,
        }
    }
}

#[cfg(target_os = "linux")]
#[repr(C)]
#[derive(Default)]
struct XkbStateRec {
    group: u8,
    locked_group: u8,
    base_group: u16,
    latched_group: u16,
    mods: u8,
    base_mods: u8,
    latched_mods: u8,
    locked_mods: u8,
    compat_state: u8,
    grab_mods: u8,
    compat_grab_mods: u8,
    lookup_mods: u8,
    compat_lookup_mods: u8,
    ptr_buttons: u16,
}

#[cfg(target_os = "linux")]
#[repr(C)]
struct XkbNamesRec {
    keycodes: usize,
    geometry: usize,
    symbols: usize,
    types: usize,
    compat: usize,
    vmods: [usize; 16],
    indicators: [usize; 32],
    groups: [usize; 4],
    keys: *mut std::ffi::c_void,
    key_aliases: *mut std::ffi::c_void,
    radio_groups: *mut usize,
    phys_symbols: usize,
    num_keys: u8,
    num_rg: u8,
    min_key_code: u8,
    max_key_code: u8,
}

#[cfg(target_os = "linux")]
#[repr(C)]
struct XkbDescRec {
    dpy: *mut std::ffi::c_void,
    flags: u16,
    device_spec: u16,
    min_key_code: u8,
    max_key_code: u8,
    ctrls: *mut std::ffi::c_void,
    server: *mut std::ffi::c_void,
    map: *mut std::ffi::c_void,
    indicators: *mut std::ffi::c_void,
    names: *mut XkbNamesRec,
    compat: *mut std::ffi::c_void,
    geom: *mut std::ffi::c_void,
}

#[cfg(target_os = "linux")]
impl Drop for LinuxXkbProbe {
    fn drop(&mut self) {
        // SAFETY: handles were created by XOpenDisplay and dlopen.
        unsafe {
            if !self.dpy.is_null()
                && let Some(close) = self.x_close_display
            {
                close(self.dpy);
            }
            if !self.lib.is_null()
                && let Some(dlclose) = self.dlclose
            {
                dlclose(self.lib);
            }
        }
    }
}

#[cfg(target_os = "linux")]
impl LinuxXkbProbe {
    fn init(&mut self) {
        if self.checked {
            return;
        }
        self.checked = true;
        unsafe extern "C" {
            fn dlopen(filename: *const std::ffi::c_char, flags: i32) -> *mut std::ffi::c_void;
            fn dlsym(
                handle: *mut std::ffi::c_void,
                symbol: *const std::ffi::c_char,
            ) -> *mut std::ffi::c_void;
            fn dlclose(handle: *mut std::ffi::c_void) -> i32;
        }
        // SAFETY: dynamic symbol lookup avoids mandatory X11 linkage on pure Wayland.
        unsafe {
            let lib = dlopen(c"libX11.so.6".as_ptr(), 1);
            if lib.is_null() {
                return;
            }
            self.lib = lib;
            self.dlclose = Some(dlclose);
            let sym = |name: &std::ffi::CStr| -> *mut std::ffi::c_void { dlsym(lib, name.as_ptr()) };
            let (p_open, p_close, p_free, p_atom, p_alloc, p_state, p_names, p_kb_free) = (
                sym(c"XOpenDisplay"),
                sym(c"XCloseDisplay"),
                sym(c"XFree"),
                sym(c"XGetAtomName"),
                sym(c"XkbAllocKeyboard"),
                sym(c"XkbGetState"),
                sym(c"XkbGetNames"),
                sym(c"XkbFreeKeyboard"),
            );
            if p_open.is_null()
                || p_close.is_null()
                || p_free.is_null()
                || p_atom.is_null()
                || p_alloc.is_null()
                || p_state.is_null()
                || p_names.is_null()
                || p_kb_free.is_null()
            {
                return;
            }
            self.x_open_display = Some(std::mem::transmute(p_open));
            self.x_close_display = Some(std::mem::transmute(p_close));
            self.x_free = Some(std::mem::transmute(p_free));
            self.x_get_atom_name = Some(std::mem::transmute(p_atom));
            self.xkb_alloc_keyboard = Some(std::mem::transmute(p_alloc));
            self.xkb_get_state = Some(std::mem::transmute(p_state));
            self.xkb_get_names = Some(std::mem::transmute(p_names));
            self.xkb_free_keyboard = Some(std::mem::transmute(p_kb_free));
            if let Some(open) = self.x_open_display {
                self.dpy = open(std::ptr::null());
            }
        }
    }

    fn query_layout_code(&mut self, force: bool) -> Option<String> {
        self.init();
        if self.dpy.is_null() {
            return None;
        }
        let get_state = self.xkb_get_state?;
        let mut st = XkbStateRec::default();
        // SAFETY: valid X11 display and XkbStateRec buffer.
        if unsafe { get_state(self.dpy, 0x0100, &mut st) } != 0 {
            return None;
        }
        if st.group == self.last_group && !force {
            return None;
        }
        self.last_group = st.group;
        let alloc_kb = self.xkb_alloc_keyboard?;
        let get_names = self.xkb_get_names?;
        let get_atom = self.x_get_atom_name?;
        let x_free = self.x_free?;
        let free_kb = self.xkb_free_keyboard?;
        // SAFETY: XkbAllocKeyboard + XkbGetNames heap-allocates XkbDescRec cleanly; XkbFreeKeyboard frees it.
        unsafe {
            let desc = alloc_kb();
            if desc.is_null() {
                return None;
            }
            (*desc).dpy = self.dpy;
            (*desc).device_spec = 0x0100;
            if get_names(self.dpy, 1 << 12, desc) != 0 {
                free_kb(desc, 0, 1);
                return None;
            }
            let atom = if !(*desc).names.is_null() {
                (*(*desc).names)
                    .groups
                    .get(st.group as usize)
                    .copied()
                    .unwrap_or(0)
            } else {
                0
            };
            let code = if atom != 0 {
                let ptr = get_atom(self.dpy, atom);
                if ptr.is_null() {
                    None
                } else {
                    let s = std::ffi::CStr::from_ptr(ptr).to_string_lossy().into_owned();
                    x_free(ptr.cast());
                    map_xkb_group_name(&s)
                }
            } else {
                None
            };
            free_kb(desc, 0, 1);
            if code.is_some() {
                self.cached_code = code.clone();
            }
            code
        }
    }
}

#[cfg(target_os = "linux")]
fn map_xkb_group_name(name: &str) -> Option<String> {
    let low = name.trim().to_ascii_lowercase();
    if low.contains("english") || low == "us" || low.starts_with("us(") {
        return Some("EN".to_owned());
    }
    if low.contains("russian") || low == "ru" || low.starts_with("ru(") {
        return Some("RU".to_owned());
    }
    if low.contains("ukrain") || low == "ua" {
        return Some("UK".to_owned());
    }
    if low.contains("belarus") || low == "by" {
        return Some("BE".to_owned());
    }
    if low.contains("german") || low == "de" {
        return Some("DE".to_owned());
    }
    if low.contains("french") || low == "fr" {
        return Some("FR".to_owned());
    }
    if low.contains("spanish") || low == "es" {
        return Some("ES".to_owned());
    }
    if low.contains("polish") || low == "pl" {
        return Some("PL".to_owned());
    }
    if low.contains("turk") || low == "tr" {
        return Some("TR".to_owned());
    }
    if low.contains("italian") || low == "it" {
        return Some("IT".to_owned());
    }
    if low.len() >= 2 && low.chars().take(2).all(|c| c.is_ascii_alphabetic()) {
        return Some(low[..2].to_ascii_uppercase());
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn layout_tracker_refresh_and_text_pairing_work_without_crashing() {
        let mut tracker = LayoutTracker::default();
        tracker.refresh();
        assert!(!tracker.code().is_empty());

        tracker.on_keydown(23, 0, false);
        tracker.on_text_input("е");
        assert_eq!(tracker.code(), "RU");
        assert!(tracker.reverse_map().contains(&('е', 't')));

        for _ in 0..20 {
            tracker.poll_periodic();
        }
        #[cfg(target_os = "linux")]
        {
            assert_eq!(
                parse_hyprland_activelayout("activelayout>>at-translated-set-2-keyboard,Russian"),
                Some(("at-translated-set-2-keyboard", "RU".to_owned()))
            );
            let sample = r#"{"mice":[],"keyboards":[{"name":"video-bus","active_keymap":"English (US)","main":false},{"name":"at-kb","active_keymap":"Russian","main":true}]}"#;
            assert_eq!(
                parse_hyprland_devices_json(sample),
                Some((Some("at-kb".to_owned()), "RU".to_owned()))
            );
        }
    }
}
