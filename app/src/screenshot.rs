//! `--screenshot <view> --output <png>`: render the requested window to PNG.

use bread_utils::screenshot_cli::{validate_pair, DEFAULT_HEIGHT, DEFAULT_WIDTH};
use slint::ComponentHandle;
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
    window
        .window()
        .set_size(slint::LogicalSize::new(req.width as f32, req.height as f32));
    let weak = window.as_weak();
    slint::Timer::single_shot(Duration::from_millis(350), move || {
        let window = weak.unwrap();
        if let Err(e) = capture(&window, &req.output) {
            eprintln!("breadhelp: screenshot capture failed: {e}");
            std::process::exit(1);
        }
        slint::quit_event_loop().unwrap();
    });
    window.run().expect("show screenshot window");
}

fn capture(window: &AppWindow, out: &Path) -> anyhow::Result<()> {
    if let Some(parent) = out.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let pixels = window.window().take_snapshot()?;
    let mut encoder =
        png::Encoder::new(std::fs::File::create(out)?, pixels.width(), pixels.height());
    encoder.set_color(png::ColorType::Rgba);
    encoder
        .write_header()?
        .write_image_data(pixels.as_bytes())?;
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
