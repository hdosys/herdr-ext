# PRODUCT.md

## Purpose

This file is the short durable user-perspective truth for Herdr Extended: the distribution's
product promise, visible fork-specific behavior, terminology, supported choices,
and acceptance outcomes. Upstream Herdr owns general product behavior; code and
tests remain the detailed implementation truth.

## Product Shape and Identity

- Herdr Extended is an unofficial, upstream-first cross-platform distribution
  for developers who need extended Herdr capabilities today. It makes practical
  bug fixes and extensions available through a small, reviewable patch set designed
  for upstream adoption. Its strongest focus areas are multi-Agent workflows,
  terminal experience, OpenCode reliability, and Windows support; it complements
  upstream Herdr rather than presenting a competing product.
- Fork identity appears in repository, release, update-feed, Windows setup, and
  Installed Apps presentation. The Windows package entry is **Herdr Extended**; the
  executable, command, configuration, state, sessions, sockets, and protocol remain
  `herdr`. Herdr v0.9.0's frozen binary protocol and negotiated endpoint compatibility
  are preserved. Optional fork capabilities use named extensions rather than a
  second wire protocol or an exact-version requirement for compatible attachment.
- A published `herdr --version` reports `herdr-ext <CalVer> (Herdr
  <upstream-version>)`. A separately built local binary instead reports
  `herdr-ext <YYYY.MM.DD.HHMMZ> (local, Herdr <upstream-version>, build
  <build-id>)` when build provenance is available. The UTC label is generated once
  for the coherent local build and leads local runtime status and Windows setup
  presentation; Welcome and Finish headings omit the build ID, which remains
  secondary exact provenance in technical metadata. Integrations can
  require the stable `herdr-ext ` prefix without changing the executable, command,
  state, or protocol identity.
- Developers can use matching portable GitHub Actions builds of the published
  development source on Windows x86_64 and Linux x86_64/arm64. Development
  builds do not run or wait for macOS. The static Linux executable also works
  without a system dynamic loader. These expiring builds use the local UTC
  version format and exact build ID. They require no setup or release and
  never enter the update feed.
- Every published Herdr Extended snapshot is a cross-platform release for Windows x86_64, Linux
  amd64/arm64, and macOS amd64/arm64. Windows additionally ships the managed
  per-user setup and portable archive; Linux and macOS ship raw executables from
  the same retained candidate. Supported clients and remote endpoints therefore
  negotiate endpoint compatibility in mixed-platform development environments.
  Exact remote provisioning uses matching assets instead of requiring
  manual binary copying or independently released builds. Windows can run both the
  interactive client and an SSH-reachable Herdr server.
  General CLI, TUI, configuration, integration, and issue behavior remains documented
  and owned upstream unless a maintained fork delta explicitly changes it.
- The maintained user-visible delta covers the Windows terminal experience, SSH
  target provisioning, and managed distribution; OpenCode reliability and multi-Agent
  layouts; managed Agent launch and recovery; completion controls and metadata
  capacity; worktree lifecycle; and focused cross-platform correctness and download
  hardening. Upstream Herdr owns general behavior unless a maintained delta changes
  it.

## Installation, Update, and Uninstall

- The normal managed installation is per-user under
  `%LOCALAPPDATA%\Programs\Herdr`, places its stable `bin` directory first on user
  `PATH` when no effective equivalent is already present, never claims or rewrites
  an equivalent user-owned entry, and otherwise shadows without changing any
  existing upstream/native `herdr`. It registers **Herdr Extended** in Windows Installed
  Apps without requiring administrator
  privileges. The installer interface is English-only. Its branded,
  keyboard-operable Windows setup uses the human-facing display name **Herdr Extended**
  consistently while the repository slug is `herdr-ext`. The
  Welcome description derives and displays the current reviewed Herdr base version
  from the canonical package input. Setup identifies the
  fork as an unofficial distribution built from the latest reviewed stable Herdr
  release plus the maintained improvements. The destination remains fixed without
  displaying a path or offering a directory choice on Welcome. Setup presents the
  Apache-2.0 license before modifying
  files and ends with the exact first command plus separate user-invoked links to the
  fork guide and official upstream project. It never opens Herdr or a browser
  automatically. The installed payload and portable ZIP include the same license as
  `LICENSE.txt`. Their Windows executables require no separately installed Microsoft
  Visual C++ Redistributable. A portable ZIP remains a supported manual alternative.
