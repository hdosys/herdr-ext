# AGENT_IMPROVEMENTS.md

Evidence-backed proposals for making future Herdr Extended agent work faster, cheaper,
safer, or more reliable.

This is not product backlog or task history. Product work belongs in `BACKLOG.md`;
user-visible behavior in `PRODUCT.md`; repository-specific technical design in
`ARCHITECTURE.md`; accepted Herdr Extended-specific agent rules in `AGENTS.md` or
procedure in `CONTRIBUTING.md`; cross-project workflow in the global OpenCode
configuration repository.

## Rules

- Add only concrete proposals likely to help future work.
- Keep entries short and evidence-based.
- Merge duplicates instead of appending repeats.
- Do not include secrets, credentials, private data, transient process IDs, logs,
  transcripts, generated evidence, or product feature requests.
- Status values: proposed, accepted, blocked, declined, done.

## Proposals

- **Status: proposed. Account for cold compiler peaks in Candidate preflight.**
  A 16-job cold dependency build exhausted Windows commit in Zig with 6.20 GiB
  initially free. At 6.31 GiB the same release completed once the other
  dependencies were warm. Cold Nextest compilation exhausted LLVM at 3.47 GiB.
  Measure cold and incremental peaks separately and schedule native dependencies
  before the cold Rust fan-out when the combined peak would exceed headroom.
  Keep the existing safety floor, all-core invocation and process protections.

- **Status: proposed. Keep the candidate's source and setup digest together.**
  A mapped checkout held an installer and one input bundle with different build
  IDs. Neither the setup version nor the bundle proved which commit the installer
  came from, so a verified guest build could not safely replace it. Have the
  existing Candidate owner retain the exact development commit and final setup
  digest with its current bundle and check both before replacing an older setup.
  Keep the single output path and preserve mismatches for reconciliation.

- **Status: proposed. Exercise the reported row layout before judging sidebar changes.**
  The default tree looked compact in the Windows console, but a three-row agent
  template repeated the project name and the checkout directory. When the report
  shows a different layout, reproduce just its relevant row tokens and one populated
  project in a private console. Verify both folded and expanded views, without
  copying personal configuration or launching other configured commands. For
  grouping changes, release an agent between drag and drop, then check the
  server's workspace list and focus. A reused row number can otherwise conceal
  an unintended move between sections. For disclosures, keep one checkout visible
  while another folds and change its status during a keyboard preview. Static
  frames missed an inverted remote click and a selection pushed off screen.
  For project launches, compare the actual foreground executable, arguments and
  directory with the selected row. A server-only PATH override did not select a
  test command on Windows. Check the input screen separately: a new OpenCode
  process was visible before its first-run dependency setup finished. Exercise
  failure delivery with default notifications and a machine switch. A quick
  read of an asynchronous writer missed an error that a queue barrier exposed.

- **Status: proposed. Reuse verified native inputs for small Candidate changes.**
  A width-only change missed the two-minute goal: 11m47s from first observation
  to handoff, including about five minutes for discovery, editing and restoring
  build inputs, then 338s for Candidate (292s Cargo, 28s packaging, 8s probe)
  and 27s of additional job wait. The status-color edit also recompiled the VT
  dependency: 19m44s from first measurement to handoff, including about 13m for
  preparation, editing and review, 359s for Candidate (313s Cargo, 25s packaging,
  9s probe) and 27s of additional job wait. Limit discovery to the renderer and
  its existing style helpers before handoff. Reusing the Cargo target alone did
  not prevent recompilation from a fresh guest checkout. Have the
  existing Sandbox provisioner supply a source-compatible Zig and CRT pair at stable
  guest-local paths, then compare two ordinary edits before adopting any additional
  cache. Keep source, toolchain and package checks intact.

- **Status: proposed. Identify surviving build descendants before changing timeouts.**
  Windows Candidate finished package validation, native startup and its own cleanup
  in 128 seconds, but the outer job still reached its 288-second deadline. A focused
  test run finished in 64 seconds with the same symptom; the warm run exited normally
  in four seconds. A later Candidate removed its completion stamp after 132s
  but the job reached 258s. `vctip.exe` was still running after the build driver
  exited. Even with warm inputs, a 145s successful build and a 159s successful
  focused test reached outer deadlines of 325s and 355s respectively. The
  sidebar alignment took 22m13s to hand off, including a 314s build inside a
  525s job. A later 144s build and 129s focused test reached 310s and 260s
  respectively, both with driver exit 0. Record the driver's exit separately
  from the guard's result. Verify job membership
  and parentage at that boundary before attributing the delay or changing the
  toolchain. Keep process containment intact and avoid rebuilding an already
  verified package just to diagnose the wait.

- **Status: done. Validate the complete native toolchain before a cold build.**
  Restart-feature delivery encountered absent source files, an absent pinned Rust
  toolchain, an empty Zig package cache and MSVC 14.52 headers requiring a newer
  Clang than the source-compatible Zig 0.16 supplies. A side-by-side compatible
  MSVC toolset resolved the demonstrated compiler mismatch without suppressions.
  The existing Candidate preflight now diagnoses the compiler/header pairing
  alongside its current source, memory and disk checks. The source Zig requirement
  reader is shared with release resolution. First cold successful
  Candidate took 309 seconds; later warm builds took 159 to 211 seconds. Exact
  request-to-artifact timing was not retained. Owners: the existing Candidate runner
  and source build prerequisite guidance, not a second installer pipeline.

  Verification: the real preflight rejected MSVC 14.52 with the STL1000 Clang-version
  diagnostic and accepted the selected compatible headers. Thirty runner checks and
  the existing Zig-selection check passed; canonical Candidate completed with the
  new prerequisite. No package pin, compatibility fallback or cache deletion was added.

- **Status: done. Prove integration-install destination before native fixtures.**
  `integration install opencode` previously resolved the user's home `.config/opencode`,
  ignoring the test's `HERDR_CONFIG_PATH`, `XDG_CONFIG_HOME` and `OPENCODE_CONFIG_DIR`. An
  isolated restart fixture therefore replaced managed live-profile integration
  copies unexpectedly. Use explicit test-only server/TUI plugin file references
  for runtime probes; reserve installation tests for a proven isolated home.
  The shared destination resolver now honors OpenCode's explicit directory and XDG
  configuration root, and the existing native probe guidance states the distinction.
  Real installation/removal proved override precedence and preserved the live-profile
  file hashes; the focused Rust check passed. The earlier unapproved restoration is
  separate from this verified prevention and is not claimed complete.
  Owners: `CONTRIBUTING.md` and the existing integration test fixtures.

