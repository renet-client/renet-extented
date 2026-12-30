//! Host adapter connecting `renet_extented::render_config_editor_overlay` to `Menus` and `Ctx`.

use std::path::Path;

use renet_console::binds::{key_bind_name, key_modifier as km};
use renet_console::config::{CONFIG_FILE, Config, ConfigManager, set_color, set_int, set_string};
use renet_console::console::CLIENT_ID_UNSPECIFIED;
use renet_console::keys::{KEY_FIRST, KEY_LAST, KEY_UNKNOWN};
use renet_engine::storage::{TYPE_ALL, TYPE_SAVE};
use renet_ui::{UiCtx, UiId, UiRect};

use super::{Menus, Pending, sync_extented_binds};
use crate::component::Ctx;
use crate::localization::localize;

impl Menus {
    /// Renders the `re_config_ui_editor` modal overlay and wires host callbacks.
    pub(super) fn render_config_editor(&mut self, ui: &mut UiCtx<'_>, ctx: &mut Ctx<'_>) {
        if !self.config_editor.open {
            return;
        }

        struct Host<'a, 'b> {
            menus: &'a mut Menus,
            ctx: &'a mut Ctx<'b>,
            font_changed: bool,
        }

        impl renet_extented::ConfigEditorHost for Host<'_, '_> {
            fn localize(&self, key: &str) -> String {
                localize(key)
            }

            fn localize_fn(&self) -> Option<std::rc::Rc<dyn Fn(&str) -> String>> {
                Some(std::rc::Rc::new(localize))
            }

            fn tabbar_color(&self) -> renet_graphics::ColorRgba {
                self.menus.colors.tabbar_active
            }

            fn ddnet_snapshot(&self) -> renet_extented::DiskFileSnapshot {
                let path = self.ctx.client.storage.get_complete_path(TYPE_SAVE, CONFIG_FILE);
                let raw = self.ctx.client.storage.read_file(CONFIG_FILE, TYPE_SAVE);
                renet_extented::DiskFileSnapshot::from_raw(path, raw.as_deref())
            }

            fn extented_snapshot(&self) -> renet_extented::DiskFileSnapshot {
                let file = renet_extented::EXTENTED_CONFIG_FILE;
                let path = self.ctx.client.storage.get_complete_path(TYPE_SAVE, file);
                let raw = self.ctx.client.storage.read_file(file, TYPE_SAVE);
                renet_extented::DiskFileSnapshot::from_raw(path, raw.as_deref())
            }

            fn ddnet_config(&self) -> &Config {
                self.ctx.config()
            }

            fn is_ddnet_read_only(&self, name: &str) -> bool {
                self.ctx.client.config_manager.borrow().is_read_only(name)
            }

            fn set_ddnet_var(&mut self, name: &str, value: renet_extented::EditorVarValue) {
                let mgr = self.ctx.client.config_manager.clone();
                match value {
                    renet_extented::EditorVarValue::Int(v) => {
                        set_int(&mgr, &mut self.ctx.client.console, name, v);
                    }
                    renet_extented::EditorVarValue::Color(v) => {
                        set_color(&mgr, &mut self.ctx.client.console, name, v);
                    }
                    renet_extented::EditorVarValue::Str(ref s) => {
                        set_string(&mgr, &mut self.ctx.client.console, name, s);
                    }
                }
                apply_ddnet_side_effects(self.menus, name);
            }

            fn reset_ddnet_var(&mut self, name: &str) {
                let mgr = self.ctx.client.config_manager.clone();
                ConfigManager::reset(&mgr, &mut self.ctx.client.console, name);
                apply_ddnet_side_effects(self.menus, name);
            }

            fn set_extented_var(
                &mut self,
                cfg: &mut renet_extented::ExtentedConfig,
                name: &str,
                value: renet_extented::EditorVarValue,
            ) {
                let raw = match value {
                    renet_extented::EditorVarValue::Int(v) => v.to_string(),
                    renet_extented::EditorVarValue::Color(v) => v.to_string(),
                    renet_extented::EditorVarValue::Str(s) => s,
                };
                if cfg.apply_key_value(name, &raw).is_ok() {
                    self.font_changed |= apply_extented_side_effects(self.ctx, cfg, name);
                }
            }

            fn reset_extented_var(
                &mut self,
                cfg: &mut renet_extented::ExtentedConfig,
                name: &str,
            ) {
                let defaults = renet_extented::ExtentedConfig::default();
                if let Some(def) = defaults.get_value_string(name)
                    && cfg.apply_key_value(name, &def).is_ok()
                {
                    self.font_changed |= apply_extented_side_effects(self.ctx, cfg, name);
                }
            }

            fn save_ddnet(&mut self) -> bool {
                let pid = std::process::id();
                self.ctx.client.config_manager.borrow().save(
                    &self.ctx.client.console,
                    &*self.ctx.client.storage,
                    pid,
                )
            }

            fn reload_ddnet(&mut self) -> bool {
                self.ctx.client.console.execute_file(
                    CONFIG_FILE,
                    CLIENT_ID_UNSPECIFIED,
                    true,
                    TYPE_ALL,
                )
            }

            fn save_extented(&self, cfg: &renet_extented::ExtentedConfig) {
                cfg.save(&self.ctx.client.storage);
            }

            fn reload_extented(&mut self, cfg: &mut renet_extented::ExtentedConfig) {
                *cfg = renet_extented::ExtentedConfig::load(&self.ctx.client.storage);
                self.ctx
                    .gs
                    .reshell_enabled_flag
                    .set(cfg.console_reshell != 0);
                self.font_changed = true;
            }

            fn list_binds(&self) -> Vec<renet_extented::BindEntry> {
                let binds = self
                    .ctx
                    .comps
                    .binds
                    .as_deref()
                    .expect("binds is busy")
                    .shared
                    .borrow();
                let mut out = Vec::new();
                for modifier in km::NONE..km::COMBINATION_COUNT {
                    for key in KEY_FIRST..KEY_LAST {
                        let cmd = binds.get(key, modifier);
                        if !cmd.is_empty() {
                            out.push(renet_extented::BindEntry {
                                key,
                                modifier_mask: modifier,
                                key_combo: key_bind_name(key, modifier, 64),
                                command: cmd.to_owned(),
                            });
                        }
                    }
                }
                out
            }

            fn set_bind(&mut self, key_combo: &str, command: &str) -> bool {
                let slot = renet_console::binds::get_bind_slot(key_combo);
                if slot.key == KEY_UNKNOWN {
                    return false;
                }
                let shared = self.ctx.comps.binds().shared.clone();
                shared.borrow_mut().bind(
                    &self.ctx.client.console,
                    slot.key,
                    command,
                    false,
                    slot.modifier_mask,
                );
                sync_extented_binds(self.ctx);
                true
            }

            fn unbind_slot(&mut self, key: i32, modifier_mask: i32) {
                let shared = self.ctx.comps.binds().shared.clone();
                shared
                    .borrow_mut()
                    .bind(&self.ctx.client.console, key, "", false, modifier_mask);
                sync_extented_binds(self.ctx);
            }

            fn unknown_commands(&self) -> Vec<String> {
                self.ctx
                    .client
                    .config_manager
                    .borrow()
                    .unknown_commands()
                    .to_vec()
            }

            fn set_unknown_command(&mut self, index: usize, value: String) -> bool {
                self.ctx
                    .client
                    .config_manager
                    .borrow_mut()
                    .set_unknown_command(index, value)
            }

            fn remove_unknown_command(&mut self, index: usize) -> bool {
                self.ctx
                    .client
                    .config_manager
                    .borrow_mut()
                    .remove_unknown_command(index)
            }

            fn add_unknown_command(&mut self, line: String) {
                self.ctx
                    .client
                    .config_manager
                    .borrow_mut()
                    .store_unknown_command(&line);
            }

            fn save_lines_preview(&self) -> Vec<String> {
                self.ctx
                    .client
                    .config_manager
                    .borrow()
                    .save_lines(&self.ctx.client.console)
            }

            fn execute_console_line(&mut self, line: &str) {
                self.ctx
                    .client
                    .console
                    .execute_line(line, CLIENT_ID_UNSPECIFIED, true);
            }

            fn copy_to_clipboard(&mut self, ui: &mut UiCtx<'_>, text: &str) {
                ui.input.set_clipboard_text(text);
            }

            fn open_path(&self, path: &str) {
                if !path.is_empty() {
                    self.ctx.client.view_file(path);
                }
            }

            fn open_parent_dir(&self, path: &str) {
                if let Some(parent) = Path::new(path).parent() {
                    self.ctx.client.view_file(&parent.to_string_lossy());
                }
            }

            fn color_picker_button(
                &mut self,
                ui: &mut UiCtx<'_>,
                rect: &UiRect,
                value: &mut u32,
                value_id: UiId,
                alpha: bool,
            ) {
                let _ = self
                    .menus
                    .do_button_color_picker(ui, rect, value, value_id, alpha);
            }
        }

        let mut editor_state = std::mem::take(&mut self.config_editor);
        let mut ext_cfg = std::mem::take(&mut ctx.gs.extented);
        let mut host = Host {
            menus: self,
            ctx,
            font_changed: false,
        };
        renet_extented::render_config_editor_overlay(ui, &mut ext_cfg, &mut editor_state, &mut host);
        let font_changed = host.font_changed;
        host.ctx.gs.extented = ext_cfg;
        if font_changed {
            if let Some(text) = host.ctx.media.text.clone() {
                let mut g = host.ctx.media.graphics.borrow_mut();
                let mut tr = text.borrow_mut();
                tr.set_custom_face(&mut g, &host.ctx.gs.extented.custom_font);
                tr.set_font_scale(&mut g, host.ctx.gs.extented.font_size as f32 / 100.0);
            }
            ui.on_window_resize();
            host.ctx
                .cmds
                .push_top(|gc, client| client.on_window_resize(gc));
        }
        self.config_editor = editor_state;
    }
}

fn apply_ddnet_side_effects(menus: &mut Menus, name: &str) {
    if name.starts_with("player") {
        menus.need_sendinfo = true;
    } else if name.starts_with("dummy") {
        menus.need_send_dummyinfo = true;
    } else if name == "cl_languagefile" {
        menus.pending.push(Pending::LanguageChange);
    }
}

fn apply_extented_side_effects(
    ctx: &mut Ctx<'_>,
    cfg: &renet_extented::ExtentedConfig,
    name: &str,
) -> bool {
    if (name == "re_chat_filter" && cfg.chat_filter != 0) || name == "re_chat_filter_words" {
        ctx.gs
            .chat_filter
            .reload_for_platform(&ctx.client.storage, &cfg.chat_filter_words);
    } else if name == "re_resh" {
        ctx.gs
            .reshell_enabled_flag
            .set(cfg.console_reshell != 0);
    }
    name == "re_custom_font" || name == "re_font_size" || name.starts_with("re_identity_hide")
}
