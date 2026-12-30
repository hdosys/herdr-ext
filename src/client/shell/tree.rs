//! One row order for the expanded desktop sidebar, its scroll track and agent keys.
use super::aggregate_navigation::{aggregate_agent_rows, AggregateAgentRow, AggregateAgentTarget};
use super::render::{display_width, put_right_text, put_text, ShellRenderState};
use super::*;
use crate::api::schema::AgentStatus;
use crate::protocol::{endpoint::BranchTask, ClientShellAgent};

mod paint;

static DEFAULT_ROWS: std::sync::LazyLock<crate::config::SidebarConfig> =
    std::sync::LazyLock::new(crate::config::SidebarConfig::default);

// In the tree, project and machine names are already headers. A plain
// identity row followed by task labels belongs under that header, not in a
// second copy of it. Styled tokens and other user-defined content stay intact.
fn is_project_task_layout(rows: &[Vec<crate::config::AgentSidebarToken>]) -> bool {
    use crate::config::AgentSidebarToken::*;
    matches!(rows, [header, tab, pane]
        if matches!(header.as_slice(), [StateIcon, Workspace] | [StateIcon, Machine, Workspace])
        && tab.as_slice() == [Tab] && pane.as_slice() == [Pane])
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum TaskLayout {
    Default,
    Project,
    Custom,
}

impl TaskLayout {
    fn for_agent(agent: &ClientShellAgent, config: &ClientShellConfig) -> Self {
        let kind = agent
            .agent
            .as_deref()
            .and_then(crate::detect::parse_agent_label);
        let rows = config.agents.rows_for_agent(kind);
        if rows == &DEFAULT_ROWS.agents.rows {
            Self::Default
        } else if is_project_task_layout(rows) {
            Self::Project
        } else {
            Self::Custom
        }
    }

    fn uses_tab_heading(self, agent: &ClientShellAgent) -> bool {
        self == Self::Project
            || (self == Self::Default && agent.agent.as_deref() == Some("opencode"))
    }
}

// With only one real agent, a linked checkout needs one target, not a second
// expandable heading containing the checkout directory again. Arbitrary
// templates, extra agents and descendant tasks still need their own rows.
fn inline_worktree<'a>(
    entry: WorkspaceEntry,
    agents: &[Agent<'a>],
    config: &ClientShellConfig,
) -> Option<&'a ClientShellAgent> {
    use crate::config::SpaceSidebarToken as S;
    let [node] = agents else { return None };
    if !entry.indented || node.has_children || node.depth != 0 {
        return None;
    }
    let agent = node.pane?;
    let simple_agent = TaskLayout::for_agent(agent, config) != TaskLayout::Custom;
    let simple_space = config.spaces.rows == DEFAULT_ROWS.spaces.rows
        || matches!(config.spaces.rows.as_slice(), [line] if matches!(line.as_slice(),
            [S::StateIcon, S::Workspace] | [S::StateIcon, S::Workspace, S::GitStatus] | [S::Workspace]));
    (simple_agent && simple_space).then_some(agent)
}

pub(super) fn checkout_label(ws: &ClientShellWorkspace) -> &str {
    ws.branch
        .as_deref()
        .map(|branch| branch.strip_prefix("worktree/").unwrap_or(branch))
        .filter(|branch| !branch.is_empty())
        .unwrap_or_else(|| {
            if ws.custom_label {
                &ws.label
            } else {
                ws.label.strip_prefix("worktree-").unwrap_or(&ws.label)
            }
        })
}

fn session_title(agent: &ClientShellAgent) -> Option<&str> {
    agent
        .terminal_title_stripped
        .as_deref()
        .filter(|_| agent.agent.as_deref() == Some("opencode"))
        .and_then(|title| title.strip_prefix("OC | "))
        .map(str::trim)
        .filter(|title| !title.is_empty())
}

// Go to shares the task text, not the tree's grouping, folds or row layout.
pub(super) struct TaskTitles<'a> {
    tab: Option<&'a str>,
    task: Option<&'a str>,
    pane: Option<&'a str>,
    session: Option<&'a str>,
    pub(super) label: &'a str,
}

impl<'a> TaskTitles<'a> {
    pub(super) fn new(
        agent: &'a ClientShellAgent,
        workspace: &ClientShellWorkspace,
        tab: Option<&'a ClientShellTab>,
        pane: Option<&'a crate::protocol::ClientShellPane>,
        reported: Option<&'a BranchTask>,
    ) -> Self {
        let distinct = |title: &&str| !title.is_empty() && *title != workspace.label;
        let tab = tab
            .filter(|t| t.custom_label)
            .map(|t| t.label.trim())
            .filter(distinct);
        let task = agent
            .title
            .as_deref()
            .map(str::trim)
            .filter(distinct)
            .or_else(|| reported.map(|task| task.title.as_str()).filter(distinct));
        let pane = pane
            .and_then(|p| p.label.as_deref())
            .map(str::trim)
            .filter(distinct);
        // A selected OpenCode session can set OSC before its first lifecycle
        // report. This is a label only, never evidence of a parent edge.
        let session = session_title(agent).filter(distinct);
        let label = task
            .or(agent.display_agent.as_deref().filter(distinct))
            .or(pane)
            .or(session)
            .or(agent.name.as_deref())
            .or(tab)
            .or(agent.agent.as_deref())
            .or(agent.terminal_title_stripped.as_deref())
            .unwrap_or(&agent.pane_id);
        Self {
            tab,
            task,
            pane,
            session,
            label,
        }
    }