- **Status: done. Validate replay whitespace using the source tree's attributes.**
  The reviewed hyperlink fix includes a native vendor patch whose blank context
  lines intentionally contain a space. Temporary-index validation ran inside the
  control checkout and incorrectly rejected those bytes despite the source tree's
  existing attributes. The shared check now uses `git --attr-source=<tree>`; it does
  not rewrite upstream patch bytes or disable whitespace checks globally. A focused
  test accepts the native payload and still rejects trailing whitespace in code.
  Owner: `scripts/delta_workflow.py`.

- **Status: done. Keep release documentation out of candidate rebuild decisions.**
  Candidate40515129555 had passed every platform, but preparing its changelog would
  have invalidated it solely because the control commit moved. Promotion now retains
  the tested build identity and separately validates the documentation/tag snapshot.
  Only explicit control docs, generated feed state and isolated publication policy
  may differ; all build inputs and workflow structure stay protected. The new guard
  itself is publication-only, so introducing it does not invalidate the existing
  candidate. No rebuild, artifact rewrite or new provenance registry is required.
  Owners: `scripts/release_promotion.py`, `.github/workflows/release.yml`,
  `ARCHITECTURE.md` and `CONTRIBUTING.md`.

- **Status: done. Make stable refreshes one native replay and a final-product gate.**
  The v0.9.5 refresh reduced the queue from 25 to 20 mailboxes and from 12,548,325 to
  5,593,321 bytes by consolidating distribution evolution and retiring upstream
  onboarding. The consolidated source tree was identical before and after grouping.
  Native `git am` now owns continuation; unnumbered subjects avoid whole-queue
  renumbering. Redundant source changelog hunks were removed. Final exact replay took
  5.288 seconds; the full prefix sweep is now an explicit decomposition audit rather
  than a normal update prerequisite. Source adaptation remains real work when
  upstream changes input, IPC or startup contracts. Owners: `scripts/delta_workflow.py`,
  `CONTRIBUTING.md` and `ARCHITECTURE.md`.

- **Status: done. Reject package-source omissions before compiling and accept
  focused test groups.** The refresh completed a 111.920-second compile before setup
  rejected the new upstream skill's missing ownership hash. Candidate and release
  preparation now call the existing packager's read-only `-ValidateSourcesOnly`
  path before platform compilation. Native positive and missing-hash checks passed;
  no duplicate validator was added. A 123-test parser selection also passed but the
  wrapper wrongly rejected anything except one case. The same runner now requires
  one nonempty, fully passing selection and still rejects zero or partial success.
  Its 29 checks and 308 selected source tests passed. The final warm Candidate took
  111.499 seconds with 16 jobs. Owners: `scripts/local_windows_installer.py`, the
  source packager and `CONTRIBUTING.md`.

- **Status: done. Fan out release platforms after immutable source preparation.**
  The portable matrix previously waited for the complete Windows installer job.
  One preparation job now selects control/upstream identities, replay tree, package
  source inputs and compatible Zig; Windows and portable builds depend on that job
  independently. Full-run success and per-platform tree equality still gate promotion.
  `actionlint` and source/data-flow review passed. Hosted runtime savings are not yet
  measured; no release workflow was dispatched for this local refresh.
  Owner: `.github/workflows/release.yml`.

- **Status: done. Preserve unrelated mailbox context during tiny source
  formatting.** A one-field remote-result change triggered whole-file formatter
  churn and then two reverse-replay conflicts during release finalization. Removing
  unrelated formatting and moving the unchanged test outside another mailbox's
  insertion context restored exact replay. Scope formatting to accepted edits and
  review the resulting diff before committing, rather than carrying unrelated churn
  into the queue. The two-minute artifact goal was missed; exact request/edit timings
  were not retained. The final warm build took145.381seconds (Cargo93.292,
  native probe7.468, packaging28.213); avoidable compiler discovery and a531-second
  failed/waiting build invocation preceded it. Reuse the already documented compiler
  context instead of another discovery cycle. Owners: `CONTRIBUTING.md` and the
  existing source/queue workflow. No additional pre-artifact replay gate proposed.

  Resolution: `CONTRIBUTING.md` now requires scoped source formatting and source-level
  review instead of carrying unrelated formatting into maintained mailboxes.

- **Status: done. Report exact residuals when an installer terminal assertion
  fails.** A hosted release stopped after17m31s with only a combined settings/root/ARP
  timeout. A Windows PowerShell5.1 probe demonstrated that inherited AppData differed
  from a fresh process's shell-folder result after the fixture changed USERPROFILE.
  Extend the existing failure diagnostic with the resolved fixture paths and each
  residual boolean, without adding retries or a second state owner. Expected benefit:
  distinguish incorrect fixture targeting from uninstall-worker failure before another
  release dispatch. Owner: `scripts/windows_installer_fault_test.ps1`.

  Resolution: the existing modified-tree uninstall assertion now retains its error
  and reports resolved install, registration, settings and roaming roots plus each
  residual boolean. No retry, fallback or separate status owner was introduced.

