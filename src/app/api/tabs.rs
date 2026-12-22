use std::path::PathBuf;

use crate::api::schema::{
    EventData, EventEnvelope, EventKind, ResponseResult, TabCreateAgentParams, TabCreateParams,
    TabListParams, TabMoveParams, TabRenameParams, TabTarget,
};
use crate::app::{App, Mode};

use super::responses::{encode_error, encode_success};

impl App {
    pub(super) fn handle_tab_list(&mut self, id: String, params: TabListParams) -> String {
        let tabs = if let Some(workspace_id) = params.workspace_id {
            let Some(ws_idx) = self.parse_workspace_id(&workspace_id) else {
                return workspace_not_found(id, &workspace_id);
            };
            let Some(_) = self.state.workspaces.get(ws_idx) else {
                return workspace_not_found(id, &workspace_id);
            };
            self.tab_list_info(ws_idx)
        } else {
            let mut tabs = Vec::new();
            for (ws_idx, ws) in self.state.workspaces.iter().enumerate() {
                for tab_idx in 0..ws.tabs.len() {
                    if let Some(tab) = self.tab_info(ws_idx, tab_idx) {
                        tabs.push(tab);
                    }
                }
            }
            tabs
        };

        encode_success(id, ResponseResult::TabList { tabs })
    }

    pub(super) fn handle_tab_get(&mut self, id: String, target: TabTarget) -> String {
        let Some((ws_idx, tab_idx)) = self.parse_tab_id(&target.tab_id) else {
            return tab_not_found(id, &target.tab_id);
        };
        let Some(tab) = self.tab_info(ws_idx, tab_idx) else {
            return tab_not_found(id, &target.tab_id);
        };

        encode_success(id, ResponseResult::TabInfo { tab })
    }

    pub(super) fn handle_tab_create(&mut self, id: String, params: TabCreateParams) -> String {
        let ws_idx = if let Some(workspace_id) = &params.workspace_id {
            let Some(ws_idx) = self.parse_workspace_id(workspace_id) else {
                return workspace_not_found(id, workspace_id);
            };
            ws_idx
        } else if let Some(active) = self.state.active {
            active
        } else {
            return encode_error(id, "workspace_not_found", "no active workspace");
        };
        let cwd = params.cwd.map(PathBuf::from).unwrap_or_else(|| {
            self.resolve_new_terminal_cwd(self.focused_pane_cwd_in_workspace(ws_idx))
        });
        let extra_env = match super::env::normalize_launch_env(params.env) {
            Ok(env) => env,
            Err((code, message)) => return encode_error(id, &code, message),
        };
        self.create_tab_for_request(
            id,
            ws_idx,
            cwd,
            TabOptions {
                label: params.label,
                focus: params.focus,
                extra_env,
                agent: None,
            },
        )
    }

    pub(super) fn handle_tab_create_agent(
        &mut self,
        id: String,
        params: TabCreateAgentParams,
        source_client: Option<u64>,
    ) -> String {
        let TabCreateAgentParams {
            workspace_id,
            expected_checkout,
            kind,
            args,
        } = params;
        // Validate the client's preference before allocating a tab. Never let
        // startup flags supplied by a client override the managed endpoint.
        let preference = crate::config::AgentConfig { kind, args };
        let (kind, args) = match preference.launch() {
            Ok(launch) => launch,
            Err(message) => return encode_error(id, "agent_config_invalid", message),
        };
        let Some(ws_idx) = self
            .state
            .workspaces
            .iter()
            .position(|ws| ws.id == workspace_id)
        else {
            return workspace_not_found(id, &workspace_id);
        };
        // The client's path is a precondition, never a choice of launch cwd.
        if self.workspace_info(ws_idx).worktree != expected_checkout {
            return encode_error(
                id,
                "checkout_changed",
                "This checkout changed. Reopen the project menu.",
            );
        }
        let cwd = match self.project_agent_cwd(ws_idx) {
            Ok(path) => path,
            Err((code, message)) => return encode_error(id, code, message),
        };
        let Ok(expected_cwd) = cwd.canonicalize() else {
            return encode_error(
                id,
                "workspace_unavailable",
                "Cannot verify the project directory.",
            );
        };
        self.create_tab_for_request(
            id,
            ws_idx,
            cwd,
            TabOptions {
                label: None,
                focus: true,
                extra_env: Vec::new(),
                agent: Some(RequestedAgent {
                    kind,
                    args,
                    source_client,
                    expected_cwd,
                }),
            },
        )
    }

