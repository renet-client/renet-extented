//! Improved AntiPing prediction smoothing based on directional uncertainty.

use renet_game::gamecore::CharacterCore;
use renet_game::vmath::{Vec2, clamp_f32, distance, dot, length, mix, normalize};

use crate::config::ExtentedConfig;

/// Per-client state used by the improved AntiPing smoothing algorithm.
#[derive(Clone, Debug, Default)]
pub struct ImprovedAntiPingClientState {
    pub regular_predicted: CharacterCore,
    pub prev_improved_pred_pos: Vec2,
    pub improved_pred_pos: Vec2,
    pub uncertainty: f32,
    pub valid: bool,
}

struct HistoryStats {
    min_pos: Vec2,
    max_pos: Vec2,
    trusted_dir: Vec2,
    history_distance: f32,
    trust_factor: f32,
}

/// Updates `state` for one remote client on a real prediction tick.
#[allow(clippy::too_many_arguments)]
pub fn update_improved_antiping_client(
    state: &mut ImprovedAntiPingClientState,
    prev_pred_world_pos: Vec2,
    pred_pos_ring: &[Vec2; 200],
    pred_tick_ring: &[i32; 200],
    game_tick: i32,
    pred_end_tick: i32,
    pred_time_ms: i32,
    tick_speed: i32,
    cfg: &ExtentedConfig,
) {
    let pred_pos = state.regular_predicted.pos;
    let Some(stats) = compute_history_stats(
        pred_pos,
        pred_pos_ring,
        pred_tick_ring,
        game_tick,
        pred_end_tick,
    ) else {
        state.prev_improved_pred_pos = prev_pred_world_pos;
        state.improved_pred_pos = pred_pos;
        return;
    };

    let server_pos = pred_pos_ring[game_tick.rem_euclid(200) as usize];
    let prev_server_pos = pred_pos_ring[(game_tick - 1).rem_euclid(200) as usize];
    let new_confidence = update_confidence(
        state,
        pred_pos - server_pos,
        prev_pred_world_pos - server_pos,
        pred_time_ms,
        tick_speed,
        cfg,
    );

    let pred_vector = pred_pos - server_pos;
    let confidence_pos = build_confidence_pos(
        server_pos,
        pred_vector,
        &stats,
        new_confidence,
        cfg.antiping_stable_direction != 0,
    );

    state.prev_improved_pred_pos = state.improved_pred_pos;
    state.improved_pred_pos = confidence_pos;
    if distance(server_pos, prev_server_pos) > 600.0
        || distance(state.prev_improved_pred_pos, state.improved_pred_pos) > 600.0
    {
        state.prev_improved_pred_pos = state.improved_pred_pos;
    }
    state.valid = true;
}

fn compute_history_stats(
    pred_pos: Vec2,
    pred_pos_ring: &[Vec2; 200],
    pred_tick_ring: &[i32; 200],
    game_tick: i32,
    pred_end_tick: i32,
) -> Option<HistoryStats> {
    if game_tick <= 0 {
        return None;
    }
    let idx_cur = game_tick.rem_euclid(200) as usize;
    let idx_prev = (game_tick - 1).rem_euclid(200) as usize;
    if pred_tick_ring[idx_cur] != game_tick || pred_tick_ring[idx_prev] != game_tick - 1 {
        return None;
    }

    let (min_pos, max_pos) = find_bounding_box(pred_pos_ring, pred_tick_ring, game_tick, pred_end_tick)?;
    let history_start = (game_tick - (pred_end_tick - game_tick)).max(1);
    let mut history_vec = Vec2::default();
    let mut history_distance = 0.0f32;
    let mut history_count = 0i32;

    for tick in history_start..=game_tick {
        let i_cur = tick.rem_euclid(200) as usize;
        let i_prev = (tick - 1).rem_euclid(200) as usize;
        if pred_tick_ring[i_cur] != tick || pred_tick_ring[i_prev] != tick - 1 {
            continue;
        }
        let dir_vec = pred_pos_ring[i_cur] - pred_pos_ring[i_prev];
        history_vec = history_vec + dir_vec;
        history_distance += length(dir_vec);
        history_count += 1;
    }
    if history_count == 0 {
        return None;
    }

    let avg_dir = normalize(history_vec / history_count as f32);
    let variance = compute_dir_variance(
        pred_pos_ring,
        pred_tick_ring,
        history_start,
        game_tick,
        avg_dir,
        history_count,
    );
    let server_pos = pred_pos_ring[idx_cur];
    let mut sigma = 1.5f32;
    if history_distance > 0.0 {
        let sigma_scale = length(pred_pos - server_pos) / history_distance;
        if sigma_scale > 0.0 {
            sigma /= sigma_scale;
        }
    }
    let trust_factor = (1.0 - variance.sqrt() / sigma).max(0.0);
    Some(HistoryStats {
        min_pos,
        max_pos,
        trusted_dir: avg_dir,
        history_distance,
        trust_factor,
    })
}

