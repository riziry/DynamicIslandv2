//! Games page.

use super::*;

impl AppController {
    #[allow(unused_variables)]
    pub(super) fn act_games(&mut self, action: &str, payload: Value, now: Instant) {
        match action {
            // ================================================================
            // Games
            // ================================================================
            "game:action" => {
                let id = payload
                    .get("id")
                    .and_then(|v| v.as_str())
                    .map(String::from)
                    .unwrap_or_else(|| val_str(&payload));
                let right = payload
                    .get("right")
                    .and_then(|v| v.as_bool())
                    .unwrap_or(false);
                let prev_best = self.store.s.game_best.clone();
                if self
                    .games
                    .on_action(&id, right, now, &self.sink, &mut self.store.s)
                {
                    if self.store.s.game_best != prev_best {
                        self.store.save_settings();
                    }
                    self.push_games();
                    self.push_island();
                }
            }
            "game:key" => {
                let vk = qt_key_to_vk(val_i64(&payload, 0) as i32);
                if vk != 0 {
                    let prev_best = self.store.s.game_best.clone();
                    if self
                        .games
                        .on_key(vk, now, &self.sink, &mut self.store.s)
                    {
                        if self.store.s.game_best != prev_best {
                            self.store.save_settings();
                        }
                        self.push_games();
                    }
                }
            }

            _ => {}
        }
    }
}
