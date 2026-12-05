//! To-do list and its floating / tucked window.

use super::*;
use crate::features::todos;

impl AppController {
    pub(super) fn act_todo(&mut self, action: &str, payload: Value) {
        let list = &mut self.store.todos;
        let changed = match action {
            "todo:add" => todos::add(list, &val_str(&payload), self.store.s.todo_max),
            "todo:toggle" => todos::toggle(list, val_i64(&payload, -1) as usize),
            "todo:edit" => {
                let idx = payload.get("idx").and_then(|v| v.as_u64()).unwrap_or(usize::MAX as u64) as usize;
                let txt = payload.get("text").and_then(|v| v.as_str()).unwrap_or("");
                todos::edit(list, idx, txt)
            }
            "todo:delete" => todos::delete(list, val_i64(&payload, -1) as usize),
            "todo:clearDone" => {
                todos::clear_done(list);
                true
            }
            // Pop the list out into its own always-on-top window (true), or close it (false).
            // No payload toggles.
            "todo:float" => {
                let on = match payload.get("value") {
                    Some(Value::Bool(b)) => *b,
                    _ => !self.store.s.todo_float,
                };
                self.set_todo_float(on);
                false
            }
            // The window was moved / resized (sent once the drag ends): remember it, no re-push
            // (the window already sits there) and a debounced write.
            "todo:floatGeom" => {
                let s = &mut self.store.s;
                s.todo_float_x = geom(&payload, "x", s.todo_float_x);
                s.todo_float_y = geom(&payload, "y", s.todo_float_y);
                s.todo_float_w = geom(&payload, "w", s.todo_float_w).clamp(240, 900);
                s.todo_float_h = geom(&payload, "h", s.todo_float_h).clamp(200, 1200);
                self.save_soon(400);
                false
            }
            // Tucked into an edge tab (or the tab was slid along the edge): {edge, x, y}.
            // The window already shows it; just remember it (debounced write, no re-push).
            "todo:tuck" => {
                let s = &mut self.store.s;
                s.todo_tucked = true;
                s.todo_tuck_edge = geom(&payload, "edge", s.todo_tuck_edge).clamp(0, 1);
                s.todo_tuck_x = geom(&payload, "x", s.todo_tuck_x);
                s.todo_tuck_y = geom(&payload, "y", s.todo_tuck_y);
                self.save_soon(400);
                false
            }
            "todo:untuck" => {
                self.store.s.todo_tucked = false;
                self.save_soon(400);
                false
            }
            _ => false,
        };
        if changed {
            self.store.save_todos();
            self.push_todos();
            self.push_island();
        }
    }

    fn set_todo_float(&mut self, on: bool) {
        if on != self.store.s.todo_float {
            self.store.s.todo_float = on;
            // popping it out always opens the list itself, never a leftover edge tab
            self.store.s.todo_tucked = false;
            self.store.save_settings();
            // windows first: the window reads this flag as it is created by the settings push
            self.windows.set_todo_float_from_island(on);
            self.push_windows();
            self.push_settings();
        }
        if on && self.shell.page == "todo" {
            // the list just moved out: the island closes on it (and drops the page until the
            // window closes; the next open picks its page afresh, never To-do)
            self.collapse();
        }
        // page list changed (To-do left or came back)
        self.push_island();
    }
}

/// A whole-pixel value from the payload (`default` when it's missing).
fn geom(payload: &Value, k: &str, default: i32) -> i32 {
    payload.get(k).and_then(|v| v.as_f64()).map(|f| f.round() as i32).unwrap_or(default)
}
