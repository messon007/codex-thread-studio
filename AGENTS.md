# Project guidance

## Interaction and interface design

- Before designing or changing UI, read [the interaction and interface guidelines](docs/design/interaction-guidelines.md) and [the typography standard](docs/typography.md). These record project-wide user preferences, not just Agent Teams conventions.
- Design the user journey before controls. Preserve the central chat and reuse the shared right workspace, existing components, icons, typography and interaction patterns. Prefer compact, aligned tables for comparable objects; make common actions direct and keep low-frequency actions in established menus.
- Preserve drafts, reading position, focus and shared workspace width across relevant transitions. Accurate status and responsive interaction are part of UI correctness.
- For substantial new or redesigned interactions, present a representative design/prototype for user review before implementation unless already approved in the current task. Validate the rendered result and actual journeys; source checks alone cannot establish visual quality.
- Keep durable design decisions in the guidelines and scoped feature documents. Update superseded decisions rather than accumulating contradictory rules; do not generalize a feature-specific removal into a project-wide ban.

## Performance work

- Prefer the Rust backend for computation that does not require browser APIs. Evaluate backend placement first for parsing, indexing, search, transformations, and shared caches; use bounded CPU parallelism and SIMD-capable libraries where measurements justify them.
- Keep browser-dependent DOM construction, layout measurement, painting, selection, and interaction in the frontend, and minimize the work required there.
- Evaluate reusable, high-performance libraries and general optimization mechanisms before writing project-specific replacements. This includes Markdown and diagram engines as well as frontend DOM and rendering techniques.
- Measure end-to-end latency, main-thread responsiveness, memory, and transport/serialization costs. Preserve rendering compatibility, source anchors, and security boundaries.
- Follow the detailed [optimization principles](docs/performance-optimization.md#optimization-principles).

## Shared document maintenance

- MarkNoria is the primary maintenance source for shared Web desktop document/reader capabilities; Studio owns AI/workspace integration and host authorization. Track the Web/browser/WebView reader and its actual Rust dependencies only; exclude platform-native desktop UI/FFI and the parallel Studio native branch. Follow [the maintenance and sync plan](docs/marknoria-maintenance.md).
- Studio explicitly excludes MarkNoria’s standalone side-by-side document comparison (Compare), as requested by the user. Do not treat it as a parity gap or request an upstream embedding API for Studio; existing Git Review/diff remains in scope.
- Reuse verified, fixed-version upstream library/component deliveries. Do not infer compatibility from matching feature names or a closed issue; preserve source mappings, resource budgets, platform support and independent builds.
- Use the union of both Web readers' generic capabilities: upstream Studio-only reading features, follow upstream improvements, and converge shared behavior/defaults with common fixtures. Do not waive reader differences merely as product differences. Keep AI and host-specific behavior in adapters. A necessary urgent generic fix may land locally with tests, an upstream issue and a recorded patch-removal condition; return it upstream and remove the temporary patch when adopted.
- Ordinary builds and public PR CI must not depend on private MarkNoria credentials or a sibling checkout's sources, build assets, caches or runtime. Do not change another session's development worktree to synchronize shared code.

## Native GNOME design and acceptance

These instructions apply to the independent `feat/ubuntu-26-04-gnome-native`
version targeting Ubuntu 26.04 GNOME/Wayland. Main remains Web Desktop; do not
merge native UI into main. Preserve the reusable Rust services, stores and
security boundaries. Visual simplification must not silently remove existing
product capabilities. The design research baseline below was reviewed on
2026-11-09; check component availability against the supported GTK/libadwaita
versions before adopting newer examples.

### Design baseline

Use the [GNOME Human Interface Guidelines](https://developer.gnome.org/hig/)
and Adwaita as the primary design language. Distinguish official recommendations
from Studio-specific decisions; a widget being native does not make its
composition well designed.

- **Hierarchy and disclosure:** make conversation content the primary reading
  surface. Keep frequent actions close at hand and move secondary actions into
  contextual menus/details. Do not give every message, tool event and action an
  equally prominent header. Preserve discoverable errors, approvals and running
  state. See [Design Principles](https://developer.gnome.org/hig/principles.html).
- **Header bars:** use a small set of contextual controls arranged at the start,
  center and end, with room to drag the window and tooltips for primary controls.
  Prefer the standard flat appearance. The HIG generally advises against
  suggested/destructive-action and linked button styles in primary window header
  bars. Do not turn New session into a large competing accent block simply to
  make it visible. See [Header Bars](https://developer.gnome.org/hig/patterns/containers/header-bars.html).
- **Typography:** use system fonts and standard semantic styles; minimize font
  sizes and weights. Reserve heading emphasis for actual hierarchy, and caption
  styling for secondary information. Avoid bold styling on every session row,
  role label and toolbar control. Preserve font scaling, Chinese text and long
  names; do not hard-code tiny pixel sizes to fit controls. These UI conventions
  must not flatten the headings or formatting of user Markdown.
  See [Typography](https://developer.gnome.org/hig/guidelines/typography.html).
- **Navigation:** keep session names easy to scan; use compact secondary project
  context and separate status cues. Apply consistent row/group spacing rather
  than large gaps between sparse groups. Controls affecting the list belong
  above it. Preserve backend-qualified identity, loaded-workset membership,
  selection and drafts. See [Sidebars](https://developer.gnome.org/hig/patterns/nav/sidebars.html).
- **Layout:** align related text, tables and controls to shared gutters. Use a
  consistent spacing scale and control sizing, with restrained borders/shadows.
  Reserve space for content; do not use cards or permanently visible action rows
  around every fragment. Navigation and auxiliary document/tool panes have
  different roles. At narrow widths, adapt or collapse panes instead of clipping
  controls or shrinking text. See [Utility Panes](https://developer.gnome.org/hig/patterns/containers/utility-panes.html)
  and [Scaling & Adaptiveness](https://developer.gnome.org/hig/guidelines/adaptive.html).
- **Styling:** minimize custom CSS and reuse supported libadwaita style classes
  and semantic color variables. Respect system accent, light/dark preference,
  high contrast and native focus indicators. Accent color alone must not carry
  state; changing orange to another color is not a hierarchy repair.
  See [UI Styling](https://developer.gnome.org/hig/guidelines/ui-styling.html)
  and [libadwaita style classes](https://gnome.pages.gitlab.gnome.org/libadwaita/doc/1-latest/style-classes.html).

The density, spacing and conversation composition choices above are Studio
requirements informed by the HIG, not claims that GNOME prescribes one exact
chat layout. Use these applications as references for specific workflows rather
than copying unrelated features: [Fractal](https://flathub.org/en/apps/org.gnome.Fractal)
for conversations; [Papers](https://apps.gnome.org/Papers/) for document navigation
and tools; [Apostrophe](https://apps.gnome.org/Apostrophe/) for Markdown reading and
writing; [Text Editor](https://apps.gnome.org/TextEditor/) for a restrained editor
shell. Inspect their screenshots or actual interfaces before claiming visual
parity. The existing Web Studio remains the reference for product behavior.

### Design and inspection tools

Use the [official GNOME tools and resources](https://developer.gnome.org/hig/resources.html):

| Tool | Purpose in design and acceptance |
| --- | --- |
| Adwaita Demo (`adwaita-1-demo` where packaged) | Compare actual standard controls, navigation and adaptive behavior with our composition. Prefer a version matching the target runtime. |
| Typography | Choose and compare standard text styles; verify a small, readable UI hierarchy. |
| Icon Library / Symbolic Preview | Select consistent symbolic icons and inspect custom icons instead of mixing arbitrary symbols. |
| GTK Inspector | Inspect widget hierarchy, allocations, CSS, focus and accessibility; test high-contrast rendering. |
| Official SVG app mockup template | Produce complete layout proposals before implementing another visual redesign; check that older examples still follow current HIG. |
| Owned GNOME Wayland session + AT-SPI | Exercise the actual release application with private fixtures, inspect geometry/state and capture real screenshots. This does not establish physical-input usability by itself. |

### Review sequence and acceptance

- The coordinator owns complex design, architecture, implementation and visual
  acceptance. Under the user's requested model split, Astra directs this work;
  `gpt-6.1-sol` receives only explicit, small edits or test matrices with a fixed
  write scope. Review its changes; do not delegate open-ended design decisions
  or final usability acceptance to it.
- Before the next substantial visual implementation, present complete proposals
  for ordinary chat, chat beside a document, and dark mode. Use realistic long
  and Chinese session names, multiple projects, multi-turn messages, tool
  activity/errors, code and tables. Empty placeholder screens are insufficient.
  Obtain the user's design review before implementing that redesign.
- Validate the actual built UI at normal/narrow/wide window sizes, light/dark,
  larger text and high contrast. Inspect hierarchy, alignment, wrapping,
  clipping, control consistency, focus visibility and unnecessary empty space.
  Verify mouse selection, keyboard navigation, scrolling, resizing and focus
  return; filtering/switching/panel changes must preserve the proper draft and
  source position. Test changed workflows with representative data.
- Reuse `scripts/smoke-gnome-interface.py`, `scripts/smoke-gnome-navigation.py`
  and `scripts/smoke-gnome-chat-tables.py`, with
  `scripts/test-support/private_wayland.py` and `native_accessibility.py`.
  Run GUI fixtures sequentially, separate from compilation, on their owned
  Wayland display and private profiles. Do not operate the user's real desktop
  or send model turns merely to validate a layout. Example scoped commands:

  ```sh
  STUDIO_REVIEW_BUNDLE=/path/to/review-bundle
  python3 scripts/smoke-gnome-interface.py "$STUDIO_REVIEW_BUNDLE" --output /tmp/studio-native-quality --phase review
  python3 scripts/smoke-gnome-navigation.py "$STUDIO_REVIEW_BUNDLE" --output /tmp/studio-native-quality
  python3 scripts/smoke-gnome-chat-tables.py "$STUDIO_REVIEW_BUNDLE" --output /tmp/studio-native-quality
  ```

- The coordinator must inspect actual screenshots and interactions. Compilation,
  unit tests, rectangle checks and AT-SPI state assertions are separate evidence,
  not substitutes for visual quality or ordinary input. In grouped lists, do not
  confuse accessible header/child indices with model row positions. Preserve
  failed input attempts and disclose unresolved defects or automation limits;
  changing a fixture to pass does not qualify the input path it no longer tests.
- Record the exact commit/binary, build profile, fixture inputs, screenshots,
  checks and limitations. Keep one evolving review bundle/cache rather than
  proliferating candidate builds. Consult [current acceptance status](docs/gnome-native-status.md)
  and the [acceptance record](docs/gnome-native-acceptance.md); historical green
  results do not prove that a later build or the whole application is accepted.
- The user authorized continuous implementation against R4.3 on 2026-12-19,
  with a combined user review later. Keep milestone evidence, launch paths and
  limitations separately identifiable. Do not treat continuation as acceptance
  or merge native work into main. Stop if the user requests a pause.


### Web Desktop behavior is the redesign baseline

The user's R3 design correction is binding: native styling is not authorization
to redesign the product's information architecture. Compare every proposed page
with the current Web Desktop HTML/controllers, not only the old native inventory.
Use the [R4.3 rules](docs/design/gnome/2026-11-09-r4/visual-rules.md)
and [workflow checks](docs/gnome-native-desktop-check.md). The machine-local
design set under `docs/design/gnome/2026-11-09-r4/` contains private project
examples. Keep those SVGs and their per-page catalog out of public commits.

- Keep the mixed-backend session list. Each row shows its backend tag (CX/OC or
  registered instance), project path and status; Router also shows RT. Do not add
  a global Codex mode selector above the list.
- The middle workspace remains the conversation and composer. Documents,
  Source/Edit, tables, files, terminal, Git, favorites, resources,
  comments, maps and browser belong to the right workspace. Do not replace the
  middle with a reader, even for large files or narrow windows.
- Preserve the original toolbar/menu entry points, per-session vs global vs
  project scopes, Continue/Send semantics, keyboard behavior and save/cancel
  contracts. Distinguish Session Map from Thread Router. Identify native-only
  extensions explicitly; they do not override these structural constraints.
- Audit every page, including dialogs and error states. R2 is superseded as an
  implementation reference. R4.3 is the authorized implementation baseline;
  implementation may continue through all stages pending consolidated user review.


### R4: original icons, shared workspace and reader boundaries

The seven user corrections are binding. See [R4.3](docs/design/gnome/2026-11-09-r4/visual-rules.md)
and [SDK integration boundaries](docs/design/gnome/2026-11-09-r4/integration.md).
R3 is superseded. Use R4.3 for implementation and retain evidence for final review.

- Reuse the Web toolbar SVG geometry/order. User question chevron, assistant
  hollow circle, Working spinner and Worked check align on one message track.
  Keep the activity disclosure arrow in the rightmost summary column; rotate
  only for expanded details. Keep message actions copy/favorite/fork.
- Studio excludes standalone document Compare. Remove its design/entry points;
  preserve existing Git Review/diff. Do not reclassify Compare as a parity gap.
- Prefer the fixed public MarkNoria SDK and its Rust reader contracts. The
  Web snapshot has Web/iframe components and toolkit-free Rust. Evaluate
  the separate [GTK delivery](docs/design/gnome/marknoria-sdk-review.md)
  with its matching worker. Verify long table rows and binding compatibility
  before adopting a package. The user selected GTK widgets from MarkNoria’s
  native branch (currently `native-desktop`), tracked by
  [MarkNoria #36](https://github.com/messon007/marknoria/issues/36). Extract and
  validate existing native modules first; Studio consumes the delivered public
  widget API through a thin adapter. Do not substitute a WebView reader.
- Host overrides own authorization, shell controls, settings, links and AI
  comments. Reuse generic reader/table behavior and source anchors. Do not fork
  SDK internals, inspect private child DOM or inject CSS to simulate public APIs.
  Missing generic hooks need a fixed upstream delivery and common fixtures.
- Table menus follow the SDK: paging/page input/columns and capability-gated
  SQL/chart; column search, select all, clear, draft selection, apply and width
  reset. Do not invent a second bottom pager or mix CSV toolbar with Markdown
  table controls. Keep the original lightweight chat-table behavior.
- Session Map follows the original goal/tree/current item/actions/progress/sync
  revision model, distinct from Thread Router. Do not substitute a routing diagram.
- All right tools share one workspace header, one panel close, body, optional
  tool actions and one footer. Item removal and popup dismissal are distinct;
  system window decorations do not become duplicate panel close buttons.
- Sidebar collapse preserves selection/scroll and leaves a restore control.
  Chat remains central; the chat/right divider resizes within the original
  bounds (default right 44%, maximum 65% of available width). Preserve reader
  anchors, table page, drafts and tool state during resize/tool changes.
- Validate all design pages with the SVG gallery, exact-icon/unique-header/
  source-link/bounds checks, and raster inspection at actual size. These checks
  are not GTK/Wayland usability, performance or accessibility acceptance.
  Keep these checks for consolidated review.


### R4.1: compact first-row reader controls and GTK SDK request

- Reader tools must stay in the first header row beside the document identity,
  including Source/Edit, dark theme, narrow panes and other reader formats.
  Reserve action width and ellipsize title/path; use compact/overflow controls
  at narrower sizes, never a second toolbar row. Keep one close and one footer.
- Session More menus should size to content, with modest consistent padding,
  rather than wide fixed empty panels. The current design uses 228px instead
  of 356px; this is a design measurement, not a hardcoded localized UI width.
- MarkNoria #36 records future reusable GTK4/libadwaita widgets on its native
  development line, including host overrides, public contracts, fixed independent
  delivery and true Wayland/large-document acceptance.
  Verify each SDK delivery before adopting it. Keep Web SDK maintenance and native delivery scopes separate.
- The R4 directory now contains the R4.1 update. Inspect reader controls at full
  size and validate that old second-row controls were actually removed, including
  Source/Edit templates, rather than merely covered in the SVG.


### R4.2: shared alignment and full-height outline

- User and assistant message text must share the same left edge, including wrapped
  lines. Bubble padding must not introduce a second text indent. Keep leading
  message markers on their shared track.
- The chat header backend badge is top-aligned with the session title, not
  vertically centered across the title/path pair. Apply to collapsed and resized
  layouts as well.
- Right-workspace title icons and titles share a top alignment. Download back
  arrows and their labels belong to one aligned button, not independent offsets.
- Favorites Export belongs in the header action group, immediately left of Close,
  with matching button height/alignment. Search and rows use consistent insets.
- Document outline spans the full reader content height between the host header
  and footer. Keep its title/filter fixed and scroll the long list independently;
  do not extend over the host toolbar/footer or reset the document anchor.
- These alignment requirements are carried forward in R4.3.

### R4.3: button placement, shared geometry and visual acceptance

These rules apply to this native branch. Official references and project-specific
choices are distinguished in [visual rules](docs/design/gnome/2026-11-09-r4/visual-rules.md).
Checked 2026-11-10; do not treat SVG coordinates as GNOME requirements.

- Use shared button/header components. Never fix individual pages with unrelated
  text offsets or CSS transforms. Distinguish allocation/hit bounds, text baseline
  and visible glyph bounds; coordinate equality alone does not prove alignment.
- Keep title icons/backend badges top-aligned with the first title line. Align
  toolbar actions, sidebar restore/collapse and New Session content to that first
  row's common center, not the center of the title-plus-path block. Verify both
  expanded and collapsed layouts. New Session icon and label are one component.
- Preserve original Web action scope/order and the single right-workspace shell.
  Reader actions remain in the first header row; document titles ellipsize before
  actions wrap. Window actions, panel actions, table actions and row actions must
  remain distinguishable. Keep a single panel close; popup dismissal is separate.
- Within a peer group, use consistent height, padding, radius and spacing; adjacent
  text buttons use equal widths sized for the longest localized label. Prefer one
  or two text-button width families per window. Icon-only controls have their own
  consistent square allocation. Do not force unrelated content to a global width.
- Prefer flat contextual toolbar buttons with accessible labels/tooltips. Ordinary
  content actions use normal buttons. Use suggested-action for the local primary
  affirmative action, destructive-action only for actual destructive consequences.
  Close, Back and ordinary Stop do not become destructive solely by their names.
- Preview/Source/Edit and other mutually exclusive modes are stateful selectors,
  not primary-action buttons. Preserve their original semantics. Use at most one
  emphasized affirmative action per local action group (a project convention).
- Dialog confirmation/cancellation stays together in the native dialog action
  area, with consistent order and clear verb labels; use the native component's
  adaptive layout. Do not position actions by arbitrary page coordinates. Keep
  list/table operations next to their own content; unrelated actions belong apart.
- Specify normal, hover, pressed, keyboard focus, disabled, busy and selected states
  where applicable. Invalid actions are insensitive. Busy feedback must not resize
  the group or allow duplicate submissions. Keep focus visible in both themes;
  expose accessible names and selection/disabled state, not just color changes.
- Implement icon-plus-label buttons with AdwButtonContent where applicable, and
  use GTK layout/size groups and native style classes. Verify API availability
  against the project's supported GTK/libadwaita versions. Prefer native sizing
  and font scaling over fixed pixel requests. Pango ink metrics help audit the SVG;
  they are not instructions to hand-position every GTK label.
- Explicit Studio exceptions to generic HIG defaults: retain requested original
  Web icon geometry and mode selectors; retain the download Back icon-plus-label
  button outside the header. Do not silently remove these to satisfy generic rules.
- Acceptance must cover light/dark, sidebar open/closed, normal/narrow panes, long
  Chinese/Latin labels and increased font size. Inspect full-size rendered output;
  zoomed inspection supplements it. Check icon/label centering, shared baselines,
  peer sizes, clipping, grouping, action scope and emphasis across pages.
- Use Adwaita Demo/Icon Library for references; GTK Inspector, keyboard navigation
  and accessibility inspection for implementation. SVG XML/geometry checks only
  validate artifacts, not real GTK hit targets, focus, Wayland or responsiveness.
- The R4 directory now contains R4.3. Header alignment fixes are drawn; the wider
  button/state rules are acceptance requirements, not a claim that every existing
  page or runtime state has been redesigned and tested. Retain rendered evidence for review.
