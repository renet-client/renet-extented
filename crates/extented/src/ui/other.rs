//! `Other` subtab inside `Extented` settings (`Developers`, `Links`, `About`, and `Extented tabs`).

use renet_graphics::{ColorRgba, Corners};
use renet_text::{DEFAULT_TEXT_COLOR, FontPreset, TEXTALIGN_MC, TEXTALIGN_ML, TEXTALIGN_TL};
use renet_ui::{
    BUTTONFLAG_LEFT, ButtonContainer, LabelProperties, ScrollRegion, UiCtx, UiId, UiRect,
    font_icon,
};

use super::widgets::{
    BOX_PAD_X, COLUMN_GAP, ROW_GAP, ROW_HEIGHT, SectionBoxOptions, begin_section_box,
    ext_checkbox, next_row, next_rows,
};
use super::{ExtentedUiHost, ExtentedUiState};
use crate::commands::{
    CMD_EXT_TAB_BIND_WHEEL, CMD_EXT_TAB_NETWORK_INPUT, CMD_EXT_TAB_QOL, CMD_EXT_TAB_VISUALS,
    CMD_EXT_TABS_ORDER, ExtCommandSpec, format_command_tooltip,
};
use crate::config::{
    DEFAULT_EXT_TABS_ORDER, ExtentedConfig, move_ext_tab, normalize_ext_tabs_order,
};

const DISCORD_URL: &str = "https://discord.gg/NcYVANTs8P";
const GITHUB_URL: &str = "https://github.com/renet-client/renet-extented";
const SHAREUI_GITHUB_URL: &str = "https://github.com/shareui";
const SHAREUI_SKIN: &str = "10Mermyfox";
const ABOUT_TEXT: &str = "ReNet Extented is a client written from scratch in Rust. It combines original features with popular ideas from other clients for a better gameplay experience. Special thanks to Best Client, Nova Client, T-Client, and QmClient.";

struct TabMeta {
    code: char,
    label: &'static str,
    cmd: Option<&'static ExtCommandSpec>,
}

const TAB_METAS: [TabMeta; 5] = [
    TabMeta {
        code: 'v',
        label: "Visuals",
        cmd: Some(&CMD_EXT_TAB_VISUALS),
    },
    TabMeta {
        code: 'q',
        label: "QoL",
        cmd: Some(&CMD_EXT_TAB_QOL),
    },
    TabMeta {
        code: 'b',
        label: "Bind wheel",
        cmd: Some(&CMD_EXT_TAB_BIND_WHEEL),
    },
    TabMeta {
        code: 'n',
        label: "Network & Input",
        cmd: Some(&CMD_EXT_TAB_NETWORK_INPUT),
    },
    TabMeta {
        code: 'o',
        label: "Other",
        cmd: None,
    },
];

fn tab_meta(code: char) -> Option<(usize, &'static TabMeta)> {
    TAB_METAS.iter().enumerate().find(|(_, m)| m.code == code)
}

/// Persistent widget state for the `Other` subtab.
pub(super) struct OtherUiState {
    discord_btn: ButtonContainer,
    github_btn: ButtonContainer,
    shareui_btn: ButtonContainer,
    tab_check_ids: [UiId; 5],
    tab_up_btns: [ButtonContainer; 5],
    tab_down_btns: [ButtonContainer; 5],
    reset_tabs_btn: ButtonContainer,
}

impl Default for OtherUiState {
    fn default() -> Self {
        Self {
            discord_btn: ButtonContainer::new(),
            github_btn: ButtonContainer::new(),
            shareui_btn: ButtonContainer::new(),
            tab_check_ids: std::array::from_fn(|_| UiId::new_unique()),
            tab_up_btns: std::array::from_fn(|_| ButtonContainer::new()),
            tab_down_btns: std::array::from_fn(|_| ButtonContainer::new()),
            reset_tabs_btn: ButtonContainer::new(),
        }
    }
}

