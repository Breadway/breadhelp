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

#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
struct Place {
    page: String,
    #[serde(default)]
    guide: Option<String>,
}

fn resumed() -> bool {
    std::env::var_os("KNEAD_RESUME").is_some_and(|value| value == "1")
}

fn state_dir() -> Option<PathBuf> {
    let absolute = |name| {
        std::env::var_os(name)
            .map(PathBuf::from)
            .filter(|path| path.is_absolute())
    };
    absolute("XDG_STATE_HOME").or_else(|| Some(absolute("HOME")?.join(".local/state")))
}

fn session_path() -> Option<PathBuf> {
    Some(state_dir()?.join("breadhelp/session.json"))
}

fn place_of(page: &str, guide: Option<&str>) -> Option<Place> {
    match page {
        "guide" => guide.filter(|id| !id.is_empty()).map(|id| Place {
            page: "guide".into(),
            guide: Some(id.into()),
        }),
        "home" | "keybinds" | "guides" | "fix" | "setup" => Some(Place {
            page: page.into(),
            guide: None,
        }),
        _ => None,
    }
}

fn initial_of(place: &Place) -> Option<String> {
    match place.page.as_str() {
        "guide" => place
            .guide
            .as_ref()
            .filter(|id| !id.is_empty())
            .map(|id| format!("guide:{id}")),
        "home" | "keybinds" | "guides" | "fix" | "setup" => Some(place.page.clone()),
        _ => None,
    }
}

fn reopened_place(place: &Place) -> Option<String> {
    let initial = initial_of(place)?;
    if let Some(target) = initial.strip_prefix("guide:") {
        let mut parts = target.splitn(2, '|');
        let category = parts.next().unwrap_or("");
        let id = parts.next().unwrap_or("");
        if !super::content::has_guide(category, id) {
            return Some("guides".into());
        }
    }
    Some(initial)
}

/// What to open after a crash, if this is a crash recovery.
pub fn resume_place() -> Option<String> {
    if !resumed() {
        return None;
    }
    let text = std::fs::read_to_string(session_path()?).ok()?;
    let place: Place = serde_json::from_str(&text).ok()?;
    reopened_place(&place)
}

/// Keep where the window is, so a crash can open it there again.
pub fn remember_place(page: &str, guide: Option<&str>) {
    let Some(place) = place_of(page, guide) else {
        return;
    };
    let Some(path) = session_path() else {
        return;
    };
    let Some(parent) = path.parent() else {
        return;
    };
    let done = (|| -> std::io::Result<()> {
        std::fs::create_dir_all(parent)?;
        let bytes = serde_json::to_vec(&place).map_err(std::io::Error::other)?;
        let temporary = parent.join(format!("session-{}.tmp", std::process::id()));
        std::fs::write(&temporary, bytes)?;
        if let Err(error) = std::fs::rename(&temporary, &path) {
            let _ = std::fs::remove_file(&temporary);
            return Err(error);
        }
        Ok(())
    })();
    if let Err(error) = done {
        eprintln!("breadhelp: could not save the open page: {error}");
    }
}

#[cfg(test)]
mod place_tests {
    use super::*;

    #[test]
    fn a_place_is_kept_and_restored() {
        let guide = place_of("guide", Some("basics|wifi")).unwrap();
        assert_eq!(initial_of(&guide).as_deref(), Some("guide:basics|wifi"));
        let text = serde_json::to_string(&guide).unwrap();
        let back: Place = serde_json::from_str(&text).unwrap();
        assert_eq!(initial_of(&back), initial_of(&guide));
        assert_eq!(
            initial_of(&place_of("fix", None).unwrap()).as_deref(),
            Some("fix")
        );
    }

    #[test]
    fn a_removed_guide_falls_back_to_the_guides_page() {
        let stale = Place {
            page: "guide".into(),
            guide: Some("removed|guide".into()),
        };
        assert_eq!(reopened_place(&stale).as_deref(), Some("guides"));
        let malformed = Place {
            page: "guide".into(),
            guide: Some("no-separator".into()),
        };
        assert_eq!(reopened_place(&malformed).as_deref(), Some("guides"));
    }

    #[test]
    fn unknown_or_empty_places_are_not_kept() {
        assert_eq!(place_of("guide", None), None);
        assert_eq!(place_of("guide", Some("")), None);
        assert_eq!(place_of("guide:basics|wifi", None), None);
        assert_eq!(place_of("unknown", None), None);
        let bad = Place {
            page: "unknown".into(),
            guide: None,
        };
        assert_eq!(initial_of(&bad), None);
    }
}
