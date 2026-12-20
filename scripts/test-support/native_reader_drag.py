"""Drive actual Wayland text transfer from the installed reader into a draft."""
import json
import time


SOURCE = ('# Cross blocks\n\nFirst **bold 中文😀** $x^2$ tail.\n\n'
          'Second paragraph.\n\n' + chr(96)*3 + 'text\nplain code\n' + chr(96)*3 + '\n')
EXPECTED = 'Cross blocks\n\nFirst bold 中文😀 $x^2$ tail.\n\nSecond paragraph.\n\nplain code\n'


TABLE = ('# Cross blocks\n\n| Name | Value |\n|---|---|\n'
         + ''.join(f'| ROW-{i} | VALUE-{i} |\n' for i in range(70)))
TABLE_TEXT = ('Cross blocks\n\nName\tValue'
              + ''.join(f'\nROW-{i}\tVALUE-{i}' for i in range(70)))


def exercise(root, client, controls, keys, shot, click, composer, phase, chinese, runtime):
    table = phase == 'reader-drag-table'
    offline = phase in ('reader-drag-error', 'reader-drag-error-zh')
    expected = TABLE_TEXT if table else EXPECTED
    monitor = (1280, 850) if chinese else (1600, 1000)
    preview = client.wait('continuous Preview', lambda: client.find(
        lambda n: n.get_role_name() == 'text' and client.showing(n)
        and (client.contents(n) or '').startswith('Cross blocks')))
    assert client.contents(composer) == 'interface review'
    draft = '请检查这段内容。\n' if chinese else 'Please review this excerpt.\n'
    client.edit(composer, draft)
    client.wait('draft ready', lambda: client.contents(composer) == draft)
    text = preview.get_text_iface()
    rect = client.api.Text.get_character_extents(text, 2, client.api.CoordType.WINDOW)
    click(client, controls, rect, 272, monitor=monitor)
    keys([0xffe3, ord('a')])
    def selected():
        preview.clear_cache()
        if client.api.Text.get_n_selections(text) != 1:
            return False
        sel = client.api.Text.get_selection(text, 0)
        return sel.start_offset == 0 and sel.end_offset == client.api.Text.get_character_count(text)
    client.wait('select the visible document', selected, seconds=5)
    keys([0xffe3, ord('c')])
    client.wait('projected text on private clipboard', lambda: controls.clipboard_text() == expected, seconds=4)
    if offline:
        (root/'disconnect-stream').touch()
        client.wait('background stream unavailable', lambda: client.text('OpenCode events HTTP'), seconds=15)
    shot('reader-selection')
    positions_by_stage = {}
    def check_actions(stage):
        message = client.wait('error copy action', lambda: client.find(lambda n:
            n.get_role_name() == 'button' and n.get_name() == ('复制错误信息' if chinese else 'Copy error') and client.showing(n)))
        def bounds(node):
            r = node.get_component_iface().get_extents(client.api.CoordType.WINDOW)
            return [r.x, r.y, r.width, r.height]
        send = client.find(lambda n: n.get_role_name() == 'button'
                           and n.get_name() == ('发送' if chinese else 'Send') and client.showing(n))
        positions = dict(error=bounds(message), composer=bounds(composer), send=bounds(send))
        positions_by_stage[stage] = positions
        (root/'error-bounds.json').write_text(json.dumps(positions_by_stage))
        x,y,w,h = positions['error']
        assert w > 0 and h > 0 and y+h <= positions['composer'][1], positions
        assert y+h <= positions['send'][1], positions
        return message, send

    if offline:
        check_actions('before')
    assert selected()
    assert client.contents(composer) == draft
    region = composer.get_component_iface().get_extents(client.api.CoordType.WINDOW)
    point = client.api.Text.get_character_extents(text, 0 if table else 2, client.api.CoordType.WINDOW)
    if table:
        # Drag from the leading margin where GTK still targets the selected start.
        # Counting rows in the clipboard alone misses the raw drag fallback.
        point.x -= 2
        point.width = 2
    a = click(client, controls, point, 272, hover_only=True, monitor=monitor)
    b = [region.x + region.width / 2, region.y + region.height / 2 + a[1] - point.y - point.height/2]
    assert 0 < b[0] < monitor[0] and 0 < b[1] < monitor[1]
    (root/'pointer.json').write_text(json.dumps([a,b]))
    controls.call('NotifyPointerButton', controls.GLib.Variant('(ib)', (272, True)))
    try:
        time.sleep(.16)
        for _ in range(4):
            controls.call('NotifyPointerMotionRelative', controls.GLib.Variant(
                '(dd)', ((b[0]-a[0])/4, (b[1]-a[1])/4)))
            time.sleep(.02)
    finally:
        controls.call('NotifyPointerButton', controls.GLib.Variant('(ib)', (272, False)))
    client.wait('drop into the existing draft', lambda: client.contents(composer) != draft, seconds=4)
    value = client.contents(composer)
    assert value == draft + expected, repr(value)
    shot('reader-dropped')
    assert (root/'project/review.md').read_text() == (TABLE if table else SOURCE)
    assert client.contents(composer) == value
    assert not runtime.starts(root)
    if offline:
        message, send = check_actions('after')
        if chinese:
            button = message.get_component_iface().get_extents(client.api.CoordType.WINDOW)
            click(client, controls, button, 272, monitor=monitor)
            client.wait('copied error', lambda: 'OpenCode events HTTP 502' in controls.clipboard_text())
            assert client.contents(composer) == value
            assert not runtime.starts(root)
        else:
            button = send.get_component_iface().get_extents(client.api.CoordType.WINDOW)
            click(client, controls, button, 272, monitor=monitor)
            client.wait('private provider received draft', lambda: runtime.starts(root))
            [turn] = runtime.starts(root)
            assert turn['params']['input'][0]['text'].rstrip() == value.rstrip()
    return dict(ok=True, chinese=chinese, copiedError=offline and chinese,
                sentToFixture=offline and not chinese, originalDraft=True, exactProjection=True,
                clipboard=True, unchanged=True, backgroundError=offline, tableMargin=table, bytes=len(expected.encode()))
