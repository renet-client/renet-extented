//! Collects Teleporter and Switch tile link arrows for editor canvas visualization.

use std::collections::HashMap;

use renet_map::mapitems::{
    SwitchTile, TILE_SWITCHCLOSE, TILE_SWITCHOPEN, TILE_SWITCHTIMEDCLOSE, TILE_SWITCHTIMEDOPEN,
    TILE_TELECHECK, TILE_TELECHECKIN, TILE_TELECHECKINEVIL, TILE_TELECHECKOUT, TILE_TELEIN,
    TILE_TELEINEVIL, TILE_TELEINHOOK, TILE_TELEINWEAPON, TILE_TELEOUT, TeleTile,
};

const MAX_VISIBLE_LINKS: usize = 160;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EditorLinkKind {
    Tele,
    TeleEvil,
    Switch,
    SwitchTimed,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct EditorLinkArrow {
    pub kind: EditorLinkKind,
    pub number: u8,
    pub from_tile: (i32, i32),
    pub to_tile: (i32, i32),
}

pub struct LinkScanBounds {
    pub width: i32,
    pub height: i32,
    pub min_x: i32,
    pub min_y: i32,
    pub max_x: i32,
    pub max_y: i32,
    pub hovered_tile: Option<(i32, i32)>,
    pub hover_only: bool,
}

fn tile_in_bounds(p: (i32, i32), b: &LinkScanBounds) -> bool {
    p.0 >= b.min_x && p.0 <= b.max_x && p.1 >= b.min_y && p.1 <= b.max_y
}

fn collect_tele_links(tele: &[TeleTile], b: &LinkScanBounds, out: &mut Vec<EditorLinkArrow>) {
    let mut ins: HashMap<u8, Vec<(i32, i32, EditorLinkKind)>> = HashMap::new();
    let mut outs: HashMap<u8, Vec<(i32, i32)>> = HashMap::new();
    let mut hovered_num: Option<u8> = None;

    for y in 0..b.height {
        for x in 0..b.width {
            let Some(t) = tele.get((y * b.width + x) as usize) else { continue };
            if t.number == 0 {
                continue;
            }
            let ty = t.type_ as i32;
            let is_in = matches!(
                ty,
                TILE_TELEIN | TILE_TELEINWEAPON | TILE_TELEINHOOK | TILE_TELECHECK | TILE_TELECHECKIN
            );
            let is_evil = ty == TILE_TELEINEVIL || ty == TILE_TELECHECKINEVIL;
            let is_out = ty == TILE_TELEOUT || ty == TILE_TELECHECKOUT;
            if b.hovered_tile == Some((x, y)) && (is_in || is_evil || is_out) {
                hovered_num = Some(t.number);
            }
            if is_evil {
                ins.entry(t.number)
                    .or_default()
                    .push((x, y, EditorLinkKind::TeleEvil));
            } else if is_in {
                ins.entry(t.number)
                    .or_default()
                    .push((x, y, EditorLinkKind::Tele));
            } else if is_out {
                outs.entry(t.number).or_default().push((x, y));
            }
        }
    }

    if b.hover_only && hovered_num.is_none() {
        return;
    }

    for (&num, sources) in &ins {
        if b.hover_only && hovered_num != Some(num) {
            continue;
        }
        let Some(targets) = outs.get(&num) else { continue };
        for &(fx, fy, kind) in sources {
            let Some(&best_out) = targets.iter().min_by_key(|&&(tx, ty)| {
                let dx = tx - fx;
                let dy = ty - fy;
                dx * dx + dy * dy
            }) else {
                continue;
            };
            if tile_in_bounds((fx, fy), b) || tile_in_bounds(best_out, b) || b.hover_only {
                out.push(EditorLinkArrow {
                    kind,
                    number: num,
                    from_tile: (fx, fy),
                    to_tile: best_out,
                });
                if out.len() >= MAX_VISIBLE_LINKS {
                    return;
                }
            }
        }
    }
}

fn collect_switch_links(sw: &[SwitchTile], b: &LinkScanBounds, out: &mut Vec<EditorLinkArrow>) {
    let mut triggers: HashMap<u8, Vec<(i32, i32, EditorLinkKind)>> = HashMap::new();
    let mut targets: HashMap<u8, Vec<(i32, i32)>> = HashMap::new();
    let mut hovered_num: Option<u8> = None;

    for y in 0..b.height {
        for x in 0..b.width {
            let Some(t) = sw.get((y * b.width + x) as usize) else { continue };
            if t.number == 0 || t.type_ == 0 {
                continue;
            }
            let ty = t.type_ as i32;
            let is_timed = ty == TILE_SWITCHTIMEDOPEN || ty == TILE_SWITCHTIMEDCLOSE;
            let is_trig = is_timed || ty == TILE_SWITCHOPEN || ty == TILE_SWITCHCLOSE;
            if b.hovered_tile == Some((x, y)) {
                hovered_num = Some(t.number);
            }
            if is_trig {
                let kind = if is_timed {
                    EditorLinkKind::SwitchTimed
                } else {
                    EditorLinkKind::Switch
                };
                triggers.entry(t.number).or_default().push((x, y, kind));
            } else {
                targets.entry(t.number).or_default().push((x, y));
            }
        }
    }

    if b.hover_only && hovered_num.is_none() {
        return;
    }

    for (&num, trigs) in &triggers {
        if b.hover_only && hovered_num != Some(num) {
            continue;
        }
        let Some(dests) = targets.get(&num) else { continue };
        for &(fx, fy, kind) in trigs {
            // Link to nearest representative tile in each cluster (up to 4 targets per trigger)
            let mut sorted: Vec<(i32, i32)> = dests.clone();
            sorted.sort_by_key(|&(tx, ty)| (tx - fx).pow(2) + (ty - fy).pow(2));
            let mut chosen: Vec<(i32, i32)> = Vec::new();
            for &(tx, ty) in &sorted {
                if chosen
                    .iter()
                    .all(|&(cx, cy)| (cx - tx).abs() > 3 || (cy - ty).abs() > 3)
                {
                    chosen.push((tx, ty));
                    if chosen.len() >= 4 {
                        break;
                    }
                }
            }
            for dest in chosen {
                if tile_in_bounds((fx, fy), b) || tile_in_bounds(dest, b) || b.hover_only {
                    out.push(EditorLinkArrow {
                        kind,
                        number: num,
                        from_tile: (fx, fy),
                        to_tile: dest,
                    });
                    if out.len() >= MAX_VISIBLE_LINKS {
                        return;
                    }
                }
            }
        }
    }
}

/// Collects teleporter and switch link arrows for either the hovered tile or visible screen bounds.
pub fn collect_editor_links(
    tele: Option<&[TeleTile]>,
    switch: Option<&[SwitchTile]>,
    bounds: &LinkScanBounds,
) -> Vec<EditorLinkArrow> {
    let mut out = Vec::new();
    if let Some(t) = tele {
        collect_tele_links(t, bounds, &mut out);
    }
    if out.len() < MAX_VISIBLE_LINKS
        && let Some(s) = switch
    {
        collect_switch_links(s, bounds, &mut out);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn collects_nearest_tele_link_and_filters_by_hover() {
        let mut tele = vec![TeleTile::default(); 25];
        tele[0] = TeleTile {
            number: 4,
            type_: TILE_TELEIN as u8,
        };
        tele[24] = TeleTile {
            number: 4,
            type_: TILE_TELEOUT as u8,
        };
        let bounds = LinkScanBounds {
            width: 5,
            height: 5,
            min_x: 0,
            min_y: 0,
            max_x: 4,
            max_y: 4,
            hovered_tile: Some((0, 0)),
            hover_only: true,
        };
        let arrows = collect_editor_links(Some(&tele), None, &bounds);
        assert_eq!(arrows.len(), 1);
        assert_eq!(arrows[0].from_tile, (0, 0));
        assert_eq!(arrows[0].to_tile, (4, 4));
    }
}
