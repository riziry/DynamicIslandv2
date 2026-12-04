// Arcade mini-games state & QML view-model producer:
// 1. Blocks (10x20 Tetris with 7-bag, ghost piece, wall-kick rotation, NEXT swap, levels)
// 2. Sudoku (9x9 unique-solution generator on worker thread, 3 difficulties, conflict detection)
// 3. Mines (16x9, 22 mines, first-click safe zone, flood reveal, flags & chording)
// 4. Merge (4x4 2048 sliding puzzle with hue-wheel colors, floating +score, 1-step undo)

use crate::physics::{dur_scaled, fmt_thousands, Ease, Tween};
use crate::services::{AppEvent, EventSink};
use crate::store::AppSettings;
use crate::theme::{Color, ThemeTokens};
use rand::seq::SliceRandom;
use rand::Rng;
use serde_json::{json, Value};
use std::collections::{HashSet, VecDeque};
use std::thread;
use std::time::{Duration, Instant};

const BW: usize = 10;
const BH: usize = 20;

const B_COLORS: [Color; 8] = [
    Color::TRANSPARENT,
    Color::rgb(0x7a, 0xa2, 0xf7), // I
    Color::rgb(0xe0, 0xaf, 0x68), // O
    Color::rgb(0xbb, 0x9a, 0xf7), // T
    Color::rgb(0x9e, 0xce, 0x6a), // S
    Color::rgb(0xf7, 0x76, 0x8e), // Z
    Color::rgb(0x7d, 0xcf, 0xff), // J
    Color::rgb(0xff, 0x9e, 0x64), // L
];

const B_SHAPES: [&[i32]; 8] = [
    &[],
    &[4, 1, 0, 1, 1, 1, 2, 1, 3], // I
    &[2, 0, 0, 0, 1, 1, 0, 1, 1], // O
    &[3, 0, 1, 1, 0, 1, 1, 1, 2], // T
    &[3, 0, 1, 0, 2, 1, 0, 1, 1], // S
    &[3, 0, 0, 0, 1, 1, 1, 1, 2], // Z
    &[3, 0, 0, 1, 0, 1, 1, 1, 2], // J
    &[3, 0, 2, 1, 0, 1, 1, 1, 2], // L
];

const MW: usize = 16;
const MH: usize = 9;
const M_COUNT: usize = 22;

const NN: usize = 4;

#[derive(Clone, Debug)]
struct MergeTile {
    val: i32,
    merged_at: Option<Instant>,
    spawned_at: Option<Instant>,
}

pub struct GamesState {
    pub active_game: Option<String>, // None = 4-card menu, Some("blocks"|"sudoku"|"mines"|"merge")
    overlay: Option<(String, String, String, String)>, // (title, sub, btn_label, action_id)

    // Blocks
    b_board: [[u8; BW]; BH],
    b_type: u8,
    b_rot: u8,
    b_x: i32,
    b_y: i32,
    b_next: u8,
    b_bag: Vec<u8>,
    b_score: i32,
    b_lines: i32,
    b_level: i32,
    b_over: bool,
    pub b_paused: bool,
    b_swapped: bool,
    b_last_drop: Instant,
    b_board_pop: Tween,

    // Sudoku
    sd_sol: [i32; 81],
    sd_val: [i32; 81],
    sd_given: [bool; 81],
    sd_sel: Option<usize>,
    pub sd_diff: String,
    sd_start: Instant,
    sd_elapsed: Duration,
    sd_running: bool,
    sd_done: bool,
    sd_busy: bool,

    // Mines
    m_mine: [bool; MW * MH],
    m_open: [bool; MW * MH],
    m_flag: [bool; MW * MH],
    m_adj: [u8; MW * MH],
    m_started: bool,
    m_over: bool,
    m_hit: Option<usize>,
    m_flags: i32,
    m_start: Instant,
    m_final_secs: i32,

    // Merge
    n_grid: [[Option<MergeTile>; NN]; NN],
    n_score: i32,
    n_top: i32,
    n_undo: Option<([[i32; NN]; NN], i32)>,
    n_over: bool,
    n_last_gain: Option<(String, Instant)>,
    n_blocked_seq: u32,
    n_won: bool,

