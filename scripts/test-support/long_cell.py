"""Compare a generated long cell through public GTK actions on a private display."""
import os
from pathlib import Path
import subprocess
import sys
import time


def value():
    return "\n".join(f"Check {i:04} · 中文 😀 " + "a" * 80 for i in range(1900)) + " END"


def search_value():
    return "\n".join(
        f"Case {i:04} · 充电电流核对 😀  Compare the observed current with the "
        "configured limit before restoring the supply."
        for i in range(1900)
    ) + "  恢复供电前复核 · Check the final reading"


def document(content=None):
    return (
        "# Validation report\r\n\r\n| Case | Details | Status |\r\n|---|---|---|\r\n"
        "| 338 | Before | Passed |\r\n"
        f"| 339 | {(content or value()).replace(chr(10), '<br>')} | Pending |\r\n"
        "| 340 | After | Passed |\r\n\r\n## Results\r\n"
    ).encode()


def visible_selection(client, dialog, expected, needle):
    """Check both ends of a selected suffix in the actual GtkTextView viewport."""
    view = client.find(lambda n: n.get_role_name() == 'text' and client.showing(n)
                       and client.within(n, dialog) and not n.get_state_set().contains(
                           client.api.StateType.EDITABLE) and needle in (client.contents(n) or ''))
    if not view:
        return False
    iface = view.get_text_iface()
    if client.api.Text.get_n_selections(iface) != 1:
        return False
    selection = client.api.Text.get_selection(iface, 0)
    text = client.contents(view)
    if text[selection.start_offset:selection.end_offset] != needle:
        return False
    assert len(text.encode()) <= 8192 and expected.endswith(text)
    coords = client.api.CoordType.WINDOW
    viewport = view.get_component_iface().get_extents(coords)
    for offset in (selection.start_offset, selection.end_offset - 1):
        glyph = client.api.Text.get_character_extents(iface, offset, coords)
        if not (glyph.height > 0 and viewport.y <= glyph.y
                and glyph.y + glyph.height <= viewport.y + viewport.height):
            return False
    return len(text.encode())


def search(client, controls, focus, keys, capture, zh, *, stress=False):
    def tr(en, cn):
        return cn if zh else en

    expected = value() if stress else search_value()
    needle = expected[-38:] if stress else "恢复供电前复核 · Check the final reading"
    client.click(tr('Search document', '搜索文档'))
    query = client.wait('document search', lambda: client.find(lambda n:
        n.get_name() == tr('Search exact source text', '精确搜索原文') and client.showing(n)
        and n.get_editable_text_iface()))
    focus(query)
    client.edit(query, needle)
    keys([0xff0d])
    result = client.wait('result on source line 6', lambda: client.find(lambda n:
        client.showing(n) and n.get_role_name() == 'button' and n.get_name().startswith('6 · ')))
    client.activate(result)
    client.wait('source footer', lambda: client.find(lambda n: client.showing(n)
                and n.get_name().endswith(tr(' · Line 6', ' · 第 6 行'))))
    show = tr('Read full cell', '阅读完整单元格')
    client.wait('matched cell', lambda: client.text(show))
    capture('cell-search-table')
    client.click(show)
    title = tr('Source line 6', '源文件第 6 行')
    dialog = client.wait('source identity', lambda: client.text(title))
    while dialog and dialog.get_role_name() not in ('dialog', 'frame', 'window'):
        dialog = dialog.get_parent()
    assert dialog
    client.wait('localized cell page', lambda: client.find(lambda n:
        client.showing(n) and client.within(n, dialog) and n.get_role_name() == 'label'
        and n.get_name().startswith(tr('Page ', '第 ')) and '/' in n.get_name()))
    try:
        page = client.wait('visible selected suffix', lambda: visible_selection(
            client, dialog, expected, needle), seconds=8)
    finally:
        capture('cell-search-hit')
    client.click(tr('Copy complete cell text', '复制完整单元格文本'), dialog)
    client.wait('complete copy', lambda: controls.clipboard_text() == expected, seconds=6)
    client.click('Close', dialog)
    client.wait('returned to matching row', lambda: not client.text(title) and client.text(show))
    return dict(pageBytes=page, selectedBytes=len(needle.encode()), selectionVisible=True,
                clipboardBytes=len(expected.encode()), chinese=zh)


SPLIT_START = '检查电流 😀 '
SPLIT_END = '确认供电状态'