- **Status: done. Carry native compiler and cache context across build
  assignments and source handoffs.** After a successful 0.9.2 build, the next session
  inherited Zig 0.15.2
  from PATH and failed in the vendored native build even though the required 0.16
  executable was already provisioned. Selecting that existing executable through
  `ZIG` completed the unchanged source build. Resolve and validate the required
  compiler through the existing build owner before compilation, and include its
  invocation context in an artifact handoff. A Linux cross-check also had an
  exclusive Cargo target while inherited `ZIG_LOCAL_CACHE_DIR` and
  `ZIG_GLOBAL_CACHE_DIR` routed native writes elsewhere; native shared-library
  symlink creation failed with `PermissionDenied` before Rust type checking.
  Include those effective variables in resource assignments before claiming
  isolation. The later bounded diagnosis identified an already-assigned but disabled
  symlink privilege; enabling it only in the build process allowed unchanged native
  compilation. No global permission or cache relocation was needed. After guest
  replacement, the guest-local compiler and Candidate cache were absent, requiring
  another 312.460-second production compile and 157-second test compile. Consider
  retaining the current validated compiler context and one bounded Candidate cache
  through the existing provisioner/cache owner when that owner survives replacement.
  Do not add a version pin, alternate compiler fallback, or blind cache relocation.
  Expected benefit: avoid incomplete resource ownership, failed builds and repeated
  toolchain discovery after successful source integration. Owners:
  `scripts/local_windows_installer.py` and `CONTRIBUTING.md`.

  Resolution: Candidate guidance now carries the selected source-compatible
  compiler and effective cache context explicitly. Cross-Sandbox cache retention
  remains outside this repository; no persistent context or fallback was added.

  Recurrence on 2026-11-04: the host-config transfer correction again started with
  only Zig 0.15.2 and no reusable Candidate cache. Providing verified compatible
  0.16.0 took a roughly 24-second download plus extraction. A task override then
  replaced Candidate's guest-local Cargo target with a worktree-local target. The
  generated serde_core executable contained only zero bytes and could not execute
  (Windows error 1392). A bounded comparison compiled the same build-script source
  with the same compiler to both locations: the worktree output was entirely zero,
  while the guest temporary output had a valid PE header. Both compiler calls
  returned success. NTFS names and absence of reparse points did not distinguish
  the surfaces; file-handle queries reported different volume serials.

  Resolution: removed the task override and reused Candidate's existing guest-local
  default, with Zig outputs/caches on that surface. The unchanged source produced
  the canonical installer in 310.424 seconds and passed its native launch probe;
  focused transfer checks passed after a 136.928-second test invocation. The
  earlier indoc resource-conversion error did not recur, but its exact internal
  cause was not independently established. No cache deletion, toolchain fallback,
  filesystem repair or new build mechanism was introduced. CONTRIBUTING now makes
  the existing output-boundary requirement explicit. The tiny artifact goal was
  missed; exact request-to-artifact time was not retained. Preserve the existing
  validated compiler context and local output owner instead of rediscovering or
  overriding them during each small change.

  **Follow-up status: done. Use the existing source-compatible resolver before
  provisioning a missing compiler.** The status-sync correction missed the two-minute
  request-to-artifact goal: the first native build exhausted a 600-second process
  deadline after selecting newest Zig 0.17 without first using `resolve-zig`.
  `scripts/delta_workflow.py resolve-zig` then selected compatible 0.16 and the
  unchanged source built in 285.128 seconds (Cargo 238.398, native probe 7.953,
  packaging 24.244); focused test compilation followed the artifact in 130.173 seconds.
  Exact request/edit-to-artifact timing was not retained. Reuse that existing
  resolver during compiler discovery instead of choosing a compiler directly from
  the generic release index. Expected benefit: avoid an unnecessary compiler
  download and failed cold-build attempt without adding another gate or fallback.

  Resolution: the current Candidate procedure uses `resolve-zig` before compiler
  provisioning; release preparation resolves that same compatible compiler once
  before platform fan-out. The v0.9.5 build used the resolved 0.16 compiler directly.

- **Status: done. Bound focused test execution independently of compilation.**
  A new uninstall assertion re-inspected a single-instance pipe fixture without a
  server acceptor. A 1200-second mixed command and a 450-second focused attempt
  timed out before the fixture lifecycle was correctly isolated. Nextest's existing
  profile mechanism now gives `just test-one` a 60-second per-test execution limit;
  the compiler retains its separate budget and broad-suite settings are unchanged.
  The corrected real denied-session case passed in 0.116 seconds. The wrapper flushes
  its selected test/profile before waiting. Owners: source `.config/nextest.toml`,
  `justfile`, `scripts/local_windows_installer.py` and `CONTRIBUTING.md`.

- **Status: done. Batch temporary-index patch application through Git.**
  The same 20-mailbox finalization took 115.247 seconds under the current load.
  Its validation helper still spawned Git separately for every mailbox in every
  pass. One native `git apply` invocation now receives each complete ordered pass,
  including reverse application, without removing staged or final-tree checks.
  Real forward/reverse replay and focused ownership tests passed; the subsequent
  finalization took 68.232 seconds. These are observed runs, not a machine-independent
  speed guarantee. Owner: `scripts/delta_workflow.py`.

- **Status: declined. Parallelize independent immutable-payload checks and
  packaging when resources permit.** A menu-only deletion still took151.573 seconds
  to its installer on16CPUs:98.175 compiling,9.418 for the native launch probe,
  and26.787 packaging. Request-to-artifact therefore exceeded151.573 seconds and
  missed the two-minute soft goal; discovery/edit timing was not separately captured.
  Once the payload is validated, consider running the task-owned launch probe and
  packaging concurrently with disjoint temporary outputs, retaining both gates
  before canonical handoff. Expected saving is bounded by the measured9.418-second
  probe, not a claim that this alone meets the goal. Owner:
  `scripts/local_windows_installer.py`; no gate removal or compiler-identity change.

  Decision: the packager itself publishes the canonical installer. Saving the
  measured nine seconds would require another staging/publication barrier and
  cancellation/join path. Keep the simpler probe-before-package ordering.

- **Status: done. Keep the selected Python interpreter consistent through
  packaging.** The absolute registered interpreter completed a114.520-second
  build, but `scripts/package_windows_installer.ps1` independently resolved a
  broken bare `python` from PATH and failed. A process-local PATH selecting the
  same healthy runtime completed the existing validated bundle in42.855 seconds,
  without recompilation or global changes. Propagate the orchestrator's selected
  interpreter through the existing package helper instead of resolving it again;
  do not add interpreter fallbacks. Expected benefit: avoid split-runtime failures
  after a successful compile. Owners: `scripts/local_windows_installer.py` and
  `scripts/package_windows_installer.ps1`.

  Resolution: the builder forwards `sys.executable` through the source packager's
  explicit `PythonExe` input. The real candidate package path passed without a
  global PATH change or interpreter fallback.