- The managed installer copies upstream's canonical Herdr skill to
  `%USERPROFILE%\.agents\skills\herdr\SKILL.md`. When Claude Code is detected,
  it also copies the skill below `CLAUDE_CONFIG_DIR` or
  `%USERPROFILE%\.claude`. Install/update creates a missing copy and replaces only
  a `SKILL.md` whose bytes match a current or historical installer-delivered
  version. A customized or otherwise unknown copy is preserved and setup reports a
  visible warning; every sibling file and directory is always preserved.
- The managed installation has exactly one launcher at `bin\herdr.exe`. It starts
  the selected immutable runtime payload directly; runtime directories never carry
  a second launcher. Setup replaces the launcher immediately when idle or stages a
  replacement whose hash and embedded build ID are validated before publication
  after the final managed payload exits. Every retained release candidate has a
  distinct runtime build ID, including retries or independent builds from unchanged
  source, so byte-different payloads never compete for one immutable runtime path.
- The repository exposes one current locally installable setup at
  `target/x86_64-pc-windows-msvc/release/herdr-ext_local_candidate_setup.exe`.
  Successful replacement removes superseded local input bundles; topic candidate
  outputs are temporary and never become a second user-facing installer.
- Setup updates only an exact current managed installation. Any other existing
  install layout, including the former runtime-local launcher design, is preserved
  and rejected with instructions to uninstall the existing **Herdr** or **Herdr Win**
  entry from Windows Installed Apps before running setup again; setup never
  migrates, backs up, or removes an incompatible layout. Within a registered current
  installation, setup normally recreates missing installer control files and
  replaces changed regular control-file bytes. If current-format drift cannot use
  that narrow repair, setup directly rebuilds the dedicated managed root from its
  validated embedded payload after proving that no managed process or lease is
  active. Reparse points and active installed files remain preserved blockers;
  user configuration and projects remain outside this root. A current managed root
  remains updateable when its Installed Apps registration is absent or uses the
  immediately preceding current value set; setup safely defaults a missing PATH
  value-ownership fact to unowned and rewrites the complete current registration.
  Before setup adds its exact PATH entry it persists one ownership-intent marker;
  Installed Apps registration finalizes that ownership. An interrupted setup
  therefore claims the fixed literal managed path while pre-existing equivalent
  user entries remain unowned. On uninstall it removes every normalized literal
  spelling of that fixed path, including case, slash, quote, or trailing-separator
  variants, so no dead managed-path alias remains. Environment expressions and
  foreign entries remain preserved. The intent also
  records whether setup created the user `PATH` value itself, so uninstall restores
  an originally absent value as absent instead of leaving an empty registry value.
  Exact rooted literal entries may contain `%`; expandable entries such as
  `%LOCALAPPDATA%\...` remain foreign and are never removed as installer-owned.
- Installed/current after setup and absent after uninstall are the terminal product
  outcomes. Fresh/update sibling directories are private disposable staging, not a
  second ownership or recovery authority; stale or malformed staging is removed
  when safe and otherwise preserved with a warning without blocking the requested
  operation. One stable Windows named mutex serializes setup, update, and uninstall
  by acquired ownership, including recovery from an abandoned owner. Uninstall uses
  that lifecycle mutex and the existing launcher lock plus one
  `uninstall.pending` launch gate, then atomically moves `bin` and immutable runtimes
  into disposable same-parent staging before final metadata/self-cleanup. A stopped
  removal therefore leaves either the complete owned directory or no directory in
  the managed root, never a partially deleted tree. The marker remains the final
  filesystem ownership sentinel until residual enumeration succeeds. Final cleanup
  removes it before the retry executables, so an interruption either retains a
  complete retry root or leaves an exact cleanup residual that the next setup can
  finish. Any reported filesystem, PATH, or Installed Apps failure restores exact
  retry commands and installer-owned registration, so direct and silent retries may
  resume from the remaining root without parsing a separate uninstall journal.
  While the marker is present, the stable launcher refuses to start a new managed
  session.