def split_value(math):
    # The final whitespace before the page limit belongs to the search.
    limit = 4096 if math else 8192
    line = "稳态测试 · 供电稳定后采样，记录目标电流与实际电流。\n"
    prefix = line * ((limit - 70) // len(line.encode()))
    fill = (limit - 40 - len(prefix.encode()) - len(SPLIT_START.encode())) // 3
    return (prefix + '测' * fill + SPLIT_START + SPLIT_END +
            '。充电完成后核对电池端电压与诊断记录。\n' + line * 240 +
            ('Current $I = U/R$' if math else 'Complete'))


def split_search(client, controls, keys, shot, zh):
    def tr(en, cn):
        return cn if zh else en

    client.click(tr('Read full cell', '阅读完整单元格'))
    dialog = client.wait('source identity', lambda: client.text(tr('Source line 6', '源文件第 6 行')))
    while dialog.get_role_name() not in ('dialog', 'frame', 'window'):
        dialog = dialog.get_parent()

    def page(fragment):
        return client.find(lambda n: n.get_role_name() in ('text', 'label') and client.showing(n)
                           and client.within(n, dialog) and not n.get_state_set().contains(
                               client.api.StateType.EDITABLE) and fragment in (client.contents(n) or ''))

    def selection(node):
        iface = node.get_text_iface()
        if client.api.Text.get_n_selections(iface) != 1:
            return ''
        sel = client.api.Text.get_selection(iface, 0)
        return client.contents(node)[sel.start_offset:sel.end_offset]

    first = client.wait('first text page', lambda: page(SPLIT_START))
    assert client.contents(first).endswith(SPLIT_START)
    assert first.get_role_name() == ('label' if zh else 'text')
    keys([0xffe3, ord('f')])
    entry = client.wait('cell find entry', lambda: client.find(lambda n:
        n.get_editable_text_iface() and client.within(n, dialog) and client.showing(n)
        and n.get_state_set().contains(client.api.StateType.EDITABLE)))
    client.edit(entry, SPLIT_START + SPLIT_END)

    def selected(fragment):
        node = page(fragment)
        return node and selection(node) == fragment

    notice = tr('match continues on next page', '匹配内容延续至下一页')
    client.wait('selected match start', lambda: selected(SPLIT_START) and client.text(notice))
    pager = [('First text page', '文本首页'), ('Previous text page', '上一页文本'),
             ('Next text page', '下一页文本'), ('Last text page', '文本末页')]
    boxes = [client.wait('pager button', lambda: client.find(lambda n:
             n.get_name() == tr(*name) and n.get_role_name() == 'button'
             and client.within(n, dialog) and client.showing(n))).get_component_iface()
             .get_extents(client.api.CoordType.WINDOW) for name in pager]
    assert len({(b.y, b.height) for b in boxes}) == 1
    assert all(a.x + a.width <= b.x for a,b in zip(boxes, boxes[1:]))
    shot('split-start')
    client.click(tr('Next text page', '下一页文本'), dialog)
    tail = client.wait('next page', lambda: page(SPLIT_END))
    assert client.contents(tail).startswith(SPLIT_END)
    client.wait('selected continuation', lambda: selected(SPLIT_END), seconds=4)
    assert not client.text(notice)
    shot('split-end')
    client.click(tr('Previous text page', '上一页文本'), dialog)
    client.wait('selected start on return', lambda: selected(SPLIT_START) and client.text(notice))
    shot('split-return')
    client.edit(entry, '')
    client.wait('empty query clears the match in place',
                lambda: not client.text(notice) and page(SPLIT_START)
                and not selection(page(SPLIT_START)))
    client.edit(entry, SPLIT_START + SPLIT_END)
    client.wait('restored split search', lambda: selected(SPLIT_START) and client.text(notice))
    client.edit(entry, 'no such reading')
    client.wait('no matches', lambda: client.text(tr('No matches found', '未找到匹配内容')))
    assert not client.text(notice), 'A failed query still promises a continuation'
    assert not selection(page(SPLIT_START)), 'A failed query retained the old hit'
    client.edit(entry, SPLIT_END)
    client.wait('new match starts at page boundary', lambda: selected(SPLIT_END))
    assert not client.text(notice)
    client.edit(entry, SPLIT_START + SPLIT_END)
    client.wait('return to split result', lambda: selected(SPLIT_START) and client.text(notice))
    client.click(tr('Next text page', '下一页文本'), dialog)
    client.wait('second continuation', lambda: selected(SPLIT_END))
    keys([0xff1b])  # Escape hands keyboard focus back to the visible selection.
    client.wait('selection after Escape', lambda: selected(SPLIT_END)
                and not client.find(lambda n: client.within(n, dialog) and client.showing(n)
                                    and n.get_state_set().contains(client.api.StateType.EDITABLE)))
    keys([0xffe3, ord('c')])
    client.wait('copy only visible selection', lambda: controls.clipboard_text() == SPLIT_END)
    client.click(tr('Last text page', '文本末页'), dialog)
    last = client.wait('unrelated page', lambda: page('Current' if zh else 'Complete'))
    assert not selection(last) and not client.text(notice)
    client.click(tr('Copy complete cell text', '复制完整单元格文本'), dialog)
    client.wait('whole cell', lambda: controls.clipboard_text() == split_value(zh))
    client.click('Close', dialog)
    return dict(continued=True, returned=True, unrelatedPageClear=True, completeCopy=True,
                queryReplaced=True, clearedMissing=True, clearedEmpty=True,
                escapeCopy=True, alignedPager=True, math=zh)


def interact(client, controls, *, sdk, capture=None):
    def button(name):
        return client.find(lambda n: "button" in n.get_role_name() and client.showing(n)
                           and client.sensitive(n) and n.get_name() == name)

    expected = value()
    show = "View full cell" if sdk else "Read full cell"
    copy = "Copy cell" if sdk else "Copy complete cell text"
    if not sdk:
        client.wait("table page", lambda: button(show) or button("Next table page"))
        if not button(show):
            client.click("Next table page")
    action = client.wait(show, lambda: button(show))
    if capture:
        capture("long-cell-preview")
    metrics = {}
    if not sdk:
        def label(prefix):
            return client.find(lambda n: n.get_role_name() == "label" and client.showing(n)
                               and n.get_name().startswith(prefix))

        def bounds(node):
            return node.get_component_iface().get_extents(client.api.CoordType.WINDOW)

        excerpt = client.wait("multiline excerpt", lambda: label("Check 0000"))
        assert "\nCheck 0001" in excerpt.get_name()
        box = bounds(excerpt)
        line = bounds(client.wait("single-line neighbor", lambda: label("Pending"))).height
        metrics = dict(excerptHeight=box.height, lineHeight=line, excerptWidth=box.width)
        assert 0 < box.height <= 5 * line + 5, metrics
    started = time.monotonic()
    client.activate(action)
    title = "Table 1 · Row 2 · Column 2" if sdk else "Source line 6"
    heading = client.wait("source identity", lambda: client.text(title))
    dialog = heading
    while dialog and dialog.get_role_name() not in ("dialog", "frame", "window"):
        dialog = dialog.get_parent()
    assert dialog is not None

    def read_only():
        return client.find(lambda n: n.get_role_name() == "text" and client.showing(n)
                           and not n.get_state_set().contains(client.api.StateType.EDITABLE)
                           and "Check 0000" in (client.contents(n) or ""))
    text = client.contents(client.wait("read-only cell", read_only))
    opened_ms = round((time.monotonic() - started) * 1000)
    if capture:
        capture("long-cell-full")

    def compare(actual, prefix=False):
        # Only the public synthetic fixture is allowed here.
        if not (expected.startswith(actual) if prefix else actual == expected):
            i = next((i for i, (a, b) in enumerate(zip(actual, expected)) if a != b),
                     min(len(actual), len(expected)))
            raise AssertionError(f"At character {i} got {actual[i:i+12]!r}, "
                                 f"expected {expected[i:i+12]!r}, {len(actual.encode())} bytes")

    compare(text, prefix=not sdk)
    if not sdk:
        assert len(text.encode()) <= 8192
        client.click("Last text page", dialog)

        def last_page():
            return client.find(lambda n: n.get_role_name() == "text" and client.showing(n)
                               and client.within(n, dialog) and (client.contents(n) or "").endswith(" END"))

        tail = client.contents(client.wait("last page", last_page))
        assert expected.endswith(tail) and len(tail.encode()) <= 8192
        if capture:
            capture("long-cell-last")

    # SDK also has a table toolbar copy action for the focused (first) cell.
    # Operate only on the open dialog and wait for the clipboard owner change.
    client.click(copy, dialog)
    client.wait("whole UTF-8 value on private clipboard",
                lambda: controls.clipboard_text() == expected, seconds=6)
    client.click("Close", dialog)
    client.wait("returned to original table", lambda: not client.text(title) and button(show))
    return dict(fullCell=True, sourceIdentity=True, clipboardBytes=len(expected.encode()),
                firstViewBytes=len(text.encode()), openedMs=opened_ms, **metrics)


def sdk_case(command):
    from native_accessibility import Client
    from private_wayland import OwnedMutterInput
    fixture = "project/review.md" if os.environ.get("STUDIO_SDK_GATEWAY") else "review.md"
    assert Path(fixture).read_bytes() == document()
    controls = OwnedMutterInput()
    controls.enable_clipboard_reader()
    try:
        with subprocess.Popen(command, env=dict(os.environ, GTK_A11Y="atspi",
                                               STUDIO_SDK_CELL_DIALOG="1")) as child:
            client = Client(child)
            try:
                client.wait("SDK ready", lambda: Path("dialog-ready").is_file(), seconds=38)
                controls.focus_only_window()
                result = interact(client, controls, sdk=True)
                Path("dialog-done").touch()
                assert child.wait(timeout=10) == 0
                Path("dialog-verified").write_text(str(result["clipboardBytes"]))
                print("SDK full cell", result, flush=True)
            finally:
                if child.poll() is None:
                    child.terminate()
                    try:
                        child.wait(timeout=4)
                    except subprocess.TimeoutExpired:
                        child.kill()
    finally:
        controls.close()


if __name__ == "__main__":
    sdk_case(sys.argv[1:])
