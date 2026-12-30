//! Frozen hammer-hold indicator logic and frozen tee skin filters.

use renet_graphics::ColorRgba;

use super::info_panel::unpack_hsla_color;

pub const FROZEN_HAMMER_SCOPE_ALL: i32 = 0;
pub const FROZEN_HAMMER_SCOPE_TEAMMATES: i32 = 1;
pub const FROZEN_HAMMER_SCOPE_OWN: i32 = 2;

pub const FROZEN_FILTER_OFF: i32 = 0;
pub const FROZEN_FILTER_DARKEN: i32 = 1;
pub const FROZEN_FILTER_ICE: i32 = 2;
pub const FROZEN_FILTER_DESATURATE: i32 = 3;
pub const FROZEN_FILTER_PULSE: i32 = 4;

const WEAPON_HAMMER_ID: i32 = 0;
const WEAPON_NINJA_ID: i32 = 5;

/// Resolves which weapon to display on a frozen tee when showing selected weapons.
pub fn resolve_frozen_selected_weapon(
    wanted_weapon: i32,
    active_weapon: i32,
    last_unfrozen_weapon: i32,
) -> i32 {
    if wanted_weapon > 0 {
        return (wanted_weapon - 1).clamp(WEAPON_HAMMER_ID, WEAPON_NINJA_ID);
    }
    if (WEAPON_HAMMER_ID..WEAPON_NINJA_ID).contains(&active_weapon) {
        return active_weapon;
    }
    if (WEAPON_HAMMER_ID..WEAPON_NINJA_ID).contains(&last_unfrozen_weapon) {
        return last_unfrozen_weapon;
    }
    WEAPON_HAMMER_ID
}

/// Returns true when a frozen player's input shows a held hammer attack within `scope`.
pub fn should_show_frozen_hammer_icon(
    scope: i32,
    is_local_or_dummy: bool,
    same_team: bool,
    frozen: bool,
    wanted_weapon: i32,
    active_or_last_weapon: i32,
    fire: i32,
) -> bool {
    if !frozen || (fire & 1) == 0 {
        return false;
    }
    let scope_ok = match scope {
        FROZEN_HAMMER_SCOPE_OWN => is_local_or_dummy,
        FROZEN_HAMMER_SCOPE_TEAMMATES => same_team || is_local_or_dummy,
        _ => true,
    };
    if !scope_ok {
        return false;
    }
    wanted_weapon == WEAPON_HAMMER_ID + 1
        || (wanted_weapon <= 0 && active_or_last_weapon == WEAPON_HAMMER_ID)
}

