//! Top-right notification center domain, trackers, and HUD renderer.

mod domain;
mod render;

pub use domain::{
    DEFAULT_NOTIFY_BG_COLOR, DEFAULT_NOTIFY_TEXT_COLOR, FriendPresenceEvent, FriendPresenceTracker,
    KillNotificationRoute, LastAliveTracker, NOTIFY_ANIM_FADE, NOTIFY_ANIM_OFF,
    NOTIFY_ANIM_POP_SLIDE, NOTIFY_ANIM_SLIDE_FADE, NotificationCategory, NotificationCenter,
    NotificationIcon, NotificationItem, NotificationOccupiedRect, NotificationRequest,
    NotificationTee, NotificationVisual, PauseMoveTracker, PauseMovedTracker,
    TrackedClientSnapshot, notifications_override_finish,
    notifications_override_friend_death, notifications_override_kill, route_kill_notification,
};
pub use render::{NotificationRenderHost, render_notifications};
