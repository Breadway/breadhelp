//! Window state, presence and the pending suggestion banner.
//! The Slint app owns visibility and routing.

use std::path::PathBuf;
use std::sync::Mutex;

use breadhelp_core::config::State;
use breadhelp_core::services::{breadd, pidfile};

#[derive(Clone, Default, serde::Serialize, serde::Deserialize)]
pub struct Open {
    pub page: String,
    pub suggestion: Option<String>,
}

static OPEN: Mutex<Option<Open>> = Mutex::new(None);
static RESIDENT: Mutex<Option<bool>> = Mutex::new(None);

pub fn window_pid() -> pidfile::PidFile {
    pidfile::PidFile::named("breadhelp-window", "breadhelp")
}

pub fn runtime_dir() -> PathBuf {
    std::env::var_os("XDG_RUNTIME_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(std::env::temp_dir)
}

pub fn presence_path() -> PathBuf {
    runtime_dir().join("breadhelp-window.json")
}

pub fn save_pending_suggestion(id: &str) {
    let path = runtime_dir().join("breadhelp-pending-suggestion");
    let _ = std::fs::write(path, id);
}

pub fn take_pending_suggestion() -> Option<String> {
    let path = runtime_dir().join("breadhelp-pending-suggestion");
    let id = std::fs::read_to_string(&path).ok()?;
    let _ = std::fs::remove_file(&path);
    let id = id.trim();
    if id.is_empty() {
        return None;
    }
    breadd::resolve(id).map(|s| s.text)
}

pub fn get_open_state() -> Open {
    OPEN.lock().ok().and_then(|g| g.clone()).unwrap_or_default()
}

pub fn set_open_state(page: &str, suggestion: Option<String>) {
    if let Ok(mut g) = OPEN.lock() {
        *g = Some(Open {
            page: page.to_string(),
            suggestion,
        });
    }
}

pub fn dismiss_suggestion() {
    if let Ok(mut g) = OPEN.lock() {
        if let Some(o) = g.as_mut() {
            o.suggestion = None;
        }
    }
}

pub fn resident() -> bool {
    if let Some(on) = RESIDENT.lock().ok().and_then(|g| *g) {
        return on;
    }
    let on = State::load().resident();
    if let Ok(mut g) = RESIDENT.lock() {
        *g = Some(on);
    }
    on
}

pub fn set_resident(on: bool) {
    State::load().set_resident(on);
    if let Ok(mut g) = RESIDENT.lock() {
        *g = Some(on);
    }
}

pub fn presence_started() {
    let _ = std::fs::write(presence_path(), serde_json::json!({
        "pid": std::process::id(), "visible": true, "resident": resident(),
        "since": std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)
    }).to_string());
    breadd::emit_opened(false);
}

pub fn presence_ended() {
    let _ = std::fs::remove_file(presence_path());
    breadd::emit_hidden(false);
}

pub fn open_window(page: &str) {
    set_open_state(page, take_pending_suggestion());
}

pub fn close_requested(show_tour: bool) {
    if show_tour {
        presence_ended();
    }
}
