#!/usr/bin/env python3
"""Packaged large Markdown through installed GNOME controls, never app hooks.

Only copied/generated documents and fake providers are used. Input and clipboard
are restricted to the owned compositor; the ordinary desktop entry opens files.
"""
import argparse
import hashlib
import importlib.util
import json
import os
from pathlib import Path
import re
import resource
import shutil
import subprocess
import sys
import tempfile
import time

sys.dont_write_bytecode = True
REPO = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(REPO / 'scripts/test-support'))
from native_accessibility import Client
from private_wayland import OwnedMutterInput, isolated_environment
from memory_sampler import ProcessMemory

spec = importlib.util.spec_from_file_location('large_release_runtime', REPO / 'scripts/smoke-gnome-router-runtime.py')
runtime = importlib.util.module_from_spec(spec)
spec.loader.exec_module(runtime)
spec = importlib.util.spec_from_file_location('large_release_outputs', REPO / 'scripts/smoke-gnome-outputs.py')
outputs = importlib.util.module_from_spec(spec)
spec.loader.exec_module(outputs)
HISTORY = 'Private reader history.'
DRAFT = 'Unsent installed large-reader draft 中文😀 '
FINAL = 'Unique final context 中文😀.'
SAVED = FINAL + ' Explicitly saved.'


def digest(path, replacement=None):
    value = hashlib.sha256()
    with path.open('rb') as stream:
        for line in stream:
            value.update(line.replace(*replacement) if replacement else line)
    return value.hexdigest()


def headings(path):
    with path.open(encoding='utf-8') as stream:
        return [(line, text.rstrip('\r\n').removeprefix('## '))
                for line, text in enumerate(stream, 1) if text.startswith('## ')]


def generate(path):
    with path.open('wb') as stream:
        stream.write(b'# Installed large Markdown\n\nBounded native reading.\n\n## Wide table\n\n')
        stream.write(('| ' + ' | '.join(f'Field {n:02}' for n in range(12)) + ' |\n').encode())
        stream.write(('|' + '---|' * 12 + '\n').encode())
        rows = 0
        while stream.tell() <= 32 * 1024 * 1024:
            cells = [f'row-{rows:06}-col-{col:02} ' + 'context 中文 ' * 8 for col in range(12)]
            stream.write(('| ' + ' | '.join(cells) + ' |\n').encode())
            rows += 1
        stream.write(('\n## Final section\n\n' + FINAL + '\n').encode())
    return rows