- Direct setup and portable installs update through only the fork-owned immutable
  setup asset and verified digest through the fork-owned update feed. Existing
  managed sessions continue on their current runtime; a newer runtime may remain
  staged until old sessions exit,
  after which future launches switch atomically. The post-exit maintenance path
  then publishes any pending launcher and removes every exact unleased runtime
  except Active and optional Pending. Busy or ambiguous content is preserved and
  reported. A hard process-tree kill leaves pending state recoverable for the next
  safe launch or setup. Update never terminates active Herdr sessions.
- The installed distribution owns its update feed. A Herdr Extended binary has no
  user-selectable stable/preview channel or `update.channel` setting and cannot be
  redirected to official Herdr update sources. CalVer `YYYY.MM.DD.N` orders fork
  releases: a published binary accepts only a newer feed CalVer, while a local
  build may install the latest published release. The feed advances only from an
  immutable normal GitHub release and explicitly rejects drafts, prereleases, and
  a feed without that stable-release classification. The runtime build ID remains
  the exact immutable payload and matching remote-asset identity, upstream Cargo
  SemVer remains plugin/provenance compatibility metadata, and the wire protocol
  remains the client/server compatibility gate.
- A copy installed by WinGet updates only through
  `winget upgrade hdosys.herdr-win`; `herdr update`
  refuses to replace package-managed bytes. A newer GitHub release does not create
  an update badge or release-note action for that copy until the official WinGet
  source exposes the exact target release version; then user-facing update actions
  show the WinGet command. Running direct setup over the exact current managed root
  preserves existing WinGet ownership rather than creating competing update paths.
  Uninstall removes that ownership with the managed program.
- Uninstall first asks every running managed session to stop through Herdr's
  graceful server API under one bounded deadline. If any session remains
  reachable, uninstall preserves the managed installation and reports the
  required action. After sessions stop, it removes the managed program, only
  literal spellings of its own user `PATH` path, **Herdr Extended** Installed Apps
  registration, and installer-known `SKILL.md` copies at its managed universal
  and Claude locations. Its single skill-removal checkbox covers both locations and
  starts selected only when every existing copy is installer-known or absent; any
  unknown copy leaves it clear. Selecting it explicitly authorizes removal of the
  exact `SKILL.md` files even when customized. Silent uninstall removes known copies
  automatically, preserves unknown copies by default, and accepts `/REMOVE_SKILL`
  as explicit authorization. Other PATH entries and skill-directory content are
  preserved, so a previously shadowed upstream/native `herdr` becomes visible to
  new processes again. A `herdr` skill directory is removed only immediately after
  its authorized `SKILL.md` removal proves it empty. The separate interactive
  settings checkbox preserves configuration and session data under
  `%APPDATA%\herdr` by default; silent uninstall accepts `/REMOVE_SETTINGS` as
  the explicit settings-deletion choice. This uses the current user's Windows
  roaming AppData location, including redirection. Profile `.herdr` worktrees and
  remote payloads, other applications and explicit configuration overrides remain
  outside this cleanup. If locked or unsafe content prevents that
  selected cleanup or a selected installer-managed skill removal from finishing,
  uninstall preserves and reports the residual while still removing the managed
  program, Installed Apps registration, and its installer-owned `PATH` entry.
- The executable and setup are currently unsigned. Documentation must keep the
  SmartScreen warning and digest-verification path clear until signing becomes an
  explicit release capability.

## Interaction and Status

- Keyboard-first terminal operation remains complete end to end.
- In the development candidate, a Windows server keeps the cursor in step with
  same-line edits such as deleting a word. It uses the position reported by the
  terminal, not a prediction from the key, and still filters temporary jumps to
  other lines during a redraw. For a remote Windows pane, the server on that
  machine needs the fix; updating only the client is not enough.
- Script-generated status labels accept any number of OSC 8 HTTP(S) links
  around individual text sections within one command-produced tab-row status line.
  A single invocation can provide multiple independently clickable labels and plain
  separators. The whole output line remains bounded to 4096 bytes; the old
  per-command 80-character truncation no longer drops combined labels.
  Plain-text producers remain supported.
  Clicking an underlined text section opens the attached client's browser, never
  the remote server's browser. Status values and links stay out of the main menu;
  the user explicitly selected mouse-only activation for status links.
  Refresh never activates a link. Producers must not put credentials in URLs;
  unsupported schemes and credential-bearing authorities are not clickable.
  Both endpoints need multi-span support for activation; older compatible endpoints
  retain the plain label. The source configuration guide owns the byte contract.