- **Status: done. Resolve Windows invocation semantics before classifying an
  output-format fix as owner-known.** Explicit `-OutputFormat Text` did not stop
  Windows PowerShell5.1 encoded-command stderr serialization. Installed-runtime
  evidence established the override; a later native fixture also incorrectly
  applied ordinary argv quoting to `cmd /c`. Use one bounded installed-runtime
  diagnostic when that behavior is uncertain, then make existing native tests
  consume the production command at its real shell boundary instead of duplicating
  arguments. The two-minute request-to-artifact goal was missed; exact discovery,
  edit and end-to-end times were not captured. Builds took 113.030, 108.557 and
  103.190 seconds; successive test compiles took 40.86, 34.66 and 33.12 seconds.
  Expected benefit: avoid speculative candidates and fixture-driven rebuilds.
  Owner: Windows remote native checks and focused-diagnosis guidance in
  `CONTRIBUTING.md`.

  Resolution: the current Windows bootstrap owner uses a literal text decoder;
  its existing native test consumes the production command through `cmd.exe`
  with `raw_arg`. No additional shell-semantics reference suite is needed.

- **Status: done. Keep OpenCode repair acceptance out of packaging and
  exploratory test loops.** The V1 repair required repeated 155-238 second
  candidate builds, a 522-second Rust test compilation for 0.23 seconds of
  execution, and an isolated startup harness that blocked on redirected output
  after its launcher exited. The later headless test could not retain a live
  terminal and never reached OpenCode. The user explicitly stopped further
  installer work. Reuse a bounded existing native acceptance path, bound output
  draining as well as process exit, and keep infrastructure diagnosis out of a
  focused integration fix. Preserve an explicit unverified boundary rather than
  spending another iteration building a new test setup. Owner: OpenCode V1
  acceptance tooling and `CONTRIBUTING.md`.

  Resolution: the Candidate procedure separates artifact handoff from exact
  source-owned behavior checks and excludes exploratory startup harnesses.
  This procedural completion is not a claim of provider-authenticated acceptance.

- **Status: done. Name one canonical installer resource-lock key.** The
  source-loss investigation found both `resource:herdr-win-local-windows-installer`
  and `resource:herdr-win-windows-candidate-build` used for the same build owner.
  Different keys do not serialize shared outputs. Standardize the exact key in
  the existing candidate command owner if concurrent building is selected again.
  No overlapping mutation or link to source loss was established.

  Resolution: `CONTRIBUTING.md` names
  `resource:herdr-win-local-windows-installer` only for concurrent mutation of
  shared Candidate resources. Direct builds and the integration lock stay separate.

- **Status: done. Keep OpenCode native status checks at the actual plugin
  host boundary.** The attached-child regression simulated a server plugin that
  `opencode attach` never loads. A parent-forwarding correction then treated
  queued `agent_started` as readiness, requiring a replacement installer.
  Evidence: builds took 206.360 and 118.449 seconds; three broader startup probes
  spent about 45 seconds each before the reporting boundary, while the focused
  production TUI-to-native-IPC smoke passed in 0.905 seconds. Reuse that narrow
  post-artifact acceptance shape and verify the installed-version plugin host and
  start acknowledgement semantics during source discovery. Keep cold-shell launch
  checks separate from status-reporting acceptance. Expected benefit: fewer false
  positive mocks and less debugging time at unrelated startup boundaries. Owner:
  OpenCode integration asset checks and `CONTRIBUTING.md`.

  Resolution: the existing procedure names both server and TUI asset checks and
  distinguishes their evidence from native reporting and cold-shell readiness.
  No additional runtime, timer or test harness was introduced.

- **Status: done. Scope Git trust inside the delta-worktree helper.** Every helper
  Git command now trusts only the resolved control checkout and selected worktree
  through command-scoped `safe.directory` values. Evidence: materialization had
  failed on a Sandbox-owned linked checkout until the same bounded values were
  supplied manually; the focused command-construction test now owns that contract.
  Owner: `scripts/delta_workflow.py`, its focused tests, and `CONTRIBUTING.md`.

- **Status: done. Compile each mailbox prefix during stable-base refreshes.** The
  refresh-only `compile-prefixes` command replays and compiles every ordered prefix
  with all detected logical processors, disabled incremental state, and one shared
  temporary Cargo target.
  Evidence: the v0.8.2 review found cross-mailbox owner leaks that a complete-queue
  compile hid. Moving the leaked deferred auto-start call from 0003 to its 0009
  owner made the queue compile prefix by prefix; after appending the metadata owner,
  all ten prefixes passed in 416.595 seconds. Disabling incremental output also
  removed a measured 5.4 GiB disposable-cache failure. Owner:
  `scripts/delta_workflow.py`, its focused tests, and the refresh procedure in
  `CONTRIBUTING.md`.

- **Status: done. Use one validated local installer input bundle and artifact
  entrypoint.** `scripts/local_windows_installer.py` now records exact bundle
  hashes and executable identity below ignored `target/`, then delegates repeated
  builds to the materialized source packager without Cargo or 7-Zip. Evidence: a
  cached bundle was revalidated in 1.098 seconds and produced the next atomically
  replaced setup in 23.840 seconds. Owner: the script, its focused tests, and the
  Candidate procedure in `CONTRIBUTING.md`.

- **Status: done. Use one all-core source-candidate installer command.**
  `scripts/local_windows_installer.py candidate` now derives local identity before
  compilation, overrides inherited single-job limits with every logical processor
  available to the current process, builds only the three packaged binaries, and
  always finishes at the validated installer. Evidence: the same incremental Herdr
  rebuild fell from more than 20 minutes to 99.284 seconds, followed by a 22.122
  second installer build and 125.719 seconds total. Owner: the script, its focused
  tests, and the candidate procedure in `CONTRIBUTING.md`.

- **Status: done. Bound incremental reuse for local Candidate release builds.**
  Candidate enables optimized incremental reuse in its existing target, keeps 16
  release codegen units and all available build jobs, and leaves public releases
  unchanged. Evidence: an identity-changing warm build completed in 68.325 seconds
  after a 186.010-second seed; the earlier non-incremental measurement took 207.310
  seconds. Different cache warmness prevents treating that comparison as a universal
  speedup. The warm incremental cache occupied 953,296,663 bytes. A prior run failed
  on a full target volume, so Candidate now requires 2 GiB free and refuses a cache
  already above its 2 GiB iteration budget before compiling. Cleanup is explicit
  and requires quiescent ownership; no automatic pruning or fallback was added.
  The actual canonical Candidate subsequently completed in 131.332 seconds,
  including 72.841 seconds compiling, 8.561 seconds for its native launch probe,
  and 35.198 seconds packaging. Empty compiler lock files are accepted by the cache
  budget owner rather than mistaken for invalid installer payloads.
  Owner: `scripts/local_windows_installer.py`, its focused test, and
  `CONTRIBUTING.md`.

