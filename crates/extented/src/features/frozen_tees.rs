//! Frozen teammates HUD display with horizontal and vertical layouts (`re_frozen_tees*`).

use renet_graphics::Corners;

use crate::config::ExtentedConfig;

pub const FROZEN_LAYOUT_HORIZONTAL: i32 = 0;
pub const FROZEN_LAYOUT_VERTICAL_LEFT: i32 = 1;
pub const FROZEN_LAYOUT_VERTICAL_RIGHT: i32 = 2;

pub const FROZEN_TEXT_OFF: i32 = 0;
pub const FROZEN_TEXT_ALIVE: i32 = 1;
pub const FROZEN_TEXT_FROZEN: i32 = 2;

#[derive(Clone, Copy, Debug)]
pub struct FrozenTeeEntry {
    pub client_id: usize,
    pub frozen: bool,
}

#[derive(Clone, Copy, Debug)]
pub struct FrozenTeeSlot {
    pub client_id: usize,
    pub frozen: bool,
    pub x: f32,
    pub y: f32,
}

#[derive(Clone, Debug)]
pub struct FrozenHudLayout {
    pub box_x: f32,
    pub box_y: f32,
    pub box_w: f32,
    pub box_h: f32,
    pub corners: i32,
    pub slots: Vec<FrozenTeeSlot>,
}

pub fn format_frozen_counter(mode: i32, num_in_team: usize, num_frozen: usize) -> Option<String> {
    match mode {
        FROZEN_TEXT_ALIVE => Some(format!(
            "{} / {}",
            num_in_team.saturating_sub(num_frozen),
            num_in_team
        )),
        FROZEN_TEXT_FROZEN => Some(format!("{num_frozen} / {num_in_team}")),
        _ => None,
    }
}

