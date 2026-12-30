use super::*;
use crate::protocol::endpoint::{AgentBranch, BranchTask};

fn project() -> ClientShellSnapshot {
    let mut snap = snapshot();
    let agent = |id: &str, title: &str| ClientShellAgent {
        pane_id: id.into(),
        workspace_id: "ws_1".into(),
        tab_id: "tab_1".into(),
        name: None,
        agent: Some("opencode".into()),
        display_agent: None,
        title: Some(title.into()),
        terminal_title: None,
        terminal_title_stripped: None,
        agent_status: AgentStatus::Working,
        state_change_seq: 1,
        state_labels: vec![],
        tokens: vec![],
        focused: id == "pane_1",
    };
    // Physical split order is deliberately not the launch order.
    snap.agents = vec![
        agent("pane_2", "Check input"),
        ClientShellAgent {
            name: Some("opencode-p1".into()),
            title: None,
            terminal_title_stripped: Some("OC | Ship release".into()),
            ..agent("pane_1", "")
        },
        agent("pane_3", "Read logs"),
    ];
    let template = snap.panes[0].clone();
    for id in ["pane_2", "pane_3"] {
        snap.panes.push(ClientShellPane {
            pane_id: id.into(),
            focused: false,
            ..template.clone()
        });
    }
    snap.agent_branches.push(AgentBranch {
        root_pane_id: "pane_1".into(),
        tasks: vec![
            BranchTask {
                parent: 0,
                pane_id: Some("pane_2".into()),
                title: "Original task".into(),
                status: AgentStatus::Working,
            },
            BranchTask {
                parent: 1,
                pane_id: None,
                title: "Check keyboard bindings".into(),
                status: AgentStatus::Blocked,
            },
        ],
    });
    snap
}

fn shell(config: &Config) -> ClientShellState {
    let mut state = ClientShellState::new(ClientShellConfig::from_config(config));
    state.set_snapshot(Box::new(project()));
    state.set_pane_surface(surface());
    state
}

#[test]
fn default_tree_orders_real_targets_and_routes_wrapped_descendants() {
    let mut state = shell(&Config::default());
    let frame = state.compose(106, 20).unwrap();
    let rows = frame_rows(&frame);
    assert!(rows[2].starts_with(" client-shell") && rows[2].contains("? ▾"));
    assert!(rows[3].starts_with("   ● Ship release"));
    assert!(rows[4].starts_with("   └──● Check input"));
    assert!(rows[5].starts_with("      └──? Check keyboard"));
    assert!(rows[6].contains("bindings"));
    assert!(rows[7].starts_with("   ● Read logs"));
    assert!(state.hits.sidebar_section_divider.is_empty());
    let hit = state.hits.agents[2].0;
    assert_eq!(hit.height, 2);
    let outcome = state.handle_raw_events(vec![RawInputEvent::Mouse(MouseEvent {
        kind: MouseEventKind::Down(MouseButton::Left),
        column: hit.x + 10,
        row: hit.bottom() - 1,
        modifiers: KeyModifiers::NONE,
    })]);
    assert!(
        matches!(outcome.actions.as_slice(), [ClientShellAction::Endpoint { request, .. }]
        if matches!(&request.method, crate::api::schema::Method::PaneFocus(p) if p.pane_id == "pane_2"))
    );
    let ids = state
        .sidebar_agent_targets()
        .into_iter()
        .map(|t| t.pane_id)
        .collect::<Vec<_>>();
    assert_eq!(ids, ["pane_1", "pane_2", "pane_3"]);
    state.handle_input_bytes(b"\x02");
    state.handle_input_bytes(b"w");
    state.handle_input_bytes(b" ");
    let folded = frame_rows(&state.compose(106, 20).unwrap());
    assert!(folded[2].starts_with(" client-shell") && folded[2].contains("? 4 ▸"));
    assert!(state.hits.agents.is_empty() && state.sidebar_agent_targets().is_empty());
    state.handle_input_bytes(b" ");
    state.compose(106, 20).unwrap();
    assert_eq!(state.hits.agents.len(), 4);
}

#[test]
fn task_roles_stay_with_their_own_title_and_target() {
    let mut snap = project();
    let title = "Audit fresh bootstrap dependencies (@explore subagent)";
    snap.agents[0].title = Some(title.into());
    snap.agents[2].title = Some("Discuss (@explore subagent)".into());
    let tasks = &mut snap.agent_branches[0].tasks;
    tasks[0].title = title.into();
    tasks[1].title = "Inspect logs (@deep-solver subagent)".into();
    tasks.push(BranchTask {
        parent: 0,
        pane_id: None,
        title: "Trace selected tool drift (@explore subagent)".into(),
        status: AgentStatus::Working,
    });
    tasks.push(BranchTask {
        parent: 3,
        pane_id: None,
        title: "Keep (@explore subagent) literal".into(),
        status: AgentStatus::Idle,
    });
    let mut state = shell(&Config::default());
    state.config.palette = Palette::catppuccin_latte();
    state.sidebar_width = 62;
    state.set_snapshot(Box::new(snap.clone()));
    let frame = state.compose(140, 20).unwrap();
    let rows = frame_rows(&frame);
    assert!(rows[4].starts_with("   ├── ● Audit fresh bootstrap dependencies (explore)"));
    assert!(rows[5].starts_with("   │   └── ? Inspect logs (deep-solver)"));
    assert!(rows[6].starts_with("   └── ● Trace selected tool drift (explore)"));
    assert!(rows[7].starts_with("       └── ○ Keep (@explore subagent) literal"));
    assert!(rows[8].starts_with("   ● Discuss (@explore subagent)"));
    let buffer = frame.to_ratatui_buffer().unwrap();
    let body = state.hits.workspace_body;
    let cell = |text| &buffer[cell_symbol_position(&frame, body, text)];
    assert_ne!(cell("Audit").fg, cell("(explore)").fg);
    assert_eq!(cell("(explore)").fg, cell("(deep-solver)").fg);

    snap.agents[0].title = Some("Updated activity".into());
    state.set_snapshot(Box::new(snap));
    state.sidebar_width = 26;
    let frame = state.compose(106, 20).unwrap();
    for (index, pane) in [(1, "pane_2"), (2, "pane_2"), (3, "pane_1")] {
        let hit = state.hits.agents[index].0;
        assert_eq!(hit.height, 1);
        let (x, y) = cell_symbol_position(&frame, hit, ")");
        let outcome = state.handle_raw_events(vec![RawInputEvent::Mouse(MouseEvent {
            kind: MouseEventKind::Down(MouseButton::Left),
            column: x,
            row: y,
            modifiers: KeyModifiers::NONE,
        })]);
        assert!(
            matches!(outcome.actions.as_slice(), [ClientShellAction::Endpoint { request, .. }]
            if matches!(&request.method, crate::api::schema::Method::PaneFocus(p) if p.pane_id == pane))
        );
    }
    assert!(frame_rows(&frame)[4].contains("Update… (explore)"));
}

#[test]
fn clipped_child_uses_only_spare_space_while_focused() {
    let mut snap = project();
    let title = "Audit fresh bootstrap dependencies (@explore subagent)";
    snap.agents[0].title = Some(title.into());
    snap.agent_branches[0].tasks[0].title = title.into();
    let mut state = shell(&Config::default());
    state.sidebar_width = 26;
    state.set_snapshot(Box::new(snap.clone()));
    state.compose(106, 20).unwrap();
    let hits = state.hits.agents.clone();
    snap.agents[1].focused = false;
    snap.agents[0].focused = true;
    snap.focused_pane_id = Some("pane_2".into());
    state.set_snapshot(Box::new(snap.clone()));
    let rows = frame_rows(&state.compose(106, 20).unwrap());
    assert_eq!(hits, state.hits.agents);
    assert!(rows[4].contains("Audit … (explore)"));
    assert!(rows[16].starts_with(" Audit fresh bootstrap"));
    assert!(rows[17].starts_with(" dependencies"));
    assert!(rows[18].starts_with(" explore") && rows[18].contains("working"));
    snap.agent_branches[0].tasks[0].status = AgentStatus::Blocked;
    state.set_snapshot(Box::new(snap));
    let rows = frame_rows(&state.compose(106, 20).unwrap());
    assert!(rows[4].contains("? Audit") && rows[18].contains("blocked"));
    state.sidebar_width = 62;
    let rows = frame_rows(&state.compose(140, 20).unwrap());
    assert_eq!(
        rows.iter()
            .filter(|row| row.contains("dependencies"))
            .count(),
        1
    );
}

