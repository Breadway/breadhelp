use std::cell::RefCell;
use std::rc::Rc;

use slint::{ComponentHandle, Model, ModelRc, SharedString, VecModel};

use crate::commands::{actions, content, setup, window};
use crate::{
    AppWindow, FixRow, GuideBlock, GuideRow, HomeTile, KeyCategory, KeyRow, NavItem, SearchRow,
    SetupItem, SymptomRow,
};

fn s(v: impl Into<String>) -> SharedString {
    SharedString::from(v.into())
}

#[derive(Default)]
struct UiState {
    simplified: bool,
    guide: Option<(String, String)>,
    armed_fix: Option<String>,
    /// False for a screenshot run, which must not change the saved page.
    remember: bool,
}

fn guides_rows() -> Vec<GuideRow> {
    content::list_guides()
        .into_iter()
        .map(|g| GuideRow {
            id: s(format!("{}|{}", g.category, g.id)),
            title: s(g.title),
            category: s(g.category_title),
        })
        .collect()
}

fn refresh_guides(w: &AppWindow) {
    let rows = guides_rows();
    let start: Vec<GuideRow> = rows.iter().take(3).cloned().collect();
    w.set_guide_list(ModelRc::new(VecModel::from(rows)));
    w.set_start_here(ModelRc::new(VecModel::from(start)));
}

fn open_guide_ui(w: &AppWindow, state: &Rc<RefCell<UiState>>, target: &str) {
    let mut it = target.splitn(2, '|');
    let (cat, id) = (it.next().unwrap_or(""), it.next().unwrap_or(""));
    let (simplified, remember) = {
        let state = state.borrow();
        (state.simplified, state.remember)
    };
    let Some(g) = content::get_guide(cat.into(), id.into(), simplified) else {
        w.set_status(s("Guide not found"));
        return;
    };
    let blocks = guide_blocks(g.blocks);
    w.set_guide_blocks(ModelRc::new(VecModel::from(blocks)));
    w.set_guide_title(s(g.title));
    w.set_guide_id(s(target));
    w.set_page(s("guide"));
    state.borrow_mut().guide = Some((cat.into(), id.into()));
    if remember {
        window::remember_place("guide", Some(target));
    }
}

fn guide_blocks(source: Vec<content::BlockView>) -> Vec<GuideBlock> {
    use content::SpanView;
    let mut blocks = Vec::new();
    for b in source {
        let mut line = GuideBlock {
            kind: s(b.kind),
            ..Default::default()
        };
        for span in b.spans {
            match span {
                SpanView::Text { runs } => {
                    for run in runs {
                        line.text.push_str(&run.text);
                    }
                }
                SpanView::Keys { caps } if line.text.is_empty() && line.caps.row_count() == 0 => {
                    line.caps =
                        ModelRc::new(VecModel::from(caps.into_iter().map(s).collect::<Vec<_>>()));
                }
                SpanView::Keys { caps } => line.text.push_str(&caps.join(" + ")),
                SpanView::Action { label, action } => {
                    if !line.text.is_empty() || line.caps.row_count() > 0 {
                        blocks.push(line);
                    }
                    blocks.push(GuideBlock {
                        kind: s("action"),
                        action_id: s(action.to_string()),
                        action_label: s(label),
                        ..Default::default()
                    });
                    line = GuideBlock {
                        kind: s(b.kind),
                        ..Default::default()
                    };
                }
            }
        }
        if !line.text.is_empty() || line.caps.row_count() > 0 {
            blocks.push(line);
        }
    }
    blocks
}

