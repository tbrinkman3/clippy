use clippy_core::db::Database;
use eframe::egui;

pub fn filter_items(items: &[String], query: &str) -> Vec<String> {
    if query.is_empty() {
        return items.to_vec();
    }
    let q = query.to_lowercase();
    items
        .iter()
        .filter(|s| s.to_lowercase().contains(&q))
        .cloned()
        .collect()
}

pub struct ClippyApp {
    items: Vec<String>,
    query: String,
    selected: usize,
    #[allow(dead_code)]
    db: Database,
    should_close: bool,
    first_frame: bool,
}

impl ClippyApp {
    pub fn new(db: Database, max_history: usize) -> Self {
        let items = db
            .list_items(None, max_history)
            .into_iter()
            .map(|i| i.content)
            .collect();
        Self {
            items,
            query: String::new(),
            selected: 0,
            db,
            should_close: false,
            first_frame: true,
        }
    }

    fn copy_selected(&mut self, filtered: &[String]) {
        if filtered.is_empty() {
            return;
        }
        let idx = self.selected.min(filtered.len().saturating_sub(1));
        if let Ok(mut cb) = arboard::Clipboard::new() {
            let _ = cb.set_text(filtered[idx].as_str());
        }
        self.should_close = true;
    }
}

impl eframe::App for ClippyApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        use egui::Key;

        // Bring window to front on SIGUSR1
        if crate::FOCUS_REQUESTED.load(std::sync::atomic::Ordering::Relaxed) {
            crate::FOCUS_REQUESTED.store(false, std::sync::atomic::Ordering::Relaxed);
            ctx.send_viewport_cmd(egui::ViewportCommand::Focus);
        }

        if ctx.input(|i| i.key_pressed(Key::Escape)) {
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            return;
        }

        // Close on focus loss (skip first frame to avoid immediate close)
        if !self.first_frame && !ctx.input(|i| i.focused) {
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            return;
        }

        if self.should_close {
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            return;
        }

        let prev_query = self.query.clone();

        egui::CentralPanel::default().show(ctx, |ui| {
            let search_response = ui.add(
                egui::TextEdit::singleline(&mut self.query)
                    .hint_text("Search…")
                    .desired_width(f32::INFINITY),
            );
            if self.first_frame {
                search_response.request_focus();
            }

            if self.query != prev_query {
                self.selected = 0;
            }

            let filtered = filter_items(&self.items, &self.query);

            let down = ctx.input(|i| i.key_pressed(Key::ArrowDown));
            let up = ctx.input(|i| i.key_pressed(Key::ArrowUp));
            let enter = ctx.input(|i| i.key_pressed(Key::Enter));

            if !filtered.is_empty() {
                if down {
                    self.selected = (self.selected + 1).min(filtered.len() - 1);
                }
                if up {
                    self.selected = self.selected.saturating_sub(1);
                }
                if enter {
                    self.copy_selected(&filtered);
                    return;
                }
            }

            let mut clicked_idx: Option<usize> = None;
            egui::ScrollArea::vertical().show(ui, |ui| {
                for (i, item) in filtered.iter().enumerate() {
                    let display: String = item
                        .lines()
                        .next()
                        .unwrap_or("")
                        .chars()
                        .take(80)
                        .collect();
                    let response = ui.selectable_label(self.selected == i, &display);
                    if response.clicked() {
                        clicked_idx = Some(i);
                    }
                    if self.selected == i {
                        response.scroll_to_me(None);
                    }
                }
            });

            if let Some(idx) = clicked_idx {
                self.selected = idx;
                self.copy_selected(&filtered);
            }
        });

        self.first_frame = false;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_filter_case_insensitive_substring() {
        let items = vec![
            "Hello World".to_string(),
            "foo bar".to_string(),
            "hello rust".to_string(),
        ];
        let filtered = filter_items(&items, "hello");
        assert_eq!(filtered.len(), 2);
        assert!(filtered.contains(&"Hello World".to_string()));
        assert!(filtered.contains(&"hello rust".to_string()));
    }

    #[test]
    fn test_filter_special_chars_treated_as_literal() {
        let items = vec!["price $5.00".to_string(), "regex (test)".to_string()];
        let filtered = filter_items(&items, "(test)");
        assert_eq!(filtered.len(), 1);
    }

    #[test]
    fn test_filter_empty_query_returns_all() {
        let items = vec!["a".to_string(), "b".to_string()];
        let filtered = filter_items(&items, "");
        assert_eq!(filtered.len(), 2);
    }
}
