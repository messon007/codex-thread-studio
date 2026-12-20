"""Exercise reader navigation with production controls in an owned GNOME Shell."""
import json
import subprocess
import time

FIRST = '跳转目标'
SOURCE = ('# Studio navigation\n\n'
          '[Same file](./index.md#%E8%B7%B3%E8%BD%AC%E7%9B%AE%E6%A0%87-1) · '
          '[Related document](notes/%E9%AA%8C%E8%AF%81.md?mode=review&part=2#details-1)\n\n'
          '## 跳转目标\n\nFirst occurrence\n\n' +
          ''.join(f'Project reading position {i:02} — 保存阅读上下文。\n\n' for i in range(36)) +
          '## 跳转目标\n\nSecond occurrence\n\n[Top](#studio-navigation) · [Read notes](notes/%E9%AA%8C%E8%AF%81.md?q=test#details-1)\n')
NOTES = '# Verification\n\n## Details\n\nEarlier checks.\n\n## Details\n\nRelease checks.\n\n[Stay](./%E9%AA%8C%E8%AF%81.md#details-1) · [Missing](#absent)\n'


def check(root, bundle, client, owned, keys, focus, shot, composer, click, chinese):
    labels = {
        'Document source': '文档源码', 'Source editor': '源码编辑器',
        'Back to index.md': '返回 index.md', 'Preview': '预览', 'Edit': '编辑', 'Source': '源码',
        'Close document': '关闭文档', 'Reload saved document': '重新加载已保存的文档',
        'Unsaved': '未保存', 'Cancel': '取消', 'Discard': '放弃', 'Save': '保存',
        'Document fragment target is unavailable': '找不到文档中的链接目标',
        'Save changes before opening another document?': '打开另一篇文档前保存修改？',
        'The current edit page has unsaved changes.': '当前编辑页有未保存的修改。',
    }
    def tr(name):
        return labels[name] if chinese else name

    base = root/'project'
    (base/'notes').mkdir()
    doc, linked = base/'index.md', base/'notes/验证.md'
    doc.write_text(SOURCE)
    linked.write_text(NOTES)
    role = client.api.StateType
    text = client.api.Text
    coords = client.api.CoordType.WINDOW
    report = {}
    def observed(key, value):
        report[key] = value
        (root/'visits.json').write_text(json.dumps(report, indent=2, ensure_ascii=False))

    def launch(path):
        subprocess.run([str(bundle/'codex-thread-studio-gnome'), str(path)],
                       check=True, timeout=15, capture_output=True)

    def visible(name):
        return client.find(lambda n: client.showing(n) and n.get_name() == tr(name))

    def preview(marker):
        return client.wait(marker, lambda: client.find(lambda n:
            n.get_role_name() == 'text' and n.get_name() == tr('Preview')
            and client.showing(n) and marker in (client.contents(n) or '')), seconds=8)

    def mode(name):
        client.reading_mode(tr(name), '阅读模式' if chinese else 'Reading mode')

    def enter(node, label):
        focus(node)
        pos = client.contents(node).index(label) + 1
        assert text.set_caret_offset(node.get_text_iface(), pos)
        keys([0xffe3, 0xff0d])

    def caret(node):
        return text.get_caret_offset(node.get_text_iface())

    def check_footer(path):
        count = path.stat().st_size
        size = f'{count} B' if count < 1000 else owned.GLib.format_size(count)
        marker = f' 行 · {size} · 第 ' if chinese else f' lines · {size} · Line '
        client.wait(f'file size for {path.name}', lambda: client.find(lambda n:
                    n.get_role_name() == 'label' and client.showing(n) and marker in n.get_name()))
        observed(path.name + 'Bytes', count)

    launch(doc)
    page = preview('Project reading position 35')
    client.wait('close', lambda: visible('Close document'))
    check_footer(doc)
    time.sleep(.4)
    # Wheel scroll leaves the keyboard caret at the original heading.
    rect = text.get_character_extents(page.get_text_iface(), 2, coords)
    point = click(client, owned, rect, 272)
    before = caret(page)
    for _ in range(12):
        owned.call('NotifyPointerAxisDiscrete', owned.GLib.Variant('(ui)', (0, 1)))
        time.sleep(.06)
    time.sleep(.5)
    def in_view(node):
        viewport = node.get_component_iface().get_extents(coords)
        content = client.contents(node)
        lines = []
        for i in range(36):
            off = content.index(f'Project reading position {i:02}')
            glyph = text.get_character_extents(node.get_text_iface(), off, coords)
            if glyph.height and viewport.y <= glyph.y < viewport.y + viewport.height:
                lines.append(i)
        return lines
    lines = in_view(page)
    observed('wheel', dict(pointer=point, before=before, after=caret(page), rows=lines))
    assert lines and min(lines) > 0 and before == caret(page), report
    # The insertion mark remains near the title. Only a visible source
    # paragraph is a valid position for the settled wheel viewport.
    source_lines = SOURCE.splitlines()
    visible_lines = [i for i, value in enumerate(source_lines, 1)
                     if any(value.startswith(f'Project reading position {row:02} ') for row in lines)]
    suffixes = tuple(f' · 第 {i} 行' if chinese else f' · Line {i}' for i in visible_lines)
    footer = client.wait('visible paragraph in footer', lambda: client.find(lambda n:
                    n.get_role_name() == 'label' and client.showing(n) and n.get_name().endswith(suffixes)))
    observed('wheelFooter', footer.get_name())
    shot('reading')
    client.workspace_action(tr('Reload saved document'), tr('Close document'),
                            '更多操作' if chinese else 'More actions')
    time.sleep(.7)
    page = preview('Project reading position 35')
    restored = in_view(page)
    observed('afterReload', restored)
    observed('reloadCaret', dict(offset=caret(page), excerpt=client.contents(page)[caret(page):caret(page)+48]))
    shot('reloaded')
    assert restored and abs(lines[0] - restored[0]) <= 1 and 0 not in restored, report
    enter(page, 'Same file')
    time.sleep(.6)
    page = preview('Second occurrence')
    expected = client.contents(page).rindex(FIRST)
    observed('sameFile', dict(expected=expected, actual=caret(page)))
    assert caret(page) == expected and visible('Close document'), report
    assert 35 in in_view(page) and 0 not in in_view(page), report
    shot('same-file')
    enter(page, 'Top')
    time.sleep(.5)
    page = preview('Same file')
    assert caret(page) == 0 and 0 in in_view(page)
    enter(page, 'Same file')
    time.sleep(.5)
    page = preview('Read notes')
    # Keep a non-trivial return location. Activate a visible link with the pointer.
    def follow_notes(page):
        off = client.contents(page).index('Read notes') + 2
        box = text.get_character_extents(page.get_text_iface(), off, coords)
        owned.call('NotifyKeyboardKeysym', owned.GLib.Variant('(ub)', (0xffe3, True)))
        try:
            click(client, owned, box, 272)
        finally:
            owned.call('NotifyKeyboardKeysym', owned.GLib.Variant('(ub)', (0xffe3, False)))

    follow_notes(page)
    other = preview('Release checks')
    client.wait('back action', lambda: visible('Back to index.md'))
    check_footer(linked)
    assert caret(other) == client.contents(other).rindex('Details')
    shot('linked')
    observed('queryAndDuplicateHeading', True)
    def open_editor():
        mode('Edit')
        return client.wait('editable document', lambda: client.find(lambda n:
            n.get_role_name() == 'text' and client.showing(n) and n.get_state_set().contains(role.EDITABLE)
            and 'Release checks' in (client.contents(n) or '')))

    edit = open_editor()
    changed = client.contents(edit).replace('Release checks.', 'Unsaved revision.')
    client.edit(edit, changed)
    client.wait('dirty', lambda: client.text(tr('Unsaved')))
    mode('Preview')
    other = preview('Stay')
    enter(other, 'Stay')
    time.sleep(.5)
    other = preview('Missing')
    assert not visible('Discard') and linked.read_text() == NOTES
    assert caret(other) == client.contents(other).rindex('Details')
    enter(other, 'Missing')
    client.wait('missing target notice', lambda: client.text(tr('Document fragment target is unavailable')))
    assert visible('Back to index.md')
    mode('Edit')
    edit = client.wait('in-memory revision', lambda: client.find(lambda n:
        n.get_role_name() == 'text' and client.showing(n) and client.contents(n) == changed))
    observed('sameFilePreservesUnsavedEdit', True)
    client.click(tr('Back to index.md'))
    client.wait('dirty switch', lambda: visible('Discard'))
    for label in ('Save changes before opening another document?', 'The current edit page has unsaved changes.',
                  'Save', 'Cancel'):
        client.wait(label, lambda: client.text(tr(label)))
    time.sleep(.3)
    destination = '接下来将打开“index.md”。' if chinese else 'Continue to “index.md”.'
    client.wait('localized destination', lambda: client.text(destination))
    observed('localizedDestination', True)
    shot('unsaved')
    client.click(tr('Cancel'))
    client.wait('cancel', lambda: not visible('Discard') and visible('Back to index.md'))
    assert client.contents(edit) == changed and linked.read_text() == NOTES
    client.click(tr('Back to index.md'))
    client.click(tr('Discard'))
    page = preview('Related document')
    client.wait('host close restored', lambda: visible('Close document'))
    check_footer(doc)
    assert not visible('Back to index.md')
    time.sleep(.55)
    returned = in_view(page)
    observed('afterBack', returned)
    assert 35 in returned and 0 not in returned, report
    shot('returned')
    assert client.contents(composer) == 'interface review' and linked.read_text() == NOTES and doc.read_text() == SOURCE
    observed('dirtyCancelDiscardAndDraft', True)
    # Repeat the same visit, then change the departed file on disk. A
    # successful save must return to the new revision without a stale jump.
    follow_notes(page)
    preview('Release checks')
    edit = open_editor()
    client.edit(edit, client.contents(edit).replace('Release checks.', 'Approved.'))
    client.wait('dirty before save', lambda: client.text(tr('Unsaved')))
    revised = SOURCE.replace('Studio navigation', 'Updated navigation')
    doc.write_text(revised)
    client.click(tr('Back to index.md'))
    client.wait('dialog', lambda: visible('Discard'))
    external = NOTES.replace('Release checks.', 'Edited elsewhere.')
    linked.write_text(external)
    client.click(tr('Save'))
    warning = ('磁盘上的文件已更改。你的修改仍在编辑器中，请先复制，再重新加载。' if chinese
               else 'The file changed on disk. Your edits are still here. Copy them before reloading.')
    client.wait('inline save conflict', lambda: not visible('Discard') and client.text(warning))
    assert linked.read_text() == external and 'Approved.' in client.contents(edit)
    assert visible('Back to index.md')
    shot('save-conflict')
    observed('conflictKeptEditAndVisit', True)
    linked.write_text(NOTES)
    client.click(tr('Back to index.md'))
    client.wait('retry dialog', lambda: visible('Discard'))
    client.click(tr('Save'))
    page = preview('Updated navigation')
    assert not client.text(warning)
    client.wait('final close restored', lambda: visible('Close document'))
    time.sleep(.55)
    assert caret(page) == 0 and 0 in in_view(page) and 35 not in in_view(page)
    assert linked.read_text() == NOTES.replace('Release checks.', 'Approved.')
    assert doc.read_text() == revised and client.contents(composer) == 'interface review'
    observed('saveAndChangedRevision', True)
    shot('revised')
    client.click(tr('Close document'))
    client.wait('reader closed', lambda: not visible('Close document'))
    # Scroll a read-only source view without moving the insertion mark.
    # On returning to Preview we should see the heading of the page we read.
    sections = base/'chapters.md'
    source = ''.join(f'## Section {i:02} 安装与验证\n\n' +
                     ''.join(f'Check {i:02}.{j:02} 结果记录\n\n' for j in range(14))
                     for i in range(6))
    sections.write_text(source)
    launch(sections)
    preview('Check 00.00')
    mode('Source')
    raw = client.wait('source chapters', lambda: client.find(lambda n: n.get_role_name() == 'text'
                      and client.showing(n) and client.contents(n) == source))
    time.sleep(.35)
    assert raw.get_name() == tr('Document source'), raw.get_name()
    observed('sourceName', raw.get_name())
    start = text.get_character_extents(raw.get_text_iface(), 4, coords)
    click(client, owned, start, 272)
    mark = caret(raw)
    for _ in range(22):
        owned.call('NotifyPointerAxisDiscrete', owned.GLib.Variant('(ui)', (0, 1)))
        time.sleep(.045)
    time.sleep(.55)
    viewport = raw.get_component_iface().get_extents(coords)
    def glyph_y(node, offset):
        return text.get_character_extents(node.get_text_iface(), offset, coords).y
    assert caret(raw) == mark and glyph_y(raw, mark) < viewport.y, mark
    rows = [i+1 for i, line in enumerate(source.splitlines()) if line
            and viewport.y <= glyph_y(raw, source.index(line)) < viewport.y+viewport.height]
    assert rows and rows[0] > 30, rows
    def current_footer():
        label = client.find(lambda n: n.get_role_name() == 'label' and client.showing(n)
                            and (' 行 · ' if chinese else ' lines · ') in n.get_name())
        return label.get_name() if label else ''

    def footer_at(line, total, dirty=False):
        value = current_footer()
        suffix = f' · 第 {line} 行' if chinese else f' · Line {line}'
        if dirty:
            suffix += ' · ' + tr('Unsaved')
        if value.startswith(f'{total} 行 · ' if chinese else f'{total} lines · ') and value.endswith(suffix):
            return value
    footer = current_footer()
    shot('source-wheel')
    mode('Preview')
    page = preview('Check 00.00')
    time.sleep(.55)
    header = client.contents(page)[caret(page):].splitlines()[0]
    observed('sourceWheel', dict(mark=mark, rows=rows, footer=footer, header=header))
    shot('source-preview')
    valid = [line for line in range(rows[0]-1, rows[-1]+2)
             if footer.endswith(f' · 第 {line} 行' if chinese else f' · Line {line}')]
    assert valid, report
    expected = next(line[3:] for line in reversed(source.splitlines()[:valid[0]]) if line.startswith('## '))
    assert header == expected and header.startswith('Section ') and not header.startswith('Section 00'), report
    bounds = page.get_component_iface().get_extents(coords)
    assert bounds.y <= glyph_y(page, caret(page)) < bounds.y + bounds.height, report
    mode('Source')
    raw = client.wait('source after preview', lambda: client.find(lambda n:
                      n.get_role_name() == 'text' and client.showing(n) and client.contents(n) == source))
    first = source[:source.index('## ' + header)].count('\n') + 1
    total = source.count('\n') + 1
    client.wait('return to section source', lambda: footer_at(first, total))
    time.sleep(.5)
    offset = source.index('Check ' + header.split()[1] + '.03') + 2
    click(client, owned, text.get_character_extents(raw.get_text_iface(), offset, coords), 272)
    line = source[:offset].count('\n') + 1
    observed('sourceClick', client.wait('source caret footer', lambda: footer_at(line, total)))
    mode('Edit')
    expected_page = ''.join(source.splitlines(keepends=True)[line-1:])
    edit = client.wait('edit at clicked line', lambda: client.find(lambda n:
        n.get_role_name() == 'text' and client.showing(n) and n.get_state_set().contains(role.EDITABLE)
        and client.contents(n) == expected_page))
    assert edit.get_name() == tr('Source editor'), edit.get_name()
    observed('editorName', edit.get_name())
    saved = client.contents(edit)
    offset = saved.index('\n') + 1
    assert text.set_caret_offset(edit.get_text_iface(), offset)
    observed('editCaret', client.wait('edit caret footer', lambda: footer_at(line+1, total)))
    extra = '测试 notes\n'
    assert client.api.EditableText.insert_text(edit.get_editable_text_iface(), offset, extra, len(extra.encode()))
    assert text.set_caret_offset(edit.get_text_iface(), offset+len(extra))
    observed('dirtyLine', client.wait('dirty live lines', lambda: footer_at(line+2, total+1, True)))
    shot('edit-line')
    mode('Source')
    client.wait('saved source while dirty', lambda: client.find(lambda n: n.get_role_name() == 'text'
                and client.showing(n) and client.contents(n) == source))
    assert sections.read_text() == source
    mode('Edit')
    edit = client.wait('edit retained', lambda: client.find(lambda n: n.get_role_name() == 'text'
                  and client.showing(n) and client.contents(n) == saved[:offset]+extra+saved[offset:]))
    action = edit.get_action_iface()
    names = [client.api.Action.get_action_name(action, i) for i in range(client.api.Action.get_n_actions(action))]
    assert client.api.Action.do_action(action, names.index('text.undo'))
    client.wait('original line count after undo', lambda: client.contents(edit) == saved
                and footer_at(line+1, total))
    observed('undoAfterSource', True)
    assert sections.read_text() == source and client.contents(composer) == 'interface review'
    client.click(tr('Close document'))
    client.wait('chapters closed', lambda: not visible('Close document'))
    observed('ok', True)
