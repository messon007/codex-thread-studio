"""Drive the opt-in GTK SDK inside the real Studio desktop, on a private bus."""
import json
import stat
import time

from session_workspace import desktop_launcher

LINK = 'Review the desktop reader'


def prepare(root):
    (root/'sdk-reader').touch()
    (root/'sdk-temp').mkdir(mode=0o700)
    items = root/'raw-items.json'
    rows = json.loads(items.read_text())
    rows[-1]['text'] += f'\n\n[{LINK}](review.md#L5)'
    items.write_text(json.dumps(rows))
    base = root/'project'
    (base/'review.md').write_text(
        '# Project review\n\nVerify the release before merging.\n\n'
        '## Validation matrix\n\n| Component | State | Owner |\n|---|---|---|\n'
        '| Source mapping | Verified | Studio |\n| Column selection | Pending | Reader |\n\n'
        '## Next steps\n\nRead [Release notes](notes.md#details-1) for the desktop team.\n\n'
        '复查 [Table section](review.md#L5) 或 [Next section](#L12) 的定位。\n\n'
        'Check [Duplicate](#next-steps-1) and [Absent](#absent).\n\n'
        '## Next steps\n\nMore review items.\n')
    (base/'notes.md').write_text(
        '# Release notes\n\nDesktop integration.\n\n## Details\n\n'
        + ''.join(f'## Entry {i}\n\n' for i in range(270))
        + '## Details\n\nFinal verification.\n')


def outline_covers_heading(root, left):
    # On the fixed private monitor the space between the Contents title
    # and count covers the second half of "Project review". Check actual
    # glyph positions, so an empty baseline cannot pass this test.
    from PIL import Image
    region = (left + 80, 86, left + 220, 122)
    with Image.open(root/'desktop-zh.png') as before, Image.open(root/'outline-zh.png') as after:
        heading = before.crop(region).convert('L')
        panel = after.crop(region).convert('L')
        ink = [(x, y) for y in range(heading.height) for x in range(heading.width)
               if heading.getpixel((x, y)) > 145]
        return len(ink) > 100 and all(panel.getpixel(p) < 120 for p in ink)