#[test]
fn project_rows_keep_distinct_titles_and_focus_without_repeating_the_workspace() {
    let cfg: Config = toml::from_str(
        r#"
        [ui]
        status_indicators = 'symbols'
        sidebar_width = 42
        [ui.sidebar.agents]
        rows = [['state_icon', 'machine', 'workspace'], ['tab'], ['pane']]
        [ui.sidebar.spaces]
        rows = [['state_icon', 'workspace', 'git_status']]
    "#,
    )
    .unwrap();
    let mut snap = project();
    snap.agent_branches.clear();
    snap.agents.retain(|a| a.pane_id == "pane_1");
    snap.agents[0].title = Some("Measure cold loads".into());
    snap.workspaces[0].label = "tools".into();
    snap.workspaces[0].git_ahead_behind = Some((2, 0));
    snap.tabs[0].label = "Performance".into();
    snap.tabs[0].custom_label = true;
    let empty = ClientShellWorkspace {
        workspace_id: "ws_2".into(),
        label: "archive".into(),
        git_ahead_behind: None,
        focused: false,
        ..snap.workspaces[0].clone()
    };
    snap.workspaces.push(empty);
    let mut state = shell(&cfg);
    state.set_snapshot(Box::new(snap.clone()));
    let frame = state.compose(120, 25).unwrap();
    let rows = frame_rows(&frame);
    assert!(rows[2].starts_with(" tools ↑2") && rows[2].contains("◐ ▾"));
    assert!(rows[3].starts_with("   ◐ Performance"));
    assert!(rows[4].starts_with("     Measure cold loads"));
    assert!(rows[5].starts_with(&" ".repeat(41)));
    assert!(rows[6].starts_with(" No agents ─") && rows[7].starts_with(" archive"));
    let buffer = frame.to_ratatui_buffer().unwrap();
    let cell = |text| &buffer[cell_symbol_position(&frame, state.hits.workspace_body, text)];
    for heading in ["tools", "archive"] {
        assert!(cell(heading).modifier.contains(Modifier::BOLD));
    }
    for text in ["Performance", "Measure cold loads", "▾"] {
        assert!(!cell(text).modifier.contains(Modifier::BOLD));
    }
    assert_ne!(cell("Performance").fg, cell("Measure cold loads").fg);
    assert_eq!(state.hits.agent_folds.len(), 1);
    let pane = state.hits.agents[0].0;
    assert_eq!(pane.height, 2);
    let click = |x, y| {
        RawInputEvent::Mouse(MouseEvent {
            kind: MouseEventKind::Down(MouseButton::Left),
            column: x,
            row: y,
            modifiers: KeyModifiers::NONE,
        })
    };
    let focus = state.handle_raw_events(vec![click(8, pane.bottom() - 1)]);
    assert!(
        matches!(focus.actions.as_slice(), [ClientShellAction::Endpoint { request, .. }]
        if matches!(&request.method, crate::api::schema::Method::PaneFocus(p) if p.pane_id == "pane_1"))
    );
    let fold = state.hits.agent_folds[0].0;
    assert_eq!(fold.right(), state.hits.sidebar_divider.x);
    assert!(fold.width >= 3);
    let folded = state.handle_raw_events(vec![click(fold.x + 1, fold.y)]);
    assert!(folded.repaint && folded.actions.is_empty());
    state.compose(120, 25).unwrap();
    assert!(state.hits.agents.is_empty());
    state.handle_raw_events(vec![click(fold.right() - 1, fold.y)]);
    snap.agents[0].title = Some("Performance".into());
    state.set_snapshot(Box::new(snap.clone()));
    let frame = state.compose(120, 25).unwrap();
    assert_eq!(state.hits.agents[0].0.height, 1);
    assert!(frame_rows(&frame)[3].starts_with("   ◐ Performance"));
    let pos = cell_symbol_position(&frame, state.hits.workspace_body, "Performance");
    assert!(!frame.to_ratatui_buffer().unwrap()[pos]
        .modifier
        .contains(Modifier::BOLD));

    snap.tabs[0].custom_label = false;
    snap.tabs[0].label = "1".into();
    let mut second = snap.tabs[0].clone();
    second.tab_id = "tab_2".into();
    second.label = "2".into();
    second.number = 2;
    second.focused = false;
    snap.tabs.push(second);
    let mut agent = snap.agents[0].clone();
    agent.pane_id = "pane_2".into();
    agent.tab_id = "tab_2".into();
    agent.focused = false;
    snap.panes[1].tab_id = agent.tab_id.clone();
    snap.agents.push(agent);
    state.set_snapshot(Box::new(snap.clone()));
    let rows = frame_rows(&state.compose(120, 25).unwrap());
    assert!(rows[3].starts_with("   ◐ 1 · Performance"));
    assert!(rows[4].starts_with("   ◐ 2 · Performance"));

    // Two identically named tabs still have independent, clickable tasks.
    for tab in &mut snap.tabs {
        tab.custom_label = true;
        tab.label = "Worktree cleanup".into();
    }
    snap.agents[0].title = Some("Trace lifecycle".into());
    snap.agents[1].title = Some("Check hooks".into());
    state.set_snapshot(Box::new(snap.clone()));
    let rows = frame_rows(&state.compose(120, 25).unwrap());
    for (index, activity) in [(0, "Trace lifecycle"), (1, "Check hooks")] {
        let (rect, pane) = &state.hits.agents[index];
        let y = usize::from(rect.y);
        assert!(rows[y].starts_with(&format!("   ◐ {activity}")));
        assert!(rows[y + 1].starts_with("     Worktree cleanup"));
        let pane = pane.clone();
        let action = state.handle_raw_events(vec![click(8, rect.y + 1)]);
        assert!(
            matches!(action.actions.as_slice(), [ClientShellAction::Endpoint { request, .. }]
            if matches!(&request.method, crate::api::schema::Method::PaneFocus(p) if p.pane_id == pane))
        );
    }
    snap.tabs[1].label = "Integration".into();
    state.set_snapshot(Box::new(snap));
    let rows = frame_rows(&state.compose(120, 25).unwrap());
    assert!(
        rows[3].starts_with("   ◐ Worktree cleanup") && rows[4].starts_with("     Trace lifecycle")
    );
}

#[test]
fn duplicate_headings_use_distinct_pane_labels_but_ignore_custom_rows() {
    let cfg: Config =
        toml::from_str("[ui.sidebar.agents.rows_by_agent]\ncodex = [['pane']]").unwrap();
    let mut snap = project();
    snap.agent_branches.clear();
    snap.agents.retain(|a| a.pane_id != "pane_3");
    snap.tabs[0].custom_label = true;
    snap.tabs[0].label = "Review".into();
    for agent in &mut snap.agents {
        agent.title = Some("Review".into());
    }
    snap.panes[0].label = Some("API".into());
    snap.panes[1].label = Some("UI".into());
    let mut state = shell(&cfg);
    state.set_snapshot(Box::new(snap.clone()));
    let rows = frame_rows(&state.compose(110, 30).unwrap());
    for (rect, pane) in &state.hits.agents {
        let title = if pane == "pane_1" { "API" } else { "UI" };
        assert!(rows[usize::from(rect.y)].starts_with(&format!("   ● {title}")));
        assert!(rows[usize::from(rect.y + 1)].starts_with("     Review"));
    }
    assert_eq!(state.hits.agents.len(), 2);

    snap.agents[0].agent = Some("codex".into());
    snap.agents[0].title = Some("Run tests".into());
    snap.agents[1].title = Some("Check API".into());
    state.set_snapshot(Box::new(snap));
    let rows = frame_rows(&state.compose(110, 30).unwrap());
    assert!(rows.iter().any(|row| row.starts_with("   ● Review")));
    assert!(rows.iter().any(|row| row.starts_with("     Check API")));
    assert!(rows.iter().any(|row| row.contains("Run tests")));
}

fn mixed_projects() -> ClientShellSnapshot {
    let mut snap = project();
    snap.agent_branches.clear();
    snap.agents.retain(|a| a.pane_id != "pane_3");
    snap.workspaces[0].label = "tools".into();
    let template = snap.workspaces[0].clone();
    let project = |id: &str| ClientShellWorkspace {
        workspace_id: id.into(),
        label: id.into(),
        focused: false,
        branch: None,
        ..template.clone()
    };
    snap.workspaces = vec![
        project("docs"),
        template.clone(),
        project("jobs"),
        project("tests"),
    ];
    let core = &mut snap.core;
    core.panes.truncate(1);
    for (index, ws) in core.workspaces.iter_mut().enumerate() {
        ws.number = index + 1;
        if ws.focused {
            continue;
        }
        ws.active_tab_id = format!("tab_{}", ws.workspace_id);
        core.tabs.push(ClientShellTab {
            workspace_id: ws.workspace_id.clone(),
            tab_id: ws.active_tab_id.clone(),
            focused: false,
            ..core.tabs[0].clone()
        });
        core.panes.push(ClientShellPane {
            workspace_id: ws.workspace_id.clone(),
            tab_id: ws.active_tab_id.clone(),
            pane_id: format!("pane_{}", ws.workspace_id),
            focused: false,
            ..core.panes[0].clone()
        });
    }
    snap.agents[0].workspace_id = "tests".into();
    snap.agents[0].tab_id = "tab_tests".into();
    snap.agents[0].pane_id = "pane_tests".into();
    snap.agents[0].agent_status = AgentStatus::Idle;
    snap
}

fn drag(from: u16, to: u16) -> Vec<RawInputEvent> {
    [
        (MouseEventKind::Down(MouseButton::Left), from),
        (MouseEventKind::Drag(MouseButton::Left), to),
        (MouseEventKind::Up(MouseButton::Left), to),
    ]
    .into_iter()
    .map(|(kind, row)| {
        RawInputEvent::Mouse(MouseEvent {
            kind,
            column: 3,
            row,
            modifiers: KeyModifiers::NONE,
        })
    })
    .collect()
}

