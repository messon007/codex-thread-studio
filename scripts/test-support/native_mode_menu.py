"""Exercise the actual compact shared workspace header via AT-SPI."""
import time


def exercise(client, shot, keys, chinese):
    menu, *labels = (('阅读模式', '预览', '源码', '编辑') if chinese else
                     ('Reading mode', 'Preview', 'Source', 'Edit'))

    contents, search, more, close = (('目录', '搜索文档', '更多操作', '关闭文档') if chinese else
                             ('Table of contents', 'Search document', 'More actions', 'Close document'))
    header = client.find(lambda n: n.get_name() == close and client.showing(n)
                         and 'button' in n.get_role_name()).get_parent()
    while header and not client.find(lambda n: n.get_name() == menu and client.within(n, header)):
        header = header.get_parent()
    assert header and header.get_role_name() not in ('frame', 'application')

    def button(name):
        return client.find(lambda n: n.get_name() == name and client.showing(n)
                           and 'button' in n.get_role_name() and client.within(n, header))

    def check_header():
        controls = [button(n) for n in (contents, search, menu, more, close)]
        assert all(controls), controls
        boxes = [b.get_component_iface().get_extents(client.api.CoordType.WINDOW) for b in controls]
        assert all(a.x + a.width <= b.x for a, b in zip(boxes, boxes[1:]))
        assert len({(r.y, r.height) for r in boxes}) == 1

    state = client.api.StateType

    def selected(node):
        node.clear_cache()
        return any(node.get_state_set().contains(s) for s in (state.PRESSED, state.CHECKED))

    def opened(index):
        check_header()
        client.click(menu, header)
        client.wait('all modes', lambda: all(map(button, labels)), seconds=5)
        time.sleep(.35)
        items = [button(label) for label in labels]
        assert [selected(b) for b in items] == [i == index for i in range(3)], [
            (b.get_name(), b.get_role_name(), b.get_state_set().get_states()) for b in items]
        bounds = [b.get_component_iface().get_extents(client.api.CoordType.WINDOW) for b in items]
        assert len({(r.x, r.width, r.height) for r in bounds}) == 1
        assert all(a.y + a.height <= b.y for a, b in zip(bounds, bounds[1:]))
        offsets = []
        for item in items:
            text = client.find(lambda n: n.get_role_name() == 'label'
                               and client.showing(n) and client.within(n, item))
            offsets.append(text.get_component_iface().get_extents(client.api.CoordType.WINDOW).x)
        assert max(offsets) - min(offsets) <= 1, offsets
        return items

    def closed():
        client.wait('mode popup dismissed', lambda: not button(labels[0]), seconds=4)

    def editor(prefix):
        return client.find(lambda n: client.showing(n) and n.get_role_name() == 'text'
                           and n.get_state_set().contains(state.EDITABLE)
                           and (client.contents(n) or '').startswith(prefix))

    opened(0)
    shot('mode-menu-preview')
    keys([0xff1b])
    closed()
    opened(0)
    client.click(labels[0], header)  # reselecting an active mode must keep it checked
    closed()
    items = opened(0)
    for _ in range(4):
        items[1].clear_cache()
        if items[1].get_state_set().contains(state.FOCUSED):
            break
        keys([0xff09])
    else:
        raise AssertionError('Source is unreachable by Tab')
    keys([0x20])
    closed()
    client.wait('source content', lambda: client.contains_text('# Project review'))
    opened(1)
    shot('mode-menu-source')
    client.click(labels[2], header)
    closed()
    text = client.wait('editable Markdown', lambda: editor('# Project review'))
    draft = '# Draft review' + client.contents(text)[len('# Project review'):]
    client.edit(text, draft)
    dirty = client.wait('dirty editor', lambda: editor('# Draft review'))
    # AT-SPI replaces the whole buffer and puts the caret at EOF. Reposition
    # it on the edited heading before testing the reader's source mapping.
    assert client.api.Text.set_caret_offset(dirty.get_text_iface(), 2)
    opened(2)
    shot('mode-menu-edit')
    client.click(labels[0], header)
    closed()
    notice = '未保存的修改保留在内存中' if chinese else 'Unsaved edits are kept in memory'
    client.wait('saved preview', lambda: client.contains_text('Project review') and client.text(notice))
    assert not client.contains_text('# Draft review')
    client.wait('preview heading in view', lambda: client.contains_text('Project review'))
    time.sleep(.6)
    shot('mode-menu-unsaved')
    opened(0)
    client.click(labels[2], header)
    closed()
    restored = client.wait('preserved Markdown draft', lambda: editor('# Draft review'))
    assert client.contents(restored) == draft
