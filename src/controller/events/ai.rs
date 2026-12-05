//! AI chat events (status, streaming, models, usage) and the Sudoku generator.

use super::*;

impl AppController {
    pub(super) fn on_ai_event(&mut self, ev: AppEvent) {
        let now = Instant::now();
        match ev {
            AppEvent::AiStatusUpdated(map) => {
                self.ai.on_status(map);
                self.push_ai();
            }
            AppEvent::AiThinking => {
                self.ai.on_thinking();
                self.push_ai();
            }
            AppEvent::AiStreamDelta(delta) => {
                if self.ai.on_delta(&delta, now) {
                    self.push_ai();
                }
            }
            AppEvent::AiDone { provider, model, method, reply, blocks, new_session, err, action } => {
                self.ai.on_done(provider, model, method, reply, blocks, new_session, err, &action);
                self.push_ai();
            }
            AppEvent::AiModelsLoaded { provider, models } => {
                self.ai.on_models(provider, models);
                self.push_ai();
            }
            AppEvent::AiUsageLoaded { provider, usage } => {
                self.ai.on_usage(provider, usage);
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