/// Computes background box and tee slot positions for horizontal or vertical layouts.
pub fn compute_frozen_tees_layout(
    cfg: &ExtentedConfig,
    hud_width: f32,
    hud_height: f32,
    show_fps_or_pred: bool,
    entries: &[FrozenTeeEntry],
) -> Option<FrozenHudLayout> {
    if cfg.frozen_tees == 0 || entries.is_empty() {
        return None;
    }

    let tee_size = cfg.frozen_tees_size.clamp(8, 27) as f32;
    let max_lines = cfg.frozen_tees_max_rows.clamp(1, 6) as usize;
    let total = entries.len();

    let (capacity_per_line, is_vertical, right_side) = match cfg.frozen_tees_layout.clamp(0, 2) {
        FROZEN_LAYOUT_VERTICAL_LEFT => (
            ((hud_height * 0.55) / tee_size).floor().max(1.0) as usize,
            true,
            false,
        ),
        FROZEN_LAYOUT_VERTICAL_RIGHT => (
            ((hud_height * 0.55) / tee_size).floor().max(1.0) as usize,
            true,
            true,
        ),
        _ => {
            let factor = if show_fps_or_pred { 8.3 } else { 9.5 };
            let aspect = (hud_width / hud_height.max(1.0)).max(1.0);
            (
                (factor * aspect * 13.0 / tee_size).floor().max(1.0) as usize,
                false,
                false,
            )
        }
    };

    let max_displayed = capacity_per_line * max_lines;
    let overflow = total > max_displayed;

    // On overflow, prioritize displaying unfrozen tees first (matching TClient)
    let mut ordered: Vec<FrozenTeeEntry> = Vec::with_capacity(total.min(max_displayed));
    if overflow {
        for &e in entries {
            if !e.frozen && ordered.len() < max_displayed {
                ordered.push(e);
            }
        }
        for &e in entries {
            if e.frozen && ordered.len() < max_displayed {
                ordered.push(e);
            }
        }
    } else {
        ordered.extend_from_slice(entries);
    }

    let displayed = ordered.len();
    let lines_used = max_lines.min(displayed.div_ceil(capacity_per_line));
    let items_in_first = displayed.min(capacity_per_line);

    let mut slots = Vec::with_capacity(displayed);
    if !is_vertical {
        let aspect = hud_width / hud_height.max(1.0);
        let start_x = hud_width * 0.5 + 38.0 * aspect / 1.78;
        let box_x = start_x - tee_size * 0.5;
        let box_y = 0.0;
        let box_w = tee_size * items_in_first as f32;
        let box_h = tee_size + 3.0 + (lines_used.saturating_sub(1) as f32) * tee_size;

        for (idx, entry) in ordered.into_iter().enumerate() {
            let row = idx / capacity_per_line;
            let col = idx % capacity_per_line;
            slots.push(FrozenTeeSlot {
                client_id: entry.client_id,
                frozen: entry.frozen,
                x: start_x + col as f32 * tee_size,
                y: tee_size * 0.7 + row as f32 * tee_size,
            });
        }
        Some(FrozenHudLayout {
            box_x,
            box_y,
            box_w,
            box_h,
            corners: Corners::B,
            slots,
        })
    } else {
        let pad_y = 3.0;
        let box_w = tee_size * lines_used as f32 + 4.0;
        let box_h = tee_size * items_in_first as f32 + pad_y * 2.0;
        let box_y = (hud_height - box_h) * 0.38;
        let box_x = if right_side { hud_width - box_w } else { 0.0 };
        let corners = if right_side { Corners::L } else { Corners::R };

        for (idx, entry) in ordered.into_iter().enumerate() {
            let col = idx / capacity_per_line;
            let row = idx % capacity_per_line;
            let x = if right_side {
                hud_width - 2.0 - tee_size * 0.5 - col as f32 * tee_size
            } else {
                2.0 + tee_size * 0.5 + col as f32 * tee_size
            };
            let y = box_y + pad_y + tee_size * 0.6 + row as f32 * tee_size;
            slots.push(FrozenTeeSlot {
                client_id: entry.client_id,
                frozen: entry.frozen,
                x,
                y,
            });
        }
        Some(FrozenHudLayout {
            box_x,
            box_y,
            box_w,
            box_h,
            corners,
            slots,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn horizontal_and_vertical_layouts_place_slots_in_bounds() {
        let entries = vec![
            FrozenTeeEntry {
                client_id: 0,
                frozen: false,
            },
            FrozenTeeEntry {
                client_id: 1,
                frozen: true,
            },
            FrozenTeeEntry {
                client_id: 2,
                frozen: true,
            },
        ];

        let mut cfg = ExtentedConfig::default();
        cfg.frozen_tees = 1;
        let horiz = compute_frozen_tees_layout(&cfg, 533.0, 300.0, false, &entries).unwrap();
        assert_eq!(horiz.slots.len(), 3);
        assert!(horiz.slots[1].x > horiz.slots[0].x);
        assert_eq!(horiz.corners, Corners::B);

        cfg.frozen_tees_layout = FROZEN_LAYOUT_VERTICAL_LEFT;
        let vert_l = compute_frozen_tees_layout(&cfg, 533.0, 300.0, false, &entries).unwrap();
        assert_eq!(vert_l.box_x, 0.0);
        assert!(vert_l.slots[1].y > vert_l.slots[0].y);
        assert_eq!(vert_l.corners, Corners::R);

        cfg.frozen_tees_layout = FROZEN_LAYOUT_VERTICAL_RIGHT;
        let vert_r = compute_frozen_tees_layout(&cfg, 533.0, 300.0, false, &entries).unwrap();
        assert!((vert_r.box_x + vert_r.box_w - 533.0).abs() < 1e-4);
        assert_eq!(vert_r.corners, Corners::L);
    }

    #[test]
    fn counter_formats_alive_and_frozen() {
        assert_eq!(format_frozen_counter(FROZEN_TEXT_OFF, 5, 2), None);
        assert_eq!(
            format_frozen_counter(FROZEN_TEXT_ALIVE, 5, 2).as_deref(),
            Some("3 / 5")
        );
        assert_eq!(
            format_frozen_counter(FROZEN_TEXT_FROZEN, 5, 2).as_deref(),
            Some("2 / 5")
        );
    }
}
