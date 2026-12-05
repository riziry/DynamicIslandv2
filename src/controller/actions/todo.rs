//! To-do list and its floating / tucked window.

use super::*;

impl AppController {
    #[allow(unused_variables)]
    pub(super) fn act_todo(&mut self, action: &str, payload: Value, now: Instant) {
        match action {
            // ================================================================
            // To-dos
            // ================================================================
            "todo:add" => {
                let txt = val_str(&payload).trim().to_string();
                if txt.is_empty() {
                    return;
                }
                if self.store.todos.len() >= self.store.s.todo_max.max(1) as usize {
                    return;
                }
                let first_done = self
                    .store
                    .todos
                    .iter()
                    .position(|t| t.done)
                    .unwrap_or(self.store.todos.len());
                self.store.todos.insert(first_done, TodoItem::new(txt));
                self.store.save_todos();
                self.push_todos();
                self.push_island();
            }
            "todo:toggle" => {
                let idx = val_i64(&payload, -1) as usize;
                if let Some(it) = self.store.todos.get_mut(idx) {
                    it.done = !it.done;
                    // Sort open items above completed items while preserving relative order
                    self.store.todos.sort_by_key(|t| t.done);
                    self.store.save_todos();
                    self.push_todos();
                    self.push_island();
                }
            }
            "todo:edit" => {
                let idx = payload
                    .get("idx")
                    .and_then(|v| v.as_u64())
                    .unwrap_or(usize::MAX as u64) as usize;
                let txt = payload
                    .get("text")
                    .and_then(|v| v.as_str())
                    .unwrap_or("")
                    .trim()
                    .to_string();
                if idx < self.store.todos.len() {
                    if txt.is_empty() {
                        self.store.todos.remove(idx);
                    } else {
                        self.store.todos[idx].text = txt;
                    }
                    self.store.save_todos();
                    self.push_todos();
                    self.push_island();
                }
            }
            "todo:delete" => {
                let idx = val_i64(&payload, -1) as usize;
                if idx < self.store.todos.len() {
                    self.store.todos.remove(idx);
                    self.store.save_todos();
                    self.push_todos();
                    self.push_island();
                }
            }
            "todo:clearDone" => {
                self.store.todos.retain(|t| !t.done);
                self.store.save_todos();
                self.push_todos();
                self.push_island();
            }
            // Pop the list out into its own always-on-top window (true), or close it (false).
            // No payload toggles.
            "todo:float" => {
                let on = match payload.get("value") {
                    Some(Value::Bool(b)) => *b,
                    _ => !self.store.s.todo_float,
                };
                if on != self.store.s.todo_float {
                    self.store.s.todo_float = on;
                    // popping it out always opens the list itself, never a leftover edge tab
                    self.store.s.todo_tucked = false;
                    self.store.save_settings();
                    // windows first: the window reads this flag as it is created by the settings push
                    self.todo_float_from_island = on;
                    self.push_windows();
                    self.push_settings();
                }
                if on && self.current_page == "todo" {
                    // the list just moved out: the island closes on it (and drops the page until
                    // the window closes; the next open picks its page afresh, never To-do)
                    self.collapse();
                }
                // page list changed (To-do left or came back)
                self.push_island();
            }
            // The window was moved / resized (sent once the drag ends): remember it, no re-push
            // (the window already sits there) and a debounced write.
            "todo:floatGeom" => {
                let g = |k: &str, d: i32| {
                    payload
                        .get(k)
                        .and_then(|v| v.as_f64())
                        .map(|f| f.round() as i32)
                        .unwrap_or(d)
                };
                let s = &mut self.store.s;
                s.todo_float_x = g("x", s.todo_float_x);
                s.todo_float_y = g("y", s.todo_float_y);
                s.todo_float_w = g("w", s.todo_float_w).clamp(240, 900);
                s.todo_float_h = g("h", s.todo_float_h).clamp(200, 1200);
                self.settings_save_due = Some(now + Duration::from_millis(400));
            }
            // Tucked into an edge tab (or the tab was slid along the edge): {edge, x, y}.
            // The window already shows it; just remember it (debounced write, no re-push).
            "todo:tuck" => {
                let g = |k: &str, d: i32| {
                    payload
                        .get(k)
                        .and_then(|v| v.as_f64())
                        .map(|f| f.round() as i32)
                        .unwrap_or(d)
                };
                let s = &mut self.store.s;
                s.todo_tucked = true;
                s.todo_tuck_edge = g("edge", s.todo_tuck_edge).clamp(0, 1);
                s.todo_tuck_x = g("x", s.todo_tuck_x);
                s.todo_tuck_y = g("y", s.todo_tuck_y);
                self.settings_save_due = Some(now + Duration::from_millis(400));
            }
            "todo:untuck" => {
                self.store.s.todo_tucked = false;
                self.settings_save_due = Some(now + Duration::from_millis(400));
            }

            _ => {}
        }
    }
}
