//! World-space background drawing at cursor (`+re_bg_draw`, `+re_bg_draw_erase`, `re_bg_draw_clear`).

use std::collections::VecDeque;

use renet_game::vmath::{Vec2, distance, normalize};
use renet_graphics::{ColorRgba, FreeformItem, Graphics};

use super::info_panel::unpack_hsla_color;
use crate::config::ExtentedConfig;

const MAX_POINTS_PER_STROKE: usize = 512;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum CursorDrawMode {
    #[default]
    None,
    Draw,
    Erase,
}

#[derive(Clone, Copy, Debug)]
struct StrokePoint {
    pos: Vec2,
    width: f32,
    color: ColorRgba,
}

#[derive(Clone, Debug)]
struct CursorStroke {
    points: Vec<StrokePoint>,
    age: f32,
    active: bool,
    min: Vec2,
    max: Vec2,
}

impl CursorStroke {
    fn new(start: StrokePoint) -> Self {
        let r = start.width;
        Self {
            points: vec![start],
            age: 0.0,
            active: true,
            min: Vec2::new(start.pos.x - r, start.pos.y - r),
            max: Vec2::new(start.pos.x + r, start.pos.y + r),
        }
    }

    fn push_point(&mut self, pt: StrokePoint) {
        if !self.active {
            return;
        }
        if self.points.len() >= MAX_POINTS_PER_STROKE {
            self.active = false;
            return;
        }
        if self.points.len() >= 2 {
            let last = self.points[self.points.len() - 1].pos;
            let prev = self.points[self.points.len() - 2].pos;
            if distance(prev, last) < pt.width * 0.75 {
                if let Some(slot) = self.points.last_mut() {
                    *slot = pt;
                }
                self.extend_bounds(pt);
                return;
            }
        }
        self.points.push(pt);
        self.extend_bounds(pt);
    }

    fn extend_bounds(&mut self, pt: StrokePoint) {
        let r = pt.width;
        self.min.x = self.min.x.min(pt.pos.x - r);
        self.min.y = self.min.y.min(pt.pos.y - r);
        self.max.x = self.max.x.max(pt.pos.x + r);
        self.max.y = self.max.y.max(pt.pos.y + r);
    }

    fn intersects_point(&self, pos: Vec2, radius: f32) -> bool {
        if self.points.is_empty() {
            return false;
        }
        if self.points.len() == 1 {
            return distance(self.points[0].pos, pos) < self.points[0].width + radius;
        }
        for pair in self.points.windows(2) {
            if point_to_segment_dist(pos, pair[0].pos, pair[1].pos) < radius + pair[1].width {
                return true;
            }
        }
        false
    }

    fn intersects_segment(&self, a: Vec2, b: Vec2) -> bool {
        if self.points.is_empty() {
            return false;
        }
        if self.points.len() == 1 {
            return point_to_segment_dist(self.points[0].pos, a, b) < self.points[0].width;
        }
        for pair in self.points.windows(2) {
            if segments_intersect(a, b, pair[0].pos, pair[1].pos) {
                return true;
            }
        }
        false
    }
}

/// Manages active cursor strokes, erasing, and fade-out rendering.
#[derive(Clone, Debug, Default)]
pub struct CursorDrawState {
    input_modes: [CursorDrawMode; 2],
    active_strokes: [Option<usize>; 2],
    last_erase_pos: [Option<Vec2>; 2],
    strokes: VecDeque<CursorStroke>,
}

impl CursorDrawState {
    pub fn reset(&mut self) {
        self.input_modes = [CursorDrawMode::None; 2];
        self.active_strokes = [None; 2];
        self.last_erase_pos = [None; 2];
        self.strokes.clear();
    }

    pub fn set_input_mode(&mut self, dummy: usize, mode: CursorDrawMode, pressed: bool) {
        let slot = dummy.min(1);
        if pressed {
            self.input_modes[slot] = mode;
        } else if self.input_modes[slot] == mode {
            self.input_modes[slot] = CursorDrawMode::None;
        }
    }