    fn create_tab_for_request(
        &mut self,
        id: String,
        ws_idx: usize,
        cwd: PathBuf,
        options: TabOptions,
    ) -> String {
        let TabOptions {
            label,
            focus,
            extra_env,
            agent,
        } = options;
        let (rows, cols) = self.state.new_pane_size(crate::ui::NewPanePlacement::Alone);
        let default_shell = self.state.default_shell.clone();
        let scrollback_limit_bytes = self.state.pane_scrollback_limit_bytes;
        let host_terminal_theme = self.state.host_terminal_theme;
        let host_terminal_appearance = self.state.host_terminal_appearance;
        let result = self
            .state
            .workspaces
            .get_mut(ws_idx)
            .ok_or_else(|| std::io::Error::other("workspace disappeared"))
            .and_then(|ws| {
                ws.create_tab(
                    rows,
                    cols,
                    cwd,
                    scrollback_limit_bytes,
                    host_terminal_theme,
                    host_terminal_appearance,
                    crate::pane::PaneShellConfig::new(&default_shell, self.state.shell_mode),
                    extra_env,
                )
            });
        match result {
            Ok((tab_idx, terminal, runtime)) => {
                let launch = agent.map(|requested| {
                    runtime.reserve_project_launch();
                    (
                        requested.kind,
                        crate::app::ProjectAgentLaunch {
                            terminal_id: terminal.id.clone(),
                            cwd: requested.expected_cwd,
                            membership: self.state.workspaces[ws_idx].worktree_space.clone(),
                            args: requested.args,
                            source_client: requested.source_client,
                        },
                    )
                });
                self.terminal_runtimes.insert(terminal.id.clone(), runtime);
                self.state.terminals.insert(terminal.id.clone(), terminal);
                self.state.remove_alias_shadowed_by_new_pane(
                    self.state.workspaces[ws_idx].tabs[tab_idx].root_pane,
                );
                if let Some(label) = label {
                    let workspace_id = self.state.workspaces[ws_idx].id.clone();
                    let tab_id = self.public_tab_id(ws_idx, tab_idx).unwrap_or_else(|| {
                        crate::workspace::public_tab_id_for_number(&workspace_id, tab_idx + 1)
                    });
                    if let Some(tab) = self
                        .state
                        .workspaces
                        .get_mut(ws_idx)
                        .and_then(|ws| ws.tabs.get_mut(tab_idx))
                    {
                        tab.set_custom_name(label);
                        crate::logging::tab_renamed(&workspace_id, &tab_id);
                    }
                }
                if focus {
                    self.state.switch_workspace_tab(ws_idx, tab_idx);
                    self.state.mode = Mode::Terminal;
                }
                // Explicit and automatic launches are mutually exclusive. Both
                // use the same readiness checks and server-side name allocator.
                if let Some((kind, explicit)) = launch {
                    self.queue_tab_agent(ws_idx, tab_idx, kind, Some(explicit));
                } else {
                    self.queue_tab_auto_start_agent(ws_idx, tab_idx);
                }
                self.schedule_session_save();
                self.emit_tab_created_events(ws_idx, tab_idx);
                encode_success(
                    id,
                    self.tab_created_result(ws_idx, tab_idx)
                        .expect("new tab should produce a complete create response"),
                )
            }
            Err(err) => encode_error(id, "tab_create_failed", err.to_string()),
        }
    }

    pub(super) fn handle_tab_focus(&mut self, id: String, target: TabTarget) -> String {
        let Some((ws_idx, tab_idx)) = self.parse_tab_id(&target.tab_id) else {
            return tab_not_found(id, &target.tab_id);
        };
        self.state.switch_workspace_tab(ws_idx, tab_idx);
        let tab = self.tab_info(ws_idx, tab_idx).unwrap();

        encode_success(id, ResponseResult::TabInfo { tab })
    }