    pub(super) fn heading(
        &self,
        headings: &HashMap<&str, usize>,
    ) -> Option<(&'a str, Option<&'a str>)> {
        let tab = self.tab?;
        let shared = headings.get(tab).is_some_and(|n| *n > 1);
        let activity = [self.task, self.pane, self.session]
            .into_iter()
            .flatten()
            .find(|text| !shared || *text != tab);
        Some(match activity {
            Some(title) if shared => (title, Some(tab)),
            _ => (tab, activity.filter(|text| *text != tab)),
        })
    }
}

// Only the selected OpenCode root's validated task report carries this
// convention. A tab, OSC or pane title can literally discuss a subagent.
fn subagent_title(task: &BranchTask) -> Option<(&str, &str)> {
    let (title, role) = task.title.strip_suffix(" subagent)")?.rsplit_once(" (@")?;
    let title = title.trim_end();
    if title.is_empty()
        || role.is_empty()
        || !role
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, b'-' | b'_' | b'.'))
    {
        return None;
    }
    Some((title, role))
}

struct Agent<'a> {
    pane: Option<&'a ClientShellAgent>,
    task: Option<&'a BranchTask>,
    // Informational descendants route to the closest actual pane, but do not
    // take keyboard indices, own focus, or create synthetic terminal identities.
    target: &'a str,
    depth: usize,
    rails: u64,
    last: bool,
    has_children: bool,
}

impl Agent<'_> {
    fn status(&self) -> AgentStatus {
        match (self.pane, self.task) {
            (_, Some(task)) if task.status == AgentStatus::Blocked => AgentStatus::Blocked,
            (Some(pane), _) => pane.agent_status,
            (_, Some(task)) => task.status,
            _ => AgentStatus::Unknown,
        }
    }
}

type Groups<'a> = HashMap<(usize, &'a str), Vec<Agent<'a>>>;

