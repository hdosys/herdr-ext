//! One row order for the expanded desktop sidebar, its scroll track and agent keys.
use super::aggregate_navigation::{aggregate_agent_rows, AggregateAgentTarget};
use super::render::{display_width, put_right_text, put_text, ShellRenderState};
use super::*;
use crate::api::schema::AgentStatus;
use crate::protocol::{endpoint::BranchTask, ClientShellAgent};

mod paint;

struct Agent<'a> {
    pane: Option<&'a ClientShellAgent>,
    task: Option<&'a BranchTask>,
    // Informational descendants route to the closest actual pane, but do not
    // take keyboard indices, own focus, or create synthetic terminal identities.
    target: &'a str,
    depth: usize,
    rails: u64,
    last: bool,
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

fn groups<'a>(
    endpoints: &'a [ClientShellEndpoint],
    active: &ClientEndpointId,
    config: &ClientShellConfig,
) -> Groups<'a> {
    let rows = aggregate_agent_rows(endpoints, active, config.agent_panel_sort);
    let mut groups = Groups::new();
    let mut branches = HashMap::new();
    let mut attached = HashMap::new();
    let mut nested = HashSet::new();
    let active_view = endpoints
        .iter()
        .find(|ep| &ep.endpoint_id == active)
        .and_then(|ep| ep.snapshot.as_deref())
        .is_some_and(|s| s.agent_view_label.is_some());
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
                        if id == root.pane_id
                            || branches.contains_key(&child)
                            || !attached
                                .get(&child)
                                .is_some_and(|a| a.workspace_id == root.workspace_id)
                            || !nested.insert(child)
                        {
                            continue;
                        }
                    } else if snapshot.agent_view_label.is_some() || active_view {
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
    for group in groups.values_mut() {
        let mut has_next_root = false;
        for row in group.iter_mut().rev() {
            if row.depth == 0 {
                row.last = !has_next_root;
                has_next_root = true;
            } else if has_next_root {
                row.rails |= 1;
            }
        }
    }
    groups
}

impl ClientShellState {
    pub(super) fn tree_active(&self) -> bool {
        self.config.sidebar_layout == SidebarLayout::Tree
            && !self.sidebar_collapsed
            && !self.mobile_layout_active()
    }

    pub(super) fn toggle_agent_fold(&mut self, endpoint: ClientEndpointId, workspace: String) {
        let folded = self.folded_agents.entry(endpoint).or_default();
        if !folded.remove(&workspace) {
            folded.insert(workspace);
        }
    }

    pub(super) fn sidebar_agent_targets(&self) -> Vec<AggregateAgentTarget> {
        if !self.tree_active() {
            return aggregate_navigation::online_agent_targets(
                &self.endpoints,
                &self.active_endpoint_id,
                self.config.agent_panel_sort,
            );
        }
        let groups = groups(&self.endpoints, &self.active_endpoint_id, &self.config);
        let mut targets = Vec::new();
        let empty = HashSet::new();
        for (index, ep) in self.endpoints.iter().enumerate() {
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
            for entry in sidebar::workspace_entries(snapshot, collapsed) {
                let id = snapshot.workspaces[entry.index].workspace_id.as_str();
                if self
                    .folded_agents
                    .get(&ep.endpoint_id)
                    .is_some_and(|set| set.contains(id))
                {
                    continue;
                }
                if let Some(agents) = groups.get(&(index, id)) {
                    targets.extend(agents.iter().filter(|row| row.pane.is_some()).map(|row| {
                        AggregateAgentTarget {
                            endpoint_id: ep.endpoint_id.clone(),
                            pane_id: row.target.into(),
                        }
                    }));
                }
            }
        }
        targets
    }
}

