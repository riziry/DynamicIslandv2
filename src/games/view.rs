//! The Games slice: each game's board as JSON for QML.

use super::*;

impl GamesState {
    pub fn to_json(&self, s: &AppSettings, t: &ThemeTokens, now: Instant) -> Value {
        let best_blocks = s.game_best.get("blocks").copied().unwrap_or(0);
        let best_merge = s.game_best.get("merge").copied().unwrap_or(0);
        let best_mines = s.game_best.get("mines").copied().unwrap_or(0);
        let best_sd = ["sudoku-easy", "sudoku-medium", "sudoku-hard"]
            .iter()
            .filter_map(|k| s.game_best.get(*k).copied().filter(|&v| v > 0))
            .min()
            .unwrap_or(0);

        let overlay = match &self.overlay {
            Some((title, sub, btn, _)) => json!({
                "active": true,
                "title": title,
                "sub": sub,
                "btn": btn,
            }),
            None => json!({ "active": false, "title": "", "sub": "", "btn": "" }),
        };

        // Blocks board (200 cells)
        let mut b_cells = vec![String::new(); BW * BH];
        if self.active_game.as_deref() == Some("blocks") {
            for r in 0..BH {
                for c in 0..BW {
                    let v = self.b_board[r][c] as usize;
                    if v > 0 && v < B_COLORS.len() {
                        b_cells[r * BW + c] = B_COLORS[v].to_qml();
                    }
                }
            }
            if !self.b_over {
                let mut gy = self.b_y;
                while self.b_fits(self.b_type, self.b_rot, self.b_x, gy + 1) {
                    gy += 1;
                }
                let ghost_col = B_COLORS[self.b_type as usize].with_alpha(0.28).to_qml();
                for (dc, dr) in Self::b_cells_of(self.b_type, self.b_rot) {
                    let c = self.b_x + dc;
                    let r = gy + dr;
                    if (0..BW as i32).contains(&c) && (0..BH as i32).contains(&r) {
                        let idx = (r as usize) * BW + (c as usize);
                        if b_cells[idx].is_empty() {
                            b_cells[idx] = ghost_col.clone();
                        }
                    }
                }
                let piece_col = B_COLORS[self.b_type as usize].to_qml();
                for (dc, dr) in Self::b_cells_of(self.b_type, self.b_rot) {
                    let c = self.b_x + dc;
                    let r = self.b_y + dr;
                    if (0..BW as i32).contains(&c) && (0..BH as i32).contains(&r) {
                        b_cells[(r as usize) * BW + (c as usize)] = piece_col.clone();
                    }
                }
            }
        }
        let mut next_cells = vec![String::new(); 16];
        if self.b_next > 0 && (self.b_next as usize) < B_COLORS.len() {
            let col = B_COLORS[self.b_next as usize].to_qml();
            for (dc, dr) in Self::b_cells_of(self.b_next, 0) {
                if (0..4).contains(&dc) && (0..4).contains(&dr) {
                    next_cells[(dr as usize) * 4 + (dc as usize)] = col.clone();
                }
            }
        }

        // Sudoku (81 cells)
        let sd_secs = if self.sd_running {
            (self.sd_elapsed + self.sd_start.elapsed()).as_secs() as i32
        } else {
            self.sd_elapsed.as_secs() as i32
        };
        let sel_val = self.sd_sel.map(|i| self.sd_val[i]).unwrap_or(0);
        let mut counts = [0i32; 10];
        for &v in &self.sd_val {
            if (1..=9).contains(&v) {
                counts[v as usize] += 1;
            }
        }
        let sd_cells: Vec<Value> = if self.active_game.as_deref() == Some("sudoku") {
            (0..81)
                .map(|i| {
                    let v = self.sd_val[i];
                    let selected = self.sd_sel == Some(i);
                    let peer = if let Some(s_idx) = self.sd_sel {
                        !selected
                            && (s_idx / 9 == i / 9
                                || s_idx % 9 == i % 9
                                || ((s_idx / 9) / 3 == (i / 9) / 3
                                    && (s_idx % 9) / 3 == (i % 9) / 3))
                    } else {
                        false
                    };
                    let same_val = !selected && v != 0 && v == sel_val;
                    json!({
                        "val": v,
                        "given": self.sd_given[i],
                        "selected": selected,
                        "peer": peer,
                        "sameVal": same_val,
                        "conflict": self.sd_conflict(i),
                    })
                })
                .collect()
        } else {
            Vec::new()
        };
        let digit_done: Vec<bool> = (1..=9).map(|d| counts[d] >= 9).collect();

        // Mines (144 cells)
        let m_secs = if !self.m_started {
            0
        } else if self.m_over {
            self.m_final_secs
        } else {
            self.m_start.elapsed().as_secs() as i32
        };
        let m_cells: Vec<Value> = if self.active_game.as_deref() == Some("mines") {
            (0..MW * MH)
                .map(|i| {
                    let show_mine = self.m_over && self.m_mine[i] && !self.m_flag[i];
                    let wrong_flag = self.m_over && self.m_flag[i] && !self.m_mine[i];
                    json!({
                        "open": self.m_open[i],
                        "flag": self.m_flag[i],
                        "mine": show_mine,
                        "adj": self.m_adj[i],
                        "hit": self.m_hit == Some(i),
                        "wrongFlag": wrong_flag,
                    })
                })
                .collect()
        } else {
            Vec::new()
        };

        // Merge (16 cells)
        let mut merge_cells = Vec::new();
        if self.active_game.as_deref() == Some("merge") {
            for r in 0..NN {
                for c in 0..NN {
                    if let Some(tile) = &self.n_grid[r][c] {
                        let bg = merge_tile_color(tile.val, t);
                        let fg = if tile.val >= 8 && bg.luminance() > 0.62 {
                            t.island
                        } else {
                            t.text
                        };
                        let popped = tile
                            .merged_at
                            .map(|at| now.saturating_duration_since(at).as_millis() < 240)
                            .unwrap_or(false);
                        merge_cells.push(json!({
                            "val": tile.val,
                            "bg": bg.to_qml(),
                            "fg": fg.to_qml(),
                            "glow": tile.val >= 128,
                            "pop": popped,
                        }));
                    } else {
                        merge_cells.push(json!({
                            "val": 0,
                            "bg": "",
                            "fg": "",
                            "glow": false,
                            "pop": false,
                        }));
                    }
                }
            }
        }
        let float_gain = self
            .n_last_gain
            .as_ref()
            .filter(|(_, at)| now.saturating_duration_since(*at).as_millis() < 750)
            .map(|(txt, _)| txt.clone())
            .unwrap_or_default();

        json!({
            "activeGame": self.active_game.clone().unwrap_or_default(),
            "pageHeight": self.height(),
            "bestBlocks": if best_blocks > 0 { format!("Best {}", fmt_thousands(best_blocks)) } else { "Play".to_string() },
            "bestSudoku": if best_sd > 0 { format!("Best {}", mmss(best_sd)) } else { "Play".to_string() },
            "bestMines": if best_mines > 0 { format!("Best {}", mmss(best_mines)) } else { "Play".to_string() },
            "bestMerge": if best_merge > 0 { format!("Best {}", fmt_thousands(best_merge)) } else { "Play".to_string() },
            "overlay": overlay,
            "blocks": {
                "cells": b_cells,
                "nextCells": next_cells,
                "score": self.b_score,
                "scoreText": fmt_thousands(self.b_score),
                "lines": self.b_lines,
                "level": self.b_level,
                "bestText": fmt_thousands(best_blocks.max(self.b_score)),
                "swapped": self.b_swapped,
                "paused": self.b_paused,
                "over": self.b_over,
                "boardScale": self.b_board_pop.value(now),
            },
            "sudoku": {
                "cells": sd_cells,
                "selected": self.sd_sel.map(|x| x as i32).unwrap_or(-1),
                "diff": self.sd_diff,
                "diffLabel": cap_first(&self.sd_diff),
                "timeText": mmss(sd_secs),
                "digitDone": digit_done,
                "busy": self.sd_busy,
                "done": self.sd_done,
            },
            "mines": {
                "cells": m_cells,
                "flagsLeft": (M_COUNT as i32) - self.m_flags,
                "timeText": mmss(m_secs),
                "over": self.m_over,
            },
            "merge": {
                "cells": merge_cells,
                "scoreText": fmt_thousands(self.n_score),
                "bestText": fmt_thousands(best_merge.max(self.n_score)),
                "canUndo": self.n_undo.is_some(),
                "over": self.n_over,
                "floatText": float_gain,
                "blockedSeq": self.n_blocked_seq,
            },
            "fx": {
                "seq": self.fx_seq,
                "game": self.fx_game,
                "kind": self.fx_kind,
                "text": self.fx_text,
                "sub": self.fx_sub,
                "power": self.fx_power,
                "cell": self.fx_cell,
                "rows": self.fx_rows,
                "cells": self.fx_cells,
            }
        })
    }
}

pub(super) fn mmss(secs: i32) -> String {
    let s = secs.max(0);
    format!("{}:{:02}", s / 60, s % 60)
}

pub(super) fn cap_first(s: &str) -> String {
    let mut c = s.chars();
    match c.next() {
        Some(f) => f.to_uppercase().collect::<String>() + c.as_str(),
        None => String::new(),
    }
}