fn workspace_status(ws: &ClientShellWorkspace, agents: &[Agent<'_>]) -> AgentStatus {
    agents
        .iter()
        .map(Agent::status)
        .fold(ws.agent_status, |current, next| {
            if status_priority(next) > status_priority(current) {
                next
            } else {
                current
            }
        })
}

// Only already resolved rows contribute descendant activity. In particular a
// filtered or ambiguous branch must not expand an otherwise quiet checkout.
fn tree_entries(
    snapshot: &ClientShellSnapshot,
    collapsed: &HashSet<String>,
    ep: &ClientShellEndpoint,
    index: usize,
    groups: &Groups<'_>,
    selected: Option<&WorkspaceNavigationTarget>,
) -> Vec<WorkspaceEntry> {
    let preview = selected
        .filter(|t| t.endpoint_id == ep.endpoint_id)
        .map(|t| t.workspace_id.as_str());
    sidebar::grouped_entries(
        snapshot,
        collapsed,
        Some(&ep.expanded_worktrees),
        preview,
        |ws| {
            groups
                .get(&(index, ws.workspace_id.as_str()))
                .map_or(ws.agent_status, |agents| workspace_status(ws, agents))
        },
    )
}

// Grouped is stable catalog order. Only an explicit rank (priority or a
// sorted agent view) moves a machine, as a whole, to its first matching agent.
fn machine_order(
    endpoints: &[ClientShellEndpoint],
    active: &ClientEndpointId,
    config: &ClientShellConfig,
    ranked: Option<&[AggregateAgentRow<'_>]>,
) -> Vec<usize> {
    let mut order: Vec<_> = (0..endpoints.len()).collect();
    if order.len() < 2 {
        return order;
    }
    let sorted = config.agent_panel_sort == crate::config::AgentPanelSortConfig::Priority
        || endpoints
            .iter()
            .find(|ep| &ep.endpoint_id == active)
            .and_then(ClientShellState::endpoint_agent_view)
            .is_some_and(|view| matches!(view, Ok(Some(v)) if !v.sort.is_empty()));
    if sorted {
        let rows;
        let ranked = match ranked {
            Some(ranked) => ranked,
            None => {
                rows = aggregate_agent_rows(endpoints, active, config.agent_panel_sort);
                &rows
            }
        };
        let mut first = vec![usize::MAX; order.len()];
        for (rank, row) in ranked.iter().enumerate().rev() {
            if !row.endpoint.stale() {
                first[row.endpoint.endpoint_index] = rank;
            }
        }
        order.sort_by_key(|index| first[*index]);
    }
    order
}

fn groups<'a>(
    endpoints: &'a [ClientShellEndpoint],
    active: &ClientEndpointId,
    rows: Vec<AggregateAgentRow<'a>>,
) -> Groups<'a> {
    let mut groups = Groups::new();
    let mut branches = HashMap::new();
    let mut attached = HashMap::new();
    let mut nested = HashSet::new();
    let active_filter = endpoints
        .iter()
        .find(|ep| &ep.endpoint_id == active)
        .and_then(|ep| match ClientShellState::endpoint_agent_view(ep) {
            Some(Ok(view)) => Some(view.as_ref().is_some_and(|v| v.filter.is_some())),
            _ if ep.agent_view_projection_supported
                && ep
                    .snapshot
                    .as_ref()
                    .is_some_and(|s| s.agent_view_label.is_none()) =>
            {
                Some(false)
            }
            _ => None,
        });
    if endpoints.iter().any(|ep| {
        ep.snapshot
            .as_ref()
            .is_some_and(|s| !s.agent_branches.is_empty())
    }) {
        for row in &rows {
            attached.insert(
                (row.endpoint.endpoint_index, row.agent.pane_id.as_str()),
                row.agent,
            );
        }
        for (index, endpoint) in endpoints.iter().enumerate() {
            let Some(snapshot) = endpoint.snapshot.as_deref() else {
                continue;
            };
            let filtered = active_filter.unwrap_or(snapshot.agent_view_label.is_some());
            // Older peers can send independently assembled branches. Keep
            // ambiguous children top-level regardless of report/filter order.
            let mut owners = HashMap::new();
            for branch in &snapshot.agent_branches {
                owners.insert(branch.root_pane_id.as_str(), false);
                for id in branch.tasks.iter().filter_map(|t| t.pane_id.as_deref()) {
                    owners
                        .entry(id)
                        .and_modify(|unique| *unique = false)
                        .or_insert(true);
                }
            }
            for branch in &snapshot.agent_branches {
                let key = (index, branch.root_pane_id.as_str());
                let Some(root) = attached.get(&key) else {
                    continue;
                };
                if branch.tasks.len() > 64 || branches.contains_key(&key) || nested.contains(&key) {
                    continue;
                }
                let mut children = vec![Vec::new(); branch.tasks.len() + 1];
                let mut valid = vec![false; children.len()];
                valid[0] = true;
                for (i, task) in branch.tasks.iter().enumerate() {
                    if task.parent > i || !valid[task.parent] {
                        continue;
                    }
                    if let Some(id) = task.pane_id.as_deref() {
                        let child = (index, id);
                        if owners.get(id) != Some(&true)
                            || attached
                                .get(&child)
                                .is_none_or(|a| a.workspace_id != root.workspace_id)
                            || !nested.insert(child)
                        {
                            continue;
                        }
                    } else if filtered {
                        // A filtered view cannot evaluate a task with no pane facts.
                        continue;
                    }
                    valid[i + 1] = true;
                    children[task.parent].push(i);
                }
                branches.insert(key, (branch, children));
            }
        }
    }

    // Walk the snapshot order, not hash order. A pane already attached to its
    // creator appears once, even if the split layout placed it before the root.
    for row in rows {
        let index = row.endpoint.endpoint_index;
        let id = row.agent.pane_id.as_str();
        if nested.contains(&(index, id)) {
            continue;
        }
        let group = groups
            .entry((index, row.agent.workspace_id.as_str()))
            .or_default();
        group.push(Agent {
            pane: Some(row.agent),
            task: None,
            target: id,
            depth: 0,
            rails: 0,
            last: true,
            has_children: branches
                .get(&(index, id))
                .is_some_and(|(_, children)| !children[0].is_empty()),
        });
        let Some((branch, children)) = branches.get(&(index, id)) else {
            continue;
        };
        let mut stack = vec![(0, id, 0usize, 0u64)];
        while let Some((parent, target, depth, rails)) = stack.pop() {
            let (target, rails) = if parent == 0 {
                (target, rails)
            } else {
                let task = &branch.tasks[parent - 1];
                let pane = task
                    .pane_id
                    .as_deref()
                    .and_then(|id| attached.get(&(index, id)).copied());
                let target = pane.map_or(target, |agent| agent.pane_id.as_str());
                let last = children[task.parent].last() == Some(&(parent - 1));
                group.push(Agent {
                    pane,
                    task: Some(task),
                    target,
                    depth,
                    rails,
                    last,
                    has_children: !children[parent].is_empty(),
                });
                let continuation = if last {
                    0
                } else {
                    1u64.checked_shl(depth as u32).unwrap_or(0)
                };
                (target, rails | continuation)
            };
            for child in children[parent].iter().rev() {
                stack.push((child + 1, target, depth + 1, rails));
            }
        }
    }
    groups
}

impl ClientShellState {
    fn tree_selection(&self) -> Option<&WorkspaceNavigationTarget> {
        let target = if self.mode == ClientShellMode::Navigate {
            self.navigate_workspace_id.as_ref()
        } else {
            self.pending_workspace_highlight
                .as_ref()
                .map(|pending| &pending.target)
        };
        target.filter(|t| self.navigation_target_valid(t))
    }