- Background Agent completion alerts follow Herdr's enabled default. Settings >
  completion and `ui.notify_on_agent_completion = false` expose one immediate,
  persistent opt-out for completion popups and done sounds without suppressing
  questions, permission prompts, or errors.
- `[session] auto_start_agent` is an opt-in new-tab convenience that starts one
  supported interactive Agent in the root pane of every genuinely new tab through
  Herdr's existing managed launch path. It is unset by default and applies to the
  initial tab of a new persistent session plus later tabs created through the UI,
  CLI, or API. When live reload enables or changes the setting, Herdr also starts
  the selected Agent in each eligible existing tab root that is waiting at its
  shell. Restore or reattach at startup, an unchanged reload, live handoff,
  split panes, and restored tabs do not trigger it. A genuinely new default workspace
  replacing the last closed workspace uses the same opt-in setting. Exiting or interrupting the Agent
  returns to the tab's underlying shell, and Herdr never writes the setting.
- In the development candidate, `herdr worktree create` and `herdr worktree open`
  accept `--no-auto-start-agent`. Use it for a checkout that needs only a shell.
  It skips automatic startup in every new root the request creates, including a
  missing parent workspace. Reloading configuration does not start an Agent in
  those live shells. Already open workspaces keep their occupants, and manual
  starts and later tabs work normally. `--no-focus` alone only controls focus.
  Both the CLI and server must support the option.
- Managed Agent launch stays in the selected interactive shell and preserves
  exact arguments. Initial start, auto-start, and native session resume share
  the same selected-shell renderer. PowerShell, cmd, Nushell, and Git Bash each
  use their native command syntax on Windows; unknown Windows shells fail
  closed. Linux and macOS use shell-native argument quoting, including explicit
  external-command invocation for Nushell.
- `prefix+o` starts the preferred agent through managed launch immediately
  in the selected existing shell pane and its current directory. Client-owned
  `[agent]` selects `kind` (default `opencode`) and an `args` list, independent of
  server keybinding profiles. The selected agent must be installed on the server.
  Arguments are rendered through the existing shell-native launch owner, not
  interpreted as arbitrary shell command text. OpenCode retains its ephemeral
  loopback HTTP flags with extra arguments; conflicting network options are rejected.
  The start refuses managed
  agents, non-shell processes, and shells with running children. No shell profile,
  alias, new pane, or separate server supervisor is required. `keys.start_agent`
  is configurable through the existing client/remote keybinding machinery;
  client-local bindings apply to the selected remote pane. The notification-target
  default moves to `prefix+shift+o`. Explicit user overrides remain authoritative.
  Selecting a preferred client agent does not enable or change server-side new-tab
  auto-start, which remains separately configured through `session.auto_start_agent`.
- OpenCode roots started through Herdr's managed Agent path expose one ephemeral
  loopback attach endpoint so direct child sessions can open in their own panes.
  Those panes remain bound to the root session selected locally in that pane;
  server-global creation events from another attached client cannot take over that
  selection, while child prompts still report blocked and working state through the
  root authority. A bare `opencode` process has no attach endpoint and is not a
  child-pane root.
- A still-running full-lifecycle Agent that was temporarily superseded by another
  recognized foreground Agent regains hook authority when it returns. A real
  process exit or explicit hook clear still prevents the stale session from
  reclaiming authority.
- One pane or workspace metadata report atomically updates or clears at most 64
  custom tokens, and each pane or workspace retains at most 64. Existing key,
  value, source, sequence, and TTL validation remains fail-closed.