/// Renders the `Other` subtab (`Developers`, `Links`, full-width `About`, and `Extented tabs`).
pub(super) fn render_other_tab(
    ui: &mut UiCtx<'_>,
    scroll: &mut ScrollRegion,
    content: UiRect,
    state: &mut ExtentedUiState,
    cfg: &mut ExtentedConfig,
    host: &mut dyn ExtentedUiHost,
) -> bool {
    let col_width = ((content.w - COLUMN_GAP) / 2.0).max(160.0);
    let (mut top_left, mut top_right) = content.v_split_left(col_width);
    top_right = top_right.v_split_left(COLUMN_GAP).1;

    render_developers_box(ui, scroll, &mut top_left, &state.other, host);
    render_links_box(ui, scroll, &mut top_right, &state.other, host);

    let top_used_h = (top_left.y - content.y).max(top_right.y - content.y);
    let mut bottom = content.h_split_top(top_used_h).1;
    render_about_box(ui, scroll, &mut bottom, host);
    render_tabs_manager_box(ui, scroll, &mut bottom, &state.other, cfg, host)
}

fn render_links_box(
    ui: &mut UiCtx<'_>,
    scroll: &mut ScrollRegion,
    col: &mut UiRect,
    state: &OtherUiState,
    host: &mut dyn ExtentedUiHost,
) {
    let (mut area, clipped) = begin_section_box(
        ui,
        scroll,
        col,
        &host.localize("Links"),
        2,
        SectionBoxOptions::default(),
        host,
    );
    if clipped {
        return;
    }

    let discord_row = next_row(&mut area);
    if render_link_button(
        ui,
        &state.discord_btn,
        &discord_row,
        "Discord",
        DISCORD_URL,
        true,
    ) {
        host.open_link(DISCORD_URL);
    }

    let github_row = next_row(&mut area);
    if render_link_button(
        ui,
        &state.github_btn,
        &github_row,
        "GitHub",
        GITHUB_URL,
        true,
    ) {
        host.open_link(GITHUB_URL);
    }
}

fn render_developers_box(
    ui: &mut UiCtx<'_>,
    scroll: &mut ScrollRegion,
    col: &mut UiRect,
    state: &OtherUiState,
    host: &mut dyn ExtentedUiHost,
) {
    let (mut area, clipped) = begin_section_box(
        ui,
        scroll,
        col,
        &host.localize("Developers"),
        2,
        SectionBoxOptions::default(),
        host,
    );
    if clipped {
        return;
    }

    let dev_row = next_rows(&mut area, 2);
    let (tee_rect, rest) = dev_row.v_split_left(dev_row.h);
    host.render_developer_tee(ui, &tee_rect, SHAREUI_SKIN);

    let rest = rest.v_split_left(8.0).1;
    let row_h = ROW_HEIGHT + 2.0;
    let row_y = rest.y + (rest.h - row_h) * 0.5;
    let link_w = (link_content_width(ui, "shareui", 12.5) + 18.0).min(rest.w);
    let link_rect = UiRect::new(rest.x, row_y, link_w, row_h);
    if render_link_button(
        ui,
        &state.shareui_btn,
        &link_rect,
        "shareui",
        SHAREUI_GITHUB_URL,
        false,
    ) {
        host.open_link(SHAREUI_GITHUB_URL);
    }

    let role_x = link_rect.x + link_rect.w + 8.0;
    let role_w = (rest.x + rest.w - role_x).max(0.0);
    if role_w > 4.0 {
        let role_rect = UiRect::new(role_x, row_y, role_w, row_h);
        ui.text.set_text_color(ColorRgba::new(0.78, 0.80, 0.85, 0.90));
        ui.do_label(
            &role_rect,
            &host.localize("Founder"),
            12.0,
            TEXTALIGN_ML,
            &LabelProperties {
                max_width: role_rect.w,
                ellipsis_at_end: true,
                ..LabelProperties::default()
            },
        );
        ui.text.set_text_color(DEFAULT_TEXT_COLOR);
    }
}