    pub(super) fn displayed_entries(
        &self,
        endpoint: &ClientEndpointId,
        snapshot: &ClientShellSnapshot,
    ) -> Vec<WorkspaceEntry> {
        let empty = HashSet::new();
        let collapsed = self
            .collapsed_groups_for_endpoint(endpoint)
            .unwrap_or(&empty);
        let Some((index, ep)) = self
            .endpoints
            .iter()
            .enumerate()
            .find(|(_, ep)| &ep.endpoint_id == endpoint)
            .filter(|_| self.tree_active())
        else {
            return sidebar::workspace_entries(snapshot, collapsed);
        };
        let groups = if !snapshot.agent_branches.is_empty()
            && snapshot.workspaces.iter().any(|ws| ws.worktree.is_some())
        {
            let ranked = aggregate_agent_rows(
                &self.endpoints,
                &self.active_endpoint_id,
                self.config.agent_panel_sort,
            );
            groups(&self.endpoints, &self.active_endpoint_id, ranked)
        } else {
            Groups::new()
        };
        tree_entries(
            snapshot,
            collapsed,
            ep,
            index,
            &groups,
            self.tree_selection(),
        )
    }

    pub(super) fn workspace_endpoints(&self) -> impl Iterator<Item = &ClientShellEndpoint> {
        let order = if self.tree_active() {
            machine_order(
                &self.endpoints,
                &self.active_endpoint_id,
                &self.config,
                None,
            )
        } else {
            (0..self.endpoints.len()).collect()
        };
        order.into_iter().map(|index| &self.endpoints[index])
    }

    pub(super) fn tree_active(&self) -> bool {
        self.config.sidebar_layout == SidebarLayout::Tree
            && !self.sidebar_collapsed
            && !self.mobile_layout_active()
    }

    pub(super) fn toggle_agent_fold(&mut self, endpoint: ClientEndpointId, workspace: String) {
        let Some((index, ep)) = self.endpoints.iter().enumerate().find(|(_, ep)| {
            ep.endpoint_id == endpoint && ep.status == ClientEndpointStatus::Online
        }) else {
            return;
        };
        let Some(snapshot) = ep.snapshot.as_deref() else {
            return;
        };
        let Some(ws) = snapshot
            .workspaces
            .iter()
            .find(|ws| ws.workspace_id == workspace)
        else {
            return;
        };
        if !snapshot.agents.iter().any(|a| a.workspace_id == workspace) {
            return;
        }
        if ws.worktree.as_ref().is_some_and(|w| w.is_linked_worktree) {
            let ranked = aggregate_agent_rows(
                &self.endpoints,
                &self.active_endpoint_id,
                self.config.agent_panel_sort,
            );
            let groups = groups(&self.endpoints, &self.active_endpoint_id, ranked);
            let Some(agents) = groups.get(&(index, workspace.as_str())) else {
                return;
            };
            let empty = HashSet::new();
            let collapsed = self
                .collapsed_groups_for_endpoint(&endpoint)
                .unwrap_or(&empty);
            let Some(entry) = tree_entries(
                snapshot,
                collapsed,
                ep,
                index,
                &groups,
                self.tree_selection(),
            )
            .into_iter()
            .find(|e| snapshot.workspaces[e.index].workspace_id == workspace) else {
                return;
            };
            if inline_worktree(entry, agents, &self.config).is_some() {
                return;
            }
        }
        let folded = self.folded_agents.entry(endpoint).or_default();
        if !folded.remove(&workspace) {
            folded.insert(workspace);
        }
    }

    pub(super) fn tree_key(
        &mut self,
        key: &crate::input::TerminalKey,
        outcome: &mut ClientShellInput,
    ) -> bool {
        if !self.tree_active()
            || !key.modifiers.is_empty()
            || !tree_key_available(&self.config.keybinds, key)
        {
            return false;
        }
        let page = self
            .hits
            .workspace_scroll_metrics
            .as_ref()
            .map_or(1, |s| s.viewport_rows.saturating_sub(1).max(1));
        let limit = self.hits.workspace_max_scroll;
        match key.code {
            KeyCode::Char('t') => {
                let Some(target) = self
                    .navigate_workspace_id
                    .clone()
                    .filter(|target| self.navigation_target_valid(target))
                else {
                    return false;
                };
                let Some(key) = self
                    .endpoints
                    .iter()
                    .find(|ep| ep.endpoint_id == target.endpoint_id)
                    .and_then(|ep| ep.snapshot.as_deref())
                    .and_then(|snapshot| {
                        let index = snapshot
                            .workspaces
                            .iter()
                            .position(|ws| ws.workspace_id == target.workspace_id)?;
                        sidebar::parent_group_key(snapshot, index)
                    })
                else {
                    return false;
                };
                self.toggle_collapsed_group(&target.endpoint_id, key);
                self.reveal_navigation_workspace = true;
                self.persist_chrome_preferences(outcome);
                return true;
            }
            KeyCode::Char(' ') => {
                if let Some(target) = self
                    .navigate_workspace_id
                    .clone()
                    .filter(|target| self.navigation_target_valid(target))
                {
                    self.toggle_agent_fold(target.endpoint_id, target.workspace_id);
                    self.reveal_navigation_workspace = true;
                }
                return true;
            }
            KeyCode::Home => self.workspace_scroll = 0,
            KeyCode::End => self.workspace_scroll = limit,
            KeyCode::PageUp => self.workspace_scroll = self.workspace_scroll.saturating_sub(page),
            KeyCode::PageDown => {
                self.workspace_scroll = self.workspace_scroll.saturating_add(page).min(limit)
            }
            _ => return false,
        }
        self.reveal_focused_workspace = false;
        self.reveal_navigation_workspace = false;
        true
    }