- Every supported client can attach to an x86_64 or ARM64 Windows SSH host. Herdr
  first uses an endpoint-compatible `herdr.exe` from that SSH
  user's `PATH` or the stable per-user remote runtime at
  `%USERPROFILE%\.herdr\remote\herdr.exe`. Version differences alone do not require
  replacing a compatible server. Saved-machine reconnect never installs, stops,
  replaces, or starts a missing server. If neither candidate is compatible, an
  interactive attach offers to transfer the complete digest-verified Windows
  portable payload into that user's profile without running the managed installer
  or changing `PATH`; `--yes` explicitly approves that installation and any required
  server restart for one normal attach, while an ordinary non-interactive attach
  without it never modifies the host. Interactive progress reports connection and
  candidate inspection, preparation, the one payload transfer, staging validation,
  any approved server stop, activation, deployed-client verification, and opening.
  The first Windows probe owns candidate and server inspection for the whole attach;
  an update never repeats those remote queries. Herdr validates remote configuration
  and the complete staged payload before an approved stop. One bounded remote
  operation then stops the server when required, confirms shutdown, requires the
  exclusive runtime lease, removes the old stable payload, promotes staging, and
  verifies the deployed binary, version, and protocol. There is no rollback, legacy
  discovery, migration, compatibility layout, or parallel runtime version.
  The Windows host's OpenSSH default shell must be `cmd.exe` or PowerShell 7
  (`pwsh.exe`) so the interactive binary stream remains byte-exact. Herdr rejects
  Windows PowerShell 5.1 and unrecognized default shells with a corrective action
  instead of opening a buffered or corrupted terminal.
  Persistent server launch targets exactly one active desktop session owned by the
  SSH user and verifies the launched process session. It fails closed when that
  session is absent or ambiguous and leaves no persistent scheduled task. The
  server releases its transient interactive console before serving, and the server
  and pane processes remain independent of the initiating SSH channel.
- `herdr --remote <target> --provision` is the explicit configuration-management
  path. Unattended use requires `--yes` and may add `--json`. It deploys a matching
  runtime, rejects invalid remote configuration before server activation, starts a
  missing server, reloads configuration when the running binary already matches,
  and saves then stops, replaces, and restarts only when binary activation requires
  it. A non-package-managed local Windows x86_64 build can provision itself to
  x86_64 or ARM64 Windows through Windows emulation only when its executable is
  adjacent to the complete portable runtime. Herdr projects that runtime into the
  same validated ZIP layout used by published builds. Windows remote hosts do not
  support live handoff.
- Explicit provisioning uses the existing client configuration as its single
  source, without requiring separately maintained target files. It transfers all
  settings except the source-owned machine-local exclusion list, preserves those
  excluded values on the target, and validates the complete result before writing.
  Client-omitted transferable settings return to defaults; a missing client file
  leaves the target configuration unchanged. This applies to Windows and Unix
  targets. Ordinary attachment and reconnect never synchronize configuration.
  The development implementation creates a missing target configuration without
  asking, leaves semantically unchanged settings untouched, and asks once (default
  No) before replacing differing existing settings during interactive provisioning.
  Declining continues provisioning with existing settings. Noninteractive calls
  preserve differing settings unless `--overwrite-config` explicitly authorizes
  replacement; general `--yes` does not. JSON reports `applied`, `unchanged`,
  `preserved`, or `no_source`. There is no separate sync command or stored sync policy.
  Shell and directory paths, free-form agent arguments (which can contain local paths
  or credentials), local sound paths and onboarding state remain local. The
  development implementation also transfers custom keyboard commands (`keys.command`),
  alongside the status-bar entry list and separator, including command entries.
  Commands transfer unchanged and execute only when invoked on the target;
  referenced programs, scripts and credentials must already be available there.
  The transfer neither rewrites paths nor copies referenced files or credential
  stores. Do not embed credentials in transferable commands.
- The development candidate defaults bare `herdr --remote <target>` to the
  endpoint's keybinding profile, including its custom commands. Explicit
  `--remote-keybindings local` retains client-local bindings without custom
  commands. The client sends only endpoint command IDs for server-side resolution,
  never client-local command text for remote execution. Reattach hints preserve
  the selected profile and session. Ordinary attachment still never copies config,
  provisions a runtime, or restarts a server without the existing approval gates.
- An expected missing Windows probe command on a Unix target is platform-detection
  data, not a user-visible error. Actual SSH authentication/connection diagnostics
  and failed Windows probes remain visible.
