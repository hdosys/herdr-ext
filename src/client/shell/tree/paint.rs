use super::render::{readable_color, task_color};
use super::*;
use ratatui::style::Color;
use unicode_segmentation::UnicodeSegmentation;

// Keep the same single-cell cue on the task and on its collapsed workspace.
fn task_mark(status: AgentStatus, config: &ClientShellConfig) -> &'static str {
    match status {
        AgentStatus::Blocked => "?",
        AgentStatus::Done => "✓",
        _ => status_icon(status, config.status_indicators),
    }
}

// On roomy trees keep controls in the same column with or without a scrollbar.
// Only controls use this edge: task text and row backgrounds keep their width.
pub(super) fn control_edge(content: Rect) -> u16 {
    content.right() - u16::from(content.width >= 22)
}

// The number always means how many entries opening the group will reveal.
// Keep a generous hit area without painting a button or a misleading zero.
fn fold_control(
    buffer: &mut Buffer,
    mut area: Rect,
    edge: u16,
    hidden: Option<usize>,
    status: AgentStatus,
    config: &ClientShellConfig,
    bg: Color,
) -> Rect {
    let hit_end = area.right();
    area.width = area.width.min(edge.saturating_sub(area.x));
    let palette = &config.palette;
    let busy = matches!(
        status,
        AgentStatus::Working | AgentStatus::Blocked | AgentStatus::Done
    );
    let style = Style::default().fg(readable_color(palette.subtext0, palette, bg));
    put_right_text(
        buffer,
        area,
        area.y,
        if hidden.is_some() { "▸" } else { "▾" },
        style,
    );
    let mut width = 1;
    if let Some(hidden) = hidden.filter(|&n| n > 0) {
        let text = hidden.to_string();
        let digits = display_width(&text);
        if digits + 2 + 2 * u16::from(busy) <= area.width {
            width = digits + 2;
            put_text(buffer, area.right() - width, area.y, digits, &text, style);
        }
    }
    if busy && width + 2 <= area.width {
        width += 2;
        put_text(
            buffer,
            area.right() - width,
            area.y,
            1,
            task_mark(status, config),
            Style::default().fg(task_color(status, palette, bg)),
        );
    }
    // Include the inset in the hit target, but never the track or divider.
    let width = (width + (hit_end - area.right()))
        .max(3)
        .min(hit_end - area.x);
    Rect::new(hit_end - width, area.y, width, 1)
}