#[test]
fn mixed_projects_keep_stable_sections_and_skip_the_heading_during_navigation() {
    let mut snap = mixed_projects();
    let mut state = ClientShellState::new(ClientShellConfig::from_config(&Config::default()));
    state.set_snapshot(Box::new(snap.clone()));
    state.set_pane_surface(surface());
    let ids = |s: &ClientShellState| {
        s.hits
            .workspaces
            .iter()
            .map(|h| h.workspace_id.clone())
            .collect::<Vec<_>>()
    };
    let rows = frame_rows(&state.compose(110, 30).unwrap());
    assert_eq!(ids(&state), ["ws_1", "tests", "docs", "jobs"]);
    assert!(rows[4].starts_with(&" ".repeat(25)) && rows[5].starts_with(" tests"));
    assert!(rows[7].starts_with(&" ".repeat(25)) && rows[8].starts_with(" No agents"));
    assert!(rows[9].starts_with(" docs") && rows[10].starts_with(" jobs"));
    assert!(state.active_endpoint_workspace_at((3, 8)).is_none());
    let rejected = state.handle_raw_events(drag(2, 10));
    assert!(rejected.actions.is_empty() && rejected.requests.is_empty());
    let rejected = state.handle_raw_events(drag(9, 3));
    assert!(rejected.actions.is_empty() && rejected.requests.is_empty());
    let moved = state.handle_raw_events(drag(10, 8));
    assert!(
        matches!(moved.actions.as_slice(), [ClientShellAction::Endpoint { request, .. }]
        if matches!(&request.method, crate::api::schema::Method::WorkspaceMove(p) if p.workspace_id == "jobs" && p.insert_index == 0))
    );
    let moved = state.handle_raw_events(drag(2, 7));
    assert!(
        matches!(moved.actions.as_slice(), [ClientShellAction::Endpoint { request, .. }]
        if matches!(&request.method, crate::api::schema::Method::WorkspaceMove(p) if p.workspace_id == "ws_1" && p.insert_index == 4))
    );
    state.toggle_agent_fold(ClientEndpointId::Local, "ws_1".into());
    state.toggle_agent_fold(ClientEndpointId::Local, "tests".into());
    let folded = frame_rows(&state.compose(110, 30).unwrap());
    assert!(folded[3].starts_with(&" ".repeat(25)) && folded[4].starts_with(" tests"));
    assert!(folded[6].starts_with(" No agents"));
    assert_eq!(ids(&state), ["ws_1", "tests", "docs", "jobs"]);
    state.handle_input_bytes(b"\x02");
    state.handle_input_bytes(b"w");
    for id in ["tests", "docs", "jobs"] {
        state.handle_input_bytes(b"\x1b[B");
        assert_eq!(
            state.navigate_workspace_id.as_ref().unwrap().workspace_id,
            id
        );
    }
    let jump = state.handle_input_bytes(b"3");
    assert!(
        matches!(jump.actions.as_slice(), [ClientShellAction::Endpoint { request, .. }]
        if matches!(&request.method, crate::api::schema::Method::WorkspaceFocus(p) if p.workspace_id == "docs"))
    );
    // Go to still follows the original catalog, not the sidebar's section order.
    state.open_navigator_overlay();
    state.compose(110, 30).unwrap();
    assert!(
        matches!(&state.hits.navigator_rows[0].1, ClientNavigatorTarget::Workspace { workspace_id, .. } if workspace_id == "docs")
    );
    state.overlay = None;
    let classic: Config = toml::from_str("[ui.sidebar]\nlayout = 'classic'").unwrap();
    state.config.apply_live_config(&classic, &[], &[]);
    state.compose(110, 30).unwrap();
    assert_eq!(ids(&state), ["docs", "ws_1", "jobs", "tests"]);
    state.config.apply_live_config(&Config::default(), &[], &[]);
    // Even when folded, a linked checkout with the only agent keeps its parent in front.
    snap.workspaces[2].worktree = Some(ClientShellWorktree {
        key: "repo".into(),
        label: "jobs".into(),
        is_linked_worktree: false,
    });
    snap.workspaces[3].worktree = Some(ClientShellWorktree {
        key: "repo".into(),
        label: "jobs".into(),
        is_linked_worktree: true,
    });
    state.collapsed_groups.insert("repo".into());
    state.set_snapshot(Box::new(snap.clone()));
    state.compose(110, 30).unwrap();
    assert_eq!(ids(&state), ["ws_1", "jobs", "docs"]);
    snap.agents.clear();
    state.set_snapshot(Box::new(snap));
    let empty = frame_rows(&state.compose(110, 30).unwrap());
    assert_eq!(ids(&state), ["docs", "ws_1", "jobs"]);
    assert!(!empty.iter().any(|r| r.starts_with(" No agents")));
}

#[test]
fn tree_drag_rejects_reused_section_ends_and_foreign_dividers() {
    let mut snap = mixed_projects();
    snap.workspaces.remove(0);
    snap.tabs[0].label = "Router".into();
    snap.tabs[0].custom_label = true;
    let mut state = shell(&Config::default());
    state.set_snapshot(Box::new(snap.clone()));
    state.compose(110, 30).unwrap();
    let end = state.hits.agents.last().unwrap().0.bottom();
    let mut events = drag(2, end);
    let release = events.pop().unwrap();
    state.handle_raw_events(events);
    assert!(matches!(
        state.chrome_drag,
        Some(ClientChromeDrag::Workspace {
            target: Some((None, _)),
            ..
        })
    ));
    snap.agents.retain(|a| !a.focused);
    state.set_snapshot(Box::new(snap));
    state.compose(110, 30).unwrap();
    assert_eq!(state.hits.workspaces.last().unwrap().rect.bottom(), end);
    let rejected = state.handle_raw_events(vec![release]);
    assert!(rejected.actions.is_empty() && rejected.requests.is_empty());

    let mut remote = local_endpoint();
    remote.endpoint_id = ClientEndpointId::Ssh(
        crate::client::endpoint::ProfileId::parse("0123456789abcdef0123456789abcdef").unwrap(),
    );
    let id = remote.endpoint_id.clone();
    state.endpoints.push(remote);
    state.set_endpoint_snapshot(&id, Box::new(mixed_projects()));
    let frame = state.compose(110, 30).unwrap();
    let from = state.hits.workspaces[1].rect.y;
    let divider = frame_rows(&frame)
        .iter()
        .rposition(|r| r.contains("No agents"))
        .unwrap() as u16;
    let header = state.hits.machines[1].rect.y;
    assert!(divider > header);
    for row in [header, divider - 1, divider] {
        let rejected = state.handle_raw_events(drag(from, row));
        assert!(rejected.actions.is_empty() && rejected.requests.is_empty());
    }
}

#[test]
fn tree_drag_moves_only_displayed_blocks_and_targets_the_earliest_member() {
    use crate::api::schema::Method;
    let mut snap = mixed_projects();
    let repo = ClientShellWorktree {
        key: "repo".into(),
        label: "repo".into(),
        is_linked_worktree: false,
    };
    snap.workspaces[0].worktree = Some(repo.clone());
    snap.workspaces[1].worktree = Some(repo);
    let mut state = shell(&Config::default());
    state.set_snapshot(Box::new(snap.clone()));
    state.compose(110, 30).unwrap();
    // Same repo, but no linked checkout: moving tools must not take docs too.
    let moved = state.handle_raw_events(drag(2, 7));
    assert!(
        matches!(moved.actions.as_slice(), [ClientShellAction::Endpoint { request, .. }]
        if matches!(&request.method, Method::WorkspaceMove(p) if p.workspace_id == "ws_1" && p.insert_index == 4))
    );
    // Now docs is a folded checkout preceding its parent in the server catalog.
    snap.workspaces[0]
        .worktree
        .as_mut()
        .unwrap()
        .is_linked_worktree = true;
    state.collapsed_groups.insert("repo".into());
    state.set_snapshot(Box::new(snap));
    state.compose(110, 30).unwrap();
    let tools = state.hits.workspaces[0].rect.y;
    let tests = state.hits.workspaces[1].rect.y;
    let end = state.hits.agents.last().unwrap().0.bottom();
    let moved = state.handle_raw_events(drag(tests, tools - 1));
    assert!(
        matches!(moved.actions.as_slice(), [ClientShellAction::Endpoint { request, .. }]
        if matches!(&request.method, Method::WorkspaceMove(p) if p.workspace_id == "tests" && p.insert_index == 0))
    );
    let moved = state.handle_raw_events(drag(tools, end));
    assert!(
        matches!(moved.actions.as_slice(), [ClientShellAction::Endpoint { request, .. }]
        if matches!(&request.method, Method::WorkspaceMoveBlock(p) if p.workspace_ids == ["ws_1", "docs"] && p.before_workspace_id.is_none()))
    );
}

#[test]
fn regrouping_keeps_the_visible_workspace_in_view_without_resetting_manual_scroll() {
    let mut snap = project();
    snap.agent_branches.clear();
    snap.agents.retain(|a| a.focused);
    let mut state = shell(&Config::default());
    for number in 2..12 {
        let mut ws = snap.workspaces[0].clone();
        ws.workspace_id = format!("ws_{number}");
        ws.number = number;
        ws.focused = false;
        snap.workspaces.insert(0, ws);
    }
    let agent = snap.agents.pop().unwrap();
    state.set_snapshot(Box::new(snap.clone()));
    state.compose(100, 8).unwrap();
    assert!(state.workspace_scroll > 0);
    snap.agents.push(agent);
    state.set_snapshot(Box::new(snap.clone()));
    state.compose(100, 8).unwrap();
    assert_eq!(state.hits.workspaces[0].workspace_id, "ws_1");
    state.handle_input_bytes(b"\x02");
    state.handle_input_bytes(b"w");
    state.handle_input_bytes(b"\x1b[F");
    state.compose(100, 8).unwrap();
    let manual = state.workspace_scroll;
    assert!(manual > 0);
    snap.agents[0].agent_status = AgentStatus::Idle;
    state.set_snapshot(Box::new(snap));
    state.compose(100, 8).unwrap();
    assert_eq!(state.workspace_scroll, manual);
}

