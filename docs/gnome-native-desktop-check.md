# Native GNOME desktop check

The independent `feat/ubuntu-26-04-gnome-native` branch keeps the native
application separate from Web Desktop on main. The R4.3 review package
contains optimized GTK and gateway executables. User acceptance is pending.

See the [current validation record](gnome-native-status.md#r43-editor-exit--2026-12-21)
and [acceptance review](gnome-native-acceptance.md). The package records
current executable hashes in `review/build.json` and covers the package with
`SHA256SUMS`. Open `review/index.html` locally to compare selected screenshots.
Each group identifies its build. The page has no scripts or network dependencies.
Start with `review/index.html#source-guard`. Use disposable files and
a test chat. Leave a draft, edit a source file, then open and edit a
Markdown file. Press Alt+F4. Verify that the prompt names the Markdown
file first. Choose Discard, then Cancel for the source file. Both edits
and the chat draft should still be present. Repeat in reverse order.
When you choose Save followed by Cancel, only the first file changes
on disk. Pressing Enter in a newly opened question should cancel it.

Continue with `review/index.html#reader-guard`. Use three disposable Markdown
copies. Type in chat, edit the first file, then open the second and third
from Files without answering the first prompt. Check for one prompt naming
the third file. Cancel preserves both drafts. Save writes the first page
and opens the third file. Repeat with Discard and verify all files are
unchanged. Repeat during a document close or Alt+F4 and press Escape.
The original close question and both drafts should survive the other Open.

Edit the file externally while the prompt is visible and choose Save.
Check the warning under the reader header, the unsaved text and the
external file. Keep copies of both revisions before resolving the conflict.
Try the same steps with a compact header and Save under More actions.

Continue with `review/index.html#monitor-scale`. Inspect the original images at
100% zoom. On a physical mixed-scale setup, start at 100% and move the same
window to a 200% display without resizing it manually. Compare the chat
search, Files and Git icons with the reader controls. Move back and repeat.
Use Tab and Enter to close the document, then type into the draft.

Continue with `review/index.html#browser-address`. In the right browser
pane, type a different address without submitting it. Select the last
few characters, open Downloads and return. Type to replace only those
characters. Try different text in a second tab, switch with Ctrl+Tab
and Ctrl+Shift+Tab and close the second tab with Ctrl+W. The first
tab should still have its edited address. With Find open and the
address field focused, Escape cancels a pending edit. Another Escape
closes Find. Check that the chat draft stays intact throughout.

Continue with `review/index.html#browser-find`. Type a draft and open the
browser beside it. With focus on the browser page, press Ctrl+F. Use a
word with several occurrences, then try Enter and Shift+Enter. Check the
selection on the page, the Aa toggle, an exact trailing space and a term
with no matches. The arrows should stay in place and become unavailable
without results. Switch tabs, then return. Escape closes Find and keeps
the draft. Reopening Find restores its text until you exit the browser.

To repeat with a private loopback page and no model calls, use the
native worktree on Ubuntu 26.04 with GNOME Shell, python3-gi and AT-SPI.
The browser workspace phase also uses PipeWire, WirePlumber and GStreamer.
Set BUNDLE to the release directory.

```sh
python3 scripts/smoke-gnome-interface.py "$BUNDLE" --phase browser-address
python3 scripts/smoke-gnome-interface.py "$BUNDLE" --phase browser-address-zh
python3 scripts/smoke-gnome-interface.py "$BUNDLE" --phase browser-find
python3 scripts/smoke-gnome-interface.py "$BUNDLE" --phase browser-find-zh
python3 scripts/smoke-gnome-interface.py "$BUNDLE" --phase browser
```

Continue with `review/index.html#desktop-focus`. With Studio closed, open a
Markdown file from GNOME Files. Press Tab once after Preview appears.
The caret should enter the document. Close Studio, start it without a
file and type into the composer. Select part of the draft, then open a
file from GNOME Files. Check that the selection survives. At the top
of a grouped sidebar, check the first project name and count. Repeat
with large text. Scroll down and check that a background notification
leaves the list in place.

Continue with `review/index.html#session-links`. Open a Markdown file from
Files, press Tab to reach Preview and use Ctrl+Enter on a link to a second
document. Check that Back remains available after reload. Switch to Source,
change sessions and return. Check the draft, line number and document.
Close should return to Files in one step. From Git Review open a changed
Markdown file and check the same keyboard path. Close should restore the
filtered diff. In both cases watch for unexpected scrolling in the chat.

Continue with `review/index.html#status-live`. In a disposable session, leave
`/status` open while changing the model or Fast setting from another client
connected to the same Codex server. Check the model, effort and tier against
the composer and use Copy. Confirm the session ID and token usage still
belong to this session.

Continue with `review/index.html#model-inheritance`. Resume a session with a
known model and reasoning effort. Check the composer against `/status`
after a refresh and a restart. Select a different model, then use the
first menu row to resume inheritance. Check the draft and confirm that
another session keeps its own settings. With large text, check that a
short selection still leaves enough room for the default menu entry.

Continue with `review/index.html#model-catalog`. Enter a draft, change models
and switch away from the session and back. Check the draft, model, effort
and Fast indicator. In a disposable session, use `/status` and copy the
details. Check long project paths, the last row and selection in both
languages and with large text. Escape should return to the conversation.
The gallery uses a synthetic model catalog. Available models and Fast
support depend on the connected backend.

Continue with `review/index.html#queue-language`. With a paused queue and unsent
text, switch Settings from English to 简体中文 and back. Check the queue
count, reason, Resume button and footer. The pending text, draft and provider
messages should remain verbatim.

Continue with `review/index.html#session-errors`. Compare Active, Stop, Send,
the paused queue and the unsent draft in the two error captures. In a
disposable session, check that a failed OpenCode request leaves you able
to type and send again. Confirm that a subsequent idle event does not
change Turn failed to Turn complete. Switch to another backend and confirm
that drafts and queues stay separate.

Continue with `review/index.html#table-actions`. Open a Markdown table with
a long cell, select it and click Copy. Check the text beyond the excerpt.
Turn off Wrap and try paging, switching to Source and returning to the
session. Restore Wrap and drag a column edge. Check that the row height
follows the text. In Chart, Copy and Wrap should be insensitive. Repeat
at large type and check the group stays visible beside a conversation.

For isolated automation on an Ubuntu 26.04 GNOME host, set `bundle` to the
extracted directory and run these commands from the repository.

```sh
python3 scripts/smoke-gnome-release-favorites.py "$bundle"
python3 scripts/smoke-gnome-navigation.py "$bundle" --opencode-error
python3 scripts/smoke-gnome-navigation.py "$bundle" --opencode-error --large-type
python3 scripts/smoke-gnome-navigation.py "$bundle" --stale-turn
python3 scripts/smoke-gnome-navigation.py "$bundle" --reader-actions dark
python3 scripts/smoke-gnome-navigation.py "$bundle" --reader-actions light --large-type
python3 scripts/smoke-gnome-navigation.py "$bundle" --table-visit --large-type
python3 scripts/smoke-gnome-navigation.py "$bundle" --type-profile zh
```

If both CLI tools are installed, run these separately. Each test installs
the bundle in a private prefix, uses a temporary home and network namespace
and connects the CLI to a local model fixture.

```sh
python3 scripts/smoke-gnome-real-backend.py "$bundle" --backend codex
python3 scripts/smoke-gnome-real-backend.py "$bundle" --backend opencode
```

Continue with `review/index.html#reader-frame`. Open the same conversation
beside a Markdown document. In high contrast, check for a gap between the
table and the code block, including the rounded corners. Tab across the
controls and check the focus ring. Return to a source search after switching
sessions and verify that the match, case and trailing spaces survive.
The default release uses the Studio reader. The separate read-only SDK
compatibility checks are described in the [consumer review](design/gnome/marknoria-sdk-review.md).
For that build, use `--desktop` with `--zh-dark` to check language changes
with a document open. Confirm that the outline hides the text underneath,
the column picker uses the new language, and the line and draft survive.
The test captures the column popup on its private virtual display.

Continue with `review/index.html#cold-open`. Launch with a Markdown file, type
in the composer and open a different file while startup is in progress.
Check that only the last choice appears. If the gateway fails to launch,
verify that Reconnect is accessible in the reader and keeps the draft.

Continue with `review/index.html#first-draft`. In a disposable profile with no
saved session, type before the list finishes loading. Open Archived sessions,
return and select a chat. Press Enter in the list to continue editing. Check
the draft and caret. Repeat with New session. Switch to another chat and
confirm it has its own draft. Return to the first chat and check the text
again. Avoid sending anything during this check.

Continue with `review/index.html#chat-lines`. Check a one-line Rust reply
and a second block with blank lines, indentation and a long comment.
Open and close the right workspace. Verify that the comment wraps,
the block height follows it, and no extra numbered row appears after
the closing fence. Copy the code into a text editor and check the line
ending. Tab into a long block and press Ctrl+End. Verify the final line
and confirm that the surrounding transcript stays in place.

Continue with `review/index.html#code-inset`. Open a Markdown file with prose, a
code block and a table. Change the interface, code and reading sizes. Check
the prose, code header and table share the same left edge. Compare the code
language with the column menu and SQL label. Try light, dark and high contrast.
Use an indented first line, a blank first line and a wrapped long line.
Each logical line should have one number. Copy and drag the selection into
an unsent draft. Verify the whitespace and absence of numbers or extra breaks.
Select a table of more than 50 rows and drag from its selected heading,
then from the leading margin. Verify the last row made it into the draft.

Continue with `review/index.html#table-viewport`. On page two of a wide Markdown
table, scroll right and down. Note a row and column near the center. Switch
sessions and return. Switch to Source and back without moving the caret.
Verify the same row and column are still visible, along with the chat draft.
Page to the last row and back. Check the arrow buttons stay in place.

Continue with `review/index.html#replace-opening`. Open a large Markdown file
and immediately open a different one. Confirm the second title and text
remain visible and that the chat draft is intact. In a disposable document
edit a line and open another Markdown file. Cancel and check the editor,
then repeat with Save. Verify only the edited file changed.

Continue with `review/index.html#font-roles`. Keep a draft in chat and open
a Markdown document containing a numbered code block and a table. Change
the content and code weights independently. Compare headings, emphasized
words, inline code, syntax and table cells across chat and Preview.
Increase text size, then drag the divider in both directions. Verify the
copy button and table retain a right margin. Switch to Files and back
and check the width, reading position and draft.

Continue with `review/index.html#outline-tree`. Open a Markdown document
with nested headings. Click the arrow beside a chapter and verify that the
page stays still. Filter for a hidden heading, press Enter and verify the
source line. Clear the filter and confirm the chapter stays folded. Focus
the outline and use Left and Right to fold and unfold it. Activate the
heading text to jump. Check the same actions with the sidebar hidden.

Continue with `review/index.html#reader-keys`. Keep a chat draft open and
filter Contents by a nested heading. Press Enter and check the selected
chapter and line. Press Escape to see the whole paragraph. Press Ctrl+F
and search for repeated text. Use Up and Down to wrap around the list.
Switch sessions and return. Check the selected result, open it with Enter
and verify the visible text and unchanged draft. With a physical input
method, check that candidate selection takes priority over navigation.

Continue with `review/index.html#reader-snapshot`. Use a copy of a large
Markdown table. Find a phrase near the end of a long cell, open its
full text and verify the selection and complete copy. Confirm that
Source shows the matching line. On a separate editable copy save a
change, wait for indexing and search again. Confirm the saved text
appears in both the result and Source. Leave a draft in chat throughout.

Continue with `review/index.html#pdf-find`. Open a multi-page PDF and press
Ctrl+F in Preview. Search for a word in the document, then try a term
with no matches. The empty list should disappear and the page should
take back its width. While results are pending, type a different page
number. Check the number and selection survive until Enter or focus loss.
Press Escape to dismiss the results. Repeat in Text and check the chat
draft. If Contents or Links is open, Escape closes that panel first.

Continue with `review/index.html#chat-find`. Leave the caret inside a draft and
press Ctrl+F. Search for a repeated word, press Down and Enter and check
that the second result is marked in the transcript. Use Shift+Enter to
go back. Open a document alongside chat and use separate search terms.
Check both terms, the document width and the original draft caret after
dismissing the chat results and closing conversation search.

For `review/index.html#ime`, type a prefix, then compose a Chinese
word. Before choosing the candidate, try Send. In an active reply try
Steer and Queue. Check that the committed prefix stays in the composer,
nothing is sent or queued and Stop is available during the reply. Some
engines cancel candidates on click. Compose again if necessary, select
the word, then queue once and verify the full text.

For offline startup, see `review/index.html#clean-runtime`. If the selected command is
missing, check the chat area for a single explanation. The other backend
should stay quiet. Open a local document, edit a copy and save. Select
Reconnect and check that the document remains open. Check the per-backend
states in connection diagnostics. After installing the command in the
existing search path, select Reconnect. Restart Studio if you changed
its environment or backend configuration.

For `review/index.html#stale-turn`, in a disposable Codex session,
keep a draft while stopping a reply. Confirm that Stop and Steer give way
to Send when the turn ends. Check the draft and the queue after switching
away and back. If the backend has already ended the turn, wait for the
history refresh before sending manually. The scripted checks reproduce
late replies without requiring a particular network delay.

For `review/index.html#portal-focus`, select part of an unsent
draft, press Ctrl+O and use Ctrl+L to enter a local folder in Nautilus.
Select its path and cancel the dialog. Type a letter without clicking.
It should replace only the initial selection. Undo to restore the draft.
Repeat from an edited Markdown copy, choose a different Markdown file
and cancel the save prompt. Confirm the original selection, unsaved text
and file on disk before typing again.

For `review/index.html#reader-access`, use two displays. Move a window with a draft and
a Markdown table between displays. Check the reading modes at narrow and
wide widths. Close the document and confirm that the draft remains intact.
The gallery records virtual displays. Use the physical checks below for
device-specific results.

For `review/index.html#source-scroll`, open a Markdown file with
several headings in Source. Click near the beginning, then scroll until
the caret is off screen. Try both a wheel and a touchpad. Check that the
footer follows a visible line and Preview shows its enclosing heading.
Return to Source, click a different line and open Edit. Insert a line
and check the current line, total and unsaved indicator. Switch to Source,
confirm it still shows the saved file, then return to Edit and undo.
Check the original line count and the chat draft.

For `review/index.html#workspace-focus`, place the cursor
inside a draft, open Files and select a Markdown file. Close the preview
and press Enter to reopen the selected file. Close it and Files. Type
without clicking the message field and check the insertion point.
Repeat with selected text and a direct document open. Confirm typing
replaces only that selection. Try dragging the divider before and
after opening a long continuous preview.

For `review/index.html#draft-caret`, click a session and browse
with Up and Down. Press Enter once to focus its composer. Check this
activation sends nothing. Leave the caret between an emoji and some
Chinese text, switch away, return and press Enter. Type a character.
Repeat with two characters selected. Confirm the selection is replaced
and the pending history refresh leaves the text and focus intact.

For `review/index.html#typing-stream`, during a long incoming
reply with a table, diagram and equation, type a draft without sending.
Check for missed or stalled keystrokes when the first content appears.
After completion verify Send is available and the draft is intact.

For `review/index.html#chat-return`, scroll back several turns in a
conversation with a table and a code block. Leave a draft. Note the first
visible heading and its distance from the chat header. Switch to another
conversation, then return. Check the heading and draft before and after
history refresh. Repeat with large type. Scroll manually while the cached
history is visible and confirm that refresh respects that choice. Return
to the bottom, switch away and back, and verify that the latest turn appears.

For `review/index.html#initial-input`, launch normally with a
previously selected chat. When the window becomes active, type without
clicking the composer. Keep typing after history appears. Check the first
character, the caret and that nothing was sent. Try a Chinese input method.
Switch to session search during loading and activate Studio again from
the launcher. The next key should go to search and the chat draft should
survive. Also try opening a document from Files with Studio closed.

For `review/index.html#raster-epub`, open a reflowable EPUB in a
narrow pane. Keep Contents and Find open. Move several pages into a chapter.
Remember the first line, including where it wraps. Open another chapter in
another conversation and return. With the same type size and pane width,
check the exact first line and the search controls. Repeat with large type.
Check that an explicit Find Next still moves to a match.

Open a large local image,
zoom in and scroll to a recognizable feature near the lower right. Leave a
draft. Open the same file in another chat. Check that it fits the window.
Return and check the original detail, zoom and draft. Reload unchanged, then
replace a disposable copy with a different picture of the same dimensions
and reload. The replacement should fit the window. Close it and return to
the chat. Check that it stays closed.

Try a long file name under a nested directory with images, tables and PDF.
Check both full-path tooltips and the visible directory. Open an EPUB and
check book metadata replaces the file heading. In chat, check the space
below wide images and the placement of message actions after resizing.

Continue with `review/index.html#html-visit`. In a disposable HTML file,
search for text present in multiple sections. Turn on Aa and use the
outline to move to a later heading. Leave a draft. In another chat open
the same document and run a different search. Switch back and check the
chapter, query, count and draft before using Next match. Repeat with
Previous match. Close search, return and reopen the search bar. Replace
the file while the chat is inactive and verify stale results disappear.

Continue with `review/index.html#source-header`. Open a file from a deeply
nested folder. Check the name on the first line and the containing
directory beneath it. Hover over each label for the full path. Change
the font size and drag the workspace divider. Verify the name and
controls remain separate. Edit a disposable file and check the mark
beside its name. Switch to Source and back, then save and check it clears.

Continue with `review/index.html#source-visit`. In a disposable source file,
locate a case-sensitive match several pages after the first match. Include
literal trailing spaces. Leave a draft in the chat. Switch to another chat
and open the same file. Search for a different term without matching case.
Switch back and check the original exact match, result count, case setting
and draft. Step back one match and dismiss search. Repeat the switch and
check the other chat still has its search. Replace the inactive file with
different content and check that the obsolete search is gone.

Continue with `review/index.html#epub-visit`. Open an EPUB copy in a chat.
Open Contents, search in a long chapter with Match case on and move several
pages beyond the match. In another chat open the same book. Its section
search should start closed and empty. Hide Contents, go to a different
chapter and search for a different phrase. Switch between chats and check
the paragraph, outline, draft and search. Activate Next match to navigate.
Repeat with paginated flow and the physical scroll wheel. Replace the copy
while a chat is inactive. Check that the old query and chapter are gone.

Continue with `review/index.html#pdf-visit`. Open a PDF copy in one chat,
move to page two, select Text and search with Aa enabled. In another
chat open a different PDF. Check that it opens in Preview with search
closed. Use Contents to select the last page. Alternate between chats,
checking the page, mode, search and outline. Try zooming and scrolling,
then switch again. Close a PDF with the keyboard and immediately select
the other chat. Only the first PDF should close. Replace an inactive
copy with a different PDF under the same name. It should start on page
one, with no previous search. Repeat using an encrypted copy and check
that reopening it requires a password.

Continue with `review/index.html#git-visit`. Use two chats in a disposable
repository with staged and unstaged changes to one file. In the first chat
use History to filter commits and open a historical diff. In the second
use Changes → Staged to review that file. Switch back and check the branch,
filter, commit and diff. No staging controls should appear in History.
In the second chat choose Unstaged, select the file, leave the chat and
edit the copy externally. Returning should show the updated diff. Check
that no operation changed the index. Close Git Review and switch back and
forth once more. The closed review should stay closed.

Continue with `review/index.html#tabular-visit`. In one chat, open a copy of a
CSV with more than 50 rows, run a descending query and advance to page two.
Edit the SQL without running it. Adjust a column, toggle Wrap and switch to
a different chat. Open an XLSX workbook there, select the second sheet,
run a query and open Chart. Alternate between the chats. Check the exact
SQL draft, page, column width, scroll position, sheet and chart. The grid
must still show the previous query results. Replace the inactive CSV copy
with different data and return. Confirm it opens in Data with fresh rows
and a notice. Close the table, switch away and back and check it stays closed.

Continue with `review/index.html#favorites-scope`. Save a reply and a selected
excerpt in one session and a different reply in another. Check the star
count for each chat. Open the star, search for a phrase unique to the other
session and check that no results appear. Open Local workspace → Global
favorites to see both sessions. Check Export next to Close and cancel the
file chooser. Scroll down, switch sessions and return. Verify the same row
position. Open a saved reply in Source and repeat the switch. Edit its
title, attempt to switch again and confirm the edit is preserved.

Continue with `review/index.html#outline-visit`. Open a Markdown report.
In Table of contents, filter for a child heading. Check the parent and
activate the child. Confirm its source line in the footer. Press Esc.
With focus in the reader, press Ctrl+F and enter a query ending in a
space. Press Enter, activate a table hit and switch projects. Type a
different query in a second document without pressing Enter. Switch
back and check the reading position, the drawer, both lists and each
draft. Repeat with enlarged text and the sidebar collapsed.

Continue with `review/index.html#file-tree`. Expand two folders. Scroll well
into a long list, switch to another project, open Files there and return.
Check that the same entries appear at the same height. Open a different
session for the first directory. Scroll that session to the last file
and verify the two positions remain independent.

Continue with `review/index.html#session-workspace`. Choose two sessions in
different projects. Open a Markdown table in the first, advance to page 2,
hide a column and switch sessions. Open another document in the second.
On returning to the first, check the title, draft, table page and column
selection. Try changing sessions again with an unsaved edit. Check that
the original row stays selected and the connection status stays visible.
Save the edit or discard it through the existing document controls.

For the terminal check use disposable projects. Open a shell in each, run
`pwd` and `echo $$`, then switch back. Check the directory and process ID
and cancel the quit confirmation. Stop one shell. Verify the other still
accepts input and then stop that shell too. The automated version uses
only the test profile and temporary projects.

Continue with `review/index.html#composer-keys`. Compare the empty composer,
a two-line draft and the composer beside the reader in both languages.
For a local check without sending to a model, type the first line, press
Shift+Enter, add a second line and open a document. Check that both lines
remain in the draft. Clear the draft before testing a command. Use the
[private fixtures](gnome-native-status.md#r43-composer-keyboard--2026-12-20)
to test actual delivery.

At `review/index.html#composer-feedback`, compare the location of
Send and Copy error before and after a multiline drop. The table example
includes rows from the next page. Only the isolated English failure fixture
sends its draft to a fake service.

At `review/index.html#page-match`, compare the last line of the first
page with the first line of the next. The two highlighted pieces together
should read “检查电流 😀 确认供电状态” without the period. The gallery
shows static examples. To repeat the keyboard and paging checks through automation
in an isolated session, run the [two boundary tests](gnome-native-status.md#r43-cross-page-search--2026-12-20).
They also check that a missing phrase clears the continuation hint.
At `review/index.html#text-pager`, check the four chat paging buttons at
narrow widths. The description can wrap above them. These two captures
use the diagnostic paged reader on the right.

Then open `review/index.html#turn-order`. During a second turn, check that
the Active count and Steer agree. Queue a follow-up, then type another draft.
Stop should restore Send, preserve the draft and pause the queue. Resume the
queue and check that the follow-up runs once. Use a disposable session for
this check because it sends messages. The controlled delayed-event sequence
has its own automated test in the validation record.

For `review/index.html#reading-modes`, narrow the right pane until
the three modes share one menu. Each row should have the same text inset.
Check Escape, Tab and Space, then edit a heading and return to Preview.
The saved version and a notice should appear. Return to Edit to verify the
unsaved text. Check `review/index.html#column-picker` for table columns and
`review/index.html#desktop` for the chat and document views. Check
the language of Router states and both default selectors in `review/index.html#router-labels`.
Changing language must preserve provider identifiers and literal titles. Compare the reading position before
and after opening the response. The long example shows the beginning of an
unread response. The failure example has a warning icon.
For `review/plot/`, compare the same Markdown table before and
after activating Chart, then check signed CSV values. The narrow layout
keeps SQL and Chart together. Earlier search checks are in `review/cell-search/`. Compare the table hit with the selected
text on page 29 in both languages. The captures use generated data.
Earlier settings checks are in `review/templates/`. Check the six settings pages in English light
and Chinese dark high contrast, including the narrow category selector.
Open Project environment from the session menu and Browser settings from
the browser menu. The earlier `review/files/` group covers Files and Terminal.
Compare the file tree, menu, filter, Markdown
handoff, terminal, actions and confirmation in both languages. The two
profiles use the same project contents. The earlier screenshots in
`review/git-review/` cover repository changes. Compare the same README in All, Staged,
Unstaged and History. Check the path, source lines and action next to the
file title. Only working tree changes have staging controls. An earlier
build is in `review/session-map/`. Inspect the overview, header menu and
topic menu side by side in light and dark high contrast. Select a nested
task, mark it done and undo. Check the current path and the unsent chat
draft. Earlier archive checks are in `review/archive-pages/`.
Compare partial search, the repeated-page
warning and Retry at normal and large text sizes. The last pair shows a
Codex archive opened from OpenCode and the draft on return. Earlier
multiline table screenshots are in `review/cell-breaks/`.
Compare the full-cell window on its first and last pages. Earlier
Local workspace menu and archive screenshots are in
`review/workspace-status/`. The large-type series uses dark high contrast.
The browser file transfer screenshots in `review/browser-downloads/` come
from an earlier debug build and a private portal.

In `review/reader-size/`, compare the reading, reloaded and
returned screenshots for each theme. The revised screenshot shows the
destination after an external change. See [linked documents](document-link-navigation.md)
for the controls and test procedure.

For the earlier activity review, compare `review/activity-text/nav-activity-expanded.png` with
`review/activity-text/large-activity-expanded.png`. Use Worked to expand
the same details and Copy on Reasoning to recover the original Markdown.
The preceding build has its own evidence in `review/formulas/` and `review/desktop/`.
Open `review/activity-text/desktop/displays.json` to match the eight numbered screenshot pairs
to their monitor and scale. Each pair shows the document and the conversation
after closing it. The private GNOME Shell run used virtual monitors, silent
speech and isolated providers. The physical checks below remain open.

## Start on the build machine

Use an Ubuntu 26.04 GNOME Wayland login. Close the other Studio/server instance,
because the native application shares its existing Studio profile and stores.
The single current review bundle is on the external disk:

```sh
GDK_BACKEND=wayland /media/rui/studio-native-quality-build/r43-workspace/codex-thread-studio-gnome
```

Keep the native executable, gateway and engine resources together.

For an optional [renderer comparison](gnome-native-status.md#renderer-comparison-on-a-virtual-monitor),
close Studio fully between runs. Prefix just the launch command with
`GSK_RENDERER=cairo` or `GSK_RENDERER=gl`. Leave the desktop environment
unchanged. Check the first and second launch, input, scrolling long replies,
display scaling and a document with diagrams. Record the GPU, monitor scale
and any missing or distorted content. Launch normally to use GTK defaults.

## Install the review bundle elsewhere

Copy the complete `/media/rui/studio-native-quality-build/r43-workspace/` directory to
an empty directory on an Ubuntu 26.04 x86_64 machine. Use `cp -a` for local
copies to preserve executable permissions. Keep notes and unrelated files
outside the bundle. Run these commands in the copied directory.

```sh
bash ./install.sh --verify
bash ./install-runtime-deps.sh
bash ./install.sh
~/.local/bin/codex-thread-studio-gnome
```

The dependency installer targets Ubuntu 26.04 and uses apt. Its `--print` and
`--simulate` options list or preview the required packages. The normal installer
uses `~/.local`; the extracted README describes an alternate prefix. Installing
and running the bundle does not require Rust, Node, Python, Chrome or a separate
MarkNoria checkout. Configured Codex/OpenCode executables remain provider
prerequisites.

## Installed Wayland activation

The Native GNOME workflow first installs and checks the runtime without
the source checkout. It then adds a test-only Mutter compositor, software
rendering and the Python AT-SPI driver from the separate
`wayland-tests.tar.gz` archive. The driver installs the same package under
a fresh unprivileged profile. The CI run covers the first command below.
The additional Shell runs need GNOME Shell, Orca with speech-dispatcher
and, for the display screenshots, Python Pillow. The driver uses private
virtual displays and simulated providers.

```sh
export STUDIO_NATIVE_QA_DIR="$(mktemp -d)"
python3 scripts/smoke-gnome-desktop-activation.py "$BUNDLE"
python3 scripts/smoke-gnome-desktop-activation.py "$BUNDLE" --gnome-shell --shell-interactions --orca
python3 scripts/smoke-gnome-desktop-activation.py "$BUNDLE" --gnome-shell --displays
```

Check `desktop-activation-result.json` in each new directory for both
launches. In the display run, compare the two 2× entries in
`display-result.json` and inspect their original screenshots. The
`iconEdges` counts sample high-contrast edges on the chat toolbar.
They detect the observed blurry redraw on the virtual display. They
cannot establish physical GPU output or replace visual review.

## Optional isolated Ubuntu runtime check

Use a private QA directory with two subdirectories. In `rootfs/`, prepare
an Ubuntu 26.04 amd64 userland with the listed runtime dependencies, Bash,
a UTF-8 locale, the GSettings and MIME databases and font caches. Exclude
Codex and OpenCode. Install the complete review bundle into `installed/`
using the installer's alternate prefix. The test exposes that prefix as
`/opt/studio`, opens a temporary home and disables external networking.
The host test driver needs bubblewrap, Python with GI and AT-SPI, D-Bus
and a GNOME Shell that supports the private virtual display. These are
test tools. The application runs inside the separate Ubuntu userland.

```sh
python3 scripts/smoke-gnome-clean-runtime.py "$QA_DIRECTORY"
STUDIO_TEST_LANGUAGE=zh-CN python3 scripts/smoke-gnome-clean-runtime.py "$QA_DIRECTORY"
```

Each run prints a new output directory containing screenshots, a local
document copy and `startup.json`. No user profile, provider login or real
project is needed. The launcher sets `STUDIO_GNOME_STARTUP_TIMING=1`
only for the isolated test. The reader deadline remains 15 seconds.

- `observedFromLaunchMs` starts before launching the isolated process.
  `entryLog` records the first observation of the Rust entry marker.
  `accessibleApp` and `reader` record the application and the document
  heading through AT-SPI. `previewFocus` follows one injected Tab.
  Polling and accessibility calls add latency.
- `nativeFromEntryMs` starts at Rust entry. The loader and earlier
  process startup are outside this clock. Include missing stages in a
  failure report. An offline profile can finish without Catalog or History.
  The regular session startup check still requires every stage.
- To compare fresh and cached library reads, use private copies of the
  userland and installation on the test volume. Before a cold run,
  request `POSIX_FADV_DONTNEED` on those copies' regular single-link files
  only. Skip symlinks. Check residency with `fincore` on the private GTK
  and WebKit libraries. Repeat without eviction for a warm run. Keep
  independent home directories and run one desktop at a time. Leave
  system-wide caches intact.

## Reproduce cold document open

From the native worktree on Ubuntu 26.04, run the following with the
GNOME desktop test dependencies. The fixture delays the packaged gateway
in an isolated profile and opens Markdown files via desktop activation.
The retry case exits once before starting the unmodified gateway.

```sh
BUNDLE=/media/rui/studio-native-quality-build/r43-workspace
for mode in replace close retry; do
  python3 scripts/smoke-gnome-navigation.py "$BUNDLE" --cold-open "$mode"
done
python3 scripts/smoke-gnome-navigation.py "$BUNDLE" --cold-open retry --large-type
python3 scripts/smoke-gnome-navigation.py "$BUNDLE" --replace-opening
```

The cold tests watch both discarded files for Linux IN_OPEN events.
After closing, the reader must stay closed until the next request.
After replacement or retry, only the last file should appear, the draft
should survive and document search should become available. Large type
sets GNOME scaling in the private profile before the first window opens.
The last command exercises replacement after startup.

To compare launching with a file against opening it from a running
session, set REPORT to the absolute path of a Markdown report larger than 4 MiB and smaller than 128 MiB
with a top-level heading on its first line. Each run copies the file
into a fresh private profile. Use separate runs to avoid concurrent load.

```sh
python3 scripts/smoke-gnome-release-large.py "$BUNDLE" --reference "$REPORT" --cold-only
python3 scripts/smoke-gnome-release-large.py "$BUNDLE" --reference "$REPORT" --opening-only
```

## Reproduce first session input

Run these from the native worktree on Ubuntu 26.04 with GNOME Shell and
the desktop test dependencies. The test controls its own virtual Wayland
display. Each run uses fresh private providers and settings. Keep raw
Wayland logs private. The delay fixture starts the packaged gateway only
after the composer accepts the first character.

```sh
BUNDLE=/media/rui/studio-native-quality-build/r43-workspace
python3 scripts/smoke-gnome-navigation.py "$BUNDLE" --startup-empty
python3 scripts/smoke-gnome-navigation.py "$BUNDLE" --startup-create
python3 scripts/smoke-gnome-navigation.py "$BUNDLE" --startup-gateway --startup-search
python3 scripts/smoke-gnome-navigation.py "$BUNDLE" --startup-input
python3 scripts/smoke-gnome-navigation.py "$BUNDLE" --startup-input --large-type
python3 scripts/smoke-gnome-navigation.py "$BUNDLE" --workspace-focus
python3 scripts/smoke-gnome-navigation.py "$BUNDLE" --workspace-focus --large-type
python3 scripts/smoke-gnome-navigation.py "$BUNDLE" --draft-visit
python3 scripts/smoke-gnome-navigation.py "$BUNDLE"
```

For a separate timing check on a physical Wayland desktop, close the
running instance and use the following launch command.

```sh
GDK_BACKEND=wayland STUDIO_GNOME_STARTUP_TIMING=1 "$BUNDLE/codex-thread-studio-gnome"
```

Only lines starting with `studio-startup ` are timing records. They contain
a fixed stage name and elapsed microseconds since native entry. Share only
these lines for timing review. Each stage appears at most once per process.
Some stages can be absent, for example History without a restored session.
GatewayReady indicates the child handshake. Session storage migration
can still be in progress. Painted indicates the end of
a GTK paint phase. Compare both with the first usable keystroke. The switch
is off by default.

The cold launch comparison above uses `launchToHistoryDraftAndPreviewMs`
to include visible assistant history. The earlier `launchToDraftAndPreviewMs`
can precede history. Keep the copied report private. For a separate storage
probe, install strace on the test host. The following command delays each
sync in its own gateway by 500 ms. See `review/startup-storage/` for results.

```sh
python3 scripts/smoke-gnome-gateway-startup.py "$BUNDLE/codex-thread-studio-gateway" --slow-disk
```

## Reproduce table viewport checks

Use the same installed directory throughout. Each command owns its own
GNOME Shell session. Compare the header x coordinate and the row offset
from the header in `wide-return-positions.txt` and `wide-preview-positions.txt`.
The three samples in each file cover the starting page, wheel input and
return. Inspect the controls in the screenshots too.

```sh
bundle=/media/rui/studio-native-quality-build/r43-workspace
qa=$(mktemp -d)
python3 scripts/smoke-gnome-navigation.py "$bundle" --output "$qa/normal" --table-visit
python3 scripts/smoke-gnome-navigation.py "$bundle" --output "$qa/large" --table-visit --large-type
python3 scripts/smoke-gnome-interface.py "$bundle" --output "$qa/charts" --phase charts
python3 scripts/smoke-gnome-interface.py "$bundle" --output "$qa/charts-zh" --phase charts-zh
```

Run the [text checks](#reproduce-text-weight-and-split-checks) below for
three UI sizes. Compare the type of the compact sidebar label and both
column menus with SQL in `toolbar-fonts.json`.

## Reproduce consecutive document opens

Use the installed release and a fresh output path. The first fixture
makes consecutive standard Open calls on a private GNOME session bus,
after confirming that the test app owns the service. It exercises an
uncached 32 MiB Markdown table followed by a short document. It also
issues two Open calls while the short document has unsaved edits and
counts visible Discard buttons through AT-SPI. It tests Alt+F4, Escape,
external file changes, retrying Save from the toolbar or its overflow,
and a subsequent explicit Save or Discard before opening. Both `--source-guard`
runs exercise consecutive source opens and both orders of closing
two unsaved editors. The other fixtures cover session changes, pending edits, reading position and undo.

```sh
bundle=/media/rui/studio-native-quality-build/r43-workspace
qa=$(mktemp -d)
python3 scripts/smoke-gnome-navigation.py "$bundle" --output "$qa/open" --replace-opening
python3 scripts/smoke-gnome-navigation.py "$bundle" --output "$qa/exit-en" --source-guard en
python3 scripts/smoke-gnome-navigation.py "$bundle" --output "$qa/exit-zh" --source-guard zh --large-type
python3 scripts/smoke-gnome-navigation.py "$bundle" --output "$qa/open-large" --replace-opening --large-type
python3 scripts/smoke-gnome-navigation.py "$bundle" --output "$qa/workspace" --session-workspace
python3 scripts/smoke-gnome-navigation.py "$bundle" --output "$qa/links" --link-visit
python3 scripts/smoke-gnome-navigation.py "$bundle" --output "$qa/git-return" --git-visit
python3 scripts/smoke-gnome-interface.py "$bundle" --output "$qa/en" --phase visits
python3 scripts/smoke-gnome-interface.py "$bundle" --output "$qa/zh" --phase visits-zh
```

## Reproduce text weight and split checks

Run each profile in its own private Wayland session. Inspect the two
screenshots and `navigation.json` in each output directory. The profile
checks read the text attributes exposed by GTK and measure the right
insets in window coordinates. The table checks exercise resizing and paging.

```sh
bundle=/media/rui/studio-native-quality-build/r43-workspace
qa=$(mktemp -d)
for profile in light dark zh; do
  python3 scripts/smoke-gnome-navigation.py "$bundle" --output "$qa/$profile" --type-profile "$profile" || break
done
python3 scripts/smoke-gnome-chat-tables.py "$bundle" --output "$qa/tables"
```

For in-process probes, use a debug GTK executable with the gateway.
Set `debug` to the directory of the development build.

```sh
gtk="$debug/codex-thread-studio-gnome"
gateway="$bundle/codex-thread-studio-gateway"
python3 scripts/smoke-gnome-appearance.py "$gtk" "$gateway" --headless
python3 scripts/smoke-gnome-layout.py "$gtk" "$gateway" --headless
python3 scripts/smoke-gnome-workspace-navigation.py "$gtk" "$gateway" --continuous
```

## Reproduce outline controls

Run these private Wayland sessions one at a time. The English fixtures
also open ten thousand headings, hide 99 children and navigate to the last
heading on line 19,999. Inspect `navigation.json`, `large-outline.json` and
the screenshots under each output directory.

```sh
bundle=/media/rui/studio-native-quality-build/r43-workspace
qa=$(mktemp -d)
python3 scripts/smoke-gnome-navigation.py "$bundle" --output "$qa/light" --outline-tree
python3 scripts/smoke-gnome-navigation.py "$bundle" --output "$qa/dark" --outline-tree --large-type
python3 scripts/smoke-gnome-navigation.py "$bundle" --output "$qa/zh" --outline-tree-zh
```

## Reproduce reader keyboard navigation

Run the two private Shell sessions sequentially with the installed bundle.
They use synthetic sessions, Markdown documents and a virtual monitor.
Inspect each `navigation.json` and compare `filter-enter.png` with
`chapter.png`. The full-height Contents panel overlays the left edge of the
document until dismissed.

```sh
bundle=/media/rui/studio-native-quality-build/r43-workspace
qa=$(mktemp -d)
python3 scripts/smoke-gnome-navigation.py "$bundle" --output "$qa/light" --outline-visit
python3 scripts/smoke-gnome-navigation.py "$bundle" --output "$qa/dark" --outline-visit --large-type
python3 scripts/smoke-gnome-navigation.py "$bundle" --output "$qa/chat" --chat-find
```

## Reproduce Markdown snapshots

The gateway and installed desktop tests copy the reference file. Set
`REVIEW_MD` to the matching 15,393,870-byte report. For other large
reports omit the specific cell check or choose an appropriate long cell.
Use a private directory for test output. It may contain document text.

```sh
bundle=/media/rui/studio-native-quality-build/r43-workspace
python3 scripts/smoke-gnome-documents.py "$bundle/codex-thread-studio-gateway" "$REVIEW_MD"
python3 scripts/smoke-gnome-release-large.py "$bundle" --reference "$REVIEW_MD" --reference-cell 1812 2
python3 scripts/smoke-gnome-release-large.py "$bundle" --reference "$REVIEW_MD" --opening-only
python3 scripts/smoke-gnome-interface.py "$bundle" --phase cell-search
python3 scripts/smoke-gnome-interface.py "$bundle" --phase cell-search-zh
```

The default run includes conversation startup and draft entry in its
first document observation. Run `--opening-only` separately for desktop
activation after startup. Its `opening.json` records `launchToDraftMs` and
`activationToPreviewMs` through AT-SPI. These exclude physical display
latency. This shorter check skips the generated documents and edit tests.

The [optional GTK compatibility test](design/gnome/marknoria-sdk-review.md)
uses a separately delivered SDK. It is independent of installation and
the normal Studio reader.

## Reproduce PDF find

Use the same private Shell setup as the conversation test. Both runs use
temporary PDFs and two chats. Inspect `navigation.json` for 17 assertions.
The unsubmitted page number in `no-results.png` is intentional. The page
body should still show page 1.

```sh
bundle=/media/rui/studio-native-quality-build/r43-workspace
python3 scripts/smoke-gnome-navigation.py "$bundle" --pdf-visit
python3 scripts/smoke-gnome-navigation.py "$bundle" --pdf-visit --large-type
```

## Reproduce conversation find

From the native checkout, use the complete bundle and a private GNOME
Shell session. The test creates an isolated profile and an eight-turn
local conversation. It needs the same virtual monitor and accessibility
dependencies as the navigation checks.

```sh
bundle=/media/rui/studio-native-quality-build/r43-workspace
python3 scripts/smoke-gnome-navigation.py "$bundle" --chat-find
python3 scripts/smoke-gnome-navigation.py "$bundle" --chat-find --large-type
python3 scripts/smoke-gnome-navigation.py "$bundle" --compact-find
python3 scripts/smoke-gnome-control-language.py "$bundle"
```

Also select the current EPUB section number with Ctrl+A. Restore and
maximize the window. Typing 2 should replace the number and Enter
should open section 2.

Check all three `navigation.json` files and the screenshots. The count in
the search strip is a match index. The bottom indicator is a turn index.
Only the fixture with one matching message per turn expects them to agree.

## Reproduce Chinese composition checks

Run these from the native branch on Ubuntu 26.04 amd64 with the private
GNOME Shell test tools above. Set `BUNDLE` to the complete release directory.
For the default GNOME Wayland path, use IBus, its GI bindings and a
`PINYIN` directory with `ibus-libpinyin`, `libpinyin15` and `libpinyin-data`
extracted together. For the second path install `fcitx5`, `fcitx5-pinyin`
and `fcitx5-frontend-gtk4` on the test host.

```sh
python3 scripts/smoke-gnome-ime.py "$BUNDLE" --engine-root "$PINYIN"
python3 scripts/smoke-gnome-ime.py "$BUNDLE" --fcitx5
```

Each run uses its own bus, temporary home, GNOME Shell and local test
providers. Only the second run selects the GTK Fcitx module for the
application. The reader test also
checks that Escape cancels a composition before closing search.
Inspect `ime-result.json`, `candidate.png` and `paused.png` in
the printed output directory. The raw Wayland trace contains input text.
Keep these tests confined to synthetic profiles.

## Physical checks

Use a disposable project/session and a document copy for editing. Record each
check as Pass, Fail or Not run. These checks concern physical GNOME behavior;
the automated virtual-display results do not substitute for them.

| Check | Expected behavior |
| --- | --- |
| Launcher and foreground focus | Start from GNOME search and a launcher click. Minimize and reopen it. The existing window comes forward with working keyboard focus. |
| Notifications | Complete a test turn while another window is active, then click the actual GNOME notification. Studio comes forward at its source session; repeated activation does not create duplicate windows. |
| Keyboard and IME | Type Latin text, Chinese candidates and emoji using the normal keyboard/input engine. Candidate selection and cancellation preserve committed text. Enter/Ctrl+Enter during composition must not send a partial draft. With composition finished, Shift+Enter adds a newline. Enter and Ctrl+Enter send when no suggestion is selected. |
| Pointer, layout and selection | Drag the split divider, scroll a large Markdown report, select/copy text and use table paging/column controls. Menus remain reachable and the composer keeps its draft. At narrow widths the document can occupy the pane; Close document restores the composer. |
| Session Map isolation | Use test conversations on two providers. Leave different drafts, open Session Map and change the current topic. Switch conversations twice with the panel open. Reopen the sidebar from the header if it collapses. Check the goal, current topic, progress and draft on each visit. Close the panel and check the draft again. |
| Archived sessions | With a disposable Codex profile, leave a draft in a session beyond the first page. Switch to Attention and search for the session. Hover over another conversation without clicking and verify that the original selection remains. Open Archived sessions, search separately and read a saved conversation. Verify that sending is unavailable. Use Back to sessions, check the original filter and draft, then reopen the archive and verify its search. Only in a disposable archive, restore the conversation and confirm the editor opens for that record. Repeat with a second configured backend. |
| Local workspace | Type a draft. Check the bottom-left menu before opening a browser. Compare the badge with Global favorites. Open Archived sessions, filter the list and use Back to sessions. Check that the archive badge stays hidden until the last page, then counts visible records independent of search. Leave while a request is in flight and verify the draft after it finishes. Repeat from OpenCode and check the draft. Open Browser and switch to Downloads. Keep typing in chat. Check Back, Escape, Hide and reopening from the main menu with the sidebar collapsed. Confirm the draft and tab survive. Check the browser status in the menu and its accessible description when shown and hidden. |
| Settings | Open Settings with Ctrl+, and move between General, Chat, Typography, Translation, Backends and Comments. Narrow and widen the window. Check keyboard navigation, selection, scrolling and action reachability. Use a disposable profile to save a template containing `{{annotations}}` and `{{additional}}`. Change categories with unsaved text and choose Keep editing on close. Verify Insert into message includes your saved wording and leaves the comment intact. Restore defaults and save explicitly. |
| Files | Expand a folder, filter by part of a filename and open a document. Closing it should return to the same expanded and filtered tree. Check the system file-manager handoff on a disposable project. |
| Terminal | Type `echo $$`, hide the pane with ×, open a document, then reopen Terminal. Check the PID, focus, scrollback and resizing. Try Cancel on Restart, Stop and window close. Only confirm when it is safe to end the shell. |
| Downloads | Save a disposable file with a long Chinese filename. Check the real GNOME chooser and Show in Files in Nautilus. Cancel a second transfer, try a name that exists, then clear finished records. The saved bytes and the existing file must remain intact. |
| Document drag | Start with a draft. Select the whole preview of a short document with math and a table of more than 50 rows. Drag from the first letter of a selected heading and then from its leading edge. Check the draft, TeX, TSV and last row after each drop. Nothing should send automatically. |
| Feedback | If a connection error appears, check that the error action and close icon stay above the editor as it grows. Check on both a wide desktop and a compact dark layout. Copy the error and verify the draft is unchanged. |
| Linked Markdown | Scroll with the wheel and confirm the footer follows a visible paragraph. Check the file size, reload, then follow a link near the end of the document. Back restores the visible passage and chat draft. Repeat after modifying the destination. Check Cancel, Discard and Save with copies. |
| Multiline Markdown table | Open a document with a long cell containing bare inline `<br>` breaks, CJK and emoji. Check the bounded preview. Choose Read full cell, jump to the last text page and copy the whole value. Check the first and last lines in a local text editor, close the cell and verify the source line, table page and chat draft. Repeat at a narrow width. |
| Visible columns | On a later page, resize a column and open Columns. Clear the draft, filter names, check a subset, press Escape and reopen. Check focus returns to Columns and the live table stays unchanged. Apply, then swap just the second column. Check headers, widths, row values, chart fields and the first row. Reset column widths and resize the pane. Repeat in Markdown SQL results and with large Chinese text. |
| Table paging | Open a 51-row Markdown table. Resize the workspace near the toolbar wrap point. Click Next, Previous and enter page 2. Check both axes of the arrows, the location of SQL and Chart, and the paragraph below the table. Repeat with larger text. |
| Router response | In Current requests, read an earlier prompt while an already-routed request finishes. Keep a draft. Use View response and Return to reading position. Check draft and scroll position. Return from a long reply before reaching the end and check that its reminder remains. Scroll to its end in the active window and check the receipt. Switch history pages and check that Return clears. |
| Chart settings | Choose Vertical columns, a label column or Row number, and a different numeric column. Update the chart and compare Copy chart data with those two fields. Try a text field and select a number again. Cancel Export chart as SVG, then export to a new local .svg file. Verify the labels, signs and draft. Existing paths must stay unchanged. |
| Inline charts | Toggle Chart and Grid in the reader, SQL results and a CSV file. Check positive and negative values, the selected page and the position of the next heading. In Markdown SQL, hide the only numeric field and confirm the chart offers no values. |
| Long cell search | Search for a distinctive phrase near the end of a long body cell. Open Read full cell. Check the matching page, the visible selection and Copy complete cell text. Close the dialog and confirm the source line, table position and chat draft. Repeat at a large text size. |
| Wide Markdown table | Hide a column, search for a value there and then in the last column. Confirm the cell is visible, adjacent pages do not overlap, Source opens on the matching line and the original column filter returns on a different search. |
| Returning to a conversation | Leave a draft at the newest turn, switch sessions and return with the keyboard. Check the draft and turn counter. Scroll up during a response and verify that new output leaves the reading position alone. |
| Real file dialogs | Open and cancel the GNOME file chooser; save an edit to the document copy. Cancel leaves the current view usable and no pending operation blocks closing it. |
| Physical monitors and appearance | Move/maximize the window on the monitors and scales normally used. Check dark/light appearance, larger text, CJK/emoji, menus and dialogs for clipping or lost focus. |
| Orca and speech | With the normal screen-reader setup, navigate the composer, menus and document controls by keyboard. Tab into the body in each mode. Listen for Preview, Document source or Source editor and verify the read-only distinction. Repeat in Chinese and check speech clarity. |
| Resume and monitor changes | After a normal suspend/resume or monitor change, confirm that the window redraws, the draft/source position survives, and the connection can recover. |
| Configured providers | In the disposable session, send two ordinary messages with the configured provider. Each finishes and permits the next message without manual Stop. |

## Result record

Record Ubuntu and GNOME versions, `$XDG_SESSION_TYPE`, monitor scales, input
engine and the package manifest above. For a failure, include the action,
expected/actual behavior and the relevant terminal lines. For a large-document
failure, include its size and whether Preview, Source or Edit was active.
Keep Not run entries explicit. Passing this checklist is separate from publishing
the branch and running remote platform CI.