    pub fn stroke_count(&self) -> usize {
        self.strokes.len()
    }

    pub fn step_and_render(
        &mut self,
        gfx: &mut Graphics,
        cfg: &ExtentedConfig,
        dt: f32,
        cursor_world_pos: [Vec2; 2],
        zoom: f32,
    ) {
        let width = (cfg.bg_draw_width.clamp(1, 50) as f32) * zoom.max(0.1);
        let color = unpack_hsla_color(cfg.bg_draw_color, 1.0);
        let max_items = cfg.bg_draw_max_items.clamp(0, 2048) as usize;

        for slot in 0..2 {
            let pos = cursor_world_pos[slot];
            match self.input_modes[slot] {
                CursorDrawMode::Draw => {
                    let pt = StrokePoint { pos, width, color };
                    if let Some(idx) = self.active_strokes[slot]
                        && let Some(stroke) = self.strokes.get_mut(idx)
                    {
                        stroke.push_point(pt);
                    } else if max_items > 0 {
                        self.trim_for(1, max_items);
                        self.strokes.push_back(CursorStroke::new(pt));
                        self.active_strokes[slot] = Some(self.strokes.len() - 1);
                    }
                    self.last_erase_pos[slot] = None;
                }
                CursorDrawMode::Erase => {
                    self.finish_active(slot);
                    let prev = self.last_erase_pos[slot];
                    self.erase_at(prev, pos);
                    self.last_erase_pos[slot] = Some(pos);
                }
                CursorDrawMode::None => {
                    self.finish_active(slot);
                    self.last_erase_pos[slot] = None;
                }
            }
        }

        self.trim_for(0, max_items);

        let fade_secs = cfg.bg_draw_fade_time.clamp(0, 600) as f32;
        let screen = gfx.screen();
        let dt = dt.max(0.0);

        gfx.texture_clear();
        for (idx, stroke) in self.strokes.iter_mut().enumerate() {
            let is_active = self.active_strokes.contains(&Some(idx));
            if is_active {
                stroke.age = 0.0;
            } else {
                stroke.age += dt;
            }

            let fade_alpha = if fade_secs > 0.0 {
                let remaining = fade_secs - stroke.age;
                if remaining <= 0.0 {
                    continue;
                }
                // smooth 1-second fade out before removal
                (remaining / 1.0f32.min(fade_secs)).clamp(0.0, 1.0)
            } else {
                1.0
            };

            if stroke.max.x < screen.top_left.x
                || stroke.min.x > screen.bottom_right.x
                || stroke.max.y < screen.top_left.y
                || stroke.min.y > screen.bottom_right.y
            {
                continue;
            }
            render_stroke(gfx, stroke, fade_alpha);
        }

        if fade_secs > 0.0 {
            let mut removed = false;
            self.strokes.retain(|s| {
                let keep = s.active || s.age < fade_secs;
                if !keep {
                    removed = true;
                }
                keep
            });
            if removed {
                self.active_strokes = [None; 2];
            }
        }
    }

    fn finish_active(&mut self, slot: usize) {
        if let Some(idx) = self.active_strokes[slot].take()
            && let Some(stroke) = self.strokes.get_mut(idx)
        {
            stroke.active = false;
        }
    }

    fn trim_for(&mut self, incoming: usize, max_items: usize) {
        if max_items == 0 || incoming >= max_items {
            self.strokes.clear();
            self.active_strokes = [None; 2];
            return;
        }
        while self.strokes.len() + incoming > max_items {
            self.strokes.pop_front();
            for active in &mut self.active_strokes {
                *active = active.and_then(|idx| idx.checked_sub(1));
            }
        }
    }