fn single_checkout_project() -> ClientShellSnapshot {
    let mut snap = mixed_projects();
    for (index, linked) in [(1, false), (3, true)] {
        snap.workspaces[index].worktree = Some(ClientShellWorktree {
            key: "repo".into(),
            label: "tools".into(),
            is_linked_worktree: linked,
        });
    }
    snap
}

fn menu_projects() -> ClientShellSnapshot {
    let mut snap = single_checkout_project();
    for (id, path) in [("ws_1", "/repo"), ("tests", "/review")] {
        snap.workspace_checkouts.push((
            id.into(),
            crate::api::schema::WorkspaceWorktreeInfo {
                repo_key: "repo".into(),
                repo_name: "tools".into(),
                repo_root: "/repo".into(),
                checkout_path: path.into(),
                is_linked_worktree: id == "tests",
            },
        ));
    }
    snap
}

fn menu_mouse(state: &mut ClientShellState, kind: MouseEventKind, rect: Rect) -> ClientShellInput {
    state.handle_raw_events(vec![RawInputEvent::Mouse(MouseEvent {
        kind,
        column: rect.x + 2,
        row: rect.y,
        modifiers: KeyModifiers::NONE,
    })])
}

#[test]
fn project_agent_failure_is_visible_without_enabling_background_toasts() {
    let mut state = shell(&Config::default());
    assert!(
        state.receive_endpoint_error("Could not start opencode in w2:p4. Shell changed.".into())
    );
    let rows = frame_rows(&state.compose(110, 30).unwrap());
    assert!(rows
        .iter()
        .any(|row| row.contains("Could not start opencode")));
    assert!(!rows.iter().any(|row| row.contains("Paste rejected")));

    let mut remote = local_endpoint();
    remote.label = "Builder".into();
    remote.endpoint_id = ClientEndpointId::Ssh(
        crate::client::endpoint::ProfileId::parse("0123456789abcdef0123456789abcdef").unwrap(),
    );
    let id = remote.endpoint_id.clone();
    state.endpoints.push(remote);
    let mut snap = project();
    snap.boot_id = "builder-boot".into();
    state.set_endpoint_snapshot(&id, Box::new(snap));
    assert!(state.activate_endpoint_projection(&id));
    assert!(state.activate_endpoint_projection(&ClientEndpointId::Local));
    state.set_pane_surface(surface());
    let error = crate::protocol::ServerMessage::ClientShellError {
        message: "Could not start codex in w2:p4.".into(),
    };
    assert!(crate::client::endpoint::accepts_endpoint_message(
        false, false, false, &error
    ));
    let crate::protocol::ServerMessage::ClientShellError { message } = error else {
        unreachable!()
    };
    assert!(state.receive_endpoint_error_from(&id, message.clone()));
    assert!(!state.receive_endpoint_error_from(&id, message));
    assert_eq!(
        state.visible_endpoint_notice.as_ref().unwrap().key.boot_id,
        "builder-boot"
    );
    let rows = frame_rows(&state.compose(110, 30).unwrap());
    assert_eq!(
        rows.iter()
            .filter(|row| row.contains("Builder: Could not start codex"))
            .count(),
        1
    );
    assert!(state.active_endpoint_id.is_local());
}

#[test]
fn project_agent_menu_targets_the_clicked_empty_project_parent_or_checkout() {
    let mut state = shell(&Config::default());
    let mut snap = menu_projects();
    snap.workspaces[3].branch = Some("worktree/review".into());
    snap.agents[0].agent_status = AgentStatus::Blocked;
    state.set_snapshot(Box::new(snap));
    state.set_endpoint_methods(Some(vec!["tab.create_project_agent".into()]));
    state.config.agent.args = vec!["--model".into(), "test/model".into()];
    for (id, title) in [("docs", "docs"), ("ws_1", "tools"), ("tests", "review")] {
        state.compose(110, 30).unwrap();
        let hit = state
            .hits
            .workspaces
            .iter()
            .find(|h| h.workspace_id == id)
            .unwrap()
            .rect;
        let open = menu_mouse(&mut state, MouseEventKind::Down(MouseButton::Right), hit);
        assert!(open.repaint && open.actions.is_empty() && open.requests.is_empty());
        let rows = frame_rows(&state.compose(110, 30).unwrap());
        let (first, index) = state.hits.context_menu_rows[0];
        assert_eq!(index, 0);
        assert!(rows[first.y as usize - 1].contains(&format!(" {title} ")));
        assert!(rows[first.y as usize].contains("New agent · OpenCode"));
        let last = state.hits.context_menu_rows.last().unwrap().0;
        assert!(rows[last.y as usize].contains(if id == "tests" {
            "Delete worktree checkout..."
        } else {
            "Close"
        }));
        let start = menu_mouse(&mut state, MouseEventKind::Down(MouseButton::Left), first);
        let [ClientShellAction::Endpoint {
            endpoint_id,
            request,
            ..
        }] = &start.actions[..]
        else {
            panic!("expected a single endpoint command, not a focus/start sequence");
        };
        assert!(endpoint_id.is_local() && state.overlay.is_none() && start.requests.is_empty());
        assert!(
            matches!(&request.method, crate::api::schema::Method::TabCreateAgent(p)
            if p.workspace_id == id && p.kind == "opencode" && p.args == ["--model", "test/model"]
               && p.expected_checkout.as_ref() == state.snapshot.as_ref().unwrap().workspace_checkout(id))
        );
        let release = menu_mouse(&mut state, MouseEventKind::Up(MouseButton::Left), first);
        assert!(release.actions.is_empty() && release.requests.is_empty());
    }
}

#[test]
fn project_agent_menu_keyboard_scrolling_escape_and_custom_bindings() {
    let mut state = shell(&Config::default());
    state.set_snapshot(Box::new(menu_projects()));
    state.set_endpoint_methods(Some(vec!["tab.create_project_agent".into()]));
    state.config.agent.kind = "codex".into();
    state.compose(110, 30).unwrap();
    for key in [b"\x02".as_slice(), b"w", b"m"] {
        assert!(state.handle_input_bytes(key).actions.is_empty());
    }
    let rows = frame_rows(&state.compose(110, 5).unwrap());
    assert!(rows.iter().any(|row| row.contains("New agent · codex")));
    let first = state.hits.context_menu_rows[0].0;
    for _ in 0..5 {
        let wheel = menu_mouse(&mut state, MouseEventKind::ScrollDown, first);
        assert!(wheel.repaint && wheel.actions.is_empty());
        state.compose(110, 5).unwrap();
    }
    assert_eq!(state.hits.context_menu_rows.last().unwrap().1, 5);
    assert_eq!(state.hits.context_menu_rows[0].1, 3);
    let cancel = state.handle_input_bytes(b"\x1b");
    assert!(cancel.actions.is_empty() && state.overlay.is_none());
    state.config.mouse_capture = false;
    state.compose(110, 30).unwrap();
    for key in [b"t".as_slice(), b"\x1b[B", b"m", b"\x1b[B", b"\x1b[A"] {
        state.handle_input_bytes(key);
    }
    let launch = state.handle_input_bytes(b"\r");
    assert!(
        matches!(launch.actions.as_slice(), [ClientShellAction::Endpoint { request, .. }]
        if matches!(&request.method, crate::api::schema::Method::TabCreateAgent(p) if p.workspace_id == "tests" && p.kind == "codex"))
    );

    let mut bound = shell(&toml::from_str("[keys]\nnavigate_pane_down = 'm'").unwrap());
    bound.set_endpoint_methods(Some(vec![
        "tab.create_project_agent".into(),
        "pane.focus_direction".into(),
    ]));
    bound.compose(110, 30).unwrap();
    bound.handle_input_bytes(b"\x02");
    bound.handle_input_bytes(b"w");
    let moved = bound.handle_input_bytes(b"m");
    assert!(bound.overlay.is_none());
    assert!(
        matches!(moved.actions.as_slice(), [ClientShellAction::Endpoint {request, ..}]
        if matches!(request.method, crate::api::schema::Method::PaneFocusDirection(_)))
    );
}

#[test]
fn project_agent_menu_does_not_guess_capabilities_or_retarget_a_stale_request() {
    let mut state = shell(&Config::default());
    for methods in [
        None,
        Some(vec![
            "tab.create".into(),
            "agent.start".into(),
            "tab.create_agent".into(),
        ]),
    ] {
        state.set_endpoint_methods(methods);
        state.open_workspace_context_menu("ws_1".into(), 1, 2);
        let Some(ClientShellOverlay::ContextMenu(menu)) = &state.overlay else {
            panic!("workspace menu")
        };
        let items = menu.items();
        assert_eq!(items[0].action, ClientContextMenuAction::Rename);
        assert_eq!(items[1].action, ClientContextMenuAction::Close);
        assert!(items
            .iter()
            .all(|i| i.action != ClientContextMenuAction::NewAgent));
    }
    for change in [
        "config",
        "capability",
        "generation",
        "boot",
        "removed",
        "checkout",
        "membership",
    ] {
        let mut state = shell(&Config::default());
        state.set_snapshot(Box::new(menu_projects()));
        state.set_endpoint_methods(Some(vec!["tab.create_project_agent".into()]));
        state.open_workspace_context_menu("tests".into(), 1, 2);
        let mut snap = menu_projects();
        snap.revision += 1;
        match change {
            "config" => state.config.agent.args.push("--changed".into()),
            "capability" => state.set_endpoint_methods(None),
            "generation" => state.set_endpoint_snapshot_for_generation(
                &ClientEndpointId::Local,
                17,
                Box::new(snap),
            ),
            "boot" => {
                snap.boot_id = "new-server".into();
                state.set_snapshot(Box::new(snap));
            }
            "checkout" => {
                snap.workspace_checkouts[1].1.checkout_path = "/changed".into();
                state.set_snapshot(Box::new(snap));
            }
            "membership" => {
                snap.workspaces[3].worktree = None;
                snap.workspace_checkouts.pop();
                state.set_snapshot(Box::new(snap));
            }
            _ => {
                snap.workspaces.retain(|ws| ws.workspace_id != "tests");
                state.set_snapshot(Box::new(snap));
            }
        }
        let mut outcome = ClientShellInput::default();
        state.activate_context_menu_item(0, &mut outcome);
        assert!(
            outcome.actions.is_empty() && outcome.requests.is_empty(),
            "{change}"
        );
        assert!(state.pending_requests.is_empty());
    }
}

