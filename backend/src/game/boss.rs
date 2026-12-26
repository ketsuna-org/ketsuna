use std::collections::HashMap;

use crate::game::grid::Grid;

#[derive(Debug, Clone)]
pub struct BossCandidate {
    pub user_id: String,
    pub territory_pct: f64,
}

/// Returns the user controlling > 15% of the total grid, if any.
pub fn compute_boss(grid: &Grid) -> Option<BossCandidate> {
    let total = grid.land_count();
    if total == 0 {
        return None;
    }

    let mut counts: HashMap<&str, usize> = HashMap::new();
    for cell in &grid.cells {
        if let Some(owner) = cell.owner_id.as_deref() {
            *counts.entry(owner).or_insert(0) += 1;
        }
    }

    let mut best: Option<(&str, usize)> = None;
    for (uid, count) in counts {
        if best.map(|(_, b)| count > b).unwrap_or(true) {
            best = Some((uid, count));
        }
    }

    best.and_then(|(uid, count)| {
        let pct = (count as f64 / total as f64) * 100.0;
        if pct >= 15.0 {
            Some(BossCandidate {
                user_id: uid.to_string(),
                territory_pct: (pct * 100.0).round() / 100.0,
            })
        } else {
            None
        }
    })
}
