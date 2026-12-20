# Native application acceptance review

This review uses the current [product specification](product.md), the implemented
features in the [README](../README.md), and the native migration constraints.
The target is the whole application on Ubuntu 26.04 GNOME/Wayland. Future roadmap
items and explicitly deferred product features are not new migration requirements.

The application UI is GTK4/libadwaita. Website and sanitized HTML/EPUB content
have isolated, lazy GTK4 WebKit surfaces; Markdown, conversation and application
controls do not use an HTML frontend. Existing Tauri/server entry points remain.

## Acceptance reset after user rejection

The user reports that the native version is unusable and rejects the prior
attempt. Acceptance therefore remains failed while actual usability problems are
diagnosed and repaired. Passing the mapped tests below is historical evidence
for those checks, not proof of satisfactory end-to-end use. Review ordinary
startup, session selection, conversation input, scrolling and document interaction
before making another delivery claim; record observed failures and verify each
repair without substituting a fixture success for the reported experience.

This is an independent native version on its own development branch. Main keeps
the Web Desktop application. Native-to-main integration is not an acceptance gate.

The user authorized continued development and consolidated review after
the first R4.3 checkpoint. The [current native checkpoint](gnome-native-status.md#r43-wayland-activation-and-icon-scaling--2026-12-21)
records the installed GTK and gateway builds and outstanding physical
desktop checks. The [cross-page search checkpoint](gnome-native-status.md#r43-cross-page-search--2026-12-20)
includes local Web regression results for this branch. The
historical remote matrix below covers older commits. Standalone document
comparison is excluded from Studio. Git Review remains in scope.

The [redesign](gnome-native-plan.md#interaction-redesign-after-renewed-user-rejection--2026-11-06)
addressed the original Attention, session grouping and conversation layout
differences. The [R4.3 checks](gnome-native-status.md#r43-checkpoint-2--2026-12-19)
cover the loaded workset, duplicate session IDs across backends, draft
retention, action placement, keyboard navigation and restart. Later
workflow checks cover the shared workspace and reader. Remaining
[desktop checks](gnome-native-desktop-check.md) include real devices,
user configuration and consolidated usability review.

## Functional requirements

The numbers below refer to the product's functional requirements. Evidence links
identify the implementation's qualified checkpoints, not a claim that every
historical fixture was rerun for every later commit. Exact candidate identities,
new regression results and inherited checks are in the
[current inventory](gnome-native-status.md).

| Requirement | Implementation and reuse | Evidence and scope |
| --- | --- | --- |
| 1. Threads and session metadata | Native navigation and session controls over the existing backend transport; actual provider IDs, roots, parent and fork metadata. | [Conversation history](gnome-native.md#native-conversation-history), [transport recovery](gnome-native.md#native-backend-transport-recovery), installed core and both-provider navigation checks. |
| 2. Structured transcript and Markdown | Native virtual rows, bounded Rust Markdown model and source snapshots; no terminal scraping. | [Rich streaming](gnome-native.md#native-rich-streaming), native reader/diagram and large-report checks. HTML remains passive or literal text rather than active conversation markup. |
| 3. Composer, approvals, mentions, images, Turn navigation | Native controls reuse authenticated protocol requests, permission projection, bounded attachment preparation and existing queue/Router transport. | Installed command/input/image/navigation fixtures, [agent input](gnome-native.md#native-agent-input), [composer flow](gnome-native.md#native-composer-continue-and-message-flow). |
| 4. Comments | Native selection actions and editor over shared annotation records and prompt templates. | [Session comments](gnome-native.md#native-session-comments), installed bilingual save/restart, relocation and insertion checks. Insertion does not send. |
| 5. Favorites | Shared SQLite, limits, immutable original output, original anchors and source navigation; native editor/library/export. | [Source preservation](gnome-native-status.md#native-favorites-source-preservation), [cross-page question reads](gnome-native-status.md#native-favorites-questions-across-history-pages). Store limits produce explicit errors rather than silent clipping. |
| 6. Appearance | Native language/theme/fonts/contrast/reading controls over shared preferences; literal user/model content retained. | Installed language and appearance checks. [Reading-width and shared-gutter qualification](gnome-native-status.md#native-reading-width-parity) covers actual GTK allocations and restart. Physical text-scale/contrast perception remains a manual check. |
| 7. Diagnostics | Native connection, backend and activity inspection over existing process/transport metadata, with actionable errors. | [Backend configuration](gnome-native.md#native-backend-configuration), recovery and installed language/backend workflows. |
| 8. Streaming performance | Bounded Rust preparation and coalescing; retained immutable completed rows; GTK performs native layout/painting. | [Rich streaming](gnome-native.md#native-rich-streaming), native streaming/model tests and recorded main-loop/RSS samples. Native GTK scheduling replaces browser animation-frame scheduling. |
| 9. Backend isolation | Backend/session/generation-scoped state and shared gateway authentication. | [Transport recovery](gnome-native.md#native-backend-transport-recovery), both-provider navigation, request and stale-result tests. |
| 10. Session Map | Shared revisioned store/context and operation protocol; native controls, Undo, isolated AI work and guarded synchronization. | [Map record](gnome-native.md#native-session-map-in-progress), later synchronization/controls records and installed Map regressions. Its old heading does not describe the present completion state. |
| 11. Structured input | Typed native user-input/MCP controls, secret masking and source-scoped replies. | [Agent input](gnome-native.md#native-agent-input), explicit unsupported-type and permission tests. |
| 12. Artifact workspace | Shared root-confined Rust readers and bounded table/query engines; native PDF, grids and charts. | [PDF](gnome-native.md#native-pdf), [tabular documents](gnome-native.md#native-tabular-documents), installed viewer/query and permission checks. |
| 13. Project environment | Existing profile/secret store, redacted reads, environment ownership and network policy; GTK editor and VTE PTYs. | Environment/API and installed settings/terminal checks; provider processes use private test profiles. |
| 14. Git Review | Existing Rust Git status/history/diff/stage APIs; native list/diff controls. | [Git Review](gnome-native.md#native-git-review), installed private-repository workflow and worker projection tests. No destructive discard action. |
| 15. Session Resources | Reusable Rust Markdown parser and bounded worker index; original shared-folder authority and Favorites store. | [Resources](gnome-native.md#native-session-resources), installed filtering, source occurrence, viewer return, shared-root and literal-copy checks. |
| 16. Selection translation | Existing backend-specific utility-task lifecycle and cache; native dialog/selection actions. | [Translation](gnome-native.md#native-selection-translation), isolated provider/local-model tests, cancellation and hidden-session cleanup. Actual speech quality remains manual. |

## Product acceptance criteria

The product currently repeats displayed numbers 25 and 26. Here **25a/26a**
mean project grouping/cold loading, and **25b/26b** mean Turn navigation/OpenCode.
These suffixes identify the existing passages without renumbering that document.

| Product criterion | Verification and practical boundary |
| --- | --- |
| 1–4: initialize/list, lazy resume, create, rename | Native transport/selection and installed session controls, plus [real installed cold D-Bus activation/Open](gnome-native-status.md#installed-cold-desktop-activation); private real Codex daemon/CLI integration is recorded separately. Real installed CLI credentials/providers are not used by deterministic fixtures. |
| 5–7: completion, steer/interrupt, approvals | Native lifecycle, late-event/reconnect, typed permission tests and private-provider GTK controls. Idle is not assumed equivalent to successful completion. |
| 8–9: three selections, persistence and original anchors | Shared annotation store and native selection/comment fixtures, including repeated selections, restart, exact source and insertion without send. |
| 10, 13–14: offline Markdown, source anchors and local dependencies | Native parser/source model, safe renderer/resource policies and pinned notices; actual table/code/heading selection and source-comment tests. A native renderer does not apply the browser stylesheet, but retains appearance preferences and document safety boundaries. |
| 11: appearance and reading widths | Existing shared-save/restart checks, actual GTK width allocations and the matching optimized installed workflow; see [width parity](gnome-native-status.md#native-reading-width-parity). |
| 12: missing executable/initialization errors | Native spawn/transport recovery tests, diagnostics and installed replacement-process workflow. |
| 15: named project checks | Default-feature root workspace: 430 tests; native workspace: 408 tests; front end: 753 tests; offline npm audit passes at the question-lookup checkpoint. Optional ignored cases and inherited binary checks remain explicitly identified. |
| 16–19, 21–22: fuzzy files, palette, models, skills, tools and local shell | Existing provider metadata and protocol-shaped overrides; scoped native completion/command controls. Private fixtures verify literal input and stale/disabled decisions rather than sending real model turns. |
| 20, 23: retained completed rows and follow behavior | Native streaming/row-reuse tests and actual GTK transcript/navigation checks. Main-loop samples are host observations, not performance guarantees. |
| 24, 25a, 26a: cache/grouping/cold-loading semantics | Backend-scoped native state and history verification, configured Router metadata path, selected-session reads and lifecycle reconciliation. Native initial histories are bounded/paged instead of eagerly projecting full sessions. |
| 25b: Turn navigation | Native Turn markers/source identities and actual both-provider navigation fixtures. The navigator does not manufacture a user question from a response excerpt. |
| 26b–28: OpenCode transport/project scope and backend-local drafts | Reused password-protected gateway, maintained SSE parser, original session directory, native request/generation guards and isolated navigation/reconnect fixtures. Upstream OpenCode lifecycle behavior is not claimed repaired by this port. |
| 29–30: Favorites originals, question choice, restart/search/export/source | Matched installed capture, cross-page source/question and packaged library regressions; exact SQLite/clipboard checks and save/conflict guards. Question failure is visible and does not silently substitute another Turn. |
| 31–32: typed requests and reconnect reconciliation | Scoped request/approval models, native form/URL controls, request-resolution and recovery fixtures; obsolete responses cannot claim a new session. |
| 33: document confinement and limits | Existing authenticated root-confined Rust read/index services, signature/archive bounds, passive document surfaces and private API/viewer acceptance. |
| 34: redacted secrets and matching project environments | Shared environment/profile store and guarded native process ownership. Tests use private profiles/PTYs, never real user secrets or model commands. |
| 35: bounded Git status/history/diffs/staging | Shared NUL-delimited/root-validated Git services, native immutable worker projections and private repository acceptance. Historical views remain read-only. |
| 36: latest-Turn ephemeral Resources | Native latest-narrative worker tests and installed Resources fixture: excludes tool/fence activity, keeps authorized roots, retains source occurrences and returns after Close. |
| 37: bounded/signature-checked image inputs | Shared transport limits and native attachment models; picker/clipboard/drop/history/Router fixtures and failed-send retention tests. |
| 38: Codex Agent hierarchy | Existing ancestry metadata with bounded native preparation and standard source selection; OpenCode's unsupported status is explicit. |

## Reuse and static-analysis review

The native client reuses the existing gateway for provider ownership, persisted
data, Git, indexing and SQL/jq services. Native Markdown/SVG code uses the shared
`studio-markdown-native` and `studio-svg-resources` crates. Browser policy,
notification identities, PDF navigation, session-directory policy, continuation
text and Session Map protocol are imported from the existing Rust source, rather
than independently maintained copies. GTK rendering and interaction remain
native frontend responsibilities.

Session Map's design package explicitly distinguishes proposals from its
experimental implementation. The shipped web controller renders the same item
tree and four structure choices; additional Board/Checklist views and custom
template building are not implemented web features omitted by this migration.
See its [implementation boundary](session-map/implementation.md).

At the `6f3b963` audit, native Clippy passed for all targets. The shared gateway,
MarkNoria, Markdown and SVG all-target check initially rejected three deliberate
reversed selection ranges in Markdown tests. Explicit `Range { start, end }`
inputs preserve those rejection cases; the repeated shared check and all 110
Markdown tests, including syntax/structured-preview features, pass. Commands:

```sh
cargo clippy --manifest-path native/gnome/Cargo.toml --all-targets --locked --offline --no-deps
cargo clippy -p codex-thread-studio -p marknoria -p studio-markdown-native -p studio-svg-resources --all-targets --no-default-features --locked --offline --no-deps
cargo test -p studio-markdown-native --features syntax-highlight,structured-preview --locked --offline
```

These checks return success with warnings; they are not a `-D warnings` gate.
Logs and exact identities are recorded in external
`native-displays-20261105/FINAL-AUDIT.json`, including the original failure.
Only test inputs and documentation changed; the qualified optimized package was
not rebuilt. All 495 package checksums were reverified. Earlier application,
browser and desktop evidence retains its original scope.

The GNOME workflow now installs Clippy and runs both all-target checks above
(without the local `--offline` flag) before its existing tests. Both exact steps
also pass locally with cached dependencies; the workflow parses and all 54 run
blocks pass shell syntax checks. The external `native-ci-clippy-20261105`
directory retains their command/log records. This is local qualification,
not a remote GitHub Actions result. The GitHub account's current scopes still
omit `workflow`, and the connected repository's permissions still report
`push: false`.

## Remaining release gates

The reading-width follow-up passed its scoped GTK allocation/restart checks
and optimized installed workflow. The subsequent user rejection and source
review established additional navigation and conversation-design work; those
checks did not establish completeness or satisfactory usability.
On 2026-12-19 the user authorized continuous work and consolidated review.
Retain evidence by milestone and keep final usability acceptance open.

[Draft PR #50](https://github.com/messon007/codex-thread-studio/pull/50)
closed on 2026-11-06 at `aac4062` without merging. The current native work
continues independently. Main keeps Web Desktop.
Remote checks exposed audit, fresh-cache and Windows-path corrections; the
[main integration follow-up](gnome-native-status.md#main-integration-and-initial-remote-checks)
records their scope. Application/workflow inputs at `4788ce3` now have a
[passing integrated remote matrix](gnome-native-status.md#remote-qualification-of-4788ce3),
including independent Ubuntu installation and cache-free math rendering.
Physical desktop results remain required; automated results do not substitute
for them. The December changes to the application and packaging still need fresh CI.

The [updated optimized package](gnome-native-status.md#optimized-main-integration-qualification)
passes its installed workflow, actual/32 MiB LF/CRLF documents and both real
Codex/OpenCode CLIs with private local models. It reuses the verified native
frontend and engines and changes only the main-integrated gateway and manifest.

The [font-portability follow-up](gnome-native-status.md#portable-math-fonts-and-current-installer-fixture)
then rebuilds the frontend with the existing embedding library's debug feature,
checks both packaged profiles without original build paths/caches, and repeats
the optimized installed workflow. Its new runtime CI gate verifies actual
outlined math after independent installation. Earlier large-document/provider
evidence keeps its original scope.

The real Shell [launcher/notification workflow](gnome-native-status.md#gnome-shell-launcher-and-notification-activation)
also passes ordinary keyboard activation, actual banner delivery, notification
withdrawal, duplicate suppression and notification-driven startup after exit. It
reproduced and corrected token loss in Studio's nested application activation;
both warm and cold notification actions now use their original Wayland tokens.

The real [Wayland/IBus pinyin workflow](gnome-native-status.md#native-wayland-ime-composition)
also checks a real Shell candidate popup, composition/command-menu interaction,
Enter/Ctrl+Enter, exact committed delivery and cancellation. It reproduced and
corrected partial-draft sending during preedit. Physical GNOME pointer/input-device
interaction, other input engines/layouts, physical display/driver behavior,
physical Orca interaction and voice quality still require manual desktop acceptance.
[Mixed-scale virtual GNOME output checks](gnome-native-status.md#mixed-scale-virtual-gnome-displays)
now cover eight real monitor transitions at 100/125/150/200%, protocol scale/output
events, responsive layouts and Source/draft retention, with captured window images.
They do not establish physical hotplug, GPU/color or suspend/resume behavior.
Actual [Orca generated-speech/keyboard checks](gnome-native-status.md#actual-orca-composer-and-menu-validation)
cover the composer and native Settings menu. The
[reader follow-up](gnome-native-status.md#r43-reader-accessibility-and-scaling--2026-12-20)
also checks the three Markdown text surfaces with a private silent speech
sink. Other document types have narrower coverage. Real installed cold D-Bus activation/Open now also passes in an
[owned actual GNOME Shell session](gnome-native-status.md#real-gnome-shell-session-validation).
Private Wayland/AT-SPI, actual GNOME portals and isolated Ubuntu runtime checks
establish only their documented automated scope. Cold D-Bus startup is now checked on the native executable,
including service-mode proof, independently of the older fake installer probe.
Real Codex broker/CLI integration, the
[installed native Codex shared-daemon workflow](gnome-native-status.md#real-installed-codex-shared-daemon-workflow), and the
[installed native OpenCode workflow](gnome-native-status.md#real-opencode-with-the-installed-native-frontend)
now have private local-model checks. Those scopes are separate from deterministic
fake-provider coverage and external-provider configuration acceptance.

The native migration adds no requirement to implement product-deferred features,
new roadmap ideas, image-region comments or richer Git review comments absent
from the existing application. Changes to common services remain reusable by the
existing client; native controls reuse the bounded gateway rather than copying
provider processes, databases, query engines or document indexing.