- **Status: declined. Reuse validated binaries for package-excluded candidate
  changes.** The current candidate identity intentionally changes for every tracked
  diff and untracked source input, and that identity owns the managed runtime path.
  A package-exclusion classifier would introduce a second source truth and permit a
  runtime to claim provenance from a snapshot it did not compile. The 140.782-second
  rebuild did not justify weakening that fail-closed contract; normal-test retiering
  removes the demonstrated serial test compile without changing identity ownership.

- **Status: done. Make one development stack the only local user installer
  owner.** Product sessions default to the shared `candidate/development`
  worktree. Topic worktrees exist only for concrete internal isolation, default to
  build-ID-isolated outputs, and must be integrated and removed by their creator.
  Only the exact development branch writes the fixed setup, so every reported
  installer is the cumulative current state. User acceptance promotes that complete
  tree rather than individual topics. Owner:
  `scripts/local_windows_installer.py`, its focused tests, `AGENTS.md`, and the
  development procedure in `CONTRIBUTING.md`.

- **Status: done. Share the release-profile Cargo cache for release-boundary
  checks.** `local_windows_installer.py candidate --release-test-filter` runs one
  exact release-profile test with the packaged binaries' target, build identity,
  and detected logical-processor job count. Evidence: the implemented path passed
  its focused release test in 186.361 seconds, then reused that target for the
  packaged-binary build in 0.826 seconds. Owner: the script, its focused tests, and
  the Candidate procedure in `CONTRIBUTING.md`.

- **Status: done. Retier optimization-insensitive unit tests out of the local
  installer release-build path.** `--test-filter` now uses the existing normal
  `just test-one` gate, while explicit `--release-test-filter` retains the optimized
  boundary path. Evidence: the real cumulative candidate ran one exact normal test
  in 65.849 seconds, reused its validated release binaries in 0.982 seconds, and
  produced the setup in 27.243 seconds with 16 jobs. Owner:
  `scripts/local_windows_installer.py`, its focused tests, and the Candidate
  procedure in `CONTRIBUTING.md`.

- **Status: done. Make `just test-one` select Windows-valid Rust targets.**
  The Windows recipe now runs through native PowerShell and constrains nextest to
  the `herdr` binary while the existing non-Windows path remains unchanged.
  Evidence: the focused AutoStart filter passed all three tests and the remote
  server detach filter passed its native Windows test through the shared recipe.
  Owner: `justfile`.

- **Status: done. Retier public preview-manifest convergence to its observed cache
  window.** The real fixed updater URL now receives 60 bounded attempts, reports the
  successful convergence attempt, and identifies a terminal miss as delayed
  post-publication visibility rather than a failed publication. `CONTRIBUTING.md`
  routes that exact failure through `gh run rerun <promotion-run-id> --failed` and
  forbids another promotion or CalVer. Evidence: all former 18 ten-second attempts
  expired for immutable release `2026.08.31.4`; the same URL exposed the correct
  build later, and the isolated updater returned `already up to date
  (2026.08.31.4)`. Owner: `.github/workflows/release.yml` and `CONTRIBUTING.md`.

- **Status: done. Document one clean sparse checkout for WinGet PR updates.** The
  contribution procedure now starts sparse mode in the initial single-branch clone,
  selects only the package cone, and requires a clean status before edits. Evidence:
  the exact path produced the clean PR head in 84.050 seconds and selected the cone
  in 3.143 seconds, replacing a full checkout that exceeded 600 seconds. Owner:
  `CONTRIBUTING.md`.

- **Status: done. Prepare WinGet contribution prerequisites before validation
  and push.** The administrator-only Sandbox rejected the existing
  `elevationProhibited` package even through a Limited task; the manifest must not
  be weakened. Check the token first and distinguish direct `/S /WINGET` upgrade
  evidence from Microsoft's non-elevated validation. A fresh shallow sparse fork
  push also exceeded 120 seconds until the contribution branch was initialized
  remotely at its exact upstream base; the unchanged push then took 3 seconds.
  Extend the existing WinGet procedure with these two bounded preflights to avoid
  unsuccessful local launch attempts and unnecessary object transfer. Owner:
  `CONTRIBUTING.md`.

  Resolution: contribution guidance requires the actual non-elevated validation
  token and distinguishes direct setup evidence. Automatic remote-ref seeding is
  rejected: one slow-push observation does not justify that recovery mechanism.

- **Status: done. Make Windows worktree removal terminal before dropping its
  recovery metadata.** The Windows lifecycle now waits for the pane process and
  ConPTY master to exit, and fails before Git mutation if bounded shutdown does not
  complete. Evidence: a real Windows Terminal client created and removed a
  non-forced worktree in 5.460 seconds, leaving neither its directory nor Git
  registration; cumulative installer build `9eb521456ac0.1f6cc92d2972` validated
  and packaged. Owner: the Windows `herdr worktree remove` lifecycle.

- **Status: done. Reuse an exact current installer bundle before compiling a
  build-only candidate.** `candidate` now derives source identity first and, when
  no focused test is requested, validates and packages an existing exact bundle
  through the shared `build` path before creating a Cargo target. Evidence: the
  real cumulative candidate reused build `9eb521456ac0.6747139eceac` and produced
  the validated setup in 29.415 seconds, including 27.094 seconds of packaging,
  instead of repeating 331.237 seconds of test and release compilation. Owner:
  `scripts/local_windows_installer.py`, its focused tests, and the Candidate
  procedure in `CONTRIBUTING.md`.