    pub(super) fn sidebar_agent_targets(&self) -> Vec<AggregateAgentTarget> {
        if !self.tree_active() {
            return aggregate_navigation::online_agent_targets(
                &self.endpoints,
                &self.active_endpoint_id,
                self.config.agent_panel_sort,
            );
        }
        let ranked = aggregate_agent_rows(
            &self.endpoints,
            &self.active_endpoint_id,
            self.config.agent_panel_sort,
        );
        let order = machine_order(
            &self.endpoints,
            &self.active_endpoint_id,
            &self.config,
            Some(&ranked),
        );
        let groups = groups(&self.endpoints, &self.active_endpoint_id, ranked);
        let mut targets = Vec::new();
        let empty = HashSet::new();
        let selected = self.tree_selection();
        for index in order {
            let ep = &self.endpoints[index];
            let Some(snapshot) = ep.snapshot.as_deref() else {
                continue;
            };
            if ep.status != ClientEndpointStatus::Online
                || (self.multi_endpoint_active()
                    && self.collapsed_endpoints.contains(&ep.endpoint_id))
            {
                continue;
            }
            let collapsed = self
                .collapsed_groups_for_endpoint(&ep.endpoint_id)
                .unwrap_or(&empty);
            for entry in tree_entries(snapshot, collapsed, ep, index, &groups, selected) {
                let id = snapshot.workspaces[entry.index].workspace_id.as_str();
                let Some(agents) = groups.get(&(index, id)) else {
                    continue;
                };
                if self
                    .folded_agents
                    .get(&ep.endpoint_id)
                    .is_some_and(|set| set.contains(id))
                    && inline_worktree(entry, agents, &self.config).is_none()
                {
                    continue;
                }
                targets.extend(agents.iter().filter(|row| row.pane.is_some()).map(|row| {
                    AggregateAgentTarget {
                        endpoint_id: ep.endpoint_id.clone(),
                        pane_id: row.target.into(),
                    }
                }));
            }
        }
        targets
    }
}

pub(super) fn tree_key_available(
    bindings: &LiveKeybindConfig,
    key: &crate::input::TerminalKey,
) -> bool {
    let nav = &bindings.keybinds.navigate;
    !bindings.matches_prefix(key)
        && ![
            &nav.workspace_up,
            &nav.workspace_down,
            &nav.pane_left,
            &nav.pane_right,
            &nav.pane_up,
            &nav.pane_down,
        ]
        .iter()
        .any(|binding| binding.matches_direct_key(key))
        && crate::input::resolve_prefix_binding(&bindings.keybinds, key).is_none()
}

enum Item<'a> {
    Machine,
    NoAgents,
    Worktrees(WorktreeGroup),
    Checkout {
        entry: WorkspaceEntry,
        agent: &'a ClientShellAgent,
        title: Option<&'a str>,
        label: &'a str,
    },
    Workspace {
        entry: WorkspaceEntry,
        status: AgentStatus,
        count: usize,
        folded: bool,
        focused_task: bool,
        marked_parent: bool,
        tokens: Option<Vec<Vec<crate::ui::ResolvedToken>>>,
    },
    Agent {
        node: Agent<'a>,
        label: String,
        role: Option<&'a str>,
        detail: Option<&'a str>,
        custom: Option<agent_sidebar::AgentRow>,
    },
}

struct Row<'a> {
    endpoint: &'a ClientShellEndpoint,
    workspace: Option<&'a ClientShellWorkspace>,
    indent: u16,
    item: Item<'a>,
}

