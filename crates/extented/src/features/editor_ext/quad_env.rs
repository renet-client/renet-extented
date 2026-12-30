//! Multi-quad alignment, 4-corner gradient coloring, and envelope curve preset generators.

use std::f32::consts::{PI, TAU};

use renet_game::vmath::{Vec2, clamp_f32, mix_f32};
use renet_graphics::ColorRgba;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum QuadAlignMode {
    Left,
    Right,
    Top,
    Bottom,
    CenterX,
    CenterY,
    DistributeH,
    DistributeV,
}

#[derive(Clone, Copy, Debug)]
pub struct QuadBounds {
    pub min_x: f32,
    pub max_x: f32,
    pub min_y: f32,
    pub max_y: f32,
}

impl QuadBounds {
    pub fn center_x(self) -> f32 {
        (self.min_x + self.max_x) * 0.5
    }
    pub fn center_y(self) -> f32 {
        (self.min_y + self.max_y) * 0.5
    }
}

/// Computes `(dx, dy)` translation deltas to align or distribute selected quads.
pub fn compute_quad_align_deltas(bounds: &[QuadBounds], mode: QuadAlignMode) -> Vec<(f32, f32)> {
    if bounds.len() < 2 {
        return vec![(0.0, 0.0); bounds.len()];
    }
    let min_x = bounds.iter().map(|b| b.min_x).fold(f32::INFINITY, f32::min);
    let max_x = bounds.iter().map(|b| b.max_x).fold(f32::NEG_INFINITY, f32::max);
    let min_y = bounds.iter().map(|b| b.min_y).fold(f32::INFINITY, f32::min);
    let max_y = bounds.iter().map(|b| b.max_y).fold(f32::NEG_INFINITY, f32::max);
    let mid_x = (min_x + max_x) * 0.5;
    let mid_y = (min_y + max_y) * 0.5;

    match mode {
        QuadAlignMode::Left => bounds.iter().map(|b| (min_x - b.min_x, 0.0)).collect(),
        QuadAlignMode::Right => bounds.iter().map(|b| (max_x - b.max_x, 0.0)).collect(),
        QuadAlignMode::Top => bounds.iter().map(|b| (0.0, min_y - b.min_y)).collect(),
        QuadAlignMode::Bottom => bounds.iter().map(|b| (0.0, max_y - b.max_y)).collect(),
        QuadAlignMode::CenterX => bounds.iter().map(|b| (mid_x - b.center_x(), 0.0)).collect(),
        QuadAlignMode::CenterY => bounds.iter().map(|b| (0.0, mid_y - b.center_y())).collect(),
        QuadAlignMode::DistributeH => {
            let mut order: Vec<usize> = (0..bounds.len()).collect();
            order.sort_by(|&a, &b| bounds[a].center_x().total_cmp(&bounds[b].center_x()));
            let first = bounds[order[0]].center_x();
            let last = bounds[*order.last().unwrap()].center_x();
            let mut deltas = vec![(0.0, 0.0); bounds.len()];
            let span = last - first;
            for (rank, &idx) in order.iter().enumerate() {
                let target_x = first + span * (rank as f32 / (bounds.len() - 1) as f32);
                deltas[idx] = (target_x - bounds[idx].center_x(), 0.0);
            }
            deltas
        }
        QuadAlignMode::DistributeV => {
            let mut order: Vec<usize> = (0..bounds.len()).collect();
            order.sort_by(|&a, &b| bounds[a].center_y().total_cmp(&bounds[b].center_y()));
            let first = bounds[order[0]].center_y();
            let last = bounds[*order.last().unwrap()].center_y();
            let mut deltas = vec![(0.0, 0.0); bounds.len()];
            let span = last - first;
            for (rank, &idx) in order.iter().enumerate() {
                let target_y = first + span * (rank as f32 / (bounds.len() - 1) as f32);
                deltas[idx] = (0.0, target_y - bounds[idx].center_y());
            }
            deltas
        }
    }
}

