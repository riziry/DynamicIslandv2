//! Arcade mini-games state & QML view-model producer, one file per game:
//!
//! | file      | game                                                                          |
//! |-----------|-------------------------------------------------------------------------------|
//! | blocks.rs | Blocks (10x20, 7-bag, ghost piece, wall-kick rotation, NEXT swap, levels)     |
//! | sudoku.rs | Sudoku (9x9 unique-solution generator on a worker thread, 3 difficulties)     |
//! | mines.rs  | Mines (16x9, 22 mines, first-click safe zone, flood reveal, flags, chording)  |
//! | merge.rs  | Merge (4x4 sliding tiles, hue-wheel colors, floating +score, 1-step undo)     |
//! | input.rs  | keys and QML actions for all of them                                          |
//! | view.rs   | the Games slice (`to_json`)                                                   |
//!
//! mod.rs has the shared state (`GamesState`), opening / closing a game and the tick.

mod blocks;
mod input;
mod merge;
mod mines;
mod sudoku;
mod view;

use merge::*;
use view::*;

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
}