#[test]
fn project_agent_menu_only_uses_the_active_machine_and_reveals_its_confirmed_tab() {
    use crate::api::schema::{ResponseResult, TabInfo};
    let mut state = shell(&Config::default());
    let mut remote = local_endpoint();
    remote.endpoint_id = ClientEndpointId::Ssh(
        crate::client::endpoint::ProfileId::parse("0123456789abcdef0123456789abcdef").unwrap(),
    );
    let id = remote.endpoint_id.clone();
    state.endpoints.push(remote);
    let mut snap = project();
    snap.boot_id = "remote".into();
    state.set_endpoint_snapshot(&id, Box::new(snap));
    state.set_endpoint_methods_for(&id, Some(vec!["tab.create_project_agent".into()]));
    state.compose(110, 30).unwrap();
    for key in [b"\x02".as_slice(), b"w", b"\x1b[B", b"m"] {
        assert!(state.handle_input_bytes(key).actions.is_empty());
    }
    assert_eq!(
        state.navigate_workspace_id,
        state.navigation_target(&id, "ws_1")
    );
    assert!(state.overlay.is_none());
    state.handle_input_bytes(b"\x1b");
    assert!(state.activate_endpoint_projection(&id));
    for endpoint in [ClientEndpointId::Local, id.clone()] {
        state.toggle_agent_fold(endpoint, "ws_1".into());
    }
    state.open_workspace_context_menu("ws_1".into(), 1, 2);
    let launch = state.handle_input_bytes(b"\r");
    let [ClientShellAction::Endpoint {
        endpoint_id,
        boot_id,
        request,
    }] = &launch.actions[..]
    else {
        panic!("expected a remote tab request")
    };
    assert_eq!(endpoint_id, &id);
    assert_eq!(boot_id, "remote");
    assert!(state.folded_agents[&id].contains("ws_1"));
    let ResponseResult::PaneInfo { mut pane } = pane_scroll_result(0, 0, 20) else {
        unreachable!()
    };
    pane.tab_id = "new_tab".into();
    pane.pane_id = "new_root".into();
    let created = ResponseResult::TabCreated {
        tab: TabInfo {
            tab_id: pane.tab_id.clone(),
            workspace_id: pane.workspace_id.clone(),
            number: 2,
            label: "2".into(),
            focused: true,
            pane_count: 1,
            agent_status: AgentStatus::Unknown,
        },
        root_pane: pane,
    };
    let (paint, follow_up) = state.handle_endpoint_result(boot_id, &request.id, Ok(created));
    assert!(paint && follow_up.is_empty());
    assert!(!state.folded_agents[&id].contains("ws_1"));
    assert!(state.folded_agents[&ClientEndpointId::Local].contains("ws_1"));
}

#[test]
fn right_controls_stay_aligned_when_the_scrollbar_appears() {
    let mut state = shell(&Config::default());
    state.set_snapshot(Box::new(single_checkout_project()));
    for width in [26, 42] {
        state.sidebar_width = width;
        for height in [30, 7] {
            let frame = state.compose(110, height).unwrap();
            let buffer = frame.to_ratatui_buffer().unwrap();
            let x = width - 3;
            let fold = state.hits.agent_folds[0].0;
            let summary = state.hits.worktree_folds[0].rect;
            assert_eq!(buffer[(x, 0)].symbol(), "d"); // grouped
            assert_eq!(buffer[(x, fold.y)].symbol(), "▾");
            assert_eq!(buffer[(x, summary.y)].symbol(), "▸");
            assert_eq!(buffer[(x, height - 1)].symbol(), "«");
            assert_eq!(state.hits.sidebar_divider.x, width - 1);
            if height == 7 {
                assert_eq!(state.hits.workspace_scrollbar.x, x + 1);
                assert_eq!(fold.right(), x + 1);
                assert_eq!(summary.right(), x + 1);
            } else {
                assert!(state.hits.workspace_scrollbar.is_empty());
                assert_eq!(fold.right(), x + 2);
                for y in [0, fold.y, summary.y, height - 1] {
                    assert_eq!(buffer[(x + 1, y)].symbol(), " ");
                }
            }
        }
    }
    // At minimum width don't spend a column on padding or hide the count.
    state.sidebar_width = 18;
    let rows = frame_rows(&state.compose(110, 30).unwrap());
    assert!(rows[0].starts_with(" spaces   grouped"));
    assert!(rows[4].starts_with(" Worktrees    1 ▸"));
}

#[test]
fn clicking_an_open_remote_summary_collapses_even_when_preview_was_keeping_it_open() {
    let mut state = ClientShellState::new(ClientShellConfig::from_config(&Config::default()));
    state.set_snapshot(Box::new(snapshot()));
    state.set_pane_surface(surface());
    let mut remote = local_endpoint();
    remote.endpoint_id = ClientEndpointId::Ssh(
        crate::client::endpoint::ProfileId::parse("0123456789abcdef0123456789abcdef").unwrap(),
    );
    let id = remote.endpoint_id.clone();
    state.endpoints.push(remote);
    let mut snap = single_checkout_project();
    snap.boot_id = "remote".into();
    snap.agents[0].agent_status = AgentStatus::Blocked;
    state.set_endpoint_snapshot(&id, Box::new(snap.clone()));
    state.compose(110, 30).unwrap();
    for key in [b"\x02".as_slice(), b"w", b"\x1b[B", b"\x1b[B"] {
        state.handle_input_bytes(key);
    }
    assert_eq!(
        state.navigate_workspace_id,
        state.navigation_target(&id, "tests")
    );
    snap.revision += 1;
    snap.agents[0].agent_status = AgentStatus::Idle;
    state.set_endpoint_snapshot(&id, Box::new(snap.clone()));
    let rows = frame_rows(&state.compose(110, 30).unwrap());
    let hit = state.hits.worktree_folds[0].rect;
    assert!(rows[usize::from(hit.y)].contains('▾'));
    let click = state.handle_raw_events(vec![RawInputEvent::Mouse(MouseEvent {
        kind: MouseEventKind::Down(MouseButton::Left),
        column: hit.right() - 1,
        row: hit.y,
        modifiers: KeyModifiers::NONE,
    })]);
    assert!(click.repaint && click.actions.is_empty() && click.requests.is_empty());
    assert!(state.navigate_workspace_id.is_none());
    // A fresh request for attention must not undo the explicit collapse.
    snap.revision += 1;
    snap.agents[0].agent_status = AgentStatus::Blocked;
    state.set_endpoint_snapshot(&id, Box::new(snap.clone()));
    let rows = frame_rows(&state.compose(110, 30).unwrap());
    assert!(rows[usize::from(hit.y)].contains("? 1 ▸"));
    assert!(!state
        .hits
        .workspaces
        .iter()
        .any(|h| h.workspace_id == "tests"));

    // At minimum width, shorten the label before clipping status or digits.
    state.sidebar_width = 18;
    for i in 2..=12 {
        let mut checkout = snap.workspaces[3].clone();
        checkout.workspace_id = format!("checkout-{i}");
        snap.workspaces.push(checkout);
    }
    snap.revision += 1;
    state.set_endpoint_snapshot(&id, Box::new(snap));
    let rows = frame_rows(&state.compose(110, 30).unwrap());
    let summary = &rows[usize::from(state.hits.worktree_folds[0].rect.y)];
    assert!(summary.starts_with("   WT") && summary.contains("? 12 ▸"));
}

