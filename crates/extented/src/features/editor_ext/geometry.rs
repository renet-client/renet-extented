//! Tile geometry rasterizers (Line, Rect, Circle, Bucket Fill), live Mirror X/Y, and Number Shift.

use std::collections::{HashSet, VecDeque};

use renet_map::mapitems::{
    SwitchTile, TeleTile, Tile, TuneTile, is_switch_tile_number_used, is_tele_tile_number_used_any,
    is_valid_tune_tile,
};

const MAX_FILL_CELLS: usize = 8192;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum BrushGeomTool {
    #[default]
    Normal,
    Line,
    RectOutline,
    RectFill,
    Circle,
    BucketFill,
}

impl BrushGeomTool {
    pub fn label(self) -> &'static str {
        match self {
            Self::Normal => "Brush",
            Self::Line => "Line",
            Self::RectOutline => "Rect",
            Self::RectFill => "Fill Rect",
            Self::Circle => "Circle",
            Self::BucketFill => "Bucket",
        }
    }
}

/// Snap endpoint to nearest 45-degree axis when `snap_45` is true.
pub fn snap_line_endpoint(start: (i32, i32), end: (i32, i32), snap_45: bool) -> (i32, i32) {
    if !snap_45 {
        return end;
    }
    let dx = (end.0 - start.0) as f32;
    let dy = (end.1 - start.1) as f32;
    let len = (dx * dx + dy * dy).sqrt();
    if len < 0.5 {
        return end;
    }
    let step = std::f32::consts::FRAC_PI_4;
    let ang = (dy.atan2(dx) / step).round() * step;
    (
        start.0 + (ang.cos() * len).round() as i32,
        start.1 + (ang.sin() * len).round() as i32,
    )
}

/// Bresenham integer line rasterizer between two tile positions.
pub fn rasterize_line(a: (i32, i32), b: (i32, i32)) -> Vec<(i32, i32)> {
    let mut out = Vec::new();
    let (mut x0, mut y0) = a;
    let (x1, y1) = b;
    let dx = (x1 - x0).abs();
    let sx = if x0 < x1 { 1 } else { -1 };
    let dy = -(y1 - y0).abs();
    let sy = if y0 < y1 { 1 } else { -1 };
    let mut err = dx + dy;
    loop {
        out.push((x0, y0));
        if x0 == x1 && y0 == y1 {
            break;
        }
        let e2 = 2 * err;
        if e2 >= dy {
            err += dy;
            x0 += sx;
        }
        if e2 <= dx {
            err += dx;
            y0 += sy;
        }
    }
    out
}

/// Rectangle rasterizer (filled or 1-tile outline).
pub fn rasterize_rect(a: (i32, i32), b: (i32, i32), filled: bool) -> Vec<(i32, i32)> {
    let min_x = a.0.min(b.0);
    let max_x = a.0.max(b.0);
    let min_y = a.1.min(b.1);
    let max_y = a.1.max(b.1);
    let mut out = Vec::new();
    for y in min_y..=max_y {
        for x in min_x..=max_x {
            if filled || x == min_x || x == max_x || y == min_y || y == max_y {
                out.push((x, y));
            }
        }
    }
    out
}

/// Symmetric midpoint circle rasterizer centered at `center` passing through `edge`.
pub fn rasterize_circle(center: (i32, i32), edge: (i32, i32), filled: bool) -> Vec<(i32, i32)> {
    let dx = edge.0 - center.0;
    let dy = edge.1 - center.1;
    let r = ((dx * dx + dy * dy) as f32).sqrt().round() as i32;
    if r <= 0 {
        return vec![center];
    }
    let mut set = HashSet::new();
    let r_sq = (r as f32 + 0.35).powi(2);
    let r_in_sq = (r as f32 - 0.65).max(0.0).powi(2);
    for oy in -r..=r {
        for ox in -r..=r {
            let d2 = (ox * ox + oy * oy) as f32;
            if d2 <= r_sq && (filled || d2 >= r_in_sq) {
                set.insert((center.0 + ox, center.1 + oy));
            }
        }
    }
    set.into_iter().collect()
}

