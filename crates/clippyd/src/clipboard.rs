#[derive(Debug)]
pub enum ClipboardContent {
    Text(String),
    // TODO: implement image/file content storage
    NonText(&'static str),
}

#[cfg(target_os = "macos")]
mod macos {
    use super::ClipboardContent;
    use objc2_app_kit::NSPasteboard;
    use objc2_foundation::NSString;

    pub struct Clipboard {
        last_change_count: isize,
    }

    impl Clipboard {
        pub fn new() -> Self {
            let pb = NSPasteboard::generalPasteboard();
            Clipboard {
                last_change_count: pb.changeCount(),
            }
        }

        pub fn poll(&mut self) -> Option<ClipboardContent> {
            let pb = NSPasteboard::generalPasteboard();
            let count = pb.changeCount();
            if count == self.last_change_count {
                return None;
            }
            self.last_change_count = count;

            let text_type = NSString::from_str("public.utf8-plain-text");
            if let Some(s) = pb.stringForType(&text_type) {
                return Some(ClipboardContent::Text(s.to_string()));
            }

            // TODO: implement image/file content storage
            let placeholder = pb.types().map_or("[unknown]", |arr| {
                let type_strs: Vec<String> = arr.iter().map(|t| t.to_string()).collect();
                if type_strs.iter().any(|t| t.starts_with("public.image") || t.contains("png") || t.contains("tiff") || t.contains("jpeg")) {
                    "[image]"
                } else if type_strs.iter().any(|t| t == "public.file-url") {
                    "[file]"
                } else {
                    "[unknown]"
                }
            });
            Some(ClipboardContent::NonText(placeholder))
        }
    }
}

#[cfg(target_os = "macos")]
pub use macos::Clipboard;

#[cfg(test)]
mod tests {
    use super::ClipboardContent;

    #[test]
    fn test_clipboard_content_variants() {
        let _t = ClipboardContent::Text("hello".to_string());
        let _n = ClipboardContent::NonText("[image]");
    }
}