pub(super) fn chrome(
    buffer: &mut Buffer,
    area: Rect,
    machines: bool,
    active: Option<&ClientShellSnapshot>,
    config: &ClientShellConfig,
    state: &ShellRenderState<'_>,
    hits: &mut ShellHitMap,
) {
    if area.is_empty() {
        return;
    }
    let palette = &config.palette;
    let muted = Style::default().fg(palette.overlay0);
    let action = Style::default().fg(readable_color(palette.text, palette, palette.sidebar_bg));
    let accent = Style::default().fg(readable_color(palette.accent, palette, palette.sidebar_bg));
    let header = if machines { " machines" } else { " spaces" };
    let view = active.and_then(|s| s.agent_view_label.as_deref());
    let sort = view.unwrap_or(match config.agent_panel_sort {
        crate::config::AgentPanelSortConfig::Spaces => "grouped",
        crate::config::AgentPanelSortConfig::Priority => "priority",
    });
    let edge = control_edge(area);
    let available = area.width.saturating_sub(display_width(header) + 1);
    let sort_width = display_width(sort).min(available);
    let inset = (area.right() - edge).min(available - sort_width);
    put_text(
        buffer,
        area.x,
        area.y,
        area.width,
        header,
        muted.add_modifier(Modifier::BOLD),
    );
    let sort_rect = Rect::new(
        area.right() - sort_width - inset,
        area.y,
        sort_width + inset,
        1,
    );
    put_text(
        buffer,
        sort_rect.x,
        sort_rect.y,
        sort_width,
        &crate::ui::truncate_end(sort, sort_width.into()),
        accent,
    );
    if view.is_none() && config.mouse_capture {
        hits.agent_sort_toggle = sort_rect;
    }
    if area.height < 2 {
        return;
    }
    if area.height > 2 {
        put_text(
            buffer,
            area.x,
            area.y + 1,
            area.width,
            &"─".repeat(area.width.into()),
            muted.fg(palette.surface_dim),
        );
    }
    let y = area.bottom() - 1;
    hits.sidebar_toggle = Rect::new(edge - 1, y, area.right() - edge + 1, 1);
    put_text(buffer, hits.sidebar_toggle.x, y, 1, "«", action);
    if !config.mouse_capture {
        return;
    }
    let attention = active.is_some_and(global_menu::global_menu_attention);
    let menu = if attention { "● menu" } else { "menu" };
    let menu_width = display_width(menu).min(area.width.saturating_sub(2));
    let right = edge.saturating_sub(2 + menu_width).max(area.x);
    hits.global_launcher = Rect::new(right, y, menu_width, 1);
    put_text(
        buffer,
        right,
        y,
        menu_width,
        menu,
        if attention { accent } else { action },
    );
    let new = if machines {
        format!(" new · {}", endpoint_sidebar::active_endpoint_label(state))
    } else {
        " new".into()
    };
    let width = display_width(&new).min(right.saturating_sub(area.x + 1));
    hits.new_workspace = Rect::new(area.x, y, width, 1);
    put_text(
        buffer,
        area.x,
        y,
        width,
        &crate::ui::truncate_end(&new, width.into()),
        action,
    );
}

// Widen the branches, not the root margin. Each fork starts under its
// parent's status mark. Compress deep paths before sacrificing the title.
fn guides(node: &Agent<'_>, width: u16) -> (u16, u16, usize) {
    let root = if width >= 22 { 3 } else { 2 };
    let step = match width {
        32.. => 4,
        24.. => 3,
        19.. => 2,
        _ => 1,
    };
    let levels = usize::from(width.saturating_sub(12) / step).clamp(1, 4);
    let visible = node.depth.min(levels);
    (root + visible as u16 * step, step, node.depth - visible)
}

fn role_suffix(role: &str, title: &str, width: u16) -> Option<String> {
    // Keep a recognizable start of the task even for a long custom role.
    // Shorten inside the parentheses, or omit the whole suffix if cramped.
    let room = width.saturating_sub(display_width(title).min(4) + 3);
    (room >= 2).then(|| format!(" ({})", crate::ui::truncate_end(role, room.into())))
}

fn split_title(label: &str, width: u16) -> (&str, &str) {
    let width = usize::from(width);
    if width == 0 || label.width() <= width {
        return (label, "");
    }
    let mut used = 0;
    let mut split = 0;
    let mut word = None;
    for (i, glyph) in label.grapheme_indices(true) {
        if glyph.trim().is_empty() && used > 0 {
            word = Some(i);
        }
        used += glyph.width();
        if used > width {
            break;
        }
        split = i + glyph.len();
    }
    if let Some(i) = word {
        split = i;
    }
    (label[..split].trim_end(), label[split..].trim_start())
}

fn checkout_width(width: u16, indent: u16) -> u16 {
    width.saturating_sub(indent + 7)
}

fn checkout_wraps(title: &str, label: &str, width: u16) -> bool {
    display_width(title)
        .saturating_add(3)
        .saturating_add(display_width(label))
        > width
}

