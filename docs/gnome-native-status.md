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

## Current acceptance state

The user rejected the earlier native interface and approved the first
[R4.3 checkpoint](#main-sync-checkpoint-1--2026-12-18). The subsequent
instruction was to continue development for a consolidated review.
User acceptance of the redesigned application is still open.

The independent `feat/ubuntu-26-04-gnome-native` version uses GTK4 and
libadwaita. Main stays on Web Desktop. The [navigation and conversation
changes](#r43-checkpoint-2--2026-12-19) restored the process-local Attention
workset and unified project list. The [shared workspace](#r43-shared-workspace--2026-12-19)
keeps the conversation in the center. Later checks below cover specific
repairs. See the [desktop checklist](gnome-native-desktop-check.md) for
physical-device and account checks, the [workflow inventory](gnome-native-acceptance.md)
for implementation coverage and the [MarkNoria review](design/gnome/marknoria-sdk-review.md)
for the separate GTK widget's compatibility limits.

## Pause and resume — 2026-12-21

The user requested a pause after the terminal and editor exit checks.
Resume on `feat/ubuntu-26-04-gnome-native` in
`/home/rui/.codex/worktrees/767d/codex-thread-studio`.
Keep Web Desktop on main. Do not publish the branch or switch the review
package during user acceptance. Check the branch, worktree and package
hashes again when resuming. The private design examples stay untracked.

### Ready for user review

The frozen [R4.3 package](#r43-editor-exit--2026-12-21) is still GTK
`a371865` at `/media/rui/studio-native-quality-build/r43-workspace`.
Its manifest SHA-256 is
`ba46bd59b34b23629b7fba773dc19a749c28a4bafff7f57e3b22a73f0e6a678e`.
The package includes the session list, central chat, shared right workspace
and the double-editor exit repair. The [desktop checklist](gnome-native-desktop-check.md)
includes the launch command. The first ten screenshots in
`review/index.html#source-guard` belong to that build. The earlier 130 checks
and 503/508 Rust test results below apply to that package.

A fresh installation of this package into a private prefix passed the English
and Chinese clean-runtime workflows on Ubuntu 26.04.1 under isolated Wayland
without provider binaries or network access. The missing CLI state disabled
Send. A local document opened, switched views, kept unsaved changes, saved
explicitly and remained readable after Reconnect. Both processes exited
cleanly. The first observed reader time was 9,412 ms and the subsequent run
was 1,584 ms. Different cache and language conditions preclude a speed
comparison. These timings include the launcher and accessibility polling.

### Completed locally after freezing the package

On the review build, cancelling the terminal question could lose an unsent
browser address. Choosing Quit Studio could ask a second time about the same
unchanged source or Markdown file after its shell had stopped. Treat these
as known defects of the frozen package. Use disposable sessions for exit tests.

Local code `2561663` asks about live shells before browser and EPUB teardown.
Only the confirmed shell generations and editor revisions are carried through
the immediate retry. Cancelling leaves running shells, editor changes and the
browser intact. The existing shutdown path owns final process cleanup.
The optimized validation binary has SHA-256
`616150ea1e76d744a57a60c3b3039c1175bfc0085b50497df2f9366aabac5e5a`. It has not replaced the review package.
The separate test directory only includes the three executables. Use the
complete frozen bundle for user review. Release compilation emitted 140
warnings. Formatting and diff checks passed.

The private test directory is
`/media/rui/studio-native-quality-build/tmp/r43-frozen-release-dec21/`.
See `runtime/pristine-*/startup.json`, `before`, `manybefore`, `webbefore`,
`check-*` and `release-*`. The three original failures have screenshots.
The three scenarios passed in both debug and optimized builds.
All six runs released the profile lock. Each checks
for zero model turns and termination of the private shell processes. Compare
the two `cancelled-browser.png` screenshots for the unsent address.

```sh
qa=/media/rui/studio-native-quality-build/tmp/r43-frozen-release-dec21
out=$(mktemp -d "$qa/recheck.XXXXXX")
for mode in single multiple browser
do
  python3 scripts/smoke-gnome-navigation.py "$qa/release" \
    --output "$out/$mode" --terminal-exit "$mode" || exit 1
done
```

### Next work after the user resumes

1. Collect the user's R4.3 findings with the tested package hash. Reproduce
   each in a disposable profile. Do not assume that local fixes have shipped.
2. Test delayed shutdown with simultaneous edits, a running shell and pending
   EPUB position writes, browser tab saves or download cleanup. These paths
   can independently reissue a window close. Verify that a cancelled attempt
   never restarts, that later edits require fresh consent and that no unchanged
   question repeats. Keep stop and restart actions separate from window exit.
3. Re-run the full native suites, SDK checks and desktop regression set on the
   next combined build before preparing a new package. Track the upstream
   [MarkNoria GTK toolbar issue](design/gnome/marknoria-sdk-review.md).
   The default reader remains Studio's native reader.
4. Keep real provider profiles, physical GPU and displays, IME, Orca,
   hosted cross-platform CI and consolidated user acceptance open. See the
   [remaining release gates](gnome-native-acceptance.md#remaining-release-gates).

## R4.3 Editor exit — 2026-12-21

The [review package](gnome-native-desktop-check.md) uses the optimized
GTK build from `a371865`. Its SHA-256 is
`d41220cbcb1ec2d280b92fc4f4151570dfd179b44f8d00e7fbd6eae716e8fea3`.
The gateway, renderer and runtime assets are unchanged. GitHub main was
`015a585` at this check, included in the Web reference `7f8241e`.
The branch remains independent. See `review/index.html#source-guard`
for the current chat, session switch, editor and cancellation screenshots.

Two failures reproduced on the previous GTK build `842a7b9`. Consecutive
source opens kept the first destination. Quitting with two unsaved editors
asked about a hidden buffer first and cleared it on Discard even if the
second question was cancelled. The names and failed checks are recorded
in `review/source-guard/before.json` and `before2.json`.

The two editors now share a libadwaita alert with filename context.
Pressing Enter initially cancels. A later Open for the same viewer may
replace a pending Open destination. Open cannot retarget a conflict,
Close or Quit. An activation for a different viewer during a prompt is
ignored. Repeat it after answering. Quit checks the visible editor first.
Discard only authorizes the current revision during this close attempt.
A later cancellation preserves both buffers. An explicit Save still writes
its file. If another subsystem defers shutdown and restarts the close
sequence, the editor may ask again.

On Ubuntu 26.04.1 a private GNOME Shell Wayland session ran the optimized
binary with temporary files and simulated providers. The 130 assertions
across seven runs passed. The table lists assertions, not distinct features.

| Desktop run | Passed |
| --- | ---: |
| Startup and repeat input during history loading | 10 |
| Loaded sessions, provider switching, keyboard navigation and restart | 33 |
| Transcript position, delayed refresh and draft isolation | 17 |
| Session documents, file trees, terminal lifetime and isolation | 15 |
| Consecutive Markdown opens, conflict and retry | 17 |
| Source replacement and two unsaved editors, English | 19 |
| Same paths, Chinese dark high contrast, large type at 1280 × 800 | 19 |

English and Chinese link visits also passed. Debug checks covered source
editing, comment relocation, gateway recovery and external changes during
recovery. The language fixture now reads shared settings, and the editor
check compares exact source text independently of Preview heading markup.
The [reproduction steps](gnome-native-desktop-check.md#reproduce-consecutive-document-opens)
run on disposable profiles. Local logs and the prior bundle are under
`/media/rui/studio-native-quality-build/tmp/r43-source-guard-dec21/`.

Formatting and translation checks passed. The Rust library suites passed
503 default and 508 optional SDK tests with four opt-in tests skipped in
each. Release compilation reported 140 warnings, including deprecated
dialog APIs elsewhere. The default package keeps the Studio native reader.
The optional [MarkNoria GTK widget](design/gnome/marknoria-sdk-review.md)
still has a toolbar overflow in the unmodified delivery.

Installer verification checked 2,547 entries. Manifest SHA-256 is
`ba46bd59b34b23629b7fba773dc19a749c28a4bafff7f57e3b22a73f0e6a678e`. All 681 gallery
links resolved. All 592 images loaded at both 1320 and 420 px without
horizontal overflow. This run did not cover physical input or displays,
external accounts, hosted platform CI or consolidated user acceptance.

## R4.3 Unsaved Markdown — 2026-12-21

The [review package](gnome-native-desktop-check.md) uses the optimized
GTK executable from `842a7b9` with the previous gateway and renderer.
Its SHA-256 is
`87598ed251238f34983d36094711b80a60e8c127b7561fc4729931c20b0d839a`.
See `review/index.html#reader-guard` and `review/reader-guard/` for
screenshots, build hashes and the per-workflow results.

Desktop Open events on GTK `9d3eebc` created two overlapping prompts.
The accessibility tree exposed two Discard buttons. The reader now
owns one prompt per edited page. A newer Open updates its destination.
A pending close or quit keeps its original meaning. Save arms one
follow-up action only after the worker accepts the request. Failure
clears that action. Revalidating the same page after reconnect keeps
the dialog usable. The known external-change warning now wraps below
the document header. Other save diagnostics retain the backend wording.

The [consecutive document checks](gnome-native-desktop-check.md#reproduce-consecutive-document-opens)
ran on Ubuntu 26.04.1 in private GNOME Wayland sessions with simulated
providers. Each navigation profile passed 17 checks. The test replaced an indexing
request, retained a chat draft and checked Cancel, Save, Discard, document
close, Alt+F4 and Escape. A conflicting disk write preserved both versions.
After restoring the fixture revision, a separate Save stayed in the editor.
The first large-type driver expected Save on the header. The 20 px
interface and 24 px content profile moves it under More actions. The
rerun exercised the overflow using the shared workspace driver.
The two visits runs verified the destination and inline conflict notice,
kept Back usable, retried Save and opened the updated destination.

The debug discovery probes `runtime-recover` and `runtime-conflict`
stopped an owned gateway, held a close question across reconnection and
checked Save availability, cancellation, undo and stale replies.
The default and optional `reader-sdk-check` library runs passed 503 and
508 tests respectively, with four opt-in tests ignored in each.
Formatting and catalog checks passed. The optimized build emitted 158
warnings including deprecated libadwaita dialog methods. The package
passed verification for 2,521 entries. Its manifest SHA-256 is
`2f0c3825ff982ce340d93167a657f0ae7c3dc39b5431ab7fa79baa01997fdd96`.
All 670 links resolved. The gallery loaded 582 images at 1320 and 420 px
without horizontal overflow. The previous bundle and the initial failed
runs are under `/media/rui/studio-native-quality-build/tmp/r43-reader-guard-dec21/`.


The workflow used private files and virtual displays. Physical hardware,
live provider accounts, a new hosted matrix and consolidated user review
remain open. Main stays on Web Desktop.

## R4.3 Wayland activation and icon scaling — 2026-12-21

The [review bundle](gnome-native-desktop-check.md) uses GTK `9d3eebc`
with the previous gateway and renderer. Web Desktop stays on main.
See `review/index.html#monitor-scale` for full-window comparisons and
`review/monitor-scale/` for the activation and display records.

The chat toolbar on GTK `d070281` retained a blurred 1× image after
moving to a 2× output. The mask cache already distinguished scales.
GTK could keep the previous drawing node when the logical allocation
stayed the same. Studio now requests a redraw on scale-factor changes
for all shared Studio glyphs. The SVG paths and logical sizes are unchanged.

The final installed build passed eight transitions on an isolated Ubuntu
26.04.1 GNOME Shell with two virtual outputs at 100%, 125%, 150% and
200%. At 960 logical pixels the conversation and reader stayed side by
side. Both 2× captures passed the toolbar pixel test. Counting horizontal
changes above 70% of local contrast in the search, Files and Git glyph
areas yielded 0, 3 and 0 in the old captures and 14, 20 and 16 in the
new ones at the same positions. The test requires at least eight per
area. These counts are specific to this fixture. The original screenshots
were also reviewed at device resolution.

On four keyboard closes the next typed character arrived in the chat
composer and Backspace restored the draft. The other four closes used
the accessibility action after visiting the chat menu. The keyboard
and accessibility paths exercise different focus owners. The Shell
launcher, notification activation during and after a session, duplicate
suppression and private Orca speech logs passed. Orca announced the
composer, Settings and all three reader modes. The Chinese high contrast
browser workflow passed with 20 px interface text.

`1f187f4` extends the Ubuntu runtime job beyond dependency and math
checks to [installed desktop activation](gnome-native-desktop-check.md#installed-wayland-activation).
The driver requires a successful report from both launches. It verifies
same-process file forwarding, replacing a selected emoji and space after
Open, Tab into Preview on cold file launch, exact CRLF source, draft
retention, no model turns and owned process cleanup. Actionlint with
ShellCheck passed. The pre-existing standalone negated shell commands
could skip failure under errexit and now explicitly exit on failure.

The local equivalent used a private Ubuntu 26.04 userland with Mutter
50.1, no external networking, compiler or source checkout. Both a debug
pair and the final release passed with the separately archived test
driver. Release chat readiness took 2,947 ms and the subsequent cold
file launch took 608 ms in one run. Docker access was unavailable.
The local check used bubblewrap, a non-root profile and extracted
Ubuntu packages. It did not execute GitHub artifact transfer or container
provisioning. Missing audio, colord and locale services and transient
AT-SPI cache warnings were visible in the isolated environment.

An initial local mount setup lacked two mount points. An intermediate
debug package lacked the renderer manifest and licenses. Both stopped
before testing the application. Repeats with the complete inputs passed.
Formatting and 503 default and 508 SDK-enabled Rust library tests passed
with four ignored in each suite. The optimized build emitted 154 warnings.
The gallery loaded 576 images at 1320 and 420 px without horizontal
overflow and all 663 links resolved. Manifest SHA-256 is
`97c0d3472c0f7540bfb2695b27707cd13b1cf2034d8cde5184fef72c4554c024`. Local reports and
the previous package are under
`/media/rui/studio-native-quality-build/tmp/r43-ci-wayland-dec21/`.

Physical displays, GPU and input devices, live accounts, new hosted
platform checks and consolidated user acceptance remain open.

## R4.3 Browser address — 2026-12-21

The [review bundle](gnome-native-desktop-check.md) pairs GTK `d070281`
with the unchanged gateway from `7832391`. The Web reference remains
local main `7f8241e` including `015a585`.

On `e77608a`, changing the page title replaced an unsent address with
the loaded URI. Returning from Downloads lost focus. Switching tabs
lost both edits. The outer GtkEntry did not report the focus or the
direction of selection in its editable child reliably on GTK 4.22.4.

The active field now owns the edit. Switching tabs saves text, anchor
and caret in memory for the previous tab. Restoration reads the two
offsets from the GTK delegate and clears the shared undo history.
Closing a tab or exiting the private browser discards its edits. Only
submitted addresses go to the existing tab restore service. The
actual page URI remains visible in the footer after loading.

The optimized app ran under isolated GNOME Wayland on Ubuntu 26.04.1.
English light and Chinese high contrast dark with large type both passed
the loopback title update, Downloads return, tab switching, close,
selection extension in both directions, typed replacement and undo
isolation. A denied file URL stayed editable. Escape canceled it before
closing Find. A submitted redirect reached the final address. The saved
tab list excluded the edits. The draft stayed intact and no turn started.
See `review/index.html#browser-address` and `review/browser-address/`.

The optimized Find and workspace regressions passed. Debug browser
isolation, settings and saved comment tests passed. The Rust library
suites passed 503 and 508 tests with four ignored in each.
Formatting and the native translation snapshot passed. The release
build emitted 154 warnings. The gallery passed 656 link checks and
loaded 570 images at 1320 and 420 px without horizontal overflow.
The package manifest SHA-256 is
`0996df8d12fb22a29cce2767462b9f4d7e052f5856a2544f8981bdce9c71b4c8`. Logs and the earlier package are under
`/media/rui/studio-native-quality-build/tmp/r43-browser-address-dec21/`.

These checks used private virtual displays and simulated providers.
Physical display, GPU, input device and live account checks, fresh
hosted CI and consolidated user acceptance remain open.

## R4.3 Browser find — 2026-12-21

The [review bundle](gnome-native-desktop-check.md) pairs GTK `e77608a`
with the unchanged gateway from `7832391`. The Web reference remains local
main `7f8241e`, including GitHub main `015a585` checked during this run.

With GTK `b680705`, Escape left Find open, the arrows were enabled before
a query and the test page observed no selection change after Enter or
Shift+Enter. Tab selection called search even while the bar was closed.
The new browser uses the reader's GTK FindBar, workspace Ctrl+F binding
and composition guard. WebKit handles page search. The selected tab owns
the active search. Closing the bar ends it, reopening restores the query
and exiting the private browser clears the text and case toggle.

The optimized release ran on Ubuntu 26.04.1 with isolated GNOME Wayland
virtual displays. The local page reported actual selection changes across
three paragraphs. Both English light (1600 × 1000) and Chinese dark high
contrast (1280 × 850, 20 px interface) passed Enter, Shift+Enter, F3,
Ctrl+Shift+G, button navigation in both directions, wraparound, case,
literal trailing space, no match, Escape, reopening, tab return, browser
exit and draft preservation. No provider turn started.

An early version split the English count over two lines and moved the
buttons when there were no results. The final bar reserves count space
and lets the input shrink before wrapping the group. Previous, Next and
Close stayed 34 × 34 at y=66 in English and y=106 in Chinese across
empty, matching and missing queries. See `review/index.html#browser-find`
and the geometry and selection traces in `review/browser-find/`.

The debug browser and saved browser comment tests passed. The HTML test
initially waited for a digit zero after the shared empty result changed
to “No matches found”. It passed after checking that exact localized
message and both disabled buttons. An initial combined test process exited
with status 143 before the workspace report. The separate repeat passed
browser downloads, chat editing, sidebar collapse, favorites and archive
recovery. Default and optional SDK Rust library tests passed (503 and 508,
four ignored each). Formatting and the translation snapshot passed.
The release build still emitted 154 warnings. Local logs are under
`/media/rui/studio-native-quality-build/tmp/r43-browser-find-dec21/`.
All 649 gallery links resolved. At 1320 and 420 px the gallery loaded all
564 images with no horizontal overflow. The delivered `SHA256SUMS` has SHA-256
`a4deea75e17343590a6264e0e8e92d0a409185a45beb4dbbccfc7e61a2649963`.
Physical hardware, live provider accounts, fresh hosted CI and consolidated
user review remain open.

## R4.3 Desktop focus and sidebar — 2026-12-21

The [review bundle](gnome-native-desktop-check.md) pairs GTK `b680705`
with gateway `7832391`. Opening a Markdown file in a new window formerly
sent Tab to Find in conversation in both English and Chinese. The initial
focus is now on the document header. One Tab enters Preview. The normal
chat launch still accepts typing while history loads. A later desktop
Open keeps the existing draft selection.

In the previous 1280 × 850 launch, the project heading occupied y=134–151
above a list beginning at y=153. Both launch and restart reproduced the
clipping. The sidebar now restores the top after GTK lays out the new
rows when the list was at the top and the selection was empty or first.
In the optimized build the first heading ran from y=157 to 174 on both
launch and restart. With 20 px interface text it ran from y=163 to 186
in a viewport starting at y=159. One wheel event moved the next project
from y=404 to 342. It stayed at y=342 when another session completed.
The first test tried to measure the initial heading after it scrolled
out of the GTK accessibility tree. The regression now uses the project
that remains visible through the scroll and notification.

The [isolated Ubuntu 26.04 runtime](gnome-native-desktop-check.md#optional-isolated-ubuntu-runtime-check)
opened a 115-byte Markdown file from a private installation on rotational
storage. Neither CLI was present. All times are milliseconds. The entry
marker, accessible application and reader columns count from process
launch. The GTK paint column counts from native entry.

| Run | Entry marker | GTK paint | Accessible application | Reader |
| --- | ---: | ---: | ---: | ---: |
| 3c5641f cold 1 | 2819 | 5931 | 8725 | 9881 |
| 3c5641f warm | 53 | 1277 | 1314 | 1670 |
| 3c5641f cold 2 | 3076 | 5340 | 8402 | 9561 |
| b680705 cold | 3380 | 5304 | 8711 | 9804 |
| b680705 warm | 52 | 1253 | 1314 | 1688 |
| b680705 warm Chinese dark | 53 | 1230 | 1264 | 1550 |

The first two cold tests used the previous GTK binary with fresh profiles
and private copies of system libraries and executables. GTK and WebKit
showed zero resident pages before each cold run. A warm run reused cached
files with a fresh profile. The earlier 15-second timeout remains
unexplained. Cold file reads contributed substantial delay in these runs.
These observations do not measure a physical display or the cost of
Markdown parsing in isolation.

The release passed 74 navigation and workspace checks under isolated
GNOME Wayland displays. Installed D-Bus Activate and Open, notification
handling, cold reader keyboard focus and the existing-window composer
selection passed. Default and optional SDK Rust tests passed (503 and
508 respectively, four ignored per configuration). Native formatting,
the translation snapshot and 28 Python tests passed. The package
verifier passed. All 642 gallery links resolved. Screenshots loaded
without horizontal overflow at both 1320 and 420 px.

Local run logs are under
`/media/rui/studio-native-quality-build/tmp/r43-cold-timing-dec21/`.
The SHA-256 of the delivered `SHA256SUMS` is
`99330a4a7a6bef3d32b24c66de19e0c4165d1e46f6ed276b251bbdb24aa48681`.

See `review/index.html#desktop-focus` and `review/desktop-focus/` for the
screenshots, timing reports and executable hashes. Hardware, external
provider accounts, fresh hosted CI and user acceptance remain open.

## R4.3 Linked document returns — 2026-12-21

The [review package](gnome-native-desktop-check.md) pairs GTK `3c5641f`
with the unchanged gateway from `7832391`. The previous build restored
Back to index.md after switching away from the linked document and back.
GTK now keeps only the current document in the session. The [four-entry
Back history](document-link-navigation.md) survives reload within a visit.
The host return to Files or Git Review is independent of those links.

When a file row with keyboard focus opens Markdown, the reader header
takes focus so Tab can reach Preview directly. Previously, Tab could
traverse the conversation and scroll it from turn 8 to turn 3. The
reader leaves the composer alone when it already has focus.

On Ubuntu 26.04.1 with isolated GNOME Wayland displays the optimized
build passed 84 navigation checks. These comprised 33 general, 15
session workspace, 11 linked document, 11 Git Review and 7 focus checks
at each of two text sizes. English and Chinese reader workflows covered
reload, undo and unsaved changes. Installed D-Bus activation and file
opening passed on cold launch. Rust tests passed in the default build
(503) and optional SDK configuration (508), with four ignored in each.

Installed Codex CLI 0.174.0 and OpenCode 1.18.31 used private loopback
models for 12 and 10 requests respectively. Both clients finished
consecutive turns without manual Stop, paused their queue on interruption,
resumed once and restarted without replay. Codex also passed live Steer
and shared daemon checks. Native formatting and the translation snapshot
passed. Clippy completed with warnings.

The [independent Ubuntu 26.04 runtime](gnome-native-desktop-check.md#optional-isolated-ubuntu-runtime-check)
had neither CLI. Its first English run timed out after 15 seconds waiting
for the reader via AT-SPI. The captured accessibility tree was empty.
Two subsequent English runs and one Chinese dark run passed at the same
timeout, including local edits, saved Preview and reconnect. The initial
delay remains unexplained. The test container had no physical GPU.

See `review/index.html#session-links` and `review/session-links/build.json`
for screenshots and executable hashes. The gallery loaded all 552
captures at 1320 and 420 pixels without horizontal overflow. Historical
groups retain their original build identities. Physical input, hardware
and live provider checks, fresh hosted CI and user acceptance remain open.

## R4.3 Embedded reader language and contrast — 2026-12-21

In the optional [read-only GTK integration](design/gnome/marknoria-sdk-review.md),
changing Studio's language now updates the open table, column picker and
outline without reopening the document. The dark outline covers the text
underneath it. A screenshot regression failed on both earlier captures.
On Ubuntu 26.04.1 GNOME Wayland the temporary experiment passed 32 dark
and 23 light checks. The original archive still clips the English table
toolbar. The default reader remains unchanged.

The optimized review package below passed 12 Chinese high-contrast
outline checks at 1280 × 800 and 39 large-type model catalog checks.
The default and optional SDK Rust suites passed 503 and 508 tests
respectively, with four ignored in each. Both desktop profiles ran on
private displays without live provider accounts.

## R4.3 Live session status — 2026-12-21

The [review package](gnome-native-desktop-check.md) pairs GTK `680f7e6`
with gateway `7832391`. On the previous build, a settings change switched
the composer to `target-model` and `low` while the open `/status` dialog
continued to describe the previous model. The dialog now updates only
changed values in place and closes if its session changes. The copy
action reads the same GTK labels. The dialog follows content height
within its scroll limits. The layout check now includes the last value
when the single-line placeholder turns into a nested usage report.

On an isolated Ubuntu 26.04.1 GNOME Wayland display, the installed
`--model-catalog` workflow passed 39 checks in each of two profiles,
light and large-text dark. The open dialog followed a model change and
a partial tier update. Two sessions reported 4,242 and 9,090 tokens.
Only the selected session's 4,242 appeared in the dialog and clipboard.
Ordinary navigation passed 33 checks. See `review/index.html#status-live`
for captures and `review/status-live/` for the build and test records.

The default and optional reader SDK Rust suites passed 503 and 508
tests respectively, with four ignored in each. The full debug workflow
passed on Wayland, including command-palette and inline status, queue
recovery, documents, diagrams, terminal, Git, OpenCode and restart. For
`scripts/smoke-gnome-native.py`, put the debug GTK binary in a private
copy of the complete native bundle alongside the gateway, Mermaid worker,
PlantUML, D2 and PDFium. Running the binary directly from a bare debug
directory caused the diagram check to time out on missing renderers.

The previous CLI results below apply to their original build. Physical
devices, live accounts, hosted CI and consolidated review remain open.

## R4.3 Model inheritance — 2026-12-21

The earlier [review package](gnome-native-desktop-check.md) pairs GTK `62ac046`
with the unchanged gateway `7832391`. Previously, a resumed session
could display “Default model” and “Default effort” even when Codex
reported both values. The composer and `/status` now prefer explicit
choices, then observed session settings, then the applicable catalog
defaults. A different model cannot reuse the previous model's observed
effort. A tier-only update preserves the model. The first picker row
returns to inheritance. Observed values stay out of saved overrides.

On Ubuntu 26.04.1 with isolated GNOME Wayland displays, the installed
navigation workflow passed 33 checks. The model catalog workflow passed
34 checks each in light and large-text dark mode. Each sent three turns
to a local fixture. The inherited turn contained only `threadId` and
`input`. The other two checked explicit Standard and Fast choices.
The Router unread workflow preserved the provider ID while translating
the unknown effort and request status.

With a short selection, the inherited option had wrapped to 187 px high
at 20 px text. The menu now reserves space independently of the closed
control. All five measured entries per run fit on one line, 19 px in
the regular profile and 24 px with large text. The debug layout workflow
passed 20 cases, including wrapping a long multilingual model ID. See
`review/index.html#model-inheritance` and `review/model-inheritance/`.

Installed Codex CLI 0.174.0 and OpenCode 1.18.31 completed 12 and 10
requests respectively against private loopback models. Codex showed
the inherited model after resume, refresh and restart. Both exercised
automatic follow-up and manual queue pause across restart. The default
Rust suite passed 503 tests and the optional reader SDK suite passed
508, each with four ignored. The package retains Studio's GTK reader.
Physical devices, live accounts, fresh hosted CI and consolidated user
review remain open.

## R4.3 Model selection — 2026-12-21

The earlier [review package](gnome-native-desktop-check.md) pairs GTK `1e5b105`
with gateway `7832391`. The native model picker omitted entries identified
only by `id` or `modelID`. On the previous release this also left Fast
visible for a model with an empty tier list. The picker, composer and
`/status` now follow the model identity and tier rules in main's
`ui-src/service-tier.mts` at `7f8241e`. An explicit model change retains
compatible effort, otherwise selecting a supported default or clearing
the override. Loading the catalog leaves stored preferences untouched.

Session status uses aligned fields with selectable values. Copy includes
the localized labels and unmodified values. A fixed height clipped the
last rows with 20 px interface text. The dialog now sizes to its content
and scrolls when available space runs out. The captions and values
share a GTK baseline so mixed Chinese and Latin text aligns on the
first line of a wrapped value.

On Ubuntu 26.04.1 with a private GNOME Wayland display, run
`scripts/smoke-gnome-navigation.py BUNDLE --model-catalog` with and
without `--large-type`. The light and dark runs each passed 19 checks.
Each verified the actual Standard and Fast requests to an isolated
provider, draft recovery, English and Chinese clipboard contents, and
field geometry. The installed bilingual workflow passed. Before the final
GTK text baseline adjustment, ordinary navigation passed 33 checks and
the installed supervision workflow passed. Codex CLI 0.174.0 and OpenCode
1.18.31 made 12 and 10 requests to private loopback models respectively.
These four reports identify the preceding GTK binary `6f4a3d159d5f`.
The current GTK SHA-256 starts with `c0f7daa8d648`. See
`review/model-catalog/` for the checks and eight screenshots. The gallery
loaded all 537 images at widths of 420 and 1320 px without horizontal
overflow. All 617 links resolved locally.

The default Rust suite passed 502 tests and the optional reader SDK
suite passed 507, with four opt-in tests skipped in each. The package
uses Studio's native reader. The SDK limits below, physical input,
live accounts, hosted CI and consolidated user review remain open.

## R4.3 Read-only document links — 2026-12-21

In the optional GTK SDK build, following `#L12` used to display the correct
line while replacing the read-only widget with an editable reader. The
[SDK navigation checks](design/gnome/marknoria-sdk-review.md) now verify
the original grant, mode, position and return action. A same-file link
keeps its immutable content after an external change. A link into a
second document finds a duplicate heading on the second outline page and
returns to the original line. Missing headings preserve the current view.

On an isolated Ubuntu 26.04.1 GNOME Wayland display the unmodified SDK
passed 23 navigation checks. The overall result failed because Copy and
Wrap fell outside the window. The geometry check also caught both with
an empty GTK log. The temporary experiment passed 25 checks including
opening and closing a copy of the 15,393,870-byte report. Its original
checksum stayed unchanged. The experiment remains outside the release.

The native suite passed 500 tests with the default features and 505 with
`reader-sdk-check`. Each skipped four opt-in tests. Rust formatting,
catalog generation checks and installer verification passed. The optimized
review package still uses Studio's native reader. Its English light and
Chinese dark visits exercised same-file and cross-file links, Back, source
scrolling, unsaved edits and undo. The local reports are under
`/media/rui/studio-native-quality-build/tmp/r43-sdk-navigation-dec21/`
in `visits` and `visits-zh`. Physical input, real account use, hosted CI
and consolidated user review remain open.

## R4.3 Queue language — 2026-12-21

The previous review bundle paired GTK
`cd4d670` with gateway `7832391`. Previously a paused queue used a literal
label for every error. Studio now distinguishes application messages,
localized messages with a literal detail and unmodified provider errors.
An exact match between provider text and an interface label stays literal.
The native catalog adds 31 entries. The on-disk queue format is unchanged.

The installed desktop and CLI checks described [below](#r43-opencode-session-errors--2026-12-21)
ran again with the same CLI versions and request counts. On a private
Ubuntu 26.04.1 Wayland desktop, each error fixture also opened Settings,
switched to Chinese and returned to English with the same draft and pending
follow-up. Normal and large type passed ten checks each. With stale-turn
and ordinary navigation this gives 75 checks. The packaged Favorites
fixture and installed supervision test also passed. The server error
case used a controlled event stream and the CLI tests used private
local models. See `review/queue-language/` for reports and six captures.

The first language test used the English accessible name after switching
to Chinese. The corrected test checks the same input object across both
switches and verifies its exact contents.

The native suite passed 500 tests with four opt-in tests skipped.
Formatting, the translation catalog check and Clippy completed. Clippy
still reports warnings. The isolated installer test passed. The offline
gallery loaded all 529 images at 420 and 1320 pixels without horizontal
overflow. The GTK binary SHA-256 is
`4acaf8545eafb77cd9d767f3ce3726901e076d7f4212312f1fb1831e6d024574`.
The SHA-256 of SHA256SUMS is
`1d6ddcb5af7d05572109da08d1a9f7170daee30ff0c88d0d2c1cbe01980c75f1`.

The independent branch preserves Web main. Physical hardware, live
provider accounts, fresh hosted CI and consolidated usability acceptance
remain open. The package uses Studio's native reader. The optional
[GTK reader SDK](#r43-gtk-reader-in-the-full-desktop--2026-12-21)
still needs a toolbar fix for narrow panes. The upstream native-desktop branch
remained at `15db75c` when checked.

## R4.3 OpenCode session errors — 2026-12-21

The previous [review package](gnome-native-desktop-check.md) contained native
`374f87c` and the same managed gateway from `7832391`. Web Desktop and both
main refs are unchanged. The [main sync record](#main-sync-checkpoint-1--2026-12-18)
lists the ported changes through local `7f8241e`, including upstream `015a585`.

A private OpenCode event fixture reproduced a stuck turn on the earlier
optimized build. After busy and session.error without idle, the old GTK
client paused its queue but still showed Active 1 and Working. The adapter
now reports one failed completion to the existing turn observers. A late
idle leaves the failure label intact. Error and failed statuses end the
turn. Active and retry keep it open. An assistant message ending alone
does not release it. A failed queued request that never reached busy
still waits for acknowledgement and durable dequeue before settling.

On Ubuntu 26.04.1, a private GNOME Wayland session checked the optimized
application through GTK controls. See `review/index.html#session-errors`
for the before and after captures and `review/session-errors/` for results.

- Both normal and large type passed eight checks each. The queue stayed
  paused, Send returned and the draft survived. A background error did
  not change the selected Codex conversation with the same session ID.
- The stale-turn suite passed 22 checks. The ordinary session list,
  filtering, switching, deletion and restart suite passed 33 checks.
  The installed supervision test also checked queue ordering and Stop.
- Installed Codex CLI 0.174.0 and OpenCode 1.18.31 made 12 and 10 requests
  respectively to private loopback models. Both completed successive turns,
  refreshed an active session with a pending message, dispatched it once,
  and retained a paused queue through restart until explicit Resume.
  Codex also accepted a concurrent CLI turn on the shared daemon and a
  live Steer. The error-only reproduction above uses simulated events.
  No external provider account was involved.
- All 499 default native tests passed. Four opt-in tests were skipped
  in this run. Formatting, Clippy with warnings, package checksums,
  isolated installation and offline gallery checks passed.
  The executable SHA-256 is
  `32ee086ab9919f2501cc4e0099b6a4a9e84b5f25ac10663e91b64fecd8d2447e`.
  The SHA-256 of SHA256SUMS is
  `be7a525c7f30baabfae04e2e12fc42ef7f3c26a6a8b79b4d70024401d3e08418`.

Physical displays, GPU and input devices, live accounts, fresh hosted
CI and consolidated usability acceptance remain open. The optional
[GTK reader SDK](#r43-gtk-reader-in-the-full-desktop--2026-12-21)
has a separate toolbar constraint. The package uses Studio's native reader.

## R4.3 Managed gateway startup — 2026-12-21

The previous [review package](gnome-native-desktop-check.md) paired gateway
`7832391` with the unchanged GTK executable from `08c7dff`. The native child
locks its profile and loads configuration before announcing its endpoint.
SQLite initialization runs on a blocking worker. Authenticated operations
that use the session database wait for the shared migration. Discovery and
document requests can proceed. A failed migration can be retried. Standalone
Web and Tauri still initialize their stores synchronously.

A configured controller can create new Router tables in the session transaction.
A savepoint isolates optional Router errors. Counting an empty Favorites store
and restoring unchanged native preferences no longer trigger writes. WAL,
the 15-second handshake deadline and authentication remain unchanged. All
219 route registrations matched the preceding source, including body limits.

### Installed launch comparison

Each launch used an isolated profile, the same GTK executable, private
providers and a copy of the same 15,393,870-byte report. The two gateways
alternated first place in each pair. The metric includes application launch,
typing a draft and observing Preview and the assistant history through AT-SPI.
It excludes installation. Values below are medians in milliseconds.

| Profile storage | Pairs | Previous | Current |
| --- | ---: | ---: | ---: |
| External disk | 4 | 2595 | 2568.5 |
| tmpfs | 2 | 2571 | 2656 |
| tmpfs with 200 ms per gateway sync | 2 | 4902 | 2823.5 |

On external storage, the child handshake fell from 313–364 ms to about
13 ms. The normal launch results are mixed. In the delayed trials, strace
injected latency into each fsync and fdatasync of the test gateway.
The observed sync count over each process lifetime fell from 22 to 9.
A preliminary run reached Preview and a draft before history arrived.
The table uses only reruns with the stronger history check. No model turn
or Web content process was observed during these launches. In a separate
run of the delivered package, activating the same file through the desktop
entry after history and the draft were visible took 682 ms to Preview.

### Regression scope

- The startup probe tested fresh and legacy profiles, restart, concurrent
  readers, anonymous requests, migration errors, recovery and Router rollback.
  With 500 ms per sync the endpoint appeared after 14 ms. The stored queue
  and options were available after 4521 ms.
- Fifteen workflows passed, covering documents and queries, Router and
  supervision, tables, Favorites, navigation and the large reader. The first
  Favorites run timed out on the return language shortcut and showed an
  unsupported history request. The rerun used the shared paginated provider,
  verified history and checked active window focus before Ctrl+comma in
  both directions. This does not isolate the cause of the first timeout.
- The dark reader passed 17 checks including pointer resizing. The report
  copied all 215,284 bytes from line 1812, column 2. LF and CRLF files over
  32 MiB reached line 19818 and passed explicit paged saves. Sampled process
  peaks were 370,400 KiB for GTK and 68,980 KiB for the gateway.
- The installed passive HTML test opened the menu with Menu and Shift+F10,
  invoked translation via AT-SPI with a private utility, and checked clipboard,
  original bytes and draft retention. The separate debug list fixture verified
  three wheel interruptions of pending alignment in both directions.
- Rust tests passed for the gateway (291) and default Web Desktop (303),
  with two ignored in each configuration. The optional SDK export check
  passed. Formatting passed and Clippy completed with warnings. The installer
  passed updates, checksum rejection and preservation of unrelated files.

See `review/startup-storage/` for the measurements and build identities.
Screenshots in `review/table-actions/` still apply to this GTK build.
Gateway SHA-256 is
`dc75f7ab3563f2f3833c88f2a75e9b28107a0990c256bffaa11dadc5fd40957c`.
SHA-256 of `SHA256SUMS` is
`cf42664c2ab0f566a48179d5f1d56105fb24b3aa8ac262185ee592c25bcf30ee`.
Private virtual Wayland displays on Ubuntu 26.04.1 covered these runs.
Physical input, display and GPU behavior, live provider accounts, fresh
hosted CI and consolidated usability review remain open. The optional GTK
SDK toolbar limitation below remains separate. GitHub main was `015a585`
and local Web main was `7f8241e`. Neither was changed.

## R4.3 Markdown table actions — 2026-12-21

The [desktop review](gnome-native-desktop-check.md) starts with the
production GTK reader at `08c7dff`. It uses Studio's existing MarkNoria
data and native page model. Copy reads the selected cell's complete plain
text. A long cell still has a bounded preview and a paged full-text dialog.
The reader shares its Wrap control with chat. Wrap follows the table across
pages, Source and session changes. Selection clears when a page is replaced.
A new file revision starts with fresh state. The separate GTK SDK build
still needs the narrow-toolbar fix described below.

Four private GNOME Shell runs passed 58 checks. They covered a real pointer
drag at both font sizes, full Unicode clipboard equality, the row height
after reflow, chart availability, restored drafts, a 101-row table and
Chinese high contrast. An early large-type fixture waited for a third row
that could be below the viewport. The final check waits for the first row
and the Wrap control, then measures the row after each action. All 20 chat
table and code checks passed. The interface run captured 20 screens.
The review page includes ten new screenshots from generated fixtures only.

The installed application opened a private copy of the 15,393,870-byte report.
The full-cell dialog at line 1812, column 2 copied all 215,284 bytes.
Both 32 MiB LF and CRLF documents passed TOC jumps to line 19818, table
search, column filtering, paging and explicit paged saves. The full run
observed 5,259 ms for the report including startup and draft entry,
then 819 and 622 ms for the generated files in the running application.
Peak sampled RSS was 372,496 KiB for GTK and 73,596 KiB for the gateway.
These are process totals. No Web content process or model turn was observed.

The first observation was slower than the preceding review build. To
check repeatability, we alternated installed launches with fresh profiles
and the same report. Times are milliseconds from process launch to AT-SPI
confirmation of both a typed draft and Preview. They exclude installation.

| Profile and installation | Previous GTK | Current GTK |
| --- | --- | --- |
| External disk, previous first in each pair | 4592 / 4855 / 7010 | 5605 / 5669 / 6710 |
| tmpfs, matched runtime, current first in pairs 1 and 3 | 2542 / 2403 / 2383 | 2615 / 2210 / 2600 |

The new median was 814 ms higher on disk and 197 ms higher on tmpfs.
Each comparison included a faster new run. This small sample does not
isolate a cause. On tmpfs the time from draft entry to Preview was
394–406 ms on the current build and 414–436 ms previously. Opening the
report via the desktop entry after startup took 549 ms on disk in one run.
The raw observations are in `review/table-actions/opening.json` and
`review/table-actions/matched-tmpfs.json`.

The 497 default tests passed. Of four opt-in tests, two diagram tests and
the Mermaid queue check ran separately. The public HTTPS test was skipped.
Four SDK snapshot tests, formatting, translation checks, Clippy, bundle
verification and installation checks passed. The release compiler emitted
154 warnings. Tests used Ubuntu 26.04.1 virtual Wayland displays and private
providers. Physical display, GPU, input, live accounts, fresh hosted CI
and consolidated user acceptance remain open. Web main stays at `7f8241e`.

| File | SHA-256 |
| --- | --- |
| GTK executable | `5f7ceb1040ab5deda99e4b06af0b9129bcc10e01116b2d5fefdd73ab37af261a` |
| SHA256SUMS | `5fde51572b3c978c54aa00a5afb6525e3a0962845286786083c1537bc3258945` |

## R4.3 GTK reader in the full desktop — 2026-12-21

At `12b8e11`, the optional SDK build can run the actual GTK application
with its managed gateway, session list, chat, composer and shared right
workspace. Studio authorizes and verifies the document, mounts one
read-only GTK widget and owns Back, Close and link resolution. The
[SDK review](design/gnome/marknoria-sdk-review.md) describes the test
profiles, source-line checks and open limitations. This is a development
build. With the unmodified archive, 17 navigation checks passed but the
table toolbar needed 669 pixels in a 546-pixel allocation. Copy and Wrap
were clipped. The patched run passed 19 checks, including opening and
closing the 15,393,870-byte report. Replaying both logs through the added
result check rejected the unmodified build. The optimized review bundle below and Web Desktop remain unchanged.

The native default suite passed 497 tests. Two additional diagram tests,
the separate Mermaid queue fixture, four SDK transfer tests, formatting
and the translation catalog check passed. Clippy completed with warnings.
The opt-in public HTTPS fixture was not run. The only GNOME display used
here was a private Wayland session on Ubuntu 26.04.1. Physical input and
displays, live provider accounts, fresh remote CI and user acceptance
remain open.

## R4.3 Reader frame — 2026-12-21

The [review bundle](gnome-native-desktop-check.md#start-on-the-build-machine)
is an optimized native application for Ubuntu 26.04 GNOME Wayland.
Open `review/index.html#reader-frame` for the seven images from that build and
`review/reader-frame/` for the reports. The [cold launch](#r43-cold-document-open--2026-12-20)
and older sets remain individually identified.

At `028b643`, the production reader and the external GTK compatibility
host share Studio's header, position and paging controls. The search bar
uses the native source viewer's controls. The default release keeps Studio's
native document engine with the existing MarkNoria Rust integration,
including editing. The [SDK checks](design/gnome/marknoria-sdk-review.md)
use separate, read-only development builds. The experimental fix and private library
are absent from the release. Unmodified M4 still clips five table actions
at 420 logical pixels and three at 500.

Visual inspection of the Chinese high-contrast profile revealed intersecting
rounded outlines between the last table row and the next code block.
At `cb7be63` the high-contrast panel outline is inset, with no change
to focus-visible offsets, the text size or widget allocations.
The outline-tree check samples the screenshot between two accessible labels.
It requires two visible edges with clear background between them.

Six private GNOME Shell runs passed 82 checks, including case and trailing
spaces in source search, light and dark themes, Chinese high contrast,
document startup recovery, outline folding, wide table position and
draft retention. The chat table and code suite passed another 20 checks.
The interface review covered conversation, reader, SVG, comments and
favorites. Discovery runs overlapped on separate virtual displays.
An early pixel test cropped the last cell at its boundary and missed
the outline. Including both labels in the sample reproduced the old
failure and showed six clear pixels on the fixed build. One combined initial run
terminated with signal 15 during wide table search without an application
error in the log. The cause remains unknown. The final
package evidence uses sequential runs after compilation.

An isolated installation opened a private copy of the
15,393,870-byte report and copied 215,284 bytes from line 1812, column 2.
Both generated 32 MiB tables (LF and CRLF) reached line 19818 and passed
explicit paged saves. The original report checksum was unchanged.
Observed opening times were 2,591, 815 and 657 ms respectively in this
single run. The GTK and gateway peak RSS samples were 380,316 and
69,640 KiB. These are process totals, not memory attributable to a file. No
Web content process or model turn was observed in that test.

The default suite passed 497 tests with four opt-in tests skipped.
Two diagram tests, the Mermaid queue check and three gateway snapshot
tests passed separately. Formatting, localization, Clippy, package
verification, install and upgrade checks passed. The compiler still emitted
154 release warnings. Physical input, monitor and GPU checks, live account
workflows, fresh cross-platform CI and user acceptance are outstanding.
Local Web main remains at `7f8241e` with upstream `015a585`.

| File | SHA-256 |
| --- | --- |
| GTK executable | `5f91b5e317df981a3c9832937036fb692b822ee3b78d7505fbd486e983153277` |
| Gateway | `4969d56e9ab1c196d5781bfaa8da8b52a3dec719f1bcae915e30e2f46b2a4ab5` |
| Manifest with 2343 entries | `7fcc044010e1b68028b392976ff9423fe9f3c0f250767686f0483a68bb19f442` |

## R4.3 Cold document open — 2026-12-20

The previous build could read a Markdown file after the user had already
closed or replaced it during startup. The final Preview looked correct,
but an inotify watch on the retired files observed a read attempt after
the delayed gateway started. The GTK release at `0251035` retains the
latest target in the reader until the current gateway is available.
A launch failure now offers Reconnect in the reader. Retrying dismisses
the startup error without removing unrelated notifications. Desktop
activation and the workspace share the existing file type dispatcher.
This deferral applies to Markdown before the initial handshake.

The [startup checks](gnome-native-desktop-check.md#reproduce-cold-document-open)
ran on Ubuntu 26.04.1 with private Wayland sessions and isolated providers.
Across 10 navigation runs, 115 checks passed. The waiting, close,
replacement and retry cases kept the draft, started no model turns and
observed no opens of retired files. GNOME text scaling at 125% covered
the failure state before the application's own typography loaded.
See `review/index.html#cold-open` and `review/cold-open/` for the release
screenshots, regression evidence and build hashes.

The installed package passed cold D-Bus activation and Open, the
15,393,870-byte report on a private copy, selection and copying at line
1812 column 2, and 32 MiB LF and CRLF table navigation and paged edits.
The original report checksum was unchanged. No Web content process was
observed in the large-document runs.

Three alternating fresh-profile launches per build used the same report.
Times below run from process launch through AT-SPI checks. The second
measurement includes the first. Neither measures physical first paint.

| Installed GTK | Draft entered, ms | Draft and Preview ready, ms |
| --- | --- | --- |
| `45bd512` | 3,895 / 5,874 / 6,381 | 4,467 / 6,271 / 6,789 |
| `0251035` | 2,652 / 1,968 / 2,004 | 3,143 / 2,378 / 2,424 |

Opening via the desktop entry after chat was ready took 713 ms in a
separate run. During concurrent testing, the full workflow's initial
check took 8,489 ms, including session selection and draft entry.
The small sample and variable load preclude a general speed guarantee.
The first combined navigation job exited with status 143 after recording
its last pass. A separate rerun of Chinese high contrast, retry, close and
replacement completed with status zero.

Formatting, translation checks and 497 default tests passed. Four were
ignored by default. Two diagram tests and the Mermaid queue test passed
separately. Clippy completed with warnings. Five debug discovery runs
covered startup retries, replacement, permanent failure and runtime
recovery with and without an edit conflict. Installation, upgrade,
integrity and the gallery at widths 420 and 1,320 passed. The gateway
is unchanged. The [MarkNoria GTK SDK review](design/gnome/marknoria-sdk-review.md),
physical input, physical display scaling, live accounts, fresh hosted CI
and consolidated user acceptance remain open.

| File | SHA-256 |
| --- | --- |
| GTK executable | `38ab4a6de3d3a1401e5628f0e5032fff44a13d175c2e39475b58603d1afc92ee` |
| Gateway | `4969d56e9ab1c196d5781bfaa8da8b52a3dec719f1bcae915e30e2f46b2a4ab5` |
| Manifest with 2,325 entries | `f18945a1c3bfa1ddc0699b2f2828e925ad078549656d68ed71f92695c83997c7` |

## R4.3 First draft — 2026-12-20

With no saved chat, the first selection replaced early typing with an
empty per-session draft. Creating the first chat also cleared the buffer.
Both failures reproduced with keyboard input on Ubuntu 26.04.1 under
private GNOME Shell on Wayland. The release at `45bd512` keeps the live
buffer until the first ordinary session claims it. While viewing archives,
an unassigned draft stays in memory. A saved session being restored owns
its draft even while the catalog is loading. Drafts remain process-local.

Eight runs of the [navigation checks](gnome-native-desktop-check.md#reproduce-first-session-input)
passed 99 assertions using isolated providers. These include first selection
directly and after visiting archives, creation, slow gateway and history,
search focus, large type, Unicode selection, and Codex and OpenCode chats
sharing an ID. No model turn was submitted. See `review/index.html#first-draft`
for five screenshots and `review/first-draft/` for the reports and binary hashes.
With diagnostics off, a fresh installed profile reached draft entry in
1,878 ms. Opening a private copy of the 15,393,870-byte report then took
551 ms to accessible Preview. The original checksum and draft were unchanged.

### Startup timing observations

An earlier release with instrumentation only (`bcc6e099a51b`) ran six
fresh profiles with timing enabled and one with timing off. In the slow
sample GTK completed its first paint phase at 1,955 ms. The gateway
handshake completed at 5,963 ms, history at 6,409 ms and draft entry
at 6,443 ms. Subsequent document activation took 715 ms. The other five
timed handshakes completed within 775 ms of entry. These observations
separate two delays without identifying the cause of the earlier 9,909 ms
sample. A GTK paint phase does not establish physical display latency.

Twelve separate gateway-only trials on the external volume used a seeded
turn-options database. Tracing only file sync calls showed nine calls
totaling 301–362 ms on first launch and zero on restart. Startup to the
first output line took 324–385 ms and 18–20 ms respectively. These trials
did not reproduce the multi-second delay. Durability, handshake timeout
and automatic GTK renderer selection are unchanged.

Formatting and 497 default tests passed. Two isolated diagram checks
and the Mermaid queue check passed separately. Clippy completed with
warnings. The public HTTPS test was not repeated. Installation, upgrade,
integrity checks and gallery widths 420 and 1,320 passed. The normal
gateway and reader are unchanged. The separate [GTK SDK review](design/gnome/marknoria-sdk-review.md),
physical input and displays, live accounts, updated hosted CI and user
acceptance remain open. Web main remains at `7f8241e`, including the
GitHub main tip `015a585` checked on this date.

| File | SHA-256 |
| --- | --- |
| GTK executable | `eb1b613df5574b18c289c87057aa346883c90058ca50f8d01e2f962d7b9d66b9` |
| Gateway | `4969d56e9ab1c196d5781bfaa8da8b52a3dec719f1bcae915e30e2f46b2a4ab5` |
| Manifest with 2,297 entries | `bb0fc5fd486140b0dfec24b685e4a28212fe10762830eb7bb2416a42347b0e6f` |

## R4.3 Chat code layout — 2026-12-20

The previous release showed half of line number 2 below a one-line Rust
snippet. The five-line sample also received only 58 logical pixels. Its
last statement was hidden inside a small nested scroll area. The GTK
widget now uses the measured height of the wrapped lines after layout,
coalescing updates with the shared frame scheduler. The viewport stays
bounded at 340 logical pixels. A single final line ending no longer
creates a numbered row in the inline view. Copy code still uses the full
parser payload. The separate full-source pane keeps the original buffer.

On Ubuntu 26.04.1 with private Wayland displays and local fixture providers,
the optimized application passed all 20 chat table and code checks. The
five-line sample grew from 202 to 237 logical pixels on opening a document
and returned to 202 on close. Tab and Ctrl+End reached line 100 without
moving the 340-pixel pane. Normal and large type each passed 17 chat
return checks. The visible headings retained their coordinates after
restoring a cached chat and receiving an additional turn. Light, dark and
Chinese high contrast each passed 18 typography and layout checks. During
a simulated reply all 46 input samples appeared in the accessible text
within 36.5 ms of injection. This excludes the final display paint.

### Large document timing

The first document in the full reader check opens during startup. It
took 8,312 ms alongside a second desktop test and 2,852 ms in a separate
run, including session initialization and draft interaction. The new
[opening check](gnome-native-desktop-check.md#reproduce-markdown-snapshots)
activates a private copy of the same 15,393,870-byte report only after the
composer accepts a draft. It measures desktop activation through accessible
Preview text, mode controls, file name and footer.

| GTK build | First pair (ms) | Second pair (ms) |
| --- | --- | --- |
| Previous | 506, 596 | 514, 541 |
| Current | 378, 380 | 721, 549 |

Each group ran in previous, current, current, previous order. Each run
used a fresh isolated profile and document cache. OS caches were uncontrolled.
The second group shares the full reader check's readiness predicate.
The samples overlap and do not establish a speedup or a regression.
Process launch through draft entry ranged from 1,803 to 9,909 ms. The
cause of the startup variability is unresolved.

Both full runs verified outline jumps to 1,837 and 19,818, a 215,284-byte
clipboard copy at line 1,812, column 2, and explicit paged saves on the
generated 32 MiB LF and CRLF files. The original report hash was unchanged.
No model turns or Web content processes were observed. The normal gateway
was built without `reader-sdk-check`. The SDK remains under separate review.

Native tests passed 496 cases. Two engine tests and the Mermaid queue test
passed separately. The external HTTPS case was not rerun. Formatting passed.
Clippy completed with warnings. Private installation and the local screenshot
gallery at widths 420 and 1,320 passed. Physical input, actual accounts,
hosted CI and consolidated user review remain open.

See `review/index.html#chat-lines` for seven release screenshots and
`review/chat-lines/` for measurements and build identity. GTK source
`0ee28c9` and the timing fixture at `7e31b3d` are on the dedicated branch.

| File | SHA-256 |
| --- | --- |
| GTK executable | `f292738e1d0b299dc8642c53515d3d4caf25ec777b54cf1b01c33dd0f811d79e` |
| Gateway | `4969d56e9ab1c196d5781bfaa8da8b52a3dec719f1bcae915e30e2f46b2a4ab5` |
| Manifest with 2,279 entries | `206e24839d0c2f7af0cb5042871def1466f52f4c0af34bfc256a1f93b81cfc38` |

## R4.3 GTK SDK source transfer — 2026-12-20

The [separate compatibility host](design/gnome/marknoria-sdk-review.md)
now receives a single authenticated stream without building a gateway index.
This Linux endpoint requires a managed gateway built with `reader-sdk-check`.
That SDK check left the [earlier package](#r43-code-inset--2026-12-20) unchanged.
The fixed M4 build opened a 32 MiB CRLF table but rejected a long row in
the 15,393,870-byte review document after successful transfer. An experimental
patch passed the six targeted row checks. Narrow toolbars and GTK binding
compatibility remain open alongside the reader integration checks.

Local results were 495 native tests passed (4 ignored), 444 workspace tests
passed with `--no-default-features` (2 ignored), six targeted feature tests
and a separate ordinary-build route exclusion check passed. Clippy completed
with warnings. The new GNOME CI steps ran locally without the private SDK.
Hosted CI and physical desktop review remain outstanding.

## R4.3 Code inset — 2026-12-20

The previous package put the entire table 55 px from the reading edge
when a document also contained code. GTK now reserves line-number space
only inside the code, measuring the current font and painting visible
logical numbers with the code background. The Rust projection groups the
header with a layout break for nonempty blocks. This keeps initial spaces
and blank lines visible. Selection, quote resolution and bounded prefixes
exclude the break. Empty fences still have a single anchor.

On Ubuntu 26.04.1, three private Wayland runs of optimized GTK each passed
18 checks. The table started at 24 px in light, dark and Chinese high
contrast modes. At UI 20 and body 24 the code caption changed from 19 to
18, matching SQL and the column menu. Both wide-table visits passed all
nine checks, including scroll position and pager coordinates.

The debug GTK build with the same optimized gateway checked actual pixels,
blank lines, wrapping, source copies, accessible offsets and selection.
Initial injected drags timed out on Vulkan and OpenGL. One protocol trace
showed a delayed press followed by movement 13 ms later with no drag offer.
The private driver now allows time at each end of a held drag. This changes
test timing only. A normal run and both simulated offline runs then
transferred all 70 rows with 50 visible, from text and the leading margin.
Physical mouse, touchpad and compositor timing remain desktop checks.

The installed pair opened the 15,393,870-byte report copy in 2,783 ms
and the generated 32 MiB LF and CRLF cases in 826 and 678 ms. Time from
outline confirmation to the updated footer was 195, 471 and 467 ms.
These are individual observations, excluding outline browsing. Destinations
matched lines 1,837 and 19,818. The reference cell at line 1,812, column 2
copied all 215,284 bytes. Both generated documents passed explicit paged
save and draft retention. The original report hash was unchanged.
Peak sampled RSS was 376,540 KiB for GTK and 72,564 KiB for the gateway.
No Web content process or model turn was observed in the reader run.

The native suite passed 495 tests and four separate diagram and HTTPS
checks. The Rust workspace without default features passed 444 tests with
two ignored entries, a process helper and a CLI test. The latter passed
separately with Codex 0.174.0 and a private mock provider. Native Markdown
with highlighting and structured preview passed 118 tests. Web passed 753.
These counts overlap. Formatting passed. Clippy completed with warnings.
Private installation and the local gallery at widths 420 and 1,320 passed.
Physical GNOME sessions, real accounts, other platforms and current remote
CI remain unverified. This change uses Studio's existing GTK reader. The
[MarkNoria GTK SDK checks](design/gnome/marknoria-sdk-review.md) are separate.

Local package from `5b587a1` has three optimized split views and two
instrumented images under `review/index.html#code-inset`. The associated
measurements are in `review/code-inset/`. SHA-256 values follow.

| File | SHA-256 |
| --- | --- |
| GTK executable | `7b2749c43495dd5b1f99d87986fb71e0acfd233f0070d615461fdc90329064fe` |
| Gateway | `62a2fd38fcfc9e1950d8544cce2e9e5617d7d6b0eece51d741dfd7baf4a8ac35` |
| Manifest with 2,259 entries | `cf5eb0407e839aff1d140a275c5c85b6b85c70da940d2f006f585ad52f94b5fb` |

## R4.3 Table viewport — 2026-12-20

The [installed table checks](gnome-native-desktop-check.md#reproduce-table-viewport-checks)
exercise `86a4ece`. Optimized GTK SHA-256 is
`2a89c3b68dab9a80da7b3caed97a05ccdb0a8550620b363c613ebe6bf7e7daea`.
The gateway and rendering engines are unchanged. The 2,242-entry manifest
SHA-256 is `c4e8f4a50ea7cb2ef7842e38ba4fc0f7e8345fea7fc159ad4d73406815fedc31`. The local
`review/index.html#table-viewport` group has eleven screenshots.
`review/table-viewport/` contains the corresponding measurements.

On the previous installed build, switching sessions kept page two of a
101-row Markdown table but lost 130 horizontal and 165 vertical pixels.
The reader now keeps both scroll adjustments in the same bounded visit
as the page and column widths. Only 32 adjusted tables per visit can be
retained. A new document revision invalidates these positions. An explicit
search target takes priority. A different viewport size can clamp either
coordinate. No document text or hidden GTK tables are kept for restoration.

On Ubuntu 26.04.1 private Wayland displays, the following measurements
matched both after switching sessions and after Source → Preview.

| Type profile | Header x | Row relative to header | Previous and Next x | Button y |
| --- | ---: | --- | --- | ---: |
| Default | 914 | C060 at 209 px | 1189 and 1289 | 128 |
| UI 20, reading 24 | 914 | C058 at 231 px | 1261 and 1375 | 161 |

Both 34 × 34 controls kept their coordinates on the one-row last page and
on return. Reading the complete row count at the default split required
reducing the text buttons' horizontal padding. The large-font check also
exposed both column menus and SQL inheriting 24px bold reading text.
They now match the compact sidebar controls at 18px and weight 400.
The 11 and 14px interface settings both yielded 12px controls. Three
font profiles passed 16 checks each including existing code and emphasis
checks. Both table visits passed nine checks each. The English and Chinese
chart workflows and eight chat table checks passed.

One early run waited for an offscreen row after the fix had correctly
scrolled it away. The revised probe waits for an overlapping row, then
compares the original coordinates. One private run terminated with signal
15 before results and was repeated separately. A test that assumed exactly
two column menus missed a previous chat turn. The assertion now requires
both panes and verifies every exposed matching label.

The installed large-file run opened the 15,393,870-byte report copy in
3,202 ms and the generated LF and CRLF tables in 794 and 626 ms.
Return in the outline to the updated footer took 191, 459 and 454 ms
respectively. This timing excludes browsing the list. These are single
observations on a virtual display. Both generated files exercised explicit
paged editing, filtering and hidden-column search. The report cell on
line 1812 copied 215,284 bytes. The original checksum was unchanged.
One earlier combined run terminated with signal 15 during column selection.
The cause was undetermined. The figures are from a separate complete run.

Native regression passed 495 tests. Four opt-in diagram and HTTPS tests
passed separately. Clippy completed with warnings. The local Web suite
passed 753 tests. Package verification and gallery checks cover the local
delivery only. Account, physical input, GPU and cross-platform CI checks
remain separate. The independent MarkNoria GTK widget is still under
evaluation. The changes here apply to Studio's shipping GTK controls.

## R4.3 Replacing an opening document — 2026-12-20

The [installed checks](gnome-native-desktop-check.md#reproduce-consecutive-document-opens)
cover `6c24086` with unchanged gateway and diagram worker. Optimized GTK
SHA-256 is `db2d184d4681341ec685d3cdbcca03a0a63faca8fe0076545ed23ca39e7524b8`.
The 2,218-entry manifest SHA-256 is
`964aae587cb513f626686502e90f48c8e09cb07670c3a8637d9d67916d1dca90`.
See `review/index.html#replace-opening` for eight new captures and
`review/replace-opening/` for results. Earlier groups identify older builds.

The first attempt with shell processes and accessibility polling missed
the overlap. Two desktop Open calls on a private GNOME bus reproduced a
lost request on the previous release. The first 32 MiB file remained
visible. The reader now queues closure behind the previous read and
rejects stale replies. Earlier work may still take time to finish.
The installed release displayed the second document, preserved the
composer draft and passed the cancel and explicit-save checks. Both
languages passed navigation, changed revision, source position and undo
checks. A separate session test exercised Files and two terminal sessions.

One Ubuntu 26.04.1 private Wayland run measured the following times in
milliseconds. The outline sequence includes opening, keyboard traversal,
activation and dismissal. The last column isolates Return until the
accessible footer reports the expected line. It does not measure paint.

| Input | Open | Outline sequence | Target line | Return to footer |
| --- | ---: | ---: | ---: | ---: |
| 15,393,870-byte report copy | 2652 | 5853 | 1837 | 209 |
| 32 MiB LF table | 814 | 2850 | 19818 | 481 |
| 32 MiB CRLF table | 1045 | 2429 | 19818 | 472 |

Search and full copy at line 1812, column 2 returned 215,284 bytes.
The original checksum stayed unchanged. The generated documents passed
paged editing and explicit save. Peak samples were 386,560 KiB for GTK
and 70,320 KiB for the gateway. No Web content process or model turn
was observed in this run.

Native tests passed 495 default or 498 with the optional SDK check.
Four opt-in diagram and HTTPS checks passed separately. Both Clippy
runs completed with warnings. The local Web suite passed 753 tests.
Installation, tamper detection and gallery checks passed at this build.
Physical devices, real accounts and updated remote CI remain outside
these checks. The [GTK SDK experiment](design/gnome/marknoria-sdk-review.md)
at `5d9aed0` separately tests cancellable snapshot export. The standard
application retains its native reader pending binding, long-row and
narrow-toolbar compatibility.

## R4.3 Font roles — 2026-12-20

The [Wayland checks](gnome-native-desktop-check.md#reproduce-text-weight-and-split-checks)
cover `921e459` and `ecd9001`. The optimized GTK SHA-256 is
`70d32e37e8fd313e0bbc9d03a8c966f088f08d9c309b10759b6d8b75eec7e085`.
The gateway and diagram worker are unchanged. The 2,202-entry manifest
SHA-256 is `147114d5a3f0412bbdecde5f7ab1408e24c6294f95f316e75702b20328756ab0`. See `review/font-roles/` for eight screenshots, scoped
reports and the failing measurements from earlier builds.

The previous build exposed a weight of 700 for emphasized text with a
400 content setting. Chat, Markdown and table cells now use the configured
weight for each role and raise emphasis by one step up to 700. The first
development fixture lost emphasis spans in its plain text setup. Repeating
it through the reader exercised continuous and paged Preview, the last
page, selections, settings changes and restart. These checks inspect text
attributes. Actual glyph shapes depend on the installed fonts.

The layout probe initially checked only GTK minima and maxima, missing
Studio's 65% workspace cap. It also reproduced a jump to 933 pixels after
a font change and a subsequent request for 420. With 1,279 pixels available
the chat side now settles at 448. A pure GTK constraint change retains
the previous preference. All 20 development layouts passed. A separate
pointer test moved the split from 895 to 745 and returned from Files
with the draft and document intact. These development checks preceded
the final adjustment for the line number gutter.

A code block in Preview narrowed the text area without narrowing the
anchored toolbar or table. In the 1280 × 800 high contrast profile the
copy action reached the edge of the reading pane. After accounting for
the measured gutter, the action has 31 pixels to its right and the
table viewport has 25. AT-SPI on Ubuntu 26.04.1 private Wayland sessions
verified ten text runs, two insets, draft retention and no model turn
per profile. The three content/code weights were 400/500, 600/400 and
500/600. All eight chat table checks passed, including the last page.
The final optimized build also passed 33 navigation checks across two
launches using isolated Codex and OpenCode fixtures. The interaction
review included saved comments, return to source, SVG zoom, selection
across a table, paging and dark theme search. The page control stayed
at (1247, 429) with a 34 × 34 allocation. All 20 interface captures and
10 navigation captures were inspected separately from the gallery.

The installed pair opened a 15,393,870-byte report copy and two 32 MiB
fixtures with LF and CRLF endings. Open observations were 2,570, 923 and
1,220 ms respectively. Return to the destination line in the footer
took 198, 468 and 469 ms in this run. The original digest was unchanged.
The test copied all 215,284 bytes of line 1812, column 2. Both generated
documents passed explicit page saves. Sampled peak RSS was 389,552 KiB
for GTK and 68,196 KiB for the gateway. The test observed no model turn
or Web content process.

All 494 default native tests, four additional diagram and HTTPS checks and
753 Web tests passed. Clippy completed with warnings and the optimized
build emitted 154 warnings. Neither log identified changed Rust lines. Installation and integrity checks passed. All
459 gallery images loaded at 420 and 1320 pixels without horizontal overflow.
GitHub main remained at `015a585`, included in local Web main `7f8241e`.
Physical hardware, external accounts, fresh remote CI and user review
remain open. The [SDK limitations](#r43-markdown-snapshots--2026-12-20)
still apply.

## R4.3 Outline tree — 2026-12-20

The [Wayland checks](gnome-native-desktop-check.md#reproduce-outline-controls)
use code `e43d150`. The optimized GTK SHA-256 is
`3af15d16b2a488ceca209fc405332fed98312406fbcf32c30f83948152a573d0`.
The gateway and diagram worker are unchanged. The 2,183-entry manifest
SHA-256 is `8b91e9f87b9957feb7ac318e9fabfe447ca53c6e30cf0bf9a424a96355a23eba`. See
`review/outline-tree/` for eight screenshots of synthetic data and the
scoped reports. The installer and integrity checks passed. All 451 gallery
images loaded at 420 and 1320 pixels without horizontal overflow.

The previous build had a flat, indented list. This version reuses the
gateway heading index and creates GTK model objects on demand. The
100,000-heading model test requested the first and last rows and observed
two cached entries. This counts requests in the test, not viewport objects
or process memory. Filtering and folding still traverse the source index.

Click an arrow to fold a section without moving the document. Activate its
title to jump. Left and Right navigate parents and children as well as
collapsing and expanding. Filtering reveals matches under collapsed parents.
Clearing the filter or returning to the same revision restores the folds.
A changed document starts with its sections expanded. The first pointer
run caught GTK reusing the old parent arrow. Replacing the parent item
refreshes its icon and accessible action together.

On Ubuntu 26.04.1, private Shell sessions passed 13 checks each at standard
and large dark settings and 11 at 1280 × 800 in Chinese high contrast.
The compact test now checks the actual sidebar state. A combined run
ended with signal 15 and the independent rerun passed. The earlier
keyboard and session restoration suite passed 23 checks. With 10,000
headings, the two English runs observed 1167 and 837 ms to open Contents,
466 and 447 ms to filter and 279 and 270 ms from Return to line 19,999.
These are individual observations including accessibility polling.

The installed pair opened a 15,393,870-byte report copy and two 32 MiB
fixtures with LF and CRLF endings. Return to the exact destination took
198, 464 and 466 ms by footer observation. The original digest was unchanged.
The table test copied all 215,284 bytes of line 1812, column 2. Both
generated documents passed explicit page saves. Sampled peak RSS was
385,004 KiB for GTK and 68,760 KiB for the gateway. No model turn or
Web content process was observed in this test.

All 492 default native tests, four separate diagram and HTTPS checks and
753 Web tests passed. All-target Clippy completed with warnings and the
optimized build emitted 154 warnings. No Clippy diagnostic pointed at the
changed Rust lines. GitHub main remained at `015a585`, included in the
local Web reference `7f8241e`. Physical hardware, external accounts,
a fresh remote CI run and user review remain open. The GTK SDK limitations
in the [snapshot review](#r43-markdown-snapshots--2026-12-20) still apply.

## R4.3 Reader keyboard — 2026-12-20

The [installed checks](gnome-native-desktop-check.md#reproduce-reader-keyboard-navigation)
use GTK code `ec6535b` and the input test at `90af6a2`. SHA-256 of the
optimized GTK executable is
`522664348d3301bfc8d2a4d28a916f5bf6c712839895147bc7cd4da6e1c8f514`.
The gateway and diagram worker are unchanged. The 2,167-entry manifest
SHA-256 is `5d8575364c5b7fa9f0e052c80d93ae7f6aeebd11d76586405cce4be436251b74`. See `review/reader-keys/`
for ten synthetic screenshots, the previous build's failure and the new
test results. The local gallery loaded all 443 images at 420 and 1320
pixels without horizontal overflow. Installation and integrity checks passed.

The previous build filtered headings but Enter in the filter did not
activate the matching child. Now Enter uses the first direct match in
the filtered GTK model. Context ancestors remain visible. As on Web,
the drawer stays open. Escape returns focus to Contents and reveals the
full document. The test checks both the heading and paragraph glyphs
inside the preview viewport after dismissal.

Ctrl+F selects the existing literal query, including trailing spaces.
Enter submits a new query. Up and Down wrap in the results and keep
the text field focused even when the list is empty. Enter opens the
selected result using the same action as a click. Restoring a session
reruns a submitted search and restores the selected row for the same
revision and query. The session stores no result text.

On Ubuntu 26.04.1, private Wayland sessions with virtual monitors passed
23 checks each in light and enlarged dark modes, plus 15 conversation
search checks. The 80-section example jumped from line 291 to 167.
Search wrapped to the last hit on line 321 and selected line 9 after
returning to the first hit. Both IBus libpinyin and Fcitx 5 pinyin
confirmed Escape cancels composition before dismissing the reader
search. Each input test used one simulated model turn for the composer.

The first combined large-file run ended with status 143. A separate run
checked the 15,393,870-byte report copy and two generated files over
32 MiB with LF and CRLF endings. The original digest was unchanged.
The reference reached line 1837 and copied 215,284 bytes from line 1812,
column 2. Both generated files reached line 19818 and passed explicit
paged saves and table checks. Observed Return to footer times were
193, 462 and 459 ms respectively, excluding outline traversal. Sampled
peak RSS was 374,436 KiB for GTK and 72,388 KiB for the gateway. These
single-run observations include accessibility polling. The large-file
test saw no Web content process or provider turn.

All 491 default native tests, four additional diagram and HTTPS checks
and 753 Web tests passed. Web tests used a clean copy with locked offline
dependencies. All-target native Clippy passed with warnings. The optimized
build still emitted 154 warnings. The external GTK SDK constraints in the
previous checkpoint remain. Physical monitors, real accounts, current
remote CI and consolidated user review are outstanding.

## R4.3 Markdown snapshots — 2026-12-20

The [installed check](gnome-native-desktop-check.md#reproduce-markdown-snapshots)
uses code `0f0b5e2`. The optimized GTK SHA-256 is
`541f00155a696d3fba89e8ed3d880d3cd41dc7e3942e2f95db19d6ea29d8f072`.
The gateway and diagram worker are unchanged. The 2,148-entry manifest
SHA-256 is `2d7b21e346f9de113f8473f569b6515a95178698106433e7a02f8ff62efb6217`. See `review/reader-snapshot/` for
reports and synthetic screenshots. No project file or screenshot of the
private report is included.

Native Markdown source and search requests now carry the current document ID.
The client checks the revision, byte range and requested edge of each source
window before displaying it. The initial save test read the new document
before its index was ready and received HTTP 409. After waiting for the
new index and verifying its identity and revision, the test confirms
both routes reject the retired ID and return saved content with the new ID.

Private Ubuntu 26.04.1 Wayland checks ran the optimized installation from
its desktop entry without application hooks. The 15,393,870-byte report
copy opened with 779 indexed fragments. The original digest did not change.
Heading navigation reached line 1837. The result near the end of line 1812,
column 2 was visible and the full clipboard value matched all 215,284 bytes.
Generated LF and CRLF files over 32 MiB each reached line 19818, with
bounded source windows, explicit paged saves and an intact chat draft.
The test observed no Web content process or model turns. Peak sampled RSS
was 366,148 KiB for GTK and 72,204 KiB for the gateway. The first launch
through the desktop entry took 6.6 s to the automation readiness check.
Warm opens of the generated files took 0.82 and 1.09 s. These single-run
observations include accessibility polling. They do not isolate rendering.

Separate English light and Chinese high-contrast desktop runs found a match
on page 29 and copied all 231,849 bytes of a synthetic cell. In the narrow
Chinese view the table scrolls horizontally and the rightmost column is
partially visible. All 490 native unit tests, four additional checks and
32 focused Web tests passed. A second release build produced an identical
GTK hash and still emitted 154 warnings.

The [SDK experiment](design/gnome/marknoria-sdk-review.md) separately
verified read-only gateway snapshots in a compatibility host. M4 still fails
on the unmodified long-row input without an experimental SDK fix and needs
binding alignment. The consumer experiment is excluded from the installed
reader. The install and file integrity checks passed. All 433 images loaded at
420 and 1320 pixels in the local gallery without horizontal overflow.
Real displays, external accounts, updated remote CI and the user's
consolidated review remain open.

## R4.3 PDF find — 2026-12-20

The [review bundle](gnome-native-desktop-check.md#reproduce-pdf-find)
now contains native code `3e04854`. The GTK SHA-256 is
`8115d40d44e59d63a20b4909ce13fcd52b088f03158c4dcc8735e4d0dad4643b`.
The gateway and diagram worker are unchanged. The 2,137-entry manifest
SHA-256 is `8b8e0616a692cbf75b2e1d0feaa501febd3c6497f4aa65392e3e95eaedb67dc7`.
See `review/pdf-find/` for the reports and ten screenshots. GitHub main
was `015a585` and local Web main was `7f8241e` at this check.

In the previous optimized build, Ctrl+F in the PDF page entry did not
open search in Preview. A search reply replaced a pending 3 with 1
while focus remained in the entry. Escape left search open and an
empty list reduced the available page width. The old probe records
Preview only. The Text probe ran before the mode switch finished.

The focused viewer and conversation now share shortcut handling. PDF
search selects the existing query. Escape dismisses Contents or Links
before search, then returns to the reading surface. Page input resets
on submission, loss of focus or page load. A search reply preserves
the entry and selection. Empty final results free the column. A scan
with another window still offers Next results. Changing the query
prevents activating stale rows during the search delay.

Two private GNOME Shell runs on Ubuntu 26.04.1 Wayland passed 17 checks
each on the optimized bundle at 1600×1000 in light and large dark modes.
The test uses pointer and keyboard input plus AT-SPI to change the query
without moving the page caret. Its first development version omitted
the Text switch and timed out. Restoring that action and waiting for
the text widget exercised both modes. All 15 conversation search checks
also passed on the optimized bundle. No model turn was sent.

Debug fixtures exercised PDF controls, links and encrypted PDF recovery
in private Mutter sessions. Source hashes survived recovery. All 489
default native tests, the four additional diagram and HTTPS checks,
and nine focused Web tests passed. The optimized build emits 154 warnings.
The install test and manifest verification passed. The gallery loaded all
429 images at 1320 and 420 pixels without horizontal overflow. These are
gallery widths. Physical displays, everyday input devices, real provider
accounts, updated remote platform CI and user acceptance remain open.

## R4.3 conversation find — 2026-12-20

The [review package](gnome-native-desktop-check.md#reproduce-conversation-find)
includes `6aa37af` and the EPUB fix `02a24cf`. The GTK SHA-256 is
`1949aa183d536d5b859dc955152fff9b0c6df8b4593d98d3141bb398602341c5`.
The gateway and diagram worker are unchanged. The 2,120-entry manifest
SHA-256 is `245e9f8b38fbf6d640168822a10b72195c6fee52c497b108484e8887a11f2944`. See `review/chat-find/` for the reports
and fifteen screenshots. GitHub main was still `015a585` at this check.
The local Web reference is `7f8241e`. Both main branches are unchanged.

On the previous build, Ctrl+F in the composer missed the conversation
search. Using the older shortcut and pressing Down and Enter opened
result one instead of two. Excerpts included neighboring Markdown tables.
The new list floats over the transcript. It shows the matching line,
the role and a turn ordinal if the loaded conversation provides one.
The result highlights the literal text. Live chat marks the target block
and tracks its model object so recycled GTK widgets lose the marker.
A changed query invalidates old results immediately, before debounce.

On Ubuntu 26.04.1, private Wayland GNOME Shell runs each passed 15 checks
using the optimized bundle in 1600×1000 light and large dark profiles
and 1280×800 large dark high contrast (test revision `ea40f95`). All covered
selection by keyboard and pointer, wrapping, visible turn position,
stable message geometry, independent document search, draft caret and
zero model calls. Initial pointer runs opened Loupe through screenshot
notifications. The test now disables banners in its private Shell profile
only. Both 1600×1000 profiles then passed using the same button coordinates.
For the smaller display the last question was already above the viewport.
The test now checks the position of the final reply heading in all three
profiles, before and after the list opens.

A separate failure in the installed language test led to a reproducible
EPUB input bug. With section 1 selected, restoring and maximizing the
window could clear the selection. A subsequent 2 produced 21. The
reader now skips redundant text writes when the displayed section is
unchanged. The extended test checks actual AT-SPI selections across
both resizes before typing and performs another resize before Enter.
See `epub.json` for the before and after values. Both the debug and optimized installations
opened section 2, changed reading mode and searched in both languages.
The optimized test also preserved filtered conversation search and
trailing spaces, table inputs, terminal PID and the original draft.

The debug workflow exercised Codex and OpenCode history with local
providers, unsupported method fallback, stale results, Unicode source
anchors and a table hit at row 67. All 489 default Rust tests and the
four opt-in checks passed. The Web EPUB reader, EPUB comments, session
management and session search suites passed 12 tests. The installer,
manifest and gallery checks passed. This checkpoint uses virtual
monitors and injected input. A physical GNOME login, GPU, real accounts,
fresh cross-platform CI and consolidated user review remain open.

## R4.3 Chinese input — 2026-12-20

The [review bundle](gnome-native-desktop-check.md#reproduce-chinese-composition-checks)
uses `f52b6b1`. See `review/ime/` for two pairs of screenshots and the
test results. The optimized GTK SHA-256 is
`e28b1a7f74e0dd8f713f582531e380d17fdd3b355948379cd95891a382209ba5`.
The gateway and diagram worker are unchanged. The 2,096-entry manifest
SHA-256 is `c321c50face5b091c23a807079264bbb4e27457f6e41e710ce9192c10c521c20`.

On the previous release with Fcitx 5, activating Queue through AT-SPI
saved only the committed prefix and cleared the composer. Clicking Send
moved focus and sent literal `ni hao` before the candidate was confirmed.
GTK now keeps focus on pointer presses and disables submission, Queue
and Continue during composition. Queue also rejects direct activation
and preserves ongoing composition when an earlier save finishes. Stop
remains available during an active reply.

- On Ubuntu 26.04.1 a private GNOME Shell used IBus libpinyin with
  Wayland text input in light mode and Fcitx 5.1.19 with its GTK4 module
  in dark mode. The driver checks Wayland pointer coordinates before
  pressing each button. Moving diagonally from the Shell hot corner in
  preliminary runs could miss the controls. Those runs do not count.
- IBus cleared its candidate before the button press. Fcitx kept it
  open. Ctrl+Enter retained the IBus candidate and committed literal
  `nihao` to the Fcitx draft. Neither engine submitted a partial turn.
  After confirmation both sent `Committed prefix 你好` once and saved
  exactly `Follow-up prefix 你好` to the paused SQLite queue.
- GTK passed 489 default tests, four fixture checks and the debug
  Wayland interaction suite. Installed Codex CLI 0.174.0 and OpenCode
  1.18.31 used isolated local models. Both passed consecutive turns,
  Stop, single queue resume and restart without replay. The first
  OpenCode run timed out awaiting streamed text. The provider recorded
  one new request and a completion. Two unchanged reruns passed.
  The cause of the timeout remains unconfirmed.
- The installer tests and manifest verification passed. All 404 gallery
  screenshots loaded without horizontal overflow at 420 and 1320 pixels.
  Physical keyboards, the login desktop, external accounts and remote
  platform CI were outside this check.

## R4.3 offline startup — 2026-12-20

The preceding [review bundle](gnome-native-desktop-check.md) used `1fe8ef1`.
The optimized GTK SHA-256 is
`9dac9e8ce2a05e04919cf70dccd1d7ebaeb565d4b39a254791eea3112b978b54`.
The gateway SHA-256 is
`aee5f9328297c276b6d61ab0985c34bd8f716dc807bb344839b278a64ecdd46e`.
The 2,084-entry manifest SHA-256 is
`60873f0d4cf63e9aa7ddb3d25329b0543eca74266a153082acf383694a40dadb`.
See `review/clean-runtime/` for the release screenshots, build record and
separate results for debug fault injection and installed binaries.

Opening a local document without either CLI previously filled chat with
repeated launch diagnostics from both catalogs. The gateway now reports
a missing executable explicitly at probe or spawn. Only that backend stops
automatic retries. GTK shows recovery instructions for the selected empty
conversation, keeps Send disabled and leaves the right workspace usable.
The connection panel reports each backend separately. Existing transport
failures retain their bounded retries and stale generation checks.

- A private GNOME Shell on Ubuntu 26.04.1 hosted the installed application
  with a read-only Ubuntu 26.04 userland extracted from 363 verified packages.
  The installation, desktop entry and offline formula checks passed. The
  application had no host library tree, project checkout, CLI, Node, Chrome,
  Python or Rust compiler. This exercises runtime dependencies. It does
  not exercise distribution package maintainer scripts or an OS upgrade.
- English light Codex and Chinese dark OpenCode passed Preview, Source,
  Edit, retained unsaved text, explicit byte-checked save, manual retry with
  the document open and closing the workspace. The release viewer, Git,
  language and diagram suite passed on a fresh run after one interrupted run.
  The final bundle also passed connection diagnostics and an explicit
  backend configuration save in a disposable profile.
- Fault injection now starts before both unified catalogs connect. The old
  test first rejected OpenCode after it had already opened its event stream.
  The corrected private proxy recorded repeated rejections before success
  for both providers. Startup failure, event lag and subprocess exit passed
  with draft retention, paused queues, no replay and owned-process cleanup.
- Installed Codex CLI 0.174.0 and OpenCode 1.18.31 used private local models.
  Both passed consecutive turns, Stop, queue resume exactly once and restart
  without replay. The private shared Codex daemon check passed separately.
- GTK passed 489 default tests plus four fixture checks. The gateway passed
  290 default tests with two ignored, including a child-process helper.
  The Linux default Web Desktop workspace check, TypeScript and 753 Web
  tests passed. All 400 gallery screenshots loaded at 420 and 1320 pixels.
  Earlier screenshots retain their own build identifiers.

Physical monitor and input checks, external accounts, refreshed remote
platform CI and consolidated user review remain open.

## R4.3 Stop and Steer recovery — 2026-12-20

The [review build](gnome-native-desktop-check.md) uses `33e1b86` with
the existing gateway and document engines. The optimized GTK SHA-256 is
`253e80aeb5e36bec625b7162056ceb5a47c60f15e6c3cbba8b66f03182dc12f1`.
The 2,070-entry manifest SHA-256 is
`b4d362e807996a2e1a90ab6c26da9a3216941234ea8865bb0bc55630eb32cb67`. The gallery and reports are under `review/stale-turn/`.

The previous build reproduced the missing Send button on a private
Ubuntu 26.04.1 GNOME Wayland desktop. After Stop reported that the turn
had ended, history still reported that same ID as running. The native
client now checks the ID requested by Stop or Steer against the live
turn for that backend and session. It uses the existing bounded record
of finished turns to reject stale history. Failed verification keeps
sending disabled. A late rejection for an older turn leaves the current
turn alone. Explicit idle and error notifications also settle the visible
and cached composer state. Neither path synthesizes successful delivery.

The optimized package passed 22 checks each with normal and large text.
These include permission errors, out-of-order responses, session changes,
paused follow-ups and unsent drafts. Run both cases with a private profile
on a GNOME test host.

```sh
python3 scripts/smoke-gnome-navigation.py "$BUNDLE" --stale-turn
python3 scripts/smoke-gnome-navigation.py "$BUNDLE" --stale-turn --large-type
```

Codex CLI 0.174.0 and OpenCode 1.18.31 passed the installed client tests
with private local model endpoints. Both stopped streaming, resumed one
queued message exactly once, retained an unrelated draft and restarted
without replay. The debug history test used 20,000 items, initially
displayed 120 and checked invalid history, concurrent events and reconnect.
The native suite passed 489 regular tests and four environment-dependent
checks. The first installed run exited with signal 15 before reporting. The complete
isolated rerun passed and covered Git, viewers, language changes and
all four diagram engines. These checks used virtual displays. Physical
devices, user accounts, fresh cross-platform CI and consolidated user
acceptance remain open.

## R4.3 File chooser selection — 2026-12-20

The earlier [review build](gnome-native-desktop-check.md) used `8a99248` with the
previous gateway and engines. Its optimized GTK executable SHA-256 is
`11feb2da7ee546f8c41aafaae4f47de77b9dd6b1b16bb722381b41275c2f2331`.
The 2,057-entry manifest SHA-256 is
`399b78f4e9d6e56d222d9b33960fb756461945f0bd2b151364b45b271e228035`.
See `review/portal-focus/` for the two installed runs,
the previous failure, debug checks and reader captures.

On Ubuntu 26.04.1 Wayland, selecting a path in Nautilus took PRIMARY and
collapsed Studio's selection. Cancel returned focus to the correct caret,
but typing inserted text instead of replacing the selection. The previous
package reproduced this in a draft and a dirty Markdown editor. Both Open
actions now retain directional character offsets for the focused editable
view until the matching chooser completes. No document text is copied.
A different buffer, text change, moved caret, new selection, hidden view
or retired request prevents restoration.

- Two fresh profiles with the installed release each passed 11 chooser calls
  on private Mutter with Nautilus and real GNOME portal services. Typing after
  cancellation replaced the exact selected characters. Draft undo, Markdown
  discard, chart and image exports, settings and source hashes passed. No
  model turn ran and no Web content process started during these checks.
- A debug run checked a foreign PRIMARY offer and a same-length draft
  replacement, plus 18 private portal calls including seven cancellations
  and two late responses. The release workflow separately covered viewer
  returns, Git Review, language, save, process recovery and all three
  diagram engines. English light and Chinese dark visits checked dirty
  navigation, undo and saving.
- Formatting, 487 native tests and four environment tests passed. The
  optimized build still emitted 154 warnings. Installation, upgrades and
  verification of all 2,057 entries passed.
  The gallery loaded 392 images at 420 and 1,320 px without overflow.
  Previous Linux Web and default workspace results below cover the
  unchanged inputs. No new macOS or Windows CI ran. Physical GNOME,
  live provider configuration
  and consolidated usability review remain open.

```sh
python3 scripts/smoke-gnome-desktop-portal.py "$BUNDLE/codex-thread-studio-gnome" "$BUNDLE/codex-thread-studio-gateway"
python3 scripts/smoke-gnome-file-portal.py "$DEBUG/codex-thread-studio-gnome" "$DEBUG/codex-thread-studio-gateway"
```

## R4.3 Reader accessibility and scaling — 2026-12-20

The previous build used `cf464ae` on the
independent GNOME branch. It retains the gateway and engines from the
previous package. Local main stayed at `7f8241e`. GitHub main was `015a585`
when checked. The GTK executable SHA-256 is
`3295287520e831cc61abe5b89c5ef3c6c15907a78382eef93ec279304200cd8e`.
The 2,044-entry manifest SHA-256 is
`71ac8e888ead5ede1594ec045a78cb74ef1c8b205770c2e9fe1a551a6f8002ff`.
See `review/reader-access/` for the build record, eight screenshots and
checks. Earlier gallery sections identify the builds they exercised.

### Document focus and display changes

On the previous build, keyboard focus reached Source and Edit. Both
reported an empty accessible name. Orca announced the text role and first
line without identifying the mode. Markdown and ordinary file views now
share translated names for these two text widgets. Preview, SQL and query
results keep their existing labels. The installed Markdown workflow
verified English Orca output for Document source, Source editor and Preview
on entering the actual text, plus the editable states. It also covered
the composer and Settings. English and Chinese checks read the names via
AT-SPI and verified the scroll, edit and undo round trip. A patch file
exercised ordinary Source and Edit in English.

The initial display test timed out on the third placement. The compact
menu exposed toggle buttons while the old test searched for a plain button.
`41e6156` uses the shared reader mode helper and scopes compact entries to
their menu so a diagram's Source toggle cannot win. Both the previous and
current packages passed eight placements across two virtual monitors
at 100%, 125%, 150% and 200%. Wayland output events confirmed the scale.
The conversation stayed available at 960–2,560 logical pixels. The original
CRLF document and draft survived the transitions.

```sh
python3 scripts/smoke-gnome-desktop-activation.py "$BUNDLE" --gnome-shell --orca
python3 scripts/smoke-gnome-desktop-activation.py "$BUNDLE" --gnome-shell --displays
python3 scripts/smoke-gnome-interface.py "$BUNDLE" --output "$QA" --phase visits
python3 scripts/smoke-gnome-interface.py "$BUNDLE" --output "$QA" --phase visits-zh
python3 scripts/smoke-gnome-release.py "$BUNDLE" --viewers --git --all-diagrams --language
```

### Regression coverage

- Ubuntu 26.04.1 private GNOME Shell with real IBus libpinyin passed
  composition, cancellation, Enter and Ctrl+Enter. The explicit send ran once.
- Installed Codex CLI 0.174.0 and OpenCode 1.18.31 used local models in
  separate private networks. Each sent six expected requests. Consecutive
  turns reached idle without a manual stop. Stop paused queued work,
  Resume dispatched it once and restart did not replay requests.
- 487 native tests and four separately run environment checks passed.
  Formatting, the translation snapshot, 21 isolation tests and four cache
  tests passed. The optimized native build emitted 154 warnings.
- A snapshot of all 1,379 tracked files passed the Linux Tauri check,
  TypeScript check, 753 Web tests and 453 default workspace tests. The two
  ignored entries were a helper invoked by its parent test and a real CLI
  test run separately with `scripts/smoke-codex-shared.py`. Both paths passed.
- Private install, upgrade, integrity and desktop entry checks passed.
  All 437 gallery links resolved. All 388 images loaded at 420 and
  1,320 pixels without horizontal overflow.

This checks generated English speech with silent output. Audible voice
quality, Chinese speech, physical monitors, input devices, GPU and suspend
behavior, external models, fresh macOS and Windows CI and consolidated
user acceptance remain open.

## R4.3 Markdown source position — 2026-12-20

The [local review package](gnome-native-desktop-check.md) uses GTK source
`0bb7a9b` and the gateway and engines from the independent build below.
The Web reference remains local main `7f8241e`. The new GTK executable
has SHA-256 `e9f2a0e513e456e8c8aa041ebe2d4afef44a940ef836afad5e1e44af30faebc0`.
The 2,026-entry manifest has SHA-256
`ea0fe4b08fc32e568f0d068bc1ad271479ea0853b149d3226dbfea0227bdfa97`.
See `review/source-scroll/` for the baseline, two runs, six screenshots,
test results and build identification. Older gallery groups retain their
original build scope.

On Ubuntu 26.04.1, the previous build still reported line 1 and opened
Section 00 after a wheel scroll to lines 103–145. With the same pointer
events on private Wayland, English light and Chinese dark both reported
line 107 and opened Section 03 at line 91. A click at line 99 opened Edit
there. Inserting a line changed the count from 181 to 182. Undo after a
round trip through Source restored 181 without writing the file or
changing the chat draft. The [navigation checks](document-link-navigation.md#regression-checks)
exercise this with simulated providers.

The installed large-document run used a copy of a 15,393,870-byte report.
The original digest stayed unchanged. Startup through observed Preview took
2,584 ms. Return on the selected heading through footer update took 191 ms
and reached line 1,837. The cell selection at line 1,812, column 2 was
visible. Generated 32 MiB LF and CRLF files reached line 19,818 and passed
paged editing and explicit saves. Table paging, column filtering and search
to Source passed. The largest initial Source window was 130,775 bytes.
Peak sampled RSS was 375,740 KiB for GTK and 68,100 KiB for the gateway.
No WebContent process was observed during this test. Timings are individual
observations on a virtual display, including accessibility polling.

An earlier parallel test saw an expired snapshot. The 400-row activity
fixture could evict unrelated output from the shared 256-entry cache.
`31db7b7` keeps the rows distinct and tests eviction and open-viewer
retention in a separate store. Three 16-thread runs each passed 487 tests.
The four environment-dependent diagram, worker and HTTPS checks passed
separately. The release compiler still reported 154 warnings.

Installed Git Review, viewer returns, language switching, PDF, EPUB,
source reload, Mermaid, PlantUML, D2 and math checks passed. The combined
viewer run exercised WebKit for content that uses it. English and Chinese
comment checks covered inline editing, cancellation, explicit save and draft
retention. The installer passed private install, upgrade, integrity and
desktop entry checks. The offline gallery loaded all 380 images without
horizontal overflow at 420 and 1,320 pixels. Its 428 links resolved.

```sh
python3 scripts/smoke-gnome-release.py "$BUNDLE" --viewers --git --all-diagrams --language
python3 scripts/smoke-gnome-release-comments.py "$BUNDLE"
python3 scripts/smoke-gnome-release-large.py "$BUNDLE" --reference "$REPORT" --reference-cell 1812 2
```

The cell coordinates apply to this specific report revision. Omit the
optional cell argument for unrelated reports.

Physical input devices, display scaling and GPU behavior, real accounts
and the other platforms' CI remain outside this run.

## R4.3 Independent build — 2026-12-20

Application sources are in `7c4831e` and packaging in `4c271ec` on the
independent GNOME branch. That package retained the optimized
[workspace focus](#r43-workspace-focus--2026-12-20) GTK executable,
gateway, diagram engines, PDFium and gallery. It included the updated
installer, runtime dependency list and README.
`review/distribution.json` records the source revisions and hashes.
All 2,014 manifest entries passed verification. The SHA-256 of the manifest is
`18eea9946df71c05ef132e28c2e9430de5f3bd058a8d7d61af95ea91655635d3`.

### Source checks

On Ubuntu 26.04.1 x86_64, two debug builds from the same Git archive of
`4c271ec` produced identical package manifests. Both used an existing
Cargo cache with Cargo offline and a failing curl substitute. Each reused
verified PlantUML, D2 and PDFium archives. The worker was built with its
own locked graph in release mode. The builds required no repository
metadata, neighboring checkout or private source access. This checks
repeatability in one build environment. The first build on another host
still needs dependencies and runtime archives.

```sh
bash scripts/build-gnome.sh --debug
bash scripts/install-gnome.sh --verify "$BUNDLE"
python3 scripts/test-gnome-install.py "$BUNDLE"
python3 scripts/smoke-gnome-gateway-startup.py "$BUNDLE/codex-thread-studio-gateway"
python3 scripts/smoke-gnome-release.py "$BUNDLE" --viewers --git --all-diagrams
```

Clean and upgraded gateway profiles passed concurrent first use, restart
and standalone server checks. Installed viewer, Git Review, math, Mermaid,
PlantUML and D2 checks used simulated providers on private Wayland.
The debug build still emits deprecation and unused code warnings.

### Optimized package

```sh
bash ./install.sh --verify
bash ./install-runtime-deps.sh --simulate
```

Installation to a temporary prefix, reinstall, upgrade and the GNOME
desktop entry check passed. Fixtures rejected undeclared files, links,
corrupt contents and corrupt cache entries. A failed download retained
the previous package. Rebuilding without optional engines removed their
old files. The apt simulation made no changes to system packages.

`scripts/smoke-gnome-desktop-activation.py "$BUNDLE" --gnome-shell --shell-interactions`
verified keyboard search in GNOME Shell, notification focus and deduplication,
cold notification activation, opening a file in the existing process
without losing a draft, cold file opening and Preview/Source switching.
This used an isolated Shell with a virtual monitor. Private session
services logged teardown warnings. The [physical checklist](gnome-native-desktop-check.md#physical-checks),
external accounts, a clean machine, updated cross-platform CI and user
review remain open.

## R4.3 Workspace focus — 2026-12-20

The [local Wayland package](gnome-native-desktop-check.md) uses GTK SHA-256
`12526f79fdd7abf6b74ae7d21871d070db7c0a3b519f491d153340ba42297fe4`.
Gateway and diagram worker hashes are unchanged. See
`review/workspace-focus/` for the baseline failure, six optimized
screenshots, build identity and checks.

On `a10ed5c4163e`, closing a Markdown preview and then Files left
the draft visible without keyboard focus. The final workspace close now
returns focus to the mapped, enabled, editable composer if focus belonged
to the workspace or had already cleared. The handler leaves focus elsewhere
when another control or dialog owns it. Returning to a parent, ignoring
a stale close and hiding tools during session changes retain their own
navigation behavior.

```sh
python3 scripts/smoke-gnome-navigation.py "$BUNDLE" --output "$QA" --workspace-focus
python3 scripts/smoke-gnome-navigation.py "$BUNDLE" --output "$QA" --workspace-focus --large-type
```

Both sizes passed seven assertions in isolated GNOME Shell sessions on
Ubuntu 26.04.1. Enter reopened the selected file after closing the child.
A pointer click closing Files returned input to the caret after an emoji
and space. Direct desktop open and close preserved the two selected
Chinese characters for replacement. A separate accessibility action
closed Files with keyboard focus in sidebar search. The next character
continued that query. Neither journey started a model turn.

The release also passed draft navigation, nested file tree restoration
and cross-session workspaces including protected edits and independent
terminals. All 486 regular and four optional GTK tests passed. Clippy
completed with warnings. The integrated debug workflow passed.

The packaged application passed Ctrl+O via a private file portal,
desktop file handoff, draft retention, Git return, viewer navigation,
English and Chinese controls, and Mermaid, PlantUML, D2 and math.
The simulated portal lacks Registry and Inhibit. GDK reported those
interfaces, and the sandboxed WebKit helper logged a bus-name warning
at exit. The fixture verified provider and content process cleanup.

```sh
python3 scripts/smoke-gnome-release.py "$BUNDLE" --viewers --git --all-diagrams --language
python3 scripts/smoke-gnome-workspace-navigation.py "$DEBUG_GTK" "$GATEWAY" --continuous
```

Five initial continuous runs failed at the divider. In the traced
reproduction the first GTK pointer event was at x=857.5 during motion.
The client received the release without the press at x=895. The owned
Mutter driver now initializes its virtual pointer before positioning it
for the first click. The revised trace contains both button events.
All four subsequent continuous runs and the regular viewer run moved
the divider from 895 to 745 and retained it across Files and document
return. The application divider code did not change. The isolated
compositor still logged stack-position assertions during repeated
primary-selection reads, including successful runs. See `pointer.json`.

Installation, upgrade, rejection of corrupted bundles and 2,013 checksums
passed. WebKit loaded all 374 images at 420 and 1320 px without horizontal
overflow. All 421 links resolved. These checks use synthetic input,
private profiles and simulated providers. Physical desktop testing,
external providers, updated remote CI and consolidated review remain open.

## R4.3 Draft caret — 2026-12-20

The [Wayland package](gnome-native-desktop-check.md) uses GTK SHA-256
`a10ed5c4163e22eb2fcac23a46834d6bbaa51be9c5e6ff0dfd41d450f9c52399`.
The gateway and diagram worker are unchanged. See `review/draft-caret/`
for source digests, the previous failure, current reports and six
full-window screenshots.

Earlier navigation tests compared the draft text. On `6c1f1f0ea38e`,
a cursor at character 5 after an emoji and space moved to position 34
on return. Enter in the list left keyboard focus there. A draft now
owns its Unicode insertion and selection-bound offsets along with the
text. Removing a draft removes its marks. Existing send, queue, command
and Router acknowledgement checks still compare the submitted text.
There is no new disk persistence. Single clicks and arrow keys keep the
list usable for browsing. Explicit GTK activation enters the composer
only for the matching selected live session and backend. A delayed
history response does not move focus.

Run on an isolated Ubuntu 26.04 GNOME desktop with the test dependencies.

```sh
python3 scripts/smoke-gnome-navigation.py "$BUNDLE" --output "$QA" --draft-visit
python3 scripts/smoke-gnome-navigation.py "$BUNDLE" --output "$QA" --draft-visit --large-type
python3 scripts/smoke-gnome-navigation.py "$BUNDLE" --output "$QA"
```

Both sizes passed nine checks using virtual keyboard and mouse input.
Enter focused the composer without sending. Inserting a letter at offset
5 and selecting the next two Chinese characters gave a caret at 8.
The selection survived a visit to a second draft with its own caret at
3. Replacing the selection during a delayed refresh left the caret at 7.
The 33 navigation checks included arrow selection, hover, profile lock
release on restart and distinct offsets 7 and 3 for Codex and OpenCode
sessions with the same ID. The installed IBus libpinyin test passed
candidate commit, cancellation, shortcut safety and one explicit send
to a simulated backend. The long incoming stream retained all 72 typed
characters. The debug Router queue check passed.

In a separate installed run, a draft caret at character 21 stayed there
after automatic provider restart and again after recovery from 13,701
missed events. The test stopped only its private GTK process temporarily
while the simulated provider continued publishing. The gateway fetched
authoritative history without restarting the replacement provider.
The same workflow checked native backend settings, Git Review, source
edits and explicit save with a disposable project.

```sh
python3 scripts/smoke-gnome-release.py "$BUNDLE" --backends --git --recovery --event-gap
```

The [SDK review](design/gnome/marknoria-sdk-review.md) records the
comparison between the M4 delivery and native-desktop at `15db75c`.
The current Studio build keeps its existing shared Rust reader.

The installed pair also ran with Codex CLI 0.174.0 and OpenCode 1.18.31.
Each used its own network and PID namespaces, isolated profile and
loopback model. Each issued six expected model requests. Consecutive
turns returned to idle without a manual Stop. Restart loaded history
without replay. Interrupting an active response paused queued work,
Resume sent exactly once, and a separate draft survived both actions.
These results describe the tested clients and local model.

```sh
export STUDIO_NATIVE_QA_DIR="$QA"
python3 scripts/smoke-gnome-ime.py "$BUNDLE" --engine-root "$PINYIN"
python3 scripts/smoke-gnome-real-backend.py "$BUNDLE" --backend codex
python3 scripts/smoke-gnome-real-backend.py "$BUNDLE" --backend opencode
```

486 native tests and four separately run optional checks passed.
Clippy completed with warnings. The debug integrated workflow passed
including delayed send acknowledgement, queue editing and restart,
both provider histories, Markdown, diagrams, source edits, terminal,
settings and agent restart. It also checked lazy browser and EPUB startup.
Installation, upgrade, corruption checks and 1,990 package checksums
passed. All 368 images loaded at 420 and 1320 px without horizontal
overflow. All 414 gallery links resolved.

Ubuntu 26.04.1 virtual Wayland cannot establish physical display,
keyboard, GPU or suspend behavior. The isolated client runs reported
EGL driver discovery warnings. They did not use external accounts.
Updated remote CI, other platforms and consolidated review remain open.

## R4.3 Typing during streaming — 2026-12-20

The [Wayland package](gnome-native-desktop-check.md) uses GTK SHA-256
`6c1f1f0ea38eea9e1058f3da7642ad29b52ca329d22b3e7473cbff476a9157e3`.
The gateway and diagram worker are unchanged. See `review/typing-stream/`
for individual timings, source digests and six optimized screenshots.

On the previous build, the same GTK tick could enqueue Markdown parsing
and lay out the entire raw reply in a TextView. The next tick would
replace the raw widget with formatted blocks. Chat tables also replaced
the same rows during construction and mapping.

When the worker accepts the first active reply snapshot above 8 KiB,
give it one 33 ms tick before falling back to the raw layout. If the
worker is busy, this does not wait for it. Short deltas, previous turns,
existing formatted content and explicit paging bypass the delay. A table
now checks the actual first row index and row count before replacing its
contiguous page. Search may already have changed the requested row.
Column controls and the status label still update.

Run this command on an Ubuntu 26.04 GNOME host with the desktop test
dependencies and a private output directory.

```sh
python3 scripts/smoke-gnome-navigation.py "$BUNDLE" --output "$QA" --stream-input
```

The private provider sends 23,685 bytes including a long paragraph,
80 table rows, Mermaid and math, then 120 Unicode chunks 25 ms apart.
The virtual keyboard enters 12 ASCII characters at idle, 46 during the
stream and 14 around completion. Samples run from key injection until
AT-SPI reads the expected text, including IPC and polling. These are
sequential samples with a 44 ms pause after each observation. They
measure neither pixel presentation nor maximum input throughput.

| Release | Run | Median during stream, ms | P95, ms | Maximum, ms |
| --- | ---: | ---: | ---: | ---: |
| bd83637a59b3 | 1 | 12.05 | 19.4 | 168.9 |
| bd83637a59b3 | 2 | 12.30 | 20.3 | 173.6 |
| bd83637a59b3 | 3 | 11.65 | 19.1 | 58.8 |
| 6c1f1f0ea38e | 1 | 11.55 | 20.0 | 51.3 |
| 6c1f1f0ea38e | 2 | 11.35 | 29.9 | 71.2 |
| 6c1f1f0ea38e | 3 | 11.45 | 20.7 | 31.8 |

The largest early stalls decreased in these samples. The 95th percentile
did not consistently improve. The first two baseline runs used a temporary version of
the probe with the same keyboard loop. The checked-in version also reads
the last delta and completed text after the respective typing samples.
Baseline run 3 used the same script as the three new runs and illustrates
how much the maximum can vary on a virtual monitor. All runs kept 72 characters, restored Send and started no real turn.

The current Release also passed direct turn navigation and both normal
and enlarged chat-return tests. The matching debug probe retained
selection, paragraph position, table paging, widths, wrapping and
diagram instances. It reported a maximum heartbeat gap of 169 ms and
13 parse requests for 80 increments. The main-loop gap is independent of
the Release AT-SPI keyboard measurement.

486 native unit tests passed. The four optional diagram, worker and
network checks passed separately. Clippy completed with warnings.
The updated package passed install and upgrade checks, corruption detection,
1,972 checksums and 407 gallery links. All 362 images loaded at 420 and
1320 px without horizontal overflow.

The GTK tests used Ubuntu 26.04.1 and a private virtual Wayland display.
Physical keyboard, IME and compositor latency on this build, actual
provider traffic, updated remote CI, other platforms and consolidated
user review remain outside these results.

## R4.3 Chat return — 2026-12-20

The [Wayland package](gnome-native-desktop-check.md) uses GTK SHA-256
`bd83637a59b31a42414733196aaca02f6ee9f1aa523d9b7e2366d4c3ac272bea`.
The gateway and diagram worker are unchanged. See `review/chat-return/`
for the previous failure, current measurements, twelve Release images
and source digests. Native development stays on the independent branch.
Local main `7f8241e` contains GitHub main `015a585` at the time of this check.

With Release `d0f2cbfdcf0a`, leaving turn 3 of 8 and returning jumped to
turn 8 in memory and then to turn 9 when a new reply arrived. Clearing the
list during selection made it look like an initial visit. The previous
navigation check only exercised leaving at the end. A first attempt to
time the cached stage waited for Fast, which only became available after
the provider delay expired. The regression now holds the item response
and checks that the old total of eight is visible before releasing it.

Ordinary chat visits now reuse the Router reading point and list alignment
code. A bounded in-memory cache stores up to 128 positions by backend and
session, using turn ID, item ID, message part and viewport offset. It
retains no transcript bodies or GTK objects. Apply the point to cached
history and recheck it after refresh. Explicit navigation or scrolling
cancels the pending alignment. At the end, follow new output. A missing
row after verified refresh falls back to the latest turn. The paged
history viewer and Router keep their own navigation.

On a 1600×1000 private Wayland monitor with simulated providers, the
following headings stayed at the same window coordinates through both
history stages. These are observations for an unchanged window and font.

| Profile | Before leaving | Cached | After refresh | Heading Y in pixels |
| --- | --- | --- | --- | --- |
| Normal | 3 / 8 | 3 / 8 | 3 / 9 | Turns 3 and 4 at 98 and 589 |
| 20 px UI, 24 px content | 4 / 8 | 4 / 8 | 4 / 9 | Turn 5 at 646 |

Both runs also checked manual input during a delayed refresh, independent
drafts, following turn 10 from the end, and a complete replacement with
ten different turns. Repeat with the following commands.

```sh
python3 scripts/smoke-gnome-navigation.py "$BUNDLE" --output "$QA" --chat-visit
python3 scripts/smoke-gnome-navigation.py "$BUNDLE" --output "$QA" --chat-visit --large-type
```

The installed navigation suite passed 32 checks. Both provider fixtures
kept the tenth question visible after returning. Router restored the
question at Y 132. The standalone wheel check covered cancellation. It
initially failed to compile when navigation depended on the chat module.
A generic position type now lets standalone lists use the same controller.

The streaming probe used a direct GTK scroll that raced a queued follow
operation. The previous build lost the selection or scroll check and the
new build could not map the paragraph. The debug probe now uses explicit
navigation just as the UI does. Three runs retained the selection, scroll
offset, table controls, diagrams and draft through 80 deltas and completion.
Each requested 13 parses. The largest heartbeat gap per run was 291, 187
and 245 ms. These debug measurements warrant follow-up in Release. Paged
history passed again with the updated debug build. Only the debug probe
and its caller changed after compiling Release.

485 native library tests passed. The four optional checks passed separately.
Clippy completed with warnings. All 58 targeted Web transcript checks
passed. Installation, upgrade, corruption checks and all 1,954 checksum
entries passed. The gallery loaded 356 captures at both 420 and 1320 px
without horizontal overflow. All 400 links resolved.

This check covers ordinary live history in one process. Reading positions
are not persisted across restarts. Physical GNOME input, actual provider
accounts, other platforms, updated remote CI and consolidated user review
remain outside this test.

## R4.3 Initial input — 2026-12-20

The [Wayland package](gnome-native-desktop-check.md) uses GTK SHA-256
`d0f2cbfdcf0ad4458440c7e3fcf21d972a017f6f116462b36b8d28c8a7c5390b`.
The gateway and diagram worker are unchanged. See `review/initial-input/`
for the baseline, eight current captures, checks and source digests.

With a saved chat and a delayed history response, the previous Release
`bb9a7dc43cd3` gave a scroll pane focus. Wayland delivered A and the
composer stayed empty. The first virtual runs had no keyboard seat until
the first key. The controlled runs now send Escape to the private Shell
before launch to establish the keyboard. They never click the composer.

Set the initial focus once before showing the ordinary window. File opens
keep their workspace destination. Loading history and presenting an already
open window leave the user's chosen focus alone. Run the following on
Ubuntu 26.04 with the [desktop dependencies](gnome-native-desktop-check.md).

```sh
python3 scripts/smoke-gnome-navigation.py "$BUNDLE" --output "$QA" --startup-input
python3 scripts/smoke-gnome-navigation.py "$BUNDLE" --output "$QA" --startup-input --large-type
python3 scripts/smoke-gnome-navigation.py "$BUNDLE" --output "$QA" --startup-search
python3 scripts/smoke-gnome-navigation.py "$BUNDLE" --output "$QA"
python3 scripts/smoke-gnome-desktop-activation.py "$BUNDLE" --gnome-shell --shell-interactions
```

Each input run starts twice with the same private profile. Send remained
disabled while history was held. Typing before restore and after a second
activation produced `ab` at both type sizes. In the search case the draft
stayed `a`, the search reached `dcdc` and one row matched. No turn started.
All six exits released the profile lock. The navigation run also passed 32
checks. The installed activation test initially assumed a separate Source
button. It now uses the shared adaptive reading-mode helper. Cold D-Bus
Open and Activate, Source preservation, launcher search and notification
activation passed. Real IBus libpinyin candidate selection, cancellation
and one explicit send to a simulated backend also passed.

| First Wayland event to first presentation feedback, ms | New profile | Restart |
| --- | ---: | ---: |
| Ordinary | 1536 | 1167 |
| Large type | 1630 | 1062 |
| Maximized search | 1428 | 1137 |

Single observations on Ubuntu 26.04.1 with private GNOME Shell, virtual
Wayland displays and simulated providers. The interval from requesting
the toplevel surface to attaching its first buffer was 327–508 ms on
first use and 55–60 ms on restart. Initial setup still took about one
second. These intervals exclude earlier process startup. The input script
waits for accessibility queries and holds each key for 60 ms. Its
observation times cannot establish physical keystroke latency.

483 library tests passed and the four optional cases passed separately.
Clippy finished with warnings and the optimized build reported 154 warnings.
Installation, upgrade, 1,927 checksum entries and 387 offline gallery links
passed. WebKit loaded 344 images at 420 and 1320 px without horizontal
overflow. Private desktop services logged startup and teardown warnings.
Physical input, display timing, live accounts and current cross-platform
CI remain outside this check.

### Renderer comparison on a virtual monitor

A diagnostic copy of the debug executable (`c275b07c9fcd`) traced
construction separately from presentation. On restart, building widgets
took 107 ms and the interval covering initial focus and
`window.present()` took 929 ms. The normal debug output was restored and
matched its original SHA-256. The Release above has no phase markers.

For the following Release observations, the private harness set
`GSK_DEBUG=renderer` in the app child. It left the renderer unset or set
`GSK_RENDERER` to `gl` or `cairo` for that child. The log identified the
actual renderer on both launches. Times in ms use the same Wayland
interval as above. Each column pair shares a fresh private profile.

| Renderer | 1280×850 first | Restart | Maximized first | Restart | Longest upward / downward frame gaps |
| --- | ---: | ---: | ---: | ---: | ---: |
| Vulkan (automatic) | 1389 | 1126 | 1437 | 1132 | 127 / 37 |
| OpenGL | 967 | 529 | 864 | 510 | 148 / 34 |
| Cairo | 232 | 243 | 235 | 234 | 18 / 37 |

The maximized test used a 1600×1000 virtual monitor. After restart and
typing `ab`, the pointer hovered over the chat. The harness sent 28
discrete wheel events up, then 28 down, at 32 ms intervals with a pause
and screenshot between directions. For each direction, match presentation
feedback IDs to the toplevel surface and compare successive presentation
timestamps received between the first wheel event and 16 ms after the last.
The median interval was 16.7 ms in all six samples. Screenshots showed
turn 3 of 8 and then turn 7 of 8 with the draft intact. Identical event
counts did not return to the absolute bottom. No exact scroll distance
or physical frame rate is inferred.

These single runs isolate part of the delay to the rendering path on
this host. Physical GPUs, power use, high-DPI scaling, sustained scrolling
and browser content require separate checks. Leave the renderer selection
to GTK. Local diagnostic runs are under
`/media/rui/studio-native-quality-build/tmp/r43-launch-profile-dec20/`.
The normal logs are `auto.log`, `gl.log` and `cairo.log`. The maximized
logs use the prefix `wheel-`. Each identifies its own screenshot directory.

## R4.3 Raster and EPUB — 2026-12-20

The [Wayland package](gnome-native-desktop-check.md) uses GTK SHA-256
`bb9a7dc43cd3ee79f91159f3481d4a1db6fa1a388d744d3de4d6a5ffe5a005dc`. The gateway and diagram worker are unchanged.
`review/raster-epub/` contains the evidence, including 15 Release images.
This work stays on the native branch. The Web reference is local main
`7f8241e`, which includes upstream `015a585`.

A regression run on `80dbd86fd82d` reproduced an EPUB returning one
line early with Find and Contents open. The private SQLite bookmark
moved from character 81 to 51 of p17 even though both screenshots showed
the same paragraph. WebKit can place a collapsed caret at the trailing
edge of the preceding line. In the isolated EPUB content world, measure
the character starting at that offset with a temporary range. Keep the
original CFI, text selections, end positions and non-text fallbacks.
With the same pane width, the normal and enlarged runs retained p17:81
and p16:81 respectively. Small differences in vertical pixel alignment
remain because the saved location identifies text. New editions still
clear stale visits. To reproduce, run the following once with default
type and again with `--large-type`.

```sh
python3 scripts/smoke-gnome-navigation.py "$BUNDLE" --output "$QA" --epub-visit
```

A sized gateway response now reserves its buffer once after checking
the 32 MiB cap. Each incoming chunk is checked independently. The GTK
client shares validated static pixels with GDK using the already locked
`bytes` crate. PDF pages use the same path. The client detaches the
pixels if retaining the allocation would keep more than 64 KiB of other
data. Embedded originals and animation frames keep independent ownership.
Tests check pointer identity for ordinary packets, malformed inputs and
detachment with large prefixes or excess capacity.

### Image measurements

Use the debug GTK executable and packaged gateway with separate private
profiles. The default opens the PNG during startup. The second command
waits for a window frame first. The optional third run seeds only the
verified fixture's graphics caches.

```sh
python3 scripts/smoke-gnome-images.py "$DEBUG_GTK" "$GATEWAY"
python3 scripts/smoke-gnome-images.py "$DEBUG_GTK" "$GATEWAY" --after-shell
python3 scripts/smoke-gnome-images.py "$DEBUG_GTK" "$GATEWAY" --after-shell --graphics-cache-from "$PREVIOUS_FIXTURE"
```

Medians of three runs per instrumented build, interleaved in order
A B B A A B on private Ubuntu 26.04.1 GNOME Wayland with GskVulkanRenderer.
All six used fresh profiles and waited for a shell frame. Both builds
precede the EPUB correction. The fixture checks both PNG hashes, and the
only differences allowed in the SVG comparison are the disposable project
path and loopback canary port. The measured transfer includes gateway
rendering. Validation includes worker dispatch. Readiness polls every
20 ms and the paint observation waits for the next GTK after-paint signal.

| Measurement | Before | Shared raster |
| --- | ---: | ---: |
| Wait for shell paint | 488 ms | 488 ms |
| First PNG request, 5,595,160 bytes | 64.63 ms | 61.15 ms |
| First PNG validation | 2.279 ms | 0.095 ms |
| SVG raster validation, 10,067,992 bytes | 4.094 ms | 0.098 ms |
| First PNG ready / painted | 107 / 151 ms | 63 / 108 ms |
| Second PNG ready / painted | 68 / 108 ms | 66 / 94 ms |
| SVG ready / painted | 40 / 87 ms | 41 / 86 ms |
| Largest GTK interval for first / second PNG | 42 / 20 ms | 41 / 17 ms |
| Peak GTK RSS over the full image suite | 459,068 KiB | 449,532 KiB |

The initial startup probe measured a 505 ms GTK gap before the change.
A concurrent run after it measured 584 ms. These overlap shell drawing.
The repeatable savings are in raster handling. Scheduling and frame
boundaries affect the wall times, and the cold window cost remains open.
The harness initially tried to run one debug file during copying. The
OS rejected that start. Timings use completed, checksummed builds.

### Verification scope

The Release used private Mutter displays and simulated providers on
Ubuntu 26.04.1. Normal and large-type runs passed eight image checks and
15 EPUB checks each. PDF passed nine and tabular data passed 14.
The isolated installation ran with no application test hooks. Language
switching and reading, original saves, native editing and zooming math,
Mermaid, D2 and PlantUML to 400% passed. The debug runs also checked
animations, image history, document and table images, original bytes,
caption source lines, clipboard, pagination and restart.

483 library tests and four optional diagram and public HTTPS tests passed.
The private Wayland and graphics-cache helpers passed 21 and four tests
respectively. Clippy completed with warnings. The optimized build reports
154 warnings, including deprecations. The private portal stubs logged
GDK warnings for unavailable Registry and Inhibit interfaces.
Some early GUI checks overlapped compilation or other displays.
The separate `serial-*` reports repeat normal and enlarged EPUB,
PDF and image visits, image controls and EPUB restart sequentially
after compilation. Both EPUB pairs again kept the identical character.
Installation, reinstall, upgrade and damaged-package rejection passed.
All 1,910 checksums and 378 gallery links verified. WebKit loaded all
336 images at both 420 and 1320 px without horizontal overflow.

Physical GNOME input, displays and driver behavior, live provider accounts,
fresh installation on another host, current cross-platform CI, the
[fixed MarkNoria GTK delivery](design/gnome/marknoria-sdk-review.md) and
consolidated user acceptance remain open.

## R4.3 Image visit — 2026-12-20

The [Wayland package](gnome-native-desktop-check.md) uses GTK SHA-256
`d748247835340df5a98dd399db43df3dd32ac6e3d7fd6dfc9806ef7039a537aa`. The gateway and diagram worker are
unchanged. See `review/image-visit/` for reports and 11 Release captures.
The Web reference is local main `7f8241e` including `015a585`. Native
changes remain on the dedicated branch.

The previous Release returned to Fit after switching chats. The same
file in two chats now retains independent Fit, manual zoom, two scroll
offsets and explicit play or pause choices. State lasts within the
bounded session history. Only file locations can be reopened. No decoded
pixels, animation frames, attachment tokens or document leases enter that
history. The gateway's original content identity gates restoration, even
on Reload. Replacing the file resets the view. A scope check rejects late
results for the same path. GTK applies offsets after layout, with normal
clamping if the window size changes. Playback resumes from the beginning,
without a saved frame number.

The file heading uses Source's shared presentation for images, tables,
PDF and opening EPUBs. Both labels expose the complete path. EPUB title
and author replace the file heading when available. The shared scaled
picture now reports the height at its minimum width as the unconstrained
minimum. Using the full natural width for both heights previously reserved
blank space below a chat image and produced two GtkBox warnings in the
fixture. The current fixture tests three constrained widths, checks for
recurrence of the warning and exercises the real chat factory.

```sh
for mode in image pdf tabular epub
do
  python3 scripts/smoke-gnome-navigation.py "$BUNDLE" --output "$QA" --"$mode"-visit
done
python3 scripts/smoke-gnome-navigation.py "$BUNDLE" --output "$QA" --image-visit --large-type
for suite in images image-save history-images table-images embedded-images
do
  python3 scripts/smoke-gnome-"$suite".py "$DEBUG_GTK" "$GATEWAY"
done
python3 scripts/smoke-gnome-release.py "$BUNDLE" --viewers --language --all-diagrams
```

Ubuntu 26.04.1, private GNOME Wayland, virtual displays, disposable profiles
and simulated providers. The image navigation test uses Python Pillow to
inspect the rendered quadrants. Both font sizes passed eight checks each.
The other three Release runs passed 9 PDF, 14 table and 15 EPUB checks.
The debug viewer verified rapid reopen at a non-edge position and explicit
GIF pause with the system preference changed. The image and history
fixtures use private headless Mutter displays. PDF, table and EPUB
navigation, original-image saves and the installed language and viewer
workflow passed. 482 native tests, four additional diagram and HTTPS
tests and 21 private Wayland helper tests passed. Clippy completed with
warnings. Release still reports 154 warnings, including deprecations.
Private portal stubs emitted GDK warnings. The image debug run recorded a
491 ms maximum main-loop gap on cold open and 17 ms on steady open.
This is a debug measurement and remains a responsiveness concern.

Two older debug checks required repair. The table test scrolled immediately
after returning from the SVG viewer while the offscreen row model was
detached. This also failed before changing height measurement. It now
waits for the restored SVG and a nonzero scroll range, checks the last
row image, returns to the first and checks the next page. The embedded
image test previously searched only for GTK labels. It now selects the
continuous preview image anchor, dispatches the existing comment action
to a test capture target and verifies the exact caption and source line 3.
A further run of the embedded image fixture with `--large-source --references`
verified link activation and saving the original after closing the reader.
These test-only changes do not affect the optimized build.

Clean install, reinstall,
upgrade and damaged package rejection passed. All 1,857 checksums and
362 gallery links verified. WebKit loaded 321 images at 420 and 1320 px
without horizontal overflow.

Physical GNOME input and graphics, live accounts, a fresh host, current
cross-platform CI, [MarkNoria GTK delivery](design/gnome/marknoria-sdk-review.md)
and consolidated user acceptance remain open.

## R4.3 HTML visit — 2026-12-20

The [Wayland package](gnome-native-desktop-check.md) uses GTK SHA-256
`670e5b9e6ec31660489966af64955e692b873fd4b40762e93a2841760de2880e`. Gateway and
diagram worker are unchanged. See `review/html-visit/` for test reports
and eight optimized captures. The selective Web reference remains local
main `7f8241e` including `015a585`. Main is unchanged.

The previous package lost the HTML Preview search bar on returning to a
chat. Reproduced with two conversations opening the same file and using
different queries and case settings. The GTK controls now reuse the
ordinary file visit and its revision check and 4 KiB query limit.
An unchanged file restores the bar, text and case preference. WebKit
counts matches without moving the reader or activating a selection.
The first explicit Next or Previous starts a fresh search in that
direction. Changing the query or Aa also starts a search. The view
restores a mapped heading, without promising pixel position or an exact
WebKit hit ordinal. An updated file drops the stale search. The original
passive content policy and isolated WebKit surface are unchanged.

```sh
python3 scripts/smoke-gnome-navigation.py "$BUNDLE" --output "$QA" --html-visit
python3 scripts/smoke-gnome-navigation.py "$BUNDLE" --output "$QA" --html-visit --large-type
for suite in html source-reload source-search edit-find
do
  python3 scripts/smoke-gnome-"$suite".py "$DEBUG_GTK" "$GATEWAY"
done
```

Ubuntu 26.04.1, GTK 4.22.4, private GNOME Wayland, virtual displays,
disposable profiles and simulated providers. Each Release run passed
11 assertions. Normal and enlarged screenshots show the same second
heading before and after the switch. The first explicit forward search
moves to the first occurrence. The English single-result label now reads
`1 match`. The debug fixture also measured the heading offset in the
rendered document and checked WebKit's backward search option. A check
that assumed Source always opened on page one failed at the restored
chapter. The fixture now verifies the second heading's byte position and
original tag, goes back a page, then checks the root tag. Original HTML
and CRLF save checks, isolated clipboard, renderer recovery and passive
resource checks passed.

482 native tests and four separate diagram and HTTPS tests passed.
Clippy completed with warnings. Release reported 154 warnings including
deprecated APIs. Some sandboxed WebKit subprocesses logged GLib-GIO
warnings when releasing bus names after disconnection, including on the
baseline. The debug fixture verified owned WebKit processes exited.
The optimized installed workflow passed with no application hooks using
`python3 scripts/smoke-gnome-release.py "$BUNDLE" --viewers --language`.
It covered viewer return, language switches, original HTML and structured
file saves, source editing, PDF, table and image controls. Private portal
interfaces emitted GDK warnings. Clean install, reinstall, upgrade and
damaged bundle rejection passed. All 1,831 checksums and 350 gallery links
verified. WebKit loaded 310 images at 420 and 1320 px without horizontal
overflow.
The [source timing report](#r43-source-header--2026-12-20) belongs to
the previous build. Physical GNOME input and graphics, live accounts,
a fresh host, current cross-platform CI, [MarkNoria GTK delivery](design/gnome/marknoria-sdk-review.md)
and consolidated user acceptance remain open.

## R4.3 Source header — 2026-12-20

The [Wayland package](gnome-native-desktop-check.md) uses GTK SHA-256
`5da3be0e1e8bd95b7c044f3916a00d7e59f8739a37672a3ded64769aa521bdf6`.
Gateway and renderer binaries are unchanged. See `review/source-header/`
for build information, timings and four optimized captures. Main remains
Web Desktop. The reference here is local main `7f8241e` including `015a585`.

The previous Source header displayed an abbreviated absolute path that
obscured the start of the filename. The shared workspace header now shows
the filename on the first line alongside the mode selector and actions.
The second line uses the relative directory or root folder. Both labels
expose the full path on hover. The filename keeps its dirty indication
through mode and language changes. Embedded Git review keeps its own
path. The display transformation does not affect request paths.

```sh
python3 scripts/smoke-gnome-navigation.py "$BUNDLE" --output "$QA" --source-visit
python3 scripts/smoke-gnome-navigation.py "$BUNDLE" --output "$QA" --source-visit --large-type
python3 scripts/smoke-gnome-navigation.py "$BUNDLE" --output "$QA" --source-timing
python3 scripts/smoke-gnome-source-search.py "$DEBUG_GTK" "$GATEWAY"
# Set FIRST_RUN to the successful source-search directory printed above.
python3 scripts/smoke-gnome-source-search.py "$DEBUG_GTK" "$GATEWAY" --graphics-cache-from "$FIRST_RUN"
```

Ubuntu 26.04.1, GTK 4.22.4, isolated GNOME Wayland sessions, disposable
files and simulated providers. The Release runs passed 15 checks per
font profile, including two chats sharing a filename with separate
searches. Reviewed the normal and large type screenshots. The editor,
edit search, source search and reload workflows passed on the debug build.

The 4,229,226-byte fixture has CRLF, Chinese, emoji, literal trailing
spaces and a 4 MiB line. The debug harness dispatches the first request
at window presentation. It then clears and reloads the model three times
with the pane mapped. The last run measured the following times in ms.

| Graphics cache | First model observed | Next GTK after-paint | Largest opening heartbeat gap | Three reopen frames |
| --- | ---: | ---: | ---: | --- |
| Empty | 554 | 623 | 551 | 41, 52, 51 |
| Six graphics files reused | 83 | 100 | 82 | 39, 36, 53 |

Only driver caches from the successful same-suite run were copied. Each
run used fresh app and document caches. The earlier pair measured 622 and
97 ms to after-paint. Temporary diagnostic logging on the prior debug build
placed the first worker result at 36 ms and GTK handling at 544 ms.
Graphics startup contributes substantially to the delay here. No renderer
override ships. These are host observations, not physical display latency
or a product speedup. Debug native peak RSS across the full search
workflow was 407,568 and 383,332 KiB. Later search and screenshot steps
still saw maximum heartbeat gaps of 220 and 66 ms.

With Release already running, the harness closed the pane between
desktop file activations. The first AT-SPI insert notification was
missing although the visible text check passed. The next three took
48, 47 and 48 ms from child launch to text insertion. Subsequent full
accessibility tree queries alone took 341, 313 and 422 ms. The older
external activation measurement included these queries. An intermediate
probe slept for every queued event, adding about 110 ms per activation.
The checked-in observer sleeps only while the event queue is idle.
An insertion notification is distinct from GTK paint.

The shared graphics cache helper also passed the continuous Preview
fixture with a 15,393,870-byte report copy. Opening after the first
shell frame took 339 ms with a maximum opening heartbeat gap of 30 ms.
The run covered outline jumps, diagrams, images, wide tables, formulas
and unsaved edits. Native peak RSS across the mixed workflow was
503,564 KiB. This was a debug run using GskVulkanRenderer.

482 Rust tests and four additional diagram and HTTPS tests passed.
21 private desktop and four graphics cache tests passed. Clippy completed
with warnings. Release reported 154 warnings including deprecated APIs.
Private desktop services logged startup and teardown warnings.
Clean install, reinstall, upgrade and damaged bundle rejection passed.
All 1,813 checksums and 341 gallery links verified. WebKit loaded all
302 offline images without horizontal overflow at 420 and 1320 px.
Physical GNOME devices, live accounts, fresh installation on another
host, current cross-platform CI, [MarkNoria GTK delivery](design/gnome/marknoria-sdk-review.md)
and consolidated usability review remain open. HTML Preview search
restoration remains separate from ordinary source search.

## R4.3 Source visit — 2026-12-20

GTK SHA-256 `cd60458fc463c7290b63120a150df7e78a99234ab68fa98a6dbbadc3fd931406`.
The [Wayland package](gnome-native-desktop-check.md) retains the previous
gateway and diagram worker. See `review/source-visit/` for the build
identity and eight optimized captures. The independent GNOME branch
uses local main `7f8241e` including `015a585` as its Web reference.

A second chat inherited the previous source search's Aa toggle. Searching
for `reset` missed `RESET` even though it was visible. Returning to a chat
also lost its query. The source viewer now clears Aa on close and stores
the query, visibility, case setting and hit offset in the existing
in-memory reading context. Reopening a file or reloading it checks its
revision before restoring search. The Rust search worker recalculates
matches. The viewer keeps the 4 KiB query limit and existing unsaved-edit
guards. Search restoration excludes the separate WebKit HTML preview.

```sh
python3 scripts/smoke-gnome-navigation.py "$BUNDLE" --output "$QA" --source-visit
python3 scripts/smoke-gnome-navigation.py "$BUNDLE" --output "$QA" --source-visit --large-type
for suite in source-search source-reload edit-find source-edit
do
  python3 scripts/smoke-gnome-"$suite".py "$DEBUG_GTK" "$GATEWAY"
done
```

The 1,200-line CRLF fixture includes Chinese and two terminal spaces.
Each font profile passed 13 checks. The second case-sensitive result at line 782 survives a switch. Previous
returns to line 5. A second query, dismissal, same-name replacement,
draft preservation and explicit close passed at default size and 20 px
UI / 24 px content on Ubuntu 26.04.1 with GTK 4.22.4. The initial test
used the tooltip as an accessible name. The rendered toggle exposes Aa.
The large-font test initially expected an always-visible Find button. It
now uses More actions when necessary. An intermediate capture truncated
the result count. The shared adaptive toolbar keeps navigation together
and moves the group to a second line when needed. The debug run also verified the third match beyond 4 MiB in a single
line. Search, reload, editor and edit-find suites passed.

481 native tests and four separate diagram and HTTPS tests passed.
Eight Web test files passed 48 checks on this branch. Clippy completed
with warnings. The optimized library reported 154 warnings including
deprecated APIs. A 4,229,226-byte debug source search fixture recorded
a 551 ms heartbeat gap on initial open. In a separate optimized probe
on the same fixture, three file activations took 854, 591 and 581 ms
from launching the second process to finding the first line through
AT-SPI in the running app. The probe closed the pane between opens.
These observations include launching, routing and accessibility queries.
They do not measure first paint or main-loop latency. The private desktop
services also logged startup and teardown warnings.
The installer passed clean install, reinstall, upgrade and damaged package
rejection. All 1,796 checksums and 336 links verified. The offline gallery
loaded 298 images at 420 and 1320 px without horizontal overflow.

Tests used private Wayland displays, disposable files and simulated
providers. Physical GNOME input, GPU and scale, live accounts, fresh
installation on another host, current cross-platform CI and consolidated
user review remain open. The [MarkNoria GTK constraints](design/gnome/marknoria-sdk-review.md)
still apply. Main is unchanged.

## R4.3 EPUB visit — 2026-12-20

The [Wayland bundle](gnome-native-desktop-check.md) uses GTK SHA-256
`2bdca1a2c704e54ed9334ee2ce9428ab1a3938f0e708289217d32e45fba1a77d`.
The gateway and diagram worker are unchanged. The selective port tracks
local main `7f8241e` including `015a585`. See `review/epub-visit/` for
the build identity, verification reports and 12 optimized captures.

The PDF checkpoint build left the chapter search bar, text and case
option visible when a second conversation opened the book. One bookmark
per book could also displace a previous chat's reading position.
The GTK view now clears these controls on close. First open still uses
the shared bookmark. A return to the same conversation restores a small
descriptor from the running app's 128-session history. The gateway
reopens the book and validates its edition before the UI uses the saved
chapter, resource, fragment, reading anchor, layout, contents offset
and section search. No reader handle or page content goes into history.
Search text is limited to 512 bytes. WebKit would jump to the first
match on resuming search, so highlighting waits for explicit navigation
or a query change. The separate whole-book dialog is outside this history.

```sh
python3 scripts/smoke-gnome-navigation.py "$BUNDLE" --output "$QA" --epub-visit
python3 scripts/smoke-gnome-navigation.py "$BUNDLE" --output "$QA" --epub-visit --large-type
python3 scripts/smoke-gnome-navigation.py "$BUNDLE" --output "$QA" --pdf-visit
```

Ubuntu 26.04.1 with GTK 4.22.4, private GNOME Wayland displays, disposable
profiles and simulated providers. Each optimized EPUB run passed 15
checks including edition replacement and immediate selection after Close.
Both bookmark pairs had identical character anchors, p17 at default
size and p16 at 20 px UI / 24 px content. PDF passed 9 checks.
Virtual wheel input did not move the EPUB reliably. The check uses four
Next page actions. One trial sampled the third save after 350 ms, before
the 600 ms save timer fired. Both captures showed the fourth position.
The fixture now awaits a new bookmark for every move and checks the
full CFI. An early run overlapped other checks. The recorded EPUB and
debug runs were repeated serially after compilation. A whole-book dialog
capture once sampled a blank first frame. Debug-only checks now use the
existing painted-frame helper with its pixel check. The mock OpenCode
provider also handles the real startup event subscription.

Debug checks covered paginated page identity, rapid replacement, restart,
selection, clipboard, 122 matching sections and a separate 24 MiB filler
fixture. Gateway replacement recovered the supplement at fragment s70
and 140 paged results. Changed-file recovery rejected stale replies.
The broader debug run exercised a 589-item chat, draft retention, Send,
Steer, Stop, reconnection, Git and restart. Some private desktop services
logged warnings at startup or teardown. The GTK navigation logs were clean.

481 native tests and four separate diagram and HTTPS checks passed.
Compilation and Clippy still report warnings including deprecated APIs.
The installer passed clean install, reinstall, upgrade and damaged bundle
rejection. The local gallery loaded 290 images at both 420 and 1320 px
without horizontal overflow. All 327 links and 1,779 checksums verified.

Physical input, scaling and GPU behavior, live accounts, installation on
a second machine, current cross-platform CI and consolidated usability
review remain open. The [MarkNoria GTK delivery constraints](design/gnome/marknoria-sdk-review.md)
still apply. Main is unchanged.

## R4.3 PDF visit — 2026-12-20

The [Wayland package](gnome-native-desktop-check.md) contains GTK SHA-256
`551dbd6c48c557ac722dcb001cee4c981b930604aa7cfa2ff4cc0faa91eba13d`.
The gateway and diagram worker are unchanged from Git visit.
See `review/pdf-visit/` for screenshots and test evidence. The selective
port still tracks local main `7f8241e` including GitHub main `015a585`.

The previous build opened the second conversation's first PDF in Text
with the previous search bar and case setting. On return it had lost
the query, results and outline. The native viewer now starts a new file
in Preview and restores a previous visit only after the gateway authorizes
the file and its path, hash and page match. A changed document starts on
the first page. The running app keeps page, mode, zoom, scrolling, panel,
case and queries within the gateway's 256-byte limit. Search reruns for
the saved result window. Closing search hides its results and clearing
the query releases the result column. Passwords, selections, page content
and gateway handles are excluded from the session history.

An intermediate build reproduced a second failure. Activating Close PDF
via accessibility and selecting another session immediately could close
that session's PDF. The shared workspace close button now dispatches
activation synchronously. The normal GTK pointer path and each pane's
existing edit and close guards still apply.

```sh
for pane in pdf git tabular favorites
do
  python3 scripts/smoke-gnome-navigation.py "$BUNDLE" --output "$QA" --"$pane"-visit
done
python3 scripts/smoke-gnome-navigation.py "$BUNDLE" --output "$QA" --pdf-visit --large-type
```

On Ubuntu 26.04.1 with GTK 4.22.4, the optimized build passed 9 PDF
assertions each with default fonts and 20 px UI / 24 px content, 9 Git,
14 tabular and 14 favorites assertions. Both the PDF and Git cases
switch immediately after Close. The tabular case also verifies the
next grid is available. The fixtures used private GNOME Wayland
displays, disposable profiles, real GTK and gateway binaries and
simulated providers. No model turn was started in these navigation tests.

The debug PDF fixture reopened a 70-page document on results 33–64,
at zoom 1.35 with a vertical offset of 60 px. Further checks covered
keyboard link activation, drag selection, portal cancellation, encrypted
gateway recovery, stale replies and changed-file conflicts. The broader
debug run passed 589-item conversation, draft, Send, Steer, Stop,
reconnection, Git, file opening and restart checks. Some private desktop
services logged startup and teardown warnings. The application logs
for the five navigation tests contained no warnings, criticals or panics.

The native library passed 480 tests plus four separate diagram and
HTTPS tests. Clippy completed with warnings. The optimized library build
reported 154 warnings. Clean install, reinstall, upgrade and corrupted
bundle rejection passed. All 1,755 checksums and 314 gallery links
verified. The offline gallery loaded 278 images including 10 new captures
at 420 and 1320 px without horizontal overflow.

The visit is in memory for the running application. The results list
retains its page window, without a guarantee of the same individual
row position. Physical input, GPU and displays, live providers, clean
installation on another host, current cross-platform CI and consolidated
user acceptance remain open. Main was not modified.

## R4.3 Git visit — 2026-12-20

The [Wayland package](gnome-native-desktop-check.md) now contains GTK SHA-256
`50f358db72b2071b98c89fe2331a6408628f1ea6e35b0d55fbeb82474a9a73cd`.
The gateway and diagram worker are unchanged from Tabular visit.
See `review/git-visit/` for screenshots, test evidence and build hashes.

On the preceding package, returning to a historical commit in chat A
showed the staged diff from chat B, including Unstage file. The two chats
shared a worktree. The workspace remembered the repository alone.

Each session now records the review mode, changes scope, filter, full
commit hash, file path, list positions, divider positions and diff page
line. Switching away clears the old models and invalidates pending reads.
An outstanding Git write still prevents the switch. Returning reloads
the status or history, reselects only identities still present in the
filtered results and requests a fresh diff. A missing file clears the diff.
No mutation is stored or replayed. The first repair lost the branch subtitle
in History. A separate status read now supplies the current branch without
populating the commit file list.

Automatic restoration reads at most five 100-commit pages and stops if
the server reports no progress. Load more commits remains available for
deeper history. Filters use the existing 4 KiB limit. On a changed diff
the page line is clamped to the new length. Exact pixel position inside
the diff is outside this check.

```sh
python3 scripts/smoke-gnome-navigation.py "$BUNDLE" --output "$QA" --git-visit
python3 scripts/smoke-gnome-navigation.py "$BUNDLE" --output "$QA" --git-visit --large-type
python3 scripts/smoke-gnome-interface.py "$BUNDLE" --output "$QA" --phase git
python3 scripts/smoke-gnome-interface.py "$BUNDLE" --output "$QA" --phase git-zh
```

Both sizes passed nine assertions in isolated Ubuntu 26.04.1 GNOME
Wayland sessions. Each run restored a filtered commit across 103 loaded
entries, the staged scope and the independent draft. External edits
appeared on return. Removing the unstaged change cleared the old diff.
The fixture compared the staged patch before and after. An earlier run
selected a row before the new scope finished loading. The fixture now
waits for the updated count and removal of the old diff.

English and high-contrast Chinese reviews passed, including an explicit
unstage of one mixed file in a disposable worktree. The Release passed
all 14 tabular visit assertions again. The debug smoke passed with GTK
4.22.4 and simulated providers, covering 589 conversation items, draft
retention, Send, Steer, Stop, reconnect, stale-turn recovery, Git reads
and writes, stale responses, opening a document and returning to Git,
desktop file opening and paused queue restoration on restart.

The GTK suite passed 479 tests plus four separate diagram, Mermaid and
HTTPS checks. The optimized build reported 154 warnings, mostly deprecated
interfaces. Clippy completed with warnings. Installation and upgrade
checks passed. All 1,732 package checksums matched. The offline gallery
has 10 new captures and 303 verified links. All 268 images loaded without
horizontal overflow at widths of 420 and 1320 px.

These checks use temporary profiles, virtual monitors and simulated
providers. Physical display and input, live providers, fresh installation
on a second machine, remote CI and user acceptance remain open.

## R4.3 Tabular visit — 2026-12-20

The [Wayland package](gnome-native-desktop-check.md) now contains GTK SHA-256
`bd09d094502167213e10065cb4da5b477b1f41c122334dcf64887759ff25dbeb`.
The gateway and diagram worker are unchanged from Favorites scope.
The latest screenshots and test reports are in `review/tabular-visit/`.

The preceding build remembered only the table path. Switching away
from the second SQL page of a semicolon CSV and returning opened the
first page of Data and discarded the pending SQL. A separate defect made
Table settings disappear for multi-sheet workbooks because the selector
inside a closed popover was hidden. File type and sheet count now control
the button directly.

The native workspace stores a bounded, in-memory view per session.
The worker reopens the table through the existing gateway and checks
the authorized path and content hash before rerunning the last submitted
read-only query for the visible page. It never submits the draft. A changed
file opens with fresh raw data and a notice. Reconnecting to a stopped
gateway retains the stricter conflict check. Closing the table clears the
editor and grid. Cached views hold no rows or gateway leases.

The view records delimiter, sheet, Data or SQL, drafts and Compact per sheet,
page offset, Wrap, adjusted column widths, grid position and chart settings.
Drafts above 256 KiB in aggregate block a session switch with a notice.
The adjusted schema budget is 64 KiB per visit. The session cache evicts
the least recently used entries at its existing 128-entry limit.

```sh
python3 scripts/smoke-gnome-navigation.py "$BUNDLE" --output "$QA" --tabular-visit
python3 scripts/smoke-gnome-navigation.py "$BUNDLE" --output "$QA" --tabular-visit --large-type
```

The Release checks used isolated Ubuntu 26.04.1 GNOME Wayland sessions
and simulated providers. Both text sizes kept the CSV query page and its
unsubmitted draft, an independent TSV data page, and an XLSX chart and
second-sheet result. Returning to the first worksheet restored its own
Chinese draft. Closing the workbook kept it closed. After dragging
the column divider and scrolling both axes, all sampled row positions matched
before and after switching. Both runs measured a 459 px column starting at
x=921. Row 1087 returned at y=658 with regular text and row 1092 at y=645 with
large text. Each run passed all 14 assertions.

The initial gateway-stop test timed out while opening history with a gateway
authorization error. Its simulated OpenCode service also rejected the event
subscription. The fixture now uses the existing idle event stream and handles
connection refusal during the deliberate stop. Both recovery and conflict
checks passed twice. The original authorization error did not recur and its
cause is unconfirmed. No production authorization checks changed.

The debug fixture also exercised column resizing, wrap, full cell copy,
read-only SQL, 200 columns and a 10,000-row, 40-column CSV. That single
3,261,041-byte run took 67 ms to open and 50 ms to query. The longest
observed main-loop gap was 35 ms. These timings describe the fixture only.

The GTK suite passed 478 tests plus the four separate diagram, Mermaid queue
and HTTPS image checks. The build reported 154 warnings, mostly deprecations.
Clippy completed with warnings. Release checks passed for chart settings
and clipboard, 12 reader navigation assertions, 14 favorites assertions
and the 20-capture light and dark interface test. The local install and
upgrade checks passed. All 1,713 checksums matched. The gallery has 17 new
captures and 292 verified links. All 258 images loaded at 420 and 1320 px
without horizontal overflow.
Physical display and input, live providers, fresh installation on another
machine and remote CI remain outside these checks. User acceptance is open.

## R4.3 Favorites scope — 2026-12-20

The [Wayland package](gnome-native-desktop-check.md) contains GTK SHA-256
`60a900314b8c72645804c2fdbb751b8d4c966798dcf56aa16fc1332a84545957`
and gateway SHA-256
`efecccf9980e4adc38dd3b44dc8331cf7753f9ad564c2801f8df5139b59b8875`.
The diagram worker is unchanged. The local package records hashes and
validation evidence under `review/favorites-scope/`.

In the preceding package both the chat star and the Local workspace menu
opened the entire collection. With four saved entries, the Codex star
showed an OpenCode reply first and reported four results. Following
R4.3 screen 41 (Favorites), the star now
shows the two matching entries, a complete reply and an excerpt. Only
Global favorites offers export. Export sits immediately before Close.
The star count is independent of the search text. Switching sessions
invalidates outstanding count requests.

The existing Rust gateway accepts optional paired `backend` and
`threadId` arguments on GET `/studio/favorites` and
`/studio/favorites/count`. Omitting both keeps the global API. Incomplete
pairs return HTTP 400. SQLite narrows the rows before body decoding,
search and the result limit. The counter reads only the count. Global
export still includes every session.

The workspace retains the scope, query, list offset, selected ID and
Preview or Source choice. It fetches fresh results and reopens the item
only if still present. The reader and favorites share GTK list position
restoration. A dirty editor prevents scope and session changes.

```sh
python3 scripts/smoke-gnome-navigation.py "$BUNDLE" --output "$QA" --favorites-visit
python3 scripts/smoke-gnome-navigation.py "$BUNDLE" --output "$QA" --favorites-visit --large-type
python3 scripts/smoke-gnome-release-favorites.py "$BUNDLE"
python3 scripts/smoke-gnome-favorite-source.py "$BUNDLE" --backend codex
python3 scripts/smoke-gnome-favorite-source.py "$BUNDLE" --backend opencode --language zh-CN
```

Each font size passed 14 assertions. On a 28-entry list the same visible
row returned at y=360 with regular text and y=413 with large text.
An earlier test switched away before verifying the second session's Close
action, then expected the panel to stay closed. Both sizes restored the
session's 25 entries. The fixture now waits for dismissal before switching.
Immediate switching during the button animation remains unqualified.

The 12 reader navigation assertions and workspace, browser and archive
checks passed. Two general interface attempts ended without a full result,
one with SIGTERM. The isolated rerun produced all 20 captures and verified
keyboard selection across the last table row, copying and caret restoration.
The cause of the interruptions remains unknown. The fake export portal
logged two GDK warnings about missing Registry and Inhibit interfaces.

GTK passed 476 tests and all four optional diagram, queue and HTTPS
checks. The gateway passed 288 with two ignored. Both Web favorites and
review notes test files passed. The optimized GTK and gateway builds
reported 154 and two warnings respectively. Clippy completed with warnings.
The local install and upgrade checks passed. All 1,683 package checksums
matched. The gallery includes 14 new captures and 274 valid links. All
241 images loaded without horizontal overflow at 420 and 1320 pixels.

The installed Codex and OpenCode checks used English and Simplified
Chinese respectively. They covered historical responses, full source
including CRLF and NUL, optional questions, explicit saving, refusal of
oversized sources and preservation of the chat draft. The bilingual
workflow covered export cancellation, failure and success. These checks
used private profiles with simulated providers on virtual GNOME Wayland
displays under Ubuntu 26.04.1. Physical input, live model behavior and
other platforms remain outside this checkpoint. Main is unchanged.

## R4.3 Reader navigation — 2026-12-20

The [Wayland package](gnome-native-desktop-check.md) uses GTK SHA-256
`152fcc74a8b75eee77659bdd6eeb4efac2aa01e89aa0e75b263665c0cbf2f2a5`.
The gateway and diagram worker are unchanged. See
`review/outline-visit/build.json` for source and binary hashes.

The previous package opened an unrelated document with another session's
drawer still visible. It also cleared queries on every open. Following
the R4.3 navigation design (screen 14),
the first row now has separate Table of contents and Search document
buttons. Each opens a full-height panel with its own close action. Esc
returns focus to the corresponding button. Ctrl+F is scoped to the reader.

The index worker derives parent positions and lowercase labels from the
existing gateway outline. Filtering walks that index in reverse to keep
ancestors. GTK binds only visible rows and activates the original heading
position. Filtering trims outside whitespace. Exact source search keeps it.
The session and link history keep queries, submission state, filter and
viewport offsets in memory, without storing result snippets or GTK models.
A restored submitted query runs against the current index. Edits to the
query cancel older replies. A different revision drops old selection,
scroll offsets, source anchors and table positions. A hidden search can
still be refreshed when the document returns.

```sh
python3 scripts/smoke-gnome-navigation.py "$BUNDLE" --output "$QA" --outline-visit
python3 scripts/smoke-gnome-navigation.py "$BUNDLE" --output "$QA" --outline-visit --large-type
python3 scripts/smoke-gnome-release-large.py "$BUNDLE" --reference "$REVIEW_MD" --reference-cell 1812 2
```

Installed checks on Ubuntu 26.04.1 with private Wayland displays and
simulated providers ran on the optimized binaries above. No live model
turns, personal profile or physical inputs were used. Normal and enlarged
text each passed 12 assertions. Filtering Phase 73 retained its parent
and opened source line 291. The recorded heading and search row positions
before and after a session round trip were 402 and 840 pixels at normal
size, 429 and 810 at enlarged size. A revised document replaced the
previous match on line 57 with the current one on line 3. Fourteen
captures were inspected and added to the review page. The standalone installer and all 1,657
package checksums passed. Both 420 and 1320 pixel views loaded all
227 gallery images without horizontal overflow. All 259 links resolved.
Earlier gallery groups keep their own build labels.

The old Source page is kept offscreen while new content is pending.
GTK 4.22 invalidated its vertical scrollbar trough during the first
snapshot of a wrapped Source page in the 32 MiB test. The new buffer
keeps the scroll adjustment and defers automatic scrollbar display until
after a mapped frame. No GTK warnings are filtered out of the large
reader test. The first keyboard check timed out on the
initial versus returned character position. Waiting for animations
alone still showed y=74 initially and y=62 after Ctrl+Home. The initial
view includes 12 pixels of top margin. GTK aligns an offscreen caret to
the viewport edge when revealing it. The test now verifies initial
visibility and two Page Down and Ctrl+Home round trips. On both generated
files the second trip measured y=62, -605 and 62, with the viewport
starting at 62. The two-pixel tolerance compares equivalent returns.

Both full runs with fresh profiles passed, including the final
wrapped page, and neither produced a GTK warning. On the first full pass,
the 15,393,870-byte report copy opened in 2,364 ms including startup.
Its last heading opened at line 1837. A hit at line 1812 column 2
selected 78 visible bytes on the last text page and copied 215,284 bytes.
The original hash was unchanged. Two generated 32 MiB tables with LF
and CRLF opened in 823 and 788 ms in the running app, jumped to line
19818, and passed paged editing, explicit save and column checks.
The initial Source windows were at most 130,775 bytes. The app and
gateway peaked independently at 386,740 and 66,960 KiB RSS, with zero
WebKit content processes observed. The second run observed
2,581, 839 and 643 ms respectively
and the same scroll positions. These are individual observations
through accessibility automation on a virtual display.

Other reruns covered 15 session and terminal checks, table replacement,
English and Chinese mode menus, long values, links, SQL and comments,
the installed language and recovery workflow and a 20-image visual
review including dark mode. The normal library suite passed 476 tests.
The four optional diagram, rendering queue and HTTPS tests also passed.
The optimized build emitted 154 warnings. Clippy completed with
warnings. Registry and Inhibit remain unavailable on the simulated
portal. Physical devices, display drivers and live provider configurations
remain outside this checkpoint. See the
[desktop checklist](gnome-native-desktop-check.md).

## R4.3 File tree — 2026-12-20

The [Wayland package](gnome-native-desktop-check.md) uses GTK SHA-256
`3eacfa1ca8940b4c0cec02bc12742681aeea1d1ce01b1e26098c1eafac836d82`. The gateway and diagram worker are unchanged.
`review/file-tree/build.json` records the build and local source hashes.

On the preceding Release, returning to Files reopened a project with
its subdirectories collapsed. Projects with the same path could also
share the previous session's tree. Files now discards the outgoing
model and reconstructs the saved expansion, paging targets, visibility
options, filter, selection and scroll offset from small descriptors.
Only entries returned by current project and shared-folder services can
be expanded. The existing 64-folder and 20,000-node limits still apply.
The code waits for current roots and pending listings before restoring
scroll. It abandons pending restoration on direct list input. A late
folder chooser reply cannot replace the next session's project.

```sh
python3 scripts/smoke-gnome-navigation.py "$BUNDLE" --output "$QA" --tree-visit
```

The previous Release failed the nested folder check. On the updated
Ubuntu 26.04.1 Wayland build, the fixture opened validation/builds with
80 files, changed projects and returned. The row for `build-58.md` was at
y=340 before and y=340 after switching. The second session on
the same directory started with descendants collapsed. It retained the
last file independently of the first session. The two-pixel tolerance
applies to the unchanged fixture. Tree edits or typography changes can
move entries. This check does not cover every shared mount or a tree
at the node limit.

The optimized package also reran the 15 session and terminal checks,
the 51-row table replacement scenario, Files actions, installed language
switching, editing and process recovery. All 475 regular and four optional
library tests passed. The optimized build reported 154 warnings and Clippy
completed with warnings. The simulated portal lacks Registry and Inhibit.
The long batch received SIGTERM during the installed test without
producing its result. The cause remains unknown. A separate run with
a fresh profile on the same build passed. See `installed-retry.json`.
The preceding [session workspace](#r43-session-workspace--2026-12-20)
checkpoint covers large text, Session Map, Web checks and the wider chat
and navigation suite. Those captures retain the earlier build label.

The offline gallery includes nine captures from this build. The final
package verified 1,621 manifest entries, 213 images and 244 gallery links.
The local installer checked fresh installation, reinstall, upgrade,
desktop registration and rejection of corrupted input. Physical display
scaling, real accounts, GTK SDK adoption, exact reader outline and search
restoration and consolidated usability review remain open.

## R4.3 Session workspace — 2026-12-20

The [Wayland package](gnome-native-desktop-check.md) uses GTK SHA-256
`cf3a9715cbab0d70849fc3f30dc5990a896fa0c692b1af4745006030f90a7fea`. The gateway and diagram worker are unchanged.
`review/session-workspace/build.json` records local source and binary hashes.
Work stays on the independent GNOME branch.

On the preceding package the sidebar, chat title and draft changed while
the right workspace continued showing the previous project's operations.md.
One global PTY also served all sessions. The first correction reopened
the document, but a table with a hidden column returned to page one with
all columns visible. The two failures have separate regression fixtures.

- The workspace now remembers the navigation path for up to 128 recently
  used backend and session ID pairs in memory. A closed pane stays closed.
  Map and Resources can follow selection into an unvisited session.
  Existing viewers reopen through their regular authorized services.
  No inactive GTK document trees or Markdown source copies are retained
  by this history. The shared divider keeps its size.
- Markdown visits keep the mode, source line, revision and bounded table
  settings. The [linked document update](#r43-linked-document-returns--2026-12-21)
  limits Back history to the active visit. Matching versions can restore up to 32 table
  page and width records and 32 column selections per visit. A changed
  file starts with fresh table settings. Search results have priority
  when opening a matching cell. Files remembers its project and filter.
- Unsaved changes in the document, source editor or comments keep the
  current session selected. The notice leaves the connection status
  intact. Saving or discarding remains explicit. In-progress Git writes
  use the existing close guard.
- Each live terminal has its own native VTE and gateway PTY. A generation
  routes input, output, resize and stop events. Returning to a running
  shell reuses it. Hiding the panel leaves it running. Deleting a session
  with a live shell requires stopping the shell first. Up to 16 terminal
  panels can be retained. At capacity an exited panel can be reclaimed.
  No live shell is evicted to make space. Quit confirms all live shells
  together when several are running.

Run these checks separately on private GNOME Wayland displays.

```sh
python3 scripts/smoke-gnome-navigation.py "$BUNDLE" --output "$QA" --session-workspace
python3 scripts/smoke-gnome-navigation.py "$BUNDLE" --output "$QA" --session-workspace --large-type
python3 scripts/smoke-gnome-navigation.py "$BUNDLE" --output "$QA" --table-visit
```

All three ran against the optimized package on Ubuntu 26.04.1. Each
session test passed 15 assertions, including two providers with the same
ID, unsaved edits, distinct Shell PIDs, canceled quit and writes to the
same filename in two temporary projects. Stopping one process left the
other usable. Both were reaped. The separate 51-row table fixture kept
page two and two of three columns after return. Replacing the file
restored three new columns. None of these fixtures sent a model turn.

The same build passed Files, Session Map, delayed turn events, 32
navigation assertions, eight chat table checks, light and dark split
views, installed language switching, process recovery and draft retention.
The pager bounds were identical across first, last, previous and typed
page entry. The simulated file portal logged GDK warnings for missing
Registry and Inhibit interfaces. The library passed 475 tests plus all
four optional engine and HTTPS checks. Clippy completed with warnings.
The optimized build still reported 154 warnings. Six Web test files
covering session boundaries, state, persistence, the document workspace
and tools passed 47 checks on this branch. GitHub main was still
`015a585`, included in the local Web reference `7f8241e`.

The local installer passed clean install, reinstall, upgrade and damaged
package checks. All 1,604 manifest entries and 234 gallery links verified.
The offline gallery loaded all 204 images with no horizontal overflow at
420 and 1,320 pixels. It includes 27 current images.

Scope limits include session history only for the running app, shared
browser tabs, and incomplete restoration of nested Files expansion,
exact scroll offsets and reader outline and search state. Column widths
are captured but the new table fixture only asserts page and column
selection. The virtual displays and simulated providers leave physical
GNOME input and scaling, real accounts, fresh macOS and Windows builds
and final usability review open. The [MarkNoria GTK SDK constraints](design/gnome/marknoria-sdk-review.md)
still apply.

## R4.3 Composer keyboard — 2026-12-20

The [Wayland package](gnome-native-desktop-check.md) has GTK SHA-256
`894cf1f5f7cf0f17c9d1965aa258bdb5018bc339bb2703fddd854dc21155b1a8`. The gateway and diagram worker are unchanged.
`review/composer-keys/build.json` records the local source and executable
digests. This work stays on the independent GNOME branch.

In the previous release, pressing Enter in a ready composer inserted a
newline and the fixture timed out waiting for a request. A single GTK
key controller now gives the input method and the current completion first
chance at Enter. With neither active, Enter and Ctrl+Enter use the enabled
primary action. Shift+Enter inserts a newline even with a suggestion open.
Ctrl+Shift+Enter retains Continue. The placeholder names the current
backend and the status line shows the idle shortcuts. Router omits the
shell hint. The copy command uses the shared localized confirmation
and empty-response text with the current provider name.

Run each check separately on an isolated Wayland display. The IME test
uses the extracted Ubuntu IBus libpinyin engine described in the
[IME record](#native-wayland-ime-composition).

```sh
python3 scripts/smoke-gnome-interface.py "$BUNDLE" --output "$QA" --phase composer-keys
python3 scripts/smoke-gnome-interface.py "$BUNDLE" --output "$QA" --phase composer-keys-zh
python3 scripts/smoke-gnome-ime.py "$BUNDLE" --engine-root "$PINYIN"
```

The two optimized composer fixtures ran on Ubuntu 26.04.1 under private
GNOME Shell sessions. English used a 1600 × 1000 display. Chinese used
1280 × 850 with larger text and dark high contrast. Each captured the
empty input, the two-line draft and the editor beside Markdown. Each
private provider received exactly two starts with the expected text, one
Steer and one Stop for the current turn. Empty Enter, choosing /copy with
either send shortcut, a newline during completion and Continue with a
draft produced no extra requests. The Chinese run also reproduced a
hard-coded English copy notice during development. Both optimized runs
checked the translated confirmation.

With a real IBus candidate popup, neither Enter nor Ctrl+Enter sent a
partial draft. Space committed the selected candidate. One explicit
Ctrl+Enter after composition reached the fake provider. The installed
Continue check initially looked for the retired Sessions category. It now
opens Chat in the settings dialog and verifies shortcut focus, conflict
handling, draft retention and cleanup for Codex and OpenCode fixtures.
It uses a private gateway proxy for the simulated Ollama service.

```sh
python3 scripts/smoke-gnome-continuation.py "$BUNDLE/codex-thread-studio-gnome" "$BUNDLE/codex-thread-studio-gateway" --installed
python3 scripts/smoke-gnome-release.py "$BUNDLE" --language --recovery
```

The installed workflow verified live language switching, accessible
instructions, process recovery, document editing and preservation of the
chat draft. The interface, delayed-turn, 32 navigation and eight table
checks passed. The table pager held its position through both directions
and direct page entry. The native library passed 473 standard tests and
four additional tests with the packaged engines and pinned public icon.
Clippy completed with warnings. The release build reported 154 warnings.

The local installer passed fresh installation, reinstall, upgrade and
damaged-package checks. All 1,564 manifest entries and 220 gallery links
verified. At 420 and 1,320 pixels all 191 images loaded without horizontal
page overflow. Twenty images cover this build. Others retain their original
build labels.
The [earlier Web checks](#r43-cross-page-search--2026-12-20) retain their
original scope. Physical hardware, other input engines, real external
accounts, fresh macOS and Windows builds and final user review remain
open. The [MarkNoria GTK SDK review](design/gnome/marknoria-sdk-review.md)
records the outstanding M4 limitations. No experimental SDK patch ships
in this bundle.

## R4.3 Composer feedback — 2026-12-20

The preceding package had GTK SHA-256
`3d9f203d71242fe254c6ed882450a014e9ec864e2b79f3f8aba761a2611c5f8a`.
The gateway and diagram worker are unchanged. The [previous checkpoint](#r43-cross-page-search--2026-12-20)
records Web and large-file results for the preceding version.
See `review/composer-feedback/build.json` for file digests and the identities
of the release and debug executables. The native changes stay on the
independent GNOME branch.

### Reproduced problems

With the reader open, a background OpenCode connection failure placed
Copy error over 31 of Send’s 32 pixels of height across its entire width.
Transient feedback now sits over conversation history. It can temporarily
cover part of the last message. The draft, composer buttons and right pane
remain available. Reader links route copy confirmation to the same area
through a window action. A dialog with its own toast overlay keeps it.

A separate drag failure lost all 70 table rows, leaving only the heading.
Starting the drag just to the left of the first letter reproduced this loss.
The reader required a direct glyph hit while GTK used the nearest insertion
position and started a plain drag of the underlying buffer. The child table
had no text there. Drag and click now use GTK’s nearest position
for the selected range, while keeping embedded controls independent.
Selection export continues to use the bounded worker and table resolver.
This does not establish the cause of the earlier drag timeout. Both the
earlier and updated debug builds completed drops with a simulated HTTP 502.

### Repeatable checks

Run on Ubuntu 26.04 GNOME with the private display dependencies from
`scripts/smoke-gnome-interface.py`, including PipeWire. Use a debug GTK
executable for `scripts/smoke-gnome-flow-input.py` with the matching gateway.
Repeat that check with `--background-error` for the disconnected stream.

```sh
BUNDLE=/media/rui/studio-native-quality-build/r43-workspace
for phase in reader-drag reader-drag-table reader-drag-error reader-drag-error-zh turn-order
do
    python3 scripts/smoke-gnome-interface.py "$BUNDLE" --phase "$phase"
done
```

Four private debug runs alternated healthy and failed streams. Each checked
the first glyph and its leading margin, all 70 exported rows with 50 loaded
in the visible page, click-to-clear, word and line selection, foreign primary
ownership, stale transfer rejection and both selection themes.

The release ran on Ubuntu 26.04.1 under isolated GNOME Wayland with
virtual monitors and private providers. A drag from the title margin to
the real composer preserved the existing draft and all 1,124 bytes of
projected text, including 70 TSV rows. No prompt was sent. The prose,
formula, Unicode and code case transferred 79 bytes. A separate English
run delivered one message to a local fixture after clicking Send during a
simulated 502. A Chinese high-contrast run copied the diagnostic with the
draft intact. The error button moved up 114 and 105 pixels respectively
as the composer grew. Send stayed in place. A full-screen capture replaced
the keyboard screenshot shortcut in these tests after an image viewer
opened over the fixture.

The release also passed the interface sequence including the visible link
copy confirmation, delayed turn events, 32 navigation assertions and
eight chat table checks. All 473 regular and four optional GTK tests passed.
Clippy completed with warnings and the release build reported 154 warnings.
The four repeated table checks used debug GTK. The
earlier private backend recovery and compact window checks in this cycle
preceded the drag fix. The diagnostic compact window is a screenshot check
only. The released compact interface uses the original application window.

Installation, reinstallation, upgrade and damaged-package checks passed.
All 1,532 checksums, 213 local gallery links and 185 images passed
validation. The gallery includes 22 captures of this release. The other
images retain their build labels. Physical device input, real model services
and fresh macOS and Windows builds remain outside this run. See the
[desktop checklist](gnome-native-desktop-check.md#physical-checks) and the
[MarkNoria GTK review](design/gnome/marknoria-sdk-review.md) for outstanding checks.

## R4.3 Cross-page search — 2026-12-20

The previous [Wayland package](gnome-native-desktop-check.md) had GTK SHA-256
`338b28512fe3b17880b07401f3e9dd689e799abab373d135ef8724b6fcc1ea15`.
The gateway and diagram worker remain unchanged. Remote main still pointed
to `015a585` at review time. The [selective port](#main-sync-checkpoint-1--2026-12-18)
covers local main through `7f8241e`. See `review/page-match/build.json`
for the binaries, source hashes and 20 captures. Two narrow chat captures used
debug GTK. The other 18 came from the optimized build. The combined gallery
labels earlier builds separately.

Both plain and formula cells on the preceding package promised a continuation
without selecting the second part of a phrase. GTK now intersects the original
Unicode character range with each page, reveals the selection after layout and
keeps the search entry focused. Going back restores the first piece. Replacing
or clearing the query discards stale selections and continuation hints. A
second regression reproduced the stale hint on a missing query during development.

An additional keyboard check exposed an incorrect full-page selection on
formula pages in intermediate build `55e9d708a8`. Escape returned focus to
the hit and Ctrl+C correctly copied it, but jumping to the last page left
all its text selected and raised a GTK ancestry warning. The page replacement
now releases focus before removing a focused child, focuses the new label
only when the old page held focus and clears GTK's automatic selection
before applying the actual hit. Both the debug and release runs exercised
this sequence. The narrow chat and continuous input debug captures predate
the formula focus change.

```sh
BUNDLE=/media/rui/studio-native-quality-build/r43-workspace
for phase in cell-break cell-break-zh cell-search cell-search-zh long-cell turn-order
do
    python3 scripts/smoke-gnome-interface.py "$BUNDLE" --phase "$phase"
done
```

The two boundary cases ran on isolated Ubuntu 26.04.1 GNOME Wayland displays
with plain text in English UI and formula content in Chinese dark high contrast.
Both checked exact selection on Next and Previous, an unrelated page, a new
query, a miss, clearing the entry, Escape followed by Ctrl+C on the second
page, full cell copy, draft retention and unchanged files. The
long multiline cases copied 231,849 and 203,303 bytes. The shared pager keeps
its four buttons together while its explanation wraps. Debug GTK covered
ordinary and unbroken paragraphs while reducing chat width from 716 to 448
pixels. That fixture selects the diagnostic paged reader explicitly.

Some preliminary GUI checks overlapped on separate displays. The final
installed checks ran sequentially. The long batch received SIGTERM while
testing the large files. That run had no final result. The retained large
file measurements come from the subsequent independent run. The installed
continuous reader used a private copy of a real 15,393,870-byte
report. A hit in the second column of line 1812 was visible and the complete
cell copied 215,284 bytes. Separate 32 MiB LF and CRLF fixtures exercised
paged editing and checked saved bytes. See `large.json` in the same directory.
The test reaches Save through the compact header menu when needed.

| Document | Preview observed | Outline Return to footer |
| --- | ---: | ---: |
| Private report | 2,744 ms | 192 ms |
| Generated LF | 788 ms | 480 ms |
| Generated CRLF | 808 ms | 492 ms |

These single-run observations include AT-SPI. The report opened during
startup and profile selection. The two generated files opened in the same
running instance. The last column measures keyboard activation to the
updated line number and excludes keyboard traversal of the outline. Opening
the full cell to confirming its selected suffix took 991 ms. These are
interaction observations, not frame timings. Peak sampled RSS across this
sequence was 393,160 KiB for GTK and 68,212 KiB for the gateway. No Web
content process appeared in 2,055 samples.

The debug input fixture now checks the table anchor allocated by continuous
preview. One earlier drag timed out. The screen capture shows an OpenCode 502
notice. The cause of the timeout remains unresolved. After
using the shared idle OpenCode fixture with the global event stream, the
pre-focus debug build passed three independent runs including native drop,
clipboard, accessible selection and light/dark table selection colors.
The installed interface, 32 navigation checks, eight chat table checks
and delayed turn events also passed with controlled providers.

GTK passed 473 standard tests. All four optional tests passed separately
with the packaged diagram engines and the pinned public project icon used
below. See `review/page-match/optional-gtk.json`. The unchanged gateway
retains 287 passes and two ignored tests. A separate source copy passed
753 Web tests, type checking, 452 workspace tests with two ignored and the
default Linux Tauri check. Native Clippy completed with warnings. The GTK
and Tauri builds reported 154 and two warnings respectively. Physical desktop
checks, live external models and fresh macOS and Windows builds remain
outside this run. The current reader continues to reuse the Rust engine.
The [M4 GTK binding and long-row issues](design/gnome/marknoria-sdk-review.md)
remain open.

Installation, reinstallation, upgrade, desktop entry and damaged-package
rejection checks passed. All 1,495 checksums and 204 local gallery links
verified. All 177 images loaded at widths of 420 and 1,320 pixels without
horizontal overflow. The combined gallery includes historical images.
The [physical desktop checklist](gnome-native-desktop-check.md#physical-checks)
remains separate.

## R4.3 Turn ordering — 2026-12-20

The preceding GTK build had SHA-256
`003ea70a4a5069815f14ef04a1624c2eb86f1cb6d1c91a428303a2d86861921e`.
Its 14 captures and provider reports remain in `review/turn-order/`.

The previous release changed the Active count to zero and restored Send
when a private provider replayed a completed turn during the next request.
GTK now checks the backend, session and turn before distributing lifecycle
events to the sidebar, transcript cache, queue and composer. Each activity
retains up to 64 completed IDs of at most 256 bytes each. ID-less OpenCode
completions keep their existing path. A late Stop acknowledgement for an
already finished turn preserves the terminal status.

```sh
python3 scripts/smoke-gnome-interface.py "$BUNDLE" --phase turn-order
```

The installed test injects both a duplicate completion and a mismatched
completion, then a replayed start and a late interrupt acknowledgement.
It checks the actual Steer and Stop request IDs, the 1 → 0 count transition,
Send, the final status and the exact draft including trailing whitespace.
The test uses a synthetic provider to force this ordering.

Separate installed checks used Codex CLI 0.174.0 and OpenCode 1.18.31
in private networks with controlled loopback model streams on Ubuntu
26.04.1 GNOME Wayland. Each recorded six expected requests. Both passed
consecutive turns, draft retention on refresh, Stop during a streamed reply,
queue pause, exactly one dispatch on resume, another manual send, restart
without replay and process cleanup. These runs do not establish that either
CLI produces the synthetic event sequence. See `real-codex.json` and
`real-opencode.json` in the same evidence directory.

Desktop, navigation and chat table checks passed. The broader generated
workflow used the debug GTK build recorded in `fullSmoke.json`. GTK passed
471 tests with four ignored. The unchanged gateway retains 287 passes with
two ignored. The separate source copy passed 753 Web tests, type checking,
452 workspace tests with two ignored and the default Linux Tauri check.
The release and Tauri checks still reported 154 and two warnings respectively.

All four opt-in GTK tests subsequently passed on the same library test
executable. The two diagram tests used the packaged PlantUML JAR and D2
binary, including a private-file import denial and the D2 stage benchmark.
`scripts/test-gnome-mermaid-queue.py` verified copied font and worker changes,
cache reuse and vector zoom without changing installed resources. The public
HTTPS test fetched the project icon `src-tauri/icons/128x128.png` from
`015a585e9a24c28e2b2024a2bea5bae978d86672` on raw.githubusercontent.com,
checked the Git blob's SHA-256 digest and verified in-memory reuse.

The additional `scripts/smoke-codex-shared.py` test passed with a private
daemon and loopback model. Two Studio connections shared a thread. Studio
and the actual CLI received completions, and Studio reconnected after
daemon restart. Codex warned that it skipped PATH aliases under the temporary
home. The other ignored gateway entry is a process helper exercised by its
passing parent-death test. Local supplemental logs are under
`/media/rui/studio-native-quality-build/tmp/r43-provider-check-dec20/`
in `diagrams.log`, `mermaid-extra/VALIDATED.json`, `https.log` and
`shared-cli.log`. These checks are separate from the default suite counts.

Install, reinstall, upgrade, corruption rejection and desktop entry checks
passed. The 1,455 checksums passed. At 420 and 1320 px all 171 current and
historical gallery images loaded without horizontal overflow. Physical
input and display checks, external models, new macOS and Windows CI and
the [MarkNoria M4 GTK limitations](design/gnome/marknoria-sdk-review.md)
remain outside these results.

## R4.3 Compact reading modes — 2026-12-20

The earlier [Wayland package](gnome-native-desktop-check.md) had GTK SHA-256
`3b4b0361ae1835717b1f170f067ea6c8c52b30ebe58dc03f14b5dec669c0bed9`.
The gateway and diagram worker are unchanged. See `review/reading-modes/build.json`
for the original 24 captures. The compact menu and column selection groups
remain in the gallery. The current desktop captures have separate evidence.

In an 820 × 780 window, the previous compact menu moved the selected
label by one icon and a gap. AT-SPI reported three plain buttons.
The shared header now keeps the check column allocated and mirrors the
viewer toggle state in a native toggle button. Only the viewer handles the
command. Selecting an active mode again preserves its check. In wide
headers, horizontal padding scales with the interface font.

```sh
python3 scripts/smoke-gnome-interface.py "$BUNDLE" --phase mode-menu
python3 scripts/smoke-gnome-interface.py "$BUNDLE" --phase mode-menu-zh
```

The two phases use private GNOME Shell, PipeWire and Wayland sessions
on Ubuntu 26.04.1 with simulated providers. They cover English light and
Chinese dark high contrast with enlarged fonts. They check toolbar order,
equal top edges and heights, equal menu row sizes, label origins within
one pixel, exactly one selected mode, Escape, reselection, Tab and Space.
The test edits a heading, returns to the saved Preview and checks the
notice, restores the complete edit buffer and verifies the unchanged
file and chat draft. No model turns are sent.

The desktop, navigation, chat tables, Markdown and CSV charts, column
selection and SQL checks also passed. One Chinese chart run reported
success before its shell exited with status 143. A fresh isolated rerun
completed normally. The GTK library passed 469 tests with four ignored.
The separate source copy passed type checking, 753 Web tests, 452 Rust
workspace tests with two ignored and the Linux default Tauri check.
The unchanged gateway retains its earlier 287 passes and two ignored.
The GTK release still emitted 154 warnings and Tauri emitted two.

The installed bundle passed the standalone install, reinstall, upgrade,
corruption rejection and desktop entry checks. All 1,433 checksums passed.
The review gallery loaded all 169 current and historical screenshots at
420 and 1320 px without horizontal overflow.

The [MarkNoria GTK review](design/gnome/marknoria-sdk-review.md) documents
the remaining binding and long-row issues. Physical GNOME input and display
checks, live providers, fresh macOS and Windows CI and consolidated user
acceptance are still open.

## R4.3 Reader column selection — 2026-12-20

The earlier column selection build used GTK SHA-256
`fef964534ba87233eda4b31148ceb919ac4d2ae2dd5c9f2eb201ca6505461a30`.
Its original evidence remains in `review/column-picker/build.json`.

Markdown tables and their SQL output share the existing virtual GTK picker.
The interaction follows [R4.3](design/gnome/2026-11-09-r4/visual-rules.md)
and the bundled MarkNoria table controls. The GTK host still uses the
shared toolkit-independent reader. The external [M4 GTK widget](design/gnome/marknoria-sdk-review.md)
still needs compatible bindings and support for long rows.

- Find column matches a literal case-insensitive substring, including
  trailing spaces. Numbers always refer to source positions. Select all
  and Clear include columns hidden by search. A draft can hold zero or
  more than 512 choices, but Apply requires 1–512. Escape closes the
  menu and returns focus. Reopening the same menu retains the draft.
  Only Apply changes the visible columns. Width reset is independent.
  Chat tables keep their lightweight interaction. CSV and workbook
  imports retain their separate controls.
- The previous page could reuse column widgets when the first header and
  count matched even though a later column changed. We now compare
  the source indices actually rendered against those of the incoming page.
  Markdown width reset clears saved widths and schedules automatic layout.
  SQL restores its default 220 px. A failed request submission leaves the
  previous selection intact.
- The Chinese toolbar range was clipped at the larger text scale. The
  shorter range keeps the row count and units together. The English
  and Chinese installed runs replaced Group/Passed with Group/Failed,
  checked the header and values, restored all columns from a filtered
  subset and checked the chart and clipboard. Markdown SQL runs checked
  aliases, paging, hiding numeric columns and preserving results on errors.
- Installed tests on Ubuntu 26.04.1 in private Wayland sessions used
  simulated providers. Escape followed by Space reopened the menu.
  Earlier, typed and final pages kept the 34 × 34 pager at (1247, 429).
  Eight chat-table and 32 navigation checks passed. The 15,393,870-byte
  report was opened on a private copy. Line 1812, column 2 copied all
  215,284 bytes. The observed initial wait was 6,410 ms including startup
  and accessibility queries under concurrent load. Return in the outline
  to the updated footer took 199 ms. These timings describe that run only.
  Two 32 MiB generated files covered LF and CRLF, explicit paged saves,
  filtering while on a later page, hidden-column search and Source mapping.
- The debug preview checked a 256-column table. A separate table test
  assumes the first table spans two index pages. The real file did not
  meet that precondition. The standard 768-row fixture covered the width
  reset and paging. The chat inspector check now matches localized diagram
  names. It exercised Mermaid, PlantUML, D2 and math. A blank capture of
  a newly opened favorite exposed a timing issue. The debug checks for
  history, favorites and inputs now share a bounded wait for GTK painting
  and still reject blank images.
- The previous OpenCode test counted only Codex rows in Attention.
  It now compares visible backend and thread identities against the mixed
  loaded workset. On OpenCode restore, only initialization and active
  catalog listing are permitted for Codex. No session resume, history
  fetch or turn start is allowed. The input suites also verified 29
  Codex replies and nine OpenCode posts against test services.
  The debug workflow now waits for a specific offscreen send to settle
  before inspecting its draft. It also waits for the queued message
  write and dispatch before restoring inherited permissions. An earlier
  run raced that write and sent the test prompt without its expected
  read-only policy. These changes affect the test sequence only.
  Restoring a Codex child in turn allows the OpenCode health, event and
  session list GETs. The debug run checks the selected child, its parent
  and that the other provider's history stays unloaded. Earlier runs
  exposed stale checks and the timing issues above. One failed debug run
  logged a GtkGizmo allocation warning during a reader snapshot. The
  final run passed on a fresh private profile with no GTK warnings.
  The simulated OpenCode HTTP service logged a disconnected client
  (BrokenPipeError). This did not fail the recovery or queue checks.
- The updated package passed installation, reinstallation, upgrade,
  corruption rejection and all 1,399 checksums. The gallery loaded
  all 161 images without horizontal overflow at 420 and 1320 px.
  Sixteen screenshots show this release. The debug flow, input tests
  and full debug run used separate builds. See `debugGtkHash` in
  `build.json` for the flow run and the hashes in `fullSmoke.json`
  for the others.
- GTK passed 469 tests with four ignored. The unchanged gateway retains
  287 passes and two ignored. The separate source copy passed typecheck,
  753 Web tests, the Linux default Tauri build check and 452 Rust workspace
  tests with two ignored. The GTK release still emits 154 warnings, including
  deprecated APIs and unused code. Physical GNOME input, mixed-scale
  hardware, external providers, new macOS and Windows CI and consolidated
  user review remain open.

## R4.3 Chat and Router labels — 2026-12-20

The earlier [GNOME Wayland review build](gnome-native-desktop-check.md)
uses GTK SHA-256
`d719545e0c29d138bd8cf101c2542ecf8d6b2dd39767b629870e66de4cbb377e`.
The paired gateway and diagram worker are unchanged. See
`review/pager/build.json` and `review/index.html#desktop`.
The other gallery groups retain their original build identities.

A 51-row Markdown table exposed a layout shift. Changing from 1–50 to
the last row moved Next from x=1247 to x=1401 while the y coordinate
stayed at 429. SQL and Chart wrapped onto another line. The shared GTK
table toolbar now reserves a minimum for the row range and uses that
minimum for wrapping. The label expands into free space and has a full
tooltip. A single row on the final page reads “51 of 51 rows”. SQL
query progress clears the previous range tooltip and errors replace it.

The default model and effort entries now translate in both the composer
and the drop-down list. The provider's identifiers stay literal even when
they match a translation key. Only the labels change. The selection indexes,
saved options and wire values are unchanged. Known Router phases use the
existing translated message status line. A browser history preview error
retains its saved delivery phase and the retry button. A normal status
never offers a preview retry. Unknown phases retain their literal values.

- The [Router navigation checks](#r43-router-reply-navigation--2026-12-20)
  ran again on the installed pair in isolated Ubuntu 26.04.1 GNOME Wayland
  sessions. These used simulated providers. English and Chinese checks
  covered both composer defaults, the clarification and success captions,
  reading position, drafts, unread long replies and failed deliveries.
  The archive check also switched interface language while filtering.
  Earlier checks incorrectly assumed concatenated sidebar text and an
  always-mounted header. The final run checked two accessible icons on
  the same row as the literal title and positioned a question on screen
  before toggling languages.
- The chat, document, 32 navigation and eight table checks used
  generated projects and private profiles. The document pager kept the same
  34 × 34 allocation at (1247, 429) for first, last, previous and typed
  pages. Chat paging checks both axes and the following paragraph. The
  English and Chinese Markdown SQL checks covered paging, charting and
  preserving results after an error. Inspect the captured views
  in `review/index.html#desktop` and `review/index.html#router-labels`.
- GTK passed 467 tests with four ignored. The unchanged gateway retained
  its 287 passes with two ignored. The separate source copy passed
  typecheck, 753 Web tests, a Linux build check for the default Tauri
  application and 452 workspace tests with two ignored. GTK deprecation
  and unused code warnings remain.
- The package passed installation, upgrade, corruption rejection and
  1,368 checksums. The gallery loaded 157 images without horizontal
  overflow at 420 and 1320 px. Physical desktop, external provider,
  [M4 GTK integration](design/gnome/marknoria-sdk-review.md), new macOS
  and Windows CI and consolidated user acceptance remain open.

Repeat the Router commands below and add `--language` to the archive command.
To exercise ordinary conversations, set QA to a private artifact directory.

```sh
python3 scripts/smoke-gnome-interface.py "$BUNDLE" --phase review --output "$QA"
python3 scripts/smoke-gnome-chat-tables.py "$BUNDLE" --output "$QA"
python3 scripts/smoke-gnome-navigation.py "$BUNDLE" --output "$QA"
python3 scripts/smoke-gnome-reader-query-ui.py "$BUNDLE" --sql
python3 scripts/smoke-gnome-reader-query-ui.py "$BUNDLE" --sql --language zh-CN
```

## R4.3 Router reply navigation — 2026-12-20

The [review build](gnome-native-desktop-check.md) is on the independent
GNOME branch. Local main at `7f8241e` includes remote main at `015a585`.
The [selective port](#main-sync-checkpoint-1--2026-12-18) preserves the
Web Desktop build. The optimized native executable SHA-256 is
`2a5ccfafaa5b5f8de91014acc22d143e253da2b97b5a4f9a139763cd3b0bbec4`.
The gateway and Mermaid worker are unchanged from the chart build.
See `review/router-attention/build.json` and `review/index.html#router-attention`.

In Current requests the latest routed reply or failure can appear above
the composer while the reader is elsewhere. Earlier prompts, clarification,
filtered views and saved browser history do not generate this button.
The button reuses the transcript width and accessible translated labels.
It keeps the target name and question as literal text. The transcript
keeps its previous per-turn unread indicators.

View response saves a message, part and viewport offset before jumping.
Return to reading position restores that location even after the read
receipt arrives. Changing page or conversation clears the return action.
The existing automatic receipt requires the end of the response to remain
visible in the active conversation for at least 500 ms. Jumping to the
beginning of a long reply leaves it unread.

- Ubuntu 26.04.1, isolated GNOME Shell Wayland displays, installed GTK
  and gateway, private SQLite records and simulated providers. There
  were no inference calls. After visiting request 25, prompt 7 returned
  to y=132 in English light and y=148 in Chinese dark with large text.
  Drafts survived. A 90-paragraph response stayed unread after a second
  at the start and after returning. Failure navigation and page changes
  passed. Separate receipt and archive runs covered live translation,
  older records, source switching, manual retry and foreign controllers.
- GTK passed 465 tests with four ignored. The unchanged gateway retains
  its previous 287 passes with two ignored. A separate source copy passed
  TypeScript, 753 Web tests, the Linux default Tauri build check and
  452 Rust workspace tests with two ignored. Warnings remain.
- Installation, reinstall, upgrade, corruption rejection and 1,336
  checksums passed. The local gallery loaded 135 images at both 420
  and 1320 px without horizontal overflow. Ten show this build.
- Physical desktop and provider checks, new macOS and Windows CI,
  [M4 GTK compatibility](design/gnome/marknoria-sdk-review.md) and
  consolidated user review are still open.

To reproduce on an Ubuntu GNOME host with the desktop test dependencies,
set BUNDLE to the review package directory and run

```sh
app="$BUNDLE/codex-thread-studio-gnome"
gateway="$BUNDLE/codex-thread-studio-gateway"
for lang in en zh
do
  python3 scripts/smoke-gnome-router-unread.py "$app" "$gateway" --installed --attention "$lang"
done
python3 scripts/smoke-gnome-router-unread.py "$app" "$gateway" --installed
python3 scripts/smoke-gnome-router-archive.py "$app" "$gateway" --installed
```

## R4.3 Chart controls and export — 2026-12-20

The [independent native build](gnome-native-desktop-check.md) follows the
[selective main port through 7f8241e](#main-sync-checkpoint-1--2026-12-18).
The local GTK release SHA-256 is
`fbdca28cae7e17333d49702b54fcecfd725aa55ea057d1497e0aea1975ba2958`.
Its paired gateway SHA-256 is
`bf9e76044daad98ad13f221bb260f17db6f126307c69fb0700fe87f04839bedb`.
Use both files from the same bundle. The native chart reply now includes
field names and the selected field indexes. See `review/plot/build.json`
for source digests and `review/index.html#plot` for the current captures.

- In the right workspace choose Chart, then Chart settings. The same
  controls work for Markdown tables, Markdown SQL, spreadsheets and their
  query results. A horizontal bar chart opens automatically when a numeric
  series is detected. Choose vertical columns, a label field or row numbers
  and one numeric field. Indexes disambiguate repeated column names.
  Selecting a text field leaves the settings available to choose another.
- The projection uses the current visible Markdown page or up to the first
  100 finite points from a sheet or query. Field names and labels are
  limited to 160 characters. Copy chart data copies this two-column series
  as tab-separated text. Export writes a static SVG to a new local path.
  The image abbreviates long labels and includes per-point titles.
  Both operations use the rendered data snapshot. Grid returns to the
  original table. Changing page or query discards the chart.
- Wayland captures caught vertical progress bars clipping category labels
  and scrolling controls off screen. The columns now adapt to the available
  height and the controls remain above the scrolling plot. The private
  GNOME Shell fixture exercises dropdowns via keyboard focus and checks
  exact clipboard contents, draft retention and unchanged sources.
- On Ubuntu 26.04.1, GTK passed 464 tests with 4 ignored and the gateway
  passed 287 with 2 ignored. Existing deprecation and unused code warnings
  remain. Debug checks covered stale query IDs, field bounds, worksheet
  changes, SQL and wide tables. The optimized pair passed English light
  and Chinese dark high-contrast large-text chart and SQL runs. The actual
  GNOME chooser test exercised nine dialogs including SVG cancel and save.
  The exported file was parsed to check the title and signed values.
- The installed pair opened a private 15,393,870-byte report copy and
  two generated 32 MiB files. The first report took 7,042 ms from the
  initial conversation check through the automation's ready check.
  Other fixtures were running concurrently. This includes conversation
  startup and automation overhead. Opening the outline, traversing it by
  keyboard and jumping took 6,799 ms. Return to the matching visible
  footer took 61 ms. The two generated files took 566 and 474 ms for
  that last step. These measurements do not time final paint.
  Line 1812, column 2 copied all 215,284 bytes. Checks covered search,
  numbered pages, column filtering, explicit paged saves on copies,
  draft retention and the original report digest. No model turns or
  Web content workers were observed.
- Installation, reinstall, upgrade, corruption rejection and 1,321
  checksums passed. The gallery loaded all 125 images at 1320 and 420 px
  without horizontal overflow. It includes ten new captures. At large
  text sizes narrow columns abbreviate category labels. Hover for the
  chart label or copy the series.
- Physical keyboard, screen reader, pointer and multi-monitor testing,
  live provider accounts, the [M4 GTK integration limits](design/gnome/marknoria-sdk-review.md),
  fresh cross-platform CI and consolidated user review remain open.

Repeat the chart and SQL commands in the next section with the current
bundle. Popup capture uses a private PipeWire instance and WirePlumber.
To repeat the file chooser check on Ubuntu GNOME, run

```sh
python3 scripts/smoke-gnome-desktop-portal.py "$BUNDLE/codex-thread-studio-gnome" "$BUNDLE/codex-thread-studio-gateway"
```

## R4.3 Inline table charts — 2026-12-20

The [local review bundle](gnome-native-desktop-check.md) on the independent
native branch at `9b8a1ba` with local changes uses GTK SHA-256
`65ab59e59894c27a103968dbb0c678514c2811531ce552230f333ef489e9d372`
and gateway SHA-256
`9e4179648c7d0a1256656fd5a865778392ea8914b356049505522836940d1e0c`.
See `review/charts/build.json` for source hashes and the unchanged Mermaid
worker. Main retains Web Desktop.

- Chart replaces the grid in its existing pane. Grid returns to the same
  data. The reader toolbar keeps SQL next to Chart when it wraps. The
  spreadsheet header still groups Chart, Copy and Wrap under More actions
  when space runs out. Signed bars share a zero baseline.
- The GTK frontend and gateway reuse the same Rust projection. The reader
  and its SQL results use visible columns on the current page. The default
  Markdown SQL projection skips the SDK's leading `_row` and `_line` fields.
  Result row ranges now start at 1. Paging, changing columns and replacing
  the query discard the chart. CSV, TSV and XLSX use the gateway's existing
  limit of 100 numeric points across the sheet or result. The first column
  with two finite numbers qualifies, or one number on a single-row result.
  This initial build provided horizontal bars. The following build added
  [field selection, chart types and export](#r43-chart-controls-and-export--2026-12-20).
- In Ubuntu 26.04.1 private Wayland sessions the optimized build passed
  English light and Chinese large-text dark high contrast table and chart
  checks. The Chart and Grid button bounds differed by at most one pixel.
  The six new screenshots use synthetic data. The earlier debug spreadsheet
  fixture also checked a signed SQL result, paging, Compact, read-only SQL,
  clipboard, wide files and worksheet changes before the button width fix.
- Installed SQL tests covered the default projection, sorting, charting
  two different pages, hiding the only numeric field, restoring the grid,
  clipboard, wrapping, rejected writes and source replacement in English
  and Chinese. The first release probe looked for the old icon tooltip.
  The accessibility tree exposed the new button as `SQL`. The updated
  test activates that button and separately verifies the translated window.
- The installed large-document check repeated the real-file search and
  both generated 32 MiB checks from the [previous build](#r43-long-cell-search--2026-12-20).
  Source line 1812, column 2 opened on the visible suffix in 1,089 ms,
  including automation. Full copy returned 215,284 bytes. The long-cell
  fixtures retained the draft and source in both languages. One batch
  ended with SIGTERM before reporting the Chinese result. Both remaining
  phases passed on a separate run against the same binaries.
- GTK passed 462 tests with four ignored. The gateway passed 286 with two
  ignored. Existing build warnings remain. Installation, reinstall, upgrade,
  corruption rejection and all 1,301 checksums passed. The gallery loaded
  115 images at both 1320 and 420 px without horizontal overflow. Earlier
  images retain their own build labels. Physical desktop input, independent
  screen reader use, live providers, the [fixed MarkNoria GTK SDK](design/gnome/marknoria-sdk-review.md),
  fresh cross-platform CI and consolidated user acceptance remain open.

```sh
python3 scripts/smoke-gnome-interface.py "$BUNDLE" --phase charts
python3 scripts/smoke-gnome-interface.py "$BUNDLE" --phase charts-zh
python3 scripts/smoke-gnome-reader-query-ui.py "$BUNDLE" --sql
python3 scripts/smoke-gnome-reader-query-ui.py "$BUNDLE" --sql --language zh-CN
```

## R4.3 Long cell search — 2026-12-20

The [local Wayland package](gnome-native-desktop-check.md) uses GTK SHA-256
`5970518357860dd0fde444c5914a5d04de1f8b33cf4a4e5e1800fc0fffcbb93b`
on the independent native worktree at `9b8a1ba` with local changes.
The gateway remains
`637836b13b96157c0c1e584868dcf1734a20954cb13f774eace9f501c0910e1c`.
The Mermaid worker also remains unchanged. See `review/cell-search/build.json`
for the changed source hashes and the previous build identity.

A search near the end of a large table cell found the correct row, but
Read full cell opened page 1 of 27. The reader now uses the worker's inline
source map to carry the exact match from the original column to its rendered
text. Opening the cell selects the corresponding page. Hidden Markdown
syntax and matches without a valid rendered range retain cell navigation
without selecting a different occurrence. Ordinary opens still start at
the beginning.

The first fix selected text below the viewport while GTK measured wrapped
paragraphs. The reader now checks the text position after allocation for
up to eight frames and stops early on stable placement or a changed selection.
The full-cell pager uses the UI language. The multiline table excerpt keeps
separate paragraphs without wrapping each single-line excerpt again.

- On Ubuntu 26.04.1 in private GNOME Wayland sessions the installed release
  opened a copy of the 15,393,870-byte review document. The search on
  source line 1812, column 2 selected the last 78 bytes on the final page.
  Both ends were visible after 1,078 ms from activating Read full cell,
  including automation overhead. Copy complete cell text returned all
  215,284 rendered bytes. Closing the dialog preserved the source line.
- The same run checked two generated 32 MiB Markdown files with LF and CRLF,
  outline navigation, Source, explicit paged saving, table pagination and
  restoring filtered columns. No model turns or WebContent processes were
  observed in the document run. `review/cell-search/large.json` contains
  measurements without report text.
- English light and Chinese large-text dark high contrast tests used a
  1,900-line cell with mixed scripts and emoji. Each opened page 29 of 29,
  preserved the draft and file and copied all 231,849 bytes. A second
  wrapping test copied 203,303 bytes and revealed the suffix on page 25.
  The four new gallery images use generated text. Earlier groups retain
  their original build identities.
- GTK library tests passed 461 with four ignored. Deprecation and dead-code
  warnings remain. All eight release chat table checks passed, including resizing
  and preserving the toolbar position during pagination. The debug checks exercised chat and document
  comments, Find, source reopening and stale selections. The isolated code
  revision probe uses the retained block adapter. The checks now wait for
  the original row to reappear after the comments panel closes.
- Installation, upgrade, corrupt-package rejection and all 1,286 package
  checksums passed. All 109 gallery images loaded at 1320 and 420 px
  without horizontal page overflow.
  Physical input, independent screen reader testing, live providers, fresh
  cross-platform CI and consolidated user review remain open. This uses
  Studio's existing native reader. The [MarkNoria GTK SDK review](design/gnome/marknoria-sdk-review.md)
  records the binding and large-row limits of the fixed M4 delivery.

Use a reference document with the same row, column and unique suffix for
the optional real-file check. Omit both reference arguments for generated
documents only.

```sh
for phase in cell-search cell-search-zh long-cell
do
    python3 scripts/smoke-gnome-interface.py "$BUNDLE" --phase "$phase" || exit 1
done
python3 scripts/smoke-gnome-chat-tables.py "$BUNDLE" --output "$QA_DIR"
python3 scripts/smoke-gnome-release-large.py "$BUNDLE" --reference "$REVIEW_MD" --reference-cell 1812 2
```

## R4.3 Settings and comment templates — 2026-12-20

The independent native worktree at `9b8a1ba` with local changes follows
the [selective port through local main `7f8241e`](#main-sync-checkpoint-1--2026-12-18).
GitHub main was `015a585` at the time of this check, six commits behind local
main. The [desktop guide](gnome-native-desktop-check.md) describes the local
review bundle. The optimized GTK SHA-256 is
`bbbc8b24d6413c0ed8a6af0760d3dc20fe09480f0ce1e762ff9504dc4efa8554`
and the gateway is
`637836b13b96157c0c1e584868dcf1734a20954cb13f774eace9f501c0910e1c`.
The gateway build predates rustfmt sorting one module declaration.
`review/templates/build.json` records both source hashes and the unchanged
Mermaid worker identity.

- The settings sidebar follows the six R4.3 categories. A narrow dialog
  offers the same selection in a dropdown. Typography and Translation
  load their existing GTK controls on first use. Changes stay in the
  editor while switching categories. Project environment and browser
  navigation open from their respective menus.
- Comments uses the Web Desktop defaults from `ui/i18n.mjs`. The native
  gateway reads and updates `annotationPromptTemplates` under the preferences
  lock. Each language has a separate revision. The gateway checks the
  32 KiB limit and the required `{{annotations}}` token. Include
  `{{additional}}` to place the overall note. Insert and Send resolve the
  current interface language and saved template when building the prompt.
  A substitution never interprets quoted placeholders. Expansion stops at
  4 MiB. Generated prompts keep the PDF and EPUB read-only instructions and
  include SQL context for table results.
- Installed checks used Ubuntu 26.04.1 and private GNOME Shell/Mutter
  Wayland sessions with disposable providers and profiles. They covered
  English light at 1600×1000 and Chinese dark high contrast at 1280×850.
  The release tests exercised category changes, invalid input, cancelling
  a close, preserving the draft, a stale write, reload, explicit restore,
  opening the project and browser settings and inserting custom prompts
  in both languages. The comments check requested no model turns.
  Recovery, backend configuration, Git and live language checks passed.
- Early automation used a page-switch shortcut that did not select tabs,
  then raced button animation and matched partial status text. It now
  clicks the category in the owned display and checks exact saved feedback
  within the dialog. An initial inline template check expected a trailing
  newline after trimmed note text. It now tests the actual trimmed value
  and checks the stored note independently. The first debug appearance
  run lacked its required sibling Mermaid worker. The fixture now checks
  for the worker before opening the application. With the packaged worker,
  the debug run passed the chart styles, font changes and restart checks.
  The debug appearance and translation runs predate the final narrow
  layout change. The diagram test uses the retained block adapter.
- On the private compositor, tiling did not narrow the large-text window.
  The test now restores a window with 640 px requested width. GTK may
  allocate a wider window. An initial allocation warned about measuring
  the sidebar before collapse. Startup now applies the compact split first.
  The settings breakpoint is 740sp. AT-SPI reports the dropdown by its
  selected value on this build. The test checks the visible combo box
  inside the dialog and navigates using Tab, Space, End and Enter.
- The review package passed fresh installation, upgrade, corruption
  rejection and SHA-256 verification of 1,275 files. All 21 new settings
  captures and 84 earlier screenshots loaded without horizontal overflow
  at 1320 and 420 px. The narrow run selected Comments using the keyboard.
  The two settings runs logged no GTK or Adwaita warnings.
- The packaged app opened seven genuine Nautilus dialogs using the GNOME
  portal on isolated Mutter. Cancelling, opening Markdown, explicitly
  saving a shared folder and exporting an original image with Unicode
  filenames preserved the draft and source bytes. No model turns ran.
  The old test looked for an always-visible Open document button. It now
  uses Ctrl+O and Ctrl+comma, then Chat and Shared folders. Direct AT-SPI
  activation of the folder button logged one GtkText focus-out warning.
  Traversing the path entry with Tab and activating the button with Enter
  passed without that warning. Physical pointer and screen reader behavior
  still need verification.
- Native tests passed 460 with 4 ignored. Gateway tests passed 285 with
  2 ignored. Existing deprecation and dead-code warnings remain.
  All 12 Web test files for comments, settings and language passed.
  The translation fixture exercised local and provider paths with private
  test services. Physical input, independent screen reader use, live
  providers and other platforms still need their own checks.

```sh
for phase in templates templates-zh
do
    python3 scripts/smoke-gnome-interface.py "$BUNDLE" --phase "$phase" || exit 1
done
python3 scripts/smoke-gnome-release-comments.py "$BUNDLE"
python3 scripts/smoke-gnome-desktop-portal.py "$BUNDLE/codex-thread-studio-gnome" "$BUNDLE/codex-thread-studio-gateway"
python3 scripts/smoke-gnome-release.py "$BUNDLE" --backends --git --recovery --event-gap
python3 scripts/smoke-gnome-control-language.py "$BUNDLE"
# The debug executable needs the packaged Mermaid worker in its directory.
python3 scripts/smoke-gnome-appearance.py "$DEBUG_GTK" "$GATEWAY" --headless
python3 scripts/smoke-gnome-translation.py "$DEBUG_GTK" "$GATEWAY"
```

## R4.3 Files and Terminal — 2026-12-20

The independent GNOME worktree at `9b8a1ba` with local changes includes
[selective ports through main `7f8241e`](#main-sync-checkpoint-1--2026-12-18).
The optimized GTK SHA-256 is
`7fc7610965bb857efef0882a9885e9ea5af885fc1d167c086c5ec6999a3cc4f1`.
The gateway and Mermaid worker are unchanged. Use the
[desktop guide](gnome-native-desktop-check.md) and `review/files/` in the
local test package. Its build report lists the exact source hashes.

- Files uses the shared header, a literal project path, lazy folder expansion
  and a filter on expanded paths. The name, type, size and read-only state
  share the tree row. The same file classification drives opening from Files
  and Git. File visibility includes the project file-manager action, which
  was previously unreachable after the header moved into a window handle.
- Terminal shows the starting directory and keeps a single gateway PTY.
  × hides the pane. Returning focuses the same VTE. The menu provides
  Clear scrollback, Restart and Stop. Restart, Stop and application quit
  ask before ending a live shell, including a hidden one. Cancel is the
  default. The prompt protects the shell even at an idle command line.
  A rejected resize can leave the shell alive and is handled as a warning.
- The release checks used Ubuntu 26.04.1 and private GNOME Shell Wayland
  sessions at 1600×1000 in English light and 1280×850 in Chinese dark high
  contrast with larger text. They used disposable projects, a real
  `/bin/sh` process and fixture providers. No model turns were requested
  by the Files checks. The gallery includes seven captures in each mode.
  The folder, filter and draft survived the tested viewer transitions.
  A command entered after switching panes wrote a marker in the same
  project. Cancel, Escape, restart, stop and shutdown were checked by PID.
- The first tree automation attempt could only scroll an AT-SPI list item.
  The release check now uses a pointer on the filename in the owned virtual
  display. Early attempts to select a confirmation by name could race a
  menu with the same label. The check scopes actions by menu or alert.
  This does not establish screen-reader activation of every tree row.

```sh
for phase in files files-zh
do
    python3 scripts/smoke-gnome-interface.py "$BUNDLE" --phase "$phase" || exit 1
done
python3 scripts/smoke-gnome-release.py "$BUNDLE" --backends --git --recovery --event-gap
```

GTK library tests passed 459 cases with 4 ignored. The release workflow
covered Git, backend settings, reconnect and an event gap. The installed
language test passed with a running shell, SQL buffer, delimiter selector,
conversation search, EPUB position and drafts. It now opens Table settings
and checks the live accessibility tree after dismissing the popup.
A debug run of `scripts/smoke-gnome-files.py` with `--headless --shared`
verified pagination during refresh, literal whitespace, filesystem changes,
symlink confinement, keyboard and pointer copy, and read-only shared
documents. It did not invoke Nautilus. The bundle passed installation,
upgrade and integrity checks on 1,246 files. All 84 images in the combined
review page loaded at 1320 and 420 pixels without horizontal overflow.

Physical input, real Nautilus handoff, fresh cross-platform CI, complete
MarkNoria GTK integration and consolidated user review remain open.

## R4.3 Git Review — 2026-12-20

The independent GNOME worktree at `9b8a1ba` with local changes includes
[selective ports](#main-sync-checkpoint-1--2026-12-18) through local main
`7f8241e`. The optimized GTK executable has SHA-256
`01b782b2af8d4420c0bdaf909d8df3c725d7b0889408b4c1a2b820a47e3d9889`.
The gateway and Mermaid worker are unchanged. The
[desktop guide](gnome-native-desktop-check.md) covers launching the package.
The gallery and reports for this build are in `review/git-review/`.

The previous scope selector omitted All, clipped the branch name and
left little space for the diff at large text sizes. Changes and History
now share a right pane with a read-only branch subtitle. File and commit
lists sit above the shared source viewer. Drag the horizontal dividers to
adjust their heights. The file title groups its actions and search.
Choose All, Unstaged or Staged in Changes. A mixed file appears once in
All and opens its working diff. Select Staged to inspect its index version.
The button and operation both follow the loaded diff. History is read-only.

### Wayland verification

The checks below use owned GNOME Wayland sessions and disposable
repositories with Git hooks disabled. Set `BUNDLE` to the release directory
and `STUDIO_NATIVE_QA_DIR` to a private artifact directory.

```sh
export STUDIO_NATIVE_QA_DIR
for phase in git git-zh
do
    python3 scripts/smoke-gnome-interface.py "$BUNDLE" --phase "$phase" || exit 1
done
python3 scripts/smoke-gnome-release.py "$BUNDLE" --backends --git --recovery --event-gap
```

- Ubuntu 26.04.1, English light at 1600×1000 and Chinese dark high contrast
  with larger fonts at 1280×850. Both runs showed five files in All, four
  unstaged and two staged. They checked mixed file content, counts, history
  without mutation actions, return to the working scope and draft retention.
  Loading the remaining three of 103 commits preserved the diff. The
  oldest commit was searchable, and a filter hiding the selected commit
  cleared its diff. Unstaging one mixed file kept both edits on disk and
  the other file staged.
- The installed release exercised keyboard file selection, filtering,
  Markdown handoff and return, staging and opening the staged diff in All.
  Backend settings, recovery and event-gap checks also passed.
  The same GTK and gateway binaries passed the installed Session Map
  workflow and all 32 pointer and keyboard navigation checks.
- The GTK library passed 458 tests with four ignored. The release build
  still emits warnings, including deprecated libadwaita API use. Earlier
  map, gateway and shared Markdown results retain their original scope.
- The disposable installation, upgrade and checksum tests covered a
  1,226-file manifest. The gallery loaded all 70 screenshots at widths of
  1320 and 420 pixels without horizontal overflow. The initial window
  capture timed out in the Git fixture. The successful runs used the
  owned compositor’s private PipeWire monitor stream.

Physical device scaling, real provider accounts, full MarkNoria GTK SDK
integration, new cross-platform CI and final user review remain open.

## R4.3 Session Map — 2026-12-20

The independent GNOME worktree at `9b8a1ba` with local changes follows the
[selective main port](#main-sync-checkpoint-1--2026-12-18) through `7f8241e`.
The optimized GTK executable has SHA-256
`c0a7a43790f2d337e557d970d0d083dff59f74df219e9a4690e411f44b3045f8`.
The gateway and Mermaid worker are unchanged. The
[desktop guide](gnome-native-desktop-check.md) gives the launch command.
The gallery and reports for this build are in `review/session-map/`.

The previous tree exposed completion as an identical checkmark on every
row, kept summaries in tooltips and used another toolbar for Map commands.
The native panel now shows a status marker aligned with the first line,
a summary, depth, current path for nested tasks, progress, sync feedback
and revision. The single header menu contains AI update on Codex, undo,
reload and deletion. Generation can be cancelled from the header.
Click a title to make it current, or use its menu for Set current and Done.
The virtualized list ties each action to its originating snapshot. The
existing gateway validates the map ID and revision before a write.
The higher-contrast style also outlines popovers over same-color content.

### Wayland verification

Run the following checks sequentially with separate QA storage, an
optimized package and a debug client built from the same native sources.

```sh
: "${BUNDLE:?Set BUNDLE to the release directory}"
: "${NATIVE_DEBUG:?Set NATIVE_DEBUG to the debug GTK executable}"
: "${STUDIO_NATIVE_QA_DIR:?Set STUDIO_NATIVE_QA_DIR to a private test directory}"
export STUDIO_NATIVE_QA_DIR
for phase in map map-zh
do
    python3 scripts/smoke-gnome-interface.py "$BUNDLE" --phase "$phase" || exit 1
done
python3 scripts/smoke-gnome-release-map.py "$BUNDLE"
for case in session-map map-sync router-map
do
    python3 "scripts/smoke-gnome-$case.py" "$NATIVE_DEBUG" "$BUNDLE/codex-thread-studio-gateway" || exit 1
done
```

- The GNOME Shell release checks on Ubuntu 26.04.1 used private profiles
  and virtual monitors at 1600×1000 in English and 1280×850 in Chinese
  with larger fonts and dark high contrast. Keyboard activation changed
  the current task and completed it. Undo restored the path and 2/6
  count at revision 4. Cancelling deletion kept the Map and draft.
  Both the tree and the popup surfaces were inspected.
- The installed pair exercised two Codex and OpenCode round trips using
  the same thread ID. The providers retained separate drafts and revisions
  4 and 1. OpenCode offered manual refresh without AI generation. No model
  turns were sent in the manual Map workflows.
- The debug client with private provider fixtures covered creation,
  generation cancellation, switching, restart, deletion, seven source
  turns, duplicate tool delivery, fallback and conflict handling.
  The routed checks covered nine gateway cases and two UI turns.
  These used synthetic responses and no personal accounts.
- The GTK library passed 457 tests with four ignored. Deprecated API
  warnings remain. The packaged release also passed the 32 navigation
  checks and the bilingual Favorites workflow.

Physical input, fractional scaling, configured accounts, full MarkNoria
GTK SDK integration and fresh cross-platform CI remain unverified.
User acceptance remains open.

## R4.3 session pagination — 2026-12-20

The independent GNOME branch at `9b8a1ba` with local changes includes
[selective ports](#main-sync-checkpoint-1--2026-12-18) through local main
`7f8241e`. The remote main tip was `015a585` when checked on December 20.
The optimized GTK SHA-256 is
`924c9bf4749efec9fb32862f8f501b7fb78ab2c483fb68c8fa5b863b58408293`.
The gateway and Mermaid executables are unchanged from the preceding
checkpoint. See [desktop checks](gnome-native-desktop-check.md) for the
local launch command and `review/archive-pages/` for evidence.

The old build showed a total after the first archive page. The original
Wayland check failed at that badge. The current menu withholds it while
the catalog is loading, failed, stopped early or has more pages. The
count covers visible unique sessions before search filtering across the
participating providers. Search distinguishes no matches so far from
no matches in the complete archive. Until a selection is made, the center
shows a read-only history prompt without the previous conversation's
provider badge. Large text wraps above the centered retry button.

Active and background providers use the same Rust pagination state.
The cursor history follows its rows when providers swap. The list keeps
new rows from the last response, stops on a repeated opaque cursor, and
bounds each provider at 100 pages or 10,000 sessions. Refresh starts a
fresh chain. Archive lookup still follows only the original provider.

### Reproduction on Ubuntu 26.04.1

Run these in sequence with a private artifact directory and the packaged
release. The CLI checks require the installed Linux executables, the Codex
package, Node and Bubblewrap. The archive checks use synthetic providers.
The real CLI processes use isolated homes and network namespaces with a
local model fixture. No personal account is involved.

```sh
: "${BUNDLE:?Set BUNDLE to the release directory}"
: "${STUDIO_NATIVE_QA_DIR:?Set STUDIO_NATIVE_QA_DIR to a private test directory}"
export STUDIO_NATIVE_QA_DIR
for phase in archives-pages archives-large archives-mixed
do
    python3 scripts/smoke-gnome-interface.py "$BUNDLE" --output "$STUDIO_NATIVE_QA_DIR" --phase "$phase" || exit 1
done
python3 scripts/smoke-gnome-real-backend.py "$BUNDLE" --backend codex
python3 scripts/smoke-gnome-real-backend.py "$BUNDLE" --backend opencode
python3 scripts/smoke-gnome-navigation.py "$BUNDLE" --output "$STUDIO_NATIVE_QA_DIR"
python3 scripts/smoke-gnome-release-map.py "$BUNDLE"
python3 scripts/smoke-gnome-release-favorites.py "$BUNDLE"
```

- The private GNOME Wayland test traversed three archive pages ending in
  a cycle, retained the final matching row and search, then retried with
  a terminating chain. Exactly three eligible sessions were counted,
  despite duplicates and a hidden directory. The first automation attempt
  activated the next button before GTK completed the preceding activation.
  The harness now waits for each requested cursor and uses injected mouse
  clicks for both pages after retry. A deliberately delayed
  reply after leaving the archive did not affect the normal list or draft.
- Large dark high-contrast text at 1280×850 covered failure and retry,
  archived history with a table, the read-only footer, returning to a
  second-page conversation, and restore. The separate mixed-provider
  run recovered the OpenCode selection and unsent draft after a Codex
  archive visit. The navigation run passed 32 keyboard and pointer checks.
- Codex CLI 0.174.0 and OpenCode 1.18.31 each issued four local model
  requests including setup. Both passed streaming, consecutive sends
  without Stop, refresh with a draft, startup history without replay and
  child process cleanup. The isolated Codex daemon survived the window
  close and was stopped by the fixture at teardown.
- Follow-up checks on the same GTK binary used synthetic providers and
  issued no model turns. The original Map check passed despite six
  assertions from the fake OpenCode event endpoint. The revised harness
  uses the shared idle event stream and fails on provider tracebacks.
  Its first attempt to switch providers timed out on All because opening
  Map at 1280×850 collapses the sidebar. The corrected check expands it
  using Toggle session sidebar when needed. With both raw session IDs set
  to `target`, two round trips retained independent drafts and maps.
  Codex persisted revision 4 after selecting a topic, marking it done
  and undoing. OpenCode remained at revision 1. The installed application
  log was empty. Keyboard menu access, pane close and Settings dismissal
  passed. The separate packaged Favorites check passed bilingual metadata
  edits, save and discard guards, clipboard and export checks.
- GTK library tests passed 457 cases with four ignored. Warnings remain,
  including deprecated libadwaita APIs. The install and upgrade check
  used disposable prefixes. The evidence gallery loaded 56 images at
  1320 and 420 px without horizontal overflow.

Physical device behavior, real account configurations, custom archive
providers, full MarkNoria GTK SDK integration and fresh cross-platform
CI remain open. These results do not establish final user acceptance.

## R4.3 multiline table cells — 2026-12-20

The native Rust Markdown renderer now recognizes bare inline `<br>`,
`<br/>` and `<br />` case insensitively. The same parser event drives
plain text, escaped GTK markup, styles, links and source offsets. A break
takes one displayed character while retaining the original tag byte range.
Inline code, entity-escaped tags and tags with attributes stay literal.
The Web frontend and stored Markdown are unchanged.

The existing preview byte limit alone could allow hundreds of explicit
breaks. GTK applies its wrapped line limit per paragraph. The worker now
bounds the literal prefix at five paragraphs as well as 256 bytes.
The shared native label divides the five-line allowance over those
paragraphs. Selection and formula offsets still address the original
prefix. **Read full cell** keeps the entire styled value available.
Multi-page tables retain their stable viewport, so a short page can leave
space below the last row.

### Wayland verification

The optimized local build on `9b8a1ba` plus local changes has GTK SHA-256
`0147758e8ac1ff331bfe5149ed0de9113886a2aa0ea510c15d2329c9edc63e12`
and gateway SHA-256
`07d2e173e9b1ad5c86b140aef4400bd8cc3025401f58f43492376e25160a94e2`.
The Mermaid worker is unchanged. The local bundle includes source hashes,
results and eight screenshots in `review/cell-breaks/`. Earlier screenshots
in the gallery retain their own build identifiers. On Ubuntu 26.04.1
private Wayland with simulated providers the following checks passed.

- `scripts/smoke-gnome-interface.py BUNDLE --phase long-cell --output DIR`
  used the same CRLF sample as the separate GTK SDK probe. The first run
  showed literal markup at character offset 98. After correcting the break
  the excerpt occupied 12 visual lines. The final 189 px column content
  area showed three lines in 83 px. The first full-cell page had 8,158
  bytes and cited source line 6. Copy from page 25 matched the entire
  203,303-byte value including 1,899 newlines, CJK and emoji on the
  compositor's private clipboard. Closing returned to the table with
  the draft and file intact.
- `scripts/smoke-gnome-chat-tables.py` passed eight checks.
  `scripts/smoke-gnome-release-comments.py` covered English and Simplified
  Chinese using isolated installs. Markdown unit tests passed 107 cases,
  GTK passed 455 with four ignored and the gateway passed 283 with two
  ignored. Builds still report warnings including deprecated GTK APIs.
- `scripts/smoke-gnome-release-large.py` exercised an installed pair.
  A private copy of the 15,393,870-byte report reached the observed
  preview at 2,689 ms, including session startup and test interaction.
  Return on the final outline entry updated the footer to line 1837 after
  201 ms. These are single observations, not paint timings. The 33,555,074
  and 33,574,894-byte generated LF and CRLF files both reached line 19818.
  Tests covered paged edits, undo, explicit save, column filtering and
  table search. The original report hash stayed unchanged. Peak sampled
  RSS was 392,548 KiB for GTK and 69,320 KiB for the gateway across the
  run. No Web content process was observed.

See the [SDK review](design/gnome/marknoria-sdk-review.md) for the
independent experiment. The formal GTK SDK handoff, physical device
checks, real provider configurations and fresh cross-platform CI remain
open. This package is for consolidated review on the native branch.

## R4.3 workspace status — 2026-12-20

The bottom-left **Local workspace** menu shares GTK action handling and
keyboard navigation with the conversation menu. Opening it requests a count
from the existing `/studio/favorites/count` service. Newer requests supersede
older replies. Saving or removing a favorite also refreshes the count.
The [pagination update](#r43-session-pagination--2026-12-20) now waits for the complete catalog before showing an archive total. Opening the menu does not start an archive fetch. Unknown,
incomplete or zero counts stay hidden. The browser indicator and accessible
description reflect the embedded browser's visibility and launch state.

The optimized GTK build on `9b8a1ba` plus local changes has SHA-256
`8fca50b45ff16fb9288f4fd4f7e2a822c83e7281faeaf0f28e62c10b42f1e1eb`.
The gateway and Mermaid worker are unchanged. See `review/workspace-status/`
for build hashes, test reports and 26 screenshots. The local review page
identifies earlier builds separately. GTK library tests passed 455 cases
with four ignored. The build still reports warnings including deprecated
libadwaita calls.

Private GNOME Wayland on Ubuntu 26.04.1 used isolated data and simulated
providers. The following phases of `scripts/smoke-gnome-interface.py` take
the complete local package as the first argument and a private `--output`
directory.

- `--phase browser` checked visible labels and AT-SPI descriptions. Two
  favorites matched the library. External fixture changes to 100 and 101
  kept the badge at 99+ and updated the exact accessible count. The first
  implementation compared only badge text and missed the second change.
  Screenshots also exposed a wrapped Connections & accounts item. Menu
  labels now use their natural width. Checked browser visibility, Escape,
  downloads and draft retention.
- `--phase archives-large` used 1280×850, dark high contrast and 20 px
  UI text. Both archive checks excluded a hidden project, reported two
  loaded records after a one-match search, and cleared the badge on restore.
- `--phase archives-mixed` opened an archived Codex conversation from
  OpenCode and returned to the original messages and draft. The saved
  provider and session ID matched. No turn was submitted.

The same executable passed 32 navigation and eight table checks, backend
settings, Git Review, process and event-gap recovery. The temporary shell
runner reported an error after the table script exited when the runner
itself changed during execution. The table run passed again with a stable runner.
The package passed all 1,171 checksum entries, isolated installation,
reinstall, upgrade retention, corruption rejection and desktop entry
validation. WebKitGTK loaded all 47 review images without horizontal
overflow at 1320 and 420 px.

The [pagination update](#r43-session-pagination--2026-12-20) covers cyclic archive pages.
Physical devices, real provider configurations, custom archive providers,
full MarkNoria GTK SDK integration and a fresh
cross-platform CI matrix remain outside this verification. See the
[desktop checklist](gnome-native-desktop-check.md) and
[SDK review](design/gnome/marknoria-sdk-review.md).

## R4.3 archived sessions — 2026-12-20

The GNOME branch uses the same backend operations and sidebar workflow
as the Web session library at `7f8241e`. Open **Local workspace → Archived
sessions** to search the archive separately. The sidebar keeps project
grouping and backend badges. The archive glyph comes from
`ui/session-management.mjs`. Dates use the provider update time, which
can differ from the actual archival date. OpenCode has no archive list.

Archive selection uses `thread/read` and leaves the last normal startup
selection intact. An updated title from a direct read replaces the older
catalog title. The read-only footer replaces the composer. Archived reads
do not release queued work. **Back to sessions** restores the normal scope,
query and original draft after checking provider, identity and visibility.
Only the original provider is paged automatically. Lookup stops on repeated
cursors, failure, a new selection, or the catalog budget of 100 requests
or 10,000 sessions. **Restore session** opens the restored conversation
after a successful unarchive even when the first normal page omits it.

### Wayland verification

The optimized GTK executable built from `9b8a1ba` plus local changes has SHA-256
`644b0bfadee6ac554851ab6f09e37cbc90f643cedf41d1520773df14d9f9c264`.
The existing gateway and Mermaid worker are unchanged. Source hashes,
results and screenshots are in `review/archive-return/` in the local bundle.
The GTK library suite passed 453 tests with four ignored. The build still
reports warnings including deprecated libadwaita calls.

- On Ubuntu 26.04.1 private GNOME Wayland, the `browser` and
  `archives-large` phases of `scripts/smoke-gnome-interface.py` used an
  isolated profile with synthetic Codex and OpenCode services. Both tested a
  failed archive fetch, retry, no matches, read-only history with a table,
  a second-page return, two independent search terms, Fast, an unsent draft
  and explicit unarchive. The 1600×1000 run used injected pointer clicks
  for Retry, Back and Restore. The 1280×850 run used accessibility actions,
  a dark high-contrast profile, 20 px UI text and 24 px body text.
- The first simulated restore timed out checking a stale catalog title.
  The accessibility tree showed the newer name in both places after
  restore. The fixture now deliberately has different list and read titles
  and checks both surfaces before and after unarchive. Earlier screenshots
  also exposed a stale error toast over the footer after retry. The sidebar
  now owns that error and clears it on success. A subsequent injected
  pointer click on Retry opened the first archived row unexpectedly.
  Moving focus alone did not fix it. GTK single-click activation
  selects rows on hover and the sidebar already opens on selection.
  The sidebar now uses normal selection without hover activation.
  Both archive and normal navigation tests hover before clicking and check
  the provider log for unexpected reads.
- The release passed 32 navigation and eight chat table checks, plus
  backend settings, Git Review, process and event-gap recovery. Interrupted
  combined runs were rerun separately. Only completed runs are counted.
  These checks use the same binaries and isolated synthetic sessions.

The [desktop checklist](gnome-native-desktop-check.md) still covers actual
devices, input methods and configured providers. The [pagination update](#r43-session-pagination--2026-12-20) covers the OpenCode return path and cyclic pages. Custom providers still need exercise.
This checkpoint is for consolidated review on the native branch.

## R4.3 browser downloads — 2026-12-20

The independent native branch at `9b8a1ba` plus local changes now has a
bottom-left **Local workspace** menu. Global favorites, Archived sessions,
Browser, Connections & accounts, Settings and About reuse the existing
window actions or session scope. The menu keeps its original Web order.
The main menu continues to offer Browser when the sidebar is collapsed.
The later workspace status check covers counts and browser indicators.

The archive round trip exposed a lost selection. Returning to All left
the editor blank while the draft remained in memory. Studio now remembers
the backend and session ID and restores through the normal selection path
after checking the new catalog and directory visibility. That build was limited to the first refreshed page. The later archived sessions
checkpoint above supersedes this limitation.
A newer selection takes precedence. The archive view no longer shows the
previous conversation's title while waiting for a selection.

The R4.3 downloads design (screen 46)
now uses a browser subpage in the shared right pane. **Back to page**
returns to the selected tab. **Hide browser workspace** preserves both the
session and its current page. Escape works inside Downloads. Native tab
shortcuts are scoped to the browser page. The chat remains usable.

A row keeps the chosen filename separate from translated status text. It
offers Cancel during the transfer, Show in Files after successful publication
and Remove for finished records. Clear removes only finished records.
A user cancellation, a nonlocal destination and an existing file have
separate messages. The folder action uses the actual published location,
since the user chooses where each file goes. The browser menu and address
entry have explicit accessible names. The menu and download controls use
the existing Studio icon masks and Adwaita styling.

### Evidence and remaining checks

The optimized GTK executable has SHA-256
`2f4a91a56899b65f5b17121ed503cb653e511ac0825e216fedf923b78a767937`.
The gateway and Mermaid worker are unchanged. The local review package
records executable and source hashes in `review/browser-downloads/build.json`.
The [desktop checklist](gnome-native-desktop-check.md) includes the launch
command and physical checks. The application remains a work in progress.

- On Ubuntu 26.04.1, the optimized package ran under private GNOME Shell
  and Mutter Wayland with synthetic profiles and providers. The browser
  workflow passed twice and checks the bottom menu, archived scope, favorites, collapsing
  the sidebar, typing during Downloads, focus, Escape, Back, Hide and
  returning to an unsent address. The Back and Clear controls' vertical
  centers differed by 0 logical pixels. The navigation run passed 31
  assertions, the table run passed eight, and the installed workflow
  covered backend file saving, Git review, process recovery and event gaps.
- Native library tests passed 453 cases with four ignored. The release
  build still emits warnings. The debug executable
  `a94eb8a0312e5db8d10e4fbbb0d9063c68c4563e3ac45a509213d978cf85b24e`
  exercised local HTTP pages, private storage, tab history, search, zoom,
  selection comments and WebKit process recovery in isolated Mutter.
  Its file fixture made 16 chooser requests and one read-only OpenDirectory
  request through a private portal. It verified six cancellations with late
  responses, exactly 196,632 downloaded bytes, preservation of an existing
  file, localized errors and cleanup at exit. These transfers used debug
  hooks. File manager presentation on a physical desktop remains unverified.
- The first release accessibility run could not locate the unnamed address
  entry. An explicit label fixed that. An earlier debug attempt timed out
  before the first chooser call. The WebKit trace showed no pointer event.
  The unchanged binary passed a rerun, and the later sidebar build passed
  again. The cause of the intermittent input miss is unresolved.
  An early WebKit snapshot of the first test page was blank even though
  DOM checks passed. A later capture showed the page. This run does not
  establish first-paint timing.
- The window screenshot shortcut timed out with a popup grab. The stock
  screenshot tool also failed on the private compositor. The browser test
  now obtains one frame from its own GNOME Shell through a dedicated
  PipeWire socket using the WirePlumber policy profile and GStreamer.
  The ordinary window checks still use Alt+Print. These tools are test
  dependencies only. A separate release workflow run was interrupted
  before its result and was rerun in a new profile.
- Real provider accounts, physical GNOME hardware, the full native reader
  SDK handoff and a fresh cross-platform build matrix remain open.
  No work from this branch was merged into Web Desktop.

```bash
python3 scripts/smoke-gnome-interface.py BUNDLE --phase browser
python3 scripts/smoke-gnome-browser.py DEBUG_NATIVE GATEWAY
python3 scripts/smoke-gnome-browser-files.py DEBUG_NATIVE GATEWAY
```

## R4.3 reader position — 2026-12-20

The optimized GTK binary for the independent GNOME review package is
`e652249f753e58c4c9c1f445f57128373d8c4a7520d432c27a3d8e509bfeae3f`.
It uses the gateway and Mermaid worker from the [previous review](#r43-reader-links--2026-12-19).
The worktree is at `9b8a1ba` with local changes. The package records the
source digests and previous executable in `review/reader-size/build.json`.
The [desktop checklist](gnome-native-desktop-check.md) includes the launch
path. Open `review/index.html` in the package for current and historical
screenshots grouped by build.

Two defects were visible in screenshots. Small Markdown files showed
`0.0 MB`, and a wheel scroll away from the title left the footer on line 1.
The reader now uses the Files size formatter from 1,000 bytes upward
and an exact byte count below that threshold. Continuous Preview samples
the same source position as Back after painting a scroll frame. It leaves
the keyboard insertion point and the Source and Edit mode switch logic alone.
A wrapped paragraph or embedded object can map to a single source block.

The installed Ubuntu 26.04.1 Wayland checks used private GNOME Shell and
Mutter sessions. English/light and Chinese/dark both showed 2.4 kB and
138 B on the two linked documents. The caret stayed at offset 2 during
wheel scrolling. The new footer pointed to source line 51 with paragraphs
19–35 visible. Reload, Back and the unsaved edit dialog passed in both
languages. See [link checks](document-link-navigation.md) for reproduction.

| Input | Open observed (ms) | Return to footer (ms) | Source destination |
| --- | ---: | ---: | ---: |
| 15,393,870-byte private report copy | 2,516 | 193 | 1,837 |
| 32 MiB generated LF | 791 | 468 | 19,818 |
| 32 MiB generated CRLF | 806 | 465 | 19,818 |

These individual observations include accessibility polling. The Return
measurement begins at activation of a focused outline row. It excludes
browsing the outline and does not measure time to the final paint.
The large-file suite checked table paging, hidden column search, Source
navigation, explicit saves and undo. The GTK library passed 453 tests
with four ignored. Compilation still reports 154 warnings, including
deprecated libadwaita APIs. A test-only import caught during the first
build was moved to the module that uses it.

The same package passed bilingual comment checks, eight chat table checks,
Git Review, backend file saves, draft retention, process recovery and
event gap recovery. The standalone installation check verified reinstall,
upgrade, rejection of corrupted files and preservation of unrelated tools.
All 1,087 checksums passed. The local review page shows ten current and
twelve historical screenshots. System WebKit loaded all 22 without
horizontal overflow at 420 and 1,320 pixels. Chromium failed to initialize
its sandbox and two other headless browser checks timed out. WebKit was
used only to verify the static review page.

The [separate SDK experiment](design/gnome/marknoria-sdk-review.md)
exercises a disposable extraction. The review package still uses the
Studio GTK reader over the shared Rust engine. Adoption requires a
compatible upstream delivery. Physical hardware, live providers, remote
platform checks and consolidated user acceptance remain outstanding.

## R4.3 reader links — 2026-12-19

The preceding review package used optimized
GTK `18f3b5f59949cb1629b00aa7ef43845e47f5f31336dcce825cd6109d40b8c1b1`
on the independent native branch at `9b8a1ba` plus local changes. It retains
the same gateway and Mermaid worker as the previous release. The latest
[selective main port](#main-sync-checkpoint-1--2026-12-18) covers local main
through `7f8241e`. The source digests and prior executable identity are in
`review/reader-links/build.json`. The [previous release](#r43-activity-text--2026-12-19)
has its own desktop, display, IBus and provider results.

The [linked-document checklist](document-link-navigation.md) covers
the original reader controls. The Rust index worker resolves the Web
reader's duplicate and Unicode heading fragments. On the native side,
return, close and exit share a translated save dialog. The same-file path
retains the current edit buffer, even for a missing anchor.

### What failed and how it was verified

- On the previous GTK release a wheel scroll left the caret near the title.
  Reload displayed paragraphs 0–15 in place of 19–35. The first correction
  captured the correct source line, but the first GTK allocation reported
  896 px of content. It grew to 1878 px on the next frame. The reader now
  rechecks the target for up to four more paints while layout changes.
- The first optimized repair (`8ec05f4e`) passed the link checks but lost
  Undo after saving at EOF and switching through Source. Mode switches
  now use the insertion point for Source and Edit. Only visit capture
  samples their viewport when the caret is offscreen. The original
  installed large-file test passed without weakening the undo assertions.
- The English light and Chinese dark runs used an isolated GNOME Shell
  on Ubuntu 26.04.1 Wayland, a 1600 × 1000 virtual display and generated
  documents. Both preserved visible paragraphs 19–35 on reload and Back.
  The test measures glyph positions and records screenshots. It uses
  Mutter wheel input, Ctrl+click and Ctrl+Enter, AT-SPI caret placement
  and control activation. Cancel retained edits, Discard left disk content
  unchanged and Save wrote the linked file before returning. A changed
  previous revision reopened at its updated heading. No model turn ran.

### Installed large Markdown

| Input | Open observed (ms) | Return key to footer (ms) | Destination line | Initial Source bytes |
| --- | ---: | ---: | ---: | ---: |
| 15,393,870-byte report copy | 2,202 | 191 | 1,837 | 47,686 |
| 32 MiB generated LF | 798 | 477 | 19,818 | 130,690 |
| 32 MiB generated CRLF | 742 | 465 | 19,818 | 130,775 |

Single observations. The first timing includes initial session setup.
The generated files opened in the running process. The full outline
interaction took 7.49–7.78 s including keyboard focus, traversal and AT-SPI
polling. The Return measurement includes a 60 ms key hold and ends when the
footer changes. It does not measure final paint. Both generated files passed
explicit save, undo, redo, exact source navigation, paging and hidden-column
search. Peak sampled RSS was 393,992 KiB for GTK and 64,852 KiB for the
gateway. No Web content process appeared. Only measurements from the
report copy are included in the package.

The Rust library suite passed 453 tests with four ignored. The optimized
build emitted 157 warnings including deprecated libadwaita interfaces.
The Wayland checks also covered eight chat table assertions, bilingual
document comments, Git Review, backend file save, draft retention and
recovery after process exit or a gap in events. Run each separately.

```sh
export STUDIO_NATIVE_QA_DIR="$QA"
python3 scripts/smoke-gnome-release-large.py "$BUNDLE" --reference "$REPORT"
python3 scripts/smoke-gnome-chat-tables.py "$BUNDLE" --output "$QA"
python3 scripts/smoke-gnome-release.py "$BUNDLE" --backends --git --recovery --event-gap
python3 scripts/smoke-gnome-release-comments.py "$BUNDLE"
python3 scripts/test-gnome-install.py "$BUNDLE"
```

[Physical GNOME testing](gnome-native-desktop-check.md), live account turns,
the remote platform matrix and combined user review remain open. The native
reader still uses the shared Rust engine with Studio GTK controls, subject to
the [MarkNoria GTK compatibility review](design/gnome/marknoria-sdk-review.md).

## R4.3 activity text — 2026-12-19

This earlier review build used the dedicated
native worktree at `9b8a1ba` with local changes, including the selective
[main port through 7f8241e](#main-sync-checkpoint-1--2026-12-18).
GTK SHA-256 is `a949ff7b25dc9925d030ad971138990dbd595b9261207530c96cf1b305d38425`.
The gateway and Mermaid worker match the [previous binaries](#r43-native-formulas--2026-12-19).
See `review/activity-text/build.json` for source digests and the preceding build.

The old enlarged-type screenshot showed Markdown delimiters in the expanded
reasoning summary and proportional text in short shell output. The Web
reference in `ui/app.js` renders the provider summary as Markdown. The GTK
client now uses the existing escaped Markdown formatter on the Rust worker
for live snapshots, restored history and older pages. Both the source and
formatted markup must fit the 8 KiB inline limit. Large, truncated and
empty-rendering summaries retain a literal fallback. Command output, tool
text and diffs use the Code profile for short labels and longer text views.
Copy, search and the snapshot inspector retain the source.

The Ubuntu 26.04.1 release passed both navigation profiles with 31 checks
each. In the expanded multi-step turn, the heading and body displayed
检查会话恢复 and the private Wayland clipboard contained `**检查会话恢复**`.
The 20 navigation captures include the normal and enlarged text views.
Five chat table captures accompany eight checks, including the split layout
and the fixed position of content after a short final page. GNOME Shell
activation, notifications and Orca passed again on this GTK executable.
Installed checks covered saving, Git Review, process and event gap recovery.
GTK unit tests passed 451 with four ignored. The optimized build emitted
179 warnings. Reproduce with the navigation and table scripts in AGENTS.md,
repeating navigation with `--large-type`. Use the combined Shell command below.

The same optimized GTK executable also repeated the [desktop tests](#r43-desktop-integration--2026-12-19)
for eight virtual monitor placements, IBus libpinyin and both real provider
CLIs. See `review/activity-text/desktop/index.json`, the 16 paired captures and
the per-provider reports. The installed CLIs used isolated local model
fixtures. Each finished consecutive turns without manual Stop, kept the
draft across a refresh, and restored history on restart without replay.
The [large document measurements](#r43-native-formulas--2026-12-19) refer
to the previous GTK executable. Physical GNOME, real account turns, the remote
platform matrix and consolidated user review remain open. See the
[MarkNoria GTK compatibility review](design/gnome/marknoria-sdk-review.md)
for the limits of the standalone widget delivery.

## R4.3 desktop integration — 2026-12-19

The [desktop bundle](gnome-native-desktop-check.md) used the same three
[optimized binaries](#r43-native-formulas--2026-12-19) on Ubuntu 26.04.1.
See `review/desktop/index.json` for identity, fixtures and scope. After adding
16 screen captures and seven reports, all 982 checksums passed. The isolated
installer exercised fresh install, repeat install, upgrade keeping the old
version, desktop entry validation and rejection of a damaged package.

- A private GNOME Shell exercised launcher search, D-Bus file forwarding,
  keyboard notification activation, focus return, duplicate suppression and
  notification center activation after process exit. The draft survived.
- Two virtual monitors covered eight placements at 100%, 125%, 150% and 200%.
  The draft, exact source and conversation survived each document round trip.
  The reported geometry is in logical pixels. Screenshot dimensions include
  the virtual desktop.
- Real IBus libpinyin produced a candidate popup. Enter and Ctrl+Enter during
  composition sent no partial turn. A subsequent explicit send reached the
  fixture once. This used Wayland input with no forced GTK input module.
- Two initial Orca runs timed out. The generic speech module exited during
  the first run. Switching to eSpeak NG with a private ALSA null device kept
  it alive, but Orca buffered debug output while waiting for more input.
  A disposable Orca customization now flushes lines. The combined launcher,
  Orca and notification run checked the accessible names spoken after focus
  changes, keyboard Settings activation and dismissal, and draft preservation.
  It measures generated announcements. Speech clarity still needs a listener.
- Real Codex CLI 0.174.0 and OpenCode 1.18.31 used local model fixtures in
  isolated network namespaces. Each exercised four requests including setup,
  streamed consecutive turns without manual Stop, refresh with a draft and
  restart without replay. The result is scoped to these provider paths.
- Standalone gateway readiness took 11 ms and 9 ms for fresh and legacy
  profiles. Nine injected 500 ms sync delays raised it to 4,533 ms. These
  single observations exclude GTK startup and painting.

Run the checks sequentially. Set `BUNDLE` as in the next section and
`PINYIN` to the extracted Ubuntu libpinyin engine root.

```sh
python3 scripts/test-support/test-private-wayland.py
python3 scripts/smoke-gnome-desktop-activation.py "$BUNDLE" --gnome-shell --orca --shell-interactions
python3 scripts/smoke-gnome-desktop-activation.py "$BUNDLE" --gnome-shell --displays
python3 scripts/smoke-gnome-ime.py "$BUNDLE" --engine-root "$PINYIN"
python3 scripts/smoke-gnome-real-backend.py "$BUNDLE" --backend codex
python3 scripts/smoke-gnome-real-backend.py "$BUNDLE" --backend opencode
python3 scripts/smoke-gnome-gateway-startup.py "$BUNDLE/codex-thread-studio-gateway" --slow-disk
```

[Physical desktop checks](gnome-native-desktop-check.md), real account turns,
combined user review and a current remote platform matrix remain open.

## R4.3 native formulas — 2026-12-19

On Ubuntu 26.04.1, use the [Wayland launch instructions](gnome-native-desktop-check.md).
This checkpoint uses the independent native worktree at `9b8a1ba` with local
changes including the [selective main port](#main-sync-checkpoint-1--2026-12-18)
through `7f8241e`. The bundle's `review/build.json` identifies the current
release. See `review/formulas/build.json` for source digests, debug binary
identity, tests and screenshot names. Earlier reports identify their own builds.

| Optimized program | SHA-256 |
| --- | --- |
| GTK client | `4269c491ce2d434c600c951d83efd94ad8b5d2a56e7652ccd822ee55e31780a7` |
| Gateway | `96c12be5e047b109048367e6f10da9f53bb72b4087851c4e8c9e1d3432fe59d1` |
| Mermaid | `39e3c2ece5a8b80e79bf88c0d47650185e3b37bf3b40888c30094e0bc9cbe4fa` |

### What to check in the reader

1. Open a Markdown document with inline `\(x^2\)`, a display equation
   delimited by `\[` and `\]`, dollar math and a table. Compare
   `math-light.png` and `math-dark.png`. The inline glyphs follow the
   text size and baseline. Their monochrome pixels take the GTK foreground
   at paint time. Explicitly colored rasters keep their worker colors.
2. Switch to Source and back. The parser adapts MarkNoria's TeX normalization
   in Rust and preserves the original byte offsets. Inline code, protected
   link and image spans, raw code tags and escaped delimiters stay literal.
   Backslash pairs containing dollar signs are left alone. The Wayland fixture
   uses the opening of main's `scripts/smoke-reader-math-links.mjs` through
   the literal code sample. It checks both inline allocations for visible
   glyphs and verifies the positions of the last table row and next paragraph,
   exact source and chat draft. It covers a subset of the Web fixture.
3. A preview context allows 32 eager rendering jobs. Identical formulas in
   the same style share a job. Exceeding the limit leaves the explanation
   in the reader and keeps Source available. Changing files clears the
   notice. Deferred images and Mermaid diagrams use separate queues.

### Verification and failure history

The first captures showed 30 px inline objects beside 15 px text. After
baseline correction, an interrupted screenshot run was repeated in a fresh
session. The next dark capture still showed black equations. The old two
image bounds had zero bright pixels. The final screenshot test uses the
AT-SPI allocations and measures actual foreground pixels in each PNG.
The pixel check measures glyph visibility. A formal contrast audit remains open.
The first dense debug run lacked the adjacent Mermaid executable. The
fixture now checks for that dependency and uses the idle OpenCode event
stream. A later capture revealed the previous document's error toast on
top of a new document. The regression now inspects mapped labels as well
as the document notice.

The private Ubuntu 26.04.1 GNOME Shell and Mutter sessions used synthetic
provider replies and disposable profiles. The native Markdown library passed
104 tests, GTK passed 449 with 4 ignored and the gateway passed 283 with
2 ignored. The release compiler emitted 179 warnings. Formatting and locale
checks passed.

- Release checks covered 22 interface captures, eight chat table checks,
  backend file save, Git Review, event gaps, process recovery and diagram
  inspection. Both inline glyph regions passed in each theme. The last row
  label ended at y=601 and the following paragraph started at y=627.
- Both navigation profiles passed 29 checks each. The message markers
  were within 0.5 px of the first text line. The failure icon differed
  by up to 1 px from Worked and by 1.5 px from the mixed-language line.
  Expanded diagnostic text retains the original Markdown punctuation.
  The final bundle passed all 959 checksums, isolated installation,
  upgrade and damaged-package rejection. Its current evidence directory
  contains 38 screenshots and 21 reports.
- Debug probes confirmed 64 identical formulas rendered once and reused
  63 times, exact copy and a successful Source round trip. A separate
  mixed view had 16 formulas and eight tables. Of 64 images and 64 diagrams
  in separate documents, five images and one diagram had loaded at first
  measurement. Scrolling reached the last object in each. A 15,393,870-byte
  report copy had 779 index pages. Inside the running debug process, the
  reader became ready after 334 ms with a 24 ms maximum heartbeat interval.
  This measurement excludes startup and final screen painting.

The installed release was tested separately. Only the first row includes
application startup. The generated documents opened through file handoff.
These are single observations, in milliseconds except the last column.

| Input | Observed Preview | Full outline workflow | Enter to footer update | Initial Source bytes |
| --- | ---: | ---: | ---: | ---: |
| Report copy | 2,450 | 7,519 | 199 | 47,686 |
| Generated 32 MiB LF | 765 | 7,418 | 470 | 130,690 |
| Generated 32 MiB CRLF | 903 | 7,543 | 465 | 130,775 |

The outline workflow includes keyboard focus and accessibility polling.
The Enter measurement includes a 60 ms key hold and ends before final
paint verification. The destination lines were 1837 and 19818 respectively.
The generated inputs passed explicit paged save, undo/redo, wide-table
search and column-filter restoration. The original report hash stayed
unchanged. Peak sampled RSS was 391,676 KiB for GTK and 68,464 KiB for the
gateway. No Web content process appeared during the installed Markdown run.
Private report text and its screenshots are excluded from the review bundle.

Reproduce sequentially, after compilation, using disposable Wayland sessions.
`DEBUG_NATIVE` must be a debug GTK executable with the packaged Mermaid
worker and resources beside it. The reference is a local Markdown report
between 4 and 128 MiB. Tests work on copies.

```sh
BUNDLE=/media/rui/studio-native-quality-build/r43-workspace
python3 scripts/smoke-gnome-interface.py "$BUNDLE" --phase formulas
python3 scripts/smoke-gnome-flow-preview.py "$DEBUG_NATIVE" "$BUNDLE/codex-thread-studio-gateway" --reference "$REPORT"
python3 scripts/smoke-gnome-release-large.py "$BUNDLE" --reference "$REPORT"
python3 scripts/smoke-gnome-navigation.py "$BUNDLE"
python3 scripts/smoke-gnome-navigation.py "$BUNDLE" --large-type
```

Physical desktop checks, real account turns, combined user review and a
fresh remote platform matrix remain open. Browser, HTML and EPUB content
can still use WebKitGTK. See [the SDK review](design/gnome/marknoria-sdk-review.md)
for the GTK binding and large-row limits, and [the previous checkpoint](#r43-turn-activity--2026-12-19)
for SQL comment interchange with Web Desktop. No change to main is required
to run this bundle.

## R4.3 turn activity — 2026-12-19

The previous [Wayland review package](gnome-native-desktop-check.md) ran from the
independent native branch at `9b8a1ba` with local changes. It includes the
[main sync through 7f8241e](#main-sync-checkpoint-1--2026-12-18). Main stays
on Web Desktop. Use `review/build.json` for the current pair and
`review/activity/` for the evidence from this run.

| Component | SHA-256 |
| --- | --- |
| GTK client | `470b28814a224636672659de0ece0314128942d6fbf00d561c0b63c65cbd063a` |
| Gateway | `7526c8d5cace7aede1ed8e7890cc1d85952f61015de68015c64807cc04782e54` |

### Reviewing a turn

1. Open a conversation that contains several consecutive tool calls.
   The summary shows the current step and counts for exploration, commands,
   tools, searches, changed files and failures. User commands, answers,
   routed sources and attachments retain separate rows. The classifier
   recognizes common shell commands heuristically. Compound commands can
   be counted differently from the Web client.
2. Activate the summary or its trailing arrow. The first run stayed at the
   reply and scrolled the disclosure out of view. Manual expansion now uses
   the same navigation controller as turn jumps to show the summary at the
   top. Inspect or copy individual entries. A live update keeps unchanged
   rows and the disclosure state. Raw reasoning details retain literal
   formatting. Single activities keep their direct snapshot button.
3. Search for a command output in the loaded conversation. A valid hit
   opens its group and targets the matching item. A stale source range
   leaves the group closed. Search and history still use original item
   identities. A unit test verifies that 400 consecutive commands start
   as one list row and that the last item is reachable.

### Evidence and limits

The optimized build ran on Ubuntu 26.04.1 in private GNOME Shell and
Mutter Wayland sessions. All accounts, workspaces and provider responses
were isolated fixtures. Debug runs used a separate GTK build with probes.
The previous [table and startup results](#r43-table-search-and-message-alignment--2026-12-19)
identify their own binaries, including the Linux Web Desktop regression
run and the unchanged gateway tests.

- The GTK library passed 449 tests with 4 ignored. Formatting, locale
  generation and Clippy completed. The optimized build emits 179 warnings.
- Both navigation profiles passed 29 checks each, including expansion,
  collapse, draft retention, switching between providers, keyboard return
  to turn 8 of 8 and restart. See `nav-activity.png` and
  `large-type-activity.png`. In the maximized captures the question and
  reply markers were within 0.5 px of the first text line. The failure
  marker was 1 px from the center of the adjacent Worked label in both
  profiles. The combined English and Chinese line differed by up to 1.5 px.
- Release checks covered 20 workspace screenshots, eight table assertions,
  backend file save, Git Review, process recovery, event gaps, both SQL
  languages and native clipboard transfers. The bundle passed 900 manifest
  checks, clean installation, upgrade and rejection of a damaged copy.
- Debug Codex and OpenCode fixtures preserved immutable snapshots, per-item
  inspection, exports and the draft. All nine long-output cases exported
  exactly, including an assistant message built from a 15,393,870-byte
  report plus test markers. The report and its captures stay outside the
  package. Debug peak RSS across those cases reached 674,776 KiB in GTK
  and 101,088 KiB in the gateway.
- The SQL comment fixture now passes a real GTK selection through the
  **native branch's** Web comment provider before GTK restarts. It checks
  exact SQL, excerpt, worksheet, cell, header and delimiter, and exercises
  legacy, changed, mismatched and rejected queries. Run
  `python3 scripts/smoke-gnome-annotations.py DEBUG_GTK GATEWAY --headless --source table --table-kind sql`.
  Node runs only in this test. Main at `7f8241e` omits SQL, header and
  delimiter in `normalizeTableAnchor`. Avoid editing native SQL comments
  in that version. This test does not establish main's ability to reopen
  a queried cell.
- The native math worker, inline-label and paged-math checks passed.
  Physical displays, personal accounts, input devices, screen-reader
  use and consolidated user acceptance remain open. The
  [desktop checklist](gnome-native-desktop-check.md#physical-checks)
  records how to test them. The GTK reader uses the packaged Rust engine
  and Studio controls. The standalone MarkNoria GTK SDK remains excluded.

## R4.3 table search and message alignment — 2026-12-19

Use the [Wayland launch and installation guide](gnome-native-desktop-check.md).
These optimized binaries come from the independent native worktree at
`9b8a1ba` with local changes. The [main sync](#main-sync-checkpoint-1--2026-12-18)
selectively ports functionality through `7f8241e`. The main worktree and
its default Web Desktop build remain separate.

| Component | SHA-256 |
| --- | --- |
| GTK client | `3f833d9a974a92f9f8ae835d0047e74cd52f12e6d4e0083c28edfb9e1bd7b702` |
| Gateway | `7526c8d5cace7aede1ed8e7890cc1d85952f61015de68015c64807cc04782e54` |

### Changes and reproduction

- Search the exact Markdown source with a trailing space. The Rust table
  worker resolves the original cell from its source range, even beyond the
  result snippet. A match in a hidden column temporarily reveals that column
  within the 512-column budget. The last 128 explicit table filters are held
  in memory for the document revision. The next search starts from those
  filters. Ordinary line links still navigate by section.
- A search used to start a table page at the hit, so page 2 could display
  rows 63–104 and skip earlier rows. Search now requests the numbered page
  containing the hit. For 12 columns, row 63 belongs on page 2, rows 43–84.
  Changing columns manually retains the current starting row. Only search
  requests use the new gateway option.
- One earlier run reached line 128 but failed to show the last column. GTK
  now waits for layout and gives a pending search priority over restoration
  of an offscreen table. Recycled cells lose the old highlight. A hit in a
  separator or a transformed image can still have only a row destination.
  Open a clipped cell for the full text.
- Message markers use the first line’s Pango ink bounds. The earlier fixture
  showed offsets of 4.5 and 6 pixels in normal text and 10 and 13.5 pixels
  in large text. Non-text content uses a fallback position.
- A prior keyboard return displayed turn 1 of 8 even though the draft came
  back. A pending scroll to the latest turn now survives the refresh from
  cached to server history. Explicit navigation and wheel input cancel it.
  The fixture checks both the restored draft and the settled turn counter.

### Validation on the release pair

The final GUI suites ran sequentially in private GNOME Shell or Mutter
Wayland sessions on Ubuntu 26.04.1. Earlier diagnostic runs sometimes
overlapped builds or other fixtures. Their timing is excluded here.
The private test accounts do not make live provider requests.

- GTK passed 444 tests with 4 ignored. The gateway passed 283 with 2 ignored.
  Formatting, locale generation and Clippy completed. The GTK release still
  emits 179 warnings. The Linux default Tauri target passed an offline Cargo
  check with 2 warnings. Web type checking and 753 tests passed. No Web GUI,
  macOS, Windows or WSL run is claimed for this pair.
- On a temporary profile the gateway responded to preferences in 11 ms
  (clean) and 9 ms (legacy). The independent slow-disk check injected a
  500 ms delay at each of 9 sync calls and observed 4,530 ms. This measures
  only the initial authenticated response. Storage contention can still
  exceed the startup timeout.
- Both standard and high-contrast large-text runs passed 27 navigation
  assertions, including returning by keyboard to turn 8 of 8 and releasing
  the profile lock on exit and restart. In these two 1600×968 captures, the
  prompt and answer marker centers were within 0.5 px of the first line.
  The failure marker was within 1 px. The eight chat table checks passed.
- The interface run recorded 20 captures and their control bounds.
  The 34×34 pager button stayed at (1361, 429) on first, last, restored
  and typed pages. The dark fixture exposed Decision in column 12 and
  highlighted Ready for rollout on page 2 of 4. Both English and Chinese
  opened the translated outline and exact search field and exercised SQL.
  The jq and SQL checks retained the draft and original sources.
- Each generated table hid column 2. Searching its contents revealed it,
  then searching column 12 restored the 11-column filter. Six searches
  checked horizontal bounds through all enclosing scroll panes, body row
  120 and line 128. Next and Previous returned to the same numbered page.
  Both generated files passed explicit save, undo/redo, Source and clipboard
  checks. The original report was read from a copy and its hash rechecked.

Single observations on the virtual desktop, in milliseconds

| Input | Open to observed Preview | Outline workflow | Return to footer update | Source window bytes |
| --- | ---: | ---: | ---: | ---: |
| Report copy, 15,393,870 bytes | 2,679 | 7,970 | 192 | 47,686 |
| Generated 32 MiB LF | 708 | 7,814 | 492 | 130,690 |
| Generated 32 MiB CRLF | 730 | 7,655 | 480 | 130,775 |

Only the first open includes application startup. The other opens use
desktop file handoff to the running instance. The outline workflow includes
focus traversal, keyboard selection and accessibility polling. Return to
footer update includes a 60 ms input hold and excludes confirmation of the
final paint. The sampled process peaks across all three documents were
390,788 KiB for GTK and 66,656 KiB for the gateway. No Web content process
was observed. The browser and EPUB content surfaces still use WebKitGTK.

The installed pair also passed viewer and language checks, backend file
saving, Git Review, process and event-gap recovery, comments, session map
and favorites. The final bundle passed all 851 manifest entries and a fresh
isolated installation, upgrade and corruption-rejection check. See
`review/build.json` under `latestRelease` and `review/table-search/` for
24 screenshots and 24 JSON reports. Older evidence belongs to earlier builds.
The original report and its screenshots are excluded.

[Physical validation](gnome-native-desktop-check.md#physical-checks) and
consolidated user review remain open. The release retains the packaged
MarkNoria Rust engine and Studio GTK reader. The [M4 GTK consumer review](design/gnome/marknoria-sdk-review.md)
records the binding conflict and large-row limit. The separate GTK SDK
is not part of this release. The later [turn activity checkpoint](#r43-turn-activity--2026-12-19)
groups consecutive tool calls.

### Repeating the checks

Run each fixture separately on Ubuntu 26.04 after the build has finished.
Use an existing Markdown report between 4 and 128 MiB for `REPORT`.
The test copies the report, checks its hash and edits only synthetic files.

```sh
BUNDLE=/media/rui/studio-native-quality-build/r43-workspace
python3 scripts/smoke-gnome-navigation.py "$BUNDLE"
python3 scripts/smoke-gnome-navigation.py "$BUNDLE" --large-type
python3 scripts/smoke-gnome-interface.py "$BUNDLE" --phase search
python3 scripts/smoke-gnome-release-large.py "$BUNDLE" --reference "$REPORT"
python3 scripts/smoke-gnome-reader-query-ui.py "$BUNDLE" --sql --language zh-CN
python3 scripts/smoke-gnome-reader-query-ui.py "$BUNDLE" --sql --language en-US
```

## R4.3 managed startup and sidebar input — 2026-12-19

This earlier checkpoint used GTK release `2e7516a6c2da` with gateway release
`4b8575f2a08370f37e0de2c111e6456c08bacd0f0e0167ed14a7e5b42e1020ac`.
See `review/startup/` for 21 screenshots and 31 reports from this pairing.
Its 803-file manifest and isolated
installation, upgrade and corruption checks passed. The ordinary launch uses the
shared Studio profile. The tests used disposable profiles.

The old managed child could time out before printing its endpoint. Two failed
profiles show the lock file followed by SQLite writes 18–20 seconds later.
A separate failed control capture shows the gateway timeout label. The
managed child at this checkpoint initialized session state before the
handshake (later [overlapped with startup](#r43-managed-gateway-startup--2026-12-21)), including
the queue used by Router reservation. Favorites, session maps and EPUB state
initialize on first access using the existing store locks. The count endpoint
uses the same lock as other favorite operations. Standalone `--serve` and the
Web desktop still initialize all stores at startup. Schema changes for each
store, including Router receipt and unread migrations, commit in a transaction.
The 15-second handshake limit, WAL durability settings and profile lock remain
unchanged. First use can still incur storage latency.

Single local samples on the external disk, timed from spawning a gateway to
an authenticated native preferences response, including tracing overhead

| Profile and condition | Earlier gateway | Current gateway | Sync calls before response |
| --- | ---: | ---: | ---: |
| Clean | 1,824 ms | 339 ms | 45 → 9 |
| One existing turn option | 1,699 ms | 334 ms | 44 → 9 |
| Same seed, 500 ms added to each sync | 23,779 ms | 4,833 ms | 44 → 9 |

The injected delay applied only to the traced child processes. It reproduces
a storage bottleneck without establishing the cause of every earlier timeout.
With the same delay on a virtual GNOME desktop the previous GTK pair showed
the timeout label. The current pair showed Connected at 8,906 ms and loaded
the session list. This observation includes GTK startup and AT-SPI polling.
The delay test used a wrapper around the packaged child. Ordinary tests
launched the unmodified sibling binary. Sustained host contention, hung
storage, a physical display and live provider accounts remain unqualified.

To repeat from the native worktree, run the first command on Ubuntu 26.04.
Add `--slow-disk` for an optional Linux strace check of the gateway handshake.
Only the normal startup check runs in the native CI workflow.

```sh
BUNDLE=/media/rui/studio-native-quality-build/r43-workspace
python3 scripts/smoke-gnome-gateway-startup.py "$BUNDLE/codex-thread-studio-gateway"
python3 scripts/smoke-gnome-navigation.py "$BUNDLE"
python3 scripts/smoke-gnome-navigation.py "$BUNDLE" --large-type
```

The startup fixture covers an empty profile, legacy turn options, eight
concurrent first requests per profile, denied anonymous access, independent
map and EPUB creation, saved state across restart and standalone Web server
initialization. The two navigation runs used a pointer click on a grouped row,
refocused the selected row in Attention and pressed Up to return to the first
session. Both verified the provider request and restored draft. The remaining
switches use the accessibility selection API. Both runs passed 26 assertions
and checked lock release twice. The six-cycle restart probe also passed.

The gateway test suite passed 283 tests with two ignored, including new
rollback checks for interrupted schema upgrades. Eight Router and supervision
suites passed, including concurrent writes during a 5,001-job search, restart
without replay and preservation of ownership. The final pair passed the
large-document, viewer, language, file, Git, recovery, comments, favorites,
map, table, SQL, jq, input method and display checks. Both real provider CLIs
used private model fixtures. The branch passed a Linux Tauri build check
with two warnings, frontend type checking and 753 tests. macOS and Windows
were not rerun. See [physical checks](gnome-native-desktop-check.md#physical-checks)
for outstanding manual validation.

## R4.3 release pair and exact search — 2026-12-19

This earlier checkpoint used the following Cargo release builds from the
independent native worktree. The 19 screenshots and 29 reports under
`review/optimized/` belong to this earlier pairing.

| Component | SHA-256 |
| --- | --- |
| GTK client | `2e7516a6c2da240297594b0c3b678ad5d8af69689168778d649c8a0b6c6764fa` |
| Gateway | `e7e5508103c40a4fc8e574a9ed3f9e642fc9c5d1b1d4c121bd21047e18deab03` |

- The right workspace keeps the mode selector separate from the action
  buttons so Undo and Redo cannot displace it. Narrow headers use the
  existing mode menu. HTML and structured file checks covered explicit save.
- A literal Markdown search result uses the SDK page and original table
  row, with bounds checks. Activating a match closes the outline, restores
  default columns and scrolls the matching row into view after allocation.
  That version could reset visibility choices and require horizontal
  scrolling. The [newer search flow](#r43-table-search-and-message-alignment--2026-12-19)
  supersedes this behavior. Regular line links retain section navigation. The
  LF and CRLF tests hid the second column, searched for text ending in a
  space, checked the visible match on body row 120 and verified line 128
  in Source. Changing the query drops stale results.
- A fast restart could encounter the previous gateway's profile lock.
  After GTK exits, wait for the protocol task and gateway cleanup before
  stopping the runtime. The wait has a ten-second deadline. Each of six
  consecutive exits allowed an immediate nonblocking lock acquisition.
  Normal and enlarged text runs each passed 26 navigation assertions and
  verified the lock after both initial exit and restart.

The Ubuntu 26.04.1 validation used isolated profiles and Wayland sessions.
Real GNOME Shell ran on virtual monitors. All eight mixed-scale samples
retained the draft and exact source. IBus and libpinyin used a real
candidate popup with injected input. Codex CLI 0.174.0 and OpenCode 1.18.31
used private model fixtures. Both accepted consecutive turns without Stop
and restored history without replay. No live account was exercised.

The release reader opened a private copy of a 15,393,870-byte report and
two generated 32 MiB tables. The largest initial Source window was 130,775
bytes. Peak RSS samples across this run were 390,044 KiB for GTK and 67,200
KiB for the gateway. No Web content process was observed during Markdown
reading. The reference report took 3.36 s to reach the initial Preview
check in one run. Outline observations of 6.7 to 7.1 s include opening the
panel, traversing the accessibility tree, keyboard navigation, activation,
waiting for the line and closing the panel. These are whole automation
durations. They cannot isolate pointer click latency.

The GTK test run passed 443 tests with four ignored. The optimized GTK
build emitted 179 warnings. Separate debug runs exercised inline and paged
math, pane drags, source selection, search and editing. The inline test
now respects the 35% chat minimum. The table followed 857, 419, 699 and 419
pixel pane allocations without changing the selection or column widths.
The package passed the 751-file manifest check and a separate installer
test after adding review evidence.

Regression scope for the independent branch on Linux

- Gateway tests passed 281 cases with two ignored. The vendored reader
  passed all 41 tests.
- A temporary copy matched all 1,418 current tracked and unignored source
  files present at verification time. With the existing GTK3 and WebKitGTK
  4.1 SDK, the default Tauri target passed
  `cargo check --locked --offline -p codex-thread-studio --bin codex-thread-studio`
  with two warnings. The branch lockfile installed with `npm ci --ignore-scripts`.
  Both `npm run typecheck` and `npm test` passed, including the generated
  asset check and 753 tests. This run did not exercise the Web Desktop GUI
  or build macOS and Windows targets. Earlier remote CI covers older commits.

Representative reruns from the native worktree use a disposable profile
created by each script. Set `REPORT` to a local Markdown report over 4 MiB.

```sh
BUNDLE=/media/rui/studio-native-quality-build/r43-workspace
python3 scripts/test-gnome-install.py "$BUNDLE"
python3 scripts/smoke-gnome-navigation.py "$BUNDLE"
python3 scripts/smoke-gnome-navigation.py "$BUNDLE" --large-type
python3 scripts/smoke-gnome-interface.py "$BUNDLE" --phase search
python3 scripts/smoke-gnome-release-large.py "$BUNDLE" --reference "$REPORT"
python3 scripts/smoke-gnome-release.py "$BUNDLE" --language --viewers
python3 scripts/smoke-gnome-release.py "$BUNDLE" --backends --git --all-diagrams --recovery --event-gap
```

Several cold runs during concurrent compilation and testing timed out at
initial connection or first Preview. Reruns passed with the same deadlines.
The gateway startup limit remains 15 seconds. Heavy disk contention is an
open risk. See [physical checks](gnome-native-desktop-check.md#physical-checks)
for login-session input, focus, actual mixed-DPI displays and live desktop
integration. Full workflow parity and consolidated user review remain open.

## R4.3 outline activation — 2026-12-19

The preceding outline build used
GTK release `ef895e9ee6ce097e17f513920c21a93477f35312780f67a3459dbfb84ad89612`
with the same development gateway as the comments build. The bundle contains
19 new screenshots and the matching reports in `review/outline/`.

The previous build moved the caret from the annotated paragraph when the
pointer entered the newly expanded outline. The list now navigates on GTK
activation. Opening the outline and hovering over Tasks preserved character
offset 40. Two explicit clicks on the same heading, with a caret move between
them, both reached Tasks. Reproduce with the interface fixture below.
The comments, real table jump, bilingual SQL and debug regression checks
below also passed on this revision. Live language switching and restart
preserved the comment text, localized location and unsent composer draft.
Keep physical desktop verification and consolidated user review open.

## R4.3 document comments and return navigation — 2026-12-19

The preceding build used
GTK release `b735b98f2fc70e62045501d5061f9284fef87bfdc3ef20623271b0de1691e84b`
with development gateway
`d98347b5ed71691070f8b42cb10722591d54b08bcbbd5f5f763abb277bb6644d`.
See `review/comments/` for 19 images, release and debug reports and hashes.

- In continuous Markdown Preview or Source, select text and choose Comment.
  Save, open its source, then click the highlighted text or press Enter with
  the caret inside. The Comments editor selects the saved note. Repeating
  a selection in the same mode reuses its entry. The location shows the
  relative path and line range. Hover for the full path and base revision.
  Closing a reopened panel returns to its parent viewer.
- The existing session store retains the anchor and note. The optional native
  range uses absolute UTF-8 bytes in Source and block-relative GTK characters
  in Preview. A worker verifies the quote against the current window. A changed
  revision invokes the existing relocation checks. An ambiguous legacy quote,
  a projection without literal text, an embedded object or a selection spanning
  windows can lack an inline mark. Use the Comments list for these cases.
  An overlapping click picks the shortest mark. Source and Preview have
  distinct coordinates.
- Reproduced an offscreen mark despite a correct caret after a diagram and
  table were allocated. The screenshot test now also checks glyph bounds.
  The bilingual test edits one of two identical Unicode selections, verifies
  its sibling and quote identity and retains the unsent composer draft.
- GTK unit tests passed 441 cases with four ignored. The private Ubuntu
  26.04.1 Wayland release tests covered pointer and keyboard reopening,
  English and Simplified Chinese, Markdown table SQL, filtering, sorting,
  paging, clipboard, column selection and wrapping. A private copy of
  the 15,393,870-byte report passed table navigation 339 → 340 → 339
  and return to the linking document. The package excludes the report
  and private screenshots. Debug checks separately covered save conflicts,
  chat comments, SQL result anchors and nested workspace navigation.
- Reproduce with `scripts/smoke-gnome-release-comments.py BUNDLE`,
  `scripts/smoke-gnome-interface.py BUNDLE --phase marks` and
  `scripts/smoke-gnome-reader-query-ui.py BUNDLE --sql --language zh-CN`
  using Python 3. The fixtures use isolated providers and virtual monitors.
  Physical IME, mixed-scale monitors and live account use remain open.

## R4.3 Markdown links, diagrams and source navigation — 2026-12-19

The [shared workspace launch command](#r43-shared-workspace--2026-12-19)
previously started GTK release
`7390c6d8fc98f788dd2125caaa56037283306b08a28315879058c2a9fc7c5f20`.
The updated development gateway is
`d98347b5ed71691070f8b42cb10722591d54b08bcbbd5f5f763abb277bb6644d`.
The workspace and Edit regression runs used the previous development gateway.
Each older section retains the hashes used for those runs. Review evidence for
this update is in `review/references/` inside the same bundle.

- Fenced SVG uses the existing native diagram controls and a bounded local
  rasterizer. Inline previews, zoom at 125%, fit and Source were exercised.
  A diagram is limited to 128 KiB of input, 16,384 opening angle brackets
  and 8 Mi pixels. External images are not fetched.
- Use the link menu with a secondary click, Menu or Shift+F10. Copying
  preserves the Markdown destination, including escapes, query and anchor.
  Links follow the system accent. High contrast keeps underlines and the
  normal text color. This run visually reviewed light and dark themes.
- For documents up to 200 lines and 128 KiB, Source now requests the complete
  window from line 1 and restores the requested line. A failed full-window
  request can retry once at the target. Larger sources retain bounded windows.
  The previous implementation could hide the start of a short document.

The Markdown model passed 101 tests. GTK passed 436 with four ignored.
The gateway passed 281 tests with two ignored. The release interface run on
a private GNOME Wayland desktop captured 17 images.
It checked two distinct link destinations using clipboard contents, the
unchanged preview caret, exact Source contents and the line 5 caret. Shell
capture could not reliably capture the menu during the popup grab. The test
checks the accessible menu and invokes the copy action. The pointer approaches
from the lower right to avoid the shell corner. The 51-row test measured a
34×34 button at (1361, 429) on the first and last pages, after returning and
after a typed jump. Entering page 9 of 2 restored page 1. A separate run at
20px UI and 24px content checked 26 navigation assertions and recorded nine
screenshots under `large-type/`. The offline math worker passed light/dark, inline and display, resource and malformed-input
checks. Full document formula layout still needs comparison.

The development client
`8de8689f5ef9776870f28139c0cceba004e2544eca5f3efd20616f136041f562`
passed continuous workspace navigation and Edit search. On the 4,207,444-byte
fixture, one search took 231 ms with a maximum 10 ms heartbeat gap. The
workspace run measured an 85 ms maximum gap while opening documents. These
observations describe individual runs on virtual displays.

### Oversized Markdown rows on the GTK gateway

The private copy of `tests.review.md` was 15,393,870 bytes with six rows
over 128 KiB at lines 1810–1815. Both the previous Studio gateway and the M4
SDK rejected the whole file. Only the Studio native index worker now allows
a table fragment up to the existing four-window source limit of 512 KiB.
Header, ordinary block, web HTML, event and total cache limits still apply.
Internal SQL ingestion and search can read the larger cache records.
Source-based table paging will request a single row where needed. A wider
row or excessive event count still fails explicitly.

The table pager groups both arrows with the editable page number and total.
Enter commits a valid jump using the current page capacity. Invalid input or
leaving the field restores the last confirmed page. Single-page tables omit
the pager. Line links still prefer the nearest section heading. In the test
document the link for line 1812 therefore opens the section at line 1468.
The original test mistakenly paged the preceding table and expected a close
action in a linked child. The corrected test scopes controls to the 348-row
table, checks page 339 (V339), advances to 340 and returns to 339. Back
returns to the linking document before closing the pane.

The new gateway indexed 779 fragments in 965 ms. Open through API readiness
took 1,119 ms on one run. The largest fragment was 221,825 bytes including
its newline. It matched the original byte range through both table and
fragment requests. The private Wayland run opened Preview and Contents,
checked the Source prefix, returned to Preview, closed the document and
retained a typed draft. It did not exercise every row in the visual table.
The bundle omits the user's document and its screenshots. All 41 vendored
reader unit tests passed, including the long-row test, ordinary block limit,
HTML limit and search mapping.

See the [GTK SDK review](design/gnome/marknoria-sdk-review.md) for the
separate consumer check. The test package retains Studio's native reader.

## R4.3 shared workspace — 2026-12-19

The user authorized continuous development and a consolidated review. The
previous rejection remains recorded above. This independent build is based on
native `9b8a1ba` with local changes, selectively following Web Desktop through
`7f8241e`. Main is unchanged. Launch directly on Ubuntu 26.04 GNOME Wayland.

```sh
cd /media/rui/studio-native-quality-build/r43-workspace
sha256sum --quiet --strict --check SHA256SUMS
GDK_BACKEND=wayland ./codex-thread-studio-gnome
```

At this checkpoint the GTK4/libadwaita client used Cargo's release profile.
The gateway reused
the checkpoint 2 dev build with debug symbols disabled. The optional browser,
HTML and EPUB surfaces still use WebKitGTK. The app shell, conversation and
Markdown controls are native. The normal launcher shares Studio's profile.
Testing used private profiles, local provider fixtures and owned Wayland
compositors. The tests did not send real prompts or install into the login
profile.

| Component | SHA-256 |
| --- | --- |
| GTK release | `73ffe5c100573210b3d97fb8015734a4ee7dc1a196c62f9bfd012cf37ff51cbd` |
| Gateway | `d911547085fbf9d2ecb10ad5a130731f63810220fd0b25bfbcdb50eac1725abf` |
| GTK dev for instrumented checks | `8de60260b68499a3a8fb25ce450fc310b163ed0a9dcc1c10e4f91f5736376e05` |

### Workspace behavior

- The conversation and composer stay visible. The session list collapses for
  split reading on smaller windows. Tools share a single right pane. Its
  initial target is 44% of the available area. The requested width survives
  switches, subject to a 65% limit and the controls' measured minimums.
- The header uses a shared title line and path. Mode and tool groups collapse
  as complete groups. Spare width returns to the identity. The host supplies
  the panel close or back action and one set of window controls. The document
  outline uses the body height, leaving the header and footer accessible.
- Documents reached through Markdown links retain at most four visits. Each
  saves root, path, revision, mode and line. Reopening checks the revision
  before restoring position. A new host open, close or session change clears
  this history. Document Compare remains excluded. Git history/diff remains.
- Favorites and Comments reuse the right pane, existing storage, source
  anchors and confirmation flows. In a narrow pane, Favorites navigates
  between a full list and one detail page. Comments provides an empty-state
  guide and keeps additional instructions accessible after removal.
- PDF, image and spreadsheet controls share the first row. Table settings
  holds the worksheet or delimiter selector. Data and SQL share the mode
  control. Chart, copy and wrap stay grouped. File browsing shows the root
  path beneath its name.

### Reproduction and limits

The GTK library passed 432 unit tests with four ignored. The build reports
existing warning categories including deprecated dialogs. The first release
link was interrupted. Retrying with `-j 2` produced the binary above.
The private test packages used the existing gateway and bundled diagram
engines. The Mermaid worker and 421 manifest files were checked.

The instrumented workspace fixture used `--continuous`, a 70-row table,
Markdown links, a patch, CSV, image, PDF and EPUB. It checked a 150px pointer
drag, tool switching, parent return, stale and cancelled transfers, and an
unsent Unicode draft. On the 1600px virtual display the initial divider was
at 895px with a 1px separator. The fixture waits for sidebar expansion before
hiding it. Earlier runs had sampled the previous allocation. The reader API
fixture read a bounded six-page prefix of 17,646 bytes from a 33,554,459-byte
table. This measures gateway work only.

The prior floating-dialog locators for Comments and Favorites no longer fit
the shared workspace. The tests now scope actions to visible panel ancestors.
A GTK focus-out warning during favorite saves led to keeping focused text
fields read-only during writes. Capture tests exercise the continuous text
view as well as individual labels. At 200% scale the diagram's Source button
can coexist with a collapsed reading-mode menu. The monitor fixture explicitly
chooses the mode control and checks the resulting source bytes.

The packaged client passed all six private Wayland suites. Desktop activation
covered four dual-monitor configurations at 100%, 125%, 150% and 200%.
All eight samples retained the draft and split view and returned the exact
source. Interface review captured 14 images. The document paging button held
the same 34×34 allocation at (1361, 429) on the first and last pages and on
return. Navigation passed 26 assertions and chat tables passed eight checks.
Comments and Favorites passed in English and Simplified Chinese.

The package includes screenshots and reports under `review/release/`.
Instrumented workspace navigation, document loading, edit/find, annotations,
chat comments, PDF, image and spreadsheet results are under `review/dev/`.
Those checks used a development client. `review/build.json` records binary
hashes, profiles and hashes of modified native sources and test scripts.

Physical keyboard and pointer, IME composition, physical mixed-DPI monitors,
live account operations and full parity of all viewer and provider workflows
still require validation. The separate MarkNoria native widget delivery,
full formula layout comparison and shared table search fixtures remain
independent follow-ups. The comments update above covers literal Markdown
marks and installed SQL controls. The update above
covers fenced SVG, link copying and short Source navigation.

## R4.3 checkpoint 2 — 2026-12-19

The user approved checkpoint 1 and authorized the R4.3 sidebar and central
conversation. The user subsequently requested continuous implementation and
a combined review. The independent native branch still
uses GTK4/libadwaita and the existing Rust gateway. Main remains Web Desktop.

- Codex and OpenCode supply independent catalog pages to the same project
  list. The process-local Attention workset, pins, history and drafts use the
  backend and thread identity. A catalog read does not resume the listed
  sessions. Custom provider commands remain on demand. Use Session views
  to connect one in the background, or select one in New session.
- The header shares measured first-line heights with the sidebar. Its eight
  tools reuse the Web Studio icon paths. The transcript keeps virtualized
  blocks, aligned question and response text, per-item activity disclosures,
  and copy, favorite and turn-specific fork actions on standard replies.
  This checkpoint predates [multi-item summaries](#r43-turn-activity--2026-12-19). Router sources and truncated outputs retain
  their specialized controls.
- The review build lives in `/media/rui/studio-native-quality-build/r43`.
  Run `GDK_BACKEND=wayland ./codex-thread-studio-gnome` from that directory.
  GTK and gateway use dev profiles. Check `review/SHA256SUMS` from the
  package root. The previous test build remains available separately.

### Validation on Ubuntu 26.04.1

Private GNOME Wayland sessions used test accounts and local providers.
The GTK library passed 430 tests with four ignored. Release cargo check,
the localization check and diff whitespace checks passed. Compiler warnings
remain. See the package's `review/` folder for screenshots and reports.

- Navigation passed 26 checks in each of the default and high-contrast
  20px UI / 24px content profiles. Both exercised matching thread IDs across
  providers, independent drafts, a rejected fixture fork with the expected
  turn ID, new-session cancellation, sidebar restoration, disclosure and restart.
- The interface fixture covered focus, theme changes, keyboard selection
  and split reading. All eight table checks passed. At enlarged type the
  marker beside a heading can still sit high relative to the first line.
- Both providers passed activity inspection. Connection diagnostics verified
  the configured command canary never ran. An independent configuration test
  exercised explicit background connection and selection after restart.
  Recovery and the 55-record Router archive regression also passed.
- Of 20,000 history items the fixture initially loaded 120, with the first
  body mapped after 730 ms and a maximum initial heartbeat gap of 486 ms.
  Cold-start responsiveness still needs work.

Physical input, IME, fractional scaling, real credentials, live provider
fork semantics and a cold Create on a custom provider require manual validation.
The next checkpoint covers the shared right workspace and document navigation.

## Main sync checkpoint 1 — 2026-12-18

Baseline: native `9b8a1ba`, local main `7f8241e` including upstream
`015a585`. This is a selective port. The native gateway still supplies the
GTK reader. Replacing it with a Web-only SDK would break native consumers.

| Workflow | Scope of this checkpoint |
| --- | --- |
| Cold resume | Reuse the gateway transport fixes from `f23fd81` and native bounded hydration. Correct the initial scroll after virtual rows acquire their measured heights. |
| Session settings | Show the observed App Server Fast/priority tier by backend and thread, including live changes. Only user overrides are persisted. Drop the obsolete release action. |
| Blocked deletion | Show the error and copyable IDs. Look up dependent sessions without resuming or deleting any of them. Treat incomplete results as partial. |
| Router archive | Report unavailable history on the affected record. Coalesce identical in-flight reads and retry from that record without dispatching or changing saved delivery status. |
| Presentation | Apply the shared interaction guidelines, simplify the new-session control and selected title, and share table typography and keyboard behavior across chat and the reader. |

The local Wayland review build lives in
`/media/rui/studio-native-quality-build/dec18-smoke`. Its `review/` directory
holds the PNGs, fixture reports and `SHA256SUMS`. GTK uses the dev profile
and the gateway uses dev with debug symbols disabled. The fixtures ran on
private Wayland displays with test providers. No physical desktop or live
account was used.

- GTK library and gateway tests passed (427 and 281, with 4 and 2 ignored).
- Navigation passed 18 checks each at default and high-contrast 20px UI /
  24px content settings. The 552px split-table fixture caught a 380px label
  in a 276px column. Its corrected allocation is 255px. The eight table checks
  include horizontal bounds and stable paging. The interface fixture verified
  keyboard selection, caret, theme changes and the Git Review entry.
- Router tested 55 saved records, a missing preview and a manual retry.
  The document fixture checked a bounded prefix on a 32 MiB table and the
  read-only guard. The 20,000-item history initially loaded 120 items.
  The first mapped body took 645ms and the initial maximum heartbeat gap
  was 485ms. This remains a responsiveness concern in the dev build.

**Checkpoint 1 approved.** The unified catalog and central conversation are
covered by checkpoint 2. The workspace checkpoint covers four Markdown visits.
The later workspace checks cover inline comment editing, navigation and
search in wide tables, and the SQL controls. The [turn activity checkpoint](#r43-turn-activity--2026-12-19)
records the SQL comment compatibility boundary.
Windows/WSL and macOS-specific changes are outside this Linux checkpoint.
The Web reader maintenance plan does not certify the native GTK SDK.

## Navigation milestone review — 2026-11-06

This historical review used per-milestone stops. The user replaced that
process with continuous development on 2026-12-19.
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
The later R4.3 checkpoint above supersedes the navigation-only inventory.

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
preservation and Stop cleanup retain all assertions. The retired session release workflow was tested in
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

The standalone Markdown Compare experiment from November 6 has been
retired per the [Studio reader scope](../AGENTS.md). Git Review still owns
repository history and diffs.

## Implemented application areas

| Area | Native implementation and existing evidence |
| --- | --- |
| Shell and conversations | GTK4/libadwaita navigation, virtualized transcripts, composer, search, history, lifecycle/reconnect recovery, background status and notifications. Private Wayland fixtures and installed workflow/recovery checks cover these paths. |
| Providers and session tools | Codex-compatible instances and OpenCode, models/effort/Fast, permissions/agent input, commands/skills/MCP/subagents, attachments, queues, Router, Session Map and latest-turn Resources with filters, source occurrences and shared favorites. Fake providers verify request identities and mutation/cleanup behavior without touching real sessions. |
| Markdown | Default continuous native text Preview, Rust indexing, bounded Preview/Source/Edit, outline/search, tables with column controls, paging and read-only SQL queries, explicit/page-change saves, conflicts and undo/redo. Real report copies and generated 32 MiB tables exercise source/context preservation. |
| Rich content | Native images and bounded animation, Mermaid/PlantUML/D2 and math, original-image Save, PDF, tabular SQL/charts. EPUB XHTML, passive local HTML and website content use isolated, lazily created GTK4 WebKit surfaces with native application controls. Rendering limits remain documented. |
| Structured files | Rust token formatting for JSON variants, XML and assignment files; YAML indentation is preserved. Native paged Preview/Source/Edit, display search, original-source comment mapping, explicit/page-change save and native syntax admission. JSON jq filters, slurp and paged read-only output reuse the shared Rust query service. |
| Workspace | Native Files, watches/shared roots, VTE terminal, Git status/staging/history and line-numbered diffs, exclusive panels and parent-view navigation. Private repositories/files/PTYs and installed controls have acceptance coverage. |
| Saved user data | Existing Favorites, comments, pins, session options, queues and settings retain their shared stores. Native capture/source verification, conflict guards, explicit save, exports and restart behavior have focused fixtures. |
| Settings | Localized comment templates, native appearance, language, environment/secrets/network/cache, connections/backend configuration, Router, shared folders, session visibility, notifications, browser and translation settings. Exact editable/model values remain literal. |
| Desktop and distribution | Wayland launcher and real installed cold D-Bus activation/Open, file-open/save portal lifecycles, packaged sibling gateway, verified Mermaid worker and optional diagram/PDF runtimes with notices. Existing Tauri and server entry points remain available. |

These rows summarize implemented areas, not a claim that every interaction or
format has reached complete parity. Exact test scope and preserved failures are
in the validation record.

## Current review and remaining validation

The following inventory was recorded at the integration of `c73fdf4`.
For the current local changes and their test scope see the
[Cold document open](#r43-cold-document-open--2026-12-20),
[First draft](#r43-first-draft--2026-12-20),
[Chat code layout](#r43-chat-code-layout--2026-12-20),
[Code inset](#r43-code-inset--2026-12-20),
[Table viewport](#r43-table-viewport--2026-12-20),
[Replacing an opening document](#r43-replacing-an-opening-document--2026-12-20),
[Font roles](#r43-font-roles--2026-12-20),
[Outline tree](#r43-outline-tree--2026-12-20),
[Reader keyboard](#r43-reader-keyboard--2026-12-20),
[Markdown snapshots](#r43-markdown-snapshots--2026-12-20),
[PDF find](#r43-pdf-find--2026-12-20),
[Conversation find](#r43-conversation-find--2026-12-20),
[Chinese input](#r43-chinese-input--2026-12-20),
[Offline startup](#r43-offline-startup--2026-12-20),
[Stop and Steer recovery](#r43-stop-and-steer-recovery--2026-12-20),
[File chooser selection](#r43-file-chooser-selection--2026-12-20),
[Reader accessibility and scaling](#r43-reader-accessibility-and-scaling--2026-12-20),
[Markdown source position](#r43-markdown-source-position--2026-12-20),
[Independent build](#r43-independent-build--2026-12-20),
[Workspace focus](#r43-workspace-focus--2026-12-20),
[Draft caret](#r43-draft-caret--2026-12-20),
[Typing during streaming](#r43-typing-during-streaming--2026-12-20),
[Chat return](#r43-chat-return--2026-12-20),
[Initial input](#r43-initial-input--2026-12-20),
[Raster and EPUB](#r43-raster-and-epub--2026-12-20),
[Image visit](#r43-image-visit--2026-12-20),
[HTML visit](#r43-html-visit--2026-12-20),
[Source header](#r43-source-header--2026-12-20),
[Source visit](#r43-source-visit--2026-12-20),
[EPUB visit](#r43-epub-visit--2026-12-20),
[PDF visit](#r43-pdf-visit--2026-12-20),
[Git visit](#r43-git-visit--2026-12-20),
[tabular visit](#r43-tabular-visit--2026-12-20),
[favorites scope](#r43-favorites-scope--2026-12-20),
[reader navigation](#r43-reader-navigation--2026-12-20),
[file tree](#r43-file-tree--2026-12-20),
[session workspace](#r43-session-workspace--2026-12-20),
[composer keyboard](#r43-composer-keyboard--2026-12-20),
[composer feedback](#r43-composer-feedback--2026-12-20),
[cross-page search](#r43-cross-page-search--2026-12-20),
[turn ordering](#r43-turn-ordering--2026-12-20),
[compact reading modes](#r43-compact-reading-modes--2026-12-20),
[reader column selection](#r43-reader-column-selection--2026-12-20),
[chat and Router labels](#r43-chat-and-router-labels--2026-12-20),
[Router reply navigation](#r43-router-reply-navigation--2026-12-20),
[chart controls and export](#r43-chart-controls-and-export--2026-12-20),
[inline table charts](#r43-inline-table-charts--2026-12-20),
[long cell search](#r43-long-cell-search--2026-12-20),
[settings and templates](#r43-settings-and-comment-templates--2026-12-20),
[Files and Terminal](#r43-files-and-terminal--2026-12-20),
[Git Review](#r43-git-review--2026-12-20),
[Session Map](#r43-session-map--2026-12-20),
[session pagination](#r43-session-pagination--2026-12-20),
[multiline table cells](#r43-multiline-table-cells--2026-12-20),
[workspace status](#r43-workspace-status--2026-12-20),
[archived sessions](#r43-archived-sessions--2026-12-20),
[workspace and downloads](#r43-browser-downloads--2026-12-20),
[reader position](#r43-reader-position--2026-12-20),
[reader navigation](#r43-reader-links--2026-12-19),
[R4.3 workspace checks](#r43-table-search-and-message-alignment--2026-12-19)
and [startup checks](#r43-managed-startup-and-sidebar-input--2026-12-19).
Session release was subsequently retired. Markdown-table SQL,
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
2. [Draft PR #50](https://github.com/messon007/codex-thread-studio/pull/50)
   closed without merging on 2026-11-06. Historical inputs at `4788ce3` passed the
   three-platform CI and complete Native GNOME push workflow, including the
   fresh independent runtime job. The [remote qualification](#remote-qualification-of-4788ce3)
   identifies exact runs and scope. The December application and packaging
   changes still need fresh remote checks.
3. Physical GNOME pointer interaction, input-method/device combinations beyond
   the real IBus pinyin check below, physical Orca use beyond the automated
   composer, menu and Markdown checks above, physical display/GPU behavior beyond the virtual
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
integration, including native query and the since-retired session-release controls. Older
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
bounded AT-SPI client. This historical run used Orca and the Speech Dispatcher
generic module with `/usr/bin/true`. The [current harness](#r43-desktop-integration--2026-12-19)
uses eSpeak NG and the ALSA null device.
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