    pub(super) fn handle_tab_rename(&mut self, id: String, params: TabRenameParams) -> String {
        let Some((ws_idx, tab_idx)) = self.parse_tab_id(&params.tab_id) else {
            return tab_not_found(id, &params.tab_id);
        };
        let workspace_id = self.state.workspaces[ws_idx].id.clone();
        let tab_id = self.public_tab_id(ws_idx, tab_idx).unwrap_or_else(|| {
            crate::workspace::public_tab_id_for_number(&workspace_id, tab_idx + 1)
        });
        let Some(tab) = self
            .state
            .workspaces
            .get_mut(ws_idx)
            .and_then(|ws| ws.tabs.get_mut(tab_idx))
        else {
            return tab_not_found(id, &params.tab_id);
        };
        tab.set_custom_name(params.label.clone());
        crate::logging::tab_renamed(&workspace_id, &tab_id);
        self.schedule_session_save();
        self.emit_event(EventEnvelope {
            event: EventKind::TabRenamed,
            data: EventData::TabRenamed {
                tab_id: self.public_tab_id(ws_idx, tab_idx).unwrap(),
                workspace_id: self.public_workspace_id(ws_idx),
                label: params.label,
            },
        });
        let tab = self.tab_info(ws_idx, tab_idx).unwrap();

        encode_success(id, ResponseResult::TabInfo { tab })
    }

    pub(super) fn handle_tab_move(&mut self, id: String, params: TabMoveParams) -> String {
        let Some((ws_idx, tab_idx)) = self.parse_tab_id(&params.tab_id) else {
            return tab_not_found(id, &params.tab_id);
        };
        let Some(ws) = self.state.workspaces.get(ws_idx) else {
            return tab_not_found(id, &params.tab_id);
        };
        if params.insert_index > ws.tabs.len() {
            return encode_error(
                id,
                "tab_move_failed",
                format!("insert_index {} is out of bounds", params.insert_index),
            );
        }

        let tab_id = self
            .public_tab_id(ws_idx, tab_idx)
            .unwrap_or_else(|| crate::workspace::public_tab_id_for_number(&ws.id, tab_idx + 1));
        let workspace_id = self.public_workspace_id(ws_idx);
        let insert_index = params.insert_index;
        let moved = self
            .state
            .workspaces
            .get_mut(ws_idx)
            .is_some_and(|ws| ws.move_tab(tab_idx, insert_index));
        let tabs = self.tab_list_info(ws_idx);
        if moved {
            self.schedule_session_save();
            self.emit_event(EventEnvelope {
                event: EventKind::TabMoved,
                data: EventData::TabMoved {
                    tab_id,
                    workspace_id,
                    insert_index,
                    tabs: tabs.clone(),
                },
            });
        }

        encode_success(id, ResponseResult::TabList { tabs })
    }

    pub(super) fn handle_tab_close(&mut self, id: String, target: TabTarget) -> String {
        let Some((ws_idx, tab_idx)) = self.parse_tab_id(&target.tab_id) else {
            return tab_not_found(id, &target.tab_id);
        };
        let Some(tab_id) = self.public_tab_id(ws_idx, tab_idx) else {
            return tab_not_found(id, &target.tab_id);
        };
        let workspace_id = self.public_workspace_id(ws_idx);
        let Some(ws) = self.state.workspaces.get(ws_idx) else {
            return tab_not_found(id, &target.tab_id);
        };
        let closes_workspace = ws.tabs.len() <= 1;
        let terminal_ids = self.state.terminal_ids_for_tab(ws_idx, tab_idx);
        let pane_ids = ws
            .tabs
            .get(tab_idx)
            .map(|tab| tab.layout.pane_ids())
            .unwrap_or_default();

        if closes_workspace {
            if let Err(response) = self.require_restored_group_close_ready(
                &id,
                &self.state.workspace_close_indices(ws_idx),
            ) {
                return response;
            }
            if self.state.confirm_implicit_worktree_group_close(ws_idx) {
                return encode_error(
                    id,
                    "confirmation_required",
                    "closing this tab would close a worktree group",
                );
            }
            let workspace = self.workspace_info(ws_idx);
            self.state.selected = ws_idx;
            self.state.close_selected_workspace();
            self.state.remove_plugin_pane_records(pane_ids);
            self.shutdown_detached_terminal_runtimes();
            self.emit_event(EventEnvelope {
                event: EventKind::TabClosed,
                data: EventData::TabClosed {
                    tab_id,
                    workspace_id: workspace_id.clone(),
                },
            });
            self.emit_event(EventEnvelope {
                event: EventKind::WorkspaceClosed,
                data: EventData::WorkspaceClosed {
                    workspace_id,
                    workspace: Some(workspace),
                },
            });
            return encode_success(id, ResponseResult::Ok {});
        }

        let Some(ws) = self.state.workspaces.get_mut(ws_idx) else {
            return tab_not_found(id, &target.tab_id);
        };
        if !ws.close_tab(tab_idx) {
            return encode_error(
                id,
                "tab_close_failed",
                format!("tab {} could not be closed", target.tab_id),
            );
        }
        self.state.remove_plugin_pane_records(pane_ids);
        self.state.remove_unattached_terminal_ids(terminal_ids);
        self.shutdown_detached_terminal_runtimes();
        self.schedule_session_save();
        self.emit_event(EventEnvelope {
            event: EventKind::TabClosed,
            data: EventData::TabClosed {
                tab_id,
                workspace_id,
            },
        });

        encode_success(id, ResponseResult::Ok {})
    }

