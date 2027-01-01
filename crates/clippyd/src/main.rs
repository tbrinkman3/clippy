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
        .map(|p| {
            Regex::new(p).unwrap_or_else(|e| {
                eprintln!("clippyd: invalid ignore pattern {p:?}: {e}");
                std::process::exit(1);
            })
        })
        .collect();

    let home = std::env::var("HOME").unwrap_or_else(|_| ".".to_string());
    let db_path = format!("{home}/.local/share/clippy/history.db");
    let db = open_db(&db_path);

    let mut clipboard = Clipboard::new();
    let interval = std::time::Duration::from_millis(config.poll_interval_ms);

    loop {
        std::thread::sleep(interval);

        match clipboard.poll() {
            Some(ClipboardContent::Text(content)) => {
                let ignored = compiled_patterns.iter().any(|r| r.is_match(&content));
                if !ignored {
                    db.insert_item(&content, unix_now());
                    db.trim_history(config.max_history);
                }
            }
            Some(ClipboardContent::NonText(placeholder)) => {
                // TODO: implement image/file content storage
                db.insert_item(placeholder, unix_now());
                db.trim_history(config.max_history);
            }
            None => {}
        }
    }
}