fn render_about_box(
    ui: &mut UiCtx<'_>,
    scroll: &mut ScrollRegion,
    col: &mut UiRect,
    host: &mut dyn ExtentedUiHost,
) {
    let about_text = host.localize(ABOUT_TEXT);
    let font_size = 12.0;
    let max_text_w = (col.w - 2.0 * BOX_PAD_X).max(40.0);
    let measured_h = ui
        .text
        .text_bounding_box(ui.gfx, font_size, &about_text, None, max_text_w, 0.0, 0)
        .h;
    let num_rows = ((measured_h + ROW_GAP) / (ROW_HEIGHT + ROW_GAP))
        .ceil()
        .max(2.0) as usize;

    let (area, clipped) = begin_section_box(
        ui,
        scroll,
        col,
        &host.localize("About"),
        num_rows,
        SectionBoxOptions::default(),
        host,
    );
    if clipped {
        return;
    }

    ui.text.set_text_color(ColorRgba::new(0.88, 0.90, 0.94, 0.95));
    ui.do_label(
        &area,
        &about_text,
        font_size,
        TEXTALIGN_TL,
        &LabelProperties {
            max_width: area.w,
            ..LabelProperties::default()
        },
    );
    ui.text.set_text_color(DEFAULT_TEXT_COLOR);
}

fn render_tabs_manager_box(
    ui: &mut UiCtx<'_>,
    scroll: &mut ScrollRegion,
    col: &mut UiRect,
    state: &OtherUiState,
    cfg: &mut ExtentedConfig,
    host: &mut dyn ExtentedUiHost,
) -> bool {
    let (mut area, clipped) = begin_section_box(
        ui,
        scroll,
        col,
        &host.localize("Extented tabs"),
        6,
        SectionBoxOptions::default(),
        host,
    );
    if clipped {
        return false;
    }

    let order: Vec<char> = normalize_ext_tabs_order(&cfg.ext_tabs_order)
        .chars()
        .collect();
    let order_tip = format_command_tooltip((&CMD_EXT_TABS_ORDER).into(), |k| host.localize(k));
    let up_tip = format!("{}\n{order_tip}", host.localize("Move earlier"));
    let down_tip = format!("{}\n{order_tip}", host.localize("Move later"));

    let mut changed = false;
    let mut pending_move: Option<(char, isize)> = None;
    for (pos, &code) in order.iter().enumerate() {
        let Some((meta_idx, meta)) = tab_meta(code) else {
            continue;
        };
        let row = next_row(&mut area);
        let (left, down_btn) = row.v_split_right(ROW_HEIGHT);
        let (left, up_btn) = left.v_split_right(3.0).0.v_split_right(ROW_HEIGHT);
        let toggle_rect = left.v_split_right(8.0).0;

        if let Some(cmd) = meta.cmd {
            let val = tab_visibility_mut(cfg, code);
            changed |= ext_checkbox(
                ui,
                host,
                state.tab_check_ids[meta_idx],
                &host.localize(meta.label),
                val,
                &toggle_rect,
                ROW_HEIGHT,
                cmd,
            );
        } else {
            render_locked_tab_row(ui, &toggle_rect, &host.localize(meta.label), host);
        }

        if render_move_button(
            ui,
            &state.tab_up_btns[meta_idx],
            &up_btn,
            font_icon::CHEVRON_UP,
            pos > 0,
            &up_tip,
        ) {
            pending_move = Some((code, -1));
        }
        if render_move_button(
            ui,
            &state.tab_down_btns[meta_idx],
            &down_btn,
            font_icon::CHEVRON_DOWN,
            pos + 1 < order.len(),
            &down_tip,
        ) {
            pending_move = Some((code, 1));
        }
    }

    if let Some((code, delta)) = pending_move {
        cfg.ext_tabs_order = move_ext_tab(&cfg.ext_tabs_order, code, delta);
        changed = true;
    }

    let footer = next_row(&mut area);
    let (_, reset_rect) = footer.v_split_right(110.0);
    let reset_label = host.localize("Reset");
    let mul = ui.ui.button_color_mul(state.reset_tabs_btn.id());
    reset_rect.draw(
        ui.gfx,
        ColorRgba::new(1.0, 1.0, 1.0, 0.18 * mul),
        Corners::ALL,
        4.0,
    );
    ui.do_label(
        &reset_rect,
        &reset_label,
        12.0,
        TEXTALIGN_MC,
        &LabelProperties::default(),
    );
    if ui.do_button_logic(state.reset_tabs_btn.id(), 0, &reset_rect, BUTTONFLAG_LEFT) != 0 {
        cfg.ext_tab_visuals = 1;
        cfg.ext_tab_qol = 1;
        cfg.ext_tab_bind_wheel = 1;
        cfg.ext_tab_network_input = 1;
        cfg.ext_tabs_order = DEFAULT_EXT_TABS_ORDER.to_owned();
        changed = true;
    }
    ui.do_tooltip(
        state.reset_tabs_btn.id(),
        &reset_rect,
        &format!("{}\n{order_tip}", host.localize("Reset tabs")),
        -1.0,
    );

    changed
}