fn rows<'a>(
    state: &ShellRenderState<'a>,
    config: &ClientShellConfig,
    machines: bool,
) -> Vec<Row<'a>> {
    let ranked = aggregate_agent_rows(
        state.endpoints,
        state.active_endpoint_id,
        config.agent_panel_sort,
    );
    let order = machine_order(
        state.endpoints,
        state.active_endpoint_id,
        config,
        Some(&ranked),
    );
    let mut groups = groups(state.endpoints, state.active_endpoint_id, ranked);
    let mut rows = Vec::new();
    let empty = HashSet::new();
    for index in order {
        let ep = &state.endpoints[index];
        if machines {
            rows.push(Row {
                endpoint: ep,
                workspace: None,
                indent: 0,
                item: Item::Machine,
            });
            if state.collapsed_endpoints.contains(&ep.endpoint_id) {
                continue;
            }
        }
        let Some(snapshot) = ep.snapshot.as_deref() else {
            continue;
        };
        let tabs: HashMap<_, _> = snapshot
            .tabs
            .iter()
            .map(|tab| (tab.tab_id.as_str(), tab))
            .collect();
        let mut tab_counts = HashMap::new();
        for tab in &snapshot.tabs {
            *tab_counts
                .entry(tab.workspace_id.as_str())
                .or_insert(0usize) += 1;
        }
        let panes: HashMap<_, _> = snapshot
            .panes
            .iter()
            .map(|pane| (pane.pane_id.as_str(), pane))
            .collect();
        let collapsed = endpoint_sidebar::collapsed_groups_for_endpoint(state, &ep.endpoint_id)
            .unwrap_or(&empty);
        // A preview takes precedence over the live focus, including across
        // machines. Resolve the checkout once, not once per project heading.
        let selected_checkout = snapshot.workspaces.iter().find_map(|ws| {
            let repo = ws.worktree.as_ref()?;
            let marked = state.selected_workspace_id.map_or_else(
                || &ep.endpoint_id == state.active_endpoint_id && ws.focused,
                |target| target.matches(&ep.endpoint_id, &ws.workspace_id),
            );
            (repo.is_linked_worktree && marked).then_some(repo.key.as_str())
        });
        let mut previous_has_agents = false;
        for entry in tree_entries(
            snapshot,
            collapsed,
            ep,
            index,
            &groups,
            state.selected_workspace_id,
        ) {
            let workspace = &snapshot.workspaces[entry.index];
            let id = workspace.workspace_id.as_str();
            let agents = groups.remove(&(index, id)).unwrap_or_default();
            let indent = u16::from(machines) * 2;
            if previous_has_agents && !entry.project_has_agents {
                // This heading is not a workspace, click target or key index.
                rows.push(Row {
                    endpoint: ep,
                    workspace: None,
                    indent,
                    item: Item::NoAgents,
                });
            }
            previous_has_agents = entry.project_has_agents;
            if let Some(agent) = inline_worktree(entry, &agents, config) {
                let label = checkout_label(workspace);
                let title = [
                    agent.title.as_deref(),
                    session_title(agent),
                    panes
                        .get(agent.pane_id.as_str())
                        .and_then(|p| p.label.as_deref()),
                    workspace.custom_label.then_some(workspace.label.as_str()),
                    tabs.get(agent.tab_id.as_str())
                        .filter(|t| t.custom_label)
                        .map(|t| t.label.as_str()),
                    agent.display_agent.as_deref(),
                ]
                .into_iter()
                .flatten()
                .map(str::trim)
                .find(|title| {
                    !title.is_empty()
                        && *title != label
                        && (workspace.custom_label || *title != workspace.label)
                        && Some(*title) != workspace.branch.as_deref()
                        && title.strip_prefix("worktree-") != Some(label)
                        && Some(*title) != agent.agent.as_deref()
                });
                rows.push(Row {
                    endpoint: ep,
                    workspace: Some(workspace),
                    indent,
                    item: Item::Checkout {
                        entry,
                        agent,
                        title,
                        label,
                    },
                });
                continue;
            }
            let folded = state
                .folded_agents
                .get(&ep.endpoint_id)
                .is_some_and(|set| set.contains(id));
            let summary = entry.group.filter(|g| g.summary_row);
            let mut status = workspace_status(workspace, &agents);
            if let Some(group) = entry.group.filter(|g| g.folded && summary.is_none()) {
                if status_priority(group.status) > status_priority(status) {
                    status = group.status;
                }
            }
            let focused_task = !folded
                && agents
                    .iter()
                    .any(|agent| agent.pane.is_some_and(|p| p.focused));
            // A duplicate repository parent is not proof of ownership.
            let marked_parent = entry.group.is_some_and(|g| g.single_parent)
                && workspace
                    .worktree
                    .as_ref()
                    .is_some_and(|repo| Some(repo.key.as_str()) == selected_checkout);
            let tokens = (config.spaces.rows != DEFAULT_ROWS.spaces.rows).then(|| {
                let mut lines =
                    sidebar::workspace_rows(workspace, status, entry.indented, &config.spaces);
                // A plain leading state icon belongs to the right-hand summary.
                // Do not touch explicitly styled icons or other custom tokens.
                if let Some(line) = lines.first_mut() {
                    use crate::ui::ResolvedTokenKind::{StateIcon, Workspace};
                    if matches!(line.as_slice(), [icon, name, ..] if matches!(icon.kind, StateIcon)
                        && icon.style == Default::default() && matches!(name.kind, Workspace(_)))
                    {
                        line.remove(0);
                    }
                }
                lines
            });
            rows.push(Row {
                endpoint: ep,
                workspace: Some(workspace),
                indent,
                item: Item::Workspace {
                    entry,
                    status,
                    count: agents.len(),
                    folded,
                    focused_task,
                    marked_parent,
                    tokens,
                },
            });
            let visible = if folded { Vec::new() } else { agents };
            // Only peer tasks compete for a heading. A nested pane sharing
            // its root's tab or a matching title elsewhere is not a duplicate.
            let mut headings = HashMap::new();
            if visible.len() > 1 {
                for agent in visible
                    .iter()
                    .filter(|node| node.depth == 0)
                    .filter_map(|node| node.pane)
                {
                    if let Some(tab) = tabs.get(agent.tab_id.as_str()).filter(|t| {
                        t.custom_label
                            && TaskLayout::for_agent(agent, config).uses_tab_heading(agent)
                    }) {
                        *headings.entry(tab.label.trim()).or_insert(0usize) += 1;
                    }
                }
            }
            for node in visible {
                let mut custom = None;
                let mut detail = None;
                let mut label = if let Some(agent) = node.pane {
                    let pane = panes.get(agent.pane_id.as_str()).copied();
                    let tab = tabs.get(agent.tab_id.as_str()).copied().filter(|t| {
                        t.custom_label || tab_counts.get(id).copied().unwrap_or_default() > 1
                    });
                    let layout = TaskLayout::for_agent(agent, config);
                    if layout == TaskLayout::Custom {
                        let mut row = agent_sidebar::configured_agent_row(
                            agent,
                            workspace,
                            tab.map(|t| t.label.as_str()),
                            pane,
                            config,
                            machines.then_some(ep.label.as_str()),
                        );
                        row.focused &= &ep.endpoint_id == state.active_endpoint_id
                            && state.selected_workspace_id.is_none();
                        row.status = node.status();
                        custom = Some(row);
                    }
                    let titles = TaskTitles::new(agent, workspace, tab, pane, node.task);
                    let label = titles.label;
                    // A shared tab describes the root, never its launched children.
                    let task_header = node.depth == 0 && layout.uses_tab_heading(agent);
                    if let Some((heading, activity)) =
                        titles.heading(&headings).filter(|_| task_header)
                    {
                        detail = activity;
                        heading.to_owned()
                    } else if let Some(auto) = tab
                        .filter(|t| {
                            layout == TaskLayout::Project && node.depth == 0 && !t.custom_label
                        })
                        .map(|t| t.label.trim())
                        .filter(|name| !name.is_empty() && *name != workspace.label)
                        .filter(|name| *name != label)
                    {
                        format!("{auto} · {label}")
                    } else if let Some(tab) = titles.tab.filter(|name| {
                        node.depth == 0
                            && titles.task.is_none()
                            && titles.session.is_none()
                            && *name != label
                    }) {
                        format!("{label} · {tab}")
                    } else {
                        label.to_owned()
                    }
                } else {
                    node.task
                        .map_or_else(String::new, |task| task.title.clone())
                };
                let role = node.task.and_then(|task| {
                    let (title, role) = subagent_title(task)?;
                    // A more recent pane activity still takes precedence. Never
                    // strip a suffix from that independent source of text.
                    if label == task.title {
                        label.truncate(title.len());
                    }
                    Some(role)
                });
                rows.push(Row {
                    endpoint: ep,
                    workspace: Some(workspace),
                    indent: indent + u16::from(entry.indented) * 4,
                    item: Item::Agent {
                        node,
                        label,
                        role,
                        detail,
                        custom,
                    },
                });
            }
            if let Some(summary) = summary {
                rows.push(Row {
                    endpoint: ep,
                    workspace: Some(workspace),
                    indent,
                    item: Item::Worktrees(summary),
                });
            }
        }
    }
    rows
}

