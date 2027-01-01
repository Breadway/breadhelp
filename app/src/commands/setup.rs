//! First-run setup, shown in the help window on the first login (see
//! `breadhelp_core::setup`). Finishing or skipping it hands off to the tour.

use serde::Serialize;

use breadhelp_core::config::State;
use breadhelp_core::services::exec;
use breadhelp_core::{setup, tourctl};

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Tool {
    label: &'static str,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SetupState {
    pub needed: bool,
    pub step: usize,
    pub step_count: usize,
    pub timezone: String,
    pub timezones: Vec<String>,
    pub network_tool: Option<Tool>,
    pub updates_tool: Option<Tool>,
    pub has_breadcrumbs: bool,
    pub snapper: bool,
}
pub fn get_setup() -> SetupState {
    {
        let state = State::load();
        let (timezone, timezones) = setup::load_timezones();
        let has_settings = exec::command_exists("bos-settings");
        SetupState {
            needed: setup::needs_setup(),
            step: (state.day_zero_step().max(0) as usize).min(setup::STEP_COUNT - 1),
            step_count: setup::STEP_COUNT,
            timezone,
            timezones,
            network_tool: setup::pick_network_tool(
                has_settings,
                exec::command_exists("nm-connection-editor"),
            )
            .map(|(label, ..)| Tool { label }),
            updates_tool: setup::pick_updates_tool(has_settings).map(|(label, ..)| Tool { label }),
            has_breadcrumbs: exec::command_exists("breadcrumbs"),
            snapper: setup::snapper_available(),
        }
    }
}
pub fn set_setup_step(step: usize) {
    State::load().set_day_zero_step(step.min(setup::STEP_COUNT - 1) as i64);
}

#[derive(Serialize)]
pub struct Outcome {
    pub message: String,
    pub ok: bool,
}
pub fn apply_timezone(tz: String) -> Outcome {
    let (message, ok) = setup::apply_timezone(&tz);
    Outcome { message, ok }
}
pub fn open_network_tool() {
    let has_settings = exec::command_exists("bos-settings");
    if let Some((_, prog, args)) =
        setup::pick_network_tool(has_settings, exec::command_exists("nm-connection-editor"))
    {
        exec::run_argv(prog, args);
    }
}
pub fn open_updates_tool() {
    if let Some((_, prog, args)) = setup::pick_updates_tool(exec::command_exists("bos-settings")) {
        exec::run_argv(prog, args);
    }
}
pub fn create_snapshot() -> Outcome {
    State::load().set_day_zero_snapshot_attempted(true);
    let ok = setup::create_snapshot();
    Outcome {
        message: setup::snapshot_message(ok).into(),
        ok,
    }
}

/// Finish (or skip) setup: mark it done and hand over to the tour. The
/// window stays on screen with a status while the tour process comes up;
/// if it does not (a missing or broken `breadhelp-tour`), the reason is
/// returned and nothing is dismissed, so the user is never dropped on the
/// desktop with no tour and no explanation.
pub fn finish_setup() -> super::TourOutcome {
    let mut state = State::load();
    state.set_day_zero_completed(true);
    if state.onboarding_completed() {
        return super::TourOutcome {
            ok: true,
            message: "Setup is done.".into(),
            tour_started: false,
        };
    }
    tourctl::spawn_tour(&["--start"]);
    let started = super::wait_for_tour();
    if started {
        super::TourOutcome {
            ok: true,
            message: "Starting the tour...".into(),
            tour_started: true,
        }
    } else {
        super::TourOutcome {
            ok: false,
            message: "The tour didn't start, so Setup is still open. Try Take the tour from Home, or check that breadhelp-tour is installed.".into(),
            tour_started: false,
        }
    }
}
