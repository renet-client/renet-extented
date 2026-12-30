//! Map sanity linter checking teleporters, switches, spawns, race gates, and resources.

use std::collections::{HashMap, HashSet};

use renet_map::mapitems::{
    ENTITY_OFFSET, ENTITY_SPAWN, ENTITY_SPAWN_BLUE, ENTITY_SPAWN_RED, SwitchTile, TILE_DEATH,
    TILE_DFREEZE, TILE_FINISH, TILE_FREEZE, TILE_NOHOOK, TILE_SOLID, TILE_START,
    TILE_SWITCHCLOSE, TILE_SWITCHOPEN, TILE_SWITCHTIMEDCLOSE, TILE_SWITCHTIMEDOPEN,
    TILE_TELEIN, TILE_TELEINEVIL, TILE_TELEINHOOK, TILE_TELEINWEAPON, TILE_TELEOUT, TeleTile,
    Tile, TuneTile,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum LintSeverity {
    Error,
    Warning,
    Info,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LintFinding {
    pub severity: LintSeverity,
    pub title: String,
    pub detail: String,
    pub tile_pos: Option<(i32, i32)>,
    pub layer_hint: &'static str,
}

#[derive(Clone, Debug)]
pub struct LintImageInfo {
    pub name: String,
    pub width: i32,
    pub height: i32,
    pub external: bool,
    pub has_data: bool,
    pub used: bool,
}

#[derive(Clone, Debug)]
pub struct LintSoundInfo {
    pub name: String,
    pub has_data: bool,
    pub used: bool,
}

pub struct LintMapInput<'a> {
    pub width: i32,
    pub height: i32,
    pub game_tiles: Option<&'a [Tile]>,
    pub front_tiles: Option<&'a [Tile]>,
    pub tele_tiles: Option<&'a [TeleTile]>,
    pub switch_tiles: Option<&'a [SwitchTile]>,
    pub tune_tiles: Option<&'a [TuneTile]>,
    pub images: Vec<LintImageInfo>,
    pub sounds: Vec<LintSoundInfo>,
}

/// Runs gameplay and asset validation checks across an editor map.
pub fn lint_editor_map(input: &LintMapInput<'_>) -> Vec<LintFinding> {
    let mut out = Vec::new();
    let w = input.width.max(0);
    let h = input.height.max(0);
    check_game_and_front(input, w, h, &mut out);
    check_tele_layer(input, w, h, &mut out);
    check_switch_layer(input, w, h, &mut out);
    check_tune_layer(input, w, h, &mut out);
    check_assets(input, &mut out);
    out.sort_by_key(|f| f.severity);
    out
}

fn check_game_and_front(
    input: &LintMapInput<'_>,
    w: i32,
    h: i32,
    out: &mut Vec<LintFinding>,
) {
    let Some(game) = input.game_tiles else {
        out.push(LintFinding {
            severity: LintSeverity::Error,
            title: "Missing Game layer".to_owned(),
            detail: "Every playable map requires a Game layer.".to_owned(),
            tile_pos: None,
            layer_hint: "Game",
        });
        return;
    };

    let mut has_spawn = false;
    let mut has_start = false;
    let mut has_finish = false;

    let scan_layer = |tiles: &[Tile], out: &mut Vec<LintFinding>| -> (bool, bool, bool) {
        let mut sp = false;
        let mut st = false;
        let mut fi = false;
        for y in 0..h {
            for x in 0..w {
                let idx = (y * w + x) as usize;
                let Some(t) = tiles.get(idx) else { continue };
                let id = t.index as i32;
                if id == TILE_START {
                    st = true;
                } else if id == TILE_FINISH {
                    fi = true;
                } else if id == ENTITY_OFFSET + ENTITY_SPAWN
                    || id == ENTITY_OFFSET + ENTITY_SPAWN_RED
                    || id == ENTITY_OFFSET + ENTITY_SPAWN_BLUE
                {
                    sp = true;
                    let g = game.get(idx).map_or(0, |gt| gt.index as i32);
                    if matches!(g, TILE_SOLID | TILE_DEATH | TILE_FREEZE | TILE_DFREEZE | TILE_NOHOOK)
                        && g != TILE_NOHOOK
                    {
                        out.push(LintFinding {
                            severity: LintSeverity::Error,
                            title: format!("Spawn inside hazard at ({x}, {y})"),
                            detail: "Spawn entity overlaps Solid, Death, or Freeze tile in Game layer."
                                .to_owned(),
                            tile_pos: Some((x, y)),
                            layer_hint: "Game",
                        });
                    }
                }
            }
        }
        (sp, st, fi)
    };

    let (sp0, st0, fi0) = scan_layer(game, out);
    has_spawn |= sp0;
    has_start |= st0;
    has_finish |= fi0;

    if let Some(front) = input.front_tiles {
        let (sp1, st1, fi1) = scan_layer(front, out);
        has_spawn |= sp1;
        has_start |= st1;
        has_finish |= fi1;
    }

    if !has_spawn {
        out.push(LintFinding {
            severity: LintSeverity::Error,
            title: "No player spawn".to_owned(),
            detail: "Place at least one Spawn entity on the Game or Front layer.".to_owned(),
            tile_pos: None,
            layer_hint: "Game",
        });
    }
    if has_start && !has_finish {
        out.push(LintFinding {
            severity: LintSeverity::Warning,
            title: "Start tile without Finish".to_owned(),
            detail: "Map has Start tiles but no Finish line tile.".to_owned(),
            tile_pos: None,
            layer_hint: "Game",
        });
    } else if has_finish && !has_start {
        out.push(LintFinding {
            severity: LintSeverity::Warning,
            title: "Finish tile without Start".to_owned(),
            detail: "Map has Finish tiles but no Start line tile.".to_owned(),
            tile_pos: None,
            layer_hint: "Game",
        });
    }
}

fn check_tele_layer(input: &LintMapInput<'_>, w: i32, h: i32, out: &mut Vec<LintFinding>) {
    let Some(tele) = input.tele_tiles else {
        return;
    };
    let mut tele_ins: HashMap<u8, (i32, i32)> = HashMap::new();
    let mut tele_outs: HashMap<u8, (i32, i32)> = HashMap::new();

    for y in 0..h {
        for x in 0..w {
            let idx = (y * w + x) as usize;
            let Some(t) = tele.get(idx) else { continue };
            let ty = t.type_ as i32;
            if t.number == 0 {
                continue;
            }
            if matches!(
                ty,
                TILE_TELEIN | TILE_TELEINEVIL | TILE_TELEINWEAPON | TILE_TELEINHOOK
            ) {
                tele_ins.entry(t.number).or_insert((x, y));
            } else if ty == TILE_TELEOUT {
                tele_outs.entry(t.number).or_insert((x, y));
                if let Some(game) = input.game_tiles
                    && let Some(gt) = game.get(idx)
                {
                    let g = gt.index as i32;
                    if g == TILE_SOLID || g == TILE_DEATH {
                        out.push(LintFinding {
                            severity: LintSeverity::Error,
                            title: format!("Tele OUT #{} inside wall/death", t.number),
                            detail: format!("Teleporter exit at ({x}, {y}) sits on Solid or Death."),
                            tile_pos: Some((x, y)),
                            layer_hint: "Tele",
                        });
                    }
                }
            }
        }
    }

    for (&num, &pos) in &tele_ins {
        if !tele_outs.contains_key(&num) {
            out.push(LintFinding {
                severity: LintSeverity::Error,
                title: format!("Tele IN #{num} missing Tele OUT"),
                detail: format!("Teleporter entrance #{num} has no matching Tele OUT."),
                tile_pos: Some(pos),
                layer_hint: "Tele",
            });
        }
    }
    for (&num, &pos) in &tele_outs {
        if !tele_ins.contains_key(&num) {
            out.push(LintFinding {
                severity: LintSeverity::Warning,
                title: format!("Unused Tele OUT #{num}"),
                detail: format!("Teleporter exit #{num} has no matching Tele IN."),
                tile_pos: Some(pos),
                layer_hint: "Tele",
            });
        }
    }
}

fn check_switch_layer(input: &LintMapInput<'_>, w: i32, h: i32, out: &mut Vec<LintFinding>) {
    let Some(sw) = input.switch_tiles else {
        return;
    };
    let mut activators: HashMap<u8, (i32, i32)> = HashMap::new();
    let mut targets: HashMap<u8, (i32, i32)> = HashMap::new();

    for y in 0..h {
        for x in 0..w {
            let idx = (y * w + x) as usize;
            let Some(t) = sw.get(idx) else { continue };
            if t.number == 0 {
                continue;
            }
            let ty = t.type_ as i32;
            if matches!(
                ty,
                TILE_SWITCHOPEN | TILE_SWITCHCLOSE | TILE_SWITCHTIMEDOPEN | TILE_SWITCHTIMEDCLOSE
            ) {
                activators.entry(t.number).or_insert((x, y));
            } else if ty != 0 {
                targets.entry(t.number).or_insert((x, y));
            }
        }
    }

    for (&num, &pos) in &activators {
        if !targets.contains_key(&num) {
            out.push(LintFinding {
                severity: LintSeverity::Warning,
                title: format!("Switch #{num} trigger without target"),
                detail: format!("Switch #{num} activates/deactivates nothing on the map."),
                tile_pos: Some(pos),
                layer_hint: "Switch",
            });
        }
    }
    for (&num, &pos) in &targets {
        if !activators.contains_key(&num) {
            out.push(LintFinding {
                severity: LintSeverity::Warning,
                title: format!("Switch #{num} target without trigger"),
                detail: format!("Switchable tile #{num} has no activator switch."),
                tile_pos: Some(pos),
                layer_hint: "Switch",
            });
        }
    }
}

fn check_tune_layer(input: &LintMapInput<'_>, w: i32, h: i32, out: &mut Vec<LintFinding>) {
    let Some(tune) = input.tune_tiles else {
        return;
    };
    let mut seen: HashSet<u8> = HashSet::new();
    for y in 0..h {
        for x in 0..w {
            let idx = (y * w + x) as usize;
            let Some(t) = tune.get(idx) else { continue };
            if t.type_ != 0 && t.number == 0 && seen.insert(0) {
                out.push(LintFinding {
                    severity: LintSeverity::Warning,
                    title: "Tune tile with zone 0".to_owned(),
                    detail: "Tune tile at this position uses zone 0 (default global tune).".to_owned(),
                    tile_pos: Some((x, y)),
                    layer_hint: "Tune",
                });
            }
        }
    }
}

fn check_assets(input: &LintMapInput<'_>, out: &mut Vec<LintFinding>) {
    for img in &input.images {
        if !img.external && !img.has_data {
            out.push(LintFinding {
                severity: LintSeverity::Error,
                title: format!("Missing image data: {}", img.name),
                detail: "Embedded image failed to load and will block saving.".to_owned(),
                tile_pos: None,
                layer_hint: "Images",
            });
        } else if img.width > 2048 || img.height > 2048 {
            out.push(LintFinding {
                severity: LintSeverity::Warning,
                title: format!("Oversized image: {}", img.name),
                detail: format!("{}x{} exceeds 2048px GPU/editor limit.", img.width, img.height),
                tile_pos: None,
                layer_hint: "Images",
            });
        } else if !img.used {
            out.push(LintFinding {
                severity: LintSeverity::Info,
                title: format!("Unused image: {}", img.name),
                detail: "Image is not referenced by any layer or quad.".to_owned(),
                tile_pos: None,
                layer_hint: "Images",
            });
        }
    }
    for snd in &input.sounds {
        if !snd.has_data {
            out.push(LintFinding {
                severity: LintSeverity::Error,
                title: format!("Missing sound data: {}", snd.name),
                detail: "Embedded sound failed to load and will block saving.".to_owned(),
                tile_pos: None,
                layer_hint: "Sounds",
            });
        } else if !snd.used {
            out.push(LintFinding {
                severity: LintSeverity::Info,
                title: format!("Unused sound: {}", snd.name),
                detail: "Sound is not referenced by any sound layer.".to_owned(),
                tile_pos: None,
                layer_hint: "Sounds",
            });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn linter_detects_broken_teleporter_and_spawn_in_death() {
        let mut game = vec![Tile::default(); 16];
        game[1] = Tile {
            index: TILE_DEATH as u8,
            ..Tile::default()
        };
        let mut front = vec![Tile::default(); 16];
        front[1] = Tile {
            index: (ENTITY_OFFSET + ENTITY_SPAWN) as u8,
            ..Tile::default()
        };
        let mut tele = vec![TeleTile::default(); 16];
        tele[5] = TeleTile {
            number: 7,
            type_: TILE_TELEIN as u8,
        };
        let findings = lint_editor_map(&LintMapInput {
            width: 4,
            height: 4,
            game_tiles: Some(&game),
            front_tiles: Some(&front),
            tele_tiles: Some(&tele),
            switch_tiles: None,
            tune_tiles: None,
            images: Vec::new(),
            sounds: Vec::new(),
        });
        assert!(findings.iter().any(|f| f.title.contains("Spawn inside hazard")));
        assert!(findings.iter().any(|f| f.title.contains("Tele IN #7 missing Tele OUT")));
    }
}
