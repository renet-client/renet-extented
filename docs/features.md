# ReNet Extented Features

Inventory of custom features and client extensions built on top of ReNet (`standart`) in `/home/shareui/dev/renet/extented`.

---

## Implemented Features

- **ReNet Extented branding & Android package (`de.shareui.renet_e`)**
  - Sets the window title and Vulkan `pApplicationName` to `ReNet Extented`, adds `ReNet Extented: Extented client by shareui based on ReNet` to Settings -> Credits, sets Android `app_name` to `ReNet Extented`, and uses the dedicated Android application ID/package `de.shareui.renet_e` so it can be installed alongside `ReNet`.
- **Dedicated `renet-extented` crate, `settings_extented.cfg`, `re_*` console commands & Settings `Extented` tab**
  - Isolates extended client features in `crates/extented` (`renet-extented`), persists extended settings in `settings_extented.cfg` (`src/config.rs`, with legacy `ext_*` key fallback), registers all extended settings as `re_*` console commands (`src/commands.rs`, wired in `GameClient::on_console_init`), and adds the `Extented` settings page below `DDNet` (`SETTINGS_EXTENTED = 9`, `ui_settings_page` range `0..=11`) with top subtabs (`Visuals`, `QoL`, `Network & Input`).
  - All `Extented` settings controls in `crates/extented/src/ui/widgets.rs` (`ext_checkbox`, `ext_slider`, `ext_dropdown`, `ext_edit_box`, `ext_color_picker`) require a console command descriptor and render hover tooltips showing the command name and valid input/range.
- **Visuals (`Extented -> Visuals`, inspired by TClient)**
  - Organizes settings into rounded TClient-style section boxes (`Font`, `Tee & Hammer`, `Nameplates`, `Emote wheel`).
  - **Custom font & size (`re_custom_font`, `re_font_size`)**: bundles 9 additional `.ttf` fonts in `data/fonts/`, switches the active font face at runtime without restarting, and scales default-font text (`70..=150%`).
  - **Hammer mode (`re_hammer_mode`)**: switches hammer rendering between `Normal` (`0`), `Rotate with cursor` (`1`), and `Rotate with cursor like gun` (`2`, with recoil and hand rendering).
  - **White feet (`re_white_feet`)**: renders custom-colored tee feet using the `x_ninja` white feet textures.
  - **Jump height indicator (`re_jump_height`, `+re_jump_height`, `re_jump_height_color`, `re_jump_height_size`, `re_jump_height_alpha`, `re_jump_height_ceiling_stop`, `re_jump_height_hide_no_jump`)**: simulates discrete vertical jump physics under the local tee's active tune zone (`gravity` and ground/air jump impulse) and draws a vertical line from the player hitbox center up to a horizontal crossbar + `28x28` hitbox outline at the jump apex behind the local tee layer. Defaults to full physical jump height (not clipped by overhead ceilings unless `re_jump_height_ceiling_stop` is enabled) and hides when no air jump remains (`re_jump_height_hide_no_jump`, enabled by default).
  - **Nameplate ping circles (`re_nameplate_ping_circle`)**: displays a latency-colored circle next to player nameplates (and requests scoreboard ping updates while enabled).
  - **Nameplate country flags (`re_nameplate_country`)**: displays other players' country flags next to their nameplates when a non-default country is set.
  - **Emote wheel animation (`re_emote_wheel_anim_ms`, `re_emote_wheel_anim_mode`, `re_emote_wheel_hover_scale`)**: configurable speed (`0..=1000` ms), opening mode (`Standard` or clockwise `One by one`), and optional hover enlargement + radial shift (enabled by default).
- **QoL (`Extented -> QoL`, between `Visuals` and `Network & Input`)**
  - Organizes conveniences under a `Misc` section box.
  - **Hide join info (`re_hide_join_motd`)**: suppresses the visual MOTD popup when joining a server without affecting console logs or the menu Server Info panel.
  - **Always show cursor in TAB (`re_scoreboard_always_cursor`)**: automatically unlocks the scoreboard cursor whenever the scoreboard opens, inverts `toggle_scoreboard_cursor` to hide/show it, and updates the bottom hint between `Hide cursor` and `Show cursor`.
- **Network & Input (`Extented -> Network & Input`, AntiPing & latency tools inspired by TClient)**
  - Organizes settings into rounded TClient-style section boxes (`Input`, `Anti Latency Tools`, `Anti Ping Smoothing`), with logic modularized under `crates/extented/src/features/` (`fast_input.rs`, `anti_latency.rs`, `antiping_smoothing.rs`).
  - **Fast Input (`re_fast_input`, `re_fast_input_amount`, `re_fast_input_others`, `re_fast_input_repredict_hook`) & `Sub-tick aiming` shortcut (`cl_sub_tick_aiming`)**: detects mid-tick input changes (`check_fast_input`) for immediate re-prediction, projects rendered positions forward by `1..=100` ms (with separate dummy handling and disabled predicted events during overrun ticks), optionally applies to other predicted players, and exposes `cl_sub_tick_aiming` alongside hook mid-tick aim re-prediction.
  - **Anti Latency Tools (`cl_prediction_margin`, `re_remove_anti`, `re_remove_anti_ticks`, `re_remove_anti_delay_ticks`, `re_unpred_others_in_freeze`, `re_pred_margin_in_freeze`, `re_pred_margin_in_freeze_amount`)**: exposes `cl_prediction_margin` (`10..=75` ms in UI), smoothly disables prediction and antiping while frozen after a delay (`extra_predicted_world` + `smooth_freeze_tick`), can fall back to unpredicted positions for other tees while local tee is frozen, and overrides effective `prediction_margin()` while frozen.
  - **Anti Ping Smoothing (`re_antiping_improved`, `re_antiping_stable_direction`, `re_antiping_negative_buffer`, `re_antiping_uncertainty_scale`)**: adds TClient's uncertainty/direction-variance smoothing (`pred_smoothing_world` + per-client history bounding box and confidence vectors) as an improved alternative for predicting remote players.