fn search_rows(q: &str) -> Vec<SearchRow> {
    let q = q.trim().to_lowercase();

    let mut out = Vec::new();
    for g in content::list_guides() {
        if g.title.to_lowercase().contains(&q)
            || g.tags.iter().any(|t| t.to_lowercase().contains(&q))
        {
            out.push(SearchRow {
                kind: s("guide"),
                title: s(g.title),
                subtitle: s(g.category_title),
                target: s(format!("{}|{}", g.category, g.id)),
            });
        }
    }
    for r in content::get_keybinds().rows {
        let caps = r.caps.join(" ");
        if r.label.to_lowercase().contains(&q) || caps.to_lowercase().contains(&q) {
            if let Some(id) = r.combo_id {
                out.push(SearchRow {
                    kind: s("keybind"),
                    title: s(format!("{caps}  {}", r.label)),
                    subtitle: s("Keybind"),
                    target: s(id),
                });
            }
        }
    }
    for f in content::list_fixes() {
        if f.label.to_lowercase().contains(&q) || f.description.to_lowercase().contains(&q) {
            out.push(SearchRow {
                kind: s("fix"),
                title: s(f.label),
                subtitle: s(f.description),
                target: s(f.id),
            });
        }
    }
    for tree in content::list_symptoms() {
        if tree.title.to_lowercase().contains(&q) || tree.summary.to_lowercase().contains(&q) {
            out.push(SearchRow {
                kind: s("symptom"),
                title: s(tree.title),
                subtitle: s(tree.summary),
                target: s(tree.id),
            });
        }
    }
    for cmd in breadhelp_core::fixes::COMMANDS {
        if cmd.name.to_lowercase().contains(&q) || cmd.description.to_lowercase().contains(&q) {
            out.push(SearchRow {
                kind: s("command"),
                title: s(cmd.name),
                subtitle: s(cmd.description),
                target: s(cmd.name),
            });
        }
    }
    let mut grouped = Vec::new();
    for kind in ["fix", "symptom", "guide", "keybind", "command"] {
        grouped.extend(out.iter().filter(|r| r.kind == kind).take(6).cloned());
    }
    grouped
}

fn refresh_setup(w: &AppWindow) {
    let st = setup::get_setup();
    w.set_setup_needed(st.needed);
    w.set_setup_step(st.step as i32);
    w.set_setup_count(st.step_count as i32);
    w.set_setup_steps_left(s(format!(
        "{} left",
        st.step_count.saturating_sub(st.step + 1)
    )));
    w.set_setup_timezone(s(st.timezone));
    w.set_has_breadcrumbs(st.has_breadcrumbs);
    w.set_snapper(st.snapper);
    if let Some(guide) = content::get_guide(
        "getting-started".into(),
        "01-what-is-bos".into(),
        matches!(w.get_mode().as_str(), "dad" | "beginner"),
    ) {
        let blocks = guide_blocks(guide.blocks);
        w.set_welcome(ModelRc::new(VecModel::from(blocks)));
    }
    let names = [
        "Welcome",
        "Time zone",
        "Network",
        "Updates",
        "Snapshot",
        "All set",
    ];
    let items: Vec<SetupItem> = names
        .iter()
        .map(|title| SetupItem {
            title: s((*title).to_string()),
            detail: s(""),
        })
        .collect();
    w.set_setup_items(ModelRc::new(VecModel::from(items)));
}

fn refresh_all(w: &AppWindow) {
    refresh_guides(w);
    refresh_keys(w);
    refresh_fixes(w);
    refresh_symptoms(w);
    refresh_setup(w);
}

fn open_page(w: &AppWindow, state: &Rc<RefCell<UiState>>, page: &str) {
    w.set_search_visible(page == "search");
    if page == "search" {
        w.set_results(ModelRc::new(VecModel::from(search_rows(""))));
    }
    let page = if page == "search" { "home" } else { page };
    w.set_page(s(page));
    w.set_status(s(""));
    if page == "home" || page == "setup" {
        refresh_all(w);
    }
    let prefs = content::get_prefs();
    w.set_setup_needed(prefs.setup_needed);
    w.set_mode(s(prefs.mode));
    state.borrow_mut().simplified = matches!(w.get_mode().as_str(), "dad" | "beginner");
    if state.borrow().remember {
        window::remember_place(page, None);
    }
    if page == "guides" {
        if w.get_guide_id().is_empty() {
            if let Some(g) = guides_rows().first() {
                open_guide_ui(w, state, &g.id);
            }
        } else {
            open_guide_ui(w, state, &w.get_guide_id());
        }
    }
}

