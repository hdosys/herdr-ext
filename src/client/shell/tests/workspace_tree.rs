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
    assert!(rows[2].contains("▾ client-shell") && rows[2].contains("? 4"));
    assert!(rows[3].contains("├─● Ship release"));
    assert!(rows[4].contains("│ └─● Check input"));
    assert!(rows[5].contains("│   └─? Check keyboard"));
    assert!(rows[6].contains("bindings"));
    assert!(rows[7].contains("└─● Read logs"));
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
    assert!(folded[2].contains("▸ client-shell") && folded[2].contains("? 4"));
    assert!(state.hits.agents.is_empty() && state.sidebar_agent_targets().is_empty());
    state.handle_input_bytes(b" ");
    state.compose(106, 20).unwrap();
    assert_eq!(state.hits.agents.len(), 4);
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
    let cell = |text| &buffer[cell_symbol_position(&frame, state.hits.workspace_body, text)];
    let palette = &state.config.palette;
    assert_eq!(cell("Ship").bg, palette.active_row_bg);
    assert_eq!(cell("Ship").fg, palette.yellow);
    assert_eq!(cell("✓").fg, palette.teal);
    assert_eq!(cell("Check input").fg, palette.teal);
    assert_eq!(cell("Read logs").fg, palette.subtext0);
    for text in ["Check keyboard", "bindings"] {
        assert_eq!(cell(text).fg, palette.red);
        assert!(cell(text)
            .modifier
            .contains(Modifier::BOLD | Modifier::ITALIC));
    }

    // A theme can use colors for small indicators that disappear as text.
    state.config.palette = Palette::catppuccin_latte();
    state.config.palette.red = state.config.palette.panel_bg;
    let frame = state.compose(106, 20).unwrap();
    let buffer = frame.to_ratatui_buffer().unwrap();
    let pos = cell_symbol_position(&frame, state.hits.workspace_body, "Check keyboard");
    assert_eq!(buffer[pos].fg, state.config.palette.text);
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