/// Applies the configured visual freeze filter to a tee skin color.
pub fn apply_frozen_skin_filter(
    base: ColorRgba,
    filter: i32,
    intensity_pct: i32,
    tint_packed: u32,
    time_s: f32,
) -> ColorRgba {
    let s = intensity_pct.clamp(0, 100) as f32 / 100.0;
    if s <= 0.0 || filter == FROZEN_FILTER_OFF {
        return base;
    }
    let lerp = |a: f32, b: f32, t: f32| a + (b - a) * t;
    let tint = unpack_hsla_color(tint_packed, 1.0);
    match filter {
        FROZEN_FILTER_DARKEN => {
            let factor = 1.0 - 0.68 * s;
            ColorRgba::new(base.r * factor, base.g * factor, base.b * factor, base.a)
        }
        FROZEN_FILTER_ICE => {
            let target_r = (base.r * 0.55 + tint.r * 0.45).min(1.0);
            let target_g = (base.g * 0.55 + tint.g * 0.45).min(1.0);
            let target_b = (base.b * 0.55 + tint.b * 0.45).min(1.0);
            ColorRgba::new(
                lerp(base.r, target_r, s),
                lerp(base.g, target_g, s),
                lerp(base.b, target_b, s),
                base.a,
            )
        }
        FROZEN_FILTER_DESATURATE => {
            let lum = 0.299 * base.r + 0.587 * base.g + 0.114 * base.b;
            let desat_r = lum * 0.72;
            let desat_g = lum * 0.80;
            let desat_b = lum * 0.92;
            ColorRgba::new(
                lerp(base.r, desat_r, s),
                lerp(base.g, desat_g, s),
                lerp(base.b, desat_b, s),
                base.a,
            )
        }
        FROZEN_FILTER_PULSE => {
            let wave = 0.5 + 0.5 * (time_s * 4.0).sin();
            let mix_amt = s * (0.35 + 0.65 * wave);
            let target_r = (base.r * 0.45 + tint.r * 0.55).min(1.0);
            let target_g = (base.g * 0.45 + tint.g * 0.55).min(1.0);
            let target_b = (base.b * 0.45 + tint.b * 0.55).min(1.0);
            ColorRgba::new(
                lerp(base.r, target_r, mix_amt),
                lerp(base.g, target_g, mix_amt),
                lerp(base.b, target_b, mix_amt),
                base.a,
            )
        }
        _ => base,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn frozen_hammer_icon_detects_held_fire_with_hammer_and_scope() {
        assert!(should_show_frozen_hammer_icon(
            FROZEN_HAMMER_SCOPE_OWN,
            true,
            true,
            true,
            1,
            2,
            1
        ));
        // switched before freeze: wanted_weapon == 0, fallback active_or_last_weapon == 0 (hammer)
        assert!(should_show_frozen_hammer_icon(
            FROZEN_HAMMER_SCOPE_TEAMMATES,
            false,
            true,
            true,
            0,
            0,
            3
        ));
        // gun held while frozen -> false
        assert!(!should_show_frozen_hammer_icon(
            FROZEN_HAMMER_SCOPE_ALL,
            true,
            true,
            true,
            2,
            0,
            1
        ));
        // not frozen -> false
        assert!(!should_show_frozen_hammer_icon(
            FROZEN_HAMMER_SCOPE_ALL,
            true,
            true,
            false,
            1,
            0,
            1
        ));
        // own-only excludes others
        assert!(!should_show_frozen_hammer_icon(
            FROZEN_HAMMER_SCOPE_OWN,
            false,
            true,
            true,
            1,
            0,
            1
        ));
    }

    #[test]
    fn frozen_skin_filters_preserve_alpha_and_darken_or_tint() {
        let white = ColorRgba::new(1.0, 1.0, 1.0, 0.85);
        assert_eq!(
            apply_frozen_skin_filter(white, FROZEN_FILTER_OFF, 80, 0, 0.0),
            white
        );
        let dark = apply_frozen_skin_filter(white, FROZEN_FILTER_DARKEN, 100, 0, 0.0);
        assert!((dark.a - 0.85).abs() < 1e-5);
        assert!(dark.r < 0.4);

        let ice = apply_frozen_skin_filter(
            ColorRgba::new(1.0, 0.2, 0.2, 1.0),
            FROZEN_FILTER_ICE,
            100,
            crate::config::DEFAULT_FROZEN_SKIN_COLOR,
            0.0,
        );
        assert!(ice.b > 0.3 && ice.g > 0.2);

        let desat = apply_frozen_skin_filter(
            ColorRgba::new(1.0, 0.0, 0.0, 1.0),
            FROZEN_FILTER_DESATURATE,
            100,
            0,
            0.0,
        );
        assert!(desat.b >= desat.r);
    }

    #[test]
    fn resolves_frozen_selected_weapon_with_wanted_and_fallback() {
        assert_eq!(resolve_frozen_selected_weapon(2, 0, 0), 1);
        assert_eq!(resolve_frozen_selected_weapon(0, 3, 0), 3);
        assert_eq!(resolve_frozen_selected_weapon(0, WEAPON_NINJA_ID, 4), 4);
        assert_eq!(resolve_frozen_selected_weapon(0, -1, -1), 0);
    }
}
