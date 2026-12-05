//! Mines: 16x9 with 22 mines, a safe first click, flood reveal, flags and chording.

use super::*;

impl GamesState {
    pub(super) fn mines_new(&mut self) {
        self.m_mine = [false; MW * MH];
        self.m_open = [false; MW * MH];
        self.m_flag = [false; MW * MH];
        self.m_adj = [0; MW * MH];
        self.m_started = false;
        self.m_over = false;
        self.m_hit = None;
        self.m_flags = 0;
        self.m_final_secs = 0;
        self.overlay = None;
    }

    pub(super) fn m_neighbors(idx: usize) -> Vec<usize> {
        let r = (idx / MW) as i32;
        let c = (idx % MW) as i32;
        let mut v = Vec::with_capacity(8);
        for dr in -1..=1 {
            for dc in -1..=1 {
                if dr == 0 && dc == 0 {
                    continue;
                }
                let rr = r + dr;
                let cc = c + dc;
                if rr >= 0 && rr < MH as i32 && cc >= 0 && cc < MW as i32 {
                    v.push((rr as usize) * MW + (cc as usize));
                }
            }
        }
        v
    }

    pub(super) fn m_place(&mut self, safe: usize) {
        let mut forbid: HashSet<usize> = Self::m_neighbors(safe).into_iter().collect();
        forbid.insert(safe);
        let mut spots: Vec<usize> = (0..MW * MH).filter(|i| !forbid.contains(i)).collect();
        spots.shuffle(&mut rand::thread_rng());
        for &i in spots.iter().take(M_COUNT) {
            self.m_mine[i] = true;
        }
        for i in 0..MW * MH {
            self.m_adj[i] = Self::m_neighbors(i)
                .into_iter()
                .filter(|&j| self.m_mine[j])
                .count() as u8;
        }
        self.m_started = true;
        self.m_start = Instant::now();
    }

    pub fn mines_click(&mut self, idx: usize, right_flag: bool, now: Instant, s: &mut AppSettings) {
        let _ = now;
        if idx >= MW * MH || self.m_over {
            return;
        }
        if right_flag {
            if self.m_open[idx] {
                return;
            }
            self.m_flag[idx] = !self.m_flag[idx];
            self.m_flags += if self.m_flag[idx] { 1 } else { -1 };
            return;
        }
        if self.m_flag[idx] {
            return;
        }
        if !self.m_started {
            self.m_place(idx);
        }
        if self.m_open[idx] {
            let adj = self.m_adj[idx] as usize;
            if adj > 0 {
                let flagged = Self::m_neighbors(idx)
                    .iter()
                    .filter(|&&j| self.m_flag[j])
                    .count();
                if flagged == adj {
                    for j in Self::m_neighbors(idx) {
                        if !self.m_open[j] && !self.m_flag[j] && self.m_reveal(j) {
                            return;
                        }
                    }
                    // the chord's cells ripple out from the clicked number
                    self.fx("reveal", "", 0.1, idx as i32);
                }
            }
            self.m_check_win(s);
            return;
        }
        if self.m_reveal(idx) {
            return;
        }
        self.m_check_win(s);
    }

    pub(super) fn m_reveal(&mut self, start: usize) -> bool {
        if self.m_mine[start] {
            self.fx("boom", "", 1.0, start as i32);
            self.m_over = true;
            self.m_hit = Some(start);
            self.m_final_secs = self.m_start.elapsed().as_secs() as i32;
            let cleared = self.m_open.iter().filter(|&&x| x).count();
            self.overlay = Some((
                "Boom!".to_string(),
                format!("You hit a mine · {} cells cleared", cleared),
                "Try again".to_string(),
                "restart".to_string(),
            ));
            return true;
        }
        let mut q = VecDeque::new();
        q.push_back(start);
        let mut opened = 0usize;
        while let Some(i) = q.pop_front() {
            if self.m_open[i] || self.m_flag[i] {
                continue;
            }
            self.m_open[i] = true;
            opened += 1;
            if self.m_adj[i] == 0 {
                for j in Self::m_neighbors(i) {
                    if !self.m_open[j] {
                        q.push_back(j);
                    }
                }
            }
        }
        if opened > 0 {
            // the opened area ripples out from where you clicked; big openings thump a little
            self.fx("reveal", "", if opened > 12 { (opened as f64 / 60.0).min(1.0) * 0.3 } else { 0.0 }, start as i32);
        }
        false
    }

    pub(super) fn m_check_win(&mut self, s: &mut AppSettings) {
        for i in 0..MW * MH {
            if !self.m_mine[i] && !self.m_open[i] {
                return;
            }
        }
        self.m_over = true;
        let secs = self.m_start.elapsed().as_secs() as i32;
        self.m_final_secs = secs;
        let best = s.game_best.get("mines").copied().unwrap_or(0);
        let rec = best == 0 || secs < best;
        if rec {
            s.game_best.insert("mines".to_string(), secs);
        }
        self.fx(if rec { "best" } else { "win" }, "Cleared!", 0.7, -1);
        for i in 0..MW * MH {
            if self.m_mine[i] {
                self.m_flag[i] = true;
            }
        }
        self.overlay = Some((
            if rec {
                "Cleared · new best!".to_string()
            } else {
                "Cleared!".to_string()
            },
            format!(
                "All {} mines found in {}{}",
                M_COUNT,
                mmss(secs),
                if rec {
                    String::new()
                } else {
                    format!(" · Best {}", mmss(best))
                }
            ),
            "Play again".to_string(),
            "restart".to_string(),
        ));
    }

}