fn tab_visibility_mut(cfg: &mut ExtentedConfig, code: char) -> &mut i32 {
    match code {
        'v' => &mut cfg.ext_tab_visuals,
        'q' => &mut cfg.ext_tab_qol,
        'b' => &mut cfg.ext_tab_bind_wheel,
        _ => &mut cfg.ext_tab_network_input,
    }
}

fn render_locked_tab_row(
    ui: &mut UiCtx<'_>,
    rect: &UiRect,
    label: &str,
    host: &dyn ExtentedUiHost,
) {
    let (box_col, rest) = rect.v_split_left(rect.h);
    let text_rect = rest.v_split_left(5.0).1;
    let icon_rect = box_col.margin(2.0);
    icon_rect.draw(
        ui.gfx,
        ColorRgba::new(1.0, 1.0, 1.0, 0.14),
        Corners::ALL,
        3.0,
    );
    // Match checkbox label scale (`b_base.h * FONTMOD_HEIGHT` where `FONTMOD_HEIGHT == 0.8`).
    let font_size = icon_rect.h * 0.8;
    ui.text.set_font_preset(FontPreset::IconFont);
    ui.text.set_text_color(ColorRgba::new(0.85, 0.85, 0.85, 0.85));
    ui.do_label(
        &icon_rect,
        font_icon::LOCK,
        font_size * 0.85,
        TEXTALIGN_MC,
        &LabelProperties::default(),
    );
    ui.text.set_font_preset(FontPreset::DefaultFont);
    let title = format!("{label} ({})", host.localize("Always enabled"));
    ui.text.set_text_color(ColorRgba::new(0.82, 0.84, 0.88, 0.88));
    ui.do_label(
        &text_rect,
        &title,
        font_size,
        TEXTALIGN_ML,
        &LabelProperties {
            max_width: text_rect.w,
            ellipsis_at_end: true,
            ..LabelProperties::default()
        },
    );
    ui.text.set_text_color(DEFAULT_TEXT_COLOR);
}

fn render_move_button(
    ui: &mut UiCtx<'_>,
    btn: &ButtonContainer,
    rect: &UiRect,
    icon: &str,
    can_move: bool,
    tooltip: &str,
) -> bool {
    let mul = if can_move {
        ui.ui.button_color_mul(btn.id())
    } else {
        0.35
    };
    rect.draw(
        ui.gfx,
        ColorRgba::new(1.0, 1.0, 1.0, 0.22 * mul),
        Corners::ALL,
        4.0,
    );
    ui.text.set_font_preset(FontPreset::IconFont);
    let icon_alpha = if can_move { 0.95 } else { 0.35 };
    ui.text
        .set_text_color(ColorRgba::new(1.0, 1.0, 1.0, icon_alpha));
    ui.do_label(
        rect,
        icon,
        11.5,
        TEXTALIGN_MC,
        &LabelProperties::default(),
    );
    ui.text.set_font_preset(FontPreset::DefaultFont);
    ui.text.set_text_color(DEFAULT_TEXT_COLOR);
    let clicked = can_move && ui.do_button_logic(btn.id(), 0, rect, BUTTONFLAG_LEFT) != 0;
    ui.do_tooltip(btn.id(), rect, tooltip, -1.0);
    clicked
}

