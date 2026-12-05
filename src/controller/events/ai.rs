//! AI chat events (status, streaming, models, usage) and the Sudoku generator.

use super::*;

impl AppController {
    #[allow(unused_variables)]
    pub(super) fn on_ai_event(&mut self, ev: AppEvent) {
        let now = Instant::now();
        match ev {
            AppEvent::AiStatusUpdated(map) => {
                if let Some(ai) = &mut self.ai {
                    ai.statuses = map;
                }
                if self.ai_status_checking {
                    self.ai_status_checking = false;
                    self.ai_status_checked_at = Local::now().format("%H:%M:%S").to_string();
                }
                self.push_ai();
            }
            AppEvent::AiThinking => {
                self.ai_thinking = true;
                self.push_ai();
            }
            AppEvent::AiStreamDelta(delta) => {
                self.ai_thinking = false;
                self.ai_stream_buf.push_str(&delta);
                if now.saturating_duration_since(self.ai_last_stream_push)
                    >= Duration::from_millis(65)
                {
                    self.ai_last_stream_push = now;
                    self.push_ai();
                }
            }
            AppEvent::AiDone {
                provider,
                model,
                method,
                reply,
                blocks,
                new_session,
                err,
                action,
            } => {
                self.ai_thinking = false;
                self.ai_stream_buf.clear();
                self.ai_error = if action == "cancelled" {
                    String::new()
                } else {
                    err.clone().unwrap_or_default()
                };
                if let Some(ai) = &mut self.ai {
                    ai.complete_turn(provider, model, method, reply, blocks, new_session, &err);
                }
                self.push_ai();
            }
            AppEvent::AiModelsLoaded { provider, models } => {
                self.ai_models_cache.insert(provider, models);
                self.push_ai();
            }
            AppEvent::AiUsageLoaded { provider, usage } => {
                self.ai_usage_cache.insert(provider, usage);
                self.push_ai();
            }
            AppEvent::SudokuGenerated { diff: _, sol, puz } => {
                self.games.apply_sudoku_generated(sol, puz);
                self.push_games();
                self.push_island();
            }
            _ => {}
        }
    }
}