def run(bundle, root):
    import gi
    gi.require_version('GioUnix', '2.0')
    from gi.repository import Gio, GioUnix
    prefix = root / 'installed large 中文 % test'
    native = prefix / 'bin/codex-thread-studio-gnome'
    gateway = prefix / 'bin/codex-thread-studio-gateway'
    metadata = json.loads((root / 'fixtures.json').read_text())
    controlled = OwnedMutterInput()
    controlled.enable_clipboard_reader()
    log = (root / 'app.log').open('w')
    launch_time = time.monotonic()
    timing = metadata.get('openingOnly') or metadata.get('coldOnly')
    command = [str(native)]
    if not metadata.get('openingOnly'):
        command.append(str(root / 'project/reference.md'))
    child = subprocess.Popen(command, cwd=root, env=os.environ, stdout=log, stderr=log)
    memory = ProcessMemory(child.pid, gateway, include_web_content=True)
    desktop = Client(child)
    step = 'startup'
    measurements = []
    reference_cell = None

    def wait(name, test, seconds=40):
        nonlocal step
        step = name
        (root / 'step.txt').write_text(name)
        return desktop.wait(name, test, seconds)

    def button(name):
        return desktop.find(lambda node: node.get_name() == name and desktop.showing(node)
                            and desktop.sensitive(node) and 'button' in node.get_role_name())

    def ready():
        return button('Reading mode') or (button('Preview') and button('Source') and button('Edit'))

    def status():
        return desktop.find(lambda node: node.get_role_name() == 'label' and desktop.showing(node)
                            and re.fullmatch(r'\d+ lines · \d+(?:[.,]\d+)?\s(?:B|kB|MB) · Line \d+(?: · Unsaved)?', node.get_name()))

    def editor(editable, marker):
        return desktop.find(lambda node: node.get_role_name() == 'text' and desktop.showing(node)
                            and node.get_state_set().contains(desktop.api.StateType.EDITABLE) == editable
                            and marker in (desktop.contents(node) or ''))

    def outline(title, line):
        # Each call opens and closes the pane. Virtualized outline rows outside
        # the viewport are deliberately absent from the accessibility tree.
        before = wait('outline initial line', status).get_name()
        desktop.click('Table of contents')
        def heading_row(node):
            if not desktop.showing(node) or node.get_role_name() != 'label':
                return None
            parent = node.get_parent()
            while parent and parent.get_role_name() in ('panel', 'grouping'):
                parent = parent.get_parent()
            return parent if parent and parent.get_role_name() == 'list item' else None

        def item():
            node = desktop.find(lambda n: n.get_name() == title and heading_row(n))
            return heading_row(node) if node else None

        label = wait('realized outline row', lambda: desktop.find(lambda node:
            node.get_name() in metadata[filename]['headingLabels'] and heading_row(node)))
        outline_list = heading_row(label).get_parent()
        for _ in range(80):
            if desktop.find(lambda node: node.get_state_set().contains(desktop.api.StateType.FOCUSED)
                            and desktop.within(node, outline_list)):
                break
            keys([0xff09])
        else:
            raise RuntimeError('Owned outline list was not keyboard reachable')
        keys([0xff50])  # Home, then native Down realizes and selects model rows.
        for _ in range(512):
            row = item()
            if row and row.get_state_set().contains(desktop.api.StateType.SELECTED):break
            keys([0xff54])
        else:
            raise RuntimeError(('Native outline heading was not selected', title))
        # Browsing the list must not move the document until activation.
        footer = status()
        assert footer.get_name() == before
        # Time just Return to the updated native footer. Reuse the existing
        # accessible, avoiding a traversal of every table cell for each poll.
        activation_start = time.monotonic()
        keys([0xff0d])  # Return activates the focused list item.
        def arrived():
            footer.clear_cache()
            return desktop.showing(footer) and footer.get_name().endswith(f'Line {line}')
        desktop.wait('activated outline footer', arrived, seconds=15)
        activation_ms = round((time.monotonic() - activation_start) * 1000)
        with (root/'outline-actions.jsonl').open('a') as log:
            log.write(json.dumps(dict(title=title,line=line,nativeKeyboard=True,activated=True),ensure_ascii=False)+'\n')
        wait('outline destination source line', lambda: ready() and status()
             and status().get_name().endswith(f'Line {line}'))
        desktop.click('Table of contents')
        return activation_ms

    def keys(values):
        for value in values:
            controlled.call('NotifyKeyboardKeysym', controlled.GLib.Variant('(ub)', (value, True)))
        time.sleep(.06)
        for value in reversed(values):
            controlled.call('NotifyKeyboardKeysym', controlled.GLib.Variant('(ub)', (value, False)))

    def text_action(node, name):
        interface = node.get_action_iface()
        names = [desktop.api.Action.get_action_name(interface, n)
                 for n in range(desktop.api.Action.get_n_actions(interface))]
        assert desktop.api.Action.do_action(interface, names.index(name))

    def table_range():
        label = desktop.find(lambda node: node.get_role_name() == 'label' and desktop.showing(node)
                             and re.fullmatch(rf"\d+–\d+ of {metadata['rows']} rows", node.get_name()))
        return list(map(int, re.match(r'(\d+)–(\d+)', label.get_name()).groups())) if label else None

    def preview_text(value):
        return desktop.find(lambda node: desktop.showing(node) and node.get_role_name() == 'text'
                            and node.get_name() == 'Preview' and value in (desktop.contents(node) or '')) or desktop.text(value)

    def search_line(needle, line):
        desktop.click('Search document')
        field = wait('outline search input', lambda: desktop.find(lambda node:
            desktop.showing(node) and node.get_name() == 'Search exact source text'
            and node.get_editable_text_iface()))
        for _ in range(80):
            field.clear_cache()
            if field.get_state_set().contains(desktop.api.StateType.FOCUSED):
                break
            keys([0xff09])
        else:
            raise RuntimeError('Outline search not reachable by keyboard')
        desktop.edit(field, needle)
        keys([0xff0d])
        result = wait('exact table search result', lambda: desktop.find(lambda node:
            desktop.showing(node) and node.get_role_name() == 'button'
            and node.get_name().startswith(f'{line} · ')))
        desktop.activate(result)
        wait('table search line', lambda: status() and status().get_name().endswith(f'Line {line}'))

    def check_reference_cell(path, line, column):
        # Opt-in fixture contract: plain pipe-delimited cells with literal <br>
        # breaks and a unique suffix on this line. Never log private text.
        with path.open(encoding='utf-8') as stream:
            row = next(text for i, text in enumerate(stream, 1) if i == line)
        cells = row.rstrip().split('|')
        assert not cells[0] and not cells[-1] and 0 < column < len(cells) - 1
        cell = cells[column].strip()
        expected = cell.replace('<br>', '\n')
        needle = cell[-78:]
        assert len(expected.encode()) > 16384 and needle in expected and len(needle.encode()) <= 256
        assert row.count(needle) == 1
        search_line(needle, line)
        action = wait('open matched full cell', lambda: button('Read full cell'))
        started = time.monotonic()
        desktop.activate(action)
        title = wait('matched cell source identity', lambda: desktop.text(f'Source line {line}'))
        dialog = title
        while dialog and dialog.get_role_name() not in ('dialog', 'frame', 'window'):
            dialog = dialog.get_parent()
        assert dialog

        from long_cell import visible_selection
        page_bytes = wait('exact selected suffix on final text page',
                          lambda: visible_selection(desktop, dialog, expected, needle), seconds=8)
        elapsed = round((time.monotonic() - started) * 1000)
        desktop.click('Copy complete cell text', dialog)
        wait('full private clipboard', lambda: controlled.clipboard_text() == expected, seconds=8)
        desktop.click('Close', dialog)
        wait('return to matching table', lambda: not desktop.showing(dialog) and
             status() and status().get_name().endswith(f'Line {line}'))
        return dict(line=line, column=column, selectedBytes=len(needle.encode()),
                    selectionVisible=True, pageBytes=page_bytes, clipboardBytes=len(expected.encode()), observedMs=elapsed)

    def search_table(column, *, check_paging=False):
        # The first eight source lines precede the body. Search body row 119.
        needle = f'row-000119-col-{column:02} context 中文 '
        search_line(needle, 128)
        expected_columns = 12 if column == 1 else 11
        size = min(50, 512 // expected_columns)
        first = 119 // size * size + 1
        wait('numbered page containing search hit', lambda: table_range() == [first, first + size - 1])
        wait('only the matching column is revealed', lambda: desktop.text(f'Columns {expected_columns}/12'))
        geometry = {}
        def visible_match():
            cell = desktop.find(lambda node: desktop.showing(node) and node.get_role_name() == 'label'
                                and needle in node.get_name())
            if not cell:
                return False
            box = cell.get_component_iface().get_extents(desktop.api.CoordType.WINDOW)
            parent = cell.get_parent()
            clips = 0
            while parent:
                if parent.get_role_name() == 'scroll pane':
                    bounds = parent.get_component_iface().get_extents(desktop.api.CoordType.WINDOW)
                    geometry[clips] = [(r.x, r.y, r.width, r.height) for r in (box, bounds)]
                    if not (bounds.y <= box.y < bounds.y + bounds.height
                            and 0 < box.width and bounds.x <= box.x < box.x + box.width <= bounds.x + bounds.width):
                        return False
                    clips += 1
                parent = parent.get_parent()
            return clips >= 1
        try:
            wait(f'matched column {column} visible in viewport', visible_match, seconds=10)
        finally:
            with (root / 'search-bounds.jsonl').open('a') as log:
                print(json.dumps(dict(column=column, bounds=geometry)), file=log)
        if check_paging:
            desktop.click('Next table page')
            wait('adjacent search page', lambda: table_range() == [first + size, first + size * 2 - 1])
            desktop.click('Previous table page')
            wait('return to numbered page', lambda: table_range() == [first, first + size - 1])
            # Paging clears the search target. Reopen it before testing the exact Source anchor.
            return
        desktop.reading_mode('Source')
        source = wait('table search Source', lambda: ready() and editor(False, needle))
        assert desktop.contents(source).startswith('| row-000119-col-00')
        desktop.reading_mode('Preview')
        wait('return from search Source', lambda: ready() and status())

    def uncheck_column(name):
        check = wait('column checkbox: ' + name, lambda: desktop.find(lambda node:
            node.get_name() == name and node.get_role_name() == 'check box' and desktop.showing(node)))
        # GtkCheckButton does not expose a named click action in this GTK build.
        # Use ordinary Tab/Space on the verified owned compositor instead.
        for _ in range(24):
            focused = desktop.find(lambda node: node.get_state_set().contains(desktop.api.StateType.FOCUSED))
            parent = check.get_parent()
            if focused and (desktop.within(focused, check)
                            or (parent and parent.get_role_name() == 'list item' and desktop.within(focused, parent))):
                keys([0x20])
                return
            keys([0xff09])
        raise RuntimeError(('Column checkbox is not keyboard reachable', name))

    try:
        started = time.monotonic()
        wait('selected fake conversation', lambda: desktop.text('Native target'))
        controlled.focus_only_window()
        composer = wait('composer', lambda: desktop.find(lambda node:
            node.get_name() == 'Write a message. Enter sends; Shift+Enter starts a new line.'
            and desktop.showing(node) and node.get_editable_text_iface()))
        desktop.edit(composer, DRAFT)
        composer_ms = round((time.monotonic() - launch_time) * 1000)
        if metadata['openingOnly']:
            wait('history before file activation', lambda: desktop.contains_text(HISTORY))
        entry = GioUnix.DesktopAppInfo.new_from_filename(str(
            prefix / 'share/applications/io.github.messon007.codexthreadstudio.Gnome.desktop'))
        assert entry
        # Normal runs open the reference at startup. For isolated timing,
        # activate the same file only after the conversation accepts a draft.
        files = [('reference.md', metadata['referenceTitle'], False)]
        if not timing:
            files.extend([('large.md', 'Installed large Markdown', True),
                          ('large-crlf.md', 'Installed large Markdown', True)])
        for filename, title, writable in files:
            path = root / 'project' / filename
            if writable or metadata.get('openingOnly'):
                started = time.monotonic()
                assert entry.launch([Gio.File.new_for_path(str(path))], None)
            wait('initial bounded Preview: ' + filename, lambda: ready() and status()
                 and preview_text(title) and desktop.find(lambda node: desktop.showing(node)
                 and node.get_role_name() == 'label' and node.get_name() == filename), seconds=60)
            assert f' · {controlled.GLib.format_size(path.stat().st_size)} · ' in status().get_name()
            continuous = preview_text(title).get_role_name() == 'text'
            opened = round((time.monotonic() - started) * 1000)
            if timing:
                preview_ms = round((time.monotonic() - launch_time) * 1000)
                # A slow profile can leave chat history loading after the
                # composer and the document are already usable.
                wait('visible assistant history beside Preview', lambda: desktop.contains_text(HISTORY))
                history_ms = round((time.monotonic() - launch_time) * 1000)
                assert desktop.contents(composer) == DRAFT
                assert digest(path) == metadata[filename]['sha256']
                break
            desktop.reading_mode('Source')
            source = wait('bounded initial Source', lambda: ready() and editor(False, '# ' + title))
            text = desktop.contents(source)
            if filename == 'large-crlf.md':
                assert '\r\n' in text, 'Source normalized the saved CRLF bytes'
            assert 0 < len(text.encode()) < 1024 * 1024, 'Source loaded the whole large document'
            assert path.stat().st_size > 4 * 1024 * 1024 and digest(path) == metadata[filename]['sha256']
            if writable:
                # Exercise a real page motion after the first wrapped layout.
                # A moving caret alone cannot prove that the viewport moved.
                for _ in range(50):
                    if source.get_state_set().contains(desktop.api.StateType.FOCUSED):
                        break
                    keys([0xff09])
                else:
                    raise RuntimeError('Source was not keyboard reachable')
                def first_y():
                    return desktop.api.Text.get_character_extents(
                        source.get_text_iface(), 2, desktop.api.CoordType.WINDOW).y
                # The initial page includes GtkTextView's 12px top margin.
                # Ctrl+Home reveals the first glyph at the viewport edge when
                # offscreen, but does not move it if it is already visible.
                # Compare two actual round trips, checking visibility each time.
                viewport = source.get_component_iface().get_extents(desktop.api.CoordType.WINDOW)
                initial = first_y()
                assert viewport.y <= initial < viewport.y + 30, (viewport.y, initial)
                def round_trip():
                    start = first_y()
                    keys([0xff56])  # Page Down
                    wait('Source viewport moved', lambda: first_y() < start - 100, seconds=6)
                    time.sleep(.4)
                    down = first_y()
                    keys([0xffe3, 0xff50])  # Ctrl+Home
                    wait('Source caret at start', lambda:
                         desktop.api.Text.get_caret_offset(source.get_text_iface()) == 0, seconds=6)
                    time.sleep(.4)
                    end = first_y()
                    assert down < start - 100 and viewport.y <= end <= initial + 2, (start, down, end)
                    return down, end

                _, top = round_trip()
                down, returned = round_trip()
                with (root / 'source-scroll.jsonl').open('a') as trace:
                    print(json.dumps(dict(file=filename, initial=initial, start=top, down=down,
                                          end=returned, viewport=viewport.y)), file=trace)
                assert abs(returned - top) <= 2, (top, down, returned)
            desktop.reading_mode('Preview')
            wait('Preview restored', lambda: ready() and status())
            heading, line = metadata[filename]['lastHeading']
            jump_start = time.monotonic()
            activation_ms = outline(heading, line)
            jump_ms = round((time.monotonic() - jump_start) * 1000)
            desktop.reading_mode('Source')
            tail = wait('distant Source section', lambda: ready() and editor(False, '## ' + heading))
            tail_text = desktop.contents(tail)
            if filename == 'large-crlf.md':
                assert '\r\n' in tail_text, 'Distant Source normalized CRLF'
            assert len(tail_text.encode()) < 1024 * 1024
            if writable:
                assert FINAL in tail_text
                interface = tail.get_text_iface()
                begin = tail_text.index(FINAL)
                if desktop.api.Text.get_n_selections(interface):
                    assert desktop.api.Text.set_selection(interface, 0, begin, begin + len(FINAL))
                else:
                    assert desktop.api.Text.add_selection(interface, begin, begin + len(FINAL))
                text_action(tail, 'clipboard.copy')
                wait('independent Source clipboard', lambda: controlled.clipboard_text() == FINAL)
                expected = digest(path, (FINAL.encode(), SAVED.encode()))
                desktop.reading_mode('Edit')
                edit = wait('bounded distant Edit', lambda: ready() and editor(True, FINAL))
                edit_text = desktop.contents(edit)
                assert len(edit_text.encode()) < 1024 * 1024
                added = SAVED.removeprefix(FINAL)
                assert desktop.api.EditableText.insert_text(edit.get_editable_text_iface(),
                    edit_text.index(FINAL) + len(FINAL), added, len(added.encode()))
                updated = edit_text.replace(FINAL, SAVED)
                wait('normal native insertion', lambda: desktop.contents(edit) == updated)
                assert desktop.api.Text.set_caret_offset(edit.get_text_iface(), len(updated))
                assert desktop.api.Text.get_caret_offset(edit.get_text_iface()) == len(updated)
                desktop.reading_mode('Source')
                original_source = wait('dirty Source switch', lambda: ready() and editor(False, FINAL))
                assert SAVED not in desktop.contents(original_source), 'Source displayed unsaved edits'
                assert digest(path) == metadata[filename]['sha256'], 'View switch implicitly saved'
                desktop.reading_mode('Edit')
                wait('retained page edits', lambda: ready() and editor(True, SAVED))
                desktop.workspace_action('Save current page (Ctrl+S)', 'Close document')
                wait('explicit paged save', lambda: ready() and digest(path) == expected)
                desktop.reading_mode('Source')
                saved_source = wait('saved EOF Source context', lambda: ready() and editor(False, SAVED))
                if filename == 'large-crlf.md':
                    assert '\r\n' in desktop.contents(saved_source), 'Edit snapshot normalized raw Source'
                desktop.reading_mode('Edit')
                retained = wait('saved EOF Edit context', lambda: ready() and editor(True, SAVED))
                text_action(retained, 'text.undo')
                wait('EOF undo after save', lambda: desktop.contents(retained) == edit_text)
                assert digest(path) == expected, 'Undo wrote the saved document'
                text_action(retained, 'text.redo')
                wait('EOF redo after save', lambda: desktop.contents(retained) == updated)
                desktop.reading_mode('Preview')
                wait('saved reading view', lambda: ready() and preview_text(SAVED))
                outline('Wide table', metadata[filename]['tableLine'])
                first_rows = wait('bounded first table page', table_range)
                assert first_rows[0] == 1 and first_rows[1] <= 50 and first_rows[1] * 12 <= 512
                desktop.click('Next table page')
                next_rows = wait('next table page', lambda: table_range()
                                 if table_range() and table_range()[0] == first_rows[1] + 1 else None)
                desktop.click('Columns 12/12')
                uncheck_column('Field 01')
                desktop.click('Apply')
                wait('selected columns applied', lambda: desktop.text('Columns 11/12')
                     and button('Next table page'))
                assert table_range()[0] == next_rows[0], 'Column filtering reset the table position'
                search_table(1)
                search_table(11, check_paging=True)
                search_table(11)
            else:
                if metadata.get('referenceCell'):
                    desktop.reading_mode('Preview')
                    wait('reference Preview restored', lambda: ready() and status())
                    reference_cell = check_reference_cell(path, *metadata['referenceCell'])
                assert digest(path) == metadata[filename]['sha256']
            assert desktop.contents(composer) == DRAFT
            measurements.append(dict(file=filename, nativeContinuousPreview=continuous, bytes=path.stat().st_size,
                                     openObservedMs=opened, outlineObservedMs=jump_ms,
                                     outlineReturnToFooterMs=activation_ms,
                                     sourceWindowBytes=len(text.encode()), distantSourceBytes=len(tail_text.encode()),
                                     exactDestinationLine=line, explicitPagedEdit=writable))
        wait('application ready to exit', lambda: ready() and status())
        # The test already owns the only active window. Alt+Tab can start a
        # compositor grab that consumes the immediately following Alt+F4.
        keys([0xffe9, 0xffc1])
        child.wait(timeout=20)
        assert child.returncode == 0
    except BaseException:
        (root / 'failed-step.txt').write_text(step)
        (root / 'accessibility.json').write_text(json.dumps(desktop.describe(), ensure_ascii=False))
        pages = []
        for node in desktop.tree():
            if node.get_role_name() == 'text':
                pages.append(dict(name=node.get_name(), showing=desktop.showing(node),
                                  editable=node.get_state_set().contains(desktop.api.StateType.EDITABLE),
                                  text=(desktop.contents(node) or '')[:1024 * 1024]))
        (root / 'failed-text-pages.json').write_text(json.dumps(pages, ensure_ascii=False))
        raise
    finally:
        if child.poll() is None:
            child.terminate()
            child.wait(timeout=10)
        measured = memory.close()
        controlled.close()
        log.close()
    assert not runtime.starts(root), 'Reading started a model turn'
    assert measured['webContentProcessesObserved'] == 0, 'Native Markdown started a web content engine'
    assert not any(token in (root / 'app.log').read_text() for token in ['CRITICAL', 'panicked', 'Gtk-WARNING'])
    runtime.wait_for_provider_exit(root)
    if timing:
        result = dict(ok=True, installedPair=True, desktopEntryHandoff=metadata['openingOnly'],
                      draftRetained=True, modelTurns=0, memory=measured,
                      launchToHistoryDraftAndPreviewMs=history_ms,
                      launchToDraftMs=composer_ms, bytes=path.stat().st_size)
        if metadata['openingOnly']:
            result['activationToPreviewMs'] = opened
        else:
            # Includes selecting the chat and entering a draft. This observes
            # both surfaces ready via AT-SPI, not time to first paint.
            result['launchToDraftAndPreviewMs'] = preview_ms
        (root/'opening.json').write_text(json.dumps(result, indent=2))
        print(json.dumps(result), flush=True)
        return
    result = dict(ok=True, installedPair=True, applicationHooks=False, gatewayOverride=False,
                  desktopEntryHandoff=True, boundedSourceEdit=True, exactOutlineLines=True, sourceKeyboardScroll=True,
                  independentClipboard=True, explicitSaveOnly=True, tablePaging=True,
                  columnFilteringKeepsPage=True, tableSearchToSource=True, farColumnVisible=True,
                  columnFilterRestored=True, numberedPageAfterSearch=True, draftRetained=True, modelTurns=0,
                  memory=measured, referenceCell=reference_cell, measurements=measurements, artifacts=str(root))
    (root / 'large-reader.json').write_text(json.dumps(result, indent=2))
    print(json.dumps(result))


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('bundle', type=Path)
    parser.add_argument('--reference', type=Path)
    timing = parser.add_mutually_exclusive_group()
    timing.add_argument('--cold-only', action='store_true',
                        help='Launch with the reference and time readiness of both chat and Preview')
    timing.add_argument('--opening-only', action='store_true',
                        help='Time the reference through the desktop entry after chat is ready')
    parser.add_argument('--reference-cell', type=int, nargs=2, metavar=('LINE', 'COLUMN'),
                        help='Check a long plain table value ending in a searchable suffix (both 1-based)')
    parser.add_argument('--private-root', type=Path)
    args = parser.parse_args()
    resource.setrlimit(resource.RLIMIT_CORE, (0, 0))
    bundle = args.bundle.resolve()
    if args.private_root:
        return run(bundle, args.private_root)
    if not args.reference:
        parser.error('--reference is required for an actual large Markdown report')
    reference = args.reference.resolve(strict=True)
    assert reference.is_file() and 4 * 1024 * 1024 < reference.stat().st_size < 128 * 1024 * 1024
    if (args.opening_only or args.cold_only) and args.reference_cell:
        parser.error('timing runs do not test cell selection')
    base = Path(os.environ.get('STUDIO_NATIVE_QA_DIR') or REPO / 'target/gnome-native-smoke')
    base.mkdir(parents=True, exist_ok=True)
    root = Path(tempfile.mkdtemp(prefix='release-large-', dir=base))
    runtime.create_profile(root)
    source_hash = digest(reference)
    shutil.copyfile(reference, root / 'project/reference.md')
    documents = ['reference.md']
    metadata = dict(referenceCell=args.reference_cell, openingOnly=args.opening_only, coldOnly=args.cold_only)
    if not (args.opening_only or args.cold_only):
        rows = generate(root / 'project/large.md')
        with (root / 'project/large.md').open('rb') as source, (root / 'project/large-crlf.md').open('wb') as target:
            for line in source:
                target.write(line.replace(b'\n', b'\r\n'))
        metadata['rows'] = rows
        documents.extend(['large.md', 'large-crlf.md'])
    for filename in documents:
        path = root / 'project' / filename
        info = dict(sha256=digest(path))
        if not args.opening_only:
            hs = headings(path)
            info.update(lastHeading=[hs[-1][1], hs[-1][0]], headingLabels=[title for _,title in hs])
            if filename != 'reference.md':
                info['tableLine'] = 5
        metadata[filename] = info
    with reference.open(encoding='utf-8') as stream:
        metadata['referenceTitle'] = stream.readline().rstrip('\r\n').removeprefix('# ')
    (root / 'fixtures.json').write_text(json.dumps(metadata, indent=2))
    settings = root / 'config/codex-thread-studio/settings.json'
    preferences = json.loads(settings.read_text()); preferences['language'] = 'en-US'
    settings.write_text(json.dumps(preferences))
    (root / 'config/codex-thread-studio/gnome.json').write_text(json.dumps(dict(selectedBackend='codex', selectedSession='target')))
    (root / 'raw-items.json').write_text(json.dumps([
        dict(id='large-reader-history', type='agentMessage', text=HISTORY)]))
    for name, code in zip(['fake-codex.py', 'fake-opencode.py'], outputs.providers()):
        path = root / name; path.write_text(code); path.chmod(0o700)
    prefix = root / 'installed large 中文 % test'
    subprocess.run(['bash', str(REPO / 'scripts/install-gnome.sh'), str(bundle), str(prefix)], check=True)
    env = dict(os.environ, CODEX_THREAD_STUDIO_CODEX_BIN=str(root / 'fake-codex.py'),
               CODEX_THREAD_STUDIO_OPENCODE_BIN=str(root / 'fake-opencode.py'),
               CODEX_THREAD_STUDIO_BACKENDS_CONFIG=str(root / 'config/codex-thread-studio/backends.json'),
               CODEX_HOME=str(root / 'codex'), XDG_CONFIG_HOME=str(root / 'config'),
               XDG_DATA_HOME=str(root / 'data'), XDG_CACHE_HOME=str(root / 'cache'),
               XDG_DATA_DIRS=str(prefix / 'share') + ':/usr/local/share:/usr/share',
               READER_CACHE_DIR=str(root / 'reader-cache'), GDK_BACKEND='wayland', GTK_A11Y='atspi',
               G_DEBUG='fatal-criticals', GIO_USE_VFS='local', GIO_USE_VOLUME_MONITOR='unix')
    for key in list(env):
        if key.startswith('STUDIO_GNOME_SMOKE') or key in ['CODEX_THREAD_STUDIO_GATEWAY_BIN', 'STUDIO_GNOME_TEXT_FLOW_EXPERIMENT']:
            env.pop(key)
    with isolated_environment(env, headless=True) as private:
        subprocess.run(['dbus-run-session', '--', shutil.which('mutter') or 'mutter', '--headless',
                        '--wayland', '--no-x11', '--wayland-display', 'studio-test', '--virtual-monitor',
                        '1600x1000', '--', sys.executable, str(Path(__file__).resolve()), str(bundle),
                        '--private-root', str(root)], cwd=root, env=private, check=True, timeout=240)
    assert digest(reference) == source_hash, 'The original user report changed'


if __name__ == '__main__':
    main()
