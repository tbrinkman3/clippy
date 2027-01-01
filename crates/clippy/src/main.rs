mod app;
mod lockfile;

use app::ClippyApp;
use clippy_core::{config::load_config, db::open_db};
use lockfile::{send_focus_signal, LockFile};
use std::sync::atomic::{AtomicBool, Ordering};

pub static FOCUS_REQUESTED: AtomicBool = AtomicBool::new(false);

fn main() {
    let config = load_config();

    // Install SIGUSR1 handler BEFORE acquiring the lock to avoid a race where
    // a second clippy signals us between lock write and handler registration.
    unsafe {
        signal_hook::low_level::register(signal_hook::consts::SIGUSR1, || {
            FOCUS_REQUESTED.store(true, Ordering::Relaxed);
        })
        .expect("failed to register SIGUSR1 handler");
    }

    match LockFile::acquire() {
        Err(lockfile::ExistingPid(pid)) => {
            let _ = send_focus_signal(pid);
            std::process::exit(0);
        }
        Ok(_lock) => {
            let home = std::env::var("HOME").unwrap_or_else(|_| ".".to_string());
            let db_path = format!("{home}/.local/share/clippy/history.db");
            let db = open_db(&db_path);

            // Set macOS activation policy to .accessory so no dock icon appears
            #[cfg(target_os = "macos")]
            set_accessory_policy();

            let native_options = eframe::NativeOptions {
                viewport: egui::ViewportBuilder::default()
                    .with_inner_size([600.0, 400.0])
                    .with_decorations(false)
                    .with_always_on_top()
                    .with_resizable(false),
                ..Default::default()
            };

            let max_history = config.max_history;
            eframe::run_native(
                "clippy",
                native_options,
                Box::new(move |_cc| Ok(Box::new(ClippyApp::new(db, max_history)))),
            )
            .unwrap_or_else(|e| {
                eprintln!("clippy: UI error: {e}");
                std::process::exit(1);
            });
        }
    }
}

#[cfg(target_os = "macos")]
fn set_accessory_policy() {
    use objc2::MainThreadMarker;
    use objc2_app_kit::{NSApplication, NSApplicationActivationPolicy};
    // Safety: called from main() before eframe takes over — guaranteed main thread
    let mtm = unsafe { MainThreadMarker::new_unchecked() };
    let app = NSApplication::sharedApplication(mtm);
    // .accessory = no dock icon, window still focusable
    app.setActivationPolicy(NSApplicationActivationPolicy::Accessory);
}
