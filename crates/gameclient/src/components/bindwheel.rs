//! Radial segmented bind wheel component (`+re_bindwheel`, `re_bindwheel_execute`).

use renet_client::ClientState;
use renet_client::input::{FLAG_PRESS, InputEvent};
use renet_console::CFGFLAG_CLIENT;
use renet_console::keys::{KEY_ESCAPE, KEY_MOUSE_1, KEY_MOUSE_2};
use renet_game::vmath::{Vec2, length, normalize};
use renet_graphics::QuadItem;

use crate::component::{Component, Ctx, CursorType};
use crate::localization::localize;

/// `BindWheel` component managing the radial command wheel overlay.
#[derive(Default)]
pub struct BindWheel {
    active: bool,
    was_active: bool,
    active_is_toggle: Option<bool>,
    ignore_release_exec: bool,
    selector_mouse: Vec2,
    selected_bind: Option<usize>,
    touch_pressed_outside: bool,
    touch_state: renet_ui::TouchState,
    anim: renet_extented::BindWheelAnimator,
}

impl BindWheel {
    pub fn is_active(&self) -> bool {
        self.active
    }

    fn reset(&mut self) {
        self.active = false;
        self.was_active = false;
        self.active_is_toggle = None;
        self.ignore_release_exec = false;
        self.selected_bind = None;
        self.touch_state = renet_ui::TouchState::default();
        self.touch_pressed_outside = false;
        self.anim.reset();
    }

    fn execute_bind(ctx: &mut Ctx<'_>, index: usize) {
        let Some(cmd) = ctx
            .gs
            .extented
            .bindwheel_binds
            .get(index)
            .map(|b| b.command.clone())
        else {
            return;
        };
        if !cmd.trim().is_empty() {
            ctx.client
                .console
                .execute_line(&cmd, renet_console::CLIENT_ID_UNSPECIFIED, true);
        }
    }

    fn cancel_close(&mut self) {
        self.active = false;
        self.was_active = false;
        self.active_is_toggle = None;
        self.ignore_release_exec = true;
        self.selected_bind = None;
    }

    fn confirm_close(&mut self, ctx: &mut Ctx<'_>) {
        let target = self.selected_bind;
        self.active = false;
        self.was_active = false;
        self.active_is_toggle = None;
        self.ignore_release_exec = true;
        self.selected_bind = None;
        if let Some(idx) = target {
            Self::execute_bind(ctx, idx);
        }
    }

    fn apply_open_command(ctx: &mut Ctx<'_>, on: bool, toggle_mode: bool) {
        if crate::components::scoreboard::is_active(ctx) || ctx.comps.emoticon().is_active() {
            ctx.comps.bind_wheel().cancel_close();
            return;
        }
        let reset_mouse = ctx.gs.extented.bindwheel_reset_mouse != 0;
        let bw = ctx.comps.bind_wheel();
        if toggle_mode {
            if on {
                if bw.active {
                    bw.cancel_close();
                } else {
                    if reset_mouse {
                        bw.selector_mouse = Vec2::default();
                    }
                    bw.active_is_toggle = Some(true);
                    bw.ignore_release_exec = false;
                    bw.active = true;
                }
            }
        } else {
            if on && !bw.active && reset_mouse {
                bw.selector_mouse = Vec2::default();
            }
            if on {
                bw.active_is_toggle = Some(false);
                bw.ignore_release_exec = false;
                bw.active = true;
            } else if bw.active_is_toggle != Some(true) {
                bw.active = false;
            }
        }
    }
}

impl Component for BindWheel {
    crate::component_any!();

    fn on_console_init(&mut self, ctx: &mut Ctx<'_>) {
        ctx.register(
            renet_extented::CMD_BINDWHEEL_HOLD_NAME,
            "",
            CFGFLAG_CLIENT,
            "Open or toggle the bind wheel selector",
            |_c, r| {
                let on = r.get_integer(0) != 0;
                Some(Box::new(move |ctx: &mut Ctx<'_>| {
                    let toggle_mode =
                        ctx.gs.extented.bindwheel_mode == renet_extented::BINDWHEEL_MODE_TOGGLE;
                    BindWheel::apply_open_command(ctx, on, toggle_mode);
                }))
            },
        );