    fn tab_list_info(&self, ws_idx: usize) -> Vec<crate::api::schema::TabInfo> {
        self.state
            .workspaces
            .get(ws_idx)
            .map(|ws| {
                (0..ws.tabs.len())
                    .filter_map(|idx| self.tab_info(ws_idx, idx))
                    .collect()
            })
            .unwrap_or_default()
    }
}

struct TabOptions {
    label: Option<String>,
    focus: bool,
    extra_env: Vec<(String, String)>,
    agent: Option<RequestedAgent>,
}

struct RequestedAgent {
    kind: crate::detect::Agent,
    args: Vec<String>,
    source_client: Option<u64>,
    expected_cwd: PathBuf,
}

fn workspace_not_found(id: String, workspace_id: &str) -> String {
    encode_error(
        id,
        "workspace_not_found",
        format!("workspace {workspace_id} not found"),
    )
}

fn tab_not_found(id: String, tab_id: &str) -> String {
    encode_error(id, "tab_not_found", format!("tab {tab_id} not found"))
}

#[cfg(test)]
mod tests {
    use super::super::test_support::{exiting_test_command, shutdown_test_runtimes};
    use super::*;
    use crate::{
        api::schema::SuccessResponse,
        config::{Config, ShellModeConfig},
        workspace::Workspace,
    };

    #[test]
    fn api_tab_close_last_tab_closes_workspace_and_emits_both_events() {
        let event_hub = crate::api::EventHub::default();
        let (_api_tx, api_rx) = tokio::sync::mpsc::unbounded_channel();
        let mut app = App::new(
            &Config::default(),
            crate::app::AppPolicy::TEST,
            None,
            api_rx,
            event_hub.clone(),
        );
        app.state.workspaces = vec![Workspace::test_new("tabs")];
        app.state.active = Some(0);
        app.state.selected = 0;
        let tab_id = app.public_tab_id(0, 0).unwrap();
        let workspace_id = app.public_workspace_id(0);

        let response = app.handle_tab_close(
            "req".into(),
            TabTarget {
                tab_id: tab_id.clone(),
            },
        );

        let success: SuccessResponse = serde_json::from_str(&response).unwrap();
        assert_eq!(success.result, ResponseResult::Ok {});
        assert!(app.state.workspaces.is_empty());
        assert!(app.state.active.is_none());
        let events = event_hub.events_after(0);
        assert_eq!(
            events
                .iter()
                .map(|(_, event)| event.event)
                .collect::<Vec<_>>(),
            [EventKind::TabClosed, EventKind::WorkspaceClosed]
        );
        assert!(matches!(
            &events[0].1.data,
            EventData::TabClosed {
                tab_id: closed_tab_id,
                workspace_id: closed_workspace_id,
            } if closed_tab_id == &tab_id && closed_workspace_id == &workspace_id
        ));
        assert!(matches!(
            &events[1].1.data,
            EventData::WorkspaceClosed {
                workspace_id: closed_workspace_id,
                workspace: Some(workspace),
            } if closed_workspace_id == &workspace_id
                && workspace.workspace_id == workspace_id
        ));
    }

