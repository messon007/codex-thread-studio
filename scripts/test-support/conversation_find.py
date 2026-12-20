"""Check the conversation search strip with a real keyboard and a neighboring document."""
import subprocess
import time


def exercise(root, bundle, client, visible, composer, shot, check, keys, click):
    ctrl, shift, enter, esc = 0xffe3, 0xffe1, 0xff0d, 0xff1b
    field = composer()
    draft = '保留输入位置 · independent draft'
    client.edit(field, draft)
    assert client.api.Text.set_caret_offset(field.get_text_iface(), 4)

    def focus(node):
        node.clear_cache()
        return node.get_state_set().contains(client.api.StateType.FOCUSED)

    def entry():
        return visible('Find in conversation', 'entry')

    def bounds(node):
        return node.get_component_iface().get_extents(client.api.CoordType.WINDOW)

    def ready(label):
        return client.wait(label, lambda: visible(label, 'label'), seconds=5)

    client.wait('initial composer focus', lambda: focus(field))
    keys([ctrl, ord('f')])
    query = client.wait('chat search', entry, seconds=4)
    check('Ctrl+F finds conversation from composer', focus(query))

    def anchor():
        # The last question can be above the viewport at large text sizes.
        # The unique heading stays visible when the transcript is at the end.
        row = client.wait('last response heading', lambda: visible('第 8 轮检查结果', 'label'))
        box = bounds(row)
        return box.x, box.y, box.width

    shot('empty')
    before = anchor()
    client.edit(query, 'Rust')
    ready('8 loaded matches')
    shot('matches')
    check('snippets stay on the matching line', client.contains_text('Assistant · Turn 1\n复用现有 Rust 服务')
          and not client.contains_text('### 第 1 轮检查结果'))
    check('results overlay leaves chat geometry intact', before == anchor())
    keys([0xff54])
    keys([enter])
    time.sleep(.5)
    shot('selected')
    ready('2 / 8 loaded')
    client.wait('second turn marker after keyboard jump', lambda: visible('2 / 8', 'label'), seconds=4)
    check('Down then Enter jumps to second result', focus(query))
    keys([shift, enter])
    ready('1 / 8 loaded')
    keys([shift, enter])
    ready('8 / 8 loaded')
    keys([enter])
    ready('1 / 8 loaded')
    check('Shift+Enter and Enter wrap without reopening results', not client.contains_text('Assistant · Turn'))
    keys([ctrl, shift, ord('f')])
    ready('8 loaded matches')
    keys([0xff52])
    keys([enter])
    ready('8 / 8 loaded')
    check('legacy shortcut preserves query and Up wraps', client.contents(query) == 'Rust')
    keys([ctrl, ord('f')])
    ready('8 loaded matches')
    keys([esc])
    client.wait('hide matches', lambda: not client.contains_text('Assistant · Turn'), seconds=4)
    check('first Escape retains query and search focus', focus(query) and client.contents(query) == 'Rust')
    keys([esc])
    client.wait('second Escape restores composer', lambda: not entry() and focus(field), seconds=4)
    check('draft caret restored', client.contents(field) == draft and client.api.Text.get_caret_offset(field.get_text_iface()) == 4)
    path = root / 'project' / 'release-review.md'
    path.write_text('# 交付评审\n\nReview the timeout and retry policy.\n\n'
                    '| 模块 | 结果 |\n| --- | --- |\n| Queue | Ready |\n| Worker | Passed |\n')
    subprocess.run([str(bundle / 'codex-thread-studio-gnome'), str(path)],
                   check=True, timeout=12, capture_output=True)
    client.wait('document preview', lambda: visible('Close document') and client.contains_text('Review the timeout'))
    click(bounds(visible('Search document')))

    def reader_entry():
        return visible('Search exact source text')

    reader = client.wait('reader find', reader_entry, seconds=5)
    client.edit(reader, 'timeout')
    keys([ctrl, ord('f')])
    time.sleep(.3)
    check('reader Ctrl+F stays local', not entry() and focus(reader) and client.contents(reader) == 'timeout')
    right = bounds(reader).x
    click(bounds(field))
    client.wait('chat focus beside reader', lambda: focus(field))
    keys([ctrl, ord('f')])
    query = client.wait('chat search beside reader', entry)
    ready('8 loaded matches')
    shot('split')
    check('document search width and text stable', bounds(reader).x == right and client.contents(reader) == 'timeout')
    client.edit(query, 'Replaced')
    keys([enter])
    ready('0 loaded matches')
    check('debounced edit invalidates previous navigation', not client.sensitive(visible('Next match')))
    client.edit(query, 'Rust')
    ready('8 loaded matches')
    result = client.wait('second visible match', lambda: client.find(lambda n: client.showing(n)
                         and (n.get_name() or '').startswith('Assistant · Turn 2')))
    click(bounds(result))
    ready('2 / 8 loaded')
    client.wait('second turn marker', lambda: visible('2 / 8', 'label'), seconds=4)
    check('pointer selects second result and returns focus', focus(query))
    click(bounds(visible('Next match', 'button')))
    ready('3 / 8 loaded')
    client.wait('third turn marker', lambda: visible('3 / 8', 'label'), seconds=4)
    check('Next match preserves entry focus', focus(query))
    shot('next')
    keys([esc])
    client.wait('composer after split find', lambda: not entry() and focus(field))
    check('escape leaves reader in place and draft unchanged', bounds(reader).x == right
          and client.contents(reader) == 'timeout' and client.contents(field) == draft)
    shot('closed')
