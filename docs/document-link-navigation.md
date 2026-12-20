# Linked-document Back navigation

[Studio issue 82](https://github.com/messon007/codex-thread-studio/issues/82)
defines the return behavior. The [Web Desktop reference on main](https://github.com/messon007/codex-thread-studio/blob/main/docs/document-link-navigation.md)
describes its SDK and browser tests. This branch exercises the native GTK
Markdown reader independently.

A cross-file Markdown link pushes the departing visit into a four-entry
history. In the sequence A → B → C → D → B → C → D → A, Back returns to D,
C, B and D. The button then resumes the host's return or close action.
Reload preserves the chain. Same-file links and external URLs add no
entries. A fresh host open, closing the reader or changing sessions clears
the chain. Returning to a session restores its current document and reading
position independently. Closing that document takes you back to Files or
Git Review if you opened it there. Its previous Markdown links stay cleared.

The history stores root, path, revision, view and source line in
memory. Each document opens through the normal authorized file service.

## Following links in GNOME

Use Ctrl+click or Ctrl+Enter in Preview. Local file queries are separate
from the filename. Escape a literal question mark in a path as %3F.
The Rust index worker resolves heading labels, including Unicode, repeated
labels with -1, -2 and later suffixes, and heading IDs. A missing heading
shows a notice. The reader can also follow a line reference such as #L12.
A link to an anchor in the saved Preview leaves in-memory edits untouched.

The optional [GTK widget check](design/gnome/marknoria-sdk-review.md)
uses ordinary clicks on SDK links. Local anchors stay on the original
read-only snapshot even if the file on disk changes. The widget resolves
line numbers directly. Studio matches names against the worker's paged
outline in document order. Following a link to a different Markdown file
creates a new read-only grant and one Back action.

Back and reload restore the source location only for a matching revision.
Wheel scrolling may leave the insertion mark far outside the viewport.
The reader uses a visible caret or samples a line near the top of the view.
Continuous Preview uses the same mapping for the footer when the user
scrolls. The footer samples once per painted frame and only changes when
the mapped line changes. Programmatic positioning keeps its requested
anchor during layout.

Source uses the same visible reading position for its footer, the jump to
the preceding heading in Preview and the first entry into Edit. Scrolling
does not move the insertion mark. When returning directly from Source to
an existing editor, the insertion mark takes priority to preserve the
page and its undo history. Edit follows its caret. The editor footer adds
the unsaved page's line count change to the saved document total. The size
still describes the saved file.

Preview positions resolve to source blocks. A wrapped paragraph, tall
table or diagram can have many screen positions for one source location.
Exact pixel restoration is not guaranteed.

When leaving a modified document, Cancel keeps the edit buffer and return
target. Discard abandons the in-memory edit. Save completes the write
before opening the next document. Editing a different file on disk while
away invalidates its saved coordinates.

## Regression checks

Run each command separately in the native source worktree. Use an isolated
output directory with sufficient space. Each run owns its Wayland display,
local providers and temporary files.

```sh
python3 scripts/smoke-gnome-navigation.py "$BUNDLE" --output "$QA/links" --link-visit
python3 scripts/smoke-gnome-navigation.py "$BUNDLE" --output "$QA/git" --git-visit
python3 scripts/smoke-gnome-interface.py "$BUNDLE" --output "$QA" --phase visits
python3 scripts/smoke-gnome-interface.py "$BUNDLE" --output "$QA" --phase visits-zh
```

Inspect `navigation.json` in each navigation run. Compare Source before
and after switching sessions. The linked document should reopen on line 7
with the same draft and a Close button. Check keyboard access to Preview
from Files and Git Review and verify the original list or filtered diff
after closing.

Inspect the screenshots beside `visits.json`. Compare `wheelFooter` with
the visible source paragraphs and check the file size before following a
link, in the linked document and on return. Verify that the same paragraphs
are visible after a wheel scroll and reload, the second identical heading
is on screen, the Back control identifies its destination, and the revised
file reopens at the beginning.

For `chapters.md`, compare `sourceWheel.footer` with `sourceWheel.rows`
after scrolling the caret off screen. Check `sourceWheel.header` in
Preview. Verify the clicked line, editor caret, inserted newline and
restored line count using `sourceClick`, `editCaret`, `dirtyLine` and
`undoAfterSource`. The separate debug fixture
`reader_workspace_selection_acceptance.rs` covers cyclic history eviction.
