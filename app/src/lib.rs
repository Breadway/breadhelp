pub mod breadbug;
pub mod cli;
pub mod commands;
pub mod listen;
pub mod look;
pub mod screenshot;
pub mod ui;

use commands::window;
use slint::ComponentHandle;

slint::include_modules!();

pub fn main() {
    breadbug::enable(
        breadhelp_core::services::breadd::APP_ID,
        breadbug::options(env!("CARGO_PKG_VERSION")),
        "BREADHELP_TEST_PANIC_AFTER_TICKS",
    );
    let args: Vec<String> = std::env::args().collect();
    match cli::early(&args) {
        Some(cli::Early::Help) => {
            print!("{}", cli::USAGE);
            return;
        }
        Some(cli::Early::Version) => {
            println!("breadhelp {}", env!("CARGO_PKG_VERSION"));
            return;
        }
        Some(cli::Early::Listen) => return listen::run(),
        Some(cli::Early::TourEvent(id)) => {
            if breadhelp_core::tourctl::tour_running() {
                breadhelp_core::tourctl::spawn_tour(&["--tour-event", &id]);
            }
            return;
        }
        Some(cli::Early::Onboard) => return breadhelp_core::tourctl::spawn_tour(&["--onboard"]),
        None => {}
    }
    let parsed = cli::parse(&args);
    if parsed.unload {
        return;
    }
    if let Some(id) = &parsed.suggest {
        window::save_pending_suggestion(id);
        return;
    }
    let screenshot_req = screenshot::parse(&args);
    let setup_needed = breadhelp_core::setup::needs_setup();
    let mut initial_page = launch_page(&parsed, setup_needed)
        .unwrap_or("keybinds")
        .to_string();
    if screenshot_req.is_none() && !parsed.autostart && parsed.page.is_none() {
        if let Some(saved) = window::resume_place() {
            initial_page = saved;
        }
    }
    if parsed.autostart && initial_page == "home" { /* not used */ }
    if parsed.autostart
        && parsed.page.is_none()
        && !setup_needed
        && !breadhelp_core::config::State::load().resident()
    {
        return;
    }
    let window = AppWindow::new().expect("breadhelp: failed to start the help window");
    let _look = look::follow(&window);
    ui::init(
        &window,
        screenshot_req.as_ref().map_or(&initial_page, |r| &r.view),
        screenshot_req.is_none(),
    );
    if let Some(req) = screenshot_req {
        screenshot::run(window, req);
        return;
    }
    window::presence_started();
    window
        .run()
        .expect("breadhelp: failed to run the help window");
    window::presence_ended();
}

fn launch_page(args: &cli::Args, setup_needed: bool) -> Option<&str> {
    if args.autostart {
        if setup_needed {
            Some("setup")
        } else {
            None
        }
    } else {
        Some(args.page.as_deref().unwrap_or("keybinds"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn args(page: Option<&str>, autostart: bool) -> cli::Args {
        cli::Args {
            page: page.map(str::to_string),
            autostart,
            ..cli::Args::default()
        }
    }
    #[test]
    fn bare_launch_is_the_keybind_cheatsheet_even_before_setup_finishes() {
        assert_eq!(launch_page(&args(None, false), true), Some("keybinds"));
        assert_eq!(launch_page(&args(None, false), false), Some("keybinds"));
    }
    #[test]
    fn autostart_shows_the_wizard_only_when_setup_is_needed() {
        assert_eq!(launch_page(&args(None, true), true), Some("setup"));
        assert_eq!(launch_page(&args(None, true), false), None);
    }
    #[test]
    fn an_explicit_page_still_wins_over_the_cheatsheet() {
        assert_eq!(launch_page(&args(Some("fix"), false), true), Some("fix"));
    }
}
