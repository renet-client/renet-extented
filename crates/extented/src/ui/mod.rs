//! Settings UI for the `Extented` section (`Visuals`, `QoL`, `Network & Input`).

mod gores;
mod info_panel;
mod jump_height;
mod network_input;
mod qol;
mod visuals;
mod visuals_extra;
mod widgets;

use info_panel::InfoPanelUiState;
use visuals_extra::VisualsExtraUiState;

use renet_graphics::{ColorRgba, Corners};
use renet_ui::{ButtonContainer, ScrollRegion, ScrollRegionParams, UiCtx, UiId, UiRect};

use crate::config::ExtentedConfig;
pub use widgets::{
    ExtColorPickerState, ExtDropDownState, ExtEditBoxState, ExtSliderState,
    ExtToggleSelectorState, ROW_HEIGHT, ToggleSelectorLayout, ext_checkbox, ext_color_picker,
    ext_color_picker_alpha, ext_dropdown, ext_edit_box, ext_slider, ext_toggle_selector,
};

const TAB_VISUALS: usize = 0;
const TAB_QOL: usize = 1;
const TAB_NETWORK_INPUT: usize = 2;
const NUM_TABS: usize = 3;

/// Host callbacks implemented by `gameclient` so `renet-extented` stays
/// decoupled from `gameclient` internals.
pub trait ExtentedUiHost {
    fn localize(&self, key: &str) -> String;
    fn tab_button(
        &self,
        ui: &mut UiCtx<'_>,
        id: UiId,
        text: &str,
        checked: bool,
        rect: &UiRect,
        corners: i32,
    ) -> bool;
    fn checkbox(
        &self,
        ui: &mut UiCtx<'_>,
        id: UiId,
        text: &str,
        value: &mut i32,
        rect: &mut UiRect,
        line_size: f32,
    ) -> bool;
    fn show_message(&mut self, ui: &mut UiCtx<'_>, title: &str, message: &str, button: &str);
    fn on_font_changed(&mut self, ui: &mut UiCtx<'_>, font_name: &str);
    fn on_font_size_changed(&mut self, ui: &mut UiCtx<'_>, font_size_pct: i32);
    fn open_fonts_dir(&self);
    fn save_config(&self, cfg: &ExtentedConfig);
    fn prediction_margin(&self) -> i32;
    fn set_prediction_margin(&mut self, value: i32);
    fn sub_tick_aiming(&self) -> i32;
    fn set_sub_tick_aiming(&mut self, value: i32);
    fn color_picker_line(
        &mut self,
        ui: &mut UiCtx<'_>,
        reset_id: UiId,
        value_id: UiId,
        rect: &UiRect,
        label: &str,
        value: &mut u32,
        default_color: ColorRgba,
        alpha: bool,
    );
    fn clear_cursor_draw(&mut self);
}

/// Persistent widget IDs and scroll/dropdown states for the `Extented` tab.
pub struct ExtentedUiState {
    pub(super) cur_tab: usize,
    pub(super) tab_ids: [UiId; NUM_TABS],
    pub(super) scroll: ScrollRegion,
    pub(super) font_drop_down: ExtDropDownState,
    pub(super) font_dir_btn: ButtonContainer,
    pub(super) font_size: ExtSliderState,
    pub(super) hammer_drop_down: ExtDropDownState,
    pub(super) white_feet_id: UiId,
    pub(super) jump_height_id: UiId,
    pub(super) jump_height_help_button: ButtonContainer,
    pub(super) jump_height_color: ExtColorPickerState,
    pub(super) jump_height_size: ExtSliderState,
    pub(super) jump_height_alpha: ExtSliderState,
    pub(super) jump_height_ceiling_stop_id: UiId,
    pub(super) jump_height_hide_no_jump_id: UiId,
    pub(super) ping_circle_id: UiId,
    pub(super) ping_position_toggle: ExtToggleSelectorState,
    pub(super) ping_style_drop_down: ExtDropDownState,
    pub(super) country_flag_id: UiId,
    pub(super) emote_wheel_anim: ExtSliderState,
    pub(super) emote_wheel_anim_mode_toggle: ExtToggleSelectorState,
    pub(super) emote_wheel_hover_scale_id: UiId,
    pub(super) emote_wheel_hover_anim: ExtSliderState,
    visuals_extra: VisualsExtraUiState,
    pub(super) hide_join_motd_id: UiId,
    pub(super) scoreboard_always_cursor_id: UiId,
    info_panel: InfoPanelUiState,
    pub(super) fast_input_id: UiId,
    pub(super) fast_input_amount: ExtSliderState,
    pub(super) fast_input_others_id: UiId,
    pub(super) sub_tick_aiming_id: UiId,
    pub(super) fast_input_repredict_hook_id: UiId,
    pub(super) gores_mode_id: UiId,
    pub(super) gores_help_button: ButtonContainer,
    pub(super) gores_return_delay_ms: ExtSliderState,
    pub(super) gores_buffer_id: UiId,
    pub(super) gores_hud_hammer_id: UiId,
    pub(super) prediction_margin: ExtSliderState,
    pub(super) remove_anti_id: UiId,
    pub(super) remove_anti_ticks: ExtSliderState,
    pub(super) remove_anti_delay_ticks: ExtSliderState,
    pub(super) unpred_others_in_freeze_id: UiId,
    pub(super) pred_margin_in_freeze_id: UiId,
    pub(super) pred_margin_in_freeze_amount: ExtSliderState,
    pub(super) antiping_improved_id: UiId,
    pub(super) antiping_stable_direction_id: UiId,
    pub(super) antiping_negative_buffer_id: UiId,
    pub(super) antiping_uncertainty_scale: ExtSliderState,
}

impl Default for ExtentedUiState {
    fn default() -> Self {
        Self {
            cur_tab: TAB_VISUALS,
            tab_ids: std::array::from_fn(|_| UiId::new_unique()),
            scroll: ScrollRegion::new(),
            font_drop_down: ExtDropDownState::default(),
            font_dir_btn: ButtonContainer::new(),
            font_size: ExtSliderState::default(),
            hammer_drop_down: ExtDropDownState::default(),
            white_feet_id: UiId::new_unique(),
            jump_height_id: UiId::new_unique(),
            jump_height_help_button: ButtonContainer::new(),
            jump_height_color: ExtColorPickerState::default(),
            jump_height_size: ExtSliderState::default(),
            jump_height_alpha: ExtSliderState::default(),
            jump_height_ceiling_stop_id: UiId::new_unique(),
            jump_height_hide_no_jump_id: UiId::new_unique(),
            ping_circle_id: UiId::new_unique(),
            ping_position_toggle: ExtToggleSelectorState::default(),
            ping_style_drop_down: ExtDropDownState::default(),
            country_flag_id: UiId::new_unique(),
            emote_wheel_anim: ExtSliderState::default(),
            emote_wheel_anim_mode_toggle: ExtToggleSelectorState::default(),
            emote_wheel_hover_scale_id: UiId::new_unique(),
            emote_wheel_hover_anim: ExtSliderState::default(),
            visuals_extra: VisualsExtraUiState::default(),
            hide_join_motd_id: UiId::new_unique(),
            scoreboard_always_cursor_id: UiId::new_unique(),
            info_panel: InfoPanelUiState::default(),
            fast_input_id: UiId::new_unique(),
            fast_input_amount: ExtSliderState::default(),
            fast_input_others_id: UiId::new_unique(),
            sub_tick_aiming_id: UiId::new_unique(),
            fast_input_repredict_hook_id: UiId::new_unique(),
            gores_mode_id: UiId::new_unique(),
            gores_help_button: ButtonContainer::new(),
            gores_return_delay_ms: ExtSliderState::default(),
            gores_buffer_id: UiId::new_unique(),
            gores_hud_hammer_id: UiId::new_unique(),
            prediction_margin: ExtSliderState::default(),
            remove_anti_id: UiId::new_unique(),
            remove_anti_ticks: ExtSliderState::default(),
            remove_anti_delay_ticks: ExtSliderState::default(),
            unpred_others_in_freeze_id: UiId::new_unique(),
            pred_margin_in_freeze_id: UiId::new_unique(),
            pred_margin_in_freeze_amount: ExtSliderState::default(),
            antiping_improved_id: UiId::new_unique(),
            antiping_stable_direction_id: UiId::new_unique(),
            antiping_negative_buffer_id: UiId::new_unique(),
            antiping_uncertainty_scale: ExtSliderState::default(),
        }
    }
}

/// Renders the `Extented` settings page with top subtabs and TClient-style blocks.
pub fn render_settings_extented(
    ui: &mut UiCtx<'_>,
    main_view: UiRect,
    state: &mut ExtentedUiState,
    cfg: &mut ExtentedConfig,
    host: &mut dyn ExtentedUiHost,
) {
    let (mut tab_bar, mut content) = main_view.h_split_top(20.0);
    let tab_names = [
        host.localize("Visuals"),
        host.localize("QoL"),
        host.localize("Network & Input"),
    ];
    let tab_width = tab_bar.w / NUM_TABS as f32;
    for (idx, name) in tab_names.iter().enumerate() {
        let (button, rest) = tab_bar.v_split_left(tab_width);
        tab_bar = rest;
        let corners = if NUM_TABS == 1 {
            Corners::ALL
        } else if idx == 0 {
            Corners::L
        } else if idx + 1 == NUM_TABS {
            Corners::R
        } else {
            Corners::NONE
        };
        if host.tab_button(
            ui,
            state.tab_ids[idx],
            name,
            state.cur_tab == idx,
            &button,
            corners,
        ) {
            state.cur_tab = idx;
        }
    }

    content = content.h_split_top(10.0).1;
    let mut scroll = std::mem::take(&mut state.scroll);
    let params = ScrollRegionParams {
        scroll_unit: 3.0 * ROW_HEIGHT,
        scrollbar_margin: 5.0,
        ..ScrollRegionParams::default()
    };
    scroll.begin(ui, &mut content, Some(&params));
    content = content.v_margin(5.0);

    let mut changed = false;
    if state.cur_tab == TAB_VISUALS {
        changed = visuals::render_visuals_tab(ui, &mut scroll, content, state, cfg, host);
    } else if state.cur_tab == TAB_QOL {
        changed = qol::render_qol_tab(ui, &mut scroll, content, state, cfg, host);
    } else if state.cur_tab == TAB_NETWORK_INPUT {
        changed = network_input::render_network_input_tab(ui, &mut scroll, content, state, cfg, host);
    }

    scroll.end(ui);
    state.scroll = scroll;

    if changed {
        host.save_config(cfg);
    }
}