    // One-shot effect for the UI (score pop-ups, board shake, flashes). `fx_seq` bumps on every
    // new effect; the other fields describe the latest one.
    fx_seq: u32,
    fx_game: String,
    fx_kind: &'static str,
    fx_text: String,
    fx_sub: String,
    fx_power: f64,
    fx_cell: i32,
    fx_rows: Vec<i32>,
    fx_cells: Vec<i32>,
}

impl GamesState {
    pub fn new() -> Self {
        let now = Instant::now();
        Self {
            active_game: None,
            overlay: None,
            b_board: [[0; BW]; BH],
            b_type: 1,
            b_rot: 0,
            b_x: 3,
            b_y: 0,
            b_next: 2,
            b_bag: Vec::new(),
            b_score: 0,
            b_lines: 0,
            b_level: 1,
            b_over: false,
            b_paused: false,
            b_swapped: false,
            b_last_drop: now,
            b_board_pop: Tween::settled(1.0),
            sd_sol: [0; 81],
            sd_val: [0; 81],
            sd_given: [false; 81],
            sd_sel: None,
            sd_diff: "easy".to_string(),
            sd_start: now,
            sd_elapsed: Duration::ZERO,
            sd_running: false,
            sd_done: false,
            sd_busy: false,
            m_mine: [false; MW * MH],
            m_open: [false; MW * MH],
            m_flag: [false; MW * MH],
            m_adj: [0; MW * MH],
            m_started: false,
            m_over: false,
            m_hit: None,
            m_flags: 0,
            m_start: now,
            m_final_secs: 0,
            n_grid: std::array::from_fn(|_| std::array::from_fn(|_| None)),
            n_score: 0,
            n_top: 0,
            n_undo: None,
            n_over: false,
            n_last_gain: None,
            n_blocked_seq: 0,
            n_won: false,
            fx_seq: 0,
            fx_game: String::new(),
            fx_kind: "",
            fx_text: String::new(),
            fx_sub: String::new(),
            fx_power: 0.0,
            fx_cell: -1,
            fx_rows: Vec::new(),
            fx_cells: Vec::new(),
        }
    }

    pub fn height(&self) -> f64 {
        match self.active_game.as_deref() {
            Some("blocks") => 302.0,
            Some("sudoku") => 284.0,
            Some("mines") => 272.0,
            Some("merge") => 330.0,
            _ => 200.0,
        }
    }

    /// Queue a one-shot visual effect for the UI. `power` (0..1) scales shake / flash strength;
    /// `cell` is the board cell the effect starts from (-1 = whole board).
    fn fx(&mut self, kind: &'static str, text: impl Into<String>, power: f64, cell: i32) {
        if crate::app_info::debug_enabled() {
            crate::app_info::log_trace(&format!("game fx {} power={:.2} cell={}", kind, power, cell));
        }
        self.fx_seq = self.fx_seq.wrapping_add(1);
        self.fx_game = self.active_game.clone().unwrap_or_default();
        self.fx_kind = kind;
        self.fx_text = text.into();
        self.fx_sub.clear();
        self.fx_power = power.clamp(0.0, 1.0);
        self.fx_cell = cell;
        self.fx_rows.clear();
        self.fx_cells.clear();
    }

    /// Cells of the Sudoku row, column and 3×3 box through `idx` that are now completely and
    /// correctly filled (for the "unit complete" sweep).
    fn sd_completed_units(&self, idx: usize) -> Vec<i32> {
        let (r, c) = (idx / 9, idx % 9);
        let (br, bc) = (r / 3 * 3, c / 3 * 3);
        let units: [Vec<usize>; 3] = [
            (0..9).map(|k| r * 9 + k).collect(),
            (0..9).map(|k| k * 9 + c).collect(),
            (0..9).map(|k| (br + k / 3) * 9 + bc + k % 3).collect(),
        ];
        let mut out: Vec<i32> = Vec::new();
        for unit in units.iter() {
            if unit.iter().all(|&i| self.sd_val[i] != 0 && self.sd_val[i] == self.sd_sol[i]) {
                for &i in unit {
                    if !out.contains(&(i as i32)) {
                        out.push(i as i32);
                    }
                }
            }
        }
        out
    }

    pub fn open_game(&mut self, id: &str, sink: &EventSink, _s: &mut AppSettings, now: Instant) {
        self.overlay = None;
        if id == "menu" || id.is_empty() {
            self.active_game = None;
            return;
        }
        self.active_game = Some(id.to_string());
        match id {
            "blocks" => self.blocks_start(now),
            "sudoku" => self.sudoku_new(sink),
            "mines" => self.mines_new(),
            "merge" => self.merge_new(now),
            _ => self.active_game = None,
        }
    }

