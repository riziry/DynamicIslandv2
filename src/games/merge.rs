//! Merge: the 4x4 sliding-tiles puzzle with hue-wheel colors, floating +score and one undo.

use super::*;

impl GamesState {
    pub(super) fn merge_new(&mut self, now: Instant) {
        self.n_grid = std::array::from_fn(|_| std::array::from_fn(|_| None));
        self.n_score = 0;
        self.n_top = 0;
        self.n_over = false;
        self.n_undo = None;
        self.n_last_gain = None;
        self.n_won = false;
        self.overlay = None;
        self.n_spawn(now);
        self.n_spawn(now);
    }

    pub(super) fn n_spawn(&mut self, now: Instant) {
        let mut free = Vec::new();
        for r in 0..NN {
            for c in 0..NN {
                if self.n_grid[r][c].is_none() {
                    free.push((r, c));
                }
            }
        }
        if free.is_empty() {
            return;
        }
        let mut rng = rand::thread_rng();
        let &(r, c) = free.choose(&mut rng).unwrap();
        let val = if rng.gen_range(0..10) == 0 { 4 } else { 2 };
        if val > self.n_top {
            self.n_top = val;
        }
        self.n_grid[r][c] = Some(MergeTile {
            val,
            merged_at: None,
            spawned_at: Some(now),
        });
    }

    /// `dir`: 0 up, 1 right, 2 down, 3 left
    pub fn merge_move(&mut self, dir: usize, now: Instant, s: &mut AppSettings) {
        if self.n_over {
            return;
        }
        let mut snap = [[0i32; NN]; NN];
        for r in 0..NN {
            for c in 0..NN {
                snap[r][c] = self.n_grid[r][c].as_ref().map(|t| t.val).unwrap_or(0);
            }
        }
        let snap_score = self.n_score;
        let prev_top = self.n_top;
        // for effects: every cell that merged this move, and the biggest tile made
        let mut merged_cells: Vec<i32> = Vec::new();
        let mut top_merge = 0i32;
        let mut top_cell = -1i32;

        let mut next: [[Option<MergeTile>; NN]; NN] =
            std::array::from_fn(|_| std::array::from_fn(|_| None));
        let mut moved = false;
        let mut gained = 0i32;

        for line in 0..NN {
            let coords: Vec<(usize, usize)> = (0..NN)
                .map(|k| match dir {
                    0 => (k, line),
                    2 => (NN - 1 - k, line),
                    3 => (line, k),
                    _ => (line, NN - 1 - k),
                })
                .collect();

            let mut dest = 0usize;
            let mut last_pos: Option<(usize, usize)> = None;
            let mut last_merged = false;

            for &(rr, cc) in &coords {
                let Some(mut tile) = self.n_grid[rr][cc].take() else {
                    continue;
                };
                tile.spawned_at = None;
                tile.merged_at = None;

                if let Some((lr, lc)) = last_pos {
                    if !last_merged {
                        let same_val = next[lr][lc]
                            .as_ref()
                            .map(|lt| lt.val == tile.val)
                            .unwrap_or(false);
                        if same_val {
                            if let Some(lt) = next[lr][lc].as_mut() {
                                lt.val *= 2;
                                lt.merged_at = Some(now);
                                gained += lt.val;
                                merged_cells.push((lr * NN + lc) as i32);
                                if lt.val > top_merge {
                                    top_merge = lt.val;
                                    top_cell = (lr * NN + lc) as i32;
                                }
                                if lt.val > self.n_top {
                                    self.n_top = lt.val;
                                }
                            }
                            last_merged = true;
                            moved = true;
                            continue;
                        }
                    }
                }

                let (dr, dc) = coords[dest];
                dest += 1;
                if dr != rr || dc != cc {
                    moved = true;
                }
                next[dr][dc] = Some(tile);
                last_pos = Some((dr, dc));
                last_merged = false;
            }
        }

        if !moved {
            self.n_grid = next;
            self.n_blocked_seq = self.n_blocked_seq.wrapping_add(1);
            self.fx("blocked", "", 0.22, -1);
            return;
        }

        self.n_grid = next;
        self.n_undo = Some((snap, snap_score));
        self.n_score += gained;
        if gained > 0 {
            self.n_last_gain = Some((format!("+{}", fmt_thousands(gained)), now));
        }
        if gained > 0 {
            if top_merge >= 2048 && prev_top < 2048 && !self.n_won {
                self.n_won = true;
                self.fx("win", "2048!", 1.0, top_cell);
            } else {
                // strength grows with the biggest tile made (128+ starts to shake the board)
                let p = ((top_merge as f64).log2() / 11.0).clamp(0.1, 1.0);
                self.fx("merge", format!("+{}", fmt_thousands(gained)), p, top_cell);
            }
            self.fx_cells = merged_cells;
        }
        self.n_spawn(now);
        if self.n_score > s.game_best.get("merge").copied().unwrap_or(0) {
            s.game_best.insert("merge".to_string(), self.n_score);
        }
        if !self.n_can_move() {
            self.n_over = true;
            let best = s.game_best.get("merge").copied().unwrap_or(0);
            let rec = self.n_score >= best && self.n_score > 0;
            if rec {
                self.fx("best", "New best!", 0.6, -1);
            } else {
                self.fx("over", "", 0.9, -1);
            }
            self.overlay = Some((
                if rec {
                    "New best!".to_string()
                } else {
                    "No moves left".to_string()
                },
                format!(
                    "Score {} · top tile {}{}",
                    fmt_thousands(self.n_score),
                    self.n_top,
                    if rec {
                        String::new()
                    } else {
                        format!(" · Best {}", fmt_thousands(best))
                    }
                ),
                "Play again".to_string(),
                "restart".to_string(),
            ));
        }
    }

    pub(super) fn n_can_move(&self) -> bool {
        for r in 0..NN {
            for c in 0..NN {
                let Some(t) = &self.n_grid[r][c] else {
                    return true;
                };
                if c + 1 < NN
                    && self.n_grid[r][c + 1]
                        .as_ref()
                        .map(|o| o.val == t.val)
                        .unwrap_or(false)
                {
                    return true;
                }
                if r + 1 < NN
                    && self.n_grid[r + 1][c]
                        .as_ref()
                        .map(|o| o.val == t.val)
                        .unwrap_or(false)
                {
                    return true;
                }
            }
        }
        false
    }

    pub fn merge_undo(&mut self) {
        let Some((snap, score)) = self.n_undo.take() else {
            return;
        };
        self.overlay = None;
        self.n_over = false;
        self.n_score = score;
        self.n_top = 0;
        self.n_grid = std::array::from_fn(|r| {
            std::array::from_fn(|c| {
                let v = snap[r][c];
                if v > 0 {
                    if v > self.n_top {
                        self.n_top = v;
                    }
                    Some(MergeTile {
                        val: v,
                        merged_at: None,
                        spawned_at: None,
                    })
                } else {
                    None
                }
            })
        });
    }

}

pub(super) fn merge_tile_color(v: i32, t: &ThemeTokens) -> Color {
    let mut k = 0i32;
    while (1i64 << (k + 1)) <= v as i64 {
        k += 1;
    }
    if k <= 1 {
        return t.text.with_alpha(0.10);
    }
    if k == 2 {
        return t.text.with_alpha(0.17);
    }
    let (h, _, _) = t.accent.to_hsl();
    let f = ((k - 3) as f64 / 8.0).min(1.0);
    Color::hsl(
        h + (k - 3) as f64 * 0.085,
        (0.55 + 0.35 * f).min(0.9),
        0.56 - 0.1 * f,
    )
}

