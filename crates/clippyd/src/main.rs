mod clipboard;

use clipboard::{Clipboard, ClipboardContent};
use clippy_core::{config::load_config, db::open_db};
use regex::Regex;
use std::time::{SystemTime, UNIX_EPOCH};

fn unix_now() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs() as i64
}

fn main() {
    let config = load_config();

    let compiled_patterns: Vec<Regex> = config
        .ignore_patterns
        .iter()
        .filter_map(|p| {
            Regex::new(p)
                .map_err(|e| eprintln!("clippyd: skipping invalid ignore pattern {p:?}: {e}"))
                .ok()
        })
        .collect();

    let home = std::env::var("HOME").unwrap_or_else(|_| ".".to_string());
    let db_path = format!("{home}/.local/share/clippy/history.db");
    let db = open_db(&db_path);

    let mut clipboard = Clipboard::new();
    let interval = std::time::Duration::from_millis(config.poll_interval_ms);
    let mut last_nontextplaceholder: Option<&'static str> = None;

    loop {
        std::thread::sleep(interval);

        match clipboard.poll() {
            Some(ClipboardContent::Text(content)) => {
                last_nontextplaceholder = None;
                let ignored = compiled_patterns.iter().any(|r| r.is_match(&content));
                if !ignored {
                    if let Err(e) = db.insert_item(&content, unix_now()) {
                        eprintln!("clippyd: failed to insert item: {e}");
                        continue;
                    }
                    if let Err(e) = db.trim_history(config.max_history) {
                        eprintln!("clippyd: failed to trim history: {e}");
                    }
                }
            }
            Some(ClipboardContent::NonText(placeholder)) => {
                // TODO: implement image/file content storage
                // Dedup consecutive identical placeholders (e.g. multiple image copies)
                if last_nontextplaceholder == Some(placeholder) {
                    continue;
                }
                last_nontextplaceholder = Some(placeholder);
                if let Err(e) = db.insert_item(placeholder, unix_now()) {
                    eprintln!("clippyd: failed to insert placeholder: {e}");
                    continue;
                }
                if let Err(e) = db.trim_history(config.max_history) {
                    eprintln!("clippyd: failed to trim history: {e}");
                }
            }
            None => {}
        }
    }
}