    #[test]
    fn api_tab_move_reorders_tabs_in_target_workspace() {
        let event_hub = crate::api::EventHub::default();
        let (_api_tx, api_rx) = tokio::sync::mpsc::unbounded_channel();
        let mut app = App::new(
            &Config::default(),
            crate::app::AppPolicy::TEST,
            None,
            api_rx,
            event_hub.clone(),
        );
        let mut workspace = Workspace::test_new("tabs");
        workspace.test_add_tab(Some("two"));
        workspace.test_add_tab(Some("three"));
        app.state.workspaces = vec![workspace];
        app.state.active = Some(0);
        app.state.selected = 0;
        let moved_root = app.state.workspaces[0].tabs[0].root_pane;
        let moved_id = app.public_tab_id(0, 0).unwrap();

        let response = app.handle_tab_move(
            "req".into(),
            TabMoveParams {
                tab_id: moved_id.clone(),
                insert_index: 3,
            },
        );

        let success: SuccessResponse = serde_json::from_str(&response).unwrap();
        let ResponseResult::TabList { tabs } = success.result else {
            panic!("expected tab list");
        };
        assert_eq!(app.state.workspaces[0].tabs[2].root_pane, moved_root);
        assert_eq!(tabs[2].tab_id, app.public_tab_id(0, 2).unwrap());
        let events = event_hub.events_after(0);
        assert!(events.iter().any(|(_, event)| {
            matches!(
                &event.data,
                EventData::TabMoved {
                    tab_id,
                    workspace_id,
                    insert_index: 3,
                    tabs,
                } if tab_id == &moved_id
                    && workspace_id == &app.public_workspace_id(0)
                    && tabs[2].tab_id == moved_id
            )
        }));
    }

    #[tokio::test]
    async fn project_agent_tab_validates_before_creation_and_uses_the_selected_checkout() {
        let (_tx, rx) = tokio::sync::mpsc::unbounded_channel();
        let mut app = App::new(
            &Config::default(),
            crate::app::AppPolicy::TEST,
            None,
            rx,
            crate::api::EventHub::default(),
        );
        app.state.default_shell = exiting_test_command().into();
        app.state.shell_mode = ShellModeConfig::NonLogin;
        app.state.new_terminal_cwd = crate::config::NewTerminalCwdConfig::Home;
        app.state.workspaces = vec![Workspace::test_new("active"), Workspace::test_new("target")];
        app.state.ensure_test_terminals();
        app.state.active = Some(0);
        let workspace_id = app.public_workspace_id(1);
        let mut params = TabCreateAgentParams {
            workspace_id: workspace_id.clone(),
            expected_checkout: None,
            kind: "opencode".into(),
            args: vec!["--model".into(), "test/model".into()],
        };
        for invalid in [
            TabCreateAgentParams {
                workspace_id: "2".into(),
                ..params.clone()
            },
            TabCreateAgentParams {
                workspace_id: "gone".into(),
                ..params.clone()
            },
            TabCreateAgentParams {
                kind: "unsupported".into(),
                ..params.clone()
            },
            TabCreateAgentParams {
                args: vec!["--port=1".into()],
                ..params.clone()
            },
            TabCreateAgentParams {
                args: vec!["bad\narg".into()],
                ..params.clone()
            },
        ] {
            let response = app.handle_tab_create_agent("rejected".into(), invalid, None);
            assert!(
                serde_json::from_str::<crate::api::schema::ErrorResponse>(&response).is_ok(),
                "{response}"
            );
        }
        let checkout = std::env::temp_dir();
        let target = &app.state.workspaces[1];
        let target_terminal = target
            .terminal_id(target.tabs[0].root_pane)
            .unwrap()
            .clone();
        let project_path = std::env::current_dir().unwrap();
        app.state.terminals.get_mut(&target_terminal).unwrap().cwd = project_path.clone();
        assert_eq!(app.project_agent_cwd(1).unwrap(), project_path);
        let space = crate::workspace::WorktreeSpaceMembership {
            key: "repo".into(),
            label: "test".into(),
            repo_root: project_path,
            checkout_path: checkout.clone(),
            is_linked_worktree: true,
        };
        app.state.workspaces[1].worktree_space = Some(space.clone());
        params.expected_checkout = app.workspace_info(1).worktree;
        app.pending_restored_worktree_spaces
            .push((workspace_id.clone(), space));
        assert_eq!(
            app.project_agent_cwd(1).unwrap_err().0,
            "worktree_operation_in_progress"
        );
        app.pending_restored_worktree_spaces.clear();
        app.pending_api_worktree_removes
            .insert(workspace_id.clone(), 42);
        assert_eq!(
            app.project_agent_cwd(1).unwrap_err().0,
            "worktree_operation_in_progress"
        );
        app.pending_api_worktree_removes.clear();
        let membership = app.state.workspaces[1].worktree_space.take();
        let stale = app.handle_tab_create_agent("stale".into(), params.clone(), Some(7));
        assert!(stale.contains("checkout_changed"));
        app.state.workspaces[1].worktree_space = membership;
        assert_eq!(app.state.active, Some(0));
        assert_eq!(app.state.terminals.len(), 2);
        assert!(app.pending_tab_auto_start_agents.is_empty());

        app.tab_auto_start_agent = Some(crate::detect::Agent::Codex);
        let response = app.handle_tab_create_agent("new".into(), params, Some(7));
        let success: SuccessResponse = serde_json::from_str(&response).unwrap();
        let ResponseResult::TabCreated { tab, root_pane } = success.result else {
            panic!("expected a new tab")
        };
        assert_eq!(app.state.active, Some(1));
        assert_eq!(app.state.workspaces[0].tabs.len(), 1);
        assert_eq!(app.state.workspaces[1].tabs.len(), 2);
        assert_eq!(tab.workspace_id, workspace_id);
        assert!(tab.focused && root_pane.focused);
        let created = &app.state.workspaces[1].tabs[1];
        let terminal_id = created.terminal_id(created.root_pane).unwrap();
        assert_ne!(terminal_id, &target_terminal);
        assert_eq!(
            crate::worktree::canonical_or_original(&app.state.terminals[terminal_id].cwd),
            crate::worktree::canonical_or_original(&checkout)
        );
        let [pending] = &app.pending_tab_auto_start_agents[..] else {
            panic!("expected only the explicitly requested launch")
        };
        assert_eq!(pending.pane_id, root_pane.pane_id);
        assert_eq!(pending.kind, crate::detect::Agent::OpenCode);
        let launch = pending.explicit.as_ref().unwrap();
        assert_eq!(&launch.terminal_id, terminal_id);
        assert_eq!(launch.cwd, checkout.canonicalize().unwrap());
        assert_eq!(
            launch
                .args
                .iter()
                .filter(|a| a.as_str() == "--port=0")
                .count(),
            1
        );
        assert!(launch
            .args
            .ends_with(&["--model".into(), "test/model".into()]));
        shutdown_test_runtimes(&mut app);
    }