pub fn init(w: &AppWindow, initial: &str, remember: bool) {
    let state = Rc::new(RefCell::new(UiState::default()));
    state.borrow_mut().remember = remember;
    w.set_nav(ModelRc::new(VecModel::from(vec![
        NavItem {
            id: s("home"),
            label: s("Home"),
            icon: s("home"),
            hint: s(""),
        },
        NavItem {
            id: s("keybinds"),
            label: s("Keybinds"),
            icon: s("keyboard"),
            hint: s("Super /"),
        },
        NavItem {
            id: s("guides"),
            label: s("Guides"),
            icon: s("bookmark"),
            hint: s(""),
        },
        NavItem {
            id: s("fix"),
            label: s("Fix a problem"),
            icon: s("wrench"),
            hint: s(""),
        },
    ])));
    let tiles: Vec<HomeTile> = vec![
        HomeTile {
            id: s("keybinds"),
            title: s("Keybinds"),
            subtitle: s("Every shortcut, read live from your config"),
            icon: s("keyboard"),
        },
        HomeTile {
            id: s("tour"),
            title: s("Take the tour"),
            subtitle: s("Hands-on, on your real desktop"),
            icon: s("play"),
        },
        HomeTile {
            id: s("fix"),
            title: s("Fix a problem"),
            subtitle: s("Sound, Wi-Fi, updates and more"),
            icon: s("wrench"),
        },
        HomeTile {
            id: s("report"),
            title: s("Report a problem"),
            subtitle: s("breadbug, and exactly what it sends"),
            icon: s("shield"),
        },
    ];
    w.set_home_tiles(ModelRc::new(VecModel::from(tiles)));
    refresh_all(w);
    w.set_resident(window::resident());
    let prefs = content::get_prefs();
    w.set_has_settings(prefs.has_settings);
    w.set_tour_status(s(""));
    w.set_mode(s(prefs.mode));
    w.set_setup_needed(prefs.setup_needed);
    if let Some(pending) = window::take_pending_suggestion() {
        w.set_suggestion(s(pending));
    }
    let page = match initial {
        "" => "home",
        p if p.starts_with("guide:") => "guides",
        p => p,
    };
    open_page(w, &state, page);
    bind_controls(w, state.clone());
    if let Some(target) = initial.strip_prefix("guide:") {
        let mut parts = target.splitn(2, '|');
        let category = parts.next().unwrap_or("");
        let id = parts.next().unwrap_or("");
        if content::has_guide(category, id) {
            open_guide_ui(w, &state, target);
        }
    }
    let weak = w.as_weak();
    let st = state.clone();
    w.on_open_page(move |page| {
        if let Some(w) = weak.upgrade() {
            open_page(&w, &st, page.as_str());
        }
    });
    let weak = w.as_weak();
    let st = state.clone();
    w.on_back(move || {
        if let Some(w) = weak.upgrade() {
            if w.get_page() == "guide" {
                open_page(&w, &st, "guides");
            } else {
                open_page(&w, &st, "home");
            }
        }
    });
    let weak = w.as_weak();
    let st = state.clone();
    w.on_open_guide(move |id| {
        if let Some(w) = weak.upgrade() {
            open_guide_ui(&w, &st, id.as_str());
        }
    });
    let weak = w.as_weak();
    w.on_try_keybind(move |id| {
        if let Some(w) = weak.upgrade() {
            w.set_status(s(match actions::try_keybind(id.to_string()) {
                Ok(()) => "Try it".into(),
                Err(e) => e,
            }));
        }
    });
    let weak = w.as_weak();
    w.on_rebind_keybind(move |id| {
        if let Some(w) = weak.upgrade() {
            w.set_status(s(
                match actions::rebind_keybind(id.to_string(), String::new()) {
                    Ok(()) => "Recorder opened".into(),
                    Err(e) => e,
                },
            ));
        }
    });
    let weak = w.as_weak();
    let st = state.clone();
    w.on_guide_action(move |act| {
        if let Some(w) = weak.upgrade() {
            let (cat, id) = st.borrow().guide.clone().unwrap_or_default();
            let n: usize = act.parse().unwrap_or(0);
            let simplified = st.borrow().simplified;
            w.set_status(s(match actions::run_guide_action(cat, id, simplified, n) {
                Ok(()) => "Done".into(),
                Err(e) => e,
            }));
            refresh_all(&w);
        }
    });
    let weak = w.as_weak();
    let st = state.clone();
    w.on_fix_run(move |id, needs_confirm| {
        if let Some(w) = weak.upgrade() {
            let id = id.to_string();
            let armed = st.borrow().armed_fix.clone() == Some(id.clone());
            if needs_confirm && !armed {
                st.borrow_mut().armed_fix = Some(id);
                w.set_status(s("Press the fix again to confirm"));
                return;
            }
            st.borrow_mut().armed_fix = None;
            match actions::run_fix(id, true) {
                Ok(true) => w.set_status(s("Fix applied")),
                Ok(false) => w.set_status(s("Fix did not change anything")),
                Err(e) => w.set_status(s(e)),
            }
            refresh_all(&w);
        }
    });
    let weak = w.as_weak();
    let st = state.clone();
    w.on_symptom_pick({
        let weak = w.as_weak();
        move |tree, node| {
            let Some(w) = weak.upgrade() else { return };
            w.set_status(s(""));
            w.set_tree_id(tree.clone());
            w.set_node_id(node.clone());
            w.set_node_options(ModelRc::default());
            w.set_node_fix(s(""));
            if tree == "other" {
                w.set_prompt(s("Report a problem with breadbug"));
                return;
            }
            let Some(t) = content::list_symptoms()
                .into_iter()
                .find(|t| t.id == tree.as_str())
            else {
                return;
            };
            let Some(n) = t.nodes.into_iter().find(|n| n.id == node.as_str()) else {
                return;
            };
            w.set_prompt(s(n.prompt));
            w.set_node_fix(s(n.fix.unwrap_or_default()));
            w.set_node_options(ModelRc::new(VecModel::from(
                n.options
                    .into_iter()
                    .map(|o| SymptomRow {
                        id: s(o.goto),
                        title: s(o.label),
                        summary: s(""),
                    })
                    .collect::<Vec<_>>(),
            )));
        }
    });
    w.on_symptom_run(move |target| {
        if let Some(w) = weak.upgrade() {
            let target = target.to_string();
            let armed = st.borrow().armed_fix.clone() == Some(target.clone());
            if !armed {
                st.borrow_mut().armed_fix = Some(target);
                w.set_status(s("Press the step again to confirm"));
                return;
            }
            st.borrow_mut().armed_fix = None;
            let mut it = target.splitn(2, '|');
            let tree = it.next().unwrap_or("").to_string();
            let node = it.next().unwrap_or("").to_string();
            match actions::run_symptom_fix(tree, node, true) {
                Ok(_) => w.set_status(s("Done")),
                Err(e) => w.set_status(s(e)),
            }
        }
    });
    let weak = w.as_weak();
    w.on_search_changed(move |q| {
        if let Some(w) = weak.upgrade() {
            let rows = search_rows(&q);
            w.set_results(ModelRc::new(VecModel::from(rows)));
            w.set_search_visible(true);
        }
    });
    let weak = w.as_weak();
    let st = state.clone();
    w.on_search_open(move |kind, target| {
        if let Some(w) = weak.upgrade() {
            w.set_search_visible(false);
            match kind.as_str() {
                "guide" => open_guide_ui(&w, &st, target.as_str()),
                "fix" => {
                    w.invoke_fix_run(target, true);
                }
                "keybind" => {
                    let _ = actions::try_keybind(target.to_string());
                    w.set_status(s("Try it"));
                }
                "symptom" => {
                    open_page(&w, &st, "fix");
                    w.invoke_symptom_pick(target, s("start"));
                }
                "command" => {
                    let r = actions::run_gallery_command(target.to_string());
                    w.set_status(s(r.err().unwrap_or_else(|| "Opened".into())));
                }
                _ => {}
            }
        }
    });
    let weak = w.as_weak();
    w.on_dismiss_suggestion(move || {
        if let Some(w) = weak.upgrade() {
            window::dismiss_suggestion();
            w.set_suggestion(s(""));
        }
    });
    let weak = w.as_weak();
    w.on_set_resident(move |on| {
        if let Some(w) = weak.upgrade() {
            window::set_resident(on);
            w.set_resident(on);
        }
    });
    let weak = w.as_weak();
    w.on_close_window(move || {
        if let Some(w) = weak.upgrade() {
            if !window::resident() {
                window::close_requested(false);
                w.hide().ok();
            }
        }
    });
    let weak = w.as_weak();
    let st = state.clone();
    w.on_set_mode(move |mode| {
        if let Some(w) = weak.upgrade() {
            actions::set_mode(mode.to_string());
            st.borrow_mut().simplified = matches!(mode.as_str(), "dad" | "beginner");
            w.set_mode(mode);
            if w.get_page() == "guide" {
                open_guide_ui(&w, &st, &w.get_guide_id());
            }
        }
    });
    let weak = w.as_weak();
    w.on_start_tour(move || {
        if let Some(w) = weak.upgrade() {
            let out = actions::start_tour();
            w.set_status(s(if out.tour_started {
                "Tour started".into()
            } else {
                out.message
            }));
            if out.tour_started {
                w.hide().ok();
            }
        }
    });
    let weak = w.as_weak();
    w.on_report_problem(move || {
        actions::report_problem();
        if let Some(w) = weak.upgrade() {
            w.set_status(s("Thanks, a bug report was opened"));
        }
    });
    let weak = w.as_weak();
    w.on_setup_step_changed(move |step| {
        if let Some(w) = weak.upgrade() {
            setup::set_setup_step(step.max(0) as usize);
            refresh_setup(&w);
        }
    });
    let weak = w.as_weak();
    w.on_setup_timezone_changed(move |tz| {
        if let Some(w) = weak.upgrade() {
            let out = setup::apply_timezone(tz.to_string());
            w.set_status(s(out.message));
            refresh_setup(&w);
        }
    });
    w.on_setup_open_network(setup::open_network_tool);
    let weak = w.as_weak();
    w.on_setup_open_updates(move || {
        setup::open_updates_tool();
        if let Some(w) = weak.upgrade() {
            refresh_setup(&w);
        }
    });
    let weak = w.as_weak();
    w.on_setup_snapshot(move || {
        if let Some(w) = weak.upgrade() {
            let out = setup::create_snapshot();
            w.set_status(s(out.message));
            refresh_setup(&w);
        }
    });
    let weak = w.as_weak();
    w.on_setup_finish(move || {
        if let Some(w) = weak.upgrade() {
            let out = setup::finish_setup();
            w.set_status(s(out.message));
            if out.tour_started {
                w.hide().ok();
            }
            refresh_all(&w);
        }
    });
    let weak = w.as_weak();
    w.on_dismiss_fix(move || {
        if let Some(w) = weak.upgrade() {
            w.set_status(s(""));
        }
    });
}