- In the development candidate, Windows users can sign in once with a password
  when adding an already provisioned SSH machine. Select Git for Windows OpenSSH
  for both the terminal and Herdr UI and keep `remote.manage_ssh_config` enabled.
  The host key must already be trusted. Status, the sidebar and saved-machine API
  commands reuse the live connection without asking for or storing a password.
  If it ends, run `herdr machine reconnect <label-or-id>` in a terminal. The UI
  retries within 30 seconds. A failed login never saves a new profile.
- User-visible state distinguishes waiting, active, mixed, complete, failed,
  cancelled, stopped, and no-op outcomes whenever they require different user
  understanding or action.
- Status inspection is observational: viewing status never starts, retries, or
  changes work.
- The Windows polling-peer extension preserves forward progress through bounded
  writes and pipe capacity without extending stall timeouts. Upstream owns bridge
  download and matching Tab/Escape behavior; retained fork checks exercise these
  boundaries without replacing their runtime implementation. Nested mouse input is
  also supplied by the reviewed upstream base.
- The reviewed upstream base owns workspace navigation, focus, and geometry:
  worktree collapse preferences belong to their machine, and creating a worktree
  focuses it only in the requesting client. Navigate can preview workspaces across
  connected machines while refusing actions on stale selections. Explicit public
  Agent focus reaches attached clients; activating a background view preserves the
  focused terminal's geometry.
- Session deletion preserves upstream's exact-name and live-target guards. The
  maintained correction additionally selects only recorded directories and reports
  unmatched names instead of apparent success.
- Maintained Local startup diagnostics remain visible when saved remote machines
  are present, without interrupting healthy remote views or changing restored
  selection.

## Workspace and agent tree (development candidate)

The expanded desktop sidebar defaults to `tree`, including for existing configs
without a layout setting. It lists agents under their workspace across tabs and
adds a machine level only for multiple machines. On each machine, projects with
agents come first, with a blank line between projects by default. Projects without
agents form a compact list below. The `No agents` divider appears only when both
groups are present. An idle agent counts, even in a folded linked checkout.

Each group keeps its workspace order. Folding and status changes do not move a
project between groups. Drag projects within their group on the active machine.
Workspace shortcuts follow the displayed order and skip the divider. Priority
and sorted agent views can reorder whole machines and the agents within each
workspace. The compact rail and mobile switcher are unchanged.

Both Tree and Classic start at 26 columns unless a configured or saved width
applies. Drag the divider to resize the expanded sidebar from 18 to 64 columns
by default. Explicit `[ui]` settings `sidebar_min_width` and `sidebar_max_width`
still take precedence. The client always leaves room for the terminal.

Project names align on the left. A named OpenCode tab heads its task, with the
current activity below only when different. When peer tasks in one workspace
share a tab heading, the tree puts each distinct activity first and keeps the
tab name underneath. The plain three-row agent template (`state_icon`, optional
`machine`, `workspace`; then `tab`; then `pane`) uses this presentation without
repeating the workspace. Other custom agent templates keep their formatting.
Only real descendants have connecting lines.

The tree and **Go to** use bold project headings and regular-weight task titles.
In the tree, the selected task or checkout gets the full row highlight. A narrow
strip on the left marks its project when the parent is unambiguous. The strip
follows keyboard previews across machines. Task colors come from the theme:
blue for work in progress, red for attention, green for unseen completions and
neutral text for idle agents.

**Go to** keeps one row per terminal in catalog order. It shows the task and
distinct activity together, followed by the agent name when different. For
repeated tab headings in a workspace, the activity comes first. Press `/` to
search unless the search field already has focus. Words can match different
parts of the same result, including project, task, activity and agent name,
even when the row is clipped. `Enter` focuses the matching terminal.

In the tree, `?` flags attention, `✓` marks an unseen completion, `●` (or `◐`
in symbol mode) means working, `○` means idle and `·` means unknown. No icon
font is required.

Click `▾` to fold a list or `▸` to expand it without switching focus. The number
before `▸` counts only the entries that opening the list will reveal. Open lists
and groups with nothing hidden show no number. A separate status mark summarizes
the whole group. For example, `? 4 ▸` on a task list means four hidden entries
and a request for input. On a worktree list, `? 1 ▸` can mean one visible checkout
needs input and one other checkout is hidden. At the default width and wider,
the arrows stay in the same column when the scrollbar appears. In a narrow
sidebar the scrollbar can take the last column instead of hiding the count.

