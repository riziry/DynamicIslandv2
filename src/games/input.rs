//! Keys and QML actions for every game.

use super::*;

impl GamesState {
    pub fn on_key(&mut self, vk: u32, now: Instant, sink: &EventSink, s: &mut AppSettings) -> bool {
        match self.active_game.as_deref() {
            Some("blocks") => {
                if self.b_over {
                    if vk == 0x0D || vk == 0x20 {
                        self.blocks_start(now);
                        return true;
                    }
                    return matches!(vk, 0x25..=0x28);
                }
                if vk == 0x50 {
                    self.blocks_set_pause(!self.b_paused);
                    return true;
                }
                if self.b_paused {
                    if vk == 0x0D || vk == 0x20 {
                        self.blocks_set_pause(false);
                        return true;
                    }
                    return matches!(vk, 0x25..=0x28);
                }
                match vk {
                    0x25 => {
                        if self.b_fits(self.b_type, self.b_rot, self.b_x - 1, self.b_y) {
                            self.b_x -= 1;
                        }
                    }
                    0x27 => {
                        if self.b_fits(self.b_type, self.b_rot, self.b_x + 1, self.b_y) {
                            self.b_x += 1;
                        }
                    }
                    0x28 => {
                        if self.b_fits(self.b_type, self.b_rot, self.b_x, self.b_y + 1) {
                            self.b_y += 1;
                            self.b_score += 1;
                        } else {
                            self.b_lock(now, s);
                        }
                    }
                    0x26 | 0x58 => {
                        let nr = (self.b_rot + 1) % 4;
                        for dx in [0, -1, 1, -2, 2] {
                            if self.b_fits(self.b_type, nr, self.b_x + dx, self.b_y) {
                                self.b_rot = nr;
                                self.b_x += dx;
                                break;
                            }
                        }
                    }
                    0x20 => {
                        while self.b_fits(self.b_type, self.b_rot, self.b_x, self.b_y + 1) {
                            self.b_y += 1;
                            self.b_score += 2;
                        }
                        // a small thud; a line clear or game over from the lock replaces it
                        self.fx("drop", "", 0.16, -1);
                        self.b_lock(now, s);
                    }
                    0x43 | 0x10 | 0xA0 | 0xA1 => {
                        self.b_swap();
                    }
                    _ => return false,
                }
                true
            }
            Some("sudoku") => {
                if self.sd_done {
                    if vk == 0x0D || vk == 0x20 {
                        self.sudoku_new(sink);
                        return true;
                    }
                    return false;
                }
                if (0x31..=0x39).contains(&vk) {
                    self.sd_put((vk - 0x30) as i32, s);
                    return true;
                }
                if (0x61..=0x69).contains(&vk) {
                    self.sd_put((vk - 0x60) as i32, s);
                    return true;
                }
                if matches!(vk, 0x08 | 0x2E | 0x30 | 0x60) {
                    self.sd_put(0, s);
                    return true;
                }
                let mut sel = self.sd_sel.unwrap_or(40);
                match vk {
                    0x25 => sel = if sel % 9 == 0 { sel + 8 } else { sel - 1 },
                    0x27 => sel = if sel % 9 == 8 { sel - 8 } else { sel + 1 },
                    0x26 => sel = if sel < 9 { sel + 72 } else { sel - 9 },
                    0x28 => sel = if sel >= 72 { sel - 72 } else { sel + 9 },
                    _ => return false,
                }
                self.sd_sel = Some(sel);
                true
            }
            Some("merge") => {
                if self.n_over && (vk == 0x0D || vk == 0x20) {
                    self.merge_new(now);
                    return true;
                }
                match vk {
                    0x26 | 0x57 => self.merge_move(0, now, s),
                    0x27 | 0x44 => self.merge_move(1, now, s),
                    0x28 | 0x53 => self.merge_move(2, now, s),
                    0x25 | 0x41 => self.merge_move(3, now, s),
                    0x5A | 0x08 => self.merge_undo(),
                    _ => return false,
                }
                true
            }
            _ => false,
        }
    }

    pub fn on_action(
        &mut self,
        id: &str,
        right_click: bool,
        now: Instant,
        sink: &EventSink,
        s: &mut AppSettings,
    ) -> bool {
        if let Some(g) = id.strip_prefix("open:") {
            self.open_game(g, sink, s, now);
            return true;
        }
        if id == "back" {
            self.close_game();
            return true;
        }
        if id == "restart" {
            if let Some(cur) = self.active_game.clone() {
                self.open_game(&cur, sink, s, now);
            }
            return true;
        }
        if id == "overlay_btn" {
            if let Some((_, _, _, act)) = self.overlay.take() {
                if act == "resume_blocks" {
                    self.blocks_set_pause(false);
                } else if let Some(cur) = self.active_game.clone() {
                    self.open_game(&cur, sink, s, now);
                }
            }
            return true;
        }
        if let Some(bcmd) = id.strip_prefix("blocks:") {
            let vk = match bcmd {
                "left" => 0x25,
                "up" => 0x26,
                "right" => 0x27,
                "down" => 0x28,
                "drop" => 0x20,
                "swap" => 0x43,
                "pause" => 0x50,
                _ => 0,
            };
            if vk != 0 {
                let _ = self.on_key(vk, now, sink, s);
            }
            return true;
        }
        if let Some(idx_s) = id.strip_prefix("sd:cell:") {
            if let Ok(idx) = idx_s.parse::<usize>() {
                if idx < 81 {
                    self.sd_sel = Some(idx);
                }
            }
            return true;
        }
        if let Some(num_s) = id.strip_prefix("sd:pad:") {
            if let Ok(n) = num_s.parse::<i32>() {
                self.sd_put(n, s);
            }
            return true;
        }
        if let Some(diff) = id.strip_prefix("sd:diff:") {
            if self.sd_diff != diff || self.sd_done {
                self.sd_diff = diff.to_string();
                self.sudoku_new(sink);
            }
            return true;
        }
        if let Some(idx_s) = id.strip_prefix("mines:cell:") {
            if let Ok(idx) = idx_s.parse::<usize>() {
                self.mines_click(idx, right_click, now, s);
            }
            return true;
        }
        if let Some(dir_s) = id.strip_prefix("merge:move:") {
            if let Ok(dir) = dir_s.parse::<usize>() {
                self.merge_move(dir, now, s);
            }
            return true;
        }
        if id == "merge:undo" {
            self.merge_undo();
            return true;
        }
        false
    }

}