        ctx.register(
            renet_extented::CMD_BINDWHEEL_HOLD_KEY_NAME,
            "",
            CFGFLAG_CLIENT,
            "Hold to open the bind wheel and release to execute hovered bind",
            |_c, r| {
                let on = r.get_integer(0) != 0;
                Some(Box::new(move |ctx: &mut Ctx<'_>| {
                    BindWheel::apply_open_command(ctx, on, false);
                }))
            },
        );

        ctx.register(
            renet_extented::CMD_BINDWHEEL_TOGGLE_KEY_NAME,
            "",
            CFGFLAG_CLIENT,
            "Toggle the bind wheel open or closed",
            |_c, _r| {
                Some(Box::new(move |ctx: &mut Ctx<'_>| {
                    BindWheel::apply_open_command(ctx, true, true);
                }))
            },
        );

        ctx.register(
            renet_extented::CMD_BINDWHEEL_EXEC_NAME,
            "",
            CFGFLAG_CLIENT,
            "Execute the currently hovered bind wheel entry",
            |_c, _r| {
                Some(Box::new(|ctx: &mut Ctx<'_>| {
                    let target = ctx.comps.bind_wheel().selected_bind;
                    if let Some(idx) = target {
                        BindWheel::execute_bind(ctx, idx);
                    }
                }))
            },
        );

        ctx.register(
            renet_extented::CMD_BINDWHEEL_ADD_NAME,
            "s[name] s[command]",
            CFGFLAG_CLIENT,
            "Add an entry to the bind wheel",
            |_c, r| {
                let name = r.get_string(0).to_owned();
                let command = r.get_string(1).to_owned();
                Some(Box::new(move |ctx: &mut Ctx<'_>| {
                    if (name.is_empty() && command.is_empty())
                        || ctx.gs.extented.bindwheel_binds.len()
                            >= renet_extented::MAX_BINDWHEEL_BINDS
                    {
                        return;
                    }
                    ctx.gs
                        .extented
                        .bindwheel_binds
                        .push(renet_extented::BindWheelEntry {
                            name,
                            command,
                            color: None,
                            hide_command: false,
                        });
                    ctx.gs.extented.save(&ctx.client.storage);
                }))
            },
        );

        ctx.register(
            renet_extented::CMD_BINDWHEEL_REMOVE_NAME,
            "s[name] s[command]",
            CFGFLAG_CLIENT,
            "Remove an entry from the bind wheel",
            |_c, r| {
                let name = r.get_string(0).to_owned();
                let command = r.get_string(1).to_owned();
                Some(Box::new(move |ctx: &mut Ctx<'_>| {
                    if let Some(pos) = ctx
                        .gs
                        .extented
                        .bindwheel_binds
                        .iter()
                        .position(|b| b.name == name && b.command == command)
                    {
                        ctx.gs.extented.bindwheel_binds.remove(pos);
                        ctx.gs.extented.save(&ctx.client.storage);
                    }
                }))
            },
        );

        ctx.register(
            renet_extented::CMD_BINDWHEEL_CLEAR_NAME,
            "",
            CFGFLAG_CLIENT,
            "Remove all entries from the bind wheel",
            |_c, _r| {
                Some(Box::new(|ctx: &mut Ctx<'_>| {
                    ctx.gs.extented.bindwheel_binds.clear();
                    ctx.gs.extented.save(&ctx.client.storage);
                }))
            },
        );
    }

    fn on_reset(&mut self, _ctx: &mut Ctx<'_>) {
        self.reset();
    }

    fn on_release(&mut self, _ctx: &mut Ctx<'_>) {
        self.cancel_close();
    }

    fn on_cursor_move(&mut self, ctx: &mut Ctx<'_>, x: f32, y: f32, ty: CursorType) -> bool {
        if !self.active {
            return false;
        }
        let (mut x, mut y) = (x, y);
        let ty = match ty {
            CursorType::None => renet_ui::CursorType::None,
            CursorType::Mouse => renet_ui::CursorType::Mouse,
            CursorType::Joystick => renet_ui::CursorType::Joystick,
        };
        ctx.media.ui.borrow().convert_mouse_move(&mut x, &mut y, ty);
        self.selector_mouse += Vec2::new(x, y);
        true
    }

    fn on_input(&mut self, ctx: &mut Ctx<'_>, event: &InputEvent) -> bool {
        if !self.active || event.flags & FLAG_PRESS == 0 {
            return false;
        }
        if event.key == KEY_ESCAPE || event.key == KEY_MOUSE_2 {
            self.cancel_close();
            return true;
        }
        if event.key == KEY_MOUSE_1 {
            if self.selected_bind.is_some() {
                self.confirm_close(ctx);
            } else {
                self.cancel_close();
            }
            return true;
        }
        false
    }

    fn on_render(&mut self, ctx: &mut Ctx<'_>) {
        let state = ctx.client.state();
        if state != ClientState::Online && state != ClientState::DemoPlayback {
            return;
        }
        let gfx_rc = ctx.media.graphics.clone();
        let screen = ctx.media.ui.borrow_mut().screen(&gfx_rc.borrow());

        let ext = ctx.gs.extented.clone();
        let outer_r = ext.bindwheel_outer_radius.clamp(130, 280) as f32;
        let inner_r = (ext.bindwheel_inner_radius.clamp(35, 140) as f32).min(outer_r - 35.0);
        let mouse_limit = outer_r + 12.0;

        if !self.active {
            if self.touch_pressed_outside {
                self.selected_bind = None;
                self.touch_pressed_outside = false;
            }
            if self.was_active
                && !self.ignore_release_exec
                && self.active_is_toggle != Some(true)
                && let Some(idx) = self.selected_bind
            {
                Self::execute_bind(ctx, idx);
            }
            self.was_active = false;
            self.active_is_toggle = None;
            self.ignore_release_exec = false;
        } else {
            if crate::components::scoreboard::is_active(ctx) || ctx.comps.emoticon().is_active() {
                self.cancel_close();
                return;
            }
            self.was_active = true;

            let was_touch_pressed = self.touch_state.any_pressed;
            if let Some(text) = ctx.media.text.clone() {
                let ui_client = crate::ui_glue::EngineUiClient::from_client(ctx.client);
                let mut ui = ctx.media.ui.borrow_mut();
                let mut gfx = gfx_rc.borrow_mut();
                let mut text = text.borrow_mut();
                let mut ui_input = crate::ui_glue::EngineUiInput(&mut *ctx.client.input);
                ui.ctx(&mut gfx, &mut text, &mut ui_input, &ui_client)
                    .update_touch_state(&mut self.touch_state);
            }
            if self.touch_state.any_pressed {
                let p = self.touch_state.primary_position;
                let s = screen.size();
                let touch_pos = Vec2::new((p.x - 0.5) * s.x, (p.y - 0.5) * s.y);
                let touch_dist = length(touch_pos);
                if touch_dist <= mouse_limit {
                    self.selector_mouse = touch_pos;
                } else if touch_dist > outer_r + 24.0 {
                    self.touch_pressed_outside = true;
                }
            } else if was_touch_pressed {
                self.active = false;
                return;
            }

            if length(self.selector_mouse) > mouse_limit {
                self.selector_mouse = normalize(self.selector_mouse) * mouse_limit;
            }

            self.selected_bind = renet_extented::hovered_sector_index(
                self.selector_mouse.x,
                self.selector_mouse.y,
                inner_r,
                None,
                ext.bindwheel_binds.len(),
            );
        }

        let cursor_delta = self
            .active
            .then_some((self.selector_mouse.x, self.selector_mouse.y));
        let Some(frame) = self.anim.step(
            self.active,
            ctx.client.render_frame_time(),
            &ext,
            ext.bindwheel_binds.len(),
            self.selected_bind,
            cursor_delta,
        ) else {
            return;
        };

        let resolved_binds = crate::reshell_glue::resolve_bindwheel_entries(ctx, &ext.bindwheel_binds);

        let Some(text_rc) = ctx.media.text.clone() else {
            return;
        };
        let c = screen.center();
        let screen_center = Vec2::new(c.x, c.y);

        let mut gfx = gfx_rc.borrow_mut();
        let mut text = text_rc.borrow_mut();
        gfx.map_screen_to_size(screen.w, screen.h);

        let empty_lbl = localize("No binds configured");
        let cancel_lbl = localize("Cancel");
        let unnamed_lbl = localize("Empty");
        let time_s = (renet_net::time::time_get() as f64 / renet_net::time::time_freq().max(1) as f64) as f32;
        renet_extented::render_bind_wheel_visual(
            &mut gfx,
            &mut text,
            &ext,
            resolved_binds.as_ref(),
            screen_center,
            inner_r,
            outer_r,
            self.selected_bind,
            None,
            &frame,
            time_s,
            ext.bindwheel_font_size.clamp(8, 24) as f32,
            &empty_lbl,
            &cancel_lbl,
            &unnamed_lbl,
        );

        if !cfg!(any(target_os = "android", target_os = "ios")) {
            let cursor = ctx
                .gs
                .image_textures
                .get(renet_protocol::data::IMAGE_CURSOR as usize)
                .copied()
                .unwrap_or_default();
            let p = screen_center + self.selector_mouse;
            gfx.wrap_clamp();
            gfx.texture_set(cursor);
            gfx.quads_begin();
            gfx.set_color_rgba(1.0, 1.0, 1.0, frame.alpha);
            gfx.quads_draw_tl(&[QuadItem::new(p.x, p.y, 24.0, 24.0)]);
            gfx.quads_end();
            gfx.wrap_normal();
        }
    }
}