Right-click a project or linked checkout on the active machine, including a
project under `No agents`. With a supporting server the first action is
`New agent · OpenCode` or the agent selected by the client's `[agent]` settings.
The menu names the target and puts close and delete actions last. Use the arrow
keys or mouse wheel to reach actions in short windows. `Esc` cancels.

Choosing **New agent** opens and focuses a new tab in that project or checkout,
regardless of the usual `new_cwd` policy. It requests one managed launch instead
of also starting the session's automatic agent. The existing terminals are not
reused. If you type or paste into the new shell before it is ready, Herdr cancels
the launch and leaves your input alone. Check the error notice before retrying.
The agent must be installed on the selected machine. Older servers omit this
action. `Ctrl+B`, then `o` still starts an agent in the current free shell.

In workspace navigation (default `Ctrl+B`, then `w`), use `↑`/`↓` to select a
workspace, `Space` to toggle its tasks, `t` on a parent to toggle its worktrees,
and `Enter` to focus. In the desktop tree, `m` opens the selected workspace's
menu without switching focus. Confirm a different machine with `Enter` first.
`Page Up`, `Page Down`, `Home` and `End` scroll the tree
without changing the selection. Configured bindings take precedence. To restore
separate Spaces and Agents panels, set `layout = "classic"` under `[ui.sidebar]`
and reload the client configuration. Removing the setting restores the tree.

For a project with one parent, `Worktrees` (`WT` when space is tight) lists
linked workspaces, not every Git checkout on disk. A lone checkout shares the
project heading's arrow unless the parent has tasks of its own. In a separate
worktree list, quiet checkouts start folded. Ongoing work, requests for input,
unseen completions, focus and previews keep checkouts visible automatically.
Click the summary to show all and keep the list open across status changes.
An explicit collapse keeps the focused or previewed checkout visible. If a
status change reveals another checkout, a visible selection stays in view
without reversing a manual scroll. In the default and plain three-row tree
layouts, a single agent without subtasks shares one entry with its branch.
The task comes first when available, otherwise the branch appears just once.
Click either line to focus the pane; right-click on the active machine for workspace
actions. Additional agents and subtasks retain their own rows.

With a matching server and the loaded OpenCode v32 integration, live tasks nest
under the agent that started them. A direct child may have a pane. Deeper tasks
need no extra terminals: clicking one focuses the nearest ancestor with a verified
pane, and only real panes take agent shortcut positions. The tree does not infer
relationships from names or tab layout. Without ancestry data agents remain
workspace peers. This is a live view, not a history of completed tasks.

In the default and plain three-row layouts, a child task such as `Audit fresh
bootstrap dependencies (explore)` keeps its role in muted text beside its title.
The tree shortens the title first, then the role if needed. Focus the child's
pane to read a clipped title above the footer. The full title must fit in up
to four unused lines. Spare room also shows the role and known status. The
preview never moves or covers tree rows. Wider sidebars show
more space between levels. Nesting does not depend on automatic tiling. The
tree leaves ordinary titles alone and does not guess the primary agent's role.

## Agent context and controlled exit (development candidate)

Herdr supplies per-agent building blocks for external workflows, not a personal
restart orchestrator:

- `herdr agent resume-context <target>` inspects an idle local agent and returns
  its name, pane and terminal identity, process and shell PIDs, selected session,
  effective cwd and supported resume arguments as flat JSON.
- `herdr agent request-exit <target> --expect-pid PID --expect-session SID
  --expect-terminal TERMINAL` checks those expected identities and requests normal
  exit. Its `agent_exit_requested` response acknowledges the request, not completed
  process termination. It neither waits for the shell nor starts another process.
- `herdr pane process-info --pane <target>` exposes terminal identity and
  `shell_available`, using the existing childless-shell observer. Callers must
  preserve pane/terminal/shell identity when waiting before an explicit new start.

Context and exit controls currently support only named local OpenCode root TUIs
with the loaded integration. Other agents, remote targets, attached children,
unknown launch syntax, missing context, active work, dialogs and nonempty prompts
are refused. Resume arguments retain supported launch options and the exact
selected session, but do not replay consumed startup prompts, forks or latest-session
selection. Windows `%` and `!` expansion remains unsupported; spaces, parentheses
and quoted option values retain their spelling.