fn refresh_keys(w: &AppWindow) {
    let mut kb = content::keybinds_view(&breadhelp_core::content::keybinds::load());
    kb.rows.sort_by_key(|r| {
        kb.categories
            .iter()
            .position(|c| c.id == r.category)
            .unwrap_or(usize::MAX)
    });
    let cats: Vec<KeyCategory> = vec![KeyCategory {
        id: s("all"),
        title: s("All"),
    }]
    .into_iter()
    .chain(kb.categories.iter().map(|c| KeyCategory {
        id: s(c.id.clone()),
        title: s(c.title.clone()),
    }))
    .collect();
    w.set_kb_categories(ModelRc::new(VecModel::from(cats)));
    let flt = w.get_kb_filter().to_lowercase();
    let cat = w.get_kb_category().to_string();
    let rows: Vec<KeyRow> = kb
        .rows
        .into_iter()
        .filter(|r| {
            (cat == "all" || r.category == cat)
                && (flt.is_empty()
                    || r.label.to_lowercase().contains(&flt)
                    || r.caps.join(" ").to_lowercase().contains(&flt))
        })
        .map(|r| KeyRow {
            id: s(r.combo_id.unwrap_or_default()),
            caps: ModelRc::new(VecModel::from(
                r.caps.into_iter().map(s).collect::<Vec<_>>(),
            )),
            label: s(r.label),
            category: s(kb
                .categories
                .iter()
                .find(|c| c.id == r.category)
                .map(|c| c.title.clone())
                .unwrap_or(r.category)),
            tryable: r.can_try,
        })
        .collect();
    w.set_key_rows(ModelRc::new(VecModel::from(rows)));
}