/// Bounded 4-connected BFS flood fill starting at `start`.
pub fn flood_fill_tiles<F>(width: i32, height: i32, start: (i32, i32), mut matches: F) -> Vec<(i32, i32)>
where
    F: FnMut(i32, i32) -> bool,
{
    if start.0 < 0 || start.0 >= width || start.1 < 0 || start.1 >= height {
        return Vec::new();
    }
    if !matches(start.0, start.1) {
        return Vec::new();
    }
    let mut visited = HashSet::new();
    let mut queue = VecDeque::new();
    let mut out = Vec::new();
    visited.insert(start);
    queue.push_back(start);

    while let Some((x, y)) = queue.pop_front() {
        out.push((x, y));
        if out.len() >= MAX_FILL_CELLS {
            break;
        }
        for (nx, ny) in [(x + 1, y), (x - 1, y), (x, y + 1), (x, y - 1)] {
            if nx >= 0
                && nx < width
                && ny >= 0
                && ny < height
                && !visited.contains(&(nx, ny))
                && matches(nx, ny)
            {
                visited.insert((nx, ny));
                queue.push_back((nx, ny));
            }
        }
    }
    out
}

/// Computes mirrored tile coordinates around optional layer/map center.
pub fn expand_mirrored_coords(
    coords: &[(i32, i32)],
    width: i32,
    height: i32,
    mirror_x: bool,
    mirror_y: bool,
) -> Vec<(i32, i32)> {
    let mut out = Vec::with_capacity(coords.len() * (1 + usize::from(mirror_x) + usize::from(mirror_y)));
    let mut seen = HashSet::new();
    for &(x, y) in coords {
        let mut pts = vec![(x, y)];
        if mirror_x {
            pts.push((width - 1 - x, y));
        }
        if mirror_y {
            let cur_len = pts.len();
            for i in 0..cur_len {
                pts.push((pts[i].0, height - 1 - pts[i].1));
            }
        }
        for p in pts {
            if p.0 >= 0 && p.0 < width && p.1 >= 0 && p.1 < height && seen.insert(p) {
                out.push(p);
            }
        }
    }
    out
}

/// Counts and replaces tile index occurrences inside a standard tile slice.
pub fn replace_tile_indices(tiles: &mut [Tile], from_index: u8, to_index: u8) -> usize {
    let mut count = 0usize;
    for t in tiles.iter_mut() {
        if t.index == from_index {
            t.index = to_index;
            count += 1;
        }
    }
    count
}

/// Shifts special tile numbers within `[min_num, max_num]` by `delta` (`1..=255`).
pub fn shift_tele_numbers(
    tiles: &mut [TeleTile],
    min_num: u8,
    max_num: u8,
    delta: i32,
) -> usize {
    let mut count = 0usize;
    for t in tiles.iter_mut() {
        if is_tele_tile_number_used_any(t.type_ as i32)
            && t.number >= min_num
            && t.number <= max_num
            && t.number > 0
        {
            t.number = (t.number as i32 + delta).clamp(1, 255) as u8;
            count += 1;
        }
    }
    count
}

/// Shifts switch tile numbers within `[min_num, max_num]` by `delta` (`1..=255`).
pub fn shift_switch_numbers(
    tiles: &mut [SwitchTile],
    min_num: u8,
    max_num: u8,
    delta: i32,
) -> usize {
    let mut count = 0usize;
    for t in tiles.iter_mut() {
        if is_switch_tile_number_used(t.type_ as i32)
            && t.number >= min_num
            && t.number <= max_num
            && t.number > 0
        {
            t.number = (t.number as i32 + delta).clamp(1, 255) as u8;
            count += 1;
        }
    }
    count
}

/// Shifts tune tile zone numbers within `[min_num, max_num]` by `delta` (`1..=255`).
pub fn shift_tune_numbers(
    tiles: &mut [TuneTile],
    min_num: u8,
    max_num: u8,
    delta: i32,
) -> usize {
    let mut count = 0usize;
    for t in tiles.iter_mut() {
        if is_valid_tune_tile(t.type_ as i32)
            && t.number >= min_num
            && t.number <= max_num
            && t.number > 0
        {
            t.number = (t.number as i32 + delta).clamp(1, 255) as u8;
            count += 1;
        }
    }
    count
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn line_rect_mirror_and_number_shift_work() {
        let line = rasterize_line((0, 0), (3, 3));
        assert_eq!(line, vec![(0, 0), (1, 1), (2, 2), (3, 3)]);

        let outline = rasterize_rect((1, 1), (3, 3), false);
        assert_eq!(outline.len(), 8);

        let mirrored = expand_mirrored_coords(&[(0, 1)], 10, 10, true, false);
        assert_eq!(mirrored, vec![(0, 1), (9, 1)]);

        let mut tele = vec![TeleTile { number: 5, type_: 26 }];
        assert_eq!(shift_tele_numbers(&mut tele, 1, 50, 10), 1);
        assert_eq!(tele[0].number, 15);
    }
}
