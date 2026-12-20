"""Markdown grid actions on the normal reader in a private GNOME Shell."""
import time

from session_workspace import desktop_launcher


def run(root, client, visible, composer, shot, check, select, owned, click):
    launch = desktop_launcher(client)
    dark = (root / 'reader-actions').read_text() == 'dark'
    draft = 'Please review the table. 保留这段会话草稿。'
    client.edit(composer(), draft)
    path = root / 'project' / 'validation.md'
    short = 'Review the input voltage and output current before enabling the converter.'
    full = '完整单元格 • ' + '交叉验证与追踪 ' * 68 + 'end-尾部'
    body = ('# Power supply validation\n\n'
            'Confirm the measurements with the hardware team.\n\n'
            '| Step | Acceptance criteria |\n|---|---|\n'
            f'| 1 | {short} |\n| 2 | {full} |\n'
            + ''.join(f'| {i} | Measurement {i} |\n' for i in range(3, 52)))
    path.write_text(body)
    launch(path)

    def rect(node):
        return node.get_component_iface().get_extents(client.api.CoordType.WINDOW)

    title = client.wait('reader title', lambda: visible('validation.md', 'label'))
    reader_x = rect(title).x - 18

    def control(name):
        return client.find(lambda n: n.get_name() == name and client.showing(n) and
                           n.get_role_name() in ('toggle button', 'button') and
                           rect(n).x >= reader_x)

    def row(text):
        return client.find(lambda n: client.showing(n) and n.get_role_name() == 'table cell'
                           and (n.get_name() or '').startswith(text) and rect(n).x >= reader_x)

    def text_label(text):
        return client.find(lambda n: client.showing(n) and n.get_role_name() == 'label'
                           and (n.get_name() or '').startswith(text) and rect(n).x >= reader_x)

    def activate(name):
        client.activate(client.wait(name, lambda: control(name)))

    copy = 'Copy full selected cell'
    wrap = 'Wrap table cells'

    def can_copy():
        button = control(copy)
        return button and client.sensitive(button)

    def ready():
        client.wait('first table page', lambda: row(short) and control(wrap))
        time.sleep(.4)

    def verify_copy(text):
        client.wait('copy available', can_copy, seconds=5)
        activate(copy)
        client.wait('full cell on private clipboard', lambda: owned.clipboard_text() == text, seconds=6)

    ready()
    shot('wrapped')
    check('no implicit copy target', not can_copy())
    tools = [rect(control(name)) for name in ('Chart', copy, wrap)]
    check('chart, copy and wrap stay together', all(0 < r.width and r.x + r.width <= 1600 for r in tools)
          and all(0 <= b.x - a.x - a.width < 16 and abs(b.y - a.y) <= 3
                  for a, b in zip(tools, tools[1:])))
    height = rect(row(short)).height
    assert height > 0
    click(rect(text_label('完整单元格')))
    verify_copy(full)
    check('copied full Unicode text beyond visible excerpt', len(full.encode()) > 256 and owned.clipboard_text() == full)
    activate(wrap)
    client.wait('shorter row after unwrapping', lambda: rect(row(short)).height < height, seconds=6)
    single = rect(row(short)).height
    shot('single-line')
    verify_copy(full)
    click(rect(text_label(short)))
    verify_copy(short)
    check('second cell replaces the first selection', owned.clipboard_text() == short)
    activate('Chart')
    client.wait('chart active', lambda: control('Grid'))
    check('chart disables grid-only tools', not can_copy() and not client.sensitive(control(wrap)))
    activate('Grid')
    client.wait('grid returns', lambda: control('Chart') and client.sensitive(control(wrap)))
    verify_copy(short)
    activate('Next table page')
    client.wait('last page', lambda: row('Measurement 51'))
    check('copy cleared on paging', not can_copy())
    activate('Previous table page')
    ready()
    check('single line survives page change', rect(row(short)).height < height)
    client.reading_mode('Source')
    client.wait('source', lambda: client.contains_text('| Step | Acceptance criteria |'))
    client.reading_mode('Preview')
    ready()
    check('single line survives Source', rect(row(short)).height < height)
    select('other')
    client.wait('reader detached', lambda: not visible('Close document'))
    select('target')
    ready()
    check('single line restored for this session', rect(row(short)).height < height)
    check('copy cleared after restoring', not can_copy())
    activate(wrap)
    client.wait('restored wrapping', lambda: rect(row(short)).height == height, seconds=6)
    shot('restored')
    check('retained draft and original document', client.contents(composer()) == draft and path.read_text() == body)
    header = 'Acceptance criteria'
    width = rect(visible(header, 'filler')).width
    edge = rect(visible('Step', 'filler'))
    edge.x += edge.width - 2
    edge.width = 2
    click(edge, True)
    owned.call('NotifyPointerButton', owned.GLib.Variant('(ib)', (272, True)))
    try:
        for _ in range(11):
            owned.call('NotifyPointerMotionRelative', owned.GLib.Variant('(dd)', (-10., 0.)))
            time.sleep(.045)
    finally:
        owned.call('NotifyPointerButton', owned.GLib.Variant('(ib)', (272, False)))
    time.sleep(.6)
    wider = rect(visible(header, 'filler')).width
    reflowed = rect(row(short)).height
    assert wider > width + 70, (width, wider)
    check('row reflows after column drag', single < reflowed < height)
    shot('resized')
    path.write_text('# Updated\n\n| Step | Criteria |\n|---|---|\n| 1 | ' + short + ' |\n')
    activate(wrap)
    select('other')
    client.wait('hide outdated revision', lambda: not visible('Close document'))
    select('target')
    client.wait('new revision', lambda: visible('Criteria') and row(short))
    time.sleep(.5)
    check('fresh revision resets wrapping and selection', not can_copy() and rect(row(short)).height == height)
    if dark:
        from PIL import Image
        with Image.open(root/'restored.png') as image:
            grey = image.convert('L')
            for x, label in [(130, 'sidebar'), (550, 'chat'), (1350, 'reader')]:
                region = grey.crop((x-80, 100, x+80, 760))
                check(label+' follows dark theme', sum(region.histogram()[:128]) > region.width * region.height * .6)