fn refresh_fixes(w: &AppWindow) {
    let fixes: Vec<FixRow> = content::list_fixes()
        .into_iter()
        .map(|f| FixRow {
            id: s(f.id),
            title: s(f.label),
            description: s(f.description),
            confirm: f.requires_confirm,
        })
        .collect();
    let extra: Vec<_> = fixes
        .iter()
        .filter(|f| !matches!(f.id.as_str(), "sound" | "wifi"))
        .cloned()
        .collect();
    w.set_extra_fixes(ModelRc::new(VecModel::from(extra)));
    w.set_fixes(ModelRc::new(VecModel::from(fixes)));
}

fn refresh_symptoms(w: &AppWindow) {
    let mut rows: Vec<SymptomRow> = content::list_symptoms()
        .into_iter()
        .map(|t| SymptomRow {
            id: s(t.id),
            title: s(t.title),
            summary: s(t.summary),
        })
        .collect();
    rows.push(SymptomRow {
        id: s("other"),
        title: s("Something else"),
        summary: s("Report it with breadbug"),
    });
    w.set_symptoms(ModelRc::new(VecModel::from(rows)));
}

fn bind_controls(w: &AppWindow, state: Rc<RefCell<UiState>>) {
    let weak = w.as_weak();
    w.on_open_search(move || {
        if let Some(w) = weak.upgrade() {
            w.set_search_visible(true);
            w.set_query(s(""));
            w.invoke_search_changed(s(""));
        }
    });
    let weak = w.as_weak();
    w.on_close_search(move || {
        if let Some(w) = weak.upgrade() {
            w.set_search_visible(false);
        }
    });
    let weak = w.as_weak();
    w.on_home_tile(move |id| {
        if let Some(w) = weak.upgrade() {
            match id.as_str() {
                "tour" => {
                    let out = actions::start_tour();
                    if out.tour_started {
                        w.hide().ok();
                    }
                }
                "report" => {
                    if let Some(g) = content::list_guides().into_iter().find(|g| {
                        g.category == "apps" && g.tags.iter().any(|tag| tag == "breadbug")
                    }) {
                        w.invoke_open_guide(s(format!("{}/{}", g.category, g.id)));
                    } else {
                        w.invoke_report_problem();
                    }
                }
                other => w.invoke_open_page(s(other)),
            }
        }
    });
    let weak = w.as_weak();
    w.on_open_settings(move || {
        if let Some(w) = weak.upgrade() {
            let section = if w.get_page() == "keybinds" {
                "keybinds"
            } else {
                "displays"
            };
            let _ = actions::open_settings(section.into());
            w.set_status(s("Opened Settings"));
        }
    });
    let weak = w.as_weak();
    w.on_kb_filter_changed(move |q| {
        if let Some(w) = weak.upgrade() {
            w.set_kb_filter(q);
            refresh_keys(&w);
        }
    });
    let weak = w.as_weak();
    w.on_kb_category_changed(move |c| {
        if let Some(w) = weak.upgrade() {
            w.set_kb_category(c);
            refresh_keys(&w);
        }
    });
    let weak = w.as_weak();
    w.on_keybind_select(move |id| {
        if let Some(w) = weak.upgrade() {
            let kb = content::keybinds_view(&breadhelp_core::content::keybinds::load());
            if let Some(r) = kb
                .rows
                .into_iter()
                .find(|r| r.combo_id.as_deref() == Some(id.as_str()))
            {
                w.set_kb_open_id(id);
                w.set_kb_open_label(s(r.label));
                w.set_kb_open_command(s(r.command.unwrap_or_default()));
                w.set_kb_open_can_try(r.can_try);
                w.set_kb_open_can_rebind(r.can_rebind);
                w.set_kb_rebind(s(""));
            }
        }
    });
    let weak = w.as_weak();
    w.on_keybind_try(move |id| {
        let r = actions::try_keybind(id.to_string());
        if let Some(w) = weak.upgrade() {
            match r {
                Ok(_) => w.set_status(s("Pressed the shortcut")),
                Err(e) => w.set_status(s(e)),
            };
        }
    });
    let weak = w.as_weak();
    w.on_keybind_apply(move |id, combo| {
        let r = actions::rebind_keybind(id.to_string(), combo.to_string());
        if let Some(w) = weak.upgrade() {
            match r {
                Ok(_) => w.set_status(s("Saved for this session")),
                Err(e) => w.set_status(s(e)),
            };
            refresh_keys(&w);
        }
    });
    let weak = w.as_weak();
    let st = state.clone();
    w.on_cycle_mode(move || {
        if let Some(w) = weak.upgrade() {
            let cur = w.get_mode().to_string();
            let next = match cur.as_str() {
                "normal" => "beginner",
                "beginner" => "larger",
                "larger" => "compact",
                _ => "normal",
            };
            actions::set_mode(next.to_string());
            w.set_mode(s(next));
            if w.get_page() == "keybinds" {
                refresh_keys(&w);
            }
            let _ = &st;
        }
    });
}