enum Item<'a> {
    Machine,
    Workspace {
        entry: WorkspaceEntry,
        status: AgentStatus,
        count: usize,
        folded: bool,
        tokens: Vec<Vec<crate::ui::ResolvedToken>>,
    },
    Agent {
        node: Agent<'a>,
        label: String,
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
    let mut groups = groups(state.endpoints, state.active_endpoint_id, config);
    let mut rows = Vec::new();
    let empty = HashSet::new();
    let default_agents = crate::config::AgentsSidebarConfig::default();
    let default_spaces = SpacesSidebarConfig::default();
    for (index, ep) in state.endpoints.iter().enumerate() {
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
        let panes: HashMap<_, _> = snapshot
            .panes
            .iter()
            .map(|pane| (pane.pane_id.as_str(), pane))
            .collect();
        let collapsed = endpoint_sidebar::collapsed_groups_for_endpoint(state, &ep.endpoint_id)
            .unwrap_or(&empty);
        for entry in sidebar::workspace_entries(snapshot, collapsed) {
            let workspace = &snapshot.workspaces[entry.index];
            let id = workspace.workspace_id.as_str();
            let agents = groups.remove(&(index, id)).unwrap_or_default();
            let folded = state
                .folded_agents
                .get(&ep.endpoint_id)
                .is_some_and(|set| set.contains(id));
            let mut status = sidebar::displayed_workspace_status(snapshot, workspace, collapsed);
            for agent in &agents {
                if status_priority(agent.status()) > status_priority(status) {
                    status = agent.status();
                }
            }
            let indent = u16::from(machines) * 2;
            let tokens = if config.spaces.rows == default_spaces.rows {
                Vec::new()
            } else {
                sidebar::workspace_rows(workspace, status, entry.indented, &config.spaces)
            };
            rows.push(Row {
                endpoint: ep,
                workspace: Some(workspace),
                indent,
                item: Item::Workspace {
                    entry,
                    status,
                    count: agents.len(),
                    folded,
                    tokens,
                },
            });
            if folded {
                continue;
            }
            for node in agents {
                let mut custom = None;
                let label = if let Some(agent) = node.pane {
                    let pane = panes.get(agent.pane_id.as_str()).copied();
                    let tab = tabs.get(agent.tab_id.as_str()).copied();
                    let named_tab = tab.filter(|t| t.custom_label).map(|t| t.label.as_str());
                    let kind = agent
                        .agent
                        .as_deref()
                        .and_then(crate::detect::parse_agent_label);
                    if config.agents.rows_for_agent(kind) != &default_agents.rows {
                        let mut row = agent_sidebar::configured_agent_row(
                            agent,
                            workspace,
                            named_tab,
                            pane,
                            config,
                            machines.then_some(ep.label.as_str()),
                        );
                        row.focused &= &ep.endpoint_id == state.active_endpoint_id;
                        custom = Some(row);
                    }
                    let task = agent
                        .title
                        .as_deref()
                        .or_else(|| node.task.map(|task| task.title.as_str()));
                    let label = task
                        .or(agent.display_agent.as_deref())
                        .or_else(|| pane.and_then(|p| p.label.as_deref()))
                        .or(agent.name.as_deref())
                        .or(agent.terminal_title_stripped.as_deref())
                        .or(named_tab)
                        .or(agent.agent.as_deref())
                        .unwrap_or(node.target);
                    if let Some(tab) = named_tab.filter(|name| task.is_none() && *name != label) {
                        format!("{label} · {tab}")
                    } else {
                        label.to_owned()
                    }
                } else {
                    node.task
                        .map_or_else(String::new, |task| task.title.clone())
                };
                rows.push(Row {
                    endpoint: ep,
                    workspace: Some(workspace),
                    indent: indent + u16::from(entry.indented) * 2,
                    item: Item::Agent {
                        node,
                        label,
                        custom,
                    },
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
    if area.is_empty() {
        return;
    }
    let palette = &config.palette;
    render::render_sidebar_background(buffer, area, palette);
    hits.sidebar_divider = Rect::new(area.right() - 1, area.y, 1, area.height);
    let content = Rect::new(area.x, area.y, area.width.saturating_sub(1), area.height);
    let machines = state.endpoints.len() > 1 || active.is_none();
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
                (Item::Machine, _) => 0,
                (_, Some(Item::Workspace { entry, .. })) if !entry.indented => {
                    config.spaces.row_gap
                }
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
    if navigation || reveal {
        let selected = state.selected_workspace_id;
        let focused_pane = active.and_then(|snapshot| snapshot.focused_pane_id.as_deref());
        let target = rows.iter().position(|row| {
            let Some(ws) = row.workspace else { return false };
            if let Some(target) = selected {
                return matches!(row.item, Item::Workspace {..}) && target.matches(&row.endpoint.endpoint_id, &ws.workspace_id);
            }
            &row.endpoint.endpoint_id == state.active_endpoint_id && ws.focused &&
                matches!(&row.item, Item::Agent { node, .. } if node.pane.is_some() && Some(node.target) == focused_pane)
        }).or_else(|| rows.iter().position(|row| matches!(row.item, Item::Workspace { .. })
            && &row.endpoint.endpoint_id == state.active_endpoint_id && row.workspace.is_some_and(|ws| ws.focused)));
        if let Some(target) = target {
            *state.workspace_scroll = scroll::list_scroll_start_to_reveal(
                &heights,
                &gaps,
                body.height,
                *state.workspace_scroll,
                target,
            );
        }
    }
    let metrics =
        scroll::list_scroll_metrics(&heights, &gaps, body.height, *state.workspace_scroll);
    *state.workspace_scroll = metrics
        .max_offset_from_bottom
        .saturating_sub(metrics.offset_from_bottom);
    hits.workspace_max_scroll = metrics.max_offset_from_bottom;
    hits.workspace_scroll_metrics = Some(metrics);
    let mut y = body.y;
    for (i, row) in rows.iter().enumerate().skip(*state.workspace_scroll) {
        let height = heights[i].min(body.height);
        if y.saturating_add(height) > body.bottom() {
            break;
        }
        row.paint(
            buffer,
            Rect::new(body.x, y, width, height),
            config,
            state,
            hits,
        );
        y = y.saturating_add(height).saturating_add(gaps[i]);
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
