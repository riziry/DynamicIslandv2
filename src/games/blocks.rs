//! Blocks: 10x20 falling blocks with a 7-bag, ghost piece, wall-kick rotation, NEXT swap and levels.

use super::*;

impl GamesState {
    pub(super) fn b_take(&mut self) -> u8 {
        if self.b_bag.is_empty() {
            let mut bag = vec![1u8, 2, 3, 4, 5, 6, 7];
            bag.shuffle(&mut rand::thread_rng());
            self.b_bag = bag;
        }
        self.b_bag.remove(0)
    }

    pub(super) fn blocks_start(&mut self, now: Instant) {
        self.b_board = [[0; BW]; BH];
        self.b_bag.clear();
        self.b_score = 0;
        self.b_lines = 0;
        self.b_level = 1;
        self.b_over = false;
        self.b_paused = false;
        self.overlay = None;
        self.b_next = self.b_take();
        self.b_spawn(&mut AppSettings::default());
        self.b_last_drop = now;
    }

    pub(super) fn b_cells_of(piece: u8, rot: u8) -> [(i32, i32); 4] {
        let s = B_SHAPES[piece as usize];
        let n = s[0];
        let mut out = [(0, 0); 4];
        for idx in 0..4 {
            let mut r = s[1 + idx * 2];
            let mut c = s[2 + idx * 2];
            for _ in 0..(rot % 4) {
                let nr = c;
                let nc = n - 1 - r;
                r = nr;
                c = nc;
            }
            out[idx] = (c, r);
        }
        out
    }

    pub(super) fn b_fits(&self, piece: u8, rot: u8, x: i32, y: i32) -> bool {
        for (dc, dr) in Self::b_cells_of(piece, rot) {
            let c = x + dc;
            let r = y + dr;
            if c < 0 || c >= BW as i32 || r >= BH as i32 {
                return false;
            }
            if r >= 0 && self.b_board[r as usize][c as usize] != 0 {
                return false;
            }
        }
        true
    }

    pub(super) fn b_spawn_pos(piece: u8) -> (i32, i32) {
        let x = if piece == 2 { 4 } else { 3 };
        let y = if piece == 1 { -1 } else { 0 };
        (x, y)
    }

    pub(super) fn b_spawn(&mut self, s: &mut AppSettings) {
        self.b_type = self.b_next;
        self.b_next = self.b_take();
        self.b_swapped = false;
        self.b_rot = 0;
        let (sx, sy) = Self::b_spawn_pos(self.b_type);
        self.b_x = sx;
        self.b_y = sy;
        if !self.b_fits(self.b_type, self.b_rot, self.b_x, self.b_y) {
            self.b_game_over(s);
        }
    }

    pub(super) fn b_swap(&mut self) {
        if self.b_swapped {
            return;
        }
        let t = self.b_next;
        let (sx, sy) = Self::b_spawn_pos(t);
        if !self.b_fits(t, 0, sx, sy) {
            return;
        }
        self.b_next = self.b_type;
        self.b_type = t;
        self.b_rot = 0;
        self.b_x = sx;
        self.b_y = sy;
        self.b_swapped = true;
    }

    pub(super) fn b_lock(&mut self, now: Instant, s: &mut AppSettings) {
        for (dc, dr) in Self::b_cells_of(self.b_type, self.b_rot) {
            let c = self.b_x + dc;
            let r = self.b_y + dr;
            if r < 0 {
                self.b_game_over(s);
                return;
            }
            self.b_board[r as usize][c as usize] = self.b_type;
        }

        // rows about to clear, in board coordinates (the UI flashes them)
        let full_rows: Vec<i32> = (0..BH)
            .filter(|&r| self.b_board[r].iter().all(|&v| v != 0))
            .map(|r| r as i32)
            .collect();

        let mut cleared = 0usize;
        let mut r = BH as i32 - 1;
        while r >= 0 {
            let ru = r as usize;
            if self.b_board[ru].iter().all(|&v| v != 0) {
                cleared += 1;
                for rr in (1..=ru).rev() {
                    self.b_board[rr] = self.b_board[rr - 1];
                }
                self.b_board[0] = [0; BW];
            } else {
                r -= 1;
            }
        }

        if cleared > 0 {
            let pts = [0, 100, 300, 500, 800][cleared.min(4)] * self.b_level;
            let old_level = self.b_level;
            self.b_score += pts;
            self.b_lines += cleared as i32;
            self.b_level = self.b_lines / 10 + 1;

            let label = ["", "", "Double", "Triple", "Quad!"][cleared.min(4)];
            self.fx(
                "lines",
                format!("+{}", fmt_thousands(pts)),
                [0.0, 0.3, 0.45, 0.65, 1.0][cleared.min(4)],
                -1,
            );
            self.fx_sub = match (label.is_empty(), self.b_level > old_level) {
                (_, true) if !label.is_empty() => format!("{} · Level {}", label, self.b_level),
                (_, true) => format!("Level {}", self.b_level),
                _ => label.to_string(),
            };
            self.fx_rows = full_rows;
            let bump = 1.0 + 0.012 * (cleared as f64);
            self.b_board_pop = Tween::from_to(
                now,
                bump,
                1.0,
                0.0,
                dur_scaled(380, s.anim_scale()),
                Ease::OutBack,
            );
        }
        self.b_spawn(s);
    }

    pub(super) fn b_game_over(&mut self, s: &mut AppSettings) {
        self.b_over = true;
        let best = s.game_best.get("blocks").copied().unwrap_or(0);
        let rec = self.b_score > best;
        if rec {
            s.game_best.insert("blocks".to_string(), self.b_score);
        }
        if rec && self.b_score > 0 {
            self.fx("best", "New best!", 0.6, -1);
        } else {
            self.fx("over", "", 1.0, -1);
        }
        let sub = format!(
            "Score {} · {} lines{}",
            fmt_thousands(self.b_score),
            self.b_lines,
            if rec || best == 0 {
                String::new()
            } else {
                format!(" · Best {}", fmt_thousands(best))
            }
        );
        self.overlay = Some((
            if rec && self.b_score > 0 {
                "New best!".to_string()
            } else {
                "Game over".to_string()
            },
            sub,
            "Play again".to_string(),
            "restart".to_string(),
        ));
    }

    pub fn blocks_set_pause(&mut self, on: bool) {
        if self.b_over {
            return;
        }
        self.b_paused = on;
        if on {
            self.overlay = Some((
                "Paused".to_string(),
                format!("Score {} · level {}", fmt_thousands(self.b_score), self.b_level),
                "Resume".to_string(),
                "resume_blocks".to_string(),
            ));
        } else {
            self.overlay = None;
            self.b_last_drop = Instant::now();
        }
    }

}
