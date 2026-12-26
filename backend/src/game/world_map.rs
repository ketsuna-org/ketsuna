use crate::{game::grid::Grid, models::SeaLane};

pub const WORLD_WIDTH: i32 = 180;
pub const WORLD_HEIGHT: i32 = 96;

pub fn is_world_map_size(width: i32, height: i32) -> bool {
    matches!(
        (width, height),
        (180, 96) | (240, 128) | (300, 160) | (360, 192)
    )
}

fn point_in_poly(u: f64, v: f64, poly: &[(f64, f64)]) -> bool {
    let mut inside = false;
    let n = poly.len();
    if n < 3 {
        return false;
    }
    let mut j = n - 1;
    for i in 0..n {
        let (xi, yi) = poly[i];
        let (xj, yj) = poly[j];
        let intersect = ((yi > v) != (yj > v))
            && (u < (xj - xi) * (v - yi) / ((yj - yi) + 1e-12) + xi);
        if intersect {
            inside = !inside;
        }
        j = i;
    }
    inside
}

const NORTH_AMERICA: &[(f64, f64)] = &[
    (0.05, 0.16),
    (0.11, 0.12),
    (0.18, 0.11),
    (0.26, 0.11),
    (0.30, 0.16),
    (0.32, 0.24),
    (0.28, 0.30),
    (0.25, 0.38),
    (0.22, 0.44),
    (0.20, 0.49),
    (0.23, 0.52),
    (0.21, 0.53),
    (0.17, 0.48),
    (0.14, 0.41),
    (0.12, 0.33),
    (0.10, 0.25),
    (0.05, 0.21),
];

const GREENLAND: &[(f64, f64)] = &[
    (0.32, 0.06),
    (0.41, 0.05),
    (0.43, 0.11),
    (0.39, 0.19),
    (0.35, 0.20),
    (0.32, 0.13),
];

const CARIBBEAN: &[(f64, f64)] = &[
    (0.23, 0.45),
    (0.28, 0.45),
    (0.29, 0.47),
    (0.24, 0.47),
];

const SOUTH_AMERICA: &[(f64, f64)] = &[
    (0.23, 0.53),
    (0.28, 0.53),
    (0.33, 0.58),
    (0.36, 0.64),
    (0.34, 0.72),
    (0.30, 0.80),
    (0.27, 0.88),
    (0.25, 0.91),
    (0.24, 0.84),
    (0.23, 0.73),
    (0.21, 0.63),
];

const EUROPE: &[(f64, f64)] = &[
    (0.44, 0.22),
    (0.48, 0.15),
    (0.54, 0.13),
    (0.59, 0.14),
    (0.60, 0.24),
    (0.58, 0.34),
    (0.54, 0.39),
    (0.50, 0.37),
    (0.47, 0.39),
    (0.44, 0.37),
    (0.44, 0.31),
    (0.46, 0.27),
];

const UK_IRELAND: &[(f64, f64)] = &[
    (0.43, 0.23),
    (0.455, 0.22),
    (0.46, 0.28),
    (0.43, 0.28),
];

const ICELAND: &[(f64, f64)] = &[
    (0.40, 0.15),
    (0.43, 0.15),
    (0.43, 0.18),
    (0.40, 0.18),
];

const AFRICA: &[(f64, f64)] = &[
    (0.43, 0.41),
    (0.51, 0.41),
    (0.56, 0.43),
    (0.58, 0.50),
    (0.61, 0.55),
    (0.59, 0.65),
    (0.56, 0.75),
    (0.53, 0.82),
    (0.50, 0.81),
    (0.48, 0.71),
    (0.47, 0.60),
    (0.42, 0.55),
    (0.41, 0.47),
];

const MADAGASCAR: &[(f64, f64)] = &[
    (0.59, 0.72),
    (0.615, 0.71),
    (0.61, 0.80),
    (0.59, 0.80),
];

const ASIA: &[(f64, f64)] = &[
    (0.58, 0.13),
    (0.70, 0.11),
    (0.84, 0.12),
    (0.93, 0.16),
    (0.90, 0.24),
    (0.86, 0.31),
    (0.84, 0.40),
    (0.80, 0.48),
    (0.77, 0.56),
    (0.74, 0.51),
    (0.70, 0.55),
    (0.67, 0.48),
    (0.63, 0.50),
    (0.59, 0.49),
    (0.56, 0.41),
    (0.58, 0.33),
];

const JAPAN: &[(f64, f64)] = &[
    (0.86, 0.29),
    (0.89, 0.28),
    (0.88, 0.37),
    (0.85, 0.38),
];

const INDONESIA_SE: &[(f64, f64)] = &[
    (0.75, 0.58),
    (0.83, 0.58),
    (0.84, 0.63),
    (0.75, 0.63),
];

const AUSTRALIA: &[(f64, f64)] = &[
    (0.79, 0.69),
    (0.87, 0.68),
    (0.91, 0.75),
    (0.89, 0.84),
    (0.82, 0.85),
    (0.78, 0.78),
];

const NEW_ZEALAND: &[(f64, f64)] = &[
    (0.93, 0.82),
    (0.955, 0.81),
    (0.945, 0.89),
    (0.925, 0.89),
];

const CONTINENTS: &[&[(f64, f64)]] = &[
    NORTH_AMERICA,
    GREENLAND,
    CARIBBEAN,
    SOUTH_AMERICA,
    EUROPE,
    UK_IRELAND,
    ICELAND,
    AFRICA,
    MADAGASCAR,
    ASIA,
    JAPAN,
    INDONESIA_SE,
    AUSTRALIA,
    NEW_ZEALAND,
];

