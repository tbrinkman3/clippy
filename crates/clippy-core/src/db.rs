use crate::types::ClipItem;

pub struct Database {
    conn: rusqlite::Connection,
}

pub fn open_db(path: &str) -> Database {
    if path != ":memory:" {
        if let Some(parent) = std::path::Path::new(path).parent() {
            std::fs::create_dir_all(parent).unwrap_or_else(|e| {
                eprintln!("clippy: could not create db directory: {e}");
                std::process::exit(1);
            });
        }
    }
    let conn = rusqlite::Connection::open(path).unwrap_or_else(|e| {
        eprintln!("clippy: could not open db at {path}: {e}");
        std::process::exit(1);
    });
    conn.execute_batch("PRAGMA journal_mode=WAL; PRAGMA busy_timeout=1000;")
        .expect("PRAGMA setup failed");
    conn.execute_batch(
        "CREATE TABLE IF NOT EXISTS items (
            id         INTEGER PRIMARY KEY AUTOINCREMENT,
            content    TEXT NOT NULL,
            created_at INTEGER NOT NULL
        );
        CREATE INDEX IF NOT EXISTS items_created_at ON items(created_at DESC);",
    )
    .expect("schema creation failed");
    Database { conn }
}

/// Escape LIKE metacharacters so queries are treated as literal substrings.
fn escape_like(s: &str) -> String {
    s.replace('\\', "\\\\")
        .replace('%', "\\%")
        .replace('_', "\\_")
}

impl Database {
    pub fn insert_item(&self, content: &str, created_at: i64) -> Result<(), rusqlite::Error> {
        self.conn.execute(
            "INSERT INTO items (content, created_at) VALUES (?1, ?2)",
            rusqlite::params![content, created_at],
        )?;
        Ok(())
    }

    pub fn list_items(&self, filter: Option<&str>, limit: usize) -> Vec<ClipItem> {
        let filter_val = match filter {
            Some(f) if !f.is_empty() => format!("%{}%", escape_like(&f.to_lowercase())),
            _ => "%".to_string(),
        };
        let mut stmt = self
            .conn
            .prepare(
                "SELECT id, content, created_at FROM items
                 WHERE LOWER(content) LIKE ?1 ESCAPE '\\'
                 ORDER BY created_at DESC, id DESC LIMIT ?2",
            )
            .expect("prepare failed");
        stmt.query_map(
            rusqlite::params![filter_val, limit as i64],
            |row| {
                Ok(ClipItem {
                    id: row.get(0)?,
                    content: row.get(1)?,
                    created_at: row.get(2)?,
                })
            },
        )
        .expect("query failed")
        .filter_map(|r| r.ok())
        .collect()
    }

    pub fn trim_history(&self, max: usize) -> Result<(), rusqlite::Error> {
        self.conn.execute(
            "DELETE FROM items WHERE id NOT IN (
                SELECT id FROM items ORDER BY created_at DESC, id DESC LIMIT ?1
            )",
            rusqlite::params![max as i64],
        )?;
        Ok(())
    }

    pub fn item_count(&self) -> usize {
        self.conn
            .query_row("SELECT COUNT(*) FROM items", [], |row| row.get::<_, i64>(0))
            .unwrap_or(0) as usize
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn in_memory() -> Database {
        open_db(":memory:")
    }

    #[test]
    fn test_insert_and_list() {
        let db = in_memory();
        db.insert_item("hello world", 1000).unwrap();
        db.insert_item("foo bar", 2000).unwrap();
        let items = db.list_items(None, 100);
        assert_eq!(items.len(), 2);
        assert_eq!(items[0].content, "foo bar"); // newest first
    }

    #[test]
    fn test_list_filter_case_insensitive() {
        let db = in_memory();
        db.insert_item("Hello World", 1000).unwrap();
        db.insert_item("foo bar", 2000).unwrap();
        let items = db.list_items(Some("hello"), 100);
        assert_eq!(items.len(), 1);
        assert_eq!(items[0].content, "Hello World");
    }

    #[test]
    fn test_trim_history() {
        let db = in_memory();
        for i in 0..10i64 {
            db.insert_item(&format!("item {i}"), i).unwrap();
        }
        db.trim_history(5).unwrap();
        assert_eq!(db.item_count(), 5);
    }

    #[test]
    fn test_list_filter_underscore_is_literal_not_wildcard() {
        let db = in_memory();
        db.insert_item("a_b", 1000).unwrap();
        db.insert_item("axb", 2000).unwrap(); // would match if _ were a wildcard
        let items = db.list_items(Some("a_b"), 100);
        assert_eq!(items.len(), 1);
        assert_eq!(items[0].content, "a_b");
    }

    #[test]
    fn test_list_items_same_timestamp_ordered_by_id_desc() {
        let db = in_memory();
        db.insert_item("first", 1000).unwrap();
        db.insert_item("second", 1000).unwrap(); // same timestamp, higher id = newer
        let items = db.list_items(None, 100);
        assert_eq!(items[0].content, "second");
    }

    #[test]
    fn test_insert_item_returns_result() {
        let db = in_memory();
        assert!(db.insert_item("test", 1).is_ok());
    }

    #[test]
    fn test_trim_history_returns_result() {
        let db = in_memory();
        db.insert_item("a", 1).unwrap();
        assert!(db.trim_history(10).is_ok());
    }

    #[test]
    fn test_open_db_creates_parent_dirs() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("sub/clippy.db");
        let db = open_db(path.to_str().unwrap());
        db.insert_item("test", 1).unwrap();
        assert_eq!(db.item_count(), 1);
    }
}