- **Status: done. Retier non-Rust focused checks before candidate
  packaging.** Let the Candidate procedure run an exact repository-owned Bun or
  Python behavior check in the same stop-on-failure command chain, then invoke
  `candidate` without a Rust `--test-filter`; reserve that option for Rust-owned
  behavior. Evidence: the OpenCode asset suite passed 36 tests in 0.434 seconds,
  while the exact Rust embedding filter consumed 118.444 seconds before a separate
  134.220-second release compile, making the validated candidate take 281.669
  seconds. Earlier, the nearest Rust embedding filter spent 38.361 seconds before
  failing on an unrelated existing Copilot assertion. This removes false blockers
  and one unnecessary test compile without adding a generic command runner. The
  procedure now runs the exact Bun or Python owner first and invokes Candidate
  without a Rust filter in the same stop-on-failure sequence. Owner: the Candidate
  procedure in `CONTRIBUTING.md`.

- **Status: done. Add one native Windows interactive-server launch probe.**
  Exercise the built product from an actual `cmd.exe` parent through the existing
  Task Scheduler launch owner so Windows hidden `=X:` drive state is present, then
  assert bootstrap consumption, exact session and user ownership, process cleanup,
  and zero task residue. Evidence: two installers passed probes whose parent lacked
  the real `cmd.exe` environment and then failed the configured SSH path. The exact
  `cmd.exe` to Task Scheduler launch passed in 3.253 seconds after the root fix. A
  reusable gate would expose the cross-session failure before installer handoff
  without reconstructing one-off test code. Candidate now validates the built bundle,
  places one real `cmd.exe` parent in a kill-on-close job, and requires bootstrap
  consumption, exact user and session ownership, process shutdown, and zero task
  residue before packaging. The Windows PowerShell 5.1 path passed in 3.883 seconds.
  Owner: `scripts/windows_interactive_server_launch_probe.ps1`, its native job helper,
  and the Candidate procedure in `CONTRIBUTING.md`.

- **Status: done. Propagate Windows `test-one` failures.** Make the Windows
  PowerShell recipe return Cargo Nextest's exit status to Just. Evidence: an
  intentionally failing focused test printed Nextest's failure summary, but
  `just test-one interactive_server` returned status 0; invoking the same Cargo
  Nextest path directly returned the failure correctly. The recipe now returns
  `$LASTEXITCODE`; direct and wrapped no-match runs both returned status 4. This
  prevents false-green focused gates. Owner: `justfile`.

- **Status: done. Gate changed integration assets on a higher migration version
  advance.** Extend the existing delta or Candidate source check to compare each
  changed managed integration asset with the accepted queue baseline, then require
  a higher embedded marker and matching Rust constant before packaging. Evidence:
  three OpenCode layout commits changed the managed plugin while both old and new
  bytes still claimed version 12, so the installed stale plugin was reported as
  current. Version 13 immediately made the real installed copy detectable and
  replaceable. Candidate now compares embedded assets with the accepted replay tree,
  requires a strictly higher marker, and checks the matching Rust constant before
  bundle reuse or compilation. This preserves multiple cumulative Candidate
  generations before patch finalization; the former exact-one rule rejected valid
  OpenCode v17 after v16 was already cumulative while the accepted queue remained at
  v15. Owner:
  `scripts/delta_workflow.py`, `scripts/local_windows_installer.py`, and their focused
  tests, without a second integration-version registry.

- **Status: done. Share the Candidate normal-test Cargo target with the
  pre-push focused Rust gate.** Expose one repository-owned command that runs the
  required pre-push `just test-one` boundary against Candidate's stable Cargo
  target, so Candidate can rerun the same test after push without recompiling its
  binary. Evidence: the pre-push four-test gate compiled in 30.430 seconds, then
  Candidate compiled the same Windows test binary in a separate target for 46.750
  seconds before its 6.804-second test. A later eight-test gate reused its cache and
  finished in 7.401 seconds, while Candidate recompiled the same normal-profile
  binary for 63 seconds and spent 71.711 seconds on that boundary. The shared
  `test-one` owner now clears build-identity variables and supplies Candidate's
  stable target to the existing Just recipe. The first exact Windows test compiled
  in 123.190 seconds; the final unchanged integrated rerun completed in 3.936
  seconds, with Cargo itself taking 0.91 seconds. Owner:
  `scripts/local_windows_installer.py`, the
  existing `justfile` recipe, and the Candidate procedure in `CONTRIBUTING.md`.

- **Status: declined (historical verification waived, not passed). Exercise
  restored OpenCode roots in the native split probe.** Start the existing
  adaptive-split acceptance from a persisted OpenCode
  session after a Herdr restart, then create several direct children concurrently
  and assert the native panes. Evidence: the fresh managed-launch contract and all
  32 sequential asset tests first passed while a restored process exposed no
  attachable endpoint. After that fix, seven simultaneous child events all read the
  pre-split layout and repeatedly divided the Main pane because no prior child pane
  ID had been recorded. A later user-run four-child probe showed only two visible
  panes, but `herdr integration status` reported installed integration v15 while
  source owned v16. OpenCode plugins are startup-loaded; installed-file status alone
  did not establish that the run used the current implementation.

  Reconciliation: read-only native inspection found matching Herdr client/server
  build `2026.12.10.1342Z` and installed OpenCode integration v31. The old installed
  version mismatch is no longer the observed blocker; status does not prove which
  plugin a restored process loaded. Source `3c14079ddb0908c50df68d8e2d69407d6ef2c8e6`
  includes the shared loopback resume arguments and the deterministic test
  `tiles five concurrent direct children across the complete tab` in
  `src/integration/assets/opencode/herdr-agent-state.test.ts`. That suite mocks
  transport and endpoint health; it does not prove persisted-root restoration,
  provider-backed child creation or native pane placement. Recorded native acceptance
  covers a managed root with five direct children, not restoration after Herdr restart.
  No checked-in isolated probe or passing acceptance record for the combined restored
  scenario was located.

  The user will test the current Candidate manually. Do not recreate the historical
  restored-root environment or count this as a pass. Existing test code and
  applicable release gates are unchanged.

  Historical disposition before waiver: blocked at the native acceptance boundary,
  not by missing provider authorization. The active OpenAI subscription is authorized,
  but no existing task-owned isolated restored-root probe was established that safely
  reuses its native authentication without changing live sessions or integration.
  The original check required that isolated boundary, a verified current loaded integration,
  the persisted root identity and reachable attach endpoint, then concurrent direct
  children with observed session-to-pane mappings and complete-tab geometry. Main
  remains eligible for subdivision; it is not a permanently reserved half-width pane.
  Do not substitute asset checks, a synthetic harness or another credential/provider,
  or restart/update live Herdr or OpenCode to clear this item. Owner: the OpenCode
  native Candidate acceptance boundary; retain the existing Bun suite as the
  deterministic split-logic owner.