    fn erase_at(&mut self, prev: Option<Vec2>, cur: Vec2) {
        let mut idx = 0;
        while idx < self.strokes.len() {
            let hit = match prev {
                Some(p) => self.strokes[idx].intersects_segment(p, cur),
                None => self.strokes[idx].intersects_point(cur, 4.0),
            };
            if hit {
                self.strokes.remove(idx);
                for active in &mut self.active_strokes {
                    *active = match *active {
                        Some(a) if a == idx => None,
                        Some(a) if a > idx => Some(a - 1),
                        other => other,
                    };
                }
            } else {
                idx += 1;
            }
        }
    }
}

fn render_stroke(gfx: &mut Graphics, stroke: &CursorStroke, fade_alpha: f32) {
    if stroke.points.is_empty() {
        return;
    }
    gfx.quads_begin();
    if stroke.points.len() == 1 {
        let p = stroke.points[0];
        let mut col = p.color;
        col.a *= fade_alpha;
        gfx.set_color(col);
        gfx.draw_circle(p.pos.x, p.pos.y, p.width * 0.5, 16);
        gfx.quads_end();
        return;
    }

    for pair in stroke.points.windows(2) {
        let a = pair[0];
        let b = pair[1];
        let dir = normalize(b.pos - a.pos);
        let perp = Vec2::new(-dir.y, dir.x);
        let ra = a.width * 0.5;
        let rb = b.width * 0.5;
        let mut ca = a.color;
        let mut cb = b.color;
        ca.a *= fade_alpha;
        cb.a *= fade_alpha;

        let p0 = b.pos + perp * rb;
        let p1 = b.pos - perp * rb;
        let p2 = a.pos + perp * ra;
        let p3 = a.pos - perp * ra;
        gfx.set_color4(cb, cb, ca, ca);
        gfx.quads_draw_freeform(&[FreeformItem::new(
            p0.x, p0.y, p1.x, p1.y, p2.x, p2.y, p3.x, p3.y,
        )]);
        gfx.set_color(cb);
        gfx.draw_circle(b.pos.x, b.pos.y, rb, 12);
    }
    let first = stroke.points[0];
    let mut c0 = first.color;
    c0.a *= fade_alpha;
    gfx.set_color(c0);
    gfx.draw_circle(first.pos.x, first.pos.y, first.width * 0.5, 12);
    gfx.quads_end();
}

fn point_to_segment_dist(p: Vec2, a: Vec2, b: Vec2) -> f32 {
    let ab = b - a;
    let len_sq = ab.x * ab.x + ab.y * ab.y;
    if len_sq <= 1e-6 {
        return distance(p, a);
    }
    let t = (((p.x - a.x) * ab.x + (p.y - a.y) * ab.y) / len_sq).clamp(0.0, 1.0);
    let proj = Vec2::new(a.x + ab.x * t, a.y + ab.y * t);
    distance(p, proj)
}

fn segments_intersect(a: Vec2, b: Vec2, c: Vec2, d: Vec2) -> bool {
    let r = b - a;
    let s = d - c;
    let denom = r.x * s.y - r.y * s.x;
    if denom.abs() <= 1e-6 {
        return false;
    }
    let ac = c - a;
    let t = (ac.x * s.y - ac.y * s.x) / denom;
    let u = (ac.x * r.y - ac.y * r.x) / denom;
    (0.0..=1.0).contains(&t) && (0.0..=1.0).contains(&u)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cursor_stroke_erase_and_bounds_work() {
        let mut state = CursorDrawState::default();
        let pt = StrokePoint {
            pos: Vec2::new(100.0, 100.0),
            width: 10.0,
            color: ColorRgba::new(1.0, 0.0, 0.0, 1.0),
        };
        let mut stroke = CursorStroke::new(pt);
        stroke.push_point(StrokePoint {
            pos: Vec2::new(150.0, 100.0),
            ..pt
        });
        stroke.active = false;
        state.strokes.push_back(stroke);
        assert_eq!(state.stroke_count(), 1);

        state.erase_at(
            Some(Vec2::new(125.0, 80.0)),
            Vec2::new(125.0, 120.0),
        );
        assert_eq!(state.stroke_count(), 0);
    }
}