/// Returns true if (x, y) is land on the War Room World Map.
pub fn is_land(x: i32, y: i32, width: i32, height: i32) -> bool {
    if x < 0 || y < 0 || x >= width || y >= height {
        return false;
    }
    let u = (x as f64 + 0.5) / width as f64;
    let v = (y as f64 + 0.5) / height as f64;
    CONTINENTS.iter().any(|poly| point_in_poly(u, v, poly))
}

const SEA_LANE_DEFS: &[(&str, (f64, f64), (f64, f64))] = &[
    ("Atlantique Nord", (0.27, 0.31), (0.45, 0.31)),
    ("Atlantique Sud", (0.34, 0.64), (0.43, 0.52)),
    ("Route Polaire Ouest", (0.28, 0.17), (0.35, 0.16)),
    ("Route Polaire Est", (0.39, 0.16), (0.48, 0.19)),
    ("Manche", (0.45, 0.26), (0.47, 0.28)),
    ("Gibraltar", (0.45, 0.38), (0.45, 0.42)),
    ("Bering", (0.91, 0.17), (0.07, 0.18)),
    ("Mer du Japon", (0.84, 0.34), (0.87, 0.33)),
    ("Detroit de Malacca", (0.77, 0.55), (0.78, 0.60)),
    ("Mer de Timor", (0.82, 0.62), (0.83, 0.69)),
    ("Mer de Tasman", (0.89, 0.80), (0.94, 0.84)),
    ("Mozambique", (0.57, 0.74), (0.60, 0.75)),
];

fn nearest_land(grid: &Grid, u: f64, v: f64) -> Option<(i32, i32)> {
    let cx = (u * grid.width as f64).floor() as i32;
    let cy = (v * grid.height as f64).floor() as i32;
    for r in 0..=6_i32 {
        for dy in -r..=r {
            for dx in -r..=r {
                let x = cx + dx;
                let y = cy + dy;
                if let Some(c) = grid.get(x, y) {
                    if !c.is_water {
                        return Some((x, y));
                    }
                }
            }
        }
    }
    None
}

pub fn compute_sea_lanes(grid: &Grid) -> Vec<SeaLane> {
    if !is_world_map_size(grid.width, grid.height) {
        return Vec::new();
    }
    let mut lanes = Vec::with_capacity(SEA_LANE_DEFS.len());
    for (name, (u1, v1), (u2, v2)) in SEA_LANE_DEFS {
        if let (Some((x1, y1)), Some((x2, y2))) =
            (nearest_land(grid, *u1, *v1), nearest_land(grid, *u2, *v2))
        {
            lanes.push(SeaLane {
                name: (*name).to_string(),
                x1,
                y1,
                x2,
                y2,
            });
        }
    }
    lanes
}

pub fn sea_lane_partners(grid: &Grid, x: i32, y: i32) -> Vec<(i32, i32)> {
    let mut out = Vec::new();
    for lane in compute_sea_lanes(grid) {
        if lane.x1 == x && lane.y1 == y {
            out.push((lane.x2, lane.y2));
        } else if lane.x2 == x && lane.y2 == y {
            out.push((lane.x1, lane.y1));
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn world_map_land_ratio_and_continents() {
        let mut land = 0usize;
        let total = (WORLD_WIDTH * WORLD_HEIGHT) as usize;
        for y in 0..WORLD_HEIGHT {
            for x in 0..WORLD_WIDTH {
                if is_land(x, y, WORLD_WIDTH, WORLD_HEIGHT) {
                    land += 1;
                }
            }
        }
        let ratio = land as f64 / total as f64;
        assert!(
            (0.22..=0.45).contains(&ratio),
            "land ratio out of range: {:.3}",
            ratio
        );

        // Major continents are land
        assert!(is_land(32, 28, WORLD_WIDTH, WORLD_HEIGHT)); // North America
        assert!(is_land(50, 65, WORLD_WIDTH, WORLD_HEIGHT)); // South America
        assert!(is_land(92, 26, WORLD_WIDTH, WORLD_HEIGHT)); // Europe
        assert!(is_land(92, 54, WORLD_WIDTH, WORLD_HEIGHT)); // Africa
        assert!(is_land(135, 30, WORLD_WIDTH, WORLD_HEIGHT)); // Asia
        assert!(is_land(152, 74, WORLD_WIDTH, WORLD_HEIGHT)); // Australia

        // Oceans are water
        assert!(!is_land(68, 42, WORLD_WIDTH, WORLD_HEIGHT)); // Mid-Atlantic
        assert!(!is_land(10, 65, WORLD_WIDTH, WORLD_HEIGHT)); // South Pacific
    }

    #[test]
    fn world_map_sea_lanes_resolve_and_connect() {
        let mut grid = Grid::new_world_map();
        let lanes = compute_sea_lanes(&grid);
        assert_eq!(lanes.len(), 12);
        for lane in &lanes {
            assert!(!grid.get(lane.x1, lane.y1).unwrap().is_water);
            assert!(!grid.get(lane.x2, lane.y2).unwrap().is_water);
        }
        let first = &lanes[0];
        grid.get_mut(first.x1, first.y1).unwrap().owner_id = Some("u1".to_string());
        assert!(grid.has_adjacent_owned(first.x2, first.y2, "u1"));
    }
}