#[test]
fn automatic_checkout_reveal_keeps_a_visible_preview_but_respects_home() {
    let mut snap = single_checkout_project();
    snap.workspaces.swap(0, 3);
    for (index, linked) in [(2, false), (3, true)] {
        snap.workspaces[index].worktree = Some(ClientShellWorktree {
            key: "other".into(),
            label: "jobs".into(),
            is_linked_worktree: linked,
        });
    }
    snap.agents[0].title = None;
    snap.agents[1].title = Some("Build".into());
    let docs = ClientShellAgent {
        workspace_id: "docs".into(),
        pane_id: "pane_docs".into(),
        tab_id: "tab_docs".into(),
        ..snap.agents[0].clone()
    };
    snap.agents.push(docs);
    let mut state = ClientShellState::new(ClientShellConfig::from_config(&Config::default()));
    state.sidebar_width = 18;
    state.config.spaces.row_gap = 0;
    state.set_snapshot(Box::new(snap.clone()));
    state.set_pane_surface(surface());
    state.compose(100, 9).unwrap();
    for key in [b"\x02".as_slice(), b"w", b"\x1b[B", b"\x1b[B"] {
        state.handle_input_bytes(key);
    }
    let selected = state.navigation_target(&ClientEndpointId::Local, "docs");
    assert_eq!(state.navigate_workspace_id, selected);
    assert!(frame_rows(&state.compose(100, 9).unwrap())[7].contains("docs"));
    assert_eq!(state.workspace_scroll, 0);

    // Surface-first delivery clears the old hit map before the status change.
    snap.revision += 1;
    snap.agents[0].agent_status = AgentStatus::Working;
    state.set_pane_surface(PaneSurfaceFrame {
        projection_revision: snap.revision,
        ..surface()
    });
    state.set_snapshot(Box::new(snap.clone()));
    let frame = state.compose(100, 9).unwrap();
    assert_eq!(state.navigate_workspace_id, selected);
    assert!(frame_rows(&frame)[7].contains("docs"));
    assert!(state.workspace_scroll > 0);
    let buffer = frame.to_ratatui_buffer().unwrap();
    assert_eq!(buffer[(0, 6)].bg, buffer[(7, 7)].bg);
    assert_ne!(buffer[(0, 6)].bg, buffer[(1, 6)].bg);

    state.handle_input_bytes(b"\x1b[H");
    snap.agents[0].agent_status = AgentStatus::Blocked;
    state.set_snapshot(Box::new(snap));
    let rows = frame_rows(&state.compose(100, 9).unwrap());
    assert_eq!(state.workspace_scroll, 0);
    assert!(rows[2].contains("tools") && !rows[7].contains("docs"));
}

#[test]
fn project_cue_follows_the_selected_checkout_across_folds_and_machines() {
    let mut snap = single_checkout_project();
    let mut state = ClientShellState::new(ClientShellConfig::from_config(&Config::default()));
    state.config.palette = Palette::catppuccin_latte();
    state.set_snapshot(Box::new(snap.clone()));
    state.set_pane_surface(surface());
    let active = state.config.palette.active_row_bg;
    let plain = state.config.palette.sidebar_bg;
    let preview = state.config.palette.selection_bg;
    let frame = state.compose(110, 30).unwrap();
    let buffer = frame.to_ratatui_buffer().unwrap();
    let lines = frame_rows(&frame);
    assert_eq!(buffer[(0, 2)].bg, active);
    assert_eq!(buffer[(1, 2)].bg, plain);
    assert!(lines[4].starts_with("   Worktrees         1 ▸ "));
    assert!(!state
        .hits
        .workspaces
        .iter()
        .any(|h| h.workspace_id == "tests"));

    // The preview, not the live parent task, owns the cue and row highlight.
    for key in [b"\x02".as_slice(), b"w", b"t", b"\x1b[B"] {
        state.handle_input_bytes(key);
    }
    let buffer = state.compose(110, 30).unwrap().to_ratatui_buffer().unwrap();
    assert_eq!(state.hits.workspaces[1].workspace_id, "tests");
    assert_eq!(buffer[(0, 2)].bg, preview);
    assert_eq!(buffer[(1, 2)].bg, plain);
    assert_eq!(buffer[(7, state.hits.workspaces[1].rect.y)].bg, preview);
    state.handle_input_bytes(b"\x1b[B");
    let buffer = state.compose(110, 30).unwrap().to_ratatui_buffer().unwrap();
    assert_eq!(
        buffer[(0, 2)].bg,
        plain,
        "the cue must leave the previous project"
    );
    state.handle_input_bytes(b"\x1b");

    // A real checkout stays visible even after an explicit collapse. The same
    // repository key and workspace IDs on another machine must not light up.
    snap.focused_workspace_id = Some("tests".into());
    snap.focused_tab_id = Some("tab_tests".into());
    snap.focused_pane_id = Some("pane_tests".into());
    for ws in &mut snap.workspaces {
        ws.focused = ws.workspace_id == "tests";
    }
    for tab in &mut snap.tabs {
        tab.focused = tab.workspace_id == "tests";
    }
    for pane in &mut snap.panes {
        pane.focused = pane.workspace_id == "tests";
    }
    for agent in &mut snap.agents {
        agent.focused = agent.workspace_id == "tests";
    }
    state.set_snapshot(Box::new(snap.clone()));
    state.toggle_collapsed_group(&ClientEndpointId::Local, "repo".into());
    let mut remote = local_endpoint();
    remote.endpoint_id = ClientEndpointId::Ssh(
        crate::client::endpoint::ProfileId::parse("0123456789abcdef0123456789abcdef").unwrap(),
    );
    let id = remote.endpoint_id.clone();
    state.endpoints.push(remote);
    state.set_endpoint_snapshot(&id, Box::new(snap.clone()));
    for with_agent in [true, false] {
        if !with_agent {
            snap.agents.retain(|a| a.workspace_id != "tests");
            state.set_snapshot(Box::new(snap.clone()));
        }
        let frame = state.compose(110, 32).unwrap();
        let buffer = frame.to_ratatui_buffer().unwrap();
        let hit = |local, name: &str| {
            state
                .hits
                .workspaces
                .iter()
                .find(|h| h.endpoint_id.is_local() == local && h.workspace_id == name)
                .unwrap()
                .rect
        };
        let root = hit(true, "ws_1");
        let rows = frame_rows(&frame);
        let summary = &rows[usize::from(root.y + 2)];
        assert!(summary.contains("Worktrees") && summary.contains('▸'));
        assert!(!summary.contains("0 ▸") && !summary.contains("1 ▸"));
        assert_eq!(buffer[(2, root.y)].bg, active);
        assert_eq!(buffer[(3, root.y)].bg, plain);
        assert_eq!(buffer[(2, hit(false, "ws_1").y)].bg, plain);
        assert_eq!(buffer[(9, hit(true, "tests").y)].bg, active);
    }
}

