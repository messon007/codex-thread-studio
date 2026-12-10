# Markdown formulas and link-copy adoption

Studio imports MarkNoria main `969d3a87ffd73037d9332dbced684b0978077ea4`
plus the public-package and embedded menu fixes in
[`60f9701`](https://github.com/messon007/marknoria/pull/43).
The unmodified exporter rejected main with `Export npm dependency drift` because
KaTeX was absent from `distribution/public-package.json`. The correction declares
the same `katex: 0.18.10` already present in the upstream root manifest and lock.
The same upstream PR fixes link menus losing host theme/font tokens and loads
their dedicated stylesheet in ordinary DOM hosts without affecting image layout.
Both SDK and host pin DOMPurify 3.5.1 to resolve the sanitizer audit findings. The adopted commit is fixed and
available remotely; this does not imply that the upstream PR has merged.

The clean Web SDK export has 869 inventory files. The archive and inventory hashes
are pinned in `scripts/marknoria-release.json`; source mappings and licenses remain
in the imported manifest. The package was built from committed Git objects and
locked public dependencies, not a sibling checkout's generated assets. Studio's
ordinary builds and public CI need no MarkNoria credentials or sibling checkout.
The reduced 97-language syntax profile and Rust dependency versions are unchanged.

## Adopted behavior

- Markdown previews render dollar and backslash TeX delimiters with bundled
  offline KaTeX and sanitized MathML, including Chinese labels and table cells.
  Code literals and original source offsets remain intact. Unsupported, untrusted
  or over-budget expressions retain readable TeX. Rendering remains bounded by
  the upstream expression, expansion and DOM budgets.
- Parser-owned links expose Copy link address on right-click or Shift+F10.
  It copies the original external, relative-file or heading target without opening
  it or copying an internal reader URL. Escape dismisses the action.
- Linux diagram rendering can discover `brave-browser` after the existing
  Chromium/Chrome candidates. `READER_CHROMIUM` still has priority.
- The upstream document-scoped relative-image/reopen fix is included. Studio
  continues to authorize resources through its own canonical path and dynamic
  shared-directory grants; no new desktop-picker authority is enabled in Studio.

The SDK also contains upstream Notes batch copy/export and comment-save shortcuts.
Studio keeps its own comment storage/editor and host selection menu. Importing
these SDK sources does not enable batch export for Studio comments or introduce
the standalone Notes/Favorite UI. A future host integration must use Studio's
actual records and existing interaction patterns.

The `comment-marks.mjs` source and derived module hashes are unchanged. The
version guard was reviewed and advanced; one-comment-per-passage, direct editing,
no hover chooser, exact source return and access to legacy overlaps are retained.
[MarkNoria #42](https://github.com/messon007/marknoria/issues/42) still tracks the
public policy API needed to remove this adapter.

No Agent Teams commits are included. This branch starts from Studio main; the
Agent Teams worktree and branch remain untouched. No native desktop UI/FFI or
standalone Compare feature is enabled; shared SDK internals stay unmodified.

## Verification

Use the usual locked Studio and independent SDK Rust suites, UI tests/typecheck,
formatting and `python3 scripts/import-marknoria.py --verify`.

`node scripts/smoke-reader-math-links.mjs --webkit` runs the actual Studio application with
synthetic documents and disabled AI backends. It checks offline formulas, table
geometry at multiple widths/themes, original source, relative images, real
clipboard values for three link kinds, keyboard dismissal and preview remount.
It writes screenshots and a report below ignored `target/reader-math-links-smoke`.
Set `STUDIO_REMOTE_BINARY`, `STUDIO_PLAYWRIGHT_MODULE` and
`STUDIO_CHROMIUM_PATH` to separately installed validation tools as needed.

Retain the existing full-shell, comments, resource-grant, first-wheel and bounded
Back-history smoke checks, including native WebKit where available. Execution
results and platform limits belong in the adopting PR; the presence of a check
in this document does not assert that it passed on every platform.

Known baseline limitation: the saved-comment double-click selection check fails
on both the prior main executable and this SDK update; direct single-click
edit/save passes. The original regression assertion remains unchanged. Track
[Studio #96](https://github.com/messon007/codex-thread-studio/issues/96); the full
comments smoke is not counted as passing for this adoption.
