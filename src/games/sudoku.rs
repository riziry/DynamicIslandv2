//! Sudoku: 9x9 unique-solution puzzles generated on a worker thread, 3 difficulties, conflicts.

use super::*;

impl GamesState {
    pub fn sudoku_new(&mut self, sink: &EventSink) {
        if self.sd_busy {
            return;
        }
        self.sd_busy = true;
        self.sd_done = false;
        self.sd_running = false;
        self.sd_sel = None;
        self.overlay = None;
        self.sd_val = [0; 81];

        let diff = self.sd_diff.clone();
        let sink = sink.clone();
        thread::spawn(move || {
            let mut rng = rand::thread_rng();
            let mut full = [0i32; 81];
            sd_fill(&mut full, 0, &mut rng);
            let mut puz = full;
            let target = match diff.as_str() {
                "medium" => 46,
                "hard" => 53,
                _ => 38,
            };
            let mut order: Vec<usize> = (0..81).collect();
            order.shuffle(&mut rng);
            let mut removed = 0;
            for pos in order {
                if removed >= target {
                    break;
                }
                let saved = puz[pos];
                puz[pos] = 0;
                let mut copy = puz;
                if sd_count(&mut copy, 2) != 1 {
                    puz[pos] = saved;
                } else {
                    removed += 1;
                }
            }
            sink.send(AppEvent::SudokuGenerated {
                diff,
                sol: full,
                puz,
            });
        });
    }

    pub fn apply_sudoku_generated(&mut self, sol: [i32; 81], puz: [i32; 81]) {
        self.sd_busy = false;
        if self.active_game.as_deref() != Some("sudoku") {
            return;
        }
        self.sd_sol = sol;
        self.sd_val = puz;
        for i in 0..81 {
            self.sd_given[i] = puz[i] != 0;
        }
        self.sd_elapsed = Duration::ZERO;
        self.sd_start = Instant::now();
        self.sd_running = true;
    }

    pub(super) fn sd_conflict(&self, idx: usize) -> bool {
        let v = self.sd_val[idx];
        if v == 0 {
            return false;
        }
        let r = idx / 9;
        let c = idx % 9;
        for k in 0..9 {
            if k != c && self.sd_val[r * 9 + k] == v {
                return true;
            }
            if k != r && self.sd_val[k * 9 + c] == v {
                return true;
            }
        }
        let br = (r / 3) * 3;
        let bc = (c / 3) * 3;
        for dy in 0..3 {
            for dx in 0..3 {
                let j = (br + dy) * 9 + bc + dx;
                if j != idx && self.sd_val[j] == v {
                    return true;
                }
            }
        }
        false
    }

    pub(super) fn sd_put(&mut self, num: i32, s: &mut AppSettings) {
        if self.sd_busy || self.sd_done {
            return;
        }
        let Some(sel) = self.sd_sel else { return };
        if self.sd_given[sel] {
            return;
        }
        self.sd_val[sel] = num;
        if num != 0 {
            if self.sd_conflict(sel) {
                self.fx("conflict", "", 0.25, sel as i32);
            } else {
                let unit_cells = self.sd_completed_units(sel);
                if unit_cells.is_empty() {
                    self.fx("place", "", 0.0, sel as i32);
                } else {
                    self.fx("unit", "", 0.2, sel as i32);
                    self.fx_cells = unit_cells;
                }
            }
        }
        if self.sd_val == self.sd_sol && self.sd_sol[0] != 0 {
            self.sd_done = true;
            let total_d = if self.sd_running {
                self.sd_running = false;
                self.sd_elapsed + self.sd_start.elapsed()
            } else {
                self.sd_elapsed
            };
            let secs = total_d.as_secs() as i32;
            let key = format!("sudoku-{}", self.sd_diff);
            let best = s.game_best.get(&key).copied().unwrap_or(0);
            let rec = best == 0 || secs < best;
            if rec {
                s.game_best.insert(key, secs);
            }
            self.fx(if rec { "best" } else { "win" }, "Solved!", 0.7, sel as i32);
            let diff_cap = cap_first(&self.sd_diff);
            let sub = format!(
                "{} in {}{}",
                diff_cap,
                mmss(secs),
                if rec {
                    String::new()
                } else {
                    format!(" · Best {}", mmss(best))
                }
            );
            self.overlay = Some((
                if rec {
                    "Solved · new best!".to_string()
                } else {
                    "Solved!".to_string()
                },
                sub,
                "New puzzle".to_string(),
                "restart".to_string(),
            ));
        }
    }

}

pub(super) fn sd_mask(g: &[i32; 81], i: usize) -> u16 {
    let r = i / 9;
    let c = i % 9;
    let mut used = 0u16;
    for k in 0..9 {
        used |= 1 << g[r * 9 + k];
        used |= 1 << g[k * 9 + c];
    }
    let br = (r / 3) * 3;
    let bc = (c / 3) * 3;
    for dy in 0..3 {
        for dx in 0..3 {
            used |= 1 << g[(br + dy) * 9 + bc + dx];
        }
    }
    !used & 0x3FE
}

pub(super) fn sd_fill(g: &mut [i32; 81], i: usize, rng: &mut impl Rng) -> bool {
    if i == 81 {
        return true;
    }
    let mut digits = [1, 2, 3, 4, 5, 6, 7, 8, 9];
    digits.shuffle(rng);
    let mask = sd_mask(g, i);
    for d in digits {
        if (mask & (1 << d)) != 0 {
            g[i] = d;
            if sd_fill(g, i + 1, rng) {
                return true;
            }
            g[i] = 0;
        }
    }
    false
}

pub(super) fn sd_count(g: &mut [i32; 81], limit: i32) -> i32 {
    let mut best: Option<usize> = None;
    let mut best_n = 10u32;
    let mut best_mask = 0u16;
    for i in 0..81 {
        if g[i] != 0 {
            continue;
        }
        let m = sd_mask(g, i);
        let n = m.count_ones();
        if n == 0 {
            return 0;
        }
        if n < best_n {
            best_n = n;
            best = Some(i);
            best_mask = m;
        }
    }
    let Some(pos) = best else {
        return 1;
    };
    let mut cnt = 0;
    for d in 1..=9 {
        if cnt >= limit {
            break;
        }
        if (best_mask & (1 << d)) != 0 {
            g[pos] = d;
            cnt += sd_count(g, limit - cnt);
            g[pos] = 0;
        }
    }
    cnt
}