- **Status: done. Fail local Candidate builds before Cargo when Windows
  commit headroom is exhausted.** Read the Windows committed-bytes and commit-limit
  counters before starting the nested all-core Cargo and Zig build. When commit
  charge is already at a measured unsafe threshold, stop with the current headroom
  and aggregate largest-process classes instead of launching the compiler; never
  terminate processes automatically. Evidence: four attempts spent about 176
  seconds failing across unrelated Zig 0.15.2 units and its readable standard
  library while the Sandbox was at 35.71/38.65 GiB committed with a full pagefile.
  Closing only user-authorized idle workspaces lowered charge to 18.85/36 GiB, and
  the same 16-job release build then succeeded in 114.792 seconds. A bounded native
  Windows helper now reads `GetPerformanceInfo`, reports the five largest
  private-memory process classes, and blocks at or below the measured unsafe 3 GiB
  headroom without terminating anything. The final real snapshot completed in 0.963
  seconds with 14.06 GiB headroom; a forced-threshold run exercised the complete
  rejection diagnostic in 1.060 seconds without starting Cargo or terminating a
  process. Owner: `scripts/local_windows_installer.py`,
  `scripts/windows_commit_headroom.ps1`, focused preflight tests, and the Candidate
  procedure in `CONTRIBUTING.md`.

- **Status: done. Expose validated packaging identity inputs through the
  canonical local installer owner.** Let `local_windows_installer.py` pass an
  explicit product name to the existing packager and record that input in its
  validated build invocation, so changing only packaging presentation can reuse an
  exact current runtime bundle without classifying source files or changing runtime
  provenance. Evidence: the restored packager parameter produced a real custom-name
  NSIS installer from the current bundle in 25.642 seconds, while committing that
  packaging-only correction changed the source fingerprint and forced a 143.767-second
  Cargo rebuild plus 194.754 seconds total to replace the canonical installer. This
  is an explicit build input, not the previously declined source-exclusion
  classifier. `build`, `candidate`, and `release-precheck` now forward an explicit
  `--product-name`; omission leaves the default with the materialized packager. A
  real custom-name installer reused the current bundle and validated in 26.248
  seconds without Cargo. Owner: `scripts/local_windows_installer.py`,
  `scripts/package_windows_installer.ps1`, focused identity tests, and the Candidate
  procedure in `CONTRIBUTING.md`.

- **Status: done. Generate one issue-reference triage report.** Extract
  qualified issue keys, subject, current source owner, and final reachable commit
  from the maintained mailboxes and release history, then join each key with a
  captured issue title and one concise behavior summary. Evidence: four
  number-only Windows partitions searched local source, the ledger, and 3,278
  commit objects; one spent 119.4 seconds and still returned uncertain entries.
  The later all-platform reconciliation repeated history and GitHub searches and
  found 13 exact mappings missing from the private ledger. Expected benefit:
  replace broad pickaxe and duplicate-history review with one deterministic,
  read-only inventory before upstream triage. Owner: a repository report command
  beside the delta workflow and the upstream issue triage procedure.
  Implemented `delta_workflow.py issue-report`: deterministic local mailbox JSON,
  qualified references, touched paths, source commit and immutable mailbox hash.
  An explicit ledger input joins only captured title/local outcome fields; missing
  fields stay unknown. No history scan, upstream query, or maintained report index.
  Mailbox source commits are reported without inventing reachability or release
  status. Focused fixtures cover deduplication, missing references, and private
  draft exclusion. The real read-only inventory covered 13 mailboxes in 1.302
  seconds; it does not replace authorized verification of upstream or release state.

- **Status: done. Give Candidate one exact vendored `portable-pty` unit-test
  path.** `--portable-pty-test-filter` now runs the library manifest with every
  logical processor, Candidate's shared temporary target, a five-minute process
  bound, exact one-test acceptance, and task-owned lock cleanup, then lets
  `candidate` rerun the same selector after push. Evidence: all 27 focused runner
  tests passed in 0.062 seconds; the real malformed-environment regression passed
  through the new owner in 15.170 seconds and left no package lock. This replaces
  the unrelated full-PTY path that stalled for 600 and 180 seconds. Owner:
  `scripts/local_windows_installer.py`, its focused tests, and the Candidate
  procedure in `CONTRIBUTING.md`.

- **Status: done. Finalize interdependent mailboxes as one verified queue
  replacement.** `delta_workflow.py refresh` accepts a reviewed linear logical
  stack, stages binary-safe mailboxes privately, preserves retained metadata, and
  proves the complete accepted tree before replacing the queue and stable base.
  Evidence: the merged v0.9.0 source could not use the single-owner linear WIP
  finalizer. The new owner produced 13 independently compiled mailboxes with exact
  replay equality while preserving published development ancestry. The existing
  single-owner finalizer remains the narrow ordinary-edit path. Owner:
  `scripts/delta_workflow.py`, its focused tests, and `CONTRIBUTING.md`.

- **Status: done. Integrate the linked product target without weakening the main
  checkout guard.** The repository's exact-base `integrate-development` operation
  reuses source-checkout validation and runs under the same resource key as
  development publication. Evidence: the generic helper correctly rejected the
  linked `candidate/development` checkout; the repository operation integrated the
  reviewed source in 5.980 seconds. Its focused check rejects stale bases and dirty
  source before fast-forwarding. Owner: `scripts/delta_workflow.py` and
  `CONTRIBUTING.md`. No global helper change or second lock implementation.

- **Status: done. Remove remote publication from the local artifact prerequisite.**
  Candidate now requires clean integrated development source and complete topic
  ancestry, not equality with the remote tip. Evidence: the completed v0.9.0 port
  was rejected before Cargo solely because it was not pushed, contradicting the
  artifact-first procedure. The focused gate now accepts the local milestone without
  network activity; publication remains required afterward. Owner:
  `scripts/local_windows_installer.py`, its focused test, and `CONTRIBUTING.md`.

