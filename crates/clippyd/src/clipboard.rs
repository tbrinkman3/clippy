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
            match pb.stringForType(&text_type) {
                Some(s) => Some(ClipboardContent::Text(s.to_string())),
                None => {
                    // TODO: implement image/file content storage
                    Some(ClipboardContent::NonText("[unknown]"))
                }
            }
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
