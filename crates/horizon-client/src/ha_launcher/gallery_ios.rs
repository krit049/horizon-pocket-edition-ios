//! Picture exports on iOS (M1): the same API as `gallery.rs`. Where Android publishes a
//! PNG through MediaStore, iOS opens the share sheet (Save to Files, AirDrop, Photos), whose
//! outcome [`poll`] reports like Android's worker did.
use std::sync::{Mutex, OnceLock};

static RESULTS: OnceLock<Mutex<Vec<std::result::Result<String, String>>>> = OnceLock::new();

fn results() -> &'static Mutex<Vec<std::result::Result<String, String>>> {
    RESULTS.get_or_init(Mutex::default)
}

pub fn save(file: &std::path::Path) -> std::result::Result<(), String> {
    let name = file
        .file_name()
        .and_then(|name| name.to_str())
        .unwrap_or("file");
    let message = if horizon_gamecontroller::share(file) {
        Ok(format!("Opened '{name}' in the share sheet."))
    } else {
        Err(format!("Could not share '{name}'."))
    };
    results()
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .push(message);
    Ok(())
}

pub fn poll() -> Vec<std::result::Result<String, String>> {
    std::mem::take(&mut *results().lock().unwrap_or_else(|e| e.into_inner()))
}
