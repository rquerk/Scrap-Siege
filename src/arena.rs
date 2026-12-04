//! Arena layouts and tile geometry.
//!
//! Arenas are 30 × 17 tiles of 32 px, small enough to show the whole room on a
//! single shared screen for local co-op.

use macroquad::prelude::*;

pub const TILE: f32 = 32.0;
pub const W: usize = 30;
pub const H: usize = 17;
pub const PX_W: f32 = W as f32 * TILE;
pub const PX_H: f32 = H as f32 * TILE;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tile {
    Floor,
    Grate,
    Hatch,
    Wall,
    Crate,
    Machine,
    Furnace,
    /// Low conveyor belt: blocks walking, but shots fly over it.
    Conveyor,
}

impl Tile {
    pub fn solid(self) -> bool {
        !matches!(self, Tile::Floor | Tile::Grate | Tile::Hatch)
    }

    pub fn blocks_shots(self) -> bool {
        self.solid() && self != Tile::Conveyor
    }

    /// Drawn height in pixels.
    pub fn height(self) -> f32 {
        match self {
            Tile::Wall => 22.0,
            Tile::Crate => 16.0,
            Tile::Machine => 24.0,
            Tile::Furnace => 20.0,
            Tile::Conveyor => 8.0,
            _ => 0.0,
        }
    }
}

