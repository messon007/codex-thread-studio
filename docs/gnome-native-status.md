# Native GNOME migration status

The target remains the entire application on Ubuntu 26.04 GNOME/Wayland.
Implementation order belongs to the migration; individual checkpoints do not
require the user to choose the next area. This is the current parity inventory.
The [plan](gnome-native-plan.md) and [validation record](gnome-native.md) also
contain chronological notes; an old “remaining” paragraph is not evidence that
its feature is still absent.

Reuse is a migration requirement: existing gateway APIs, profile and SQLite
stores, root/security policies, document/query engines and Rust models remain
authoritative. GTK4/libadwaita owns native controls and interaction. Reusable
fixes belong in shared components; UI-specific behavior stays in the native
frontend. The [closing audit](gnome-native-acceptance.md#reuse-and-static-analysis-review)
records the checked implementation boundary and static-analysis results.

## Current acceptance state: failed user acceptance

The user rejected the native candidate as unusable and explicitly assessed this
attempt as a failed delivery. The implementation inventory and green automated
checks below do not establish a usable desktop application. Concrete reproduction
and correction of the usability failures are required; this is not merely a wait
for the remaining physical-device checklist. The user identified interface design
as the primary problem. The review below records reproduced defects; additional
user workflows remain subject to independent review.

The native application is an independent version developed on
`feat/ubuntu-26-04-gnome-native`. The main branch retains the Web Desktop version;
merging the native version into main is not a deliverable or an acceptance gate.
The current work is diagnosis, focused repairs and independent review of ordinary
user workflows. Earlier qualification records retain only their stated scope.

The user has renewed the usability rejection after the first repairs. The
[current interaction redesign](gnome-native-plan.md#interaction-redesign-after-renewed-user-rejection--2026-11-06)
records concrete navigation and Attention-semantic differences from the Web
reference, plus the missing representative-workflow review. These are active
implementation tasks, so physical-desktop feedback is not the sole blocker.
Astra owns their design and complex implementation; Sol receives only precisely
specified small tasks. Earlier passing checks remain valid only within scope.

## Navigation milestone review — 2026-11-06

The user requires development to stop at each substantial milestone for review.
The current review slice adds visible All/Active/Attention counts, a labelled
New session action, real GTK project/pinned sections, and secondary pinned/archive
views. Attention remains the flat process-local loaded workset. The counts and
sections are computed in the existing coalesced Rust worker after directory and
literal-query filtering; headers are not synthetic selectable session records.
Full project paths determine identity even when basenames match. Existing session
selection, draft storage and backend routing are reused. The composer effort
selector now has enough natural width for “Default effort”.

All 17 session-list/projection tests pass, including the seven precisely scoped
Sol-written tests reviewed by the coordinator. The optimized locked/offline build
and formatting checks pass. `scripts/smoke-gnome-navigation.py` passes 15 workflow
assertions in `/tmp/studio-native-quality/navigation-workset-suveyvya`, using
seven sessions, four projects, eight Turns, Chinese/long titles, a failed tool,
code and tables. The checks cover visible counts, actual section headers, search,
pinning, unchanged drafts during filtering and returning to a session, loaded
membership, explicit release and cold restart without eager history reads or
model turns. The coordinator reviewed actual normal-window captures.

Validation has a specific limit: the GTK accessibility selection interface uses
model positions, whereas the exposed child order includes section headers. The
old fixture selected the wrong session with the latter index. The final fixture
counts only real rows and checks the resulting provider requests. Attempts to
replace that selection step with ordinary keyboard focus/pointer input did not
produce a fully reliable run. Partial keyboard switching/draft checks passed,
but post-release focus and pointer automation remain unqualified. These failures
are retained under `navigation-workset-{dfkrdswy,giyt4fs9,fn0c9yiw,mbzb5ghk}` in
the same QA directory; this is not evidence that physical interaction works or
that an underlying product defect has been ruled out. User review must include
clicking grouped rows, keyboard navigation and selection after release.

The same optimized build passes the eight chat-table regression checks in
`/tmp/chat-tables-wy426gyr` and the normal/wide/dark reader/composer checks in
`/tmp/studio-native-quality/interface-navigation-tiax2hdu` (11 captures). The
coordinator inspected the current grouped/Attention sidebar, dark conversation
and normal split-reader images. Existing tables still fill their viewport,
reflow when narrowed, and keep paging controls stationary. These regressions do
not resolve the ordinary-input qualification limits above.

This is a review checkpoint, not an accepted native release. Cross-backend
aggregation and the transcript/Turn hierarchy redesign are not implemented by
this milestone. Native stays on its independent branch; main is unchanged.
Development of the next milestone awaits the user's review and continuation.

## Navigation correction in progress — 2026-11-06

The loaded workset is now independent of unread completion cues. Successful
foreground/background history reconciliation and creation add backend-qualified
session keys; confirmed release, archive and deletion remove the affected key.
Reading an unread notification, switching sessions and LRU eviction do not remove
membership. The workset is process-local and does not eagerly load catalog rows.
The nine new filtering contract tests and existing directory-policy test pass.
Session titles remain literal, with separate unread/working/unknown and pin cues.

Actual release-window testing uses `scripts/smoke-gnome-navigation.py` and private
Wayland/provider fixtures. All eight workflow assertions pass, including
loaded-idle, unread-without-loading, session switching, confirmed release and
restart rebuilding the workset from only the selected history. The final release
run is `/tmp/studio-native-quality/navigation-workset-hjv_wc8m`; the coordinator
inspected its screenshot. The test uses the real keyboard focus chain for scope
selection. Native app/restart logs contain no GTK warning, critical or panic.
This is not an overall interface acceptance result.

The representative eight-turn fixture exposed chat-table clipping and unused
horizontal space; the shared layout correction below addresses those defects.
The milestone above subsequently adds visible filter tabs/project groups and
repairs the effort selector width. Cross-backend catalog aggregation and
conversation hierarchy remain pending. Their implementation is paused at the
user-requested milestone review gate.

## Shared table layout correction — 2026-11-06

Chat tables now reuse the reader's `NaturalHeightChild` adapter and a shared
`table_layout` controller. Single-page tables use bounded measured height;
multi-page tables retain a 440px viewport, including their short final page.
Both surfaces share automatic-column width distribution while preserving manual
widths. Width changes observe the real scroll viewport and coalesce through the
existing frame scheduler; there is no periodic polling or per-frame rebuild.

A first actual-window attempt exposed a second issue: expanding an initially
210px column filled the width but retained row measurements from that narrower
width. The shared controller supplies the actual distributed widths to GTK and
separates automatic changes from user resizing. In the final two-row fixture,
the 960px-wide table measures 198px high (previous attempt: 295px with stale blank
space); in a 552px split view it reflows to 265px with all content visible.

`scripts/smoke-gnome-chat-tables.py` passes eight assertions through native input
and accessibility, including normal/maximized/split views, full-cell geometry,
width distribution, and stable button/following-text positions across 50+1 rows.
Evidence: `/tmp/studio-native-quality/chat-tables-l9uy_5zm`.
The existing reader/interface fixture also passes: small-table visibility,
paging positions, text selection/caret, draft retention and dark-mode switching.
Evidence: `/tmp/studio-native-quality/interface-shared-tables-rgjn6x7k`.
The coordinator inspected normal/split chat and normal/dark reader screenshots.
These are scoped corrections; overall native UX acceptance is still failed.

## Interface redesign review

A fresh visual review ran the preserved `88a9cc9f` candidate in an owned GNOME
Wayland session at 1600×1000 with a disposable profile and mock providers.
The actual conversation and document screenshots establish these problems:

- Navigation has a second header and three stacked filter/search boxes.
- The empty composer has no visible input hint. Its expanding model selector
  and numerous equal-weight buttons dominate the input area and wrap in split view.
- Opening a document automatically hides the session sidebar even at 1600px;
  the existing cutoff is 1700px rather than a measure of usable content.
- A three-row table reserves a 320px minimum viewport, leaving empty space;
  its untouched columns do not share the available width.

The redesign uses the existing Web Desktop navigation/conversation/document
structure and Apple's [layout](https://developer.apple.com/design/human-interface-guidelines/layout)
and [toolbar](https://developer.apple.com/design/human-interface-guidelines/toolbars)
principles: clear hierarchy, aligned regions, related controls grouped together
and progressive disclosure. GTK/libadwaita retain native interaction, theme,
keyboard focus and accessible controls.

Review the built interface at both ordinary and wide window sizes. Confirm that
navigation remains reachable, the empty input is discoverable, typing/IME keeps
focus and exact text, primary and secondary actions remain available, and window
controls stay at the window edge. Inspect small-table sizing and a real large
report, plus light/dark/high-contrast behavior. Screenshots and successful unit
checks are supporting evidence, not a renewed acceptance claim.

## First interface repair iteration — 2026-11-06

Three explicitly selected `gpt-6.1-sol` workers made bounded changes; the main
controller reviewed the code and actual GNOME captures. The first small-table
patch was rejected because only one of three rows was visible. GTK TextView
allocates embedded children from their minimum requisition, so a reusable
natural-height anchor adapter now promotes the bounded natural request. Small
tables fit their rows; multi-page tables retain a stable 440px viewport.

The apparent dark scrollbar strip was reproduced in the previous candidate and
identified as an oversized caret beside a tall child anchor. Moving the accessible
caret from offset 609 to 606 removed it with the table toolbar fixed at y=429.
The repair changes only caret painting at tall anchors and supplies a thin object
boundary cue. Native cursor visibility, movement, selection and source marks stay
intact; text positions retain normal caret rendering.

Local development-build evidence, not final release or user acceptance:

- `cargo fmt` and native all-target Clippy pass; existing warnings remain.
- The portable `scripts/smoke-gnome-interface.py` drives an owned GNOME session
  without application hooks and produces eleven PNGs for controller review.
  Normal/wide layouts, keyboard input and retained drafts, three fully visible
  table rows, and 51-row forward/back paging pass. The table toolbar remains at
  y=429 across first, final and restored pages. Both Ctrl+Shift+Home/End selections
  cover all 609 accessible characters; source copy includes row 51 (1,324 bytes).
  The controller inspected the corrected object-caret, range-selection and dark
  captures in `interface-after-caret-75wzwz1s`; the oversized strip is absent.
- Installed `smoke-gnome-release.py --language --backends --git` passes in
  `release-ui-2u2nbq2t`, including Chinese/English comparison and composer labels,
  backend save, Git, editing/undo/save, source copy and owned provider cleanup.
  Menu entry checks reuse the shared actionable accessibility helper.
- Installed large-reader checks pass on a copy of the actual 7,372,970-byte
  `tests.review.md` and 32 MiB LF/CRLF tables: outline/source destinations,
  bounded editing, table paging and column filtering retain their checks.
  This earlier run precedes the painting-only caret change; its scope and
  development profile remain explicit. No user document was modified and no
  model turn was sent.

The isolated local artifacts live below `/tmp/studio-native-quality`. Their JSON
records identify exact packages and narrower checks. The optimized frontend
builds successfully with `--release --locked --offline`
in the one `/media/rui/studio-native-quality-build` cache. That first-iteration
frontend has SHA-256
`783138c6fd8c7ab4d3c9a2094de9428315b7239040d8682b088d06c2937e84fd`.
Its independent eleven-image run passes in `interface-optimized-aauql1it`; the
controller inspected normal/wide conversation and document layouts, dark mode,
table paging and range/object caret captures. All three small-table rows fit the
216px viewport, paging retains y=429, and the keyboard/source-copy assertions
pass on this optimized build. See the [startup guide](gnome-native-desktop-check.md).
The matching optimized installed core check (`--language --backends --git`)
also passes in `release-ui-_bat5q3g`, including source/edit/save, undo/redo,
draft retention, bilingual controls and Git. The matching installed large-reader
check passes in `release-large-bwmd2tz7` on the actual 7,372,970-byte report copy
and 32 MiB LF/CRLF tables. Outline destinations, bounded source/edit, explicit
save, paging and column-filter retention pass; the source original is unchanged,
no model turn is sent and no WebContent process is observed. Sampled native peak
RSS is 371,924 KiB with gateway peak 30,492 KiB. These are scoped workflow and
host observations, not a new whole-application or speed guarantee.

The optimized supervision regression also passes in `release-supervision-0m0uutor`:
More actions → Turn supervision, exact continuation, queue hold/release, draft
preservation and Stop cleanup retain all assertions. Session release passes in
both English (`session-release-y05fot_b`) and Chinese (`session-release-qbi269_c`),
including acknowledgment scope/expiry, late-event guards and retained sources,
drafts and queues without inference or interrupt. Its blocked-control assertion
requires disabled Send and either absent or disabled idle Stop, matching the
intentional interface contract. The complete eleven captures and focused
geometry/keyboard reports are preserved in the review bundle's `interface-review/`.

Physical device behavior and user acceptance remain unestablished. Main still
contains only Web Desktop; this independent native branch is not a merge proposal.

## Status visibility after simplifying the composer

Independent review of `88e10dd` found two concrete regressions: collapsing More
actions concealed the effective Fast tier, and switching away from a supervised
session concealed the global running-supervision cue. The follow-up keeps the
advanced controls in the popover and groups compact status cues beside it. Fast
uses the existing effective tier and verified session options; OpenCode/loading
states hide it. The supervision image uses the existing global holding state and
clears when no supervised work remains. Both cues retain native semantics and
localized tooltips; no new backend state or store is introduced.

The optimized installed regression `release-supervision-fgu5vt4m` exercises a
restored Fast session with overflow closed, switches to Native child while the
evaluator is held, then returns to the source. It verifies Fast hide/restore,
continued global supervision visibility and removal on completion, alongside all
existing exact continuation, queue, draft, Stop and owned-cleanup assertions.
The subsequent catalog update supplies the descriptive cue's Chinese tooltip.
The final localized optimized frontend is
`24fda61458cdd556a87c0bf0bb99edf4e6792ffdb49d1f16f5e93729b21479f3`.
Its installed supervision rerun passes in `release-supervision-bb6cau4w`; the
matching eleven-capture interface run passes in `interface-status-cues-kbbq36a5`.
The controller inspected the new Fast cue in normal, split and dark conversation
captures. The interface fixture now restores Fast from the actual private store
and requires its visible label while overflow is closed. Formatting, Python
syntax and the generated Chinese catalog check pass. Other first-iteration
workflow evidence above retains its original source/package scope.


The previous optimized package also passed `release-map-n972bmwa`: actual main
menu keyboard navigation, settings-dialog focus/dismissal, Map changes/undo and
pane close with zero model turns. Its source identity remains `88e10dd`.

## Compare layout follow-up — 2026-11-06

The six-panel visual audit at `b89b992` reproduced a real Compare defect:
with the sidebar and chat restored at 1600px, the right reader had only 18px
visible. The fixed 700px inner divider and shrinkable children made the whole
window-width threshold unsafe. Preview and Source were both affected.

Compare now owns the content area while active, retaining the sidebar at wide
sizes. Reader/close restores the existing conversation layout. The inner
GtkPaned chooses its initial split from the readers' requisitions and constrains
both children to their measured minima; user adjustments remain GTK-owned.
This change reuses the existing two UI components and backend services.

The controller rejected an earlier allocation-based attempt: its rectangle
checks passed at 1280px, but actual screenshots showed two 339px readers and
three-row headers. The final focused check additionally requires readable
viewports and single-row headers in its fixed-size fixture. It passes ten
layout checks in `panels-b89b992-ycig28xt`, covering Preview/Source at 1280/1600,
resize/reopen, and returning to ordinary Reader/chat at both widths. An actual
AT-SPI Value adjustment moves the inner divider 32px; its proportion survives
resize/reopen within a 4px rounding tolerance. No GTK layout warning, model turn
or session creation occurs. The controller independently inspected the actual
normal/wide, Source/Preview and restored Reader captures. Physical pointer/IME
checks retain their separate scope.

The exact optimized frontend SHA-256 is
`f79a3e0d773be36b2bb9e2f72d576025aa931c616276540ab625f7677688cd46`.
The single review bundle contains the captures, geometry records and executed
fixture under `interface-review/compare/`. Earlier failed visual and harness
runs remain under `/tmp/studio-native-quality`; they are not counted as passes.
Formatting and the locked offline release build pass. The preceding `b89b992`
commit also passed [three-platform CI](https://github.com/messon007/codex-thread-studio/actions/runs/42073691883)
and the complete [Native GNOME workflow](https://github.com/messon007/codex-thread-studio/actions/runs/42073691972),
including independent Ubuntu 26.04 runtime installation. Those remote results
identify the preceding commit, not this later Compare fix or overall user acceptance.

## Implemented application areas

| Area | Native implementation and existing evidence |
| --- | --- |
| Shell and conversations | GTK4/libadwaita navigation, virtualized transcripts, composer, search, history, lifecycle/reconnect recovery, background status and notifications. Private Wayland fixtures and installed workflow/recovery checks cover these paths. |
| Providers and session tools | Codex-compatible instances and OpenCode, models/effort/Fast, permissions/agent input, commands/skills/MCP/subagents, attachments, queues, Router, Session Map and latest-turn Resources with filters, source occurrences and shared favorites. Fake providers verify request identities and mutation/cleanup behavior without touching real sessions. |
| Markdown | Default continuous native text Preview, Rust indexing, bounded Preview/Source/Edit, outline/search, tables with column controls, paging and read-only SQL queries, explicit/page-change saves, conflicts and undo/redo; independent read-only comparison. Real report copies and generated 32 MiB tables exercise source/context preservation. |
| Rich content | Native images and bounded animation, Mermaid/PlantUML/D2 and math, original-image Save, PDF, tabular SQL/charts. EPUB XHTML, passive local HTML and website content use isolated, lazily created GTK4 WebKit surfaces with native application controls. Rendering limits remain documented. |
| Structured files | Rust token formatting for JSON variants, XML and assignment files; YAML indentation is preserved. Native paged Preview/Source/Edit, display search, original-source comment mapping, explicit/page-change save and native syntax admission. JSON jq filters, slurp and paged read-only output reuse the shared Rust query service. |
| Workspace | Native Files, watches/shared roots, VTE terminal, Git status/staging/history and line-numbered diffs, exclusive panels and parent-view navigation. Private repositories/files/PTYs and installed controls have acceptance coverage. |
| Saved user data | Existing Favorites, comments, pins, session options, queues and settings retain their shared stores. Native capture/source verification, conflict guards, explicit save, exports and restart behavior have focused fixtures. |
| Settings | Native appearance, language, environment/secrets/network/cache, connections/backend configuration, Router, shared folders, session visibility, notifications, browser and translation settings. Exact editable/model values remain literal. |
| Desktop and distribution | Wayland launcher and real installed cold D-Bus activation/Open, file-open/save portal lifecycles, packaged sibling gateway, verified Mermaid worker and optional diagram/PDF runtimes with notices. Existing Tauri and server entry points remain available. |

These rows summarize implemented areas, not a claim that every interaction or
format has reached complete parity. Exact test scope and preserved failures are
in the validation record.

## Current review and remaining validation

The branch now integrates main `c73fdf4`; existing optimized packages retain
their recorded source identities. Session release, Markdown-table SQL,
JSON jq and all application areas above have native controls over the existing
shared Rust services. The [requirement review](gnome-native-acceptance.md) maps
all 16 functional requirements and every product acceptance passage, including
the product's duplicated criterion numbers, to implementation and evidence.
Future/deferred roadmap features are not silently added to the migration scope.

That review reproduced and corrected complete-message Favorites capture and
question discovery across split history pages. The reading-width follow-up also
aligns Comfortable/Wide with the existing 960/1280px contract and reuses one
native layout for transcript/composer gutters. Its qualification is recorded
below. The subsequent real Shell launcher/notification workflow exposed and
corrected activation-token loss; its matching optimized qualification now
passes below. The feature inventory is not a guarantee that every interaction
is defect-free.

Remaining validation is explicit:

1. Keep matched package, existing-client checks and focused regressions current
   as corrections close. The final width package and default continuous-reader
   workflow now pass their installed checks below; prior optimized checkpoints
   remain preserved.
2. [Draft PR #50](https://github.com/messon007/codex-thread-studio/pull/50) is
   published. Application/workflow inputs at `4788ce3` pass the existing
   three-platform CI and complete Native GNOME push workflow, including the
   fresh independent runtime job. The [remote qualification](#remote-qualification-of-4788ce3)
   identifies exact runs and scope. Subsequent documentation-only commits do
   not change those tested inputs; their PR check status remains visible separately.
3. Physical GNOME pointer interaction, input-method/device combinations beyond
   the real IBus pinyin check below, physical Orca use beyond the automated
   composer/menu checks below, physical display/GPU behavior beyond the virtual
   mixed-scale checks below,
   voice quality and external-provider configurations remain
   manual checks. Real Shell launcher/notification keyboard flows now pass the
   qualification below. Private Wayland/AT-SPI, portals and extracted clean Ubuntu
   runtime startup have their narrower documented scope. Four new private
   profiles reached conversation readiness in 2.6–4.1 seconds; the earlier
   isolated debug startup timeout's original cause remains unestablished.

Image-region comments and advanced review comments are not assumed parity gaps:
the current image workspace explicitly does not support comments, and the
existing Git Review renders read-only unified diffs. Adding these capabilities
would be separate feature development. Existing PDF region comments remain part
of native PDF coverage.

## Remote qualification of 4788ce3

Application/workflow source `4788ce3af50aadde7b412417e771af6877336a8f` has
complete remote qualification:

- [CI run 41921712913](https://github.com/messon007/codex-thread-studio/actions/runs/41921712913)
  passes Linux, macOS and Windows, including the optional Windows backend.
- [Native GNOME run 41921702339](https://github.com/messon007/codex-thread-studio/actions/runs/41921702339)
  passes all three jobs: the Ubuntu 26.04 build/API suite, host PDF runtime
  checks and independent Ubuntu 26.04 package installation/runtime checks.
  The main job passes 408 native tests (four opt-in ignored), 21 process/desktop
  boundary tests, 1,029 renderer-library tests, all notices, complete packaging,
  and every subsequent API/installer fixture. It uses no sibling MarkNoria checkout.
- The runtime job downloads only the bundle, installs it under `/opt/studio`,
  confirms Rust/Cargo are unavailable, loads the installed application with
  `--help`, then renders a fraction and requires glyph paths with no text
  fallback. The actual runner executes the assertions with `sh -e`; this
  qualifies font portability outside the build sources/cache.

The duplicate pull-request Native GNOME run is separately visible in PR checks;
the completed push run above proves this exact software/workflow revision.
The current optimized candidate remains package `88a9cc9f`; its local installed
and hermetic checks retain their recorded identities. Both packaged profiles
also pass help and five outlined formulas in the isolated extracted Ubuntu
runtime, mounting neither host libraries nor a source checkout; see
`native-debug-embed-20261105/INDEPENDENT-RUNTIME.json`.

These are automated checks. Physical pointer/input-device, voice, monitor/GPU,
hotplug/suspend and user-configured external-provider results are still missing.
The [desktop checklist](gnome-native-desktop-check.md) remains the final manual
gate. Do not mark the whole migration complete or merge this draft solely from
the green automated matrix. The historical checkpoints below preserve their
original failures and narrower evidence.

## Main integration and initial remote checks

The branch merges main `c73fdf4`, preserving its dependency updates and Web
reader maintenance policy, the optional desktop graph, native SQL functions
and the real gateway-based Codex fixture. Root tests pass with the new lock:
273 gateway tests (two opt-in ignored), 40 MarkNoria, 100 Markdown and five SVG
tests. The updated npm tree independently passes typechecking, all 753 web
tests, and online/offline dependency audits. The prior dependency tree remains.

The initial remote push qualified the old head's Linux desktop and PDF jobs.
Windows found that the Rust text audit recognized only LF in a file-wide
`#![cfg(test)]` attribute. It now splits LF/CRLF consistently and tests both
while retaining production text. The GNOME job reached and passed native model
tests, then failed the HTML license check because Linux compilation had not
fetched `redox_syscall`. CI now fetches the locked native graph before notices.
An empty temporary Cargo cache fetched that graph and passed all three native
TLS/structured/HTML notice checks; the temporary cache was then removed.

The first runs were CI `41901661923` and Native GNOME `41901662382`; their failed
and cancelled jobs do not qualify the integrated head. PR #50 initially had
main conflicts, so pull-request runs were absent. The merge resolves those
conflicts. Matched optimized-gateway qualification now passes below; remote
checks remain pending. Previously qualified binaries and the physical desktop
check remain available with their original identities.

The next PR matrix (`41905837725` / `41905837728`) passes Linux desktop,
PDF runtime and all three native notice checks. Windows then exposed two path
cases: creating a missing backend directory changed its verbatim canonical
prefix and falsely conflicted with the editor revision; the Router assertion
compared a JSON-quoted path with its unescaped spelling. Missing destinations
now resolve through their existing ancestor before computing identity; the
reference assertion decodes the exact JSON value and compares canonical paths.
All five focused backend/reference tests pass locally. The pinned renderer's
library test also fails remotely; the retained log identifies the missing-font
case below. Run `41908063006` passes all three existing desktop platforms at
`6b540c0`, including the optional Windows backend. Native GNOME's matching
push run `41908063325` passes the 408 native tests, notices and worker tests
before failing that one renderer-library test. The corrected font dependency
still needs a passing remote run.

## Optimized main integration qualification

Gateway source `6b540c0` integrates main `c73fdf4` and the Windows path fixes.
Its optimized package reuses the qualified `ab21d4c` frontend and all diagram
engines unchanged. A complete inventory comparison finds only the gateway and
`SHA256SUMS` changed; all 495 manifest entries verify. That initial manifest is
`111507166b861061ac80258c21636da9419bcd960328550d6abd6d339fdd3833`.

Seven sequential checks pass: package assembly, standalone installation,
Markdown SQL/JSON jq APIs, the installed native workflow (language, backend
save, Git, viewers, process and event-gap recovery), actual large Markdown and
32 MiB LF/CRLF reading/editing, real Codex 0.166.0 and real OpenCode 1.18.31.
Both actual providers use private local models and the same reusable installed
Wayland driver; each verifies four exact requests, consecutive turns without
manual Stop, draft retention, restart history/no replay and owned-child cleanup.
Codex retains its shared daemon across window closes and stops it at fixture
shutdown. The native frontend and pinned diagram component are not rebuilt.

The large-document check uses the preserved 8,814,855-byte actual report and
33,555,074/33,574,894-byte generated LF/CRLF tables. It checks exact outline/source
lines, bounded Source/Edit windows, explicit save, table paging and column
filtering without losing the page. Observed opens are 3610/666/650 ms;
outline interactions are 9749/5483/5661 ms in that fixture, not a claim of
instant navigation or physical-device performance. Native/gateway peak RSS is
372540/29812 KiB, with no WebKit content process in that document check.

Records are under the external QA root's
`native-main-c73fdf4-20261105/INTEGRATION-EVALUATION.json`, with logs and private
fixtures alongside it. A fresh isolated pinned renderer library test passes
all 1,029 tests locally; it does not explain the remote failure by itself.
The 102,751,097-byte portable archive is qualified by
`native-handoff-main-20261105/HANDOFF-EVALUATION.json`; extraction verifies all
495 files and their modes. Its archive SHA-256 is
`cc0adda68953cd295549d21cee2e42bb1a42c8175afe5358884f53d3aff8692b`.
The font follow-up below updates only its runtime dependency installer and
manifest. Previous packages and evidence remain intact. Integrated remote and
physical acceptance are still required.

## Declared emoji font prerequisite

The retained CI log shows 1,028 renderer tests passing and only
`resolved_fallback_viewport_contains_real_ink` failing. CI installed DejaVu and
CJK fonts but no emoji font. The same existing renderer test binary reproduces
that failure in a private namespace exposing only those fonts; adding
`NotoColorEmoji.ttf` makes all 1,029 tests pass with zero ignored. No renderer
patch, test exclusion or application binary change is needed. Both CI and the
shared runtime dependency installer now declare `fonts-noto-color-emoji`; the
development installer already reuses that runtime list. Failure output retains
separate bounded stdout/stderr tails so compiler output cannot hide test errors.

The updated package changes only `install-runtime-deps.sh` and `SHA256SUMS`
relative to the seven-check qualification above. Standalone installation is
retested; the full archive is extracted and all 495 files/modes verify again.
Its manifest SHA-256 is
`482bf8bd71d14bcd53f93b25ad8bc0652e046abb1ce6bf50161bd962a6f13125`.
The archive is `codex-thread-studio-gnome-ubuntu-26.04-x86_64-6b540c0-fonts.tar.gz`,
102,751,228 bytes, SHA-256
`e1b5be274a18f56f16bf7ff86da3c2a74035e5eada65ade799013cb68760f3f2`.
Its record is the external QA root's
`native-handoff-main-fonts-20261105/HANDOFF-EVALUATION.json`.
The `gnome-native-candidate-20261105-main` alias and
[desktop check](gnome-native-desktop-check.md) select this package. The prior
packages are preserved. The runtime installer dry run passes without modifying
host packages. The remote checkpoint below now qualifies the font correction;
complete remote and physical desktop acceptance remain pending.

## CI process identity and container reaping

At `e874766`, the existing Linux/macOS/Windows PR matrix (`41910748399`) is green.
Native run `41910748394` passes the corrected renderer's 1,029 library tests,
builds and archives the complete package, checks standalone installation and
its Mermaid/document/query APIs, then fails the uncertain-controller recovery
fixture's final `/proc`-presence assertion.

A private PID-1/network namespace reproduces that exact failure with the
qualified gateway: the backend has exited and is state `Z`, adopted by PID 1,
but that minimal init does not reap it. The revised fixture reuses the existing
`ProcessPeer` observer, capturing the live process's parent, exact private script,
executable and start time before closing the gateway. It continues to fail for
a running original process while accepting an exited zombie or a changed PID
identity. Both complete Codex/OpenCode recovery flows pass in the same unreaping
namespace, including one creation, explicit adoption, stale/metadata guards,
restart and OpenCode restriction-failure identity retention. Only six exited
zombie records remain before the fixture explicitly reaps its private children.

The desktop/process boundary suite now has 21 passing tests, including a real
owned child observed alive and then exited while its zombie is deliberately
unreaped. Both Ubuntu CI job containers request Docker's standard
[`--init` process](https://docs.docker.com/reference/cli/docker/container/run/),
so all existing cleanup checks have an orphan reaper as on a GNOME host.
The workflow parses and the modified Python sources pass syntax checks.
Application inputs and the current optimized package are unchanged.

Reproduction/verification records are in the external QA root's
`native-main-c73fdf4-20261105/recovery-pid1-_1kz_4at/REPRODUCED.json` and
`recovery-pid1-yw99_psl/VERIFIED.json`. The actual CI package is also downloaded
through the GitHub connector: artifact `13363322217`, ZIP SHA-256
`f6e24529aae2b75fa200d83af57d6cbeb91abc0d0405c270ea0ff3ac5770f05d`.
Safe extraction checks every one of its 495 manifest files. Its record is
`native-ci-e874766-20261105/DOWNLOADED.json`. Complete corrected remote and
physical desktop acceptance remain pending.

## Portable math fonts and current installer fixture

The downloaded `e874766` CI package passes standalone installation, isolated
Ubuntu library loading via `--help`, installed Wayland UI/recovery, the actual
8.4 MiB report and 32 MiB LF/CRLF documents, and both real Codex/OpenCode CLIs
with local models. Those records live under `native-ci-e874766-20261105`.
They do not qualify its debug math-font relocation: the worker returns text
instead of outlines outside the build machine's Cargo sources. `ratex-katex-fonts`
uses `rust-embed`, whose default debug mode reads its asset directory. Unit tests
in the source cache therefore missed this distribution defect.

The native graph now enables the existing locked `rust-embed` 8.13.0
`debug-embed` feature. Cargo changes only the root dependency entry; no package
versions change and no font loader is forked. Both debug and optimized packages
pass the complete existing math-worker checks with the original checkout/home
and Cargo cache hidden: outlines, resource limits, theme colors, inline metrics,
text/display styles, malformed/oversized inputs and unsafe-link rejection.
All 408 native tests pass (four opt-in ignored), and Rust 1.92 checks every
release target. CI gains a real installed math check in its separate runtime
job, where no compiler cache or build sources exist.

The local workflow-derived API run passes its preceding Router/policy/item
groups, and the remaining font-notice, EPUB and annotation groups pass
separately. The math relocation failure is retained in the first run rather
than reported as a passing full matrix. Records are
`native-ci-e874766-20261105/api-matrix-0uf168lm/RESULT.json` and
`api-matrix-19j2y9oj/RESULT.json`; the new hermetic math checks close that exception.
The stale D-Bus activation fixture is also corrected: it now creates all three
executable siblings, notices and worker metadata, and reuses the checksum tool
before calling the real installer. It reuses the private-runtime helper and
local Gio file handling. Installed private-bus activation and literal-special-
character Desktop Exec fallback pass in `DBUS-ACTIVATION-ISOLATED.log`.

The current optimized candidate passes the full installed UI workflow again,
including language/backend saves, Git, viewer returns and process/event-gap
recovery. Only the frontend and manifest change in each package; matching
gateway and engine bytes are reused. Each installer passes independently and
all 495 package files verify. The optimized manifest is
`88a9cc9fcddcafe2ac50c3fb56b7558c01b9741607afcbe8648e4993b7ff5a7b`;
the debug manifest is
`806aabb6fb6a7d61b486ddbf92e147c758a8178c6338e8d0cdf0a442cf12afb3`.
Exact records, input hashes and retained logs are in
`native-debug-embed-20261105/PORTABILITY-EVALUATION.json`.

The optimized archive is 102,753,327 bytes, named
`codex-thread-studio-gnome-ubuntu-26.04-x86_64-88a9cc9f.tar.gz` after its package
manifest prefix. Its SHA-256 is
`e8616d3d29a38d9ed7fdbee20394f0274262d72317c0684f36432072af7b0b49`.
Extraction verifies all 495 files and their modes. The existing candidate alias
and [desktop guide](gnome-native-desktop-check.md) select this package; earlier
packages remain intact. Fresh corrected remote checks and physical desktop
feedback remain pending. Older optimized evidence is inherited only for its
stated scope, not claimed rerun for this font-only feature change.

## Real installed Codex shared-daemon workflow

The installed optimized native pair now has actual Codex 0.166.0 Wayland
acceptance in `auto` connection mode. A real CLI seeds one private session through
the loopback Responses provider shared with `smoke-codex-shared.py`. The native
client then loads its history, sends two turns, refreshes with an unchanged draft,
closes normally, restarts without replay and sends a third turn. The expected
four model requests retain exact prompts and Unicode replies.

```sh
python3 scripts/smoke-gnome-real-backend.py /path/to/native-bundle --backend codex
python3 scripts/smoke-gnome-real-backend.py /path/to/native-bundle --backend opencode
```

Both providers reuse one installed-bundle, private namespace, GTK accessibility
and ordinary Wayland input driver. The previous `smoke-gnome-real-opencode.py`
command delegates to it for compatibility. Codex needs its complete installed
package, not a relocated ELF alone; the fixture mounts that package read-only
and binds its private home at a short namespace-local path for Unix sockets.
It needs no real credentials, external model or application test hook.

PID/start-time checks verify that closing each window reaps the gateway/proxy
while preserving the same shared daemon. At fixture shutdown, the actual CLI
stops its app-server. Codex 0.166.0 leaves a separate `app-server daemon
pid-update-loop` helper alive in this namespace. Test cleanup accepts only that
exact role under the marked private package directory, checks executable and
start time, and signals through a pidfd. It does not kill the shared daemon when
closing Studio. Unknown roles and reused PIDs are rejected before signaling.
The same guarded cleanup is reused by the original broker/CLI regression.
That command retains its original CLI-only stop behavior on other platforms;
Linux process inspection does not imply a macOS/Windows runtime result.

All 20 ownership/cleanup checks pass, including unmarked/foreign homes, unknown
roles, PID reuse and the non-Linux command path. Original failures are retained:
an isolated ELF could not start the daemon, then the app-server stopped but its
PID-update helper remained. A short home did not remove the latter behavior;
the fixture now handles that helper explicitly. Application sources and the
qualified package remain unchanged. Exact final real-provider and legacy
regression identities are recorded in external
`native-real-codex-20261105/CODEX-EVALUATION.json`. External model configurations,
other CLI versions and physical GNOME interactions remain outside these checks.

Final runs are `real-codex-hgn2mfhy` and `real-opencode-knz_hrbz`. The original
Codex broker/CLI regression and OpenCode adapter mode both pass too. The stricter
shared driver's controller-exit assertion exposed a test-fixture bug after all
OpenCode UI operations had passed: a signal-terminated child has a null
`exitCode` and a populated `signalCode`; the second shutdown waited for an exit
event that had already occurred. The signal-state check is corrected, and both
OpenCode modes now exit normally without timeout killing their controller.

## Real OpenCode with the installed native frontend

The optimized native package now has an opt-in real OpenCode 1.18.31 workflow
on Ubuntu 26.04 Wayland, reusing `smoke-opencode-session.mjs` and its loopback
model. That fixture first exercises the existing web protocol adapter, then
hands its private persisted session to the native client's own gateway/OpenCode
process. Native controls load that history, send two consecutive turns without
manual Stop, display SSE replies, preserve a draft across Refresh sessions,
close normally, restart without replay and send another turn. The expected four
local model requests preserve the exact prompts and model identity.

```sh
python3 scripts/smoke-gnome-real-opencode.py /path/to/native-bundle
```

This requires Node, Python/GI, Mutter, Bubblewrap and a standalone Linux OpenCode
executable in PATH (or `--opencode /path/to/opencode`). These are test tools;
they do not become native application runtime dependencies.

The fixture installs the checksummed bundle under its own prefix and uses the
gateway sibling, not an override or application hooks. It reuses the private
Wayland/input and process-scoped accessibility helpers. Real Node/OpenCode
executables are mounted read-only into its private directory; network/PID
namespaces, a hidden login home and a cleared environment keep real credentials,
profiles and external models out of the test. Only its own D-Bus/AT-SPI configs
disable AppArmor mediation, because the host security control filesystem remains
read-only; no host security policy or session bus is changed.

Original harness failures are retained: private bus and accessibility-bus policy
queries failed on the read-only security filesystem, and the first widget query
incorrectly expected a `push button` rather than GTK4's actual `button` role.
They did not establish an application defect. Both private entry paths now
reject a login profile before writes; 14 shared ownership/cleanup tests passed
at that checkpoint. The shared-driver follow-up above adds Codex coverage.
The existing default OpenCode adapter test also passes after the fixture changes.
The final `real-opencode-ykw6r0f0` run observes both real executable/PID pairs
before each close, then verifies that neither survives it. Exact package,
fixture, default-adapter and negative-trace identities are recorded in external
`native-real-opencode-20261105/OPENCODE-EVALUATION.json`. Application binaries
and the qualified package are unchanged; external-provider configuration, newer
OpenCode versions and physical input behavior are outside this passing scope.
Three ordinary native turns do not prove that every upstream lifecycle bug is fixed.

## Release a Codex session to the CLI

The native Main menu has **Release session to CLI** for a ready, idle Codex
conversation. Active turns, local commands, sending/queued delivery, supervision
and Router controllers prevent release. The action is disabled for OpenCode.
Studio pauses the source queue and sends `thread/unsubscribe`; it never sends
`turn/interrupt`. Conversation content and the in-memory draft remain readable.

The source stays blocked for writing after release, including when selected
again or when its backend reconnects. Errors, unexpected acknowledgments and
connection loss leave release unconfirmed rather than implicitly resuming it.
The normal 35-second RPC timeout also leaves the guard in place. Replies belong
to their original backend, socket generation and release ticket; a late reply
cannot revive a released source or affect another selected conversation.

Use **Refresh sessions** explicitly to reconnect the selected released source
with `thread/resume`. Queued follow-ups remain paused until separately resumed.
Release status, its action and the queue explanation have native language
bindings. The guard is local to this running Studio instance; starting a new
instance follows the normal session-loading workflow.

Run the installed acceptance without touching real profiles or the user's
desktop:

```sh
python3 scripts/smoke-gnome-session-release.py /path/to/native-bundle
python3 scripts/smoke-gnome-session-release.py /path/to/native-bundle --language zh-CN
```

The script uses an owned headless Wayland compositor, ordinary AT-SPI controls
and deterministic provider processes. It checks delayed replies across session
switches, release errors and unknown statuses, actual acknowledgment expiry,
late notifications, explicit reload, durable queues and exact draft/source
retention. It asserts that no model turn or interrupt was sent. Application test
hooks and a gateway override are disabled; the bundle installs to a private
prefix containing spaces and Unicode.

The final debug package passes the installed workflow in English
(`session-release-0cm39mdb`) and Chinese (`session-release-ag_hmerd`), including
the real timeout and late reply. All 397 native tests pass (four opt-in ignored),
and Rust 1.92 checks all release targets. The local candidate is
`target/gnome-native-candidate-20261104-session-release`; its
`SESSION-RELEASE-EVALUATION.json` lives beside the package in the external QA
directory. These are native checkpoint checks; the final optimized distribution
and complete migration acceptance remain outstanding.

## Native JSON queries

The existing structured-file viewer exposes **Query JSON with jq** for JSON,
JSONL and NDJSON. Its formatted Preview, Source and Edit behavior stays in that
viewer. Queries open a read-only saved-file snapshot using the existing native
document actor's open/index/close operations. The jq filter, slurp checkbox,
read-only output, Copy and result pager are GTK controls; each output page is
bounded to 48 KiB. Unsaved edits disable the entry and retire an existing query.
Changing the source retires the old query context. A disconnected query can be
closed and reopened; queries are not silently replayed.

The evaluator, JSON parsing, supervised worker, limits, revision validation and
result cleanup come from the shared MarkNoria Rust service. Its native API alias
preserves authentication, origin and document checks. No system jq executable,
Python process or embedded browser reader is used by this feature. The native
query shell reuses the existing source widgets, highlight admission, theme,
adaptive controls and language bindings, and is reusable for Markdown-table SQL.

Actual JSONL testing also found a shared indexer failure: continuous JSONL or a
large minified value was treated as one indivisible Markdown block. The shared
source-index path now pages JSON without Markdown parsing while preserving exact
bytes, UTF-8 boundaries and line metadata. Markdown continues using its existing
parser and page writer. Both clients benefit, and all 43 vendored reader files
reproduce from the pinned source and combined adapter patch.

Validation commands:

```sh
python3 scripts/smoke-gnome-reader-queries.py /path/to/gateway
python3 scripts/smoke-gnome-reader-query-ui.py /path/to/native-bundle
python3 scripts/smoke-gnome-reader-query-ui.py /path/to/native-bundle --language zh-CN
```

The final debug pair passes installed English (`reader-query-ui-ct_4n_ua`) and
Chinese (`reader-query-ui-7cqbefi9`) workflows, using real controls and an
independent clipboard reader in private Wayland sessions. These cover 1,200-row
JSON projection and paging, query replacement, error retention, source changes,
JSONL slurp, unchanged original files and the exact chat draft. No model turn
is started. GTK 4.22 check nodes without AT-SPI Action use ordinary keyboard
focus traversal; Ctrl+Tab exits the source editor without inserting indentation.

The API check covers permissions, method/origin rejection, stale/cross-document
identities, Unicode result pages, close, slurp, disabled environment access and
termination of an infinite filter. During that filter, an independent source
read completed in about 5 ms in the first successful local run. This is a
focused local service observation, not a UI latency or hardware guarantee.
All 399 native tests, 39 shared reader tests, 272 gateway tests and Rust 1.92
release-target checks pass. The local debug candidate is
`target/gnome-native-candidate-20261104-reader-jq`; its
`READER-JQ-EVALUATION.json` is beside the package in the external QA directory
and retains the startup-timeout observation. The final optimized distribution, fresh-profile
startup qualification and the broader migration audit remain outstanding.

## Native Markdown-table SQL

Both continuous and paged Markdown table toolbars expose **Query table with
SQL**. The saved document's full table, including physical `_line` metadata,
uses the same bounded, read-only Rust SQLite service as the browser reader.
The initial query names every field; users can remove fields or add `WHERE`,
`ORDER BY` and `CASE`. Compact formatting uses the existing Rust SQL formatter.
The GTK query window shares its source editor, adjustable input/result split,
asynchronous transport, result cleanup, theme and language bindings with jq.
The existing native column picker and CSV cell styling provide result-column
visibility, resize and Wrap. Columns, Copy and Wrap stay together on the right.

Result paging does not rebuild the source table or write Markdown. Invalid or
unauthorized statements retain the last successful result. Query windows retire
when that reader replaces its source, becomes dirty or loses its valid gateway
context. Navigation to a separate retained workspace still follows the existing
Back-navigation lifetime. A reproduced GTK crash when resetting from three
result columns to five is fixed by removing old model rows before installing
the incoming schema; GTK binds columns synchronously.

Installed English (`reader-query-ui-fa0tlhyr`) and Chinese
(`reader-query-ui-ov1spvtc`) checks pass on the matched debug package, without
application hooks. They cover 1,200 source rows, numeric sorting/filtering and
`CASE`, result paging, the shared picker, actual row-height changes with Wrap,
independent Wayland clipboard reads, error retention, reset/schema replacement
and source retirement. Original files and the chat draft remain unchanged;
no inference is started. The native API check also covers all 600 filtered
rows, exact source lines, result close, stale/cross-document identities,
authentication/origin/method checks, write/file-access rejection and bounded
recursive SQL execution.

```sh
python3 scripts/smoke-gnome-reader-query-ui.py /path/to/native-bundle --sql
python3 scripts/smoke-gnome-reader-query-ui.py /path/to/native-bundle --sql --language zh-CN
```

The same pair also passes English (`reader-query-ui-hsv4cn1l`) and Chinese
(`reader-query-ui-jn9k_660`) jq regression checks after the shared window changes.
All 400 native tests, 40 shared reader tests, 272 gateway tests and Rust 1.92
release-target checks pass. The debug candidate is
`target/gnome-native-candidate-20261104-reader-sql`, with source/package hashes
and retained failure records in `READER-SQL-EVALUATION.json` beside the package.
The following optimized checkpoint now covers the integrated pair as well.

## Native Favorites source preservation

The audit reproduced an actual source-loss gap in the preceding release:
a 191,747-byte completed response was saved as a 131,111-byte display excerpt.
The native capture now restores the original response from the existing immutable
output snapshot on a bounded Rust worker. It preserves Markdown, Unicode, CRLF
and NUL bytes in the shared Favorites store while keeping the visible preview
bounded. Displayed selections remain selections. Truncation comes from structured
metadata; literal text resembling a truncation marker remains ordinary content.

Historical-page actions now validate their Item against the displayed history
page and retain its backend/Thread/Turn/Item anchors. OpenCode keeps its original
text-part Item ID and parent-user Turn ID. **Also save this question** controls
both explicit Save and Copy; changing it does not write the database. Question
inclusion is optional. An unavailable or oversized question has a visible
explanation and can be omitted while the original response is saved. An oversized
response fails explicitly rather than silently becoming an excerpt.

The authenticated `/studio/native/favorites/limits` read returns the shared
store's existing content, question and request-body limits. The native adapter
does not maintain another limit constant, database or storage schema. Its
source/preview widgets, language bindings, themes, snapshot cache, private
Wayland harness and provider fixtures are reused. NUL is represented visibly
in GTK source/clipboard text; persisted source bytes remain exact.

All 403 native tests, 273 headless gateway tests, Rust 1.92 release-target checks
and the existing default Tauri Linux check pass. Matching debug and optimized
pairs pass installed Codex English and OpenCode Chinese capture checks, plus the
existing bilingual Favorites library regression. The latter covers dirty-state
guards, literal metadata, native export cancellation/failure/success, source
identity, copy and removal. These checks use no application hooks, no gateway
override and no model turns. The old failing case and corrected fixture caption/
part-ID assumptions are retained separately from product failures.

The optimized candidate is `target/gnome-native-candidate-20261104-favorite-source`.
`FAVORITE-SOURCE-EVALUATION.json` beside its external package records exact
source/executable hashes, four installed capture results and two packaged-library
results. The library regression launches the packaged sibling executables;
the capture checks additionally install into private prefixes. The older integrated package
below remains preserved with its own, earlier scope. The following checkpoint
also verifies questions outside the displayed history page.

```sh
python3 scripts/smoke-gnome-favorite-source.py /path/to/native-bundle
python3 scripts/smoke-gnome-favorite-source.py /path/to/native-bundle --backend opencode --language zh-CN
python3 scripts/smoke-gnome-release-favorites.py /path/to/native-bundle
```

## Native Favorites questions across history pages

The audit reproduced a second source-loss case: the response belonged to the
displayed page, but its user question was on the preceding page. Saving silently
omitted the question. Capture now uses the existing immutable question snapshot
when available, then performs a bounded read of its original conversation if
the question is absent or that snapshot is unavailable. The visible page, live
conversation, composer and selected session remain unchanged.

Codex uses the existing authenticated, private conversation-history service and
its full-turn pagination, including the existing legacy read compatibility path.
It never resumes the source thread. OpenCode uses its documented
[single-message read](https://opencode.ai/docs/server/#messages) with the original
parent-user ID and project directory. Only HTTP 404/405 permits the existing
cursor-paged history fallback; a denied or malformed reply remains an explicit
error. Session, user and response-part ownership are checked. The lookup admits
at most 64 pages and 20 seconds, reuses the existing cursor budget and shared
Favorites question limit, and performs projection on the existing Rust worker
pool. An unavailable question retains the existing visible explanation and
optional-question behavior; saving the complete response is still possible.

This reuses the history transport, provider normalization, snapshot cache,
Favorites store/editor and bounded workers. The HTTP fixture formerly local to
Session Map tests is shared with these protocol tests rather than copied.

All 408 native tests pass (four opt-in fixtures ignored), and Rust 1.92 checks
all release targets. The required default-feature Rust workspace passes 430
tests (two opt-in fixtures ignored), including 285 existing GTK3/Tauri gateway
tests. All 753 web tests and the offline npm audit pass; this is not a live
advisory audit. Matching installed debug and optimized packages pass three
split-Turn cases: Codex English, OpenCode Chinese with paged fallback, and
OpenCode English with the direct read. The optimized pair additionally passes
both ordinary capture regressions. Actual SQLite and an independent Wayland
clipboard reader verify exact source/question content, original anchors and
unchanged drafts/files; no model turn or implicit resume is sent. These are
private deterministic providers, not a real-provider compatibility guarantee.

```sh
python3 scripts/smoke-gnome-favorite-source.py /path/to/native-bundle --split-turn
python3 scripts/smoke-gnome-favorite-source.py /path/to/native-bundle --split-turn --backend opencode --language zh-CN
python3 scripts/smoke-gnome-favorite-source.py /path/to/native-bundle --split-turn --backend opencode --direct-question
```

The optimized candidate is
`target/gnome-native-candidate-20261104-favorite-question`.
`QUESTION-LOOKUP-EVALUATION.json` beside its external package records hashes,
the earlier failing capture and exact acceptance scope. Older packages and the
default installation are preserved. Full requirement review, remote CI and
physical desktop/provider checks remain separate gates.

The native binary also passes dependency loading and CLI help against the
previously prepared clean Ubuntu 26.04 runtime, with no host system/home, source
checkout, network or display mounted. The standalone installer passes checksum,
update/reinstall, unusual-prefix and unrelated-tool preservation checks. These
do not constitute a fresh GNOME login. The first default-workspace link exposed
missing runtime targets in the private GTK3 SDK; official Ubuntu runtime archives
were extracted there before the successful repeat, without installing host
packages or changing the native GTK4 dependency graph.

## Optimized integrated release checkpoint

The local candidate is `target/gnome-native-candidate-20261104-integrated-release`.
Its native client and gateway are both optimized builds of the integrated
sources at `3cf1427`, including session release, jq and Markdown-table SQL.
Application UI remains GTK4/libadwaita; both query evaluators and result stores
are the existing shared Rust services. No separate MarkNoria checkout is needed.

Ten sequential checks pass on Ubuntu 26.04.1, GTK 4.22.4, libadwaita 1.9.1 and
Mutter 50.1, using owned headless Wayland desktops without X11:

- Standalone installation, immutable update/reinstall, executable/notices and
  checksum validation, corruption rejection and unrelated-tool preservation.
- Authenticated jq/SQL APIs and source responsiveness; installed SQL and jq in
  English and Chinese, retaining original files and the exact chat draft.
- Installed native core workflows with live language/backend settings, Git
  Review, file portals, Preview/Source/Edit, undo/redo/save, viewer returns,
  images, PDF, EPUB, passive HTML and all four diagram/math inspectors at 400%.
- The actual 8.4 MiB report plus generated 32 MiB LF/CRLF tables: bounded source
  windows, exact outline lines, distant context, table paging/column filtering,
  explicit/page-change editing saves and original-report preservation.
- English and Chinese session release, including real acknowledgment expiry,
  late acknowledgments/notifications and explicit reload without model turns
  or interrupts.

These installed checks use fake providers and no application test hooks or
gateway override. Earlier real-CLI/mock-provider transport acceptance remains
separately recorded. The four fresh-profile query launches reach conversation
readiness in 4.07, 2.88, 2.62 and 2.87 seconds. OS disk caches were not flushed;
these observations do not explain the preceding debug timeout or guarantee
startup latency on another machine.

The large-reader run observes no WebKit content process. Its peak native RSS is
about 370 MiB and gateway RSS about 31 MiB over all three documents. Source
windows stay below 128 KiB. The report opens in about 3.5 seconds and generated
files in 0.6–0.7 seconds in this fixture. Outline measurements include keyboard
focus/traversal, AT-SPI polls and opening/closing the pane; they are not isolated
single-click or parser timings.

`NATIVE-INTEGRATED-RELEASE-EVALUATION.json` beside the external package records
the exact installed executable/source hashes, runtime versions, ten check
results and retained logs. This checkpoint also retains 400 passing native
tests, 272 gateway tests, 40 shared reader tests, Rust 1.92 release-target
checking and the reproducible 43-file vendoring check. It does not claim a
fresh-machine install, physical IME/Orca/fractional-scaling acceptance or remote
CI. GitHub credentials still lack `workflow` permission, so the new workflow
and feature branch have not been published. The default user installation is
unchanged, and the full migration goal remains active for the final parity and
compatibility review.

## Current main integration

The native branch integrates main through `38e27e0`, retaining shared
Codex-daemon transport, reader query services and the upstream dependency fixes.
Native text reads now use an authenticated raw-source endpoint, so the browser's
new JSON reader selection cannot replace the native Preview/Source/Edit reply
with an embedded-reader URL. Native EPUB decoding handles fallible ZIP names;
Calamine 0.38 supplies ZIP 9 support for XLSX without the older ZIP dependency.
The native parser minimum is 0.13.6 and its newer Tokio remains retained.

Fresh checks pass: 272 normal gateway tests (two opt-in tests now ignored by
default), 38 MarkNoria tests, 100 shared Markdown model tests, 110 tests with
syntax/structured features, five SVG-resource tests, 395 native tests and 753
web tests. The separate real CLI opt-in also passes against Codex 0.166.0 with
two clients, native private history reads, local mock model replies, CLI turns
and private-daemon restart. Its harness now compiles inside the actual gateway
test crate rather than omitting native routing dependencies. No real user
session or external model is used.

Rust 1.92 checks, the default Tauri Linux check and installed debug language,
viewer/backend and both-provider navigation workflows pass. All 43 pinned
MarkNoria library/reader/provenance files reproduce from the combined embedding
and query patches without modifying the separate MarkNoria checkout. Exact
current JavaScript dependencies were installed under `/media`; the previous
dependency tree is preserved.

The optimized integrated checkpoint above now refreshes acceptance for this
integration, including native query and session-release controls. Older
status/inspector packages predate this merge. Remote publishing still requires
suitable workflow permission; no remote branch or CI is claimed.

## Navigation timing follow-up

Actual private Wayland wheel input now has a component-level regression fixture
that imports the production coordinator. Three gestures stop its pending work
after one probe and do not snap back when a delayed target becomes available.
The positive control exposed a separate stale-allocation bug: tick callbacks
run before layout, so a changed adjustment could be combined with old bounds.
Waiting one layout cycle after an offset change fixes the reproduced 457 px
misalignment; the target now settles at 16 px. The twelve-frame limit, reset,
source-generation and wheel cancellation guards are preserved.

All 395 native tests, Rust 1.92 release-target checks and the debug build pass.
Installed `turn-navigation-n4ft2ro2` verifies real turn controls, keyboard jumps,
literal prompts and source/draft retention. Installed Codex and OpenCode scope
checks each cover three history pages, context switches and retained data;
Codex additionally covers live/historical streaming and late-reply rejection.
These tests use fake providers and no application hooks. The wheel fixture is
component scope, not a replacement for installed application acceptance.

The previous optimized status/inspector candidate predates this small fix.
Optimized acceptance must be refreshed after integrating the thirteen newer
commits found on remote `main` (`38e27e0`), including shared Codex-daemon support
and reader/dependency fixes. The remote fetch changed no worktree files.

## Status, permissions and inspector follow-up

The latest native tests pass: **395 passed, four opt-in ignored**. The debug
package passes installed `release-ui-rwaml606` without application hooks or a
gateway override. It covers both-language command filtering, translated status
fields with literal backend/session/project identities, Full access cancellation
without changing inherited permissions, and diagram zoom/fit. Existing history,
comparison, images, file portals, source saves and draft retention pass in the
same run. No web-content process is started for these native operations.

Two earlier fixture attempts are retained: `status` also matches the MCP
description, so the final check uses `/status` and waits for its filtered result
before Enter. These failures do not establish a product command-dispatch defect.
Rust 1.92 release-target checks and the optimized build pass. Optimized installed
`release-ui-btd85gzz` passes the expanded language/viewer/backend workflow,
including PDF, EPUB, structured and passive HTML saves, animation, original
image handoff, source search/edit/reload and connection diagnostics. The local
candidate is `target/gnome-native-candidate-20261104-status-inspector`; private
`native-status-inspector-20261104/STATUS-INSPECTOR-EVALUATION.json` retains exact
source, binary and installed-package identities. The previous optimized
reader-controls candidate and default installation are preserved.

The shared-gateway review covers preserved default Tauri builds and Linux-only
native dependencies, authenticated routes, bounded workspace/Map work, optional
revision checks for legacy clients, private history-reply correlation and shared
annotation/source preservation. Commit `5342ff9` records the migration on
`feat/ubuntu-26-04-gnome-native`. Publishing that branch is blocked: SSH key
authentication failed, the GitHub CLI OAuth credential lacks `workflow` scope,
and the connector returned 403 when creating the branch reference. No remote
branch or CI run is claimed. This is not physical GNOME/IME/Orca/real-provider
acceptance. Remaining
work includes the renderer/release audit and explicit wheel interruption while a
navigation alignment is pending. The whole-application goal remains active.

## Latest qualified reader/search/terminal checkpoint

Tables, EPUB, conversation search and Terminal now have explicit interface
bindings, preserving literal queries/results, source names/snippets and shell
text. Adaptive UI choices retain wrapped popups/selected markers and raw values;
context distinguishes delimiter Tab and EPUB Pages. SQL/search controls have
accessible names and the reading-menu name stays stable while open. A reproduced
EPUB relayout bug is fixed: background controls no longer overwrite an unsubmitted
section number.

All 395 native tests pass (four opt-in ignored), with Rust 1.92 checks. Matched
packages pass 20 layout cases and full installed `control-language-khtxuxvz` without application
hooks or gateway overrides: SQL/results and trailing-space filtered search survive
language changes, real terminal input keeps its shell PID, and EPUB section 2,
paged layout, edited section input and both-language book search are preserved.
Expanded viewer/backend/connection/language and Router unread checks also pass.

The local candidate is `target/gnome-native-candidate-20261104-reader-controls`,
with private `native-reader-controls-language-20261104/READER-CONTROLS-EVALUATION.json`.
Gateway/web/Tauri checks are inherited after unchanged input and gateway-binary
verification. Previous candidates and the default installation remain. Remaining
work is the status/inspector and final control audit, source review/commit, explicit
wheel interruption, renderer/release audit and separately documented physical
GNOME/IME/Orca/real-provider acceptance. The whole-application goal remains active.

See [reader/search/terminal language](gnome-native.md#native-reader-search-and-terminal-language-controls).

## Previous qualified session/image language checkpoint

New session and image controls now follow language changes, including actual
file-portal titles/filter and accessible project-entry naming. User paths, image
names and alt text remain literal; zoom, source identity and draft state survive.
All 395 native tests pass (four opt-in ignored), with Rust 1.92 release-target
checks. Matched packages pass 20 layout cases, installed expanded language/viewer
`release-ui-1x2blan9` and installed Router unread acceptance. The six localized portal
cancellations preserve the existing image, proposed save name and project path.
Existing real image export, native source picker, viewer returns and editing
checks pass in the same optimized workflow, without application hooks or a
gateway override.

The local optimized candidate is
`target/gnome-native-candidate-20261104-session-image-language`, with private
`native-session-image-language-20261104/SESSION-IMAGE-EVALUATION.json`. Gateway,
existing frontend and Tauri checks are inherited only after their unchanged input
and gateway binary verification. Previous candidates/default installation remain.
Next are the specific language gaps above and the remaining compatibility/release
and wheel-interruption audit; physical GNOME/IME/Orca/real-provider checks remain
separately documented. The whole-application goal stays active.

See [session and image language](gnome-native.md#native-session-and-image-language-controls).

## Previous qualified Router unread checkpoint

Router prompt rows now show owned unread-response indicators for the actual page.
Updates preserve bound buttons, geometry and focus; accessible names/tooltips
follow live language changes while source questions stay literal. Native read
receipts still require the actual response end and existing ownership/dwell guards.
Ordinary sources and read-only browser history do not inherit native unread cues.

All **395 native tests** pass (four opt-in ignored), plus Rust 1.92 all-release-target
checks. Matched debug/release packages pass 20 layout cases, installed unread
controls, prompt navigation, both providers' paged/source workflows and core/live
language controls. Installed `router-unread-zt1qx5at` uses a real private-prefix installation,
sibling gateway and no application hooks, verifies actual question overlap versus
response-end read receipts, both Router pages, source restoration, untouched browser
records/foreign-controller state and preserved drafts without inference.

The local optimized candidate is
`target/gnome-native-candidate-20261104-router-unread`, with private
`native-router-unread-qualified-20261104/UNREAD-EVALUATION.json`. Gateway/web and
existing Tauri checks are inherited only after unchanged source/input and gateway
binary verification. Earlier candidates and the default installation remain.
Remaining work is the specific language gaps above, the control/renderer and
release audit, explicit wheel-interruption timing and separately documented
physical GNOME/IME/Orca/real-provider acceptance. The full goal is active.

See [Router unread cues](gnome-native.md#native-router-unread-turn-cues).

## Previous qualified turn-navigation checkpoint

The compact Turn navigation control now has named virtualized prompt buttons,
Rust-coalesced previews and mapped-row current feedback over the displayed page.
First/middle/last jumps align the prompt into view, preserve literal source text
and drafts, and retire stale actions across source/page changes. Both Codex and
OpenCode pass three history pages, Newer/Live and source/draft restoration.
Codex additionally passes live updates while reading older history, actual reading
position during a live delta and a delayed old-source reply after switching away.

All **395 native tests** pass (four opt-in ignored), with Rust 1.92 release-target
checking and the existing Tauri Linux check. Gateway source and both binaries
match the Continue checkpoint; its **264 gateway tests** and **749 web tests**
are inherited rather than rerun. Matched debug/release packages pass 20 layout
cases and installed prompt navigation, both provider scopes, Continue, core/live
language controls and Session Map. Navigation/scope/Map use actual private-prefix
installations without application hooks or a gateway override. Continue deliberately
uses the private Ollama proxy. No real provider/default installation is touched.

At 640 px, normal and large-type popup captures were inspected independently of
the parent window. This exposed popovers retaining the default font while the
window used the configured interface size. The shared typography selector now
includes GTK popovers; heading height grows from 18 to 24 px and prompt labels
from 22 to 29 px. Both layouts pass the same navigation/draft checks. Passive
capture hooks are used only in those separate debug runs.

The local optimized candidate is
`target/gnome-native-candidate-20261104-turn-navigation`. Private
`native-turn-navigation-qualified-20261104/NAVIGATION-EVALUATION.json` retains
source/package/evidence identities and earlier failures. Previous candidates stay
available. Remaining work is Router unread presentation, the control/compatibility
and release audit, and separately recorded physical GNOME/IME/Orca and real-provider
acceptance. Explicit wheel-interruption timing has not been claimed by these tests.
The full goal remains active.

See [native turn navigation](gnome-native.md#native-turn-navigation).

## Previous qualified composer Continue and message-flow checkpoint

Settings → Sessions now offers the shared one/two/three-message queue depth and
Continue behavior. Continue generates a session-model or local Ollama draft, or
explicitly sends a short continuation when Quick send is selected. Drafts require
an empty composer and a verified idle source. Cancellation, typing, source/model
changes and stale results cannot overwrite or send a user's draft. Lowering the
queue limit preserves messages already queued; conflicting settings remain
unsaved until reloaded. Ctrl+Shift+Enter is scoped to the composer.

All **394 native tests**, **264 gateway tests** and **749 existing frontend tests**
pass (four native and one gateway opt-in tests ignored). Rust 1.92 all-release-target
checking and the existing Tauri Linux check pass. Matched debug/release packages
pass translation regression, 20 layout cases and installed core/language controls.
Installed `continuation-xrrrdwpo` exercises actual GTK controls with private
Codex/OpenCode providers and a local Ollama proxy, without application hooks.
It deliberately uses a gateway override for that proxy. Utility cleanup,
model/effort/Fast preservation, cancelled creation, held HTTP replies, settings
conflicts, shortcut scope and unchanged source conversations are verified.

The layout regression also exposed continuous Markdown inheriting the interface
font. Restoring the shared content-style class gives the configured 24 px body
and scaled bold heading; the pre-fix measurement was 20 px. Mapped normal and
large-type captures were inspected. Optimized binaries are available at
`target/gnome-native-candidate-20261104-composer-continue`; private
`native-composer-continue-font-20261104/CONTINUATION-EVALUATION.json` retains source,
package and validation identities. Earlier candidates/default installation remain
unchanged. Turn navigation, the final compatibility/release audit and separately
recorded physical GNOME/IME/Orca and real-provider checks remain. The goal is active.

See [composer Continue and message flow](gnome-native.md#native-composer-continue-and-message-flow).

## Previous native language and HTML-menu checkpoint

Router captions, search/count/unread phases, toolbar hints and sidebar
activity/pin prefixes now change language live. Session titles such as
`Search results {count}`, source text, query spaces, selections and composer
drafts remain literal. Installed `router-archive-ok524weu` verifies the controls,
Chinese/English switching, unchanged browser records and draft restoration.

Passive HTML uses the shared named GTK action-row popup for Copy, Select all and
Translate. Menu and Shift+F10 work; Copy uses WebKit's original selection and an
independent Wayland clipboard reader verifies the result. Actual assistive-client
activation runs one private translation utility and verifies exact cleanup.
Retiring/hiding a reader closes its popup and rejects stale actions. A real
right-click regression exposed surface coordinates being used as a widget-local
anchor; the shared coordinate adapter now applies the native surface transform
and widget conversion. `translation-mpgf7nc6` verifies the exact local anchor,
translation/comments, source bytes, scoped selection and utility cleanup.

All **393 native tests** pass (four opt-in ignored), along with Rust 1.92 release
target checks. Gateway source and both binary hashes match the preceding archive
checkpoint, whose **260 passing gateway tests** are inherited rather than rerun.
Matched native debug/release packages pass passive HTML and Map workflows.
Optimized `html-menu-0x4ed2sp`, `release-map-af5hp8ia` and `release-ui-jq9v9uie`
verify installed menu actions, keyboard navigation/dialog focus and language/core
reader controls without application hooks or a gateway override. Installer
`bundle-install-py6rhyma` passes independent installation, unchanged unrelated
tools, repeat/update retention and checksum rejection. CLI startup also passes
in the read-only extracted Ubuntu 26.04 runtime without host system files,
checkout, display, network or backend; this is not a configured fresh desktop.

The local optimized candidate is
`target/gnome-native-candidate-20261104-native-menus`. Private
`native-language-html-menu-pointer-20261104/MENU-EVALUATION.json` retains source,
package and evidence hashes, inspected earlier language/translation captures and
the invalid-setting and pre-fix pointer probes. Previous candidates and the
default installation remain unchanged. The full goal stays active: message-flow
settings/Continue, turn navigation and the final compatibility/release audit
remain; physical GNOME/IME/Orca and real-provider checks are separately recorded.

See [native language and HTML menus](gnome-native.md#native-router-language-and-html-menus).

## Previous browser Router history checkpoint

The archive reader uses the original `router_dispatches` rows and never imports
old entries as native delivery intents. Indexed 20-record pages return metadata
only, without provider startup or recovery. Stable identities include the row and
controller/turn key; receipt checks reject records changed during source reads.
Native mirror filtering requires both the native ID and its actual mirror key,
so unrelated records and orphans stay visible. Search uses decoded metadata
strings, with significant spaces and a two-second read-only snapshot budget.

Opening a page loads source previews through two bounded readers. Original
controller questions and accepted target questions remain distinct; reply parts
retain actual backend/thread/project/turn/item identities. Codex uses older turn
pages; OpenCode retains its directory and opaque cursor across message pages,
including replies split across pages and structured output. Foreign source parts,
repeated cursors and malformed metadata cannot manufacture response anchors.
Previews walk at most 64 pages and allow 15 seconds each for original/source
reads; clipped or unavailable previews direct the user to the source conversation.
Search covers saved routing metadata, not provider replies fetched for display.
Saved delivery status remains historical and opening the archive does not claim,
monitor, resume or send an old delivery. Archive rows do not enter supervision
admission, automatic queue gates or read-acknowledgement writes.

All **393 native tests** (four opt-in ignored) and **260 headless gateway tests**
(one opt-in ignored) pass. Private `router-archive-ad2vc19m` exercises 55 browser
records plus a native mirror, metadata-only paging/search, Codex/OpenCode source
reads, actual GTK selection/search/return, preserved drafts and unchanged records.
It uses AT-SPI/owned Wayland input without application hooks. Source previews
retain the actual accepted question even when the old recorded forwarded prompt
differs. Rust 1.92 and the existing Tauri Linux check pass.

Matched optimized binaries are packaged. Installed `router-archive-s7zop9eg`
passes the same source/selector/search workflow without application hooks or a
gateway override. Packaged `router-archive-kqq25z3m` adds passive mapped screenshots,
which were inspected separately. Router execution `router-runtime-9vxlhwj9`,
supervision restart `supervision-ui-8fj2ptmd` and all requested existing installed
workflow groups (`release-ui-2wztnlcj`) pass against the same matched package.
The local optimized candidate is `target/gnome-native-candidate-20261104-router-archive`;
private `native-router-archive-20261104/ARCHIVE-EVALUATION.json` retains source,
package, evidence and failed-probe hashes. The previous candidate/default
installation remain unchanged.

See [browser Router history](gnome-native.md#native-browser-router-history).
The newer language/menu checkpoint above supersedes this checkpoint's owned
caption/sidebar and HTML-menu gaps. The full migration remains active.

## Previous supervision restart and installed-controls checkpoint

An indexed metadata-only lookup now resolves a source's Router/controller before
supervision starts, including when opening the target directly after restart.
Pending discovery briefly gates Router queues; the resolved source/controller
remain held through evaluation and handoff. Stop during discovery retains the
gate until the actual parent is known. The lookup does not start providers,
recover jobs, load full replies or wait for a Map update. Unknown/mismatched
ownership fails rather than guessing. Terminal menu status is scoped to its
actual turn and connection generation.

All **392 native tests** (four opt-in ignored) and **257 headless gateway tests**
(one opt-in ignored) pass. Rust 1.92 and the existing Linux Tauri build check pass.
Matched optimized native/gateway binaries are built. The self-contained debug
bundle passes ordinary supervision, cold target-side opt-in, broad controls and
both Map GUI regressions. The cold fixture proves that no hidden Router reply
projection is loaded while resolving its controller queue.

Installed `release-supervision-t18zqm1l` drives the optimized application through
AT-SPI and owned Wayland input, without application hooks or a gateway override.
It verifies explicit opt-in, visible progress, authoritative evaluator output,
exact continuation, held/released queues, preserved draft, durable Router handoff,
current-turn status and Stop without restarting evaluation or the paused queue.
Four source turns and two owned evaluator cleanups are checked against the
private provider ledger. Installed `release-ui-cdq9n57e` also passes the existing
diagram, language, backend, Git, viewer, process-recovery and event-gap groups
against this same package. All providers and profiles remain private fixtures.

The local optimized candidate is
`target/gnome-native-candidate-20261104-supervision`. Its private
`native-supervision-scope-20261104/SCOPE-EVALUATION.json` record retains source,
package and evidence hashes. The normal installation remains unchanged.

See [restart and installed supervision](gnome-native.md#native-supervision-restart-and-installed-controls).
The full goal remains active: old browser Router history, the remaining parity
and control audit, and final distribution/desktop acceptance still need work.

## Previous composer/Router language checkpoint

The composer's tooltip and accessible instruction now follow language settings.
The Router target dialog, automatic-routing choice, search hint, result counts,
paging/refresh controls and error wrappers do too. Explicit target names/keys/paths,
search text, model options and drafts retain their literal values. Switching
between automatic and explicit targets retires the old interface binding.

Packaged `router-ui-r2umt2ul` passes three launches with routing, Stop, both-provider
sources, favorites, restart without replay, history and live locale changes on a
50-result picker page and explicit/automatic target transitions. History
`history-pages-ui-tv80y6fd` and broad controls `run-24l2katt` pass. Installed
`release-ui-gxvr3dbu` checks the actual composer accessible name in Chinese and
English, preserved draft contents and every existing optional workflow group,
without application hooks. All 330 native tests, 749 web tests and Rust 1.92 checks
pass; the gateway and existing clients are unchanged.

The candidate is `target/gnome-native-candidate-20261104-router-language`; private
`native-router-language-20261104/ROUTER-LANGUAGE-EVALUATION.json` and `BUILD.json`
retain source, package and evidence hashes. At that checkpoint the fuller parity
audit found no native turn-supervision runtime or controls. Backend integration
has since advanced as described above; completing the native workflow remains
the next feature priority. HTML-menu/owned-control and final
acceptance work remain. See
[composer/Router language](gnome-native.md#native-composer-and-router-language).

## Previous history/transcript language checkpoint

Older/Newer/Live, history counts/status/details and tooltips now follow the chosen
language. Copy/excerpt/full-output/favorite actions, routed-session tooltips, table
wrapping, the Sessions heading and several composer tooltips use the shared
explicit bindings. Provider diagnostics and identifiers remain literal values;
changing language changes no action identity, snapshot, provider request or cache.

Packaged history runs `history-pages-ui-3rm0b8bu` and `history-pages-ui-whp57j1i`
cover preferred/compatibility Codex pages, legacy fallback, OpenCode parts/cursors,
live Chinese/English changes, selected text, reading anchors, preserved drafts,
loading/error notices and stale-reply/backend isolation. Activity and 6.1 MB output
regressions and broad controls `run-r5q3iv2h` pass. Installed `release-ui-l1zu35n_`
opens history by its real shortcut, switches language in Settings, verifies counts
against the private provider ledger, checks translated Copy/favorite controls and
returns to Live. Every existing installed optional workflow group passes without
application hooks. All 330 native tests, 749 web tests and Rust 1.92 checks pass.

The candidate is `target/gnome-native-candidate-20261104-history-language`; its private
`native-history-language-20261104/HISTORY-LANGUAGE-EVALUATION.json` record retains
source/package/evidence hashes and failed fixture attempts. The gateway and existing
clients remain unchanged. This closes the identified history/header-label gap;
remaining owned controls, HTML menu accessibility, compatibility and release
acceptance keep the full migration active. See
[history/transcript language](gnome-native.md#native-history-and-transcript-language).

## Previous activity-inspection checkpoint

Activity headers expose **Inspect activity snapshot**, using the shared paged
native output viewer. Rust preserves tool arguments/errors/status, command arrays,
file-change kinds and future metadata; visible reasoning falls back to content
when the summary is empty. OpenCode retains its original tool part and server IDs.
Plan notifications replace one stable row per turn without deciding session idle.
Snapshots remain immutable; reinspection after a complete provider update opens
its newer revision. Output-viewer controls and summaries follow live language changes.

Packaged `activity-mmquojza` (Codex) and `activity-hxm2x976` (OpenCode) pass actual
inspect controls, metadata-only updates, paging/search/export, exact Copy and
preserved drafts/lifecycle. No WebKit content process starts. The 6.1 MB real-report
output regression `outputs-ui-jhqq1q_6`, real failed exports `write-failures-ucznyigt`
and broad controls `run-ludyucbr` pass. Installed `release-ui-ndnqt5wt` verifies the
inspector and exact clipboard content through AT-SPI, without application hooks,
alongside every existing diagram/language/backend/Git/viewer/recovery group.
All 330 native tests (four opt-in ignored), 749 web tests and Rust 1.92 checking pass.

The local candidate is `target/gnome-native-candidate-20261104-activity`; its private
`native-activity-final-20261104/ACTIVITY-EVALUATION.json` record and `BUILD.json`
retain source, package and evidence hashes. Gateway/runtimes and 853 existing-client
source files are unchanged from the preceding checkpoint. Full details and limits
are in [activity inspection](gnome-native.md#native-activity-inspection).
The goal remains active; the control/compatibility audit and final acceptance remain.

## Previous connection-diagnostics checkpoint

Connections & accounts is available from the application menu and the Backends
settings page. Backend rows show actual session-event connection state; expandable
details show executable, protocol, transport, execution environment, host platform
and any reported backend version or health result. Health/metadata does not imply
that a session event stream is connected. Configuration location/errors and the
native/gateway versions are included. Live status updates need no metadata polling;
Open/Refresh performs bounded Rust reads over existing authenticated endpoints.

Packaged private Wayland `connections-t9ibj44b` passes real controls, literal markup-like
names/arguments, two independently connected event streams, partial health failure
and recovery, live Chinese labels, closed-dialog replies and an actual gateway
parent-pipe stop/reconnect. The executable canary remains unstarted; original
files and unsent drafts are unchanged, all owned processes exit, and no WebKit
content process starts. Screenshots were inspected and the layout puts backend
status first. Rust tests verify four-request admission, stable registry order,
known endpoint paths, cancellation, rejected health metadata and Unicode limits.
All 323 native tests, 749 web tests and Rust 1.92 release-target checking pass.
Complete native control run `run-g2rxfdae` and both-provider session-information
regressions pass. Installed release `release-ui-4soueiio` opens diagnostics from
the actual Settings row without application hooks and passes every existing
diagram, language, backend, Git, viewer, HTTPS image and recovery group.
The candidate is `target/gnome-native-candidate-20261104-connections`; its private
`native-connections-final-20261104/CONNECTIONS-EVALUATION.json` record retains
source, evidence and package hashes. Gateway, runtimes and existing-client sources
remain unchanged. The migration remains active; activity-detail preservation and
the control/compatibility audits remain next.

## Previous session-information checkpoint

The application menu's Session information dialog displays provider metadata and
the original opening question, including questions outside the loaded history
tail. Opening questions and Router responsibilities support explicit conflict-checked
Save, Copy, Reload and dirty-close choices. The editor retains fields after a
conflict and requires Reload; HTTP status, rather than diagnostic text, determines
conflict handling. Unknown opening-capture fields survive narrow updates.

Generate with AI adds an ordinary turn to the selected session using its current
model, effort, Fast and access options. It preserves the chat draft and only fills
the responsibility field; saving remains explicit. Stop targets the identified
generation. OpenCode uses its session-level activity marker, checks the latest
server-owned user message before aborting, and rejects a newer message. Its API
cannot make that read and session-level abort atomic. Source/session/connection
changes freeze the editor without discarding edits. Router controllers do not
automatically capture their internal coordination prompt as a user's opening question.

Packaged private Wayland runs `session-info-hjunnzcs` (Codex) and `session-info-t08z2_ci`
(OpenCode) pass actual dialog/button, clipboard, save/reopen, two-editor conflict,
Reload Cancel/Discard, generation/Stop, stale-editor and live Chinese-label checks.
Screenshots were inspected. Original files and unsent drafts remain unchanged;
owned processes exit, and no WebKit content process starts. All 320 native tests,
250 gateway tests, 749 web tests, Rust 1.92 release-target checking and the original
Linux Tauri check pass. The complete native control run `run-c4limv0f` also passes,
including Router role metadata/conflicts. Matched installed release run
`release-ui-ynznn4wn` passes all existing diagram, language, backend, Git, viewer,
remote-image and recovery groups without application hooks. The source/package
record is `native-session-info-final-20261103/SESSION-INFO-EVALUATION.json` in the
private QA directory. The candidate is available at
`target/gnome-native-candidate-20261103-session-info-final`; existing installations
were not replaced. The wider migration remains active.
See [session-information details](gnome-native.md#native-session-information).

## Previous session-resource checkpoint

The native Resources workspace indexes the latest turn's user, assistant and plan
text on the bounded Rust worker pool. The shared SIMD-enabled Markdown parser
handles explicit/reference links and images; plain URLs and path references are
also indexed. Fenced commands/tool output and older turns are excluded. Search,
All/Web/Files/Code filters, occurrence selection, Copy, read-only source-message
navigation and the existing shared favorite editor are connected to real controls.
File/media opening retains project/shared-folder authorization. Folder opening
expands the existing Files tree rather than granting a new root. Viewer Close
returns to Resources; session changes restore that session's search/filter state.

All 316 native tests and Rust 1.92 release-target checks pass. Packaged private
Wayland `session-resources-o43uqukw` verifies the actions above, explicit refresh,
decoded filename navigation, automatic refresh after shared-folder Save, blocked
paths, stale-response rejection, live Chinese labels, unchanged chat/draft
and original-file hashes, and owned-process cleanup. Painted screenshots were
inspected. Limits are explicit: 1 MiB per narrative item, 4 MiB per turn, 100
references per item and 2,000 per index. Truncation is shown in the footer.
The matching optimized installed `release-ui-s06679tl` passes every existing
diagram, language, backend, Git, viewer, portal, remote-image and recovery group,
without application hooks or a continuous-reader override. Gateway, renderer and
runtime bytes remain unchanged from the distribution candidate.
See [session-resource validation](gnome-native.md#native-session-resources).
The wider migration remains active; connection/activity audits and final release
acceptance still require work.

## Previous distribution checkpoint

The native bundle now carries its runtime dependency installer, standalone
application installer, README and complete checksums. Installation needs neither
a source checkout nor Python. Versioned private siblings prevent updates from
mixing a running frontend with new engines, and avoid overwriting unrelated
`d2`/Java/PDF tools. Private-prefix tests verify reinstall/update, original bundle
integrity, corrupt-bundle rejection and desktop-entry validity.

Installed `release-ui-z2x7d1fa` passes all existing workflow groups from the new
layout. Current compatibility checks pass 725 web tests, 247 gateway tests,
36 indexer tests, 110 native Markdown model tests and five SVG tests; the original
Tauri desktop path also type-checks with the isolated GTK3 SDK. The optimized
native/gateway/renderer executables are unchanged from the preceding candidate.
WebKitGTK's library is now explicitly listed as a startup dependency; its content
processes remain lazy. CI gains a separate runtime-only Ubuntu 26.04 install/link
job; remote CI has not yet run. Full migration remains active because the session
tools listed above are still required.

## Previous default-reader checkpoint

Normal launches now use continuous native Markdown Preview, including both
comparison panes. Cross-block selection, projected Copy/primary/drag, comments,
translation, paging and embedded table/diagram/image controls retain the shared
Rust preparation and bounded snapshot APIs. No renderer environment setting is
needed. The older block adapter remains an explicit diagnostic option.

Installed `release-ui-75buj_b3` verifies the default text surface and exact full
cross-block/formula Copy without a renderer override or application hooks. All
existing language, comparison, Git, viewer, diagram, portal, artwork and recovery
groups pass. Installed `release-large-s7w4g8jh` verifies the real 6,065,514-byte
report and generated 32 MiB LF/CRLF files through normal controls: exact outline
lines, bounded Source/Edit, explicit saves and undo, table paging and columns.
Its outline check uses native keyboard model navigation, allowing GTK to realize
offscreen rows; visible accessibility-child indexes are not treated as model IDs.

All 312 native tests, Rust 1.92 release targets, input/accessibility, rich-paragraph,
translation, retained-workspace and actual-report checks pass. Existing label
geometry and block-model A/B probes explicitly use their diagnostic adapter;
normal-reader acceptance uses installed controls and the continuous pipeline.
See [default-reader validation](gnome-native.md#default-native-markdown-reader).
The full-application compatibility/release audit remains active.

## Previous retained-reader transfer checkpoint

Returning from another workspace pane no longer permanently cancels the retained
document's indexed-table selection. Immutable document validity and each visible
period now have separate cancellation scopes. Hiding cancels old reads/offers and
releases busy state; returning creates a fresh scope without rebuilding the view.
Old completions cannot publish or clear a new request, and old drag offers remain
invalid even when the same view and selection return.

Packaged `workspace-navigation-wdf9ipu7` exercises real image/table/source/PDF/EPUB
dispatch and Close controls, verifies the same TextView and complete 70-row Copy
and primary text after returns, and deliberately holds Copy/comment table replies
across remapping. The ordinary-reader counterpart `workspace-navigation-o9fqpver`
also passes. Private source files retain their hashes and owned processes exit.

All 312 native tests, Rust 1.92 release-target checks, packaged input/accessibility,
rich text, translation including the 32 MiB table, the real 6 MB report and optimized
installed `release-ui-ks9xznsx` pass. The separate
`native-workspace-selection-20261103` candidate changes only the native executable
in the 492-file package; dependency inputs, gateway and renderer retain their
preceding identities. See [retained-reader validation](gnome-native.md#continuous-reader-workspace-return-and-transfer-lifetime).
Continuous Preview remains opt-in pending the remaining compatibility/default
promotion audit; physical/provider release acceptance remains separately recorded.

## Previous native accessibility and selection checkpoint

Full-document formula pictures now supply their source alternative as GTK's
accessible description. The anchored text view preserves embedded child slots in
accessible contents, keeping its count, caret, selection and ranged/line queries
in the same character coordinates. The target-host baseline omitted those slots,
reported 67 characters for a 69-character buffer and cut off the code-line tail
in a counted read. Its executable/source/tree evidence is preserved privately.
GTK continues to own text attributes, geometry and boundary calculation.

Selected opaque objects now show a native accent outline. It clears on selection
clear, buffer replacement and view retirement; light/dark pixel checks verify
painting and unchanged object size. Inline formulas retain the text-selection
background without an inset border over their glyphs. Updates coalesce through
the existing frame mechanism and never poll inactive views or change source text.

The final packaged input/accessibility fixture `flow-input-bfxdloba`, rich-text
`inline-labels-gc9gf738`, translation `translation-n53uwnin`, actual 6 MB report
`flow-pipeline-b9o5ljge` and optimized installed pair `release-ui-w4zwz6ow` pass.
All 310 native tests and Rust 1.92 release-target checks pass. The separate
`native-flow-accessibility-20261103` candidate changes only the native executable
in its 492-file inventory; dependencies/gateway/worker identities are unchanged.
See [native accessible text and selection validation](gnome-native.md#continuous-reader-accessible-text-and-object-selection).

This is private native AT-SPI and rendered-pixel acceptance, not physical Orca,
IME, fractional-scaling or complete compatibility acceptance. Continuous Preview
remains opt-in while the remaining interaction and release gates are verified.

## Latest continuous-reader input checkpoint

Full-document drag export now shares the existing bounded Rust selection exporter.
The prior native GTK drag omitted the inline formula even though Copy and primary
selection preserved it. A frozen failing executable/source overlay and private
Wayland evidence retain that baseline. The new drag offer uses the same projected
plaintext as Copy, preserving formula alternatives, Unicode and code. Indexed
tables resolve through the existing snapshot-scoped worker/API path, independently
of the visible row page. Embedded controls retain their own selection/drag input.

Private `flow-input-rpw6djx0` uses the actual document actor, keyboard/pointer and
a native text-field drop target. It verifies Ctrl+Shift+End selection, Copy,
primary selection, exact drop text, click-to-clear, word/line selection, mouse
selection across blocks, foreign-primary retention and rejection after changed
selection, buffer replacement or Source retirement. A 50-row visible table page
exports all 70 rows. Generated files remain unchanged; no provider prompt or web
content process starts. The text/table drop screenshots were inspected.

The matching packaged `flow-input-pnu02ccg`, existing rich-paragraph regression
`inline-labels-x9xgtje0`, translation/cancellation `translation-9jor4eje`, actual
6 MB report workflow `flow-pipeline-1abjkivv` and optimized installed pair
`release-ui-7xio72uw` all pass. All 310 native tests and Rust 1.92 release-target
checks pass. The separate `native-flow-input-20261103` package changes only the
native executable in its 492-file inventory; dependencies, gateway and renderer
worker retain their prior identities. See [projected drag validation](gnome-native.md#continuous-reader-projected-drag-and-input).

The continuous renderer remains opt-in. This closes a concrete input defect;
it does not establish full assistive-technology, embedded-selection presentation
or format compatibility, or complete the migration.

## Latest HTML comment and translation checkpoint

HTML comments now have shared-store workflow coverage: a real rendered selection
opens the native Comment control, saves the quote/file identity, reloads a fresh
library panel and reopens Source twice. Literal text verifies; entity/inline-markup
and duplicate quotes retain an explicit unverified-location warning. This matches
the existing client's Source/literal reopen model; no original-source positions
are fabricated for rendered HTML. A read-only SQLite check verifies that reopen
has not changed the persisted records, and file bytes remain unchanged.

The workflow exposed a real shortcut defect: the application accelerator consumed
Ctrl+Shift+T before HTML's local key controller, then searched only remembered GTK
text selections. The accelerator now tries the focused widget's scoped native
action first. HTML's menu and shortcut share an action, disabled on selection
clear, document retirement or renderer failure. An empty focused HTML selection
cannot translate selected composer text. Existing native/projected translation and
fake Codex/OpenCode/local-provider checks remain part of the same workflow.

A real private right-click constructs the existing content menu; acceptance
checks and activates its enabled Translate GAction. This does **not** verify
assistive-client or keyboard activation of the menu item. Provisional popup
replacements were removed after probes observed unnamed accessible items in both
implementations. The normal menu implementation remains in place; the wider
accessibility audit must resolve this separately.

The focused private workflow `translation-7p639qww` passes, and its translation
and unverified-location screenshots were inspected. The final packaged workflow
`translation-f6nrfzz2`, passive HTML `html-_k066tuv` and optimized installed pair
`release-ui-fcnzzm2y` also pass. The installed run exercises all existing optional
workflow/recovery groups through real native controls and its launcher. All 310
native tests pass with four opt-in fixtures ignored; Rust 1.92 checks every native
release target. The separate `native-html-actions-20261103` candidate preserves
all 492 package files; only its native executable differs from the prior bundle.
Dependency inputs, gateway and Mermaid worker are unchanged. The default
installation remains untouched and remote CI was not run. See
[HTML action validation](gnome-native.md#native-html-comments-and-focused-translation).
This checkpoint is part of the full migration, which remains active.

## Latest ordinary-file Reload checkpoint

The native file header now offers Reload for identified files, including read-only
shared roots. It rereads the file service and preserves Source/Preview/Edit when
supported. An unchanged snapshot keeps its valid byte page; changed snapshots use
clamped physical-line context, avoiding invalid UTF-8 offsets or an empty terminal
line after shortening. Search resets, and a successful Reload starts a fresh
editor snapshot/undo history. It is not a session catalog/history Refresh.

Dirty pages use Save/Discard/Cancel. Save still performs conflict checks before
rereading; conflict cancellation retains edits. Missing-file/read errors leave
Reload available, and old responses cannot restore their view over another file.
Synthetic/diff content does not receive a working-file target. The Chinese tooltip
is checked against the actual expected text rather than its translation helper.

All 310 native tests and Rust 1.92 release-target checks pass. Private Wayland
`source-reload-4alw39_k` verifies page context, shortened files, save/discard/cancel,
conflict cancellation, delete/recreate retry, read-only/HTML Preview, stale replies
and live language. Source/Edit, editable Find, structured Preview and HTML fixtures
also pass. The optimized installed pair verifies actual external-file Reload
through native AT-SPI alongside every existing workflow/recovery group. Exact
scope and package identity are in [file Reload validation](gnome-native.md#native-ordinary-file-reload).

## Previous HTML checkpoint

Local HTM/HTML/XHTML now has bounded Rust sanitization and a lazy isolated HTML
content surface. Its Preview/Source/Edit controls, outline, Find, comments and
save guards remain native. Project scripts, resource URLs, active attributes,
forms/embedded content and author styles are removed. Independent CSP, disabled
markup JavaScript, ephemeral sessions and denied navigation/permissions/downloads
keep opening a project file separate from website browsing. The original source
and its save operations remain immutable inputs, separate from sanitized HTML.

The focused private Wayland test covers real keyboard Copy, native outline
activation and Find, exact CRLF saves, dirty view switches, a save that inserts an
earlier heading, read-only shared roots, large heading limits, explicit retry
following owned-renderer termination, live language/theme, oversized Source and
stale replies. A live canary with a positive control receives no resource
requests; an application-owned default-world probe independently verifies CSP.
Screenshots are inspected as part of acceptance. The HTML content process owns
DOM layout; the application UI remains GTK4/libadwaita.

All 308 native tests pass with four opt-in fixtures ignored, and Rust 1.92 checks
all native release targets. Root desktop/server manifests and lockfile match the
preceding checkpoint. See [HTML validation](gnome-native.md#native-passive-html-preview)
for exact package and installed-workflow scope. The full migration remains active.

## Previous structured-file checkpoint

Structured Preview keeps immutable original bytes separate from formatted text.
It formats only bounded inputs and preserves literal comments, numbers, duplicate
keys and quoted values. Search addresses display text; comments map back to
original quotes/physical lines. Preview line numbers are explicitly labeled as
Preview coordinates. Dirty view switches keep edits in memory until explicit
save or page-change save.

Actual Wayland acceptance exposed a 7.7-second GTK stall on a 4 MiB single-line
JSON file. Merely disabling syntax paint did not stop the language context
engine, and detaching the engine alone did not remove the text-layout stall.
Ordinary-file windows now admit at most 16 KiB / 200 lines, plus up to two bytes
to keep CRLF intact; unsafe syntax pages detach their language until safe again.
The separate indexed Markdown reader keeps its own bounds. Repeated private
Wayland runs paint the long-line context in 489–538 ms with maximum sampled
main-loop gaps of 129–134 ms. These are host samples, not latency guarantees.

Those runs and the final package check verify actual-frame viewport visibility,
cross-page Find,
original-source comments, exact Copy, dirty switches, explicit/page-change save,
Undo/Redo, read-only shared roots, stale replies, narrow panes and live language/
dark changes. Syntax colors use native GtkSourceView; read-only Preview does
not mark missing page context as a syntax error. No web-content process or real
provider prompt is started by these structured-file checks.

The shared reveal correction also covers Source/Edit returns and search: two
consecutive editor runs and the final packaged editor/search checks pass. All
302 native tests and Rust 1.92 release-target checks pass. The separately packaged
optimized pair passes every installed workflow group, including actual launcher
Preview/Source/Edit and exact original-file saves. The previous bundle and default
installation are preserved.

See the [structured Preview validation](gnome-native.md#native-structured-file-preview)
for package and broader-regression scope. Static HTML and continuous-reader
promotion remain separate work; this checkpoint does not complete the migration.

## Previous selection-lifecycle fix

Continuous-reader Translate now owns a cancellable request scoped to its actual
selection. Changing/clearing that selection, modifying/replacing its buffer or
unmapping its view cancels the read and releases the action immediately. An old
future finishing cannot clear a newer request. This does not cancel the shared
document snapshot or another selection operation.

The two request-lifecycle tests and private Wayland
`translation-zzkt7mmd` pass. The latter uses a 33,554,550-byte table, actual
Ctrl+Shift+T and cursor input, paused table delegates, and the fake-provider
translation/cache workflow. It proves that cancellation drops the paused
receiver before release, and that a replacement selection succeeds. Existing
Codex/OpenCode/local-provider, PDF/EPUB/browser, speech and cleanup checks pass
in the same run. This fix does not promote the experimental renderer or finish
the migration.

All 301 native tests pass (four opt-in fixtures ignored), all native release
targets check on Rust 1.92, and debug/release builds are packaged separately as
`native-selection-cancel-20261103`. Its gateway, worker, dependencies and other
packaged files match the previous candidate. The broader installed workflow
results still refer to `native-flow-prefix-20261103`; they were not rerun for
this focused opt-in adapter fix. Both bundles and the default installation are
preserved. See the [selection-lifecycle follow-up](gnome-native.md#selection-lifecycle-follow-up).

## Native reading width parity

Comfortable and Wide now use the existing 960px and 1280px reading bounds.
Full uses the available width. A shared GTK reading-clamp constructor owns the
external 24px gutters and subscribes to the existing appearance runtime for both
transcript rows and the composer. Previously the transcript counted its gutters
inside its cap while the composer counted them outside, and their maxima were
1000/1400. Native widths now use logical pixels consistently with the existing
client; font size and GTK interaction remain native.

Actual GTK allocations verify both children at 432px in a 480px host, 960px or
1280px at a 4000px host, and 3952px for Full at that host width. The existing
appearance fixture verifies each mode before and after restart, explicit Save,
rejected input, external preference conflicts, dirty-state cancellation, font
reset and original saved diagram settings. Its historical diagram assertions
explicitly exercise the retained block adapter; they do not qualify default
continuous Preview. The latter is checked separately through installed release
controls. The fixture now accepts the same external QA directory as other
native workflows.

All 408 native tests and Rust 1.92 release-target checks pass. The preceding
question-lookup checkpoint's 430 default-workspace tests, 753 web tests and
offline dependency audit remain applicable to the unchanged shared gateway,
reader and browser sources. Matching package qualification and exact failure
scope are recorded in the external parity evaluation, rather than treating an
unpackaged diagram probe or an old adapter assumption as a renderer regression.


The optimized candidate is `target/gnome-native-candidate-20261105-parity`.
Its installed `release-ui-v5y4aiwb` passes default continuous Preview and exact
cross-block Copy, Preview/Source/Edit and saves, language/backend settings,
connection/activity views, Git, viewer returns, PDF/EPUB/passive HTML, table/image
controls and all four math/diagram engines at 400% zoom. No application hooks,
gateway override or continuous-reader override are used by this installed check.
A further installed split-Turn Favorites check passes after the layout change.
The standalone installer and clean extracted Ubuntu runtime CLI/dependency check
also pass. These checks retain the user's default installation and older bundles.

`NATIVE-PARITY-EVALUATION.json` beside the external package records executable and
source identities, the two-launch debug appearance probe, installed optimized
results, memory samples and inherited shared-source test scope. It also preserves
the earlier appearance timeouts and corrects their initial attribution: the bare
debug directory did have a worker; the historical diagram signature probe was
incompatible with default continuous Preview. Its corrected retained-adapter
scope and the successful installed default path are recorded separately. The
[requirement review](gnome-native-acceptance.md) now has no confirmed remaining
implementation correction; the remote/physical/provider gates above remain.


## Installed cold desktop activation

The current optimized package now passes cold D-Bus **Activate** and **Open**
through its actual installed desktop entry and service, not a replacement
Gio.Application. Both application processes are independently identified by the
private bus, validated against the installed native executable and checked for
`--gapplication-service`; a successful Exec fallback cannot satisfy this check.
The prefix and document names include spaces, Unicode, percent, dollar,
backtick, quote and backslash characters.

Opening a file while the first instance is running keeps the same process and
exact unsent draft. Closing it releases the bus name and its fake providers.
A later cold file-open creates a new instance, renders the document and switches
Preview/Source with the exact original Unicode/CRLF text. Original files remain
unchanged and no model Turn is started. The final private run
`desktop-activation-ihqzjjzf` observed readiness in 2,598 ms for activation and
970 ms for cold application file-open. These include the fixture/UI waits and
warm OS caches; they are not cold-storage benchmarks or general guarantees.

```sh
python3 scripts/smoke-gnome-desktop-activation.py /path/to/native-bundle
```

The new test reuses the installer, fake providers, owned Wayland input and
AT-SPI client. Process identity/termination observation and visible TextView
lookup are now shared with the existing GNOME portal fixture. That fixture's
actual Nautilus/xdg-desktop-portal-gnome run `desktop-portal-8lz96314` also passes
all six Open/folder/Save/cancel cases, retaining source bytes, the draft and
provider cleanup. It observes no web-content process. Both fixtures accept the
external QA directory, keeping artifacts off the busy project filesystem.

`DESKTOP-ACTIVATION-EVALUATION.json` in the external QA directory records exact
package, runtime-source and fixture identities, positive results and the first
name-only TextView lookup failure. This increment changes test support and
documentation; the qualified native/gateway bytes and current optimized
candidate remain those of `30c04b1`. The earlier installer test using a fake
Gio.Application still covers Exec quoting independently. These real native
cold-start checks use an isolated Mutter desktop, not a physical GNOME Shell
launcher; IME, actual Orca, scaling, voice and real-provider gates remain explicit.


## Real GNOME Shell session validation

The installed desktop-activation fixture now has an optional `--gnome-shell`
mode. It starts the actual installed GNOME Shell 50.1 as a separate headless
Wayland compositor, with its own session bus, short private runtime directory,
private application data and in-memory Shell settings. It removes inherited
physical-session identifiers. Readiness checks the Shell's bus-owner PID, its
Wayland socket and exported overview property before exercising the application.
No application test hook, gateway override or renderer override is used.

```sh
python3 scripts/smoke-gnome-desktop-activation.py /path/to/native-bundle --gnome-shell
```

The shared owned-input helper accepts either the existing Mutter parent or a
live compositor subprocess created by the fixture itself. The latter path checks
its parent PID, canonical executable, headless/Wayland/no-X11 arguments, private
runtime and actual RemoteDesktop bus-owner PID before opening an input session.
Arbitrary objects, owned non-compositor processes and non-Mutter parents are
rejected before connecting to a control bus. The six input/mount-boundary tests
pass, including rejection of unrelated portal/GVfs mount records.

Qualified `desktop-activation-3jmxrry2` passes real installed cold D-Bus Activate
and Open with explicit service-mode proof, same-process live file opening,
original Unicode/CRLF Source, Preview switching, retained unsent draft, verified
focus and keyboard Close, bus-name release and owned-provider cleanup. The first
window initially finds Shell's overview open; Escape closes that actual overview
before Alt+Tab and Close. Both window states are recorded. An earlier attempt
incorrectly assumed overview was already closed and timed out on focus; it did
not establish an application focus defect.

The unchanged default Mutter mode also passes in `desktop-activation-t49r_w1v`,
protecting existing callers of the shared helper. The application/gateway/worker
bytes still match the qualified optimized `30c04b1` package. This increment only
changes QA support and documentation. The external `GNOME-SHELL-EVALUATION.json`
records source/executable hashes, exact cases, startup observations, ownership
checks and the earlier diagnostic attempts.

This exercises actual GNOME Shell, rather than only standalone Mutter, but it is
not a physical login, launcher-search click, notification-banner, hardware IME,
Orca or mixed-DPI test. Those remaining scopes are not inferred from D-Bus
activation or AT-SPI editing. The isolated Shell has no login authentication agent;
that expected warning is recorded, while its qualified run has no JS ERROR or
CRITICAL log marker. Real-provider and remote CI/publication gates remain.

## GNOME Shell launcher and notification activation

Real overview search now finds the installed application and launches it with
keyboard Enter. The fixture uses the actual Shell, installed desktop/service
metadata and optimized/debug native executables, with no application hooks.
External search providers are disabled in the private session's own dconf store
before searching. The input controller still checks compositor ownership before
any settings/control operation; the user's desktop settings are not used.

This workflow reproduced a product defect missed by the earlier substitute
notification server: activating a completion notice invoked Studio's action and
withdrew the notice, but left the minimized window in the background. A passive
private-bus trace showed the supplied `activation-token`; Wayland tracing proved
that token was not used, while new `TIME0` tokens were requested instead.

The notification action called `Application.activate()` inside an existing
exported action. [GLib 2.88's implementation](https://github.com/GNOME/glib/blob/2.88.0/gio/gapplication.c#L2319)
reenters `before_emit` with local platform data; GTK's
[Wayland implementation](https://github.com/GNOME/gtk/blob/4.22.4/gtk/gtkapplication-wayland.c#L169)
then replaces the pending startup token. The native fix reuses its existing
activation signal/window handler inside the original desktop request. The same
helper is used by cold file Open. It retains the original request's token and
both existing-window and initial-window behavior, without a second application
activation or a manually maintained token cache.

The fixed debug package passes the complete private Shell workflow
`desktop-activation-o55lwn35`: overview search/Enter, live file handoff, original
Source, actual completion banner, notification-center activation, foreground
restoration and removal, no initial-history or duplicate-completion notice, a
fresh subsequent notice, exact draft/file retention and owned-provider cleanup.
After closing the application, the retained notice also starts a new native
instance and gives it focus. A final cold file Open passes too. Both notification
actions use their supplied original Wayland tokens. No model inference is sent.

```sh
python3 scripts/smoke-gnome-desktop-activation.py /path/to/native-bundle --gnome-shell --shell-interactions
```

The real notification center is operated through its focusable notification
entry and keyboard Enter; the banner itself is checked for title and safe
session caption. Initial attempts incorrectly expected an AT-SPI click action
or treated Super+N's banner-container focus as activation. Those are retained
fixture diagnostics, separate from the later confirmed token-loss defect.
A passive bus monitor provides exact Add/Remove/action evidence instead of
inferring notification delivery from an application preference or counter.

All 408 native tests pass (four opt-in fixtures ignored), and Rust 1.92 checks
all release targets. The optimized package passes the full actual-Shell workflow
`desktop-activation-nwp45ciw` using ordinary Tab/Enter navigation in the notification
center, including retained-notice cold startup and exact original-token use for
both actions. The earlier optimized assistive-focus run `desktop-activation-re4lpxie`
also passes. Across the complete workflow, the passive monitor records exactly
two AddNotification calls: none for initial history or the repeated completion.

Matching optimized `desktop-activation-e5oqsg56` passes the original Mutter mode;
`release-ui-mz_2ycix` passes installed language/backend/Git/viewer controls,
Preview/Source/Edit and original saves, default continuous Preview and all four
math/diagram engines at 400% zoom. The standalone installer and clean extracted
Ubuntu dependency-loading/CLI-help checks pass too. Shared gateway/reader/browser
sources retain their preceding verified identities, 430 default-workspace tests,
753 web tests and offline audit scope.

The current optimized candidate is
`target/gnome-native-candidate-20261105-notification-activation`.
`SHELL-INTERACTIONS-EVALUATION.json` beside its external package records exact
source/binary/fixture identities, negative and positive token traces and precise
inherited checks. The private Shell logs one signal-handler disconnect diagnostic;
its cause remains unestablished and is retained separately. Every asserted native
workflow completed. This headless real-Shell keyboard evidence does not qualify
physical pointer/IME/Orca/scaling, real providers or remote CI/publication.


## Native Wayland IME composition

The optimized real-IME case `ime-nufpowbp` passes using Ubuntu 26.04's IBus
1.5.34 and ibus-libpinyin 1.16.5 in an owned GNOME Shell 50.1. GTK uses normal
Wayland text-input v3: `GTK_IM_MODULE` is unset, a real Shell candidate popup is
observed, and the passive native Wayland trace contains the actual preedit and
Chinese commit. This is not a synthetic `preedit-changed` signal test.

The workflow reproduced a native defect: Ctrl+Enter while composing sent only
`Committed prefix `, excluding the uncommitted Chinese. The composer TextBuffer
correctly excludes preedit; the submit entry point had not checked the state
already maintained for completion and Continue. It now reuses that same guard
before normal/active-turn/Router sends or command dispatch. It neither copies
IME internals nor commits or discards the user's pending candidate itself.

The installed optimized fixture checks candidate confirmation, Escape cancel,
command completion yielding to real composition, and Enter/Ctrl+Enter avoiding
an unintended send. After the blocked shortcut, Space still commits the pending
`你好`; a subsequent explicit Ctrl+Enter sends exactly `Committed prefix 你好`
once to the private fake provider and displays its streamed reply. The default
pinyin engine's Enter commits literal `nihao`; that engine behavior is preserved.
No real model request or login input-method configuration is used.

```sh
python3 scripts/smoke-gnome-ime.py /path/to/native-bundle --engine-root /path/to/extracted-ubuntu-packages
```

For this QA command, the engine root contains extracted Ubuntu `ibus-libpinyin`,
`libpinyin15` and `libpinyin-data` packages. Only the engine receives a private
mount namespace supplying its compiled-in data paths. The engine has no network;
its cache, home, dconf, IBus address and components are private. These packages
and Bubblewrap are test prerequisites, not new native application dependencies.
The shared `owned_gnome_shell` helper supplies actual Shell readiness, ownership
verification, input and teardown to both this fixture and desktop activation;
eight ownership/mount safety tests pass. Existing fake providers, profiles and
bounded accessibility queries are reused too.

All 408 native tests pass (four opt-in ignored), Rust 1.92 checks all release
targets, and the optimized binary builds. Matching optimized qualification also
passes real Shell launcher/notification/cold-Open (`desktop-activation-0coke6e8`),
standalone Mutter activation (`desktop-activation-7hqmqhmc`), and installed core
`release-ui-5hbf27_4` with language/backend/Git/viewer controls, original saves,
default continuous Preview and all four math/diagram engines at 400% zoom. The
standalone installer and extracted Ubuntu runtime dependency-loading/CLI-help
checks pass too. These are sequential fixtures, not concurrent desktop loads.

The current optimized candidate is `target/gnome-native-candidate-20261105-ime`.
Its external `IME-EVALUATION.json` records exact runtime/fixture identities,
negative and fixed IME evidence, engine packages, checks and inherited coverage.
The source change since `62f6f40` is limited to the native submit guard and test
infrastructure/documentation; shared services, Tauri and browser inputs retain
their preceding identities and 430 default-workspace/753 web-test evidence.
The native build still has its existing warnings; this is not a warning-free
qualification. The real Shell also retains its earlier signal-disconnect
host diagnostic, separately from all completed workflow assertions.
Physical input devices, other engines/layouts, Orca, fractional scaling, real
providers and remote CI remain outside this fixture's evidence.


## Actual Orca composer and menu validation

The optimized installed pair passes `desktop-activation-0bdrc3lb` with Ubuntu
26.04's actual Orca 50.2, GNOME Shell 50.1 and Speech Dispatcher 0.12.1. Real
keyboard focus produces Orca `SPEECH OUTPUT` entries for the composer's complete
instruction and the native Settings menu item. Home/Down/Enter opens Settings;
Escape dismisses it. The existing cold D-Bus Activate/Open, same-process file
handoff, exact Source/Preview, original document and draft retention, and
provider-cleanup checks pass in that same workflow with no model inference.

```sh
python3 scripts/smoke-gnome-desktop-activation.py /path/to/native-bundle --gnome-shell --orca
```

This reuses the installed desktop workflow, private Shell/input ownership and
bounded AT-SPI client. The new `private_orca` helper uses the installed Orca and
standard Speech Dispatcher generic module. Only `/usr/bin/true` synthesizes the
test output; the required audio initialization uses the ALSA null device.
The helper checks that the silent module actually initialized before starting
Orca. Both processes run in private PID/network/mount namespaces with no audio
devices, private home/config/cache/runtime and a private session/a11y bus. No
`--replace` or login-process lookup/control is used. These are QA prerequisites,
not Python/Orca dependencies of the native application itself.

All ten private input/desktop/IME/Orca ownership and mount-cleanup tests pass.
The application, gateway, dependencies and optimized package remain byte-for-byte
the qualified `ab21d4c` candidate; no native source or browser/shared-service
change was needed for these composer/menu checks. This proves generated speech
for the named controls and real keyboard actions, not audible voice quality,
physical Orca input, all document widgets or the entire accessibility surface.
The separate installed HTML context-menu fixture `html-menu-uvzo382y` also passes:
Menu and Shift+F10 expose named actions; Select all/Copy produce the exact HTML
content through an independent Wayland clipboard reader; Translate uses only
that HTML selection in one private ephemeral utility task, which is deleted.
Empty-selection disablement, Home/Down/Escape, Source retirement, original bytes
and composer-draft retention pass. This is AT-SPI action activation plus real
menu keys, not a claim that Orca read the entire HTML document.

The old fixture mistook any focused ancestor containing a web document for the
WebView itself. Passive Wayland tracing showed keys without a popup; a minimal
GTK/WebKit probe exposed correct menu names with either popup parent. The common
accessibility client now advances the owned keyboard focus chain until the
actual required named menu appears, closing unrelated menus and using Ctrl+Tab
to leave text editors without inserting tabs into drafts. Content/clipboard,
translation identity, source and draft assertions remain required. No speculative
popup reparenting or HTML content change was applied. Fractional/multiple-monitor and real-provider
checks, plus remote workflow publication/CI, remain separate acceptance work.


The combined actual-Orca/Shell run `desktop-activation-br_ov1d4` also passes
launcher search/Enter, real completion banners, notification-center Tab/Enter,
foreground restoration/removal, duplicate suppression, a fresh subsequent notice,
notification-driven cold startup, and final cold file Open. It records exactly
two AddNotification calls and no model inference. Orca composer/Settings output
and keyboard operations pass within that same workflow. The preceding
`desktop-activation-0bdrc3lb` isolates the screen-reader checks. External
`ASSISTIVE-EVALUATION.json` records exact runtime, fixture and result identities;
remaining physical/scaling/provider/CI scopes are not inferred from these checks.


## Mixed-scale virtual GNOME displays

The unchanged optimized `ab21d4c` pair passes `desktop-activation-taexfr9o` on
Ubuntu 26.04 GNOME Shell/Mutter 50.1 with two real headless virtual outputs
(1920×1200 and 2560×1600). Eight keyboard-driven monitor transitions cover
100%, 125%, 150% and 200%, including mixed scales within the same session.
Both the compositor's temporary display state and the native toplevel's actual
Wayland output-enter/leave and fractional `preferred_scale` events are checked.
No `GDK_SCALE`/`GDK_DPI_SCALE` overrides simulate these transitions.

```sh
python3 scripts/smoke-gnome-desktop-activation.py /path/to/native-bundle --gnome-shell --displays
```

This reuses the installed desktop/profile/provider workflow, owned Shell/input,
GTK accessibility client and the same native reader. The bounded display helper
checks the display-service owner PID against that owned compositor before each
operation. It uses Mutter's verification and temporary methods, never persistent
monitor configuration. Monitor count and geometry are bounded; all 13 private
input/desktop/display ownership and cleanup tests pass.

Each transition checks allocated native control bounds, exact CRLF/Unicode
Source, actual rendered Preview, menu availability and retained composer text.
At a 960px logical window, the existing responsive reader correctly occupies
the whole pane; closing it restores a usable composer with the exact draft.
Split layouts and this document-only/return path both pass. Sixteen window
screenshots are captured by GNOME's ordinary Alt+Print shortcut into the
fixture's private home. The 125% split layout and both 200% layouts were visually
inspected, including table/math rendering and the restored Send controls.
Compositor actor images may be supersampled; their PNG dimensions are not used
as a substitute for the protocol's fractional-scale value.

Initial fixture failures are retained. It first incorrectly required Send while
the responsive reader had hidden the conversation. It also treated Source text
containing the heading as completed Preview, and an already visible Send button
as proof that a document's delayed GTK close action had finished. The fast debug
trace `desktop-activation-xrt8y3xj` showed a new Open before the preceding close
activation, followed by that close affecting the new document. The final fixture
waits for an actually mapped Preview control and a disappeared reading pane
before the next Open. Speculative Gio-loop changes and temporary lifecycle logs
were removed; no native application correction was needed.

Single-monitor actual-Orca/launcher/notifications (`desktop-activation-qfybdk30`)
and standalone Mutter (`desktop-activation-kgxqsrks`) pass after the shared test
changes. Exact package/fixture/screenshot identities, negative traces and prior
checks are in external `native-displays-20261105/DISPLAY-EVALUATION.json`.
The current candidate remains `target/gnome-native-candidate-20261105-ime`;
application/shared/browser sources and the complete package are unchanged.
Physical monitor hotplug, driver/color behavior, suspend/resume and perceptual
quality remain hardware checks, alongside broader input/voice/provider acceptance
and remote workflow publication/CI. Virtual outputs do not establish those scopes.
