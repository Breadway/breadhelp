//! `--screenshot <view> --output <png>`: show the page, capture it with grim.

use bread_utils::screenshot_cli::{validate_pair, DEFAULT_HEIGHT, DEFAULT_WIDTH};
use breadhelp_core::services::breadd;
use std::path::{Path, PathBuf};
use std::time::Duration;

use crate::AppWindow;

const KNOWN_VIEWS: &[&str] = &["home", "keybinds", "guides", "fix", "search", "setup"];

fn canonical_view(view: &str) -> &str {
    match view {
        "learn" => "guides",
        "ask" => "search",
        "troubleshoot-wizard" => "fix",
        other => other,
    }
}

pub struct ScreenshotRequest {
    pub view: String,
    pub output: PathBuf,
    pub width: u32,
    pub height: u32,
}

pub fn parse(args: &[String]) -> Option<ScreenshotRequest> {
    let mut view = None;
    let mut output = None;
    let mut width = DEFAULT_WIDTH;
    let mut height = DEFAULT_HEIGHT;
    let mut it = args.iter().skip(1);
    while let Some(arg) = it.next() {
        match arg.as_str() {
            "--screenshot" => view = it.next().cloned(),
            "--output" => output = it.next().cloned(),
            "--width" => {
                if let Some(v) = it.next().and_then(|s| s.parse().ok()) {
                    width = v;
                }
            }
            "--height" => {
                if let Some(v) = it.next().and_then(|s| s.parse().ok()) {
                    height = v;
                }
            }
            _ => {}
        }
    }
    if let Err(e) = validate_pair(view.as_deref(), output.as_deref().map(Path::new)) {
        eprintln!("breadhelp: {e}");
        std::process::exit(1);
    }
    let view = canonical_view(&view?).to_string();
    if !KNOWN_VIEWS.contains(&view.as_str()) {
        eprintln!(
            "breadhelp: unknown screenshot view '{view}' (known: {})",
            KNOWN_VIEWS.join(", ")
        );
        std::process::exit(1);
    }
    Some(ScreenshotRequest {
        view,
        output: output?.into(),
        width,
        height,
    })
}

pub fn run(window: AppWindow, req: ScreenshotRequest) {
    let _ = breadd::APP_ID;
    use slint::ComponentHandle;
    crate::ui::show_page(&window, &req.view);
    window.show().expect("show");
    std::thread::sleep(Duration::from_millis(2000));
    match capture(req.width as i32, req.height as i32, &req.output) {
        Ok(()) => std::process::exit(0),
        Err(e) => {
            eprintln!("breadhelp: screenshot capture failed: {e}");
            std::process::exit(1);
        }
    }
}

fn capture(w: i32, h: i32, out: &Path) -> anyhow::Result<()> {
    if let Some(parent) = out.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let out_str = out
        .to_str()
        .ok_or_else(|| anyhow::anyhow!("output path is not valid UTF-8"))?;
    let geometry = format!("0,0 {w}x{h}");
    let result =
        bread_utils::proc::run("grim", &["-g", &geometry, out_str], Duration::from_secs(5));
    if !result.success {
        anyhow::bail!(
            "grim failed for geometry {geometry}: {}",
            result.stderr.trim()
        );
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn old_gtk_view_names_still_resolve() {
        for old in ["learn", "ask", "troubleshoot-wizard"] {
            assert!(KNOWN_VIEWS.contains(&canonical_view(old)), "{old}");
        }
        assert_eq!(canonical_view("keybinds"), "keybinds");
    }
}