    pub fn close_game(&mut self) {
        self.active_game = None;
        self.overlay = None;
        self.sd_running = false;
    }

    pub fn on_page_hidden(&mut self) {
        if self.active_game.as_deref() == Some("blocks") && !self.b_over && !self.b_paused {
            self.blocks_set_pause(true);
        }
        if self.active_game.as_deref() == Some("sudoku") && self.sd_running {
            self.sd_elapsed += self.sd_start.elapsed();
            self.sd_running = false;
        }
    }

    pub fn on_page_shown(&mut self) {
        if self.active_game.as_deref() == Some("sudoku")
            && !self.sd_done
            && !self.sd_busy
            && !self.sd_running
        {
            self.sd_start = Instant::now();
            self.sd_running = true;
        }
    }

    pub fn on_escape(&mut self) -> bool {
        let Some(g) = self.active_game.as_deref() else {
            return false;
        };
        if g == "blocks" && !self.b_over && !self.b_paused {
            self.blocks_set_pause(true);
            return true;
        }
        self.close_game();
        true
    }

    pub fn needs_fast_tick(&self) -> bool {
        matches!(self.active_game.as_deref(), Some("blocks")) && !self.b_over && !self.b_paused
    }

    pub fn tick(&mut self, now: Instant, s: &mut AppSettings) -> bool {
        if self.active_game.as_deref() == Some("blocks") && !self.b_over && !self.b_paused {
            let interval_ms = (800 - (self.b_level - 1) * 70).max(90) as u64;
            if now.saturating_duration_since(self.b_last_drop) >= Duration::from_millis(interval_ms)
            {
                self.b_last_drop = now;
                if self.b_fits(self.b_type, self.b_rot, self.b_x, self.b_y + 1) {
                    self.b_y += 1;
                } else {
                    self.b_lock(now, s);
                }
                return true;
            }
        }
        false
    }

    fn b_take(&mut self) -> u8 {
        if self.b_bag.is_empty() {
            let mut bag = vec![1u8, 2, 3, 4, 5, 6, 7];
            bag.shuffle(&mut rand::thread_rng());
            self.b_bag = bag;
        }
        self.b_bag.remove(0)
    }

    fn blocks_start(&mut self, now: Instant) {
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

    fn b_cells_of(piece: u8, rot: u8) -> [(i32, i32); 4] {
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

    fn b_fits(&self, piece: u8, rot: u8, x: i32, y: i32) -> bool {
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

    fn b_spawn_pos(piece: u8) -> (i32, i32) {
        let x = if piece == 2 { 4 } else { 3 };
        let y = if piece == 1 { -1 } else { 0 };
        (x, y)
    }

    fn b_spawn(&mut self, s: &mut AppSettings) {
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

    fn b_swap(&mut self) {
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

    fn b_lock(&mut self, now: Instant, s: &mut AppSettings) {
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

    fn b_game_over(&mut self, s: &mut AppSettings) {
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

    fn sd_conflict(&self, idx: usize) -> bool {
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

    fn sd_put(&mut self, num: i32, s: &mut AppSettings) {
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

    fn mines_new(&mut self) {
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

    fn m_neighbors(idx: usize) -> Vec<usize> {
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

    fn m_place(&mut self, safe: usize) {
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

    fn m_reveal(&mut self, start: usize) -> bool {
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

    fn m_check_win(&mut self, s: &mut AppSettings) {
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

    fn merge_new(&mut self, now: Instant) {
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

    fn n_spawn(&mut self, now: Instant) {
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

    fn n_can_move(&self) -> bool {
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

fn merge_tile_color(v: i32, t: &ThemeTokens) -> Color {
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

fn mmss(secs: i32) -> String {
    let s = secs.max(0);
    format!("{}:{:02}", s / 60, s % 60)
}

fn cap_first(s: &str) -> String {
    let mut c = s.chars();
    match c.next() {
        Some(f) => f.to_uppercase().collect::<String>() + c.as_str(),
        None => String::new(),
    }
}

fn sd_mask(g: &[i32; 81], i: usize) -> u16 {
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

fn sd_fill(g: &mut [i32; 81], i: usize, rng: &mut impl Rng) -> bool {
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

fn sd_count(g: &mut [i32; 81], limit: i32) -> i32 {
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