- **Status: done. Reuse one caller-owned prefix cache during a stable-refresh
  correction cycle.** The mandatory 13-prefix pass took 718.804 seconds, including
  repeated single-crate checks around 40 seconds; earlier failed decomposition
  attempts also repeated cold Zig setup. Allow the existing prefix command to reuse
  one task-owned cache across corrections, while retaining all-core compilation,
  exact prefix provenance, and terminal cleanup. Expected benefit: avoid cold native
  dependency work without weakening prefix independence or adding persistent queue
  state. Owner: `scripts/delta_workflow.py` and its refresh procedure. Its Windows
  extended-path cleanup already removed the demonstrated over-260-character Zig
  residuals successfully. `compile-prefixes --work-dir` now retains the source
  checkout and Cargo target across corrections, including compile failures.
  Git owns repository/base identity; reuse rejects foreign directories, changed
  source, and unfinished replay. Every prefix still runs with its exact tree ID.
  Synthetic two-prefix checks proved persistent native and Cargo cache paths across
  two successful invocations and an intervening compile failure. Native build time
  savings are not yet measured; no actual source compilation was needed for this
  workflow-only acceptance. Explicit caller cleanup ends the one-refresh lifecycle.

- **Status: done. Document bounded recovery of demonstrably incomplete native
  caches.** The Candidate procedure distinguishes missing tracked source, memory
  pressure, disk exhaustion, and proven cache damage. It preserves the suspect
  cache on the same filesystem, permits one unchanged-source rebuild using a fresh
  cache, and requires ownership proof before cleanup. Evidence: empty Zig dependency
  directories and stale references were resolved without source/version changes;
  later measurements independently exposed disk exhaustion. This replaces serial
  cache surgery, not failure diagnosis. Owner: `CONTRIBUTING.md`; no automatic retry
  or fallback.

- **Status: done. Bound upstream remote-regression evidence retrieval.**
  `CONTRIBUTING.md` now gives short examples for issue/PR state, comment selection
  and exact owner-file diffs, reusing the existing local report. It preserves useful
  bot evidence, requires exact source when patches are truncated, and distinguishes
  symptoms, demonstrated causes, fork exposure and missing runtime evidence.
  Evidence: unfiltered issue JSON and broad fork diffs had produced truncated output
  dominated by keyboard traces, while the Windows SSH diagnosis depended on a small
  transport path. This reduces duplicate retrieval without another script, index,
  gate, or automatic upstream action. Owner: `CONTRIBUTING.md`.

- **Status: done. Accept validated source-writer branches for test-only runs.**
  `local_windows_installer.py test-one` accepts a named source branch after the same
  Git-root, common-repository, path, and required-source checks. Artifact commands
  retain their existing branch restrictions. Evidence: the stabilization writer
  `agent/v090-stabilization` was rejected by a naming-prefix check, forcing callers
  to reconstruct the existing shared-target test invocation manually. Two focused
  assertions protect the test-only permission and unchanged packaging boundary.
  Owner: `scripts/local_windows_installer.py` and its tests; no new runner or cache.

- **Status: done. Remove the duplicate local installer release gate.** The complete
  installation/uninstallation/fault matrix remains on the fresh GitHub Windows
  release runner, not as a prerequisite in the active development Sandbox. Evidence:
  the procedure required a local full matrix in addition to the workflow's existing
  release-artifact matrix, despite shared HKCU, PATH, and activation-state risks.
  Local package validation and isolated probes remain; existing manual installation
  evidence is reusable. The local diagnostic entrypoint is retained only for explicit,
  isolated investigations and its help states the mutation boundary. This removes
  one duplicate mandatory gate without introducing another runner or test suite.
  Owner: `CONTRIBUTING.md`, `ARCHITECTURE.md`, and the diagnostic CLI help.

- **Status: done. Resolve the provisioned MSVC inspection tools in the canonical
  local installer owner.** A clean candidate build failed before packaging because
  `dumpbin.exe` was installed under the Sandbox Visual Studio toolchain but absent
  from the caller's `PATH`; prepending its existing `Hostx64\x64` directory made the
  unchanged build succeed. Let `scripts/local_windows_installer.py` derive the
  provisioned Visual Studio environment through the repository's existing toolchain
  owner before invoking package validation, while preserving a terminal error when
  no supported installation exists. Expected benefit: remove a repeated manual shell
  prerequisite without adding a fallback packager or weakening binary validation.
  Owner: `scripts/local_windows_installer.py` and its focused packaging-tool discovery
  checks.

  Resolution: the local owner uses the release workflow's existing `vswhere`
  selection contract and an absolute `dumpbin.exe` path. Actual payload import
  inspection and the complete candidate package path passed.

- **Status: done. Inspect presentation changes in the local installer before
  release dispatch.** The first immutable Herdr Extended release had correct setup
  title and copy but retained the old name in raster artwork; the mismatch was found
  only by launching the published installer and required a corrective release. For
  installer identity, copy, or artwork changes, add one pre-dispatch step that opens
  the already-built canonical installer at a representative supported DPI and checks
  its caption, heading, copy, and artwork together. Expected benefit: catch visible
  composition drift before remote build and publication without adding OCR, a new
  test harness, or another package build. Owner: `CONTRIBUTING.md` and the existing
  Herdr Extended pre-release audit.

  Resolution: the procedure and audit pointer now require that conditional
  presentation review, without installation into the working profile or another
  packaging pass. Ordinary build-label changes do not trigger it.

- **Status: declined. Provide one repository-compatible changed-file Rust formatter.**
  Formatting the one-file updater transition with `cargo fmt --all` rewrote three
  unrelated clean source files, while a direct `rustfmt` check produced a different
  full-file result from the release environment. Add one repository command that
  accepts the changed Rust paths, uses the project's compatible formatter contract,
  and refuses unrelated rewrites. Expected benefit: satisfy the formatting gate
  without cleanup churn or user interruption. Owner: `justfile` and the formatting
  procedure in `CONTRIBUTING.md`.

  Decision: the source toolchain and edition already agree with the release
  owner. Document explicit changed-file `rustfmt` with child-module traversal
  disabled and inspect the diff. A new wrapper or unrelated-rewrite detector
  adds no demonstrated value; the scoped command was sufficient in maintenance.
