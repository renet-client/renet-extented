//! `Voting` & `Desktop notifications` settings sections inside the `QoL` subtab.

use renet_ui::{ButtonContainer, ScrollRegion, UiCtx, UiId, UiRect};

use super::ExtentedUiHost;
use super::widgets::{
    ROW_HEIGHT, SectionBoxHelp, SectionBoxOptions, begin_section_box, ext_checkbox, next_row,
};
use crate::commands::{
    CMD_DESKTOP_NOTIFY, CMD_DESKTOP_NOTIFY_ALERT, CMD_DESKTOP_NOTIFY_FINISH,
    CMD_DESKTOP_NOTIFY_FRIEND_JOIN, CMD_DESKTOP_NOTIFY_HOOKED, CMD_DESKTOP_NOTIFY_MENTION,
    CMD_DESKTOP_NOTIFY_MOVED, CMD_DESKTOP_NOTIFY_VOTE, CMD_KEEP_FAILED_VOTE_REASON, CMD_VOTE_QUEUE,
};
use crate::config::ExtentedConfig;

/// Persistent widget IDs for the `Voting` and `Desktop notifications` sections in `QoL`.
pub(super) struct QolExtraUiState {
    pub keep_vote_reason_id: UiId,
    pub vote_queue_id: UiId,
    pub dn_help_button: ButtonContainer,
    pub dn_enable_id: UiId,
    pub dn_mention_id: UiId,
    pub dn_vote_id: UiId,
    pub dn_alert_id: UiId,
    pub dn_hooked_id: UiId,
    pub dn_moved_id: UiId,
    pub dn_finish_id: UiId,
    pub dn_friend_join_id: UiId,
}

impl Default for QolExtraUiState {
    fn default() -> Self {
        Self {
            keep_vote_reason_id: UiId::new_unique(),
            vote_queue_id: UiId::new_unique(),
            dn_help_button: ButtonContainer::new(),
            dn_enable_id: UiId::new_unique(),
            dn_mention_id: UiId::new_unique(),
            dn_vote_id: UiId::new_unique(),
            dn_alert_id: UiId::new_unique(),
            dn_hooked_id: UiId::new_unique(),
            dn_moved_id: UiId::new_unique(),
            dn_finish_id: UiId::new_unique(),
            dn_friend_join_id: UiId::new_unique(),
        }
    }
}

pub(super) fn render_voting_box(
    ui: &mut UiCtx<'_>,
    scroll: &mut ScrollRegion,
    col: &mut UiRect,
    state: &mut QolExtraUiState,
    cfg: &mut ExtentedConfig,
    host: &mut dyn ExtentedUiHost,
) -> bool {
    let (mut area, clipped) = begin_section_box(
        ui,
        scroll,
        col,
        &host.localize("Voting"),
        2,
        SectionBoxOptions::default(),
        host,
    );
    if clipped {
        return false;
    }

    let mut changed = false;
    let reason_row = next_row(&mut area);
    changed |= ext_checkbox(
        ui,
        host,
        state.keep_vote_reason_id,
        &host.localize("Keep failed vote reason"),
        &mut cfg.keep_failed_vote_reason,
        &reason_row,
        ROW_HEIGHT,
        &CMD_KEEP_FAILED_VOTE_REASON,
    );

    let queue_row = next_row(&mut area);
    changed |= ext_checkbox(
        ui,
        host,
        state.vote_queue_id,
        &host.localize("Vote queue"),
        &mut cfg.vote_queue,
        &queue_row,
        ROW_HEIGHT,
        &CMD_VOTE_QUEUE,
    );

    changed
}

pub(super) fn render_desktop_notify_box(
    ui: &mut UiCtx<'_>,
    scroll: &mut ScrollRegion,
    col: &mut UiRect,
    state: &mut QolExtraUiState,
    cfg: &mut ExtentedConfig,
    host: &mut dyn ExtentedUiHost,
) -> bool {
    let enabled = cfg.desktop_notify != 0;
    let rows = if enabled { 8 } else { 1 };
    let help = host.localize(
        "Sends desktop OS notifications and flashes the window when an enabled event happens while the game window is inactive.",
    );
    let (mut area, clipped) = begin_section_box(
        ui,
        scroll,
        col,
        &host.localize("Desktop notifications"),
        rows,
        SectionBoxOptions {
            help: Some(SectionBoxHelp {
                button: &state.dn_help_button,
                text: &help,
            }),
            ..SectionBoxOptions::default()
        },
        host,
    );
    if clipped {
        return false;
    }

    let mut changed = false;
    let enable_row = next_row(&mut area);
    changed |= ext_checkbox(
        ui,
        host,
        state.dn_enable_id,
        &host.localize("Enable"),
        &mut cfg.desktop_notify,
        &enable_row,
        ROW_HEIGHT,
        &CMD_DESKTOP_NOTIFY,
    );
    if !enabled {
        return changed;
    }

    let items = [
        (
            state.dn_mention_id,
            "Chat mention / highlight",
            &mut cfg.desktop_notify_mention,
            &CMD_DESKTOP_NOTIFY_MENTION,
        ),
        (
            state.dn_vote_id,
            "Vote started (RCON)",
            &mut cfg.desktop_notify_vote,
            &CMD_DESKTOP_NOTIFY_VOTE,
        ),
        (
            state.dn_alert_id,
            "Server & mod alerts",
            &mut cfg.desktop_notify_alert,
            &CMD_DESKTOP_NOTIFY_ALERT,
        ),
        (
            state.dn_hooked_id,
            "Tee hooked",
            &mut cfg.desktop_notify_hooked,
            &CMD_DESKTOP_NOTIFY_HOOKED,
        ),
        (
            state.dn_moved_id,
            "Position changed",
            &mut cfg.desktop_notify_moved,
            &CMD_DESKTOP_NOTIFY_MOVED,
        ),
        (
            state.dn_finish_id,
            "Local finish",
            &mut cfg.desktop_notify_finish,
            &CMD_DESKTOP_NOTIFY_FINISH,
        ),
        (
            state.dn_friend_join_id,
            "Friend joined",
            &mut cfg.desktop_notify_friend_join,
            &CMD_DESKTOP_NOTIFY_FRIEND_JOIN,
        ),
    ];
    for (id, label, value, cmd) in items {
        let row = next_row(&mut area);
        changed |= ext_checkbox(ui, host, id, &host.localize(label), value, &row, ROW_HEIGHT, cmd);
    }
    changed
}