    #[tokio::test]
    async fn tab_create_follows_cached_cwd_and_queues_configured_agent_for_root() {
        let event_hub = crate::api::EventHub::default();
        let (_api_tx, api_rx) = tokio::sync::mpsc::unbounded_channel();
        let mut app = App::new(
            &Config::default(),
            crate::app::AppPolicy::TEST,
            None,
            api_rx,
            event_hub,
        );
        app.tab_auto_start_agent = Some(crate::detect::Agent::OpenCode);
        app.state.default_shell = exiting_test_command().into();
        app.state.shell_mode = ShellModeConfig::NonLogin;
        let workspace = Workspace::test_new("tabs");
        let focused_pane = workspace.tabs[0].root_pane;
        app.state.workspaces = vec![workspace];
        app.state.active = Some(0);
        app.state.selected = 0;
        app.state.ensure_test_terminals();
        let cached_cwd = std::env::temp_dir();
        let terminal_id = app.state.workspaces[0]
            .terminal_id(focused_pane)
            .cloned()
            .unwrap();
        app.state.terminals.get_mut(&terminal_id).unwrap().cwd = cached_cwd.clone();

        let response = app.handle_tab_create(
            "req".into(),
            TabCreateParams {
                workspace_id: None,
                cwd: None,
                focus: false,
                label: None,
                env: Default::default(),
            },
        );

        let success: SuccessResponse = serde_json::from_str(&response).unwrap();
        assert!(matches!(success.result, ResponseResult::TabCreated { .. }));
        let created = &app.state.workspaces[0].tabs[1];
        let created_root = created.root_pane;
        let created_terminal_id = created.terminal_id(created.root_pane).unwrap();
        let created_cwd = &app.state.terminals.get(created_terminal_id).unwrap().cwd;
        assert_eq!(
            crate::worktree::canonical_or_original(created_cwd),
            crate::worktree::canonical_or_original(&cached_cwd)
        );
        assert_eq!(app.pending_tab_auto_start_agents.len(), 1);
        assert_eq!(
            app.pending_tab_auto_start_agents[0].pane_id,
            app.public_pane_id(0, created_root).unwrap()
        );
        shutdown_test_runtimes(&mut app);
    }
}
