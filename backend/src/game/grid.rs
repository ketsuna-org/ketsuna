use flate2::{read::ZlibDecoder, write::ZlibEncoder, Compression};
use rand::Rng;
use serde::{Deserialize, Serialize};
use std::io::{Read, Write};

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct Cell {
    pub owner_id: Option<String>,
    pub color: String,
    pub hp: u8,
    pub is_bunker: bool,
    pub is_capital: bool,
    pub is_vip: bool,
    #[serde(default)]
    pub building: Option<String>,
    #[serde(default)]
    pub building_level: u8,
    #[serde(default)]
    pub shielded_until: Option<String>,
    #[serde(default)]
    pub is_water: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Grid {
    pub width: i32,
    pub height: i32,
    pub cells: Vec<Cell>,
}

impl Grid {
    pub fn new(width: i32, height: i32) -> Self {
        let len = (width * height) as usize;
        Self {
            width,
            height,
            cells: vec![
                Cell {
                    owner_id: None,
                    color: "#0f172a".to_string(),
                    hp: 0,
                    ..Default::default()
                };
                len
            ],
        }
    }

    pub fn new_world_map() -> Self {
        let width = super::world_map::WORLD_WIDTH;
        let height = super::world_map::WORLD_HEIGHT;
        let mut cells = Vec::with_capacity((width * height) as usize);
        for y in 0..height {
            for x in 0..width {
                let land = super::world_map::is_land(x, y, width, height);
                cells.push(Cell {
                    owner_id: None,
                    color: if land {
                        "#0d1e33".to_string()
                    } else {
                        "#030914".to_string()
                    },
                    hp: 0,
                    is_water: !land,
                    ..Default::default()
                });
            }
        }
        Self {
            width,
            height,
            cells,
        }
    }

    pub fn land_count(&self) -> usize {
        self.cells.iter().filter(|c| !c.is_water).count()
    }

    pub fn in_bounds(&self, x: i32, y: i32) -> bool {
        x >= 0 && y >= 0 && x < self.width && y < self.height
    }

    pub fn idx(&self, x: i32, y: i32) -> usize {
        (y * self.width + x) as usize
    }

    pub fn get(&self, x: i32, y: i32) -> Option<&Cell> {
        if self.in_bounds(x, y) {
            Some(&self.cells[self.idx(x, y)])
        } else {
            None
        }
    }

    pub fn get_mut(&mut self, x: i32, y: i32) -> Option<&mut Cell> {
        if self.in_bounds(x, y) {
            let i = self.idx(x, y);
            Some(&mut self.cells[i])
        } else {
            None
        }
    }

    pub fn occupied_count(&self) -> usize {
        self.cells.iter().filter(|c| c.owner_id.is_some()).count()
    }

    pub fn occupancy_ratio(&self) -> f64 {
        let land = self.land_count();
        if land == 0 {
            return 0.0;
        }
        self.occupied_count() as f64 / land as f64
    }

    pub fn next_tier(&self) -> Option<(i32, i32)> {
        match (self.width, self.height) {
            (180, 96) => Some((240, 128)),
            (240, 128) => Some((300, 160)),
            (300, 160) => Some((360, 192)),
            (100, 100) => Some((150, 150)),
            (150, 150) => Some((200, 200)),
            (200, 200) => Some((300, 300)),
            _ => None,
        }
    }

    pub fn expansion_threshold(&self) -> f64 {
        match (self.width, self.height) {
            (180, 96) => 0.65,
            (240, 128) => 0.78,
            (300, 160) => 0.88,
            _ => 0.70,
        }
    }

    /// Upscale the World Map while re-evaluating crisp continent polygons and preserving single-cell anchors.
    pub fn expand_world_map(&mut self, new_width: i32, new_height: i32) {
        let old_w = self.width;
        let old_h = self.height;
        let mut new_cells = Vec::with_capacity((new_width * new_height) as usize);

        for ny in 0..new_height {
            for nx in 0..new_width {
                let land = super::world_map::is_land(nx, ny, new_width, new_height);
                if !land {
                    new_cells.push(Cell {
                        owner_id: None,
                        color: "#030914".to_string(),
                        hp: 0,
                        is_water: true,
                        ..Default::default()
                    });
                    continue;
                }

                let ox = ((nx as i64 * old_w as i64) / new_width as i64) as i32;
                let oy = ((ny as i64 * old_h as i64) / new_height as i64) as i32;
                let old_cell = &self.cells[(oy * old_w + ox) as usize];
                if !old_cell.is_water && old_cell.owner_id.is_some() {
                    new_cells.push(Cell {
                        owner_id: old_cell.owner_id.clone(),
                        color: old_cell.color.clone(),
                        hp: 1,
                        is_water: false,
                        ..Default::default()
                    });
                } else {
                    new_cells.push(Cell {
                        owner_id: None,
                        color: "#0d1e33".to_string(),
                        hp: 0,
                        is_water: false,
                        ..Default::default()
                    });
                }
            }
        }

        // Pass 2: place capitals, bunkers, VIPs, buildings, and shields on a single exact anchor
        for oy in 0..old_h {
            for ox in 0..old_w {
                let old_cell = &self.cells[(oy * old_w + ox) as usize];
                if !(old_cell.is_capital
                    || old_cell.is_bunker
                    || old_cell.is_vip
                    || old_cell.building.is_some()
                    || old_cell.shielded_until.is_some())
                {
                    continue;
                }

                let ax = ((ox as i64 * new_width as i64) / old_w as i64) as i32;
                let ay = ((oy as i64 * new_height as i64) / old_h as i64) as i32;
                let mut target_idx = (ay * new_width + ax) as usize;
                if new_cells[target_idx].is_water {
                    'search: for r in 1..=2_i32 {
                        for dy in -r..=r {
                            for dx in -r..=r {
                                let tx = ax + dx;
                                let ty = ay + dy;
                                if tx >= 0 && ty >= 0 && tx < new_width && ty < new_height {
                                    let idx = (ty * new_width + tx) as usize;
                                    if !new_cells[idx].is_water {
                                        target_idx = idx;
                                        break 'search;
                                    }
                                }
                            }
                        }
                    }
                }

                let dst = &mut new_cells[target_idx];
                dst.owner_id = old_cell.owner_id.clone();
                dst.color = old_cell.color.clone();
                dst.hp = old_cell.hp.max(1);
                dst.is_bunker = old_cell.is_bunker;
                dst.is_capital = old_cell.is_capital;
                dst.is_vip = old_cell.is_vip;
                dst.building = old_cell.building.clone();
                dst.building_level = old_cell.building_level;
                dst.shielded_until = old_cell.shielded_until.clone();
                dst.is_water = false;
            }
        }

        self.width = new_width;
        self.height = new_height;
        self.cells = new_cells;
    }

    /// Expands the grid preserving all existing (x, y) coordinates.
    pub fn expand(&mut self, new_width: i32, new_height: i32) {
        let mut new_cells = vec![
            Cell {
                owner_id: None,
                color: "#0f172a".to_string(),
                hp: 0,
                ..Default::default()
            };
            (new_width * new_height) as usize
        ];

        for y in 0..self.height {
            for x in 0..self.width {
                let old_i = (y * self.width + x) as usize;
                let new_i = (y * new_width + x) as usize;
                new_cells[new_i] = self.cells[old_i].clone();
            }
        }

        self.width = new_width;
        self.height = new_height;
        self.cells = new_cells;
    }

    pub fn is_coastal(&self, x: i32, y: i32) -> bool {
        let Some(cell) = self.get(x, y) else {
            return false;
        };
        if cell.is_water {
            return false;
        }
        [(0, -1), (0, 1), (-1, 0), (1, 0)].iter().any(|(dx, dy)| {
            self.get(x + dx, y + dy)
                .map(|n| n.is_water)
                .unwrap_or(false)
        })
    }

    pub fn has_adjacent_owned(&self, x: i32, y: i32, user_id: &str) -> bool {
        let dirs = [(0, -1), (0, 1), (-1, 0), (1, 0)];
        for (dx, dy) in dirs {
            if let Some(cell) = self.get(x + dx, y + dy) {
                if cell.owner_id.as_deref() == Some(user_id) {
                    return true;
                }
            }
        }
        for (px, py) in super::world_map::sea_lane_partners(self, x, y) {
            if let Some(cell) = self.get(px, py) {
                if cell.owner_id.as_deref() == Some(user_id) {
                    return true;
                }
            }
        }
        false
    }

    pub fn count_user_pixels(&self, user_id: &str) -> usize {
        self.cells
            .iter()
            .filter(|c| c.owner_id.as_deref() == Some(user_id))
            .count()
    }

    pub fn count_user_bunkers(&self, user_id: &str) -> usize {
        self.cells
            .iter()
            .filter(|c| c.is_bunker && c.owner_id.as_deref() == Some(user_id))
            .count()
    }

    pub fn find_free_capital_spot(&self) -> (i32, i32) {
        let mut rng = rand::thread_rng();
        for _ in 0..800 {
            let x = rng.gen_range(2..(self.width - 2));
            let y = rng.gen_range(2..(self.height - 2));
            if let Some(c) = self.get(x, y) {
                if !c.is_water && c.owner_id.is_none() {
                    let land_neighbors = [(0, -1), (0, 1), (-1, 0), (1, 0)]
                        .iter()
                        .filter(|(dx, dy)| {
                            self.get(x + dx, y + dy)
                                .map(|n| !n.is_water)
                                .unwrap_or(false)
                        })
                        .count();
                    if land_neighbors >= 3 {
                        return (x, y);
                    }
                }
            }
        }
        for y in 0..self.height {
            for x in 0..self.width {
                if self
                    .get(x, y)
                    .map(|c| !c.is_water && c.owner_id.is_none())
                    .unwrap_or(false)
                {
                    return (x, y);
                }
            }
        }
        (self.width / 2, self.height / 2)
    }

    pub fn to_compressed_blob(&self) -> Result<Vec<u8>, std::io::Error> {
        let json = serde_json::to_vec(self).map_err(std::io::Error::other)?;
        let mut encoder = ZlibEncoder::new(Vec::new(), Compression::fast());
        encoder.write_all(&json)?;
        encoder.finish()
    }

    pub fn from_compressed_blob(blob: &[u8]) -> Result<Self, std::io::Error> {
        let mut decoder = ZlibDecoder::new(blob);
        let mut json = Vec::new();
        decoder.read_to_end(&mut json)?;
        serde_json::from_slice(&json).map_err(std::io::Error::other)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_world_map_upscale_preserves_single_capital() {
        let mut grid = Grid::new_world_map();
        let (cx, cy) = (92, 26); // Europe land
        let c = grid.get_mut(cx, cy).unwrap();
        assert!(!c.is_water);
        c.owner_id = Some("u1".to_string());
        c.color = "#22d3ee".to_string();
        c.is_capital = true;
        c.hp = 1;

        grid.expand_world_map(240, 128);
        assert_eq!(grid.width, 240);
        assert_eq!(grid.height, 128);
        let cap_count = grid.cells.iter().filter(|cell| cell.is_capital).count();
        assert_eq!(cap_count, 1);
    }
}