def exercise(root, client, visible, composer, shot, check, keys, owned, select, click):
    dark = (root/'sdk-zh-dark').exists()
    base = root/'project'
    launch = desktop_launcher(client)
    draft = 'Keep the conversation draft'
    client.edit(composer(), draft)

    def snapshots():
        return list((root/'sdk-temp').glob('studio-snapshot-*/studio-reader-*.md'))

    def ready(name):
        client.wait(name, lambda: visible(name) and visible('Close document') and
                    client.find(lambda n: n.get_role_name() == 'label' and
                                client.showing(n) and ' lines · ' in n.get_name()), seconds=45)
        files = snapshots()
        check('private read-only snapshot of '+name, len(files) == 1 and
              stat.S_IMODE(files[0].stat().st_mode) == 0o400 and
              files[0].read_bytes() == (base/name).read_bytes())
        check('read-only toolbar', not visible('Edit'))
        return files[0].parent

    def link(label, siblings=None):
        links = siblings or [label]
        node = client.wait(label, lambda: client.find(lambda n: client.showing(n) and
            n.get_role_name() in ('label', 'text') and label in (client.contents(n) or '')))
        time.sleep(.4)
        rect = node.get_component_iface().get_extents(client.api.CoordType.WINDOW)
        # GTK labels can expose the paragraph bounds for every link and
        # zero-size character extents. Hit the actual painted underline.
        # Each fixture paragraph fits one line on the private monitor.
        # The fixture runs on Ubuntu with the orange Yaru accent.
        from PIL import Image
        capture = 'link-' + label.split()[0].lower()
        shot(capture)
        with Image.open(root/(capture+'.png')) as image:
            pixels = image.convert('RGB')
        spans = []
        left = max(rect.x, 0)
        right = min(rect.x + rect.width, pixels.width)
        for y in range(max(rect.y, 0), min(rect.y + rect.height, pixels.height)):
            start = None
            for x in range(left, right + 1):
                r, g, b = pixels.getpixel((x, y)) if x < right else (0, 0, 0)
                if r > g + 60 and r > b + 60:
                    if start is None:
                        start = x
                elif start is not None:
                    if x - start > 24:
                        spans.append((start, x, y))
                    start = None
        assert len(spans) == len(links), (label, spans)
        left, right, _ = sorted(spans)[links.index(label)]
        rect.x, rect.width = left, right - left
        click(rect)

    def on_line(line):
        return client.find(lambda n: client.showing(n) and n.get_role_name() == 'label' and
                           n.get_name().endswith(f' · Line {line}'))

    bounds = {}

    def table_group(chinese):
        # The chat also contains a table with identical actions. Use the
        # smallest ancestor containing the SDK title and its copy button.
        title = visible('表格 1' if chinese else 'Table 1', 'label')
        copy = '复制单元格' if chinese else 'Copy cell'
        group = client.wait(copy, lambda: client.find(
            lambda n: n.get_name() == copy and n.get_role_name() == 'button'))
        while group and not client.within(title, group):
            group = group.get_parent()
        assert group and group.get_role_name() not in ('frame', 'application')
        return group

    def check_headers(chinese=False):
        # GTK header bars can report child-relative AT-SPI y coordinates.
        # Compare the painted icons on the owned 1600x1000 monitor instead.
        from PIL import Image
        capture = 'desktop-zh.png' if chinese else 'desktop-preview.png'
        with Image.open(root/capture) as image:
            pixels = image.convert('L')
        # Collect geometry even when the SDK clips its controls. Report it
        # separately so the remaining navigation checks can still execute.
        group = table_group(chinese)
        names = (('上一页表格', '下一页表格', '列', 'SQL', '全宽', '图表', '复制单元格', '单元格自动换行')
                 if chinese else ('Previous table rows', 'Next table rows', 'Columns', 'SQL',
                                   'Full width', 'Chart', 'Copy cell', 'Wrap table cell text'))
        prefix = 'zh-CN/' if chinese else 'en-US/'
        left = group.get_component_iface().get_extents(client.api.CoordType.WINDOW).x
        for name in names:
            button = client.wait(name, lambda: client.find(lambda n:
                n.get_name() == name and n.get_role_name() in ('button', 'toggle button')
                and client.within(n, group)), seconds=6)
            rect = button.get_component_iface().get_extents(client.api.CoordType.WINDOW)
            bounds[prefix+name] = dict(x=rect.x, y=rect.y, width=rect.width, height=rect.height,
                                       left=left, window=pixels.width)
        (root/'table-bounds.json').write_text(json.dumps(bounds, ensure_ascii=False, indent=2))

        def is_ink(value):
            return value > 145 if dark else value < 140

        centers = []
        labels = (('显示或隐藏会话侧栏', '在会话中查找 (Ctrl+F)', '搜索文档') if chinese else
                  ('Toggle session sidebar', 'Find in conversation (Ctrl+F)', 'Search document'))
        for label in labels:
            button = client.wait(label, lambda: visible(label, 'button'))
            rect = button.get_component_iface().get_extents(client.api.CoordType.WINDOW)
            x = rect.x + rect.width // 2
            ink = [y for y in range(40) if any(is_ink(pixels.getpixel((i, y)))
                                                for i in range(x-10, x+11))]
            assert ink, (label, rect.x, rect.width)
            centers.append((min(ink) + max(ink)) / 2)
        # The sidebar uses a different glyph. The two magnifiers should
        # match within one pixel after fractional placement and rounding.
        check('aligned toolbar icons ' + str(centers),
              max(centers) - min(centers) <= 3 and abs(centers[1] - centers[2]) <= 1)

    link(LINK)
    previous = ready('review.md')
    client.wait('line reference from chat', lambda: on_line(5), seconds=8)
    shot('desktop-preview')
    check_headers()
    if dark:
        snapshot = snapshots()
        editor = composer()
        client.switch_language(root, owned, keys, True)
        client.wait('translated reader header', lambda: visible('关闭文档'))
        shot('desktop-zh')
        client.wait('translated SDK toolbar', lambda: visible('表格 1') and visible('复制单元格'), seconds=5)
        check_headers(True)
        group = table_group(True)
        check('Chinese table and position', client.find(lambda n: n.get_name() == '1–2 / 2 行'
              and client.within(n, group)) and not visible('Edit') and
              not visible('编辑') and bool(client.text('· 第 5 行')))
        check('language preserves source identity and draft', snapshots() == snapshot and
              client.contents(editor) == draft and visible('Validation matrix'))
        client.click('列', group)
        client.wait('Chinese column picker', lambda: visible('显示列') and visible('已选 3 列'))
        check('translated column actions', all(visible(n) for n in ('全选', '清空选择', '重置列宽', '应用')))
        # A mapped Wayland popover owns a separate surface. Capture
        # the entire private virtual display, not just the main window.
        shot('columns-zh', screen=True)
        keys([0xff1b])
        client.wait('column picker closed', lambda: not visible('显示列'))
        client.click('目录')
        client.wait('translated contents', lambda: visible('关闭文档目录'))
        shot('outline-zh')
        check('opaque contents panel', outline_covers_heading(root, bounds['zh-CN/SQL']['left']))
        client.click('关闭文档目录')
        client.wait('contents closed', lambda: not visible('关闭文档目录'))
        check('outline keeps source and line', snapshots() == snapshot and bool(client.text('· 第 5 行')))
        client.reading_mode('源码', '阅读模式')
        client.wait('Chinese source', lambda: client.contains_text('## Validation matrix'))
        shot('source-zh')
        client.reading_mode('预览', '阅读模式')
        client.wait('Chinese table restored', lambda: visible('表格 1'))
        client.switch_language(root, owned, keys, False)
        client.wait('English table restored', lambda: visible('Table 1') and visible('Copy cell'))
        check('English labels and original position return', bool(on_line(5)) and snapshots() == snapshot
              and client.contents(composer()) == draft and visible('Wrap table cell text'))
        shot('desktop-en-restored')
    client.reading_mode('Source')
    client.wait('source', lambda: client.contains_text('## Validation matrix'))
    select('other')
    client.wait('session detached', lambda: not previous.exists() and not visible('Close document'))
    select('target')
    ready('review.md')
    client.wait('source restored', lambda: client.contains_text('## Validation matrix'))
    client.wait('line restored', lambda: on_line(5), seconds=8)
    check('draft restored', client.contents(composer()) == draft)
    shot('source-restored')
    client.reading_mode('Preview')
    client.wait('back in preview', lambda: not client.contains_text('## Validation matrix'))
    before = snapshots()

    def unchanged(label):
        check(label, snapshots() == before and visible('Close document') and
              not visible('Edit') and not visible('Back to review.md'))

    siblings = ['Table section', 'Next section']
    link('Next section', siblings)
    client.wait('inline line link', lambda: on_line(12), seconds=6)
    unchanged('local line keeps its snapshot')
    headings = ['Duplicate', 'Absent']
    # A second read of the path would lose the heading. Only replace
    # the synthetic fixture, then restore it before testing Back.
    source = base/'review.md'
    original = source.read_bytes()
    try:
        source.write_text('# Changed on disk')
        link('Duplicate', headings)
        client.wait('duplicate heading', lambda: on_line(20), seconds=6)
        unchanged('duplicate heading keeps its snapshot after external edit')
    finally:
        source.write_bytes(original)
    link('Absent', headings)
    client.wait('missing fragment notice', lambda: client.text('Document fragment target is unavailable'), seconds=4)
    unchanged('missing heading preserves the current view')
    check('missing heading keeps position', bool(on_line(20)))
    link('Table section', siblings)
    client.wait('named line link', lambda: on_line(5), seconds=6)
    unchanged('same path keeps its snapshot')
    link('Release notes')
    client.wait('follow SDK link', lambda: visible('Back to review.md') and
                on_line(547), seconds=12)
    check('second outline page opens read-only', not visible('Edit') and
          len(snapshots()) == 1 and snapshots() != before)
    shot('linked-heading')
    check('one return action', not visible('Close document'))
    client.click('Back to review.md')
    previous = ready('review.md')
    client.wait('line restored after Back', lambda: on_line(5), seconds=8)
    launch(base/'notes.md')
    ready('notes.md')
    check('previous grant released', not previous.exists())
    if (base/'large.md').exists():
        launch(base/'large.md')
        ready('large.md')
    client.click('Close document')
    client.wait('reader released', lambda: not snapshots() and not visible('Close document'))
    check('draft retained', client.contents(composer()) == draft)
    launch(base/'review.md')
    ready('review.md')