#[test]
fn worktree_summary_keeps_active_checkouts_reachable_without_a_fake_focus_target() {
    let mut snap = project();
    snap.agent_branches.clear();
    snap.workspaces[0].worktree = Some(ClientShellWorktree {
        key: "repo".into(),
        label: "repo".into(),
        is_linked_worktree: false,
    });
    for (number, name, status) in [
        (2, "waiting", AgentStatus::Blocked),
        (3, "quiet", AgentStatus::Idle),
    ] {
        let mut ws = snap.workspaces[0].clone();
        ws.number = number;
        ws.workspace_id = format!("ws_{number}");
        ws.focused = false;
        ws.worktree.as_mut().unwrap().is_linked_worktree = true;
        ws.label = format!("worktree-{name}");
        ws.branch = Some(format!("worktree/{name}"));
        let agent = snap
            .agents
            .iter_mut()
            .find(|a| a.pane_id == format!("pane_{number}"))
            .unwrap();
        agent.workspace_id = ws.workspace_id.clone();
        agent.agent_status = status;
        if number == 3 {
            agent.title = Some(ws.label.clone());
        }
        snap.workspaces.push(ws);
    }
    // The parent process can be idle while only its pane-less child is blocked.
    let mut hidden_task = snap.clone();
    hidden_task.agents[0].agent_status = AgentStatus::Idle;
    hidden_task.agent_branches.push(AgentBranch {
        root_pane_id: "pane_2".into(),
        tasks: vec![BranchTask {
            parent: 0,
            pane_id: None,
            title: "Need input".into(),
            status: AgentStatus::Blocked,
        }],
    });
    let config: Config = toml::from_str("[keys]\nfocus_agent = 'prefix+alt+1..9'").unwrap();
    let mut state = ClientShellState::new(ClientShellConfig::from_config(&config));
    state.set_snapshot(Box::new(hidden_task.clone()));
    state.set_pane_surface(surface());
    let rows = frame_rows(&state.compose(110, 30).unwrap());
    assert!(rows[4].starts_with("   Worktrees       ? 1 ▸ "));
    assert!(rows[5].contains("waiting") && !rows.iter().any(|r| r.contains("quiet")));
    assert!(rows.iter().any(|r| r.contains("? Need input")));
    assert_eq!(state.hits.workspaces.len(), 2);
    assert_eq!(state.sidebar_agent_targets().len(), 2);
    state.handle_input_bytes(b"\x02");
    state.handle_input_bytes(b"w");
    state.handle_input_bytes(b"\x1b[B");
    assert_eq!(
        state.navigate_workspace_id.as_ref().unwrap().workspace_id,
        "ws_2"
    );
    hidden_task.agent_branches.clear();
    state.set_snapshot(Box::new(hidden_task.clone()));
    let rows = frame_rows(&state.compose(110, 30).unwrap());
    assert!(rows[5].contains("○ Check input") && rows[6].contains("waiting"));
    assert!(rows[4].starts_with("   Worktrees         1 ▸ "));
    // The preview is the only reason this idle checkout is still at index 2.
    // Leaving preview before dispatch must not remove or shift that target.
    let jump = state.handle_input_bytes(b"2");
    assert!(
        matches!(jump.actions.as_slice(), [ClientShellAction::Endpoint { request, .. }]
        if matches!(&request.method, crate::api::schema::Method::WorkspaceFocus(p) if p.workspace_id == "ws_2"))
    );
    assert_eq!(state.mode, ClientShellMode::Terminal);
    state.compose(110, 30).unwrap();
    assert_eq!(state.hits.workspaces.len(), 1);
    state.set_snapshot(Box::new(snap.clone()));
    state.handle_input_bytes(b"\x02");
    state.handle_input_bytes(b"w");
    state.handle_input_bytes(b"\x1b[B");
    state.set_snapshot(Box::new(hidden_task));
    state.compose(110, 30).unwrap();
    let jump = state.handle_raw_events(vec![RawInputEvent::Key(crate::input::TerminalKey::new(
        KeyCode::Char('2'),
        KeyModifiers::ALT,
    ))]);
    assert!(
        matches!(jump.actions.as_slice(), [ClientShellAction::Endpoint { request, .. }]
        if matches!(&request.method, crate::api::schema::Method::PaneFocus(p) if p.pane_id == "pane_2"))
    );
    state.set_snapshot(Box::new(snap.clone()));
    state.compose(110, 30).unwrap();
    let hit = state.hits.worktree_folds[0].rect;
    let expand = state.handle_raw_events(vec![RawInputEvent::Mouse(MouseEvent {
        kind: MouseEventKind::Down(MouseButton::Left),
        column: 5,
        row: hit.y,
        modifiers: KeyModifiers::NONE,
    })]);
    assert!(expand.repaint && expand.actions.is_empty() && expand.requests.is_empty());
    let rows = frame_rows(&state.compose(110, 30).unwrap());
    assert!(
        rows[4].starts_with("   Worktrees         ? ▾ ")
            && rows.iter().any(|r| r.contains("quiet"))
    );
    assert_eq!(state.hits.workspaces.len(), 3);
    assert_eq!(state.sidebar_agent_targets().len(), 3);
    assert!(rows[5].starts_with("   ├─? Check input") && rows[6].starts_with("       waiting"));
    assert!(rows[7].starts_with("   └─○ quiet"));
    assert!(!rows.iter().any(|r| r.contains("worktree-quiet")));
    assert_eq!(
        state.hits.agent_folds.len(),
        1,
        "only the main project has a list"
    );
    let child = state.hits.workspaces[1].rect;
    assert_eq!(child.height, 2);
    let click = state.handle_raw_events(vec![RawInputEvent::Mouse(MouseEvent {
        kind: MouseEventKind::Down(MouseButton::Left),
        column: 8,
        row: child.bottom() - 1,
        modifiers: KeyModifiers::NONE,
    })]);
    assert!(
        matches!(click.actions.as_slice(), [ClientShellAction::Endpoint { request, .. }]
        if matches!(&request.method, crate::api::schema::Method::PaneFocus(p) if p.pane_id == "pane_2"))
    );
    assert!(state.workspace_press.is_none());
    assert_eq!(
        state.active_endpoint_workspace_at((8, child.y)).as_deref(),
        Some("ws_2")
    );
    state.sidebar_width = 42;
    let rows = frame_rows(&state.compose(110, 30).unwrap());
    assert!(rows[5].starts_with("   ├─? Check input · waiting"));
    assert_eq!(state.hits.workspaces[1].rect.height, 1);
    snap.workspaces[1].custom_label = true;
    snap.workspaces[1].label = "Investigation".into();
    snap.tabs[0].custom_label = true;
    snap.tabs[0].label = "Review".into();
    snap.agents[0].title = None;
    snap.agents[0].terminal_title_stripped = Some("OC | Diagnose timeout".into());
    state.set_snapshot(Box::new(snap));
    let rows = frame_rows(&state.compose(110, 30).unwrap());
    assert!(rows
        .iter()
        .any(|r| r.starts_with("   ├─? Diagnose timeout · waiting")));
    state.handle_input_bytes(b"\x02");
    state.handle_input_bytes(b"w");
    let collapse = state.handle_input_bytes(b"t");
    assert!(collapse.repaint && collapse.actions.is_empty());
    let rows = frame_rows(&state.compose(110, 30).unwrap());
    assert!(rows
        .iter()
        .any(|r| r.starts_with("   Worktrees ") && r.contains("? 2 ▸")));
    assert_eq!(state.hits.workspaces.len(), 1);
    assert_eq!(state.sidebar_agent_targets().len(), 1);
    state.handle_input_bytes(b"t");
    state.handle_input_bytes(b"\x1b[B");
    assert_eq!(
        state.navigate_workspace_id.as_ref().unwrap().workspace_id,
        "ws_2"
    );
}

#[test]
fn footer_actions_stay_readable_when_the_menu_needs_attention() {
    let mut state = ClientShellState::new(ClientShellConfig::from_config(&Config::default()));
    state.set_pane_surface(surface());
    for theme in [Palette::catppuccin_latte(), Palette::catppuccin()] {
        state.config.palette = theme;
        for attention in [false, true] {
            let mut snap = project();
            snap.update_available = None;
            snap.integration_updates_available = attention;
            state.set_snapshot(Box::new(snap));
            let frame = state.compose(106, 20).unwrap();
            let buffer = frame.to_ratatui_buffer().unwrap();
            let palette = &state.config.palette;
            let ink = |rect, text| buffer[cell_symbol_position(&frame, rect, text)].fg;
            assert_eq!(ink(state.hits.new_workspace, "new"), palette.text);
            assert_eq!(ink(state.hits.sidebar_toggle, "«"), palette.text);
            assert_eq!(
                ink(state.hits.global_launcher, "menu"),
                if attention {
                    ink(state.hits.agent_sort_toggle, "grouped")
                } else {
                    palette.text
                }
            );
        }
    }
}

#[test]
fn task_titles_follow_status_and_keep_focus_and_wrapped_attention_visible() {
    let mut state = ClientShellState::new(ClientShellConfig::from_config(&Config::default()));
    let mut snap = project();
    snap.agents[2].agent_status = AgentStatus::Idle;
    state.set_snapshot(Box::new(snap.clone()));
    state.set_pane_surface(surface());
    // Only the background child has an unseen completion.
    snap.agents[0].agent_status = AgentStatus::Idle;
    snap.agents[0].state_change_seq += 1;
    state.set_snapshot(Box::new(snap));
    state.config.palette = Palette::catppuccin();
    let frame = state.compose(106, 20).unwrap();
    let buffer = frame.to_ratatui_buffer().unwrap();
    let body = state.hits.workspace_body;
    let cell = |text| &buffer[cell_symbol_position(&frame, body, text)];
    let palette = &state.config.palette;
    assert_eq!(cell("Ship").bg, palette.active_row_bg);
    assert_eq!(cell("Ship").fg, palette.blue);
    assert_eq!(cell("✓").fg, palette.green);
    assert_eq!(cell("Check input").fg, palette.green);
    assert_eq!(cell("Read logs").fg, palette.text);
    assert_eq!(cell("▾").fg, palette.subtext0);
    assert_eq!(cell("▾").bg, palette.sidebar_bg);
    for text in [
        "Ship",
        "Check input",
        "Check keyboard",
        "bindings",
        "Read logs",
    ] {
        assert!(!cell(text).modifier.contains(Modifier::BOLD));
    }
    for text in ["Check keyboard", "bindings"] {
        assert_eq!(cell(text).fg, palette.red);
        assert!(cell(text).modifier.contains(Modifier::ITALIC));
    }

    // Go to uses the same task titles and colors, including the early session title.
    state.open_navigator_overlay();
    let navigator = state.compose(106, 20).unwrap();
    let popup = navigator.to_ratatui_buffer().unwrap();
    let nav = |text| &popup[cell_symbol_position(&navigator, state.hits.navigator_popup, text)];
    for (name, task) in [
        ("Ship release", "Ship"),
        ("Check input", "Check input"),
        ("Read logs", "Read logs"),
    ] {
        assert_eq!(nav(name).fg, cell(task).fg);
        assert!(!nav(name).modifier.contains(Modifier::BOLD));
    }
    assert_eq!(nav("Ship release").bg, state.config.palette.selection_bg);
    assert_eq!(nav("Read logs").bg, state.config.palette.panel_bg);
    assert!(nav("client-shell").modifier.contains(Modifier::BOLD));
    state.overlay = None;

    state.config.palette = Palette::terminal();
    let frame = state.compose(106, 20).unwrap();
    let buffer = frame.to_ratatui_buffer().unwrap();
    let pos = cell_symbol_position(&frame, state.hits.workspace_body, "Ship");
    assert_eq!(buffer[pos].fg, state.config.palette.blue);

    // A theme can use colors for small indicators that disappear as text.
    state.config.palette = Palette::catppuccin_latte();
    state.config.palette.red = state.config.palette.panel_bg;
    let frame = state.compose(106, 20).unwrap();
    let buffer = frame.to_ratatui_buffer().unwrap();
    let pos = cell_symbol_position(&frame, state.hits.workspace_body, "Check keyboard");
    assert_eq!(buffer[pos].fg, state.config.palette.text);
    let pos = cell_symbol_position(&frame, state.hits.workspace_body, "Ship");
    let ratatui::style::Color::Rgb(r, g, b) = buffer[pos].fg else {
        panic!("expected theme RGB")
    };
    assert!(
        b > r && b > g,
        "a running task must not turn brown on light themes"
    );
}