pub(super) fn render(
    buffer: &mut Buffer,
    area: Rect,
    active: Option<&ClientShellSnapshot>,
    config: &ClientShellConfig,
    state: &mut ShellRenderState<'_>,
    hits: &mut ShellHitMap,
) {
    *state.visible_tree_selection_at = None;
    if area.is_empty() {
        return;
    }
    let palette = &config.palette;
    render::render_sidebar_background(buffer, area, palette);
    hits.sidebar_divider = Rect::new(area.right() - 1, area.y, 1, area.height);
    let content = Rect::new(area.x, area.y, area.width.saturating_sub(1), area.height);
    let machines = state.endpoints.len() > 1;
    paint::chrome(buffer, content, machines, active, config, state, hits);
    let body = Rect::new(
        content.x,
        content.y.saturating_add(WORKSPACE_HEADER_ROWS),
        content.width,
        content.height.saturating_sub(WORKSPACE_HEADER_ROWS + 1),
    );
    if body.is_empty() {
        return;
    }
    hits.workspace_body = body;
    let rows = rows(state, config, machines);
    let gaps: Vec<_> = rows
        .iter()
        .enumerate()
        .map(
            |(i, row)| match (&row.item, rows.get(i + 1).map(|next| &next.item)) {
                (Item::Machine | Item::NoAgents, _) => 0,
                (_, Some(Item::NoAgents)) => config.spaces.row_gap.max(1),
                (_, Some(Item::Workspace { entry, .. })) if !entry.indented => config
                    .spaces
                    .row_gap
                    .max(u16::from(entry.project_has_agents)),
                (Item::Agent { .. }, Some(Item::Agent { .. })) => config.agents.row_gap,
                _ => 0,
            },
        )
        .collect();
    let mut width = body.width;
    let mut heights: Vec<_> = rows.iter().map(|row| row.height(width)).collect();
    let metrics =
        scroll::list_scroll_metrics(&heights, &gaps, body.height, *state.workspace_scroll);
    let scrollbar = metrics.max_offset_from_bottom > 0 && width > 1;
    if scrollbar {
        width -= 1;
        for (row, height) in rows.iter().zip(&mut heights) {
            *height = row.height(width);
        }
    }
    let navigation = std::mem::take(state.reveal_navigation_workspace);
    let reveal = std::mem::take(state.reveal_focused_workspace);
    let target = {
        let selected = state.selected_workspace_id;
        let focused_pane = active.and_then(|snapshot| snapshot.focused_pane_id.as_deref());
        let mut workspace = None;
        let mut project = None;
        let target = rows
            .iter()
            .enumerate()
            .find_map(|(index, row)| {
                let ws = row.workspace?;
                let endpoint = &row.endpoint.endpoint_id;
                if matches!(
                    row.item,
                    Item::Workspace {
                        marked_parent: true,
                        ..
                    }
                ) {
                    project = Some(index);
                }
                if let Some(target) = selected {
                    return (matches!(row.item, Item::Workspace { .. } | Item::Checkout { .. })
                        && target.matches(endpoint, &ws.workspace_id))
                    .then_some(index);
                }
                if endpoint != state.active_endpoint_id || !ws.focused {
                    return None;
                }
                match &row.item {
                    Item::Workspace { .. } | Item::Checkout { .. } => workspace = Some(index),
                    Item::Agent { node, .. }
                        if node.pane.is_some() && Some(node.target) == focused_pane =>
                    {
                        return Some(index)
                    }
                    _ => {}
                }
                None
            })
            .or(workspace);
        if let Some(target) = target.filter(|_| navigation || reveal) {
            // When a project moves up, reveal its heading along with the
            // focused task if both fit. A long block still prioritizes the task.
            let mut start = *state.workspace_scroll;
            if project.is_some_and(|i| i < start) || target < start {
                start = project
                    .or(workspace)
                    .unwrap_or(target)
                    .max((target + 1).saturating_sub(usize::from(body.height)));
            }
            *state.workspace_scroll =
                scroll::list_scroll_start_to_reveal(&heights, &gaps, body.height, start, target);
        }
        target
    };
    let metrics =
        scroll::list_scroll_metrics(&heights, &gaps, body.height, *state.workspace_scroll);
    *state.workspace_scroll = metrics
        .max_offset_from_bottom
        .saturating_sub(metrics.offset_from_bottom);
    hits.workspace_max_scroll = metrics.max_offset_from_bottom;
    hits.workspace_scroll_metrics = Some(metrics);
    let start = *state.workspace_scroll;
    if target.is_some_and(|index| (start..start + metrics.viewport_rows).contains(&index)) {
        *state.visible_tree_selection_at = Some(start);
    }
    if let Some(Row {
        workspace: Some(ws),
        item: item @ (Item::Agent { .. } | Item::Worktrees(_)),
        ..
    }) = rows.get(*state.workspace_scroll)
    {
        let depth = match item {
            Item::Agent { node, .. } => node.depth,
            _ => 0,
        };
        let parent = rows[..*state.workspace_scroll]
            .iter()
            .rev()
            .take(if depth == 0 { 0 } else { 64 })
            .find_map(|row| match &row.item {
                Item::Agent {
                    node: other, label, ..
                } if other.depth < depth => Some(label.as_str()),
                _ => None,
            });
        let scope = match parent {
            Some(title) => format!(
                " {} › {title}",
                crate::ui::truncate_end(&ws.label, usize::from(width / 3))
            ),
            None => format!(" {}", ws.label),
        };
        put_text(
            buffer,
            content.x,
            content.y + 1,
            content.width,
            &" ".repeat(content.width.into()),
            Style::default(),
        );
        put_text(
            buffer,
            content.x,
            content.y + 1,
            width,
            &crate::ui::truncate_end(&scope, width.into()),
            Style::default().fg(palette.overlay1),
        );
    }
    let edge = paint::control_edge(body).min(body.x + width);
    let mut y = body.y;
    let mut preview = None;
    for (i, row) in rows.iter().enumerate().skip(*state.workspace_scroll) {
        let height = heights[i].min(body.height);
        if y.saturating_add(height) > body.bottom() {
            break;
        }
        row.paint(
            buffer,
            Rect::new(body.x, y, width, height),
            edge,
            config,
            state,
            hits,
        );
        if row.focused_agent(state) && row.endpoint.status == ClientEndpointStatus::Online {
            preview = Some(row);
        }
        y = y.saturating_add(height).saturating_add(gaps[i]);
    }
    // Only borrow unused space. Selection never changes the scroll or hit map.
    if let Some(row) = preview {
        let spare = Rect::new(body.x, y, width, body.bottom().saturating_sub(y));
        row.paint_preview(buffer, spare, config);
    }
    if scrollbar {
        hits.workspace_scrollbar = Rect::new(body.x + width, body.y, 1, body.height);
        scroll::render_list_scrollbar(buffer, hits.workspace_scrollbar, metrics, palette);
    }
    if let Some(row) = state
        .workspace_drop_indicator_row
        .filter(|y| *y >= content.y.saturating_add(1) && *y < body.bottom())
    {
        put_text(
            buffer,
            body.x,
            row,
            width,
            &"─".repeat(width.into()),
            Style::default().fg(palette.accent),
        );
    }
}