fn find_bounding_box(
    pred_pos_ring: &[Vec2; 200],
    pred_tick_ring: &[i32; 200],
    game_tick: i32,
    pred_end_tick: i32,
) -> Option<(Vec2, Vec2)> {
    let mut min_pos = Vec2::default();
    let mut max_pos = Vec2::default();
    let mut found = false;
    for tick in (game_tick - 1)..=pred_end_tick {
        let idx = tick.rem_euclid(200) as usize;
        if pred_tick_ring[idx] != tick {
            continue;
        }
        let pos = pred_pos_ring[idx];
        if !found {
            min_pos = pos;
            max_pos = pos;
            found = true;
        } else {
            max_pos.x = max_pos.x.max(pos.x);
            max_pos.y = max_pos.y.max(pos.y);
            min_pos.x = min_pos.x.min(pos.x);
            min_pos.y = min_pos.y.min(pos.y);
        }
    }
    found.then_some((min_pos, max_pos))
}

fn compute_dir_variance(
    pred_pos_ring: &[Vec2; 200],
    pred_tick_ring: &[i32; 200],
    history_start: i32,
    game_tick: i32,
    avg_dir: Vec2,
    history_count: i32,
) -> f32 {
    if length(avg_dir) <= 0.0 {
        return 0.0;
    }
    let mut variance = 0.0f32;
    for tick in history_start..=game_tick {
        let i_cur = tick.rem_euclid(200) as usize;
        let i_prev = (tick - 1).rem_euclid(200) as usize;
        if pred_tick_ring[i_cur] != tick || pred_tick_ring[i_prev] != tick - 1 {
            continue;
        }
        let dir_vec = pred_pos_ring[i_cur] - pred_pos_ring[i_prev];
        let diff = normalize(dir_vec) - avg_dir;
        variance += dot(diff, diff);
    }
    variance / history_count as f32
}

fn update_confidence(
    state: &mut ImprovedAntiPingClientState,
    pred_delta: Vec2,
    prev_delta: Vec2,
    pred_time_ms: i32,
    tick_speed: i32,
    cfg: &ExtentedConfig,
) -> f32 {
    let confidence = if pred_delta == Vec2::default() {
        1.0
    } else {
        dot(normalize(prev_delta), normalize(pred_delta))
            .max(0.0)
            .powf(4.0)
    };
    let uncertainty = 1.0 - confidence;
    let tick_duration = 1000.0 / tick_speed.max(1) as f32;
    let pred_time_scale = cfg.antiping_uncertainty_scale.max(25) as f32 / 100.0;
    let denom = (pred_time_ms.max(1) as f32) * pred_time_scale;
    let tick_size = tick_duration / denom;

    let min_confidence = if cfg.antiping_negative_buffer != 0 {
        -1.0
    } else {
        0.0
    };
    let new_confidence =
        clamp_f32((1.0 - state.uncertainty) - uncertainty + tick_size, min_confidence, 1.0);
    state.uncertainty = 1.0 - new_confidence;
    new_confidence.max(0.0)
}

fn build_confidence_pos(
    server_pos: Vec2,
    pred_vector: Vec2,
    stats: &HistoryStats,
    new_confidence: f32,
    stable_direction: bool,
) -> Vec2 {
    let forward = normalize(stats.trusted_dir);
    let dot_pf = dot(normalize(pred_vector), forward).max(0.0);
    let parallel = if dot_pf == 0.0 {
        Vec2::default()
    } else {
        forward * (dot_pf * length(pred_vector))
    };
    let perp = pred_vector - parallel;
    let trust = if stable_direction {
        stats.trust_factor
    } else {
        0.0
    };

    let mut vec = parallel * trust.max(new_confidence) + perp * new_confidence;
    if length(vec) > stats.history_distance {
        vec = mix(normalize(vec) * stats.history_distance, vec, new_confidence);
    }
    let pos = server_pos + vec;
    Vec2::new(
        clamp_f32(pos.x, stats.min_pos.x, stats.max_pos.x),
        clamp_f32(pos.y, stats.min_pos.y, stats.max_pos.y),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn straight_motion_keeps_high_confidence_inside_bounds() {
        let mut pred_pos = [Vec2::default(); 200];
        let mut pred_tick = [-1; 200];
        for t in 1..=20 {
            pred_pos[t as usize] = Vec2::new(t as f32 * 10.0, 100.0);
            pred_tick[t as usize] = t;
        }
        let mut st = ImprovedAntiPingClientState::default();
        st.regular_predicted.pos = Vec2::new(200.0, 100.0);
        st.improved_pred_pos = Vec2::new(190.0, 100.0);

        let cfg = ExtentedConfig::default();
        update_improved_antiping_client(
            &mut st,
            Vec2::new(190.0, 100.0),
            &pred_pos,
            &pred_tick,
            10,
            20,
            200,
            50,
            &cfg,
        );
        assert!(st.valid);
        assert!((st.improved_pred_pos.x - 200.0).abs() < 1e-3);
        assert!((st.improved_pred_pos.y - 100.0).abs() < 1e-3);
    }
}