pub struct ArenaDef {
    pub name: &'static str,
    pub blurb: &'static str,
    pub rows: [&'static str; H],
}

// Legend: '#' wall, 'c' crate, 'm' machine, 'F' furnace, '=' conveyor,
// '.' floor, ':' grating, 'H' robot hatch, '1'/'2' player starts, 'f' fuel drum.
pub const ARENAS: [ArenaDef; 5] = [
    ArenaDef {
        name: "Loading Bay",
        blurb: "Wide open dock with crate stacks.",
        rows: [
            "##############HH##############",
            "#............................#",
            "#..cc....f..........f....cc..#",
            "#..cc....................cc..#",
            "#............................#",
            "#.......:::::....:::::.......#",
            "#.......:ccc:....:ccc:.......#",
            "H.......:::::....:::::.......H",
            "H............1..2............H",
            "#.......:::::....:::::.......#",
            "#.......:ccc:....:ccc:.......#",
            "#.......:::::....:::::.......#",
            "#............................#",
            "#..cc....................cc..#",
            "#..cc....f..........f....cc..#",
            "#............................#",
            "##############HH##############",
        ],
    },
    ArenaDef {
        name: "Server Farm",
        blurb: "Rows of humming racks. Tight aisles.",
        rows: [
            "###HH####################HH###",
            "#............................#",
            "#..mmmm..mmmm....mmmm..mmmm..#",
            "#............................#",
            "#..mmmm..mmmm....mmmm..mmmm..#",
            "#.............ff.............#",
            "#..mmmm..mm........mm..mmmm..#",
            "H............................H",
            "H.......:::....12....:::.....H",
            "#............................#",
            "#..mmmm..mm........mm..mmmm..#",
            "#.............ff.............#",
            "#..mmmm..mmmm....mmmm..mmmm..#",
            "#............................#",
            "#..mmmm..mmmm....mmmm..mmmm..#",
            "#............................#",
            "###HH####################HH###",
        ],
    },
    ArenaDef {
        name: "Foundry",
        blurb: "A furnace splits the floor in two.",
        rows: [
            "##########HH######HH##########",
            "#............................#",
            "#...cc..............cc.......#",
            "#...cc....f......f..cc.......#",
            "#............................#",
            "#.....#####........#####.....#",
            "#.....#................#.....#",
            "H.........::::::::::.........H",
            "H.......12:FFFFFFFF:.........H",
            "H.........::::::::::.........H",
            "#.....#................#.....#",
            "#.....#####........#####.....#",
            "#............................#",
            "#...cc....f......f..cc.......#",
            "#...cc..............cc.......#",
            "#............................#",
            "##########HH######HH##########",
        ],
    },
    ArenaDef {
        name: "Rooftop",
        blurb: "Open sky, a few vents, nowhere to hide.",
        rows: [
            "######HH############HH########",
            "#............................#",
            "#..f.....................f...#",
            "#.....mmm..........mmm.......#",
            "#.....mmm..........mmm.......#",
            "#............................#",
            "#............................#",
            "H.............12.............H",
            "H............................H",
            "#............................#",
            "#.....mmm..........mmm.......#",
            "#.....mmm..........mmm.......#",
            "#..f.....................f...#",
            "#.........::::::::::.........#",
            "#.........::::::::::.........#",
            "#............................#",
            "######HH############HH########",
        ],
    },
    ArenaDef {
        name: "Assembly Line",
        blurb: "Conveyors block your feet, not your bullets.",
        rows: [
            "##HH######################HH##",
            "#............................#",
            "#............................#",
            "#...=================........#",
            "#..........f.................#",
            "#............................#",
            "#.......=================....#",
            "H.............12.............H",
            "#............................#",
            "#....=================.......#",
            "#............................#",
            "#.................f..........#",
            "#.......=================....#",
            "#............................#",
            "#............................#",
            "#............................#",
            "##HH######################HH##",
        ],
    },
];

pub const ARENA_COUNT: usize = ARENAS.len();

#[derive(Clone)]
pub struct Arena {
    pub index: usize,
    pub name: &'static str,
    tiles: Vec<Tile>,
    pub player_spawns: [Vec2; 2],
    pub hatches: Vec<Vec2>,
    pub drums: Vec<Vec2>,
}

pub fn center(x: i32, y: i32) -> Vec2 {
    vec2((x as f32 + 0.5) * TILE, (y as f32 + 0.5) * TILE)
}

pub fn cell_of(p: Vec2) -> (i32, i32) {
    ((p.x / TILE).floor() as i32, (p.y / TILE).floor() as i32)
}

impl Arena {
    pub fn load(index: usize) -> Arena {
        let def = &ARENAS[index % ARENA_COUNT];
        let mut tiles = Vec::with_capacity(W * H);
        let mut spawns = [None, None];
        let mut hatches = Vec::new();
        let mut drums = Vec::new();
        for (y, row) in def.rows.iter().enumerate() {
            for (x, ch) in row.chars().enumerate().take(W) {
                let (x, y) = (x as i32, y as i32);
                let t = match ch {
                    '#' => Tile::Wall,
                    'c' => Tile::Crate,
                    'm' => Tile::Machine,
                    'F' => Tile::Furnace,
                    '=' => Tile::Conveyor,
                    ':' => Tile::Grate,
                    'H' => {
                        hatches.push(center(x, y));
                        Tile::Hatch
                    }
                    '1' => {
                        spawns[0] = Some(center(x, y));
                        Tile::Floor
                    }
                    '2' => {
                        spawns[1] = Some(center(x, y));
                        Tile::Floor
                    }
                    'f' => {
                        drums.push(center(x, y));
                        Tile::Floor
                    }
                    _ => Tile::Floor,
                };
                tiles.push(t);
            }
            while tiles.len() < (y + 1) * W {
                tiles.push(Tile::Wall);
            }
        }
        let p1 = spawns[0].unwrap_or(vec2(PX_W / 2.0, PX_H / 2.0));
        let p2 = spawns[1].unwrap_or(p1 + vec2(TILE, 0.0));
        Arena { index: index % ARENA_COUNT, name: def.name, tiles, player_spawns: [p1, p2], hatches, drums }
    }

    pub fn tile(&self, x: i32, y: i32) -> Tile {
        if x < 0 || y < 0 || x >= W as i32 || y >= H as i32 {
            return Tile::Wall;
        }
        self.tiles[y as usize * W + x as usize]
    }

    pub fn solid(&self, x: i32, y: i32) -> bool {
        self.tile(x, y).solid()
    }

    pub fn solid_at(&self, p: Vec2) -> bool {
        let (x, y) = cell_of(p);
        self.solid(x, y)
    }