#[test]
fn navigator_shows_and_searches_tasks_without_changing_the_terminal_target() {
    let mut snap = project();
    snap.agent_branches.clear();
    snap.agents.truncate(2);
    snap.panes.truncate(2);
    snap.tabs[0].custom_label = true;
    snap.tabs[0].label = "Release".into();
    let mut tab = snap.tabs[0].clone();
    tab.tab_id = "tab_2".into();
    tab.number = 2;
    tab.focused = false;
    tab.label = "Linux sandbox design".into();
    snap.panes[1].tab_id = tab.tab_id.clone();
    snap.agents[0].tab_id = tab.tab_id.clone();
    snap.agents[0].name = Some("opencode-p51".into());
    snap.agents[0].title = Some("Compare Nix sandbox models".into());
    snap.tabs.push(tab);
    let mut state = shell(&Config::default());
    state.set_snapshot(Box::new(snap.clone()));
    state.open_navigator_overlay();
    let frame = state.compose(132, 24).unwrap();
    let rows = &state.hits.navigator_rows;
    assert_eq!(rows.len(), 3);
    cell_symbol_position(&frame, rows[1].0, "Release · Ship release");
    cell_symbol_position(
        &frame,
        rows[2].0,
        "Linux sandbox design · Compare Nix sandbox models",
    );
    cell_symbol_position(&frame, rows[2].0, "working");

    for query in ["Linux NIX", "models opencode-p51", "client-shell compare"] {
        state.open_navigator_overlay();
        state.handle_input_bytes(b"/");
        state.handle_input_bytes(query.as_bytes());
        state.compose(52, 16).unwrap();
        assert_eq!(state.hits.navigator_rows.len(), 2, "{query}");
        let outcome = state.handle_input_bytes(b"\r");
        assert!(
            matches!(outcome.actions.as_slice(), [ClientShellAction::Endpoint { request, .. }]
            if matches!(&request.method, crate::api::schema::Method::PaneFocus(p) if p.pane_id == "pane_2")),
            "{query}"
        );
    }

    // A heading repeated on another tab must not hide the distinguishing activity.
    snap.tabs[1].label = "Release".into();
    state.set_snapshot(Box::new(snap));
    state.open_navigator_overlay();
    state.handle_input_bytes(b"/nix");
    let frame = state.compose(132, 24).unwrap();
    cell_symbol_position(
        &frame,
        state.hits.navigator_rows[1].0,
        "Compare Nix sandbox models · Release",
    );
    state.handle_input_bytes(b" ship");
    state.compose(132, 24).unwrap();
    assert!(state.hits.navigator_rows.is_empty());
    assert!(state.handle_input_bytes(b"\r").actions.is_empty());
}

#[test]
fn workspace_tree_keys_respect_bindings_and_reach_non_pane_tasks() {
    let mut state = shell(&toml::from_str("[keys]\nnavigate_pane_down = 'space'").unwrap());
    state.sidebar_width = 18;
    state.compose(90, 8).unwrap();
    state.handle_input_bytes(b"\x02");
    state.handle_input_bytes(b"w");
    let action = state.handle_input_bytes(b" ");
    assert!(
        matches!(action.actions.as_slice(), [ClientShellAction::Endpoint {request, ..}]
        if matches!(request.method, crate::api::schema::Method::PaneFocusDirection(_)))
    );
    assert!(state.folded_agents.is_empty());
    state.handle_input_bytes(b"\x1b[F");
    let frame = state.compose(90, 8).unwrap();
    assert!(state.workspace_scroll > 0);
    assert!(frame_rows(&frame)
        .iter()
        .any(|row| row.contains("Read logs")));
    state.handle_input_bytes(b"\x1b[H");
    state.compose(90, 8).unwrap();
    assert_eq!(state.workspace_scroll, 0);

    // Re-selecting a focused pane below the viewport after Home is a no-op
    // on the server: there won't be a new focus snapshot to scroll for us.
    state.handle_input_bytes(b"\x1b");
    let mut focused = project();
    focused.focused_pane_id = Some("pane_3".into());
    for agent in &mut focused.agents {
        agent.focused = agent.pane_id == "pane_3";
    }
    state.set_snapshot(Box::new(focused));
    state.compose(90, 8).unwrap();
    assert!(state.workspace_scroll > 0);
    state.handle_input_bytes(b"\x02");
    state.handle_input_bytes(b"w");
    state.handle_input_bytes(b"\x1b[H");
    state.handle_input_bytes(b"\x1b");
    state.compose(90, 8).unwrap();
    assert_eq!(state.workspace_scroll, 0);
    let mut outcome = ClientShellInput::default();
    state.handle_endpoint_navigation(crate::input::KeybindAction::FocusAgent(2), &mut outcome);
    assert!(outcome.repaint);
    let frame = state.compose(90, 8).unwrap();
    assert!(frame_rows(&frame)
        .iter()
        .any(|row| row.contains("Read logs")));
}

#[test]
fn expanded_sidebar_drag_and_reopen_use_the_same_width_limit() {
    for (settings, limit) in [
        ("", 64),
        ("[ui.sidebar]\nlayout = 'classic'", 64),
        ("[ui]\nsidebar_max_width = 36", 36),
        ("[ui]\nsidebar_max_width = 80", 80),
        ("[ui]\nsidebar_min_width = 50\nsidebar_max_width = 30", 64),
    ] {
        let config: Config = toml::from_str(settings).unwrap();
        let mut state = shell(&config);
        state.compose(120, 30).unwrap();
        let divider = state.hits.sidebar_divider;
        assert_eq!(divider.x + 1, 26);
        let mouse = |kind, column| {
            RawInputEvent::Mouse(MouseEvent {
                kind,
                column,
                row: divider.y + 2,
                modifiers: KeyModifiers::NONE,
            })
        };
        state.handle_raw_events(vec![mouse(
            MouseEventKind::Down(MouseButton::Left),
            divider.x,
        )]);
        let drag =
            state.handle_raw_events(vec![mouse(MouseEventKind::Drag(MouseButton::Left), 95)]);
        assert!(drag.resize && drag.repaint);
        state.compose(120, 30).unwrap();
        assert_eq!(state.hits.sidebar_divider.x + 1, limit);
        let mut saved = ClientShellConfig::from_config(&config);
        saved.preferences.sidebar_width = Some(96);
        let initial = saved.initial_surface_size(120, 30);
        assert_eq!(initial.cols, 120 - limit);
        assert_eq!(initial, ClientShellState::new(saved).surface_size(120, 30));
    }
}

#[test]
fn workspace_tree_classic_opt_out_and_reload_preserve_split_and_preferences() {
    let classic: Config = toml::from_str("[ui.sidebar]\nlayout = 'classic'").unwrap();
    let mut state = shell(&classic);
    state.sidebar_section_split = 0.6;
    let classic_rows = frame_rows(&state.compose(106, 28).unwrap());
    assert!(classic_rows.iter().any(|row| row.contains(" agents")));
    assert!(!state.hits.sidebar_section_divider.is_empty());
    assert_eq!(state.hits.agents.len(), 3);
    let previous: Config = toml::from_str("[ui.sidebar.agents]\nrow_gap = 0").unwrap();
    state.config.apply_live_config(&previous, &[], &[]);
    state.compose(106, 28).unwrap();
    assert!(state.hits.sidebar_section_divider.is_empty());
    assert_eq!(state.hits.agents.len(), 4);
    state.config.apply_live_config(&classic, &[], &[]);
    assert_eq!(classic_rows, frame_rows(&state.compose(106, 28).unwrap()));
}

#[test]
fn workspace_tree_never_borrows_a_sibling_machine_or_ambiguous_parent() {
    let mut state = shell(&Config::default());
    let mut local = project();
    local.agent_branches.push(AgentBranch {
        root_pane_id: "pane_3".into(),
        tasks: local.agent_branches[0].tasks.clone(),
    });
    state.set_snapshot(Box::new(local));
    let mut remote = local_endpoint();
    remote.endpoint_id = ClientEndpointId::Ssh(
        crate::client::endpoint::ProfileId::parse("0123456789abcdef0123456789abcdef").unwrap(),
    );
    let id = remote.endpoint_id.clone();
    state.endpoints.push(remote);
    state.set_endpoint_snapshot(&id, Box::new(project()));
    state.toggle_agent_fold(id.clone(), "ws_1".into());
    state.compose(106, 28).unwrap();
    assert_eq!(state.hits.endpoint_agents.len(), 3);
    assert!(state
        .hits
        .endpoint_agents
        .iter()
        .all(|(_, ep, _)| ep.is_local()));
    state.toggle_agent_fold(id.clone(), "ws_1".into());
    state.compose(106, 28).unwrap();
    assert_eq!(state.hits.endpoint_agents.len(), 7);
    let stale = state
        .hits
        .endpoint_agents
        .iter()
        .find(|(_, ep, _)| ep == &id)
        .unwrap()
        .0;
    let mut restarted = project();
    restarted.boot_id = "reboot".into();
    state.set_endpoint_snapshot(&id, Box::new(restarted));
    let click = state.handle_raw_events(vec![RawInputEvent::Mouse(MouseEvent {
        kind: MouseEventKind::Down(MouseButton::Left),
        column: stale.x + 3,
        row: stale.y,
        modifiers: KeyModifiers::NONE,
    })]);
    assert!(click.actions.is_empty() && click.requests.is_empty());
    state.mark_endpoint_disconnected(&id);
    state.compose(106, 28).unwrap();
    assert_eq!(state.hits.endpoint_agents.len(), 3);
    assert_eq!(state.sidebar_agent_targets().len(), 3);
    let remote_rect = state
        .hits
        .workspaces
        .iter()
        .find(|hit| hit.endpoint_id == id)
        .unwrap()
        .rect;
    let events = [
        MouseEventKind::Down(MouseButton::Left),
        MouseEventKind::Up(MouseButton::Left),
    ]
    .into_iter()
    .map(|kind| {
        RawInputEvent::Mouse(MouseEvent {
            kind,
            column: remote_rect.x + 5,
            row: remote_rect.y,
            modifiers: KeyModifiers::NONE,
        })
    })
    .collect();
    let click = state.handle_raw_events(events);
    assert!(click.actions.is_empty() && click.requests.is_empty());
}