Success is JSON on stdout with exit code zero. Refusals and failures use JSON on
stderr with exit code one. `agent_not_idle` identifies busy/pending admission;
`agent_control_blocked`, `agent_control_unavailable` and `agent_identity_changed`
identify known refusals. `command_failed` includes transport and uncertain-response
failures, which must not trigger automatic exit/start retries.

The OpenCode idle check and normal exit are not atomic: newly admitted work can
race with shutdown. No forced-kill fallback, delayed restart, dialog answering or
continuation prompt is provided. Selection, sequencing, result aggregation and
shortcut policy belong to the external workflow. The former native
`restart-opencode` command has no retained alias or parallel implementation.

The controls require development build `2026.12.09.1031Z`, source
`e1085132e210e751c1876a72c4a9c14e768d8e63`, or a descendant, and loaded OpenCode
integration version 31 or later. Reloading Herdr configuration does not replace a running
binary or hot-load an OpenCode plugin. Initial activation is user-controlled.
Inspect `herdr integration status` before installation: status/install/removal use
nonempty `OPENCODE_CONFIG_DIR`, then `XDG_CONFIG_HOME/opencode`, then the existing
home `.config/opencode` default. The directory must exist. `HERDR_CONFIG_PATH`
selects Herdr configuration only, not the OpenCode integration directory.

For Herdr Sandbox provisioning, prepare the host before transferring its agent
configuration: activate the intended host runtime, inspect the selected OpenCode
integration directory, and use that runtime's `herdr integration install opencode`
when its managed integration needs updating. For the tree candidate, require
`opencode: current (v32)` before transferring the configuration and starting new
OpenCode processes. If an earlier candidate already installed v32, reinstall from
the intended build: status checks the migration version, not the exact file contents.
Pulling the personal workflow repository alone does not update ignored managed
integration copies. The Sandbox's missing-integration installation preserves
existing states, including outdated copies; it is not an upgrade of transferred
plugins. A fresh guest therefore does not by itself establish the required
integration version. Verify matching host/guest Herdr identity and guest integration
state before testing the personal workflow. This preparation contract is distinct
from evidence of an actual fresh provision, which must be established separately.

## Release Promise

- Published snapshot assets are the exact retained outputs of one successful manual
  candidate build of the selected upstream source plus the maintained queue.
  Promotion never rebuilds or repackages them. The portable ZIP, managed installer,
  and manifest digest identify the same source.
- Each snapshot includes the managed Windows x86_64 setup and portable ZIP plus raw
  Linux and macOS executables for amd64 and arm64, all built from the same retained
  candidate. Every asset is a supported client or remote endpoint on the matching
  wire protocol; only Windows currently has the managed installer and update
  lifecycle.
- Each release has a manually selected Herdr Extended CalVer `YYYY.MM.DD.N` and is based
  on the exact latest upstream stable release selected during the most recent
  explicit refresh. Current assets use `herdr-ext_v<CalVer>_<os>_<arch>.<ext>`
  and `_setup.exe`. The package ID remains `hdosys.herdr-win`; existing WinGet
  installations upgrade through that ID when the new manifest is in the catalog.
  Direct clients that reject the renamed assets use the current installer to
  update the same managed installation in place without uninstalling it. There
  is no waiting period or duplicate release asset. The GitHub release title,
  notes, and installer metadata visibly pair that CalVer with `Herdr
  v<upstream-version>`. Source/control hashes remain exact provenance.
- Release candidate builds and promotion are separate manual operations. A release build
  requires the intended CalVer, uses the reviewed stable commit recorded in `BASE`,
  and retains its candidate artifacts for 14 days without publishing a release.
  Promotion requires that successful build's workflow run ID and publishes only its
  validated artifacts. An explicit manual refresh separately selects the latest
  non-draft, non-prerelease upstream release and replays the complete queue; no
  scheduled workflow queries, rebases, builds, or publishes current upstream.
- Ordinary pushes do not publish binaries. A replay, build, package, immutability,
  digest, or feed-verification failure prevents or visibly fails the corresponding
  release stage rather than silently publishing a different build.
