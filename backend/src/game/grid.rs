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
        if self.width != self.height {
            return None;
        }
        match self.width {
            100 => Some((150, 150)),
            150 => Some((200, 200)),
            200 => Some((300, 300)),
            _ => None,
        }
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

    pub fn has_adjacent_owned(&self, x: i32, y: i32, user_id: &str) -> bool {
        let dirs = [(0, -1), (0, 1), (-1, 0), (1, 0)];
        for (dx, dy) in dirs {
            if let Some(cell) = self.get(x + dx, y + dy) {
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