fn link_content_width(ui: &mut UiCtx<'_>, label: &str, font_size: f32) -> f32 {
    let label_w = ui
        .text
        .text_width(ui.gfx, font_size, label, None, -1.0, 0);
    ui.text.set_font_preset(FontPreset::IconFont);
    let icon_w = ui.text.text_width(
        ui.gfx,
        font_size * 0.85,
        font_icon::ARROW_UP_RIGHT_FROM_SQUARE,
        None,
        -1.0,
        0,
    );
    ui.text.set_font_preset(FontPreset::DefaultFont);
    label_w + 6.0 + icon_w
}

fn render_link_button(
    ui: &mut UiCtx<'_>,
    btn: &ButtonContainer,
    rect: &UiRect,
    label: &str,
    url: &str,
    center_content: bool,
) -> bool {
    let mul = ui.ui.button_color_mul(btn.id());
    let hot = ui.ui.hot_item() == Some(btn.id());
    rect.draw(
        ui.gfx,
        ColorRgba::new(1.0, 1.0, 1.0, 0.22 * mul),
        Corners::ALL,
        4.0,
    );

    let font_size = 12.5;
    let icon_size = font_size * 0.85;
    let label_w = ui
        .text
        .text_width(ui.gfx, font_size, label, None, -1.0, 0);
    ui.text.set_font_preset(FontPreset::IconFont);
    let icon_w = ui.text.text_width(
        ui.gfx,
        icon_size,
        font_icon::ARROW_UP_RIGHT_FROM_SQUARE,
        None,
        -1.0,
        0,
    );
    ui.text.set_font_preset(FontPreset::DefaultFont);

    let gap = 6.0;
    let total_w = (label_w + gap + icon_w).min((rect.w - 10.0).max(12.0));
    let start_x = if center_content {
        rect.x + (rect.w - total_w) * 0.5
    } else {
        rect.x + 8.0
    };
    let text_rect = UiRect::new(start_x, rect.y, label_w.min(total_w), rect.h);
    let icon_x = (text_rect.x + text_rect.w + gap).min(rect.x + rect.w - icon_w - 4.0);
    let icon_rect = UiRect::new(icon_x, rect.y, icon_w, rect.h);

    let text_color = if hot {
        ColorRgba::new(1.0, 1.0, 1.0, 1.0)
    } else {
        ColorRgba::new(1.0, 1.0, 1.0, 0.92)
    };
    ui.text.set_text_color(text_color);
    ui.do_label(
        &text_rect,
        label,
        font_size,
        TEXTALIGN_ML,
        &LabelProperties {
            max_width: text_rect.w,
            ellipsis_at_end: true,
            ..LabelProperties::default()
        },
    );
    ui.text.set_font_preset(FontPreset::IconFont);
    ui.text.set_text_color(text_color);
    ui.do_label(
        &icon_rect,
        font_icon::ARROW_UP_RIGHT_FROM_SQUARE,
        icon_size,
        TEXTALIGN_MC,
        &LabelProperties::default(),
    );
    ui.text.set_font_preset(FontPreset::DefaultFont);
    ui.text.set_text_color(DEFAULT_TEXT_COLOR);

    let clicked = ui.do_button_logic(btn.id(), 0, rect, BUTTONFLAG_LEFT) != 0;
    ui.do_tooltip(btn.id(), rect, url, -1.0);
    clicked
}