    pub fn blocks_shot_at(&self, p: Vec2) -> bool {
        let (x, y) = cell_of(p);
        self.tile(x, y).blocks_shots()
    }

    /// True if nothing blocks the straight line `a → b`.
    /// `shots`: test against shot-blocking tiles only (conveyors are see-through).
    pub fn clear_line(&self, a: Vec2, b: Vec2, shots: bool) -> bool {
        let d = b - a;
        let len = d.length();
        let steps = (len / 6.0).ceil().max(1.0) as i32;
        for i in 1..steps {
            let p = a + d * (i as f32 / steps as f32);
            let (x, y) = cell_of(p);
            let t = self.tile(x, y);
            if if shots { t.blocks_shots() } else { t.solid() } {
                return false;
            }
        }
        true
    }

    /// Distance a shot travels from `a` along unit `dir` before a wall stops it.
    pub fn ray(&self, a: Vec2, dir: Vec2, max: f32) -> f32 {
        let mut d = 0.0;
        while d < max {
            if self.blocks_shot_at(a + dir * d) {
                return d;
            }
            d += 4.0;
        }
        max
    }

    /// Push a circle out of solid tiles. Returns true on contact.
    pub fn collide_circle(&self, pos: &mut Vec2, r: f32) -> bool {
        let mut hit = false;
        let reach = (r / TILE).ceil() as i32 + 1;
        for _ in 0..2 {
            let (cx, cy) = cell_of(*pos);
            for y in cy - reach..=cy + reach {
                for x in cx - reach..=cx + reach {
                    if !self.solid(x, y) {
                        continue;
                    }
                    let min = vec2(x as f32 * TILE, y as f32 * TILE);
                    let max = min + vec2(TILE, TILE);
                    let closest = pos.clamp(min, max);
                    let d = *pos - closest;
                    let dist = d.length();
                    if dist < r {
                        hit = true;
                        if dist > 1e-4 {
                            *pos += d / dist * (r - dist);
                        } else {
                            // Centre inside the tile: leave through the nearest edge.
                            let c = (min + max) * 0.5;
                            let o = *pos - c;
                            if o.x.abs() > o.y.abs() {
                                pos.x = if o.x > 0.0 { max.x + r } else { min.x - r };
                            } else {
                                pos.y = if o.y > 0.0 { max.y + r } else { min.y - r };
                            }
                        }
                    }
                }
            }
        }
        hit
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::nav::Flow;

    #[test]
    fn layouts_are_well_formed_and_connected() {
        for (i, def) in ARENAS.iter().enumerate() {
            for (y, row) in def.rows.iter().enumerate() {
                assert_eq!(row.chars().count(), W, "{} row {y} has wrong width", def.name);
            }
            let a = Arena::load(i);
            assert!(a.hatches.len() >= 2, "{}: needs hatches", def.name);
            for x in 0..W as i32 {
                for y in [0, H as i32 - 1] {
                    assert!(matches!(a.tile(x, y), Tile::Wall | Tile::Hatch), "{}: open border at {x},{y}", def.name);
                }
            }
            for y in 0..H as i32 {
                for x in [0, W as i32 - 1] {
                    assert!(matches!(a.tile(x, y), Tile::Wall | Tile::Hatch), "{}: open border at {x},{y}", def.name);
                }
            }
            let mut flow = Flow::new();
            flow.compute(&a, &[a.player_spawns[0]]);
            for h in &a.hatches {
                assert!(flow.dist_at(*h).is_finite(), "{}: hatch {h:?} cannot reach the players", def.name);
            }
            assert!(flow.dist_at(a.player_spawns[1]).is_finite());
        }
    }

    #[test]
    fn circles_are_pushed_out_of_walls() {
        let a = Arena::load(0);
        let mut p = vec2(TILE + 3.0, 5.0 * TILE);
        assert!(a.collide_circle(&mut p, 11.0));
        assert!(p.x >= TILE + 11.0 - 0.01);
    }
}
