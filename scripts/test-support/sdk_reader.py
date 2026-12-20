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
        '## Next steps\n\n[Release notes](notes.md) for the desktop team.\n')
    (base/'notes.md').write_text('# Release notes\n\nDesktop integration.\n')


def exercise(root, client, visible, composer, shot, check, select, click):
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

    def link(label):
        node = client.wait(label, lambda: client.find(lambda n: client.showing(n) and
            n.get_role_name() in ('label', 'text') and label in (client.contents(n) or '')))
        time.sleep(.4)
        # Both fixtures place the link at the start of a left-aligned label.
        # GTK links may expose the full width of the containing paragraph.
        rect = node.get_component_iface().get_extents(client.api.CoordType.WINDOW)
        rect.width = min(rect.width, 64)
        click(rect)

    def on_line(line):
        return client.find(lambda n: client.showing(n) and n.get_role_name() == 'label' and
                           n.get_name().endswith(f' · Line {line}'))

    def check_headers():
        # GTK header bars can report child-relative AT-SPI y coordinates.
        # Compare the painted icons on the owned 1600x1000 monitor instead.
        from PIL import Image
        with Image.open(root/'desktop-preview.png') as image:
            pixels = image.convert('L')
        centers = []
        for label in ('Toggle session sidebar', 'Find in conversation (Ctrl+F)', 'Search document'):
            button = client.wait(label, lambda: visible(label, 'button'))
            rect = button.get_component_iface().get_extents(client.api.CoordType.WINDOW)
            x = rect.x + rect.width // 2
            ink = [y for y in range(40) if any(pixels.getpixel((i, y)) < 140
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
    link('Release notes')
    client.wait('follow SDK link', lambda: visible('Back to review.md') and
                client.contains_text('Desktop integration.'))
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