impl Row<'_> {
    pub(super) fn focused_agent(&self, state: &ShellRenderState<'_>) -> bool {
        state.selected_workspace_id.is_none()
            && state.active_endpoint_id == &self.endpoint.endpoint_id
            && matches!(&self.item, Item::Agent { node, .. } if node.pane.is_some_and(|p| p.focused))
    }

    pub(super) fn paint_preview(
        &self,
        buffer: &mut Buffer,
        spare: Rect,
        config: &ClientShellConfig,
    ) {
        let Item::Agent {
            node,
            label,
            role: Some(role),
            custom: None,
            ..
        } = &self.item
        else {
            return;
        };
        let inner = spare.width.saturating_sub(self.indent);
        let (icon, ..) = guides(node, inner);
        if spare.height < 2
            || label.width() + role.width() + 3 <= usize::from(inner.saturating_sub(icon + 2))
        {
            return;
        }

        let palette = &config.palette;
        let bg = palette.sidebar_bg;
        let x = spare.x + 1;
        let width = spare.width.saturating_sub(2);
        let mut rest = label.as_str();
        let mut lines = Vec::new();
        for _ in 0..spare.height.min(4) {
            let (line, next) = split_title(rest, width);
            lines.push(line);
            rest = next;
            if rest.is_empty() {
                break;
            }
        }
        if !rest.is_empty() {
            return;
        }
        let meta = lines.len() < usize::from(spare.height.min(4));
        let bottom = spare.bottom() - u16::from(meta);
        let start = bottom - lines.len() as u16;
        let text = Style::default().fg(readable_color(palette.text, palette, bg));
        for (i, line) in lines.into_iter().enumerate() {
            put_text(buffer, x, start + i as u16, width, line, text);
        }
        if meta {
            let muted = Style::default().fg(readable_color(palette.subtext0, palette, bg));
            put_text(
                buffer,
                x,
                bottom,
                width,
                &crate::ui::truncate_end(role, width.into()),
                muted,
            );
            let status = node.status();
            if status != AgentStatus::Unknown
                && role.width() + 2 + status_text(status).width() <= usize::from(width)
            {
                put_right_text(
                    buffer,
                    Rect::new(x, bottom, width, 1),
                    bottom,
                    status_text(status),
                    Style::default().fg(task_color(status, palette, bg)),
                );
            }
        }
    }

    pub(super) fn height(&self, width: u16) -> u16 {
        match &self.item {
            Item::Machine | Item::NoAgents | Item::Worktrees(_) => 1,
            Item::Checkout { title, label, .. } => {
                1 + u16::from(
                    title.is_some_and(|t| {
                        checkout_wraps(t, label, checkout_width(width, self.indent))
                    }),
                )
            }
            Item::Workspace { tokens, .. } => {
                tokens.as_ref().map_or(1, |rows| rows.len().max(1) as u16)
            }
            Item::Agent {
                custom: Some(row), ..
            } => row.rows.len().max(1) as u16,
            Item::Agent { role: Some(_), .. } => 1,
            Item::Agent {
                detail: Some(_), ..
            } => 2,
            Item::Agent { node, label, .. } => {
                let inner = width.saturating_sub(self.indent);
                let (icon, ..) = guides(node, inner);
                let available = inner.saturating_sub(icon + 2);
                if available == 0 || display_width(label) <= available {
                    1
                } else if available < 12
                    && display_width(split_title(label, available).1) > available
                {
                    // A narrow, deep branch may only have room for one word
                    // per line. Keep short task phrases distinguishable.
                    3
                } else {
                    2
                }
            }
        }
    }

    pub(super) fn paint(
        &self,
        buffer: &mut Buffer,
        rect: Rect,
        edge: u16,
        config: &ClientShellConfig,
        state: &ShellRenderState<'_>,
        hits: &mut ShellHitMap,
    ) {
        let ep = self.endpoint;
        let active = state.active_endpoint_id == &ep.endpoint_id;
        let palette = &config.palette;
        let muted = Style::default().fg(palette.overlay0);
        let mut area = rect;
        area.x += self.indent.min(area.width);
        area.width = area.width.saturating_sub(self.indent);
        if area.is_empty() {
            return;
        }
        let y = area.y;
        let add_agent_hit = |hits: &mut ShellHitMap, pane: &str| {
            if ep.status != ClientEndpointStatus::Online {
                return;
            }
            if state.endpoints.len() == 1 {
                hits.agents.push((rect, pane.into()));
            } else {
                hits.endpoint_agents
                    .push((rect, ep.endpoint_id.clone(), pane.into()));
            }
        };
        match &self.item {
            Item::Machine => {
                let closed = state.collapsed_endpoints.contains(&ep.endpoint_id);
                let badge = endpoint_sidebar::render_endpoint_row(
                    buffer,
                    rect,
                    if closed { "▸" } else { "▾" },
                    ep,
                    closed && active,
                    state.machine_diagnostics,
                    palette,
                );
                hits.machines.push(MachineHit {
                    rect,
                    status_badge: badge,
                    collapse_toggle: Rect::new(rect.x + 1, y, u16::from(rect.width > 1), 1),
                    endpoint_id: ep.endpoint_id.clone(),
                });
                return;
            }
            Item::NoAgents => {
                let end = render::put_segment(
                    buffer,
                    area.x,
                    y,
                    area.right(),
                    " No agents ",
                    Style::default().fg(readable_color(
                        palette.subtext0,
                        palette,
                        palette.sidebar_bg,
                    )),
                );
                for x in end..area.right() {
                    buffer[(x, y)]
                        .set_symbol("─")
                        .set_style(muted.fg(palette.surface1));
                }
            }
            Item::Worktrees(group) => {
                let Some(repo) = self.workspace.and_then(|ws| ws.worktree.as_ref()) else {
                    return;
                };
                let hit = fold_control(
                    buffer,
                    area,
                    edge,
                    group.folded.then_some(group.hidden),
                    group.status,
                    config,
                    palette.sidebar_bg,
                );
                let x = area.x + if area.width >= 20 { 3 } else { 1 };
                let label_width = hit.x.saturating_sub(x + 1);
                let label = if display_width("Worktrees") <= label_width {
                    "Worktrees"
                } else {
                    "WT"
                };
                let style = Style::default().fg(readable_color(
                    palette.subtext0,
                    palette,
                    palette.sidebar_bg,
                ));
                put_text(buffer, x, y, label_width, label, style);
                // Cached rows also exclude cross-machine drag destinations.
                // The input handler checks online status before toggling.
                hits.worktree_folds.push(WorktreeFoldHit {
                    rect,
                    endpoint_id: ep.endpoint_id.clone(),
                    key: repo.key.clone(),
                    folded: group.folded,
                });
            }
            Item::Checkout {
                entry,
                agent,
                title,
                label,
            } => {
                let Some(ws) = self.workspace else { return };
                let selected = state
                    .selected_workspace_id
                    .is_some_and(|target| target.matches(&ep.endpoint_id, &ws.workspace_id));
                let focused = active && ws.focused;
                let bg = if selected {
                    sidebar::workspace_selection_background(palette)
                } else if focused {
                    sidebar::workspace_active_background(
                        palette,
                        state.selected_workspace_id.is_some(),
                    )
                } else {
                    palette.sidebar_bg
                };
                buffer.set_style(rect, Style::default().bg(bg));
                let status = agent.agent_status;
                let style = Style::default().fg(task_color(status, palette, bg));
                let x = render::put_segment(
                    buffer,
                    area.x + 1,
                    y,
                    area.right(),
                    if entry.last_child {
                        "  └─"
                    } else {
                        "  ├─"
                    },
                    muted,
                );
                put_text(
                    buffer,
                    x,
                    y,
                    area.right().saturating_sub(x).min(1),
                    task_mark(status, config),
                    style,
                );
                let width = checkout_width(rect.width, self.indent);
                let start = x + 2;
                let text = title.unwrap_or(label);
                let secondary = Style::default().fg(readable_color(palette.subtext0, palette, bg));
                let quiet_branch =
                    title.is_none() && status == AgentStatus::Idle && !selected && !focused;
                put_text(
                    buffer,
                    start,
                    y,
                    width,
                    &crate::ui::truncate_end(text, width.into()),
                    if quiet_branch { secondary } else { style },
                );
                if title.is_some() {
                    if !checkout_wraps(text, label, width) {
                        let used = display_width(text);
                        put_text(
                            buffer,
                            start + used,
                            y,
                            width - used,
                            &format!(" · {label}"),
                            secondary,
                        );
                    } else if rect.height > 1 {
                        put_text(
                            buffer,
                            start,
                            y + 1,
                            width,
                            &crate::ui::truncate_end(label, width.into()),
                            secondary,
                        );
                    }
                }
                // This is one display row with a real agent target and a
                // workspace identity for navigation and the context menu.
                hits.workspaces.push(WorkspaceHit {
                    rect,
                    endpoint_id: ep.endpoint_id.clone(),
                    workspace_id: ws.workspace_id.clone(),
                    indented: true,
                    group_toggle: None,
                });
                add_agent_hit(hits, &agent.pane_id);
            }
            Item::Workspace {
                entry,
                status,
                count,
                folded,
                focused_task,
                marked_parent,
                tokens,
            } => {
                let Some(ws) = self.workspace else { return };
                let selected = state
                    .selected_workspace_id
                    .is_some_and(|target| target.matches(&ep.endpoint_id, &ws.workspace_id));
                let focused = active && ws.focused;
                let dragged =
                    active && state.dragged_workspace_id == Some(ws.workspace_id.as_str());
                let bg = if selected {
                    sidebar::workspace_selection_background(palette)
                } else if dragged {
                    palette.surface1
                } else if focused && !*focused_task && !*marked_parent {
                    sidebar::workspace_active_background(
                        palette,
                        state.selected_workspace_id.is_some(),
                    )
                } else {
                    palette.sidebar_bg
                };
                buffer.set_style(rect, Style::default().bg(bg));
                // Only the actual task or checkout gets the full band.
                let task_cue = focused && *focused_task && state.selected_workspace_id.is_none();
                if (task_cue || *marked_parent) && !selected && !dragged {
                    let cue = if state.selected_workspace_id.is_some() {
                        sidebar::workspace_selection_background(palette)
                    } else {
                        palette.active_row_bg
                    };
                    buffer.set_style(Rect::new(area.x, y, 1, 1), Style::default().bg(cue));
                }
                let mut end = area.right();
                let group_toggle = entry.group.filter(|g| !g.summary_row).and_then(|group| {
                    let repo = ws.worktree.as_ref()?;
                    // A lone checkout can share the heading's disclosure. Keep
                    // its arrow anchor for drag geometry and the whole hit for clicks.
                    let hit = fold_control(
                        buffer,
                        area,
                        edge,
                        group.folded.then_some(group.hidden),
                        if *count == 0 {
                            *status
                        } else {
                            AgentStatus::Unknown
                        },
                        config,
                        bg,
                    );
                    end = hit.x.saturating_sub(1);
                    hits.worktree_folds.push(WorktreeFoldHit {
                        rect: hit,
                        endpoint_id: ep.endpoint_id.clone(),
                        key: repo.key.clone(),
                        folded: group.folded,
                    });
                    Some((Rect::new(edge - 1, y, 1, 1), repo.key.clone()))
                });
                let mut x = area.x + 1;
                if entry.indented {
                    x = render::put_segment(
                        buffer,
                        x,
                        y,
                        end,
                        if entry.last_child {
                            "  └─"
                        } else {
                            "  ├─"
                        },
                        muted,
                    );
                    // Align bare branches with their single-agent siblings.
                    if *count == 0 && end.saturating_sub(x) > 2 {
                        x += 2;
                    }
                }
                let mut right = end;
                let busy = matches!(
                    status,
                    AgentStatus::Blocked | AgentStatus::Done | AgentStatus::Working
                );
                if *count > 0 && end.saturating_sub(x) >= 5 {
                    let controls = Rect::new(x + 2, y, end - x - 2, 1);
                    let hit = fold_control(
                        buffer,
                        controls,
                        edge,
                        folded.then_some(*count),
                        *status,
                        config,
                        bg,
                    );
                    if ep.status == ClientEndpointStatus::Online {
                        hits.agent_folds.push((
                            hit,
                            ep.endpoint_id.clone(),
                            ws.workspace_id.clone(),
                        ));
                    }
                    right = hit.x.saturating_sub(1);
                } else if busy && group_toggle.is_none() && end.saturating_sub(x) >= 3 {
                    put_text(
                        buffer,
                        edge - 1,
                        y,
                        1,
                        task_mark(*status, config),
                        muted.fg(task_color(*status, palette, bg)),
                    );
                    right = edge.saturating_sub(2);
                }
                let width = right.saturating_sub(x);
                let quiet = (!entry.project_has_agents || (entry.indented && *count == 0))
                    && !busy
                    && !focused
                    && !selected
                    && !*marked_parent;
                let ink = if quiet {
                    palette.subtext0
                } else if *status == AgentStatus::Blocked && *count == 0 {
                    palette.red
                } else {
                    palette.text
                };
                let mut name = Style::default().fg(readable_color(ink, palette, bg));
                if !entry.indented {
                    name = name.add_modifier(Modifier::BOLD);
                }
                if tokens.is_none() {
                    let label = if entry.indented && !ws.custom_label {
                        ws.branch
                            .as_deref()
                            .map(|b| b.strip_prefix("worktree/").unwrap_or(b))
                            .unwrap_or(&ws.label)
                    } else {
                        &ws.label
                    };
                    put_text(
                        buffer,
                        x,
                        y,
                        width,
                        &crate::ui::truncate_end(label, width.into()),
                        name,
                    );
                    let git = ws
                        .git_ahead_behind
                        .map(|(ahead, behind)| {
                            let mut text = String::new();
                            if ahead > 0 {
                                text.push_str(&format!("↑{ahead}"));
                            }
                            if behind > 0 {
                                text.push_str(&format!("↓{behind}"));
                            }
                            text
                        })
                        .unwrap_or_default();
                    let remaining = width.saturating_sub(display_width(label));
                    let git_width = if git.is_empty() {
                        0
                    } else {
                        display_width(&git) + 1
                    };
                    if let Some(branch) = ws
                        .branch
                        .as_deref()
                        .filter(|b| !entry.indented && *b != label)
                    {
                        let used = display_width(label);
                        if remaining >= display_width(branch).saturating_add(3 + git_width) {
                            put_text(
                                buffer,
                                x + used,
                                y,
                                width - used,
                                &format!(" · {branch}"),
                                muted,
                            );
                        }
                    }
                    if git_width > 0 && remaining >= git_width && !entry.indented {
                        put_right_text(buffer, Rect::new(x, y, width, 1), y, &git, muted);
                    }
                } else if let Some(tokens) = tokens {
                    let color = task_color(*status, palette, bg);
                    for (i, line) in tokens.iter().take(rect.height.into()).enumerate() {
                        let spans = crate::ui::resolved_token_spans(
                            line,
                            (
                                status_icon(*status, config.status_indicators),
                                muted.fg(color),
                            ),
                            muted.fg(color),
                            name,
                            muted,
                            muted,
                            palette,
                            width.into(),
                        );
                        if width > 0 {
                            buffer.set_line(
                                x,
                                y + i as u16,
                                &ratatui::text::Line::from(spans),
                                width,
                            );
                        }
                    }
                }
                // Preserve visible geometry, including dim cached rows, so an
                // offline workspace still excludes foreign drag destinations.
                hits.workspaces.push(WorkspaceHit {
                    rect,
                    endpoint_id: ep.endpoint_id.clone(),
                    workspace_id: ws.workspace_id.clone(),
                    indented: entry.indented,
                    group_toggle,
                });
            }
            Item::Agent {
                node,
                label,
                role,
                detail,
                custom,
            } => {
                let focused = self.focused_agent(state);
                if focused {
                    buffer.set_style(rect, Style::default().bg(palette.active_row_bg));
                }
                let (icon, step, skip) = guides(node, area.width);
                let icon_x = area.x + icon;
                // Draw branches only for real descendants, never between peers.
                if node.depth > 0 {
                    for line in 0..area.height {
                        let mut guide = |x, text| {
                            put_text(
                                buffer,
                                x,
                                y + line,
                                step.min(area.right().saturating_sub(x)),
                                text,
                                muted,
                            );
                        };
                        if skip > 0 {
                            guide(area.x + 1, "…");
                        }
                        for level in skip + 1..node.depth {
                            if node.rails & (1u64 << level) != 0 {
                                guide(icon_x - (node.depth - level + 1) as u16 * step, "│");
                            }
                        }
                        if line == 0 {
                            guide(
                                icon_x - step,
                                if node.last {
                                    "└── "
                                } else {
                                    "├── "
                                },
                            );
                        } else {
                            if !node.last {
                                guide(icon_x - step, "│");
                            }
                            if node.has_children {
                                guide(icon_x, "│");
                            }
                        }
                    }
                }
                if let Some(custom) = custom {
                    // A user-defined root row already supplies its own identity
                    // and spacing. Give it the same text budget as Classic.
                    let start = if node.depth == 0 && !node.has_children {
                        if self.workspace.is_some_and(|ws| {
                            ws.worktree.as_ref().is_some_and(|w| w.is_linked_worktree)
                        }) {
                            area.x
                        } else {
                            rect.x
                        }
                    } else {
                        icon_x
                    };
                    if start < area.right() {
                        agent_sidebar::render_agent_row(
                            buffer,
                            Rect::new(start, y, area.right() - start, area.height),
                            custom,
                            config,
                        );
                    }
                } else {
                    let status = node.status();
                    let bg = if focused {
                        palette.active_row_bg
                    } else {
                        palette.sidebar_bg
                    };
                    let mut style = Style::default().fg(task_color(status, palette, bg));
                    put_text(
                        buffer,
                        icon_x,
                        y,
                        area.right().saturating_sub(icon_x).min(1),
                        task_mark(status, config),
                        style,
                    );
                    let start = icon_x + 2;
                    let width = area.right().saturating_sub(start);
                    if node.pane.is_none() {
                        style = style.add_modifier(Modifier::ITALIC);
                    }
                    let suffix = role.and_then(|role| role_suffix(role, label, width));
                    let title_width = width - suffix.as_deref().map_or(0, display_width);
                    let mut rest = label.as_str();
                    let title_height = if detail.is_some() { 1 } else { area.height };
                    for line in 0..title_height {
                        if line + 1 == title_height {
                            let title = crate::ui::truncate_end(rest, title_width.into());
                            put_text(buffer, start, y + line, title_width, &title, style);
                            if let Some(suffix) = &suffix {
                                let ink = readable_color(palette.subtext0, palette, bg);
                                let end = start + display_width(&title);
                                put_text(
                                    buffer,
                                    end,
                                    y,
                                    area.right().saturating_sub(end),
                                    suffix,
                                    Style::default().fg(ink),
                                );
                            }
                        } else {
                            let (text, next) = split_title(rest, width);
                            put_text(buffer, start, y + line, width, text, style);
                            rest = next;
                        }
                    }
                    if let Some(detail) = detail.filter(|_| area.height > 1) {
                        let secondary = readable_color(palette.subtext0, palette, bg);
                        put_text(
                            buffer,
                            start,
                            y + 1,
                            width,
                            &crate::ui::truncate_end(detail, width.into()),
                            Style::default().fg(secondary),
                        );
                    }
                }
                add_agent_hit(hits, node.target);
            }
        }
        if ep.status != ClientEndpointStatus::Online {
            buffer.set_style(rect, muted.add_modifier(Modifier::DIM));
        }
    }
}