/// Evaluates linear or radial gradient across 4 quad corners.
pub fn compute_quad_gradient_colors(
    corners: [Vec2; 4],
    start: ColorRgba,
    end: ColorRgba,
    angle_deg: f32,
    radial: bool,
) -> [ColorRgba; 4] {
    let center = (corners[0] + corners[1] + corners[2] + corners[3]) * 0.25;
    let rad = angle_deg.to_radians();
    let dir = Vec2::new(rad.cos(), rad.sin());
    let mut t_vals = [0.0f32; 4];

    if radial {
        let max_r = corners
            .iter()
            .map(|p| {
                let d = *p - center;
                (d.x * d.x + d.y * d.y).sqrt()
            })
            .fold(1.0f32, f32::max);
        for (i, p) in corners.iter().enumerate() {
            let d = *p - center;
            t_vals[i] = clamp_f32((d.x * d.x + d.y * d.y).sqrt() / max_r, 0.0, 1.0);
        }
    } else {
        let projs: Vec<f32> = corners
            .iter()
            .map(|p| (p.x - center.x) * dir.x + (p.y - center.y) * dir.y)
            .collect();
        let min_p = projs.iter().copied().fold(f32::INFINITY, f32::min);
        let max_p = projs.iter().copied().fold(f32::NEG_INFINITY, f32::max);
        let span = (max_p - min_p).max(1.0);
        for i in 0..4 {
            t_vals[i] = clamp_f32((projs[i] - min_p) / span, 0.0, 1.0);
        }
    }

    t_vals.map(|t| {
        ColorRgba::new(
            mix_f32(start.r, end.r, t),
            mix_f32(start.g, end.g, t),
            mix_f32(start.b, end.b, t),
            mix_f32(start.a, end.a, t),
        )
    })
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EnvelopePresetKind {
    SineWave,
    Pulse,
    Pendulum,
    SmoothLoop,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct EnvelopePresetPoint {
    pub time_ms: i32,
    pub value: f32,
}

/// Generates smooth keyframe samples in normalized `[0, 1]` or symmetric `[-1, 1]` units.
pub fn generate_envelope_preset(
    kind: EnvelopePresetKind,
    duration_ms: i32,
    steps: usize,
) -> Vec<EnvelopePresetPoint> {
    let dur = duration_ms.clamp(100, 30_000);
    let count = steps.clamp(4, 64);
    let mut out = Vec::with_capacity(count + 1);
    for i in 0..=count {
        let u = i as f32 / count as f32;
        let t_ms = (u * dur as f32).round() as i32;
        let val = match kind {
            EnvelopePresetKind::SineWave => 0.5 + 0.5 * (u * TAU - PI * 0.5).sin(),
            EnvelopePresetKind::Pulse => (u * PI).sin().powi(2),
            EnvelopePresetKind::Pendulum => (u * TAU).sin(),
            EnvelopePresetKind::SmoothLoop => 0.5 - 0.5 * (u * TAU).cos(),
        };
        out.push(EnvelopePresetPoint {
            time_ms: t_ms,
            value: val,
        });
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn align_gradient_and_envelope_presets_work() {
        let bounds = vec![
            QuadBounds { min_x: 10.0, max_x: 30.0, min_y: 0.0, max_y: 20.0 },
            QuadBounds { min_x: 50.0, max_x: 90.0, min_y: 10.0, max_y: 40.0 },
        ];
        let deltas = compute_quad_align_deltas(&bounds, QuadAlignMode::Left);
        assert_eq!(deltas, vec![(0.0, 0.0), (-40.0, 0.0)]);

        let pts = generate_envelope_preset(EnvelopePresetKind::SmoothLoop, 2000, 8);
        assert_eq!(pts.first().unwrap().value, 0.0);
        assert!((pts[4].value - 1.0).abs() < 1e-4);
        assert!((pts.last().unwrap().value).abs() < 1e-4);
    }
}
