"""Session-local right workspace. All files live in the private profile."""
from pathlib import Path
import subprocess
import time


def desktop_launcher(client):
    from gi.repository import Gio, GLib

    # Issue desktop Open events directly on the private session bus. Starting
    # a second process and scanning the accessibility tree between calls can
    # allow an entire index build to finish before the second request.
    name = 'io.github.messon007.codexthreadstudio.Gnome'
    bus = Gio.bus_get_sync(Gio.BusType.SESSION)
    pid, = bus.call_sync('org.freedesktop.DBus', '/org/freedesktop/DBus',
                         'org.freedesktop.DBus', 'GetConnectionUnixProcessID',
                         GLib.Variant('(s)', (name,)), None, Gio.DBusCallFlags.NONE, 3000, None).unpack()
    assert pid == client.process.pid

    def launch(file):
        bus.call_sync(name, '/' + name.replace('.', '/'), 'org.freedesktop.Application', 'Open',
                      GLib.Variant('(asa{sv})', ([file.as_uri()], {})), None,
                      Gio.DBusCallFlags.NO_AUTO_START, 5000, None)

    return launch


def cold_open(root, client, visible, composer, shot, check):
    # Watch actual opens of private fixtures, including work that never
    # reaches the visible reader. No event details leave this process.
    import ctypes
    import os
    import select

    project = root/'project'
    mode = (root/'cold-open').read_text()

    def in_reader(name, role):
        def x(node):
            return node.get_component_iface().get_extents(client.api.CoordType.WINDOW).x
        title = visible('final.md', 'label')
        return title and client.find(lambda node: client.showing(node) and node.get_role_name()==role
                                     and node.get_name()==name and x(node) >= x(title))

    client.wait('delayed gateway', lambda: (root/'gateway-waiting').exists())
    client.wait('first file requested', lambda: visible('first.md','label'))
    launch = desktop_launcher(client)
    libc = ctypes.CDLL(None, use_errno=True)
    fd = libc.inotify_init1(os.O_NONBLOCK | os.O_CLOEXEC)
    assert fd >= 0
    try:
        for name in ['first.md','second.md']:
            assert libc.inotify_add_watch(fd, os.fsencode(project/name), 0x20) >= 0  # IN_OPEN
        field = composer()
        draft = 'Keep this text while waiting 中文。'
        client.edit(field, draft)
        launch(project/'second.md')
        client.wait('second title', lambda: visible('second.md','label'))
        if mode == 'close':
            client.click('Close document')
            client.wait('closed before launch', lambda: not visible('Close document'))
        else:
            launch(project/'final.md')
            client.wait('final title', lambda: visible('final.md','label'))
        if mode != 'close':
            check('waiting state reflects gateway', in_reader('Starting gateway…','label')
                  and not visible('Opening and indexing…') and not visible('Reconnect','button'))
            for name in ('Table of contents', 'Search document'):
                control = client.wait('pending '+name, lambda: visible(name,'button'))
                check('unavailable before index: '+name, not client.sensitive(control))
        check('no file reads during startup delay', not select.select([fd],[],[],0)[0])
        shot('waiting')
        if mode == 'retry':
            (root/'fail-once').touch()
        (root/'allow-gateway').touch()
        if mode == 'retry':
            client.wait('launch failure shown', lambda: client.text('Gateway could not start'))
            client.wait('inline retry', lambda: in_reader('Reconnect','button'))
            shot('failed')
            client.click('Reconnect')
        client.wait('session ready', lambda: visible('Fast','label') and visible('Connected','label'))
        if mode == 'close':
            check('closed reader stays closed', not visible('Close document'))
            # Opening another file is a barrier for earlier reader messages.
            launch(project/'final.md')
        client.wait('newest preview', lambda: visible('final.md','label')
                    and client.contains_text('Verified final content'))
        check('ready state replaces waiting controls', not visible('Reconnect','button') and
              not visible('Starting gateway…') and client.sensitive(visible('Search document','button')))
        if mode == 'retry':
            client.wait('dismiss stale launch error', lambda: not visible('Copy error','button'))
        check('draft kept', client.contents(field)==draft)
        shot('ready')
        check('retired files never opened', not select.select([fd],[],[],0)[0])
    finally:
        os.close(fd)


def terminal_exit(root, client, titles, visible, select, composer, shot, check, keys):
    multiple = (root / 'terminal-exit').read_text() == 'multiple'
    processes = []

    def start_terminal(project):
        client.click('Terminal')
        marker = root / 'home' / (project + '.pid')
        client.wait('shell in ' + project, lambda: visible('Hide terminal') and marker.exists()
                    and marker.read_text().isdigit() and client.text('private-shell · Connected'))
        processes.append(Path('/proc') / marker.read_text())
        client.click('Hide terminal')
        client.wait('terminal hidden', lambda: not visible('Hide terminal'))

    start_terminal('project')
    if multiple:
        select(titles['other'])
        client.wait('other project', lambda: client.text(str(root / 'protocol')) and visible('Connected'))
        start_terminal('protocol')
    draft = 'Keep the draft and terminal'
    client.edit(composer(), draft)
    if (root / 'terminal-exit').read_text() == 'browser':
        client.click('Local workspace')
        client.click('Browser')
        address = client.wait('browser ready', lambda: visible('Browser address', 'text'))
        time.sleep(.6)
        typed = 'https://example.invalid/unsent'
        client.edit(address, typed)
        client.wait('address draft', lambda: client.contents(address) == typed)
        keys([0xffe9, 0xffc1])
        heading = 'Quit Studio and stop the terminal?'
        client.wait('terminal question', lambda: visible(heading, 'alert'))
        time.sleep(.4)
        client.click('Cancel')
        client.wait('dismissed', lambda: not visible(heading))
        time.sleep(.6)
        shot('cancelled-browser')
        retained = client.contents(address) == typed and visible('Browser menu') is not None
        check('cancel keeps chat and terminal', client.contents(composer()) == draft
              and all(p.exists() for p in processes))
        keys([0xffe9, 0xffc1])
        client.wait('terminal question again', lambda: visible(heading, 'alert'))
        time.sleep(.4)
        client.click('Quit Studio')
        client.process.wait(timeout=12)
        check('cancel preserves browser address', retained)
        check('confirmed quit stops terminal', not any(p.exists() for p in processes))
        return

    path = root / ('protocol/notes.md' if multiple else 'project/config.py')
    initial = '# Review terminal shutdown\n'
    edited = initial + 'Local change\n'
    path.write_text(initial)
    desktop_launcher(client)(path)
    client.wait('document open', lambda: visible(path.name) and client.contains_text('Review terminal shutdown'))
    client.reading_mode('Edit', 'Reading mode')
    field = client.wait('editable document', lambda: client.find(lambda n:
        n.get_role_name() == 'text' and client.showing(n)
        and n.get_state_set().contains(client.api.StateType.EDITABLE)
        and client.contents(n) == initial))
    client.edit(field, edited)
    client.wait('local change', lambda: client.contents(field) == edited)
    heading = ('Quit Studio and stop all terminals?' if multiple else 'Quit Studio and stop the terminal?')

    def request_exit():
        keys([0xffe9, 0xffc1])
        client.wait('editor question', lambda: visible('Discard') and client.text(f'“{path.name}”'))
        client.click('Discard')
        client.wait('terminal question', lambda: visible(heading, 'alert'))
        time.sleep(.4)

    request_exit()
    shot('before-cancel')
    client.click('Cancel')
    client.wait('dismissed', lambda: not visible(heading))
    time.sleep(.4)
    check('cancelling terminal quit keeps all shells and edits',
          len(set(processes)) == (2 if multiple else 1) and all(p.exists() for p in processes)
          and client.contents(field) == edited and client.contents(composer()) == draft
          and path.read_text() == initial)
    shot('cancelled')
    request_exit()
    client.click('Quit Studio')
    # Poll the process first to avoid AT-SPI queries against an exiting peer.
    try:
        client.process.wait(timeout=5)
    except subprocess.TimeoutExpired:
        if visible('Discard'):
            shot('repeated-editor-question')
            client.click('Discard')
            client.process.wait(timeout=12)
            check('no repeated editor question after terminal confirmation', False)
        else:
            client.process.wait(timeout=7)
    check('no repeated editor question after terminal confirmation', client.process.returncode == 0)
    check('all shells stopped without writing edits',
          not any(p.exists() for p in processes) and path.read_text() == initial)


def source_guard(root, client, visible, composer, shot, check, keys, zh):
    def tr(en, cn):
        return cn if zh else en

    cancel, discard, save = tr('Cancel','取消'), tr('Discard','放弃'), tr('Save','保存')
    close_doc, close_code = tr('Close document','关闭文档'), tr('Close source','关闭源码')
    quit_heading = tr('Save changes before closing?', '关闭前保存修改？')

    def asked(path):
        return client.text(tr(f'“{path.name}” has unsaved changes.', f'“{path.name}”有未保存的修改。'))

    def destination(path):
        return client.text(tr(f'Continue to “{path.name}”.', f'接下来将打开“{path.name}”。'))

    def prompt(path, quitting=False):
        client.wait('confirmation for '+path.name, lambda: visible(discard) and asked(path)
                    and (not quitting or client.text(quit_heading)))

    def answer(response):
        client.click(response)
        client.wait('dismissed', lambda: not visible(discard))
        time.sleep(.35)


    launch = desktop_launcher(client)
    project = root/'project'
    source, first, last, doc = [project/name for name in
        ('config & 参数.py', 'first.txt', 'last & 最后.txt', 'notes.md')]
    originals = {source: '# Initial code\n', first: 'Earlier choice\n',
                 last: 'Final choice\n', doc: '# Initial document\n'}
    for path, value in originals.items():
        path.write_text(value)
    draft = 'Keep my chat draft.'
    client.edit(composer(), draft)

    def edit(path):
        launch(path)
        client.wait('opened '+path.name, lambda: visible(path.name, 'label') and
                    client.contains_text(originals[path].splitlines()[0].lstrip('# ')))
        client.reading_mode(tr('Edit','编辑'), tr('Reading mode','阅读模式'))
        field = client.wait('editable '+path.name, lambda: client.find(lambda n:
            n.get_role_name() == 'text' and client.showing(n)
            and n.get_state_set().contains(client.api.StateType.EDITABLE)
            and originals[path] == client.contents(n)))
        client.edit(field, originals[path]+'# Keep this edit\n')
        client.wait('edit applied', lambda: client.contents(field) == originals[path]+'# Keep this edit\n')
        return field

    def repeated_open():
        launch(first)
        prompt(source)
        client.wait('first choice', lambda: destination(first))
        launch(last)
        client.wait('latest choice', lambda: destination(last))
        count = sum(1 for n in client.tree() if client.showing(n)
                    and n.get_role_name() == 'button' and n.get_name() == discard)
        check('one prompt with current file and latest choice',
              count == 1 and asked(source) and not destination(first))

    code = edit(source)
    repeated_open()
    shot('source-replace')
    keys([0xff0d])
    client.wait('Return cancels source prompt', lambda: not visible(discard))
    time.sleep(.35)
    check('cancel preserves unsaved code', 'Keep this edit' in client.contents(code)
          and source.read_text() == originals[source])
    repeated_open()
    answer(discard)
    client.wait('new source visible', lambda: visible(last.name) and client.contains_text('Final choice'))
    check('latest source Open wins after Discard', not visible(first.name)
          and all(p.read_text() == v for p,v in originals.items()))
    shot('replacement')

    code = edit(source)
    repeated_open()
    external = '# Updated by another application\n'
    source.write_text(external)
    answer(save)
    overwrite = tr('Overwrite', '覆盖')
    client.wait('conflict named', lambda: visible(overwrite) and client.text(f'“{source.name}”'))
    launch(first)
    check('conflict keeps destination', destination(last) and not destination(first))
    shot('source-conflict')
    client.click(cancel)
    client.wait('conflict cancelled', lambda: not visible(overwrite))
    check('conflict keeps both versions', source.read_text() == external and 'Keep this edit' in client.contents(code))
    source.write_text(originals[source])
    repeated_open()
    answer(save)
    client.wait('saved and opened', lambda: visible(last.name) and client.contains_text('Final choice'))
    check('saved the source only', source.read_text() == originals[source]+'# Keep this edit\n'
          and all(p.read_text() == originals[p] for p in (first,last,doc)))
    source.write_text(originals[source])

    edit(source)
    md = edit(doc)
    keys([0xffe9, 0xffc1])
    prompt(doc, quitting=True)
    keys([0xff0d])
    client.wait('Return cancels Markdown prompt', lambda: not visible(discard))
    time.sleep(.35)
    check('Return never writes either file', doc.read_text() == originals[doc]
          and source.read_text() == originals[source])
    keys([0xffe9, 0xffc1])
    prompt(doc, quitting=True)
    launch(first)
    check('other file cannot replace quit', asked(doc) and not visible(first.name))
    shot('dirty-quit')
    client.click(discard)
    prompt(source, quitting=True)
    shot('second-quit')
    answer(cancel)
    check('cancel quit retains Markdown edit', 'Keep this edit' in client.contents(md)
          and client.text(tr('Unsaved','未保存')))
    shot('after-cancel')
    keys([0xffe9, 0xffc1])
    prompt(doc, quitting=True)
    client.click(save)
    prompt(source, quitting=True)
    answer(cancel)
    check('explicit save persists when next question cancelled',
          doc.read_text() == originals[doc]+'# Keep this edit\n' and source.read_text() == originals[source])
    client.click(close_doc)
    client.wait('source editor returns', lambda: visible(close_code) and client.contains_text('Keep this edit'))
    check('other edit and chat draft retained', client.contents(composer()) == draft)
    shot('returned')
    client.click(close_code)
    prompt(source)
    launch(last)
    check('Open never repurposes a close confirmation', not destination(last))
    answer(discard)
    check('original source unchanged', source.read_text() == originals[source])
    client.wait('source closed', lambda: not visible(close_code))
    # Reverse the order and exercise a complete shutdown, including
    # the case where both editors keep their buffers until the last answer.
    originals[doc] = doc.read_text()
    edit(doc)
    edit(source)
    keys([0xffe9, 0xffc1])
    prompt(source, quitting=True)
    client.click(discard)
    prompt(doc, quitting=True)
    answer(cancel)
    check('reverse order cancel retains source', visible(close_code) and client.contains_text('Keep this edit'))
    shot('reverse-cancel')
    keys([0xffe9, 0xffc1])
    prompt(source, quitting=True)
    client.click(discard)
    prompt(doc, quitting=True)
    client.click(discard)
    client.process.wait(timeout=15)
    check('explicit double discard exits without writing',
          client.process.returncode == 0 and all(p.read_text() == v for p, v in originals.items()))


def replace_opening(root, client, visible, composer, shot, check, keys):
    launch = desktop_launcher(client)
    project = root/'project'
    new = project/'replacement.md'
    marker = 'Read the newer document'
    new.write_text('# Selected document\n\n' + marker + '\n')
    draft = 'Keep the original draft while opening.'
    client.edit(composer(), draft)
    launch(project/'pending.md')
    launch(new)
    client.wait('one document has rendered', lambda: client.contains_text(marker)
                or client.contains_text('Bounded native reading.'))
    shot('after-replacement')
    check('newest desktop open wins', visible(new.name, 'label') and client.contains_text(marker))
    check('no previous document text', not client.contains_text('Bounded native reading.'))
    check('draft survives replacement', client.contents(composer()) == draft)

    # A newer open may never discard an edited page without confirmation.
    def open_editor():
        client.reading_mode('Edit')
        return client.wait('editable replacement', lambda: client.find(lambda n:
            n.get_role_name() == 'text' and client.showing(n)
            and n.get_state_set().contains(client.api.StateType.EDITABLE)
            and marker in (client.contents(n) or '')))

    editor = open_editor()
    original = new.read_text()
    edited = original + 'Keep this edit.\n'
    client.edit(editor, edited)
    client.wait('dirty replacement', lambda: client.text('Unsaved'))
    other = project/'next.md'
    other.write_text('# Next document\n\nAfter explicit save.\n')
    latest = project/'newest & final.md'
    latest.write_text('# Most recent document\n\nFinal destination.\n')
    unchanged = {file: file.read_text() for file in (other, latest)}

    def confirm_latest():
        launch(other)
        client.wait('first destination', lambda: visible('Discard') and client.text(f'“{other.name}”'))
        launch(latest)
        client.wait('updated destination', lambda: client.text(f'“{latest.name}”'))
        count = sum(1 for n in client.tree() if client.showing(n)
                    and n.get_name() == 'Discard' and n.get_role_name() == 'button')
        check(f'just one unsaved changes dialog after two opens (saw {count})',
              count == 1 and not client.text(f'“{other.name}”'))

    confirm_latest()
    shot('protected-edit')
    client.click('Cancel')
    client.wait('return to editor', lambda: not visible('Discard') and visible(new.name))
    check('cancel retains the edited page in memory only',
          client.contents(editor) == edited and new.read_text() == original)
    shot('after-cancel')
    client.click('Close document')
    client.wait('dirty close', lambda: visible('Discard') and client.text('Save changes?'))
    launch(other)
    check('desktop open cannot replace a close confirmation',
          client.text('Save changes?') and not client.text('Save changes before opening'))
    shot('protected-close')
    client.click('Cancel')
    client.wait('cancel close', lambda: not visible('Discard') and visible(new.name))
    keys([0xffe9, 0xffc1])  # Alt+F4 on the main window
    client.wait('dirty quit', lambda: visible('Discard') and client.text('Save changes before closing?'))
    launch(other)
    check('desktop open cannot replace a quit confirmation',
          client.text('Save changes before closing?') and not client.text('Save changes before opening'))
    shot('protected-quit')
    keys([0xff1b])  # Escape
    client.wait('cancel quit', lambda: not visible('Discard') and visible(new.name))
    check('cancel close and quit keeps both drafts',
          client.contents(editor) == edited and client.contents(composer()) == draft)
    confirm_latest()
    external = '# Edited elsewhere\n'
    new.write_text(external)
    client.click('Save')
    warning = 'The file changed on disk. Your edits are still here. Copy them before reloading.'
    client.wait('save conflict', lambda: not visible('Discard') and visible(warning, 'label'))
    check('failed save keeps local edit and external change',
          visible(new.name) and client.contents(editor) == edited and new.read_text() == external)
    shot('save-conflict')
    # Restore the original revision in this private fixture. A plain Save
    # must never repeat the previous, failed Save-and-Open operation.
    new.write_text(original)
    client.workspace_action('Save current page (Ctrl+S)', 'Close document')
    client.wait('standalone save', lambda: new.read_text() == edited and not client.text('Unsaved'))
    check('retry did not follow the failed destination',
          visible(new.name) and not visible(latest.name) and client.contents(editor) == edited
          and not visible(warning))
    edited += 'Save before opening the selected file.\n'
    client.edit(editor, edited)
    client.wait('dirty after retry', lambda: client.text('Unsaved'))
    confirm_latest()
    client.click('Save')
    client.wait('explicit save and open', lambda: visible(latest.name)
                and client.contains_text('Final destination.'))
    check('explicit save writes only the previous page',
          new.read_text() == edited and all(p.read_text() == v for p, v in unchanged.items()))
    shot('after-save')
    launch(new)
    client.wait('reopen saved document', lambda: visible(new.name) and client.contains_text('Keep this edit.'))
    editor = open_editor()
    client.edit(editor, edited + 'Discard this change.\n')
    client.wait('dirty again', lambda: client.text('Unsaved'))
    confirm_latest()
    client.click('Discard')
    client.wait('explicit discard and open', lambda: visible(latest.name)
                and client.contains_text('Final destination.'))
    check('discard leaves all three files untouched',
          new.read_text() == edited and all(p.read_text() == v for p, v in unchanged.items()))
    client.click('Close document')
    client.wait('replacement closed', lambda: not visible('Close document') and not visible(latest.name))
    check('chat survives closing the replacement', client.contents(composer()) == draft)


def exercise(root, bundle, client, titles, visible, select, composer, shot, check, keys):
    mode = client.reading_mode

    def open_file(path, text):
        subprocess.run([str(bundle / 'codex-thread-studio-gnome'), str(path)],
                       check=True, timeout=12, capture_output=True)
        client.wait('reader text ' + text, lambda: client.contains_text(text) and visible('Close document'))

    def switch(name, expected):
        select(name)
        client.wait('switched to ' + name, lambda: visible('Connected', 'label')
                    and client.contents(composer()) == expected)
        time.sleep(.35)

    first = root / 'project' / 'operations.md'
    second = root / 'protocol' / 'handoff.md'
    first.write_text('# Scheduled jobs\n\nFirst project notes\n')
    second.write_text('# Version update\n\nSecond project notes\n')
    original = 'Draft for scheduled jobs'
    other = 'Independent version notes'
    client.edit(composer(), original)
    open_file(first, 'First project notes')
    mode('Source')
    client.wait('source mode', lambda: client.contains_text('# Scheduled jobs'))
    shot('first')
    switch(titles['other'], '')
    shot('second-empty')
    check('fresh selection hides previous document', not visible('Close document')
          and not client.contains_text('First project notes'))
    client.edit(composer(), other)
    open_file(second, 'Second project notes')
    shot('second')
    switch(titles['target'], original)
    client.wait('restored source', lambda: client.contains_text('# Scheduled jobs'))
    check('first session restores its own source view', not client.contains_text('Second project notes'))
    shot('restored')
    client.click('Close document')
    client.wait('first closed', lambda: not visible('Close document'))
    client.click('Files')
    client.wait('project tree', lambda: visible('operations.md'))
    client.edit(visible('Filter expanded folders'), 'operations')
    time.sleep(.4)
    switch(titles['other'], other)
    client.wait('restored preview', lambda: client.contains_text('Second project notes'))
    check('second restores preview without files', not visible('Close files') and not client.contains_text('# Version update'))
    client.click('Close document')
    client.wait('second closed', lambda: not visible('Close document'))
    switch(titles['target'], original)
    client.wait('restored files', lambda: visible('Close files') and visible('operations.md'))
    check('files retain the correct project', not visible('handoff.md'))
    shot('files')
    switch(titles['other'], other)
    check('explicit close clears session memory', not visible('Close files') and not visible('Close document'))

    search = visible('Search sessions or paths', 'entry')
    client.edit(search, 'project-oc')
    select('Native target')
    client.edit(search, '')
    client.wait('OpenCode history', lambda: visible('OpenCode private answer') and visible('Connected', 'label'))
    check('same ID on another backend starts without files or draft',
          not visible('Close files') and not client.contents(composer()))
    switch(titles['target'], original)
    client.wait('restored files after backend switch', lambda: visible('operations.md'))
    check('filter survives backend switch', client.contents(visible('Filter expanded folders')) == 'operations')
    client.click('Close files')
    open_file(first, 'First project notes')
    mode('Edit')
    editor = client.wait('edit document', lambda: client.find(lambda n: n.get_role_name() == 'text'
                         and client.showing(n) and n.get_state_set().contains(client.api.StateType.EDITABLE)
                         and client.contents(n).startswith('# Scheduled jobs')))
    addition = 'Reviewed.\n'
    before = first.read_text()
    updated = before + addition
    assert client.api.EditableText.insert_text(editor.get_editable_text_iface(), len(before), addition, len(addition))
    client.wait('changed buffer', lambda: client.contents(editor) == updated)
    select(titles['other'])
    client.wait('unsaved changes notice', lambda: client.text('Save or discard changes before switching sessions'))
    check('dirty editor blocks switching without saving or losing draft', client.contents(editor) == updated
          and client.contents(composer()) == original and first.read_text() != updated)
    shot('protected')
    client.workspace_action('Save current page (Ctrl+S)', 'Close document')
    client.wait('saved original', lambda: first.read_text() == updated)
    time.sleep(.5)
    switch(titles['other'], other)
    check('save permits switching', not visible('Close document') and second.read_text().startswith('# Version update'))
    switch(titles['target'], original)
    client.wait('saved document restored', lambda: client.contains_text('Reviewed.'))
    client.click('Close document')
    client.wait('document closed', lambda: not visible('Close document'))

    def connected(project):
        path = root / 'home' / (project + '.pid')
        client.wait('terminal in ' + project, lambda: visible('Hide terminal') and path.exists()
                    and path.read_text().isdigit() and client.text('private-shell · Connected')
                    and visible(str(root / project)))
        return Path('/proc') / path.read_text()

    def enter(command):
        client.click('Hide terminal')
        client.wait('hidden', lambda: not visible('Hide terminal'))
        client.click('Terminal')
        client.wait('focused', lambda: visible('Hide terminal'))
        time.sleep(.35)
        for char in command:
            keys([ord(char)])
        keys([0xff0d])

    def stop(pid):
        client.click('Terminal actions')
        item = client.wait('stop menu', lambda: visible('Stop terminal', 'menu item'))
        time.sleep(.32)
        client.activate(item)
        alert = client.wait('stop confirmation', lambda: visible('Stop terminal?', 'alert'))
        time.sleep(.4)
        client.click('Stop terminal', alert)
        client.wait('PTY process reaped', lambda: not pid.exists() and not visible('Hide terminal'))

    client.click('Terminal')
    a = connected('project')
    enter('echo first > local')
    client.wait('first PTY marker', (root / 'project/local').exists)
    switch(titles['other'], other)
    check('first terminal stays alive but hidden', a.exists() and not visible('Hide terminal'))
    client.click('Terminal')
    b = connected('protocol')
    enter('echo second > local')
    client.wait('second PTY marker', (root / 'protocol/local').exists)
    check('separate processes and input destinations', a != b and (root / 'project/local').read_text() == 'first\n'
          and (root / 'protocol/local').read_text() == 'second\n')
    shot('terminal-second')
    keys([0xffe9, 0xffc1])
    confirmation = client.wait('multi-terminal quit', lambda: visible('Quit Studio and stop all terminals?', 'alert'))
    time.sleep(.35)
    client.click('Cancel', confirmation)
    client.wait('cancel quit', lambda: not visible('Quit Studio and stop all terminals?'))
    switch(titles['target'], original)
    check('restored original shell after cancelled quit', connected('project') == a and a.exists() and b.exists())
    shot('terminal-first')
    stop(a)
    switch(titles['other'], other)
    check('stopping first terminal leaves second alive', connected('protocol') == b and b.exists())
    enter('echo resumed > local')
    client.wait('second still accepts input', lambda: (root / 'protocol/local').read_text() == 'resumed\n')
    stop(b)
    check('both PTYs reaped with no cross writes', not a.exists() and not b.exists()
          and (root / 'project/local').read_text() == 'first\n')


def table_visit(root, bundle, client, titles, visible, select, composer, shot, check, keys, owned, point):
    table = root / 'project/table.md'
    table.write_text('# Checkpoints\n\n| Item | Status | Owner |\n| --- | --- | --- |\n'
                     + ''.join(f'| Step {i} | Complete | Build |\n' for i in range(1, 52)))
    subprocess.run([str(bundle / 'codex-thread-studio-gnome'), str(table)],
                   check=True, timeout=12, capture_output=True)
    client.wait('ready table', lambda: visible('Step 1') and visible('Close document'))
    client.click('Next table page')
    client.wait('second page', lambda: visible('Step 51') and client.text('51 of 51 rows'))
    client.click('Columns 3/3')
    item = client.wait('Owner column', lambda: visible('Owner', 'check box'))
    for _ in range(24):
        focused = client.find(lambda n: n.get_state_set().contains(client.api.StateType.FOCUSED))
        parent = item.get_parent()
        if focused and (client.within(focused, item)
                        or (parent and parent.get_role_name() == 'list item' and client.within(focused, parent))):
            keys([0x20])
            break
        keys([0xff09])
    else:
        raise AssertionError('Owner checkbox not reachable')
    client.click('Apply')
    client.wait('filtered second page', lambda: client.text('Columns 2/3') and visible('Step 51') and not visible('Build'))
    shot('filtered')
    select(titles['other'])
    client.wait('hidden first table', lambda: not visible('Close document') and visible('Connected','label'))
    select(titles['target'])
    client.wait('table returned', lambda: visible('Step 1') or visible('Step 51'))
    shot('returned')
    check('table page and columns returned together', client.text('Columns 2/3') and visible('Step 51')
          and not visible('Build') and client.text('51 of 51 rows'))
    select(titles['other'])
    client.wait('table hidden for replacement', lambda: not visible('Close document') and visible('Connected','label'))
    table.write_text('# Updated\n\n| New | Owner | Result |\n| --- | --- | --- |\n| Replaced | Agent | Ready |\n')
    select(titles['target'])
    client.wait('updated table', lambda: visible('Replaced'))
    check('different revision drops old table state', visible('Ready') and client.text('Columns 3/3'))
    shot('replaced')

    # Wide Markdown tables have two nested scroll axes independent of the
    # document. Verify an actual rendered cell after the table is remounted.
    wide = root / 'project' / 'wide.md'
    wide.write_text('# Acceptance report\n\n| Case | Site | Build | Owner | Results | Notes |\n'
                    '|---|---|---|---|---|---|\n'
                    + ''.join(f'| C{i:03} | Site {i:03} | R4 | Team | Passed | Review |\n'
                              for i in range(1, 102)))
    draft = 'Follow up on the results table.'
    client.edit(composer(), draft)
    subprocess.run([str(bundle / 'codex-thread-studio-gnome'), str(wide)],
                   check=True, timeout=12, capture_output=True)
    client.wait('wide first page', lambda: visible('C001'))
    client.click('Next table page')

    def bounds(node):
        return node.get_component_iface().get_extents(client.api.CoordType.WINDOW)

    def ready():
        # GTK detaches offscreen rows. C051 should leave the visible range
        # when restoring a position a few rows into the page.
        return client.text('51–100 of 101 rows') and visible('C058', 'table cell')

    def position():
        header = bounds(visible('Case', 'filler'))
        rows = {}
        for node in client.tree():
            if node.get_role_name() == 'table cell' and client.showing(node):
                name = node.get_name()
                if name and name.startswith('C') and name[1:].isdigit():
                    box = bounds(node)
                    if header.y + 90 < box.y < header.y + 350:
                        rows[name] = box.y - header.y
        return header.x, rows

    client.wait('wide second page', ready)
    top = client.wait('initial row', lambda: visible('C051', 'table cell'))
    time.sleep(.6)

    def arrows():
        controls = []
        for name in ('Previous table page', 'Next table page'):
            matches = [bounds(n) for n in client.tree() if client.showing(n)
                       and n.get_role_name() == 'button' and n.get_name() == name]
            b = max(matches, key=lambda box: box.x)
            controls.append((b.x, b.y, b.width, b.height))
        return controls

    pager = arrows()
    (root / 'page-buttons.txt').write_text(repr(pager))
    start = position()
    point(client, owned, bounds(top), 0x110, hover_only=True)
    for axis in (0, 0, 0, 1, 1):
        owned.call('NotifyPointerAxisDiscrete', owned.GLib.Variant('(ui)', (axis, 1)))
        time.sleep(.1)
    time.sleep(.8)
    before = position()
    shot('wide')
    assert before[0] < start[0] - 20 and before[1] and before[1] != start[1], (start, before)
    row = sorted(before[1])[len(before[1]) // 2]

    def verify(kind):
        time.sleep(.7)
        after = position()
        shot(kind)
        (root / (kind + '-positions.txt')).write_text(f'{start!r}\n{before!r}\n{after!r}\n')
        check(kind + ' retains table viewport', abs(after[0] - before[0]) <= 2
              and abs(after[1].get(row, -1000) - before[1][row]) <= 2)
        check(kind + ' retains draft', client.contents(composer()) == draft)

    select(titles['other'])
    client.wait('wide table hidden', lambda: not visible('Close document') and visible('Connected', 'label'))
    select(titles['target'])
    client.wait('reopened second page', ready)
    verify('wide-return')
    client.reading_mode('Source')
    client.wait('wide Source', lambda: client.contains_text('| C001 |'))
    client.reading_mode('Preview')
    client.wait('second page after Source', ready)
    verify('wide-preview')
    client.click('Next table page')
    client.wait('final single row', lambda: visible('C101'))
    shot('wide-last')
    check('short final range keeps both pager buttons in place', pager == arrows())
    client.click('Previous table page')
    client.wait('second page again', ready)
    time.sleep(.4)
    check('paging back keeps both pager buttons in place', pager == arrows())


def tab_to_preview(client, page, keys, check, parent):
    # Traversing the transcript would scroll it and can cost hundreds of Tabs.
    for _ in range(12):
        page.clear_cache()
        if page.get_state_set().contains(client.api.StateType.FOCUSED):
            break
        keys([0xff09])
    page.clear_cache()
    check(f'Tab reaches Preview from {parent} without traversing chat',
          page.get_state_set().contains(client.api.StateType.FOCUSED))


def link_visit(root, client, titles, visible, select, composer, shot, check, keys, owned, click):
    from reader_links import NOTES, SOURCE

    base = root/'project'
    (base/'notes').mkdir()
    index = base/'index.md'
    notes = base/'notes/验证.md'
    index.write_text(SOURCE)
    notes.write_text(NOTES)
    draft = 'Keep the selected document and draft · 保留当前文档'
    client.edit(composer(), draft)
    launch = desktop_launcher(client)

    def preview(text):
        return client.wait(text, lambda: client.find(lambda n: client.showing(n)
            and n.get_role_name() == 'text' and n.get_name() == 'Preview'
            and text in (client.contents(n) or '')))

    def follow(from_files=False):
        page = preview('Related document')
        if from_files:
            tab_to_preview(client, page, keys, check, 'Files')
            check('Files keeps the current chat turn', visible('8 / 8', 'label'))
        else:
            owned.focus_only_window()
            client.focus_by_tab(page, keys)
        pos = client.contents(page).index('Related document') + 1
        assert client.api.Text.set_caret_offset(page.get_text_iface(), pos)
        keys([0xffe3, 0xff0d])
        preview('Release checks')
        client.wait('return to index', lambda: visible('Back to index.md'))

    launch(index)
    follow()
    updated = NOTES + '\nReload confirmed.\n'
    notes.write_text(updated)
    client.workspace_action('Reload saved document', 'Back to index.md')
    preview('Reload confirmed.')
    check('reload retains the linked return action', visible('Back to index.md'))
    client.click('Back to index.md')
    preview('Related document')
    check('back within a session returns to the host entry', visible('Close document'))
    follow()

    def switch_away(view):
        select(titles['other'])
        client.wait('other workspace', lambda: visible('Connected', 'label')
                    and not visible(notes.name) and not client.contents(composer()))
        check(f'{view} leaves no link in the other session',
              not visible('Back to index.md') and not visible('Close document'))
        select(titles['target'])

    def linked_line():
        return client.find(lambda n: client.showing(n) and n.get_role_name() == 'label'
                           and n.get_name().endswith(' · Line 7'))

    def at_link():
        return client.contains_text('## Details') and linked_line()

    client.reading_mode('Source')
    client.wait('source of linked document', at_link)
    shot('before-switch')
    switch_away('Source')
    client.wait('linked source reopened', lambda: visible(notes.name)
                and at_link() and client.contents(composer()) == draft)
    shot('after-switch')
    check('return keeps the document but drops the link stack',
          visible('Close document') and not visible('Back to index.md'))
    client.click('Close document')
    client.wait('reader closes in one step', lambda: not visible(notes.name)
                and not visible('Close document') and not visible(index.name))

    # Files is the host parent. It must survive even though the separate
    # Markdown link stack has expired.
    client.click('Files')
    entry = client.wait('file list', lambda: visible(index.name, 'label'))
    click(entry.get_component_iface().get_extents(client.api.CoordType.WINDOW))
    follow(from_files=True)
    switch_away('Preview')
    preview('Reload confirmed.')
    check('linked Preview returns without stale back action',
          visible('Close document') and not visible('Back to index.md') and linked_line())
    client.click('Close document')
    client.wait('original Files parent', lambda: visible('Close files') and visible(index.name, 'label'))
    check('Files parent returns at the original turn', visible('8 / 8', 'label'))
    shot('files-parent')
    client.click('Close files')
    client.wait('workspace dismissed', lambda: not visible('Close files'))
    check('restoring and closing preserve draft and both originals',
          client.contents(composer()) == draft and index.read_text() == SOURCE and notes.read_text() == updated)


def workspace_focus(root, bundle, client, visible, composer, shot, check, keys, click):
    path = root / 'project' / 'review.md'
    path.write_text('# Validation\n\nReview the timeout and retry policy.\n\n'
                    '| Stage | Result |\n|---|---|\n| Queue | Ready |\n| Worker | Passed |\n')
    field = composer()
    draft = '检查 📑 中文草稿 · before sending'
    client.edit(field, draft)
    api = client.api.Text
    iface = field.get_text_iface()
    start = draft.index('中文')
    assert api.set_caret_offset(iface, start)

    def press(name):
        control = client.wait(name, lambda: visible(name))
        click(control.get_component_iface().get_extents(client.api.CoordType.WINDOW))

    def focused(node):
        node.clear_cache()
        return node.get_state_set().contains(client.api.StateType.FOCUSED)

    def opened():
        return visible('Close document') and client.contains_text('Review the timeout')

    press('Files')
    client.wait('file list', lambda: visible('review.md'))
    press('review.md')
    client.wait('preview from files', opened)
    shot('nested')
    press('Close document')
    client.wait('returned to files', lambda: visible('review.md') and visible('Close files'))
    shot('parent')
    check('return to files does not focus composer', not focused(field))
    keys([0xff0d])
    client.wait('Enter reopens selected file', opened)
    press('Close document')
    client.wait('second return to files', lambda: visible('review.md') and visible('Close files'))
    press('Close files')
    client.wait('workspace dismissed', lambda: not visible('Close files'))
    shot('chat')
    check('composer focused after closing files', focused(field))
    check('caret restored after closing files', api.get_caret_offset(iface) == start)
    keys([ord('a')])
    expected = draft[:start] + 'a' + draft[start:]
    client.wait('type into draft', lambda: client.contents(field) == expected)
    keys([0xffe1, 0xff53])
    keys([0xffe1, 0xff53])
    client.wait('draft selected', lambda: api.get_n_selections(iface) == 1)
    subprocess.run([str(bundle / 'codex-thread-studio-gnome'), str(path)],
                   check=True, timeout=12, capture_output=True)
    client.wait('direct preview', opened)
    check('desktop open preserves active draft selection',
          focused(field) and api.get_n_selections(iface) == 1)
    shot('direct')
    press('Close document')
    client.wait('viewer dismissed', lambda: not visible('Close document'))
    shot('selection')
    check('direct close restores selected text', focused(field) and api.get_n_selections(iface) == 1)
    keys([ord('b')])
    client.wait('replace selection', lambda: client.contents(field) == expected.replace('中文', 'b'))
    check('replacement caret', api.get_caret_offset(iface) == start + 2)
    shot('resumed')

    # A non-pointer close can occur while another control already has focus.
    press('Files')
    client.wait('files again', lambda: visible('Close files'))
    press('Search sessions or paths')
    search = visible('Search sessions or paths', 'entry')
    keys([ord('d')])
    client.wait('session filter', lambda: client.contents(search) == 'd')
    client.click('Close files')
    client.wait('close without a pointer click', lambda: not visible('Close files'))
    keys([ord('c')])
    client.wait('continue typing into search', lambda: client.contents(search) == 'dc')
    check('search keeps focus and draft intact', client.contents(field) == expected.replace('中文', 'b'))


def tree_visit(root, client, titles, visible, select, shot, check, keys, click):
    folder = root / 'project' / 'validation' / 'builds'
    folder.mkdir(parents=True)
    for i in range(1, 81):
        (folder / f'build-{i:02}.md').write_text(f'# Run {i}\n')
    (root / 'protocol' / 'other.md').write_text('# Delivery\n')

    def bounds(name):
        item = visible(name, 'label')
        if item:
            box = item.get_component_iface().get_extents(client.api.CoordType.WINDOW)
            if 0 < box.y < 920 and box.width > 0:
                return box

    def expand(name):
        rect = client.wait(name, lambda: bounds(name))
        click(rect)

    client.click('Files')
    expand('validation')
    expand('builds')
    client.wait('children', lambda: bounds('build-01.md'))
    keys([0xff57])
    client.wait('scrolled to end', lambda: bounds('build-80.md'))
    time.sleep(.7)
    # Restore a middle row separately from the sticky end of the list.
    end = bounds('build-80.md').y
    for _ in range(2):
        keys([0xff55])
        time.sleep(.4)
    marker = next(f'build-{i:02}.md' for i in range(50, 80)
                  if (box := bounds(f'build-{i:02}.md')) and 290 < box.y < 620)
    last = bounds(marker).y
    assert not bounds('build-80.md')
    (root / 'tree-offsets.txt').write_text(f'{marker} {last} {end}')
    shot('tree-before')
    select(titles['other'])
    client.wait('left first tree', lambda: visible('Connected','label') and not visible('Close files'))
    client.click('Files')
    client.wait('different project', lambda: bounds('other.md'))
    check('independent tree root', not visible('builds'))
    select(titles['target'])
    client.wait('returned tree', lambda: visible('Close files') and visible('Connected','label') and not visible('other.md'))
    time.sleep(1.25)
    shot('tree-after')
    after = bounds(marker)
    with (root / 'tree-offsets.txt').open('a') as log:
        log.write(f' {after.y if after else None}')
    check('nested file expansion and scroll returned', after is not None and abs(after.y - last) <= 2)
    select(titles['cold'])
    client.wait('new session in same project', lambda: visible('Connected','label') and not visible('Close files'))
    client.click('Files')
    client.wait('same project root', lambda: bounds('validation'))
    check('new session starts with collapsed descendants even in same project', not visible('builds'))
    shot('tree-clean')
    expand('validation')
    expand('builds')
    client.wait('same directory expanded', lambda: bounds('build-01.md'))
    keys([0xff57])
    client.wait('second at end', lambda: bounds('build-80.md'))
    time.sleep(.6)
    select(titles['target'])
    client.wait('middle row restored in shared project', lambda: bounds(marker) and abs(bounds(marker).y - last) <= 2)
    select(titles['cold'])
    client.wait('end restored in shared project', lambda: bounds('build-80.md') and abs(bounds('build-80.md').y - end) <= 2)
    shot('tree-end')
    check('same directory sessions keep independent positions', abs(bounds('build-80.md').y - end) <= 2)


WEIGHT_PROFILES = {'light': (14, 400, 500, 16), 'dark': (11, 600, 400, 16), 'zh': (20, 500, 600, 24)}


def prepare_weights(root, profile):
    import json
    ui, body, code, size = WEIGHT_PROFILES[profile]
    settings = root / 'config/codex-thread-studio/settings.json'
    config = json.loads(settings.read_text())
    config.update(language='zh-CN' if profile == 'zh' else 'en-US', typography=dict(
        uiFontFamily='DejaVu Sans', uiFontSize=ui, uiFontWeight=400,
        contentFontFamily='DejaVu Sans', contentFontSize=size, contentFontWeight=body,
        workspaceFontFamily='DejaVu Sans', workspaceFontSize=ui,
        codeFontFamily='monospace', codeFontSize=min(size, 18), codeFontWeight=code,
        highContrast=profile == 'zh'))
    settings.write_text(json.dumps(config))
    shell = settings.with_name('gnome.json')
    shell.write_text(json.dumps(dict(json.loads(shell.read_text()), theme='light' if profile == 'light' else 'dark')))
    messages = root / 'raw-items.json'
    rows = json.loads(messages.read_text())
    rows[-1]['text'] = ('### 重试策略 · Retry policy\n\n'
                       '队列繁忙时，**保留草稿**。使用 `retry`，**避免 `force` 重复发送**。\n\n'
                       '| 阶段 | 检查结果 |\n|---|---|\n| 入队 | **消息已保存** |\n| 恢复 | 等待确认 |')
    messages.write_text(json.dumps(rows))
    (root/'project/recovery.md').write_text(
        '# 连接恢复 · Recovery\n\n断线后，**检查状态**。用 `resume` 恢复，**不要 `resend`**。\n\n'
        '```rust\nlet retry_count = 3;\n```\n\n'
        '| 步骤 | 目标 |\n|---|---|\n| 恢复连接 | 保留上次进度 |\n| 检查队列 | **避免重复** |\n')


def weight_profile(root, bundle, client, visible, composer, shot, check):
    import json

    profile = (root/'type-profile').read_text()
    draft = '请核对恢复流程，保留未发送的内容。'
    client.edit(composer(), draft)
    client.wait('chat table', lambda: visible('消息已保存', 'label'))
    shot('chat')

    # Compare the real label fonts with a compact shell control. GTK exposes
    # point sizes via accessibility, so avoid assuming a screen DPI here.
    def typeface(node):
        run, _, _ = client.api.Text.get_attribute_run(node.get_text_iface(), 0, True)
        return {k: run.get(k) for k in ('size', 'family-name', 'weight')}

    reference = visible('运行' if profile == 'zh' else 'Active', 'label')
    scope = typeface(reference)
    path = root/'project/recovery.md'
    subprocess.run([str(bundle/'codex-thread-studio-gnome'), str(path)], check=True, timeout=12, capture_output=True)
    client.wait('preview heading', lambda: client.contains_text('连接恢复 · Recovery'))
    client.wait('reader table', lambda: visible('避免重复', 'label'))
    shot('split')
    caption = '列 2/2' if profile == 'zh' else 'Columns 2/2'
    labels = [n for n in client.tree() if n.get_role_name() == 'label' and client.showing(n)
              and n.get_name() == caption]
    roles = {'scope': scope,
             'columns': [typeface(n) for n in labels], 'sql': typeface(visible('SQL', 'label'))}
    captions = [n for n in client.tree() if n.get_role_name() == 'label' and client.showing(n)
                and n.get_name() == 'rust']
    roles['code'] = [typeface(n) for n in captions]
    (root / 'toolbar-fonts.json').write_text(json.dumps(roles, indent=2))
    # More than one chat turn can be visible. Require labels in both
    # panes, including every earlier table still exposed by GTK.
    reader = client.contains_text('连接恢复 · Recovery')
    check('chat and reader column menus use compact interface text',
          {client.within(n, reader) for n in labels} == {True, False}
          and all(font == scope for font in roles['columns']))
    check('SQL uses compact interface text', roles['sql'] == scope)
    _, body, code, _ = WEIGHT_PROFILES[profile]
    samples = {}
    for anchor, ranges in [
        ('队列繁忙时', [('保留草稿', body+100), ('retry', code), ('force', code+100)]),
        ('消息已保存', [('消息已保存', body+100)]),
        ('连接恢复 · Recovery', [('Recovery', body+100), ('检查状态', body+100),
                               ('resume', code), ('resend', code+100), ('retry_count', code)]),
        ('避免重复', [('避免重复', body+100)]),
    ]:
        node = client.find(lambda n: client.showing(n) and n.get_text_iface()
                           and anchor in (client.contents(n) or ''))
        assert node, anchor
        text = client.contents(node)
        for needle, expected in ranges:
            # AT-SPI uses Unicode character positions, including in mixed Chinese/Latin runs.
            pos = text.index(needle)
            run, _, _ = client.api.Text.get_attribute_run(node.get_text_iface(), pos, True)
            samples[needle] = int(run['weight'])
            check(f'{needle} uses weight {expected} (observed {samples[needle]})', samples[needle] == expected)
    preview = client.contains_text('连接恢复 · Recovery')
    def rect(node):
        return node.get_component_iface().get_extents(client.api.CoordType.WINDOW)
    def ancestor(node, role):
        while node and node.get_role_name() != role:
            node = node.get_parent()
        assert node, role
        return node
    outer = rect(ancestor(preview, 'scroll pane'))
    label = '复制代码' if profile == 'zh' else 'Copy code'
    copy = client.find(lambda n: n.get_role_name() == 'button' and n.get_name() == label
                       and client.showing(n) and client.within(n, preview))
    assert copy
    table = rect(ancestor(visible('避免重复', 'label'), 'scroll pane'))
    button = rect(copy)
    check(f'table with adjacent code keeps the left reading margin ({table.x - outer.x}px)',
          abs(table.x - outer.x - 24) <= 2)
    check('code captions use compact interface text',
          any(client.within(n, preview) for n in captions) and all(font == scope for font in roles['code']))
    for name, box in [('code action', button), ('table viewport', table)]:
        gap = outer.x + outer.width - box.x - box.width
        check(f'{name} retains the right reading margin ({gap}px)', gap >= 23)
    client.click('关闭文档' if profile == 'zh' else 'Close document')
    client.wait('reader closed', lambda: not client.contains_text('连接恢复 · Recovery'))
    check('draft survives split', client.contents(composer()) == draft)
    return samples


def outline_tree(root, bundle, client, titles, visible, select, composer, shot, check, keys, owned, pointer):
    zh = (root/'outline-tree-zh').exists()
    monitor = (1280, 800) if zh else (1600, 1000)
    expand_label = '展开章节' if zh else 'Expand section'
    collapse_label = '收起章节' if zh else 'Collapse section'
    path = root / 'project' / 'deployment.md'
    path.write_text('# Release review\n\nSummary of the validation report.\n\n'
                    '## Power supply\n\n### Startup\n\n#### 充电电流与温度保护\n\n'
                    'Verify the maximum current at low temperature.\n\n'
                    '### Shutdown\n\n## Controller\n\n### Startup\n\n'
                    '#### Thermal limits\n\n### Recovery\n\n'
                    '# Release checklist\n\n## 量产前验证与检查结果 · Review of the final production readiness report\n\n'
                    '## Sign off\n')
    draft = 'Check the thermal limits before release'
    client.edit(composer(), draft)
    subprocess.run([str(bundle / 'codex-thread-studio-gnome'), str(path)], check=True, timeout=12, capture_output=True)
    client.wait('preview ready', lambda: visible('关闭文档' if zh else 'Close document') and client.contains_text('Summary of the validation report.'))

    def field():
        return client.find(lambda n: n.get_name() == ('筛选章节…' if zh else 'Filter sections…') and client.showing(n) and n.get_editable_text_iface())

    def row(name):
        return visible(name, 'label')

    def line(number):
        return client.find(lambda n: client.showing(n) and (n.get_name() or '').endswith(f'第 {number} 行' if zh else f'Line {number}'))

    def toggle(name, expand=False):
        action = (expand_label if expand else collapse_label) + ' · ' + name
        button = client.wait(action, lambda: visible(action, 'button'), seconds=4)
        rect = button.get_component_iface().get_extents(client.api.CoordType.WINDOW)
        pointer(client, owned, rect, 0x110, monitor=monitor)
        client.wait('changed ' + name, lambda: visible((collapse_label if expand else expand_label)
                    + ' · ' + name, 'button'))

    sidebar = '显示或隐藏会话侧栏' if zh else 'Toggle session sidebar'
    search = '搜索会话或目录' if zh else 'Search sessions or paths'

    def show_sessions(show):
        # In compact mode opening a document or selecting a session can
        # dismiss the overlay. Wait for its actual state before switching.
        time.sleep(.35)
        if bool(visible(search)) != show:
            client.click(sidebar)
            client.wait('session sidebar changed', lambda: bool(visible(search)) == show)
            time.sleep(.35)

    def switch(key):
        show_sessions(True)
        select(titles[key])
        client.wait('switched to ' + key, lambda: visible('已连接' if zh else 'Connected', 'label')
                    and client.contents(composer()) == (draft if key == 'target' else ''))
        time.sleep(.35)

    client.click('目录' if zh else 'Table of contents')
    client.wait('full tree', lambda: row('Thermal limits') and row('充电电流与温度保护') and field())
    shot('expanded')
    if zh:
        # High contrast paints outside widget allocations by default.
        # Check the rendered gap between the last table row and code title.
        from PIL import Image

        def label_bounds(name):
            return row(name).get_component_iface().get_extents(client.api.CoordType.WINDOW)

        cell, code = label_bounds('待测量'), label_bounds('rust')
        with Image.open(root / 'expanded.png') as image:
            # Labels can fill their entire table cell, including its edge.
            area = image.convert('L').crop((0, cell.y, cell.x + cell.width, code.y + code.height))
            rows = [area.crop((0, y, area.width, y + 1)) for y in range(area.height)]
            borders = [y for y, strip in enumerate(rows)
                       if sum(strip.histogram()[128:]) > area.width // 2]
            print('Panel border sample', area.size, cell.y, code.y, borders, flush=True)
            check('high contrast table and code borders have a clear gap',
                  len(borders) >= 2 and any(strip.getextrema()[1] < 48
                                            for strip in rows[borders[0]+1:borders[-1]]))
    toggle('Power supply')
    check('collapsing a section keeps siblings and document position',
          not row('Shutdown') and row('Thermal limits') and line(1))
    toggle('Release review')
    check('collapse root leaves second root visible', row('Release checklist') and not row('Controller'))
    toggle('Release review', True)
    check('expanding the root preserves the nested fold', not row('Shutdown') and row('Controller'))
    shot('folded')
    show_sessions(True)
    show_sessions(False)
    client.wait('collapsed sidebar', lambda: not row(titles['other']) and row('Controller'))
    shot('sidebar-hidden')
    show_sessions(True)
    client.wait('session list restored', lambda: row(titles['other']) and row('Controller'))
    check('sidebar toggling retains fold and source position', line(1) and not row('Shutdown'))
    switch('other')
    switch('target')
    client.wait('folded branch restored', lambda: field() and row('Controller')
                and visible(expand_label + ' · Power supply', 'button'))
    check('restored document has its own folds', not row('Shutdown') and line(1))
    entry = field()
    pointer(client, owned, entry.get_component_iface().get_extents(client.api.CoordType.WINDOW), 0x110, monitor=monitor)
    client.edit(entry, '充电电流')
    client.wait('folded descendant visible in filter', lambda: row('充电电流与温度保护'))
    check('filter reveals exact branch', row('Power supply') and row('Startup') and not row('Controller'))
    keys([0xff0d])
    client.wait('filtered source line', lambda: line(9))
    shot('filtered')
    client.edit(entry, '')
    client.wait('clearing restores folds', lambda: row('Controller') and not row('充电电流与温度保护'))
    check('clearing leaves the reading anchor and chat intact', line(9) and client.contents(composer()) == draft)
    keys([0xff09])
    keys([0xff50])
    keys([0xff51])
    client.wait('Left collapses focused branch', lambda: not row('Controller') and row('Release checklist'), seconds=5)
    keys([0xff53])
    client.wait('Right expands focused branch', lambda: row('Controller') and not row('Shutdown'), seconds=5)
    check('keyboard folding preserves the document', line(9))
    item = row('Thermal limits')
    pointer(client, owned, item.get_component_iface().get_extents(client.api.CoordType.WINDOW), 0x110, monitor=monitor)
    client.wait('pointer target after hidden headings', lambda: line(19))
    check('heading activation preserves the draft', client.contents(composer()) == draft)
    shot('jumped')
    switch('other')
    path.write_text(path.read_text() + '\nUpdated scope\n')
    switch('target')
    client.wait('new revision expanded', lambda: row('Shutdown') and row('Thermal limits'))
    check('revision invalidates prior folds', row('充电电流与温度保护') and client.contents(composer()) == draft)

    # Exercise a real indexed document, not just the ListModel. There are 100
    # roots, each with 99 children. Fold the first group before finding the last child.
    if not zh:
        import json
        report = root / 'project' / 'validation.md'
        count = 10_000
        report.write_text(''.join(
            f'# Group {i // 100:02}\n\n' if i % 100 == 0 else f'## Check {i:04}\n\n'
            for i in range(count)))
        timings = dict(headings=count, bytes=report.stat().st_size)

        def measure(key, start):
            timings[key] = round(1000 * (time.monotonic() - start))

        start = time.monotonic()
        subprocess.run([str(bundle / 'codex-thread-studio-gnome'), str(report)],
                       check=True, timeout=12, capture_output=True)
        client.wait('large document ready', lambda: not field() and line(1) and client.contains_text('Group 00'))
        measure('openMs', start)
        start = time.monotonic()
        client.click('Table of contents')
        client.wait('realized outline start', lambda: row('Check 0001') and field())
        measure('drawerMs', start)
        client.wait('no unrequested jump', lambda: not row('Check 9999') and line(1))
        toggle('Group 00')
        client.wait('second group', lambda: row('Group 01') and not row('Check 0001'))
        check('folded 99 children without moving the document', line(1))
        entry = field()
        pointer(client, owned, entry.get_component_iface().get_extents(client.api.CoordType.WINDOW), 0x110)
        start = time.monotonic()
        client.edit(entry, 'Check 9999')
        client.wait('last matching section', lambda: row('Group 99') and row('Check 9999'))
        measure('filterMs', start)
        start = time.monotonic()
        keys([0xff0d])
        client.wait('last section source line', lambda: line(19_999))
        measure('activationMs', start)
        shot('large-match')
        keys([0xff1b])
        client.wait('last heading in preview', lambda: not field() and client.contains_text('Check 9999'))
        check('last of ten thousand headings and intact draft', line(19_999) and client.contents(composer()) == draft)
        shot('large-jump')
        (root / 'large-outline.json').write_text(json.dumps(timings, indent=2) + '\n')


def outline_visit(root, bundle, client, titles, visible, select, composer, shot, check, keys, owned, pointer):
    first = root / 'project' / 'checkpoints.md'
    second = root / 'protocol' / 'handoff.md'
    first.write_text('# Deployment review\n\n## Final checks\n\n| Item | Status | Team |\n| --- | --- | --- |\n'
                     + ''.join(f'| Step {i} | ReadyNow | Build |\n' for i in range(1, 51))
                     + '| Step 51 | Ready for rollout | Release |\n')
    second.write_text('# Version update\n\nSecond project notes\n')
    query = 'Ready '

    def entry():
        return client.find(lambda n: client.showing(n) and n.get_name() == 'Search exact source text'
                           and n.get_editable_text_iface())

    def hit(line):
        return client.find(lambda n: n.get_role_name() == 'button' and n.get_name().startswith(f'{line} · ')
                           and client.showing(n))

    def open_file(path, text):
        subprocess.run([str(bundle / 'codex-thread-studio-gnome'), str(path)],
                       check=True, timeout=12, capture_output=True)
        client.wait('reader ' + text, lambda: visible('Close document') and client.contains_text(text))
        time.sleep(.4)

    def switch(key, draft):
        select(titles[key])
        client.wait('connected ' + key, lambda: visible('Connected', 'label') and client.contents(composer()) == draft)
        time.sleep(.4)

    def reveal():
        client.click('Search document')
        time.sleep(.4)
        return client.wait('search entry', entry)

    client.edit(composer(), 'Check release readiness')
    open_file(first, 'Step 1')
    field = reveal()
    pointer(client, owned, field.get_component_iface().get_extents(client.api.CoordType.WINDOW), 0x110)
    client.edit(field, query)
    keys([0xff0d])
    client.wait('exact match', lambda: hit(57))
    check('trailing space excludes ReadyNow', not hit(7))
    shot('exact')
    switch('other', '')
    client.wait('hidden original', lambda: not visible('Close document'))
    open_file(second, 'Second project notes')
    check('new document has its own closed outline', not entry())
    field = reveal()
    check('new document has no query or hits', not client.contents(field) and not hit(57))
    client.edit(field, 'Second')
    switch('target', 'Check release readiness')
    client.wait('restored query', lambda: entry() and hit(57))
    check('submitted query and result restored exactly', client.contents(entry()) == query and not hit(7))
    shot('resumed')
    switch('other', '')
    client.wait('restored search draft', lambda: entry() and client.contents(entry()) == 'Second'
                and client.contains_text('Second project notes'))
    time.sleep(.5)
    check('draft is not submitted on return', not hit(3) and not hit(57))
    shot('unsubmitted')
    switch('target', 'Check release readiness')
    client.activate(client.wait('restored table result', lambda: hit(57)))
    client.wait('matched page', lambda: visible('Ready for rollout') and client.text('51 of 51 rows'))
    switch('other', '')
    client.wait('other reader', lambda: client.contains_text('Second project notes'))
    switch('target', 'Check release readiness')
    client.wait('matched page restored', lambda: visible('Ready for rollout') and client.text('51 of 51 rows'))
    check('closed outline stays closed on matched page', not entry())
    shot('matched')
    check('hidden query survives', client.contents(reveal()) == query)
    client.wait('hidden search restored', lambda: hit(57))
    switch('other', '')
    first.write_text('# Deployment review\n\nReady after revalidation\n')
    switch('target', 'Check release readiness')
    client.wait('updated match', lambda: entry() and hit(3))
    check('changed file uses current results only', client.contents(entry()) == query and not hit(57)
          and not client.contains_text('Ready for rollout'))
    shot('updated')

    # Scroll both lists independently and compare actual GTK row positions.
    switch('other', '')
    first.write_text('# Deployment review\n\n' + ''.join(
        f'## Phase {i:02}\n\nReady for check {i:02}\n\n' for i in range(1, 81)))
    switch('target', 'Check release readiness')
    client.wait('long results', lambda: entry() and hit(5))
    time.sleep(.6)

    def wheel(item, steps):
        rect = item.get_component_iface().get_extents(client.api.CoordType.WINDOW)
        pointer(client, owned, rect, 0x110, hover_only=True)
        for _ in range(steps):
            owned.call('NotifyPointerAxisDiscrete', owned.GLib.Variant('(ui)', (0, 1)))
            time.sleep(.07)
        time.sleep(.5)

    def marker(contents):
        coords = client.api.CoordType.WINDOW
        heading = match = None
        for item in client.tree():
            name = item.get_name() or ''
            if not client.showing(item):
                continue
            if name.startswith('Phase ') and item.get_role_name() == 'label':
                rect = item.get_component_iface().get_extents(coords)
                if 300 <= rect.y <= 430:
                    heading = name, rect.y
            elif ' · Ready for check ' in name and item.get_role_name() == 'button':
                rect = item.get_component_iface().get_extents(coords)
                if 720 <= rect.y <= 845:
                    match = name.strip(), rect.y
        found = heading if contents else match
        assert found, (heading, match)
        return found

    def contents_entry():
        return client.find(lambda n: client.showing(n) and n.get_name() == 'Filter sections…'
                           and n.get_editable_text_iface())

    wheel(hit(5), 5)
    search_before = marker(False)
    shot('hits-before')
    client.click('Table of contents')
    client.wait('contents replaces search', lambda: contents_entry() and not entry())
    time.sleep(.4)
    wheel(visible('Phase 01', 'label'), 9)
    before = (marker(True), search_before)
    shot('scroll-before')
    switch('other', '')
    client.wait('second document returned', lambda: client.contains_text('Second project notes'))
    switch('target', 'Check release readiness')
    client.wait('long contents returned', lambda: contents_entry() and visible('Table of contents'))
    time.sleep(.8)
    contents_after = marker(True)
    shot('scroll-after')
    reveal()
    client.wait('long results returned', lambda: entry() and client.contents(entry()) == query)
    time.sleep(.5)
    after = (contents_after, marker(False))
    shot('hits-after')
    (root / 'outline-positions.txt').write_text(f'{before}\n{after}\n')
    check('headings and hits retain independent positions',
          all(a == b and abs(y - z) <= 2 for (a, y), (b, z) in zip(before, after)))

    client.click('Close search')
    client.wait('close only search', lambda: not entry() and visible('Close document'))
    client.click('Table of contents')
    field = client.wait('filter sections', contents_entry)
    client.edit(field, 'missing heading')
    client.wait('empty headings', lambda: visible('No matching sections', 'label'))
    client.edit(field, 'phase 73')
    client.wait('filtered headings', lambda: visible('Phase 73', 'label') and not visible('Phase 01', 'label'))
    switch('other', '')
    client.wait('draft remains separate', lambda: entry() and client.contents(entry()) == 'Second')
    switch('target', 'Check release readiness')
    client.wait('filter restored', lambda: contents_entry() and client.contents(contents_entry()) == 'phase 73'
                and visible('Phase 73', 'label') and not visible('Phase 01', 'label'))
    check('filter keeps parent and drops empty state', visible('Deployment review', 'label')
          and not visible('No matching sections', 'label'))
    shot('filtered')
    item = visible('Phase 73', 'label')
    pointer(client, owned, item.get_component_iface().get_extents(client.api.CoordType.WINDOW), 0x110)
    client.wait('filtered heading activation uses original line',
                lambda: client.find(lambda n: client.showing(n) and (n.get_name() or '').endswith('Line 291')))
    keys([0xff1b])
    client.wait('escape closes contents', lambda: not contents_entry() and visible('Close document'))
    keys([0xffe3, ord('f')])
    client.wait('keyboard find', lambda: entry() and client.contents(entry()) == query)
    keys([0xff1b])
    client.wait('escape closes search', lambda: not entry() and visible('Close document'))
    check('filtered heading, keyboard find and escape preserve chat draft',
          client.contents(composer()) == 'Check release readiness')
    shot('jumped')

    def visible_in_preview(needle):
        view = visible('Preview', 'text')
        if not view:
            return False
        offset = (client.contents(view) or '').find(needle)
        if offset < 0:
            return False
        coords = client.api.CoordType.WINDOW
        text = view.get_text_iface()
        viewport = view.get_component_iface().get_extents(coords)
        for index in (offset, offset + len(needle) - 1):
            glyph = client.api.Text.get_character_extents(text, index, coords)
            if not (glyph.height > 0 and viewport.y <= glyph.y
                    and glyph.y + glyph.height <= viewport.y + viewport.height):
                return False
        return True

    def at_line(line):
        return client.find(lambda n: client.showing(n) and (n.get_name() or '').endswith(f'Line {line}'))

    def focused(node):
        if node is None:
            return False
        node.clear_cache()
        return node.get_state_set().contains(client.api.StateType.FOCUSED)

    client.click('Table of contents')
    field = client.wait('return to filter', contents_entry)
    client.wait('section filter focused', lambda: focused(field))
    client.edit(field, 'no such heading')
    client.wait('no target', lambda: visible('No matching sections', 'label'))
    keys([0xff0d])
    check('no match leaves the document and focus alone', focused(field) and at_line(291))
    client.edit(field, ' PHASE 42 ')
    client.wait('matched child and parent', lambda: visible('Phase 42', 'label')
                and visible('Deployment review', 'label'))
    check('filtering alone does not jump', at_line(291))
    keys([0xff0d])
    client.wait('Enter goes to child line 167, not the context parent', lambda: at_line(167), seconds=5)
    check('filter Enter retains filter and draft', focused(field) and client.contents(field) == ' PHASE 42 '
          and client.contents(composer()) == 'Check release readiness')
    shot('filter-enter')
    keys([0xff1b])
    client.wait('return to Contents button', lambda: not contents_entry() and focused(visible('Table of contents', 'button')))
    client.wait('visible chapter and paragraph', lambda: visible_in_preview('Phase 42')
                and visible_in_preview('Ready for check 42'), seconds=5)
    check('heading and body visible after Escape', at_line(167))
    shot('chapter')
    keys([0xffe3, ord('f')])
    field = client.wait('restore exact query', entry)
    client.wait('find selects old query', lambda: focused(field)
                and client.api.Text.get_n_selections(field.get_text_iface()) == 1, seconds=4)
    selection = client.api.Text.get_selection(field.get_text_iface(), 0)
    check('Ctrl+F selects the complete literal query', client.contents(field) == query
          and (selection.start_offset, selection.end_offset) == (0, len(query)))
    client.edit(field, 'no such result')
    keys([0xff0d])
    client.wait('no results', lambda: visible('No matches found', 'label'))
    keys([0xff54])
    check('empty search cannot reopen a stale hit', focused(field) and at_line(167) and not hit(5))
    client.edit(field, 'Ready for check')
    keys([0xff0d])
    client.wait('result rows', lambda: hit(5) and hit(9))
    check('submitting search does not move the document', at_line(167))

    def selected_match(line):
        button = hit(line)
        if not button:
            return False
        parent = button.get_parent()
        parent.clear_cache()
        bounds = button.get_component_iface().get_extents(client.api.CoordType.WINDOW)
        return (parent.get_state_set().contains(client.api.StateType.SELECTED)
                and 100 < bounds.y and bounds.y + bounds.height < 1000)

    # Keep pointer hover distinct from keyboard selection in the captures.
    pointer(client, owned, field.get_component_iface().get_extents(client.api.CoordType.WINDOW),
            0x110, hover_only=True)
    client.wait('first result selected', lambda: selected_match(5))
    keys([0xff52])
    client.wait('Up reveals last result', lambda: selected_match(321), seconds=5)
    check('wrap to last result retains entry focus', focused(field) and at_line(167))
    shot('search-end')
    keys([0xff54])
    client.wait('Down reveals first result', lambda: selected_match(5), seconds=5)
    keys([0xff54])
    client.wait('Down highlights second result', lambda: selected_match(9))
    check('wrap and selection keep document still', focused(field) and at_line(167))
    shot('search-selected')
    switch('other', '')
    switch('target', 'Check release readiness')
    client.wait('restored second result', lambda: entry() and selected_match(9) and at_line(167))
    field = entry()
    pointer(client, owned, field.get_component_iface().get_extents(client.api.CoordType.WINDOW), 0x110)
    client.wait('returned query', lambda: focused(field) and selected_match(9))
    check('session restores the selected result', client.contents(field) == 'Ready for check')
    keys([0xff0d])
    client.wait('Enter opens second result', lambda: not entry() and at_line(9), seconds=5)
    client.wait('visible second result in document', lambda: visible_in_preview('Ready for check 02'), seconds=5)
    check('second result activated and draft intact', client.contents(composer()) == 'Check release readiness')
    shot('search-enter')


def seed_favorites(root, bundle, fixture, titles):
    gateway = fixture.Gateway(bundle / 'codex-thread-studio-gateway', root, 'codex')
    try:
        for i, (backend, thread, title, body) in enumerate([
            ('codex', 'target', '验证计划与覆盖范围', '回归测试包含启动、待机和过流保护。'),
            ('codex', 'target', '故障复位时序', '恢复前先确认状态标志已清除。'),
            ('codex', 'other', '构建依赖清单', '检查版本和部署环境。'),
            ('opencode', 'target', 'OpenCode review', 'Compare the timing diagrams.'),
        ]):
            record = dict(id=f'favorite-{i}', backend=backend, threadId=thread,
                          scope='selection' if i==1 else 'message',
                          threadTitle=titles[thread] if backend=='codex' else 'Native target',
                          projectPath=str(root / ('project' if backend=='codex' else 'project-oc')),
                          turnId=f't{i}', itemId=f't{i}-answer', title=title,
                          question='哪些测试需要重新执行？', content=body, note='', tags=['DCDC', '评审'],
                          createdAt=f'2026-12-1{i}T08:25:00Z')
            status, _ = gateway.api('/studio/favorites', record, method='POST')
            assert status == 201, status
        for path in ['/studio/favorites', '/studio/favorites/count']:
            for partial in ['?backend=codex','?threadId=target','?backend=&threadId=target']:
                assert gateway.api(path+partial)[0]==400, (path,partial)
        scope = '?backend=codex&threadId=target'
        assert gateway.api('/studio/favorites/count'+scope)==(200, {'count':2})
        assert gateway.api('/studio/favorites/count')==(200, {'count':4})
        status, page = gateway.api('/studio/favorites'+scope+'&limit=1')
        assert status==200 and page['total']==page['allTotal']==2 and len(page['items'])==1
        assert page['items'][0]['scope']=='selection'
    finally:
        gateway.close()


def favorites_visit(root, client, titles, visible, select, composer, shot, check, click, wheel):
    draft = 'Review the verification plan'
    client.edit(composer(), draft)
    def row(text):
        return visible(text, 'list item')
    def field():
        return client.find(lambda n: client.showing(n) and n.get_name() == 'Search favorites'
                           and n.get_editable_text_iface())
    def target():
        return row('验证计划与覆盖范围')
    def session():
        client.click('View session favorites')
    def library():
        client.click('Local workspace')
        client.click('Global favorites')
    session()
    client.wait('saved response', target)
    def badge(value):
        star=visible('View session favorites','button')
        if not star:
            return False
        star.clear_cache()
        return star.get_description()==str(value)
    client.wait('session counter',lambda:badge(2))
    check('list opens without a false selection',not row('故障复位时序').get_state_set().contains(client.api.StateType.SELECTED))
    shot('session')
    check('session excludes other backends and threads',
          row('故障复位时序') and not row('构建依赖清单') and not row('OpenCode review'))
    check('session has no global export', not visible('Export all favorites as Markdown'))
    check('session title and count', client.workspace_panel('Session favorites') and client.text('2 of 2 favorites'))
    client.edit(field(), '启动')
    client.wait('match response contents', lambda: target() and not row('故障复位时序') and client.text('1 of 2 favorites'))
    shot('filtered')
    client.edit(field(), 'timing')
    client.wait('another backend cannot match', lambda: client.text('No matching results') and not row('OpenCode review'))
    shot('empty')
    client.edit(field(), '启动')
    client.wait('query restored', target)
    select(titles['other'])
    client.wait('new session starts closed', lambda: not visible('Close favorites'))
    session()
    client.wait('other thread response', lambda: row('构建依赖清单') and client.text('1 of 1 favorites'))
    client.wait('other session counter',lambda:badge(1))
    check('independent query', not client.contents(field()) and not target())
    library()
    client.wait('global library', lambda: client.workspace_panel('Global favorites') and row('OpenCode review')
                and target() and client.text('4 of 4 favorites'))
    check('export only in global header', visible('Export all favorites as Markdown'))
    coordinates = client.api.CoordType.WINDOW
    export = visible('Export all favorites as Markdown','button').get_component_iface().get_extents(coordinates)
    close = visible('Close favorites','button').get_component_iface().get_extents(coordinates)
    check('export left of close and same height',export.x+export.width <= close.x
          and export.y==close.y and export.height==close.height)
    shot('global')
    select(titles['target'])
    client.wait('restore session scope', lambda: field() and client.contents(field())=='启动'
                and target() and client.text('1 of 2 favorites'))
    check('original scope and draft restored', client.contents(composer())==draft and not row('OpenCode review'))
    shot('restored')
    select(titles['other'])
    client.wait('restore global scope', lambda: row('OpenCode review') and client.workspace_panel('Global favorites'))
    session()
    client.wait('switch to current session', lambda: row('构建依赖清单') and not row('OpenCode review') and not target())
    client.click('Close favorites')
    client.wait('second thread favorites dismissed', lambda: not visible('Close favorites'))
    search = visible('Search sessions or paths', 'entry')
    client.edit(search, 'project-oc')
    select('Native target')
    client.edit(search, '')
    client.wait('OpenCode idle', lambda: visible('OpenCode private answer') and visible('Connected','label'))
    session()
    client.wait('same thread id in OpenCode', lambda: row('OpenCode review') and client.text('1 of 1 favorites'))
    check('same thread ID isolated on return', not target() and not row('故障复位时序'))
    shot('opencode')
    time.sleep(.4)
    click(row('OpenCode review').get_component_iface().get_extents(coordinates))
    title=client.wait('metadata editor', lambda:client.find(lambda n:client.showing(n)
        and n.get_name()=='Favorite title' and n.get_editable_text_iface()))
    client.click('Source')
    client.wait('OpenCode source text',lambda: client.contains_text('Compare the timing diagrams.'))
    shot('detail')
    select(titles['target'])
    client.wait('filtered after detail',lambda:target() and client.contents(composer())==draft)
    select('Native target')
    def restored_editor():
        return client.find(lambda n:client.showing(n) and n.get_name()=='Favorite title'
                           and n.get_editable_text_iface() and client.contents(n)=='OpenCode review')
    title = client.wait('restored detail', restored_editor)
    check('source view restored',client.contains_text('Compare the timing diagrams.')
          and any(visible('Source').get_state_set().contains(state)
                  for state in (client.api.StateType.SELECTED,client.api.StateType.CHECKED,client.api.StateType.PRESSED)))
    shot('restored-detail')
    client.edit(title,'Release notes')
    select(titles['target'])
    client.wait('unsaved notice', lambda: client.text('Save or discard changes before switching sessions'))
    library()
    check('dirty editor survives both scope and session changes',
          client.contents(title)=='Release notes' and client.workspace_panel('Session favorites')
          and not visible('Export all favorites as Markdown'))
    client.click('Close favorites')
    client.click('Discard')
    client.wait('discard editor', lambda: not visible('Close favorites'))
    select(titles['target'])
    client.wait('return after discard', lambda: badge(2) and target() and client.contents(composer())==draft)
    check('return after discard keeps original filter',client.contents(field())=='启动')

    # A second client adds entries to the private library, without changing
    # the two original session favorites. Measure a real GTK row after return.
    import sqlite3
    with sqlite3.connect(root/'config/codex-thread-studio/studio.sqlite3') as db:
        db.executemany("""INSERT INTO favorites
            SELECT ?,scope,backend,thread_id,thread_title,project_path,turn_id,?,
                   ?,question,content,note,tags_json,created_at
            FROM favorites WHERE id='favorite-2' """,
            [(f'extra-{n:02}',f'answer-{n:02}',f'Build verification {n:02}') for n in range(24)])
    library()
    client.wait('external library totals',lambda:client.text('28 of 28 favorites'))
    time.sleep(.5)
    wheel(row('OpenCode review').get_component_iface().get_extents(coordinates))
    def marker():
        rows = []
        for item in client.tree():
            if item.get_role_name() != 'list item' or not client.showing(item):
                continue
            name = item.get_name()
            if name.startswith('Build verification '):
                rect = item.get_component_iface().get_extents(coordinates)
                if 240 < rect.y < 740:
                    rows.append((name, rect.y))
        return min(rows, default=None)
    before=client.wait('scrolled row',marker)
    shot('scroll')
    select(titles['other'])
    client.wait('closed favorites on second thread',lambda:not visible('Close favorites'))
    select(titles['target'])
    client.wait('restored library',lambda:client.text('28 of 28 favorites'))
    time.sleep(.7)
    after=client.wait('restored row',marker)
    (root/'positions.txt').write_text(f'{before}\n{after}\n')
    check('library scroll restored',before[0]==after[0] and abs(before[1]-after[1])<=2)
    shot('scroll-return')


def tabular_visit(root, bundle, client, titles, visible, select, composer, shot, check, keys, owned, point):
    first = root / 'project' / 'verification.csv'
    second = root / 'protocol' / 'delivery.tsv'
    first.write_text('case_id;stage;outcome\n' + ''.join(
        f'Check-{i:03};集成测试;Passed\n' for i in range(1, 55)))
    second.write_text('step\towner\n' + ''.join(f'Task-{i:03}\tRelease\n' for i in range(1, 56)))
    answer = 'SELECT case_id, stage FROM data ORDER BY case_id DESC'
    unsent = "SELECT 'Unsent draft' AS status FROM data LIMIT 1  "
    message = '保留当前会话的草稿'

    def open_file(path, cell):
        subprocess.run([str(bundle / 'codex-thread-studio-gnome'), str(path)],
                       check=True, timeout=12, capture_output=True)
        client.wait('loaded ' + path.name, lambda: visible('Close table') and visible(cell))

    def checked(name):
        node = visible(name, 'toggle button')
        return node and any(node.get_state_set().contains(state) for state in
                            (client.api.StateType.CHECKED, client.api.StateType.PRESSED))

    def editor():
        return client.find(lambda n: client.showing(n) and n.get_name() == 'SQL query'
                           and n.get_editable_text_iface())

    def switch(key, draft):
        select(titles[key])
        client.wait('switched to ' + key, lambda: visible('Connected', 'label')
                    and client.contents(composer()) == draft)

    client.edit(composer(), message)
    open_file(first, 'Check-001')
    client.reading_mode('SQL')
    sql = client.wait('SQL editor', editor)
    client.edit(sql, answer)
    client.click('Query')
    client.wait('descending query', lambda: client.text('1–50 of 54 rows') and visible('Check-054'))
    client.click('Next table page')
    client.wait('last query page', lambda: client.text('51–54 of 54 rows') and visible('Check-004'))
    client.edit(sql, unsent)
    shot('query')
    switch('other', '')
    check('first table hidden', not visible('Close table') and not editor())
    open_file(second, 'Task-001')
    client.click('Next table page')
    client.wait('second data page', lambda: visible('Task-055') and client.text('51–56 of 56 rows'))
    shot('data')
    switch('target', message)
    client.wait('original reopened', lambda: visible('Check-001') or editor())
    time.sleep(.4)
    shot('returned')
    check('SQL mode and exact unsent draft restored', editor() and client.contents(editor()) == unsent)
    check('last submitted query page restored without executing the draft',
          visible('Check-004') and client.text('51–54 of 54 rows') and not visible('Unsent draft'))
    switch('other', '')
    client.wait('TSV restored', lambda: visible('Task-055') and client.text('51–56 of 56 rows'))
    check('separate data page', not editor() and not visible('Check-004'))
    shot('data-return')
    client.reading_mode('SQL')
    draft = "SELECT 'Not submitted' FROM data"
    client.edit(client.wait('second SQL editor', editor), draft)
    first.write_text('new_column;updated\nFresh content;Ready\n')
    switch('target', message)
    client.wait('updated file', lambda: visible('Fresh content') and visible('Ready'))
    check('replacement opens the new raw data', not editor() and not visible('Check-001'))
    shot('changed')
    client.reading_mode('SQL')
    sql = client.wait('updated editor', editor)
    check('replacement does not inherit earlier SQL', 'new_column' in client.contents(sql)
          and 'Unsent draft' not in client.contents(sql))
    switch('other', '')
    client.wait('unsubmitted query restored', lambda: editor() and client.contents(editor()) == draft)
    check('unsubmitted draft stays idle', client.text('Run a read-only SELECT or WITH query')
          and not visible('Not submitted') and not visible('Task-055'))
    shot('draft')

    # Select an actual second worksheet through the native settings menu.
    from recovery_workbook import workbook
    book = root / 'protocol' / 'measurements.xlsx'
    workbook(book)
    open_file(book, 'Sheet 1 row 0 中文😀')
    client.reading_mode('SQL')
    first_draft = 'SELECT label FROM data -- 第一张表'
    client.edit(client.wait('worksheet SQL', editor), first_draft)

    def worksheet(key, name):
        client.click('Table settings')
        client.wait('worksheet selector', lambda: visible(name))
        time.sleep(.3)
        for symbol in (0x20, key, 0xff0d, 0xff1b):
            keys([symbol])
            time.sleep(.26)

    worksheet(0xff54, 'First 中文')
    client.wait('second worksheet editor', lambda: editor() and client.contents(editor()) != first_draft)
    client.edit(editor(), 'SELECT n, label FROM data ORDER BY CAST(n AS INT) DESC')
    client.click('Query')
    client.wait('second worksheet rows', lambda: visible('1149') and client.text('1–50 of 150 rows'))
    client.click('Next table page')
    client.wait('second worksheet page', lambda: visible('1099') and client.text('51–100 of 150 rows'))
    client.click('Compact')
    client.wait('compact enabled', lambda: checked('Compact'))
    time.sleep(.35)
    second_draft = 'SELECT label FROM data -- 第二张表'
    client.edit(editor(), second_draft)
    shot('sheet')
    client.workspace_action('Chart', 'Close table')
    client.wait('second worksheet chart', lambda: visible('Chart settings'))
    shot('chart')
    switch('target', message)
    client.wait('other file restored', lambda: editor() and 'new_column' in client.contents(editor()))
    switch('other', '')
    client.wait('chart restored', lambda: visible('Chart settings') and editor())
    check('worksheet and compact draft restored underneath chart',
          checked('Compact') and client.contents(editor()) == second_draft)
    shot('chart-return')
    client.workspace_action('Grid', 'Close table')
    client.wait('underlying query page', lambda: visible('1099') and client.text('51–100 of 150 rows'))
    check('second sheet retains the SQL result', visible('Sheet 2 row 99 中文😀'))
    shot('sheet-return')

    # Drag a real GTK column boundary, then scroll on both axes. Compare
    # viewport geometry after a fresh lease, independent of row heights.
    def bounds(node):
        return node.get_component_iface().get_extents(client.api.CoordType.WINDOW)

    def header():
        return bounds(visible('n', 'filler'))

    def position():
        cells = []
        for node in client.tree():
            if node.get_role_name() != 'table cell' or not client.showing(node):
                continue
            name = node.get_name()
            if name and name.isdigit():
                box = bounds(node)
                if 500 <= box.y <= 800:
                    cells.append((name, box.y))
        h = header()
        return h.width, h.x, sorted(cells)

    h = header()
    edge = bounds(visible('n', 'filler'))
    edge.x += h.width - 2
    edge.width = 2
    point(client, owned, edge, 0x110, hover_only=True)
    owned.call('NotifyPointerButton', owned.GLib.Variant('(ib)', (0x110, True)))
    try:
        for _ in range(12):
            owned.call('NotifyPointerMotionRelative', owned.GLib.Variant('(dd)', (20., 0.)))
            time.sleep(.04)
    finally:
        owned.call('NotifyPointerButton', owned.GLib.Variant('(ib)', (0x110, False)))
    time.sleep(.4)
    wide = header()
    assert wide.width > h.width + 180, (h.width, wide.width)
    point(client, owned, bounds(visible('1099', 'table cell')), 0x110, hover_only=True)
    for axis in [0, 0, 0, 1, 1, 1]:
        owned.call('NotifyPointerAxisDiscrete', owned.GLib.Variant('(ui)', (axis, 1)))
        time.sleep(.1)
    time.sleep(.7)
    before = position()
    assert before[1] < h.x and before[2], (h.x, before)
    shot('scrolled')
    switch('target', message)
    client.wait('CSV visible', lambda: editor() and 'new_column' in client.contents(editor()))
    switch('other', '')
    client.wait('workbook visible', lambda: visible('n', 'filler') and client.text('51–100 of 150 rows'))
    time.sleep(.9)
    after = position()
    shot('scrolled-return')
    (root / 'grid-positions.txt').write_text(f'{before!r}\n{after!r}\n')
    check('resized column and horizontal scroll restored',
          before[0] == after[0] and abs(before[1] - after[1]) <= 2)
    row, y = before[2][len(before[2]) // 2]
    check('vertical table scroll restored', abs(dict(after[2]).get(row, -1) - y) <= 2)
    worksheet(0xff50, 'Second')
    client.wait('first sheet draft restored', lambda: editor() and client.contents(editor()) == first_draft)
    check('independent worksheet drafts', not checked('Compact') and not visible('1099'))
    shot('first-sheet')
    client.click('Close table')
    switch('target', message)
    client.wait('other grid not dismissed by a delayed close', lambda: editor() and 'new_column' in client.contents(editor()))
    switch('other', '')
    check('explicitly closed table stays closed', not visible('Close table'))


def git_visit(root, client, titles, visible, select, composer, shot, check, keys, click):
    project = root / 'project'
    message = '核对本次变更，保留草稿'

    def index():
        return subprocess.check_output(['git', '-C', str(project), 'diff', '--cached', '--binary'])

    def switch(key, text):
        select(titles[key])
        client.wait('switched to ' + key, lambda: visible('Connected', 'label')
                    and client.contents(composer()) == text)

    def pick(name):
        row = client.wait(name, lambda: client.find(lambda n: client.showing(n)
            and n.get_role_name() == 'list item' and name in n.get_name()))
        client.select_list_row(row)

    def field(name):
        return client.find(lambda n: client.showing(n) and n.get_role_name() in ('entry','text')
                           and n.get_name() == name)

    def filtered(name, text):
        node = field(name)
        return node and client.contents(node) == text

    before = index()
    client.edit(composer(), message)
    client.click('Git Review')
    client.wait('repository', lambda: client.text('feature/markdown-review'))
    client.click('History')
    client.click('Load more commits')
    client.wait('two pages', lambda: client.text('103 of 103 loaded commits'))
    query = 'Preserve the source'
    client.edit(client.wait('search commits', lambda: field('Filter loaded commits')), query)
    client.wait('one matching commit', lambda: client.text('1 of 103 loaded commits'))
    pick(query)
    client.wait('commit files', lambda: client.text('1 commit file'))
    pick('README.md')
    client.wait('historical diff', lambda: client.contains_text('+Preview and source view'))
    shot('history')
    # Both sessions use the same Git worktree.
    switch('cold', '')
    check('Git closed on first visit', not visible('Close Git Review'))
    client.click('Git Review')
    client.wait('same repository', lambda: client.text('feature/markdown-review'))
    client.click('Staged')
    client.wait('staged scope', lambda: client.text('2 of 2 changed files'))
    client.edit(client.wait('filter files', lambda: field('Filter files')), 'README')
    client.wait('filtered status', lambda: client.text('1 of 2 changed files'))
    pick('README.md')
    client.wait('index', lambda: client.contains_text('+Index snapshot'))
    shot('index')
    switch('target', message)
    client.wait('Git restored', lambda: visible('Close Git Review'))
    client.wait('restored historical diff',lambda:client.contains_text('+Preview and source view')
                and client.text('feature/markdown-review'))
    shot('history-return')
    check('history pages and exact query belong to this session',
          filtered('Filter loaded commits', query) and client.text('1 of 103 loaded commits'))
    check('commit and historical diff restored without stage actions',
          client.contains_text('+Preview and source view') and not client.contains_text('+Index snapshot')
          and not visible('Stage file') and not visible('Unstage file'))
    switch('cold', '')
    client.wait('index restored', lambda: client.contains_text('+Index snapshot'))
    check('staged filter and file restored', filtered('Filter files', 'README')
          and client.text('1 of 2 changed files') and not client.contains_text('+Working copy'))
    shot('index-return')
    client.click('Unstaged')
    client.wait('unstaged list ready',lambda: client.text('1 of 1 changed files')
                and not client.contains_text('+Index snapshot'))
    pick('README.md')
    client.wait('working tree', lambda: client.contains_text('+Working copy'))
    switch('target', message)
    client.wait('history again', lambda: client.contains_text('+Preview and source view'))
    path = project / 'README.md'
    path.write_text(path.read_text().replace('Working copy','Externally revised'))
    switch('cold', '')
    client.wait('fresh diff', lambda: client.contains_text('+Externally revised'))
    check('working diff is fresh', not client.contains_text('+Working copy') and visible('Stage file'))
    shot('updated')
    button = client.wait('open changed file', lambda: visible('Open file', 'button'))
    click(button.get_component_iface().get_extents(client.api.CoordType.WINDOW))
    preview = client.wait('current file in Preview', lambda: client.find(lambda n:
        client.showing(n) and n.get_role_name() == 'text' and n.get_name() == 'Preview'
        and 'Externally revised' in (client.contents(n) or '')))
    tab_to_preview(client, preview, keys, check, 'Git Review')
    shot('working-preview')
    client.click('Close document')
    client.wait('back to working diff', lambda: visible('Close Git Review')
                and client.contains_text('+Externally revised'))
    check('reader returns to working changes', filtered('Filter files', 'README')
          and visible('Stage file') and before == index())
    switch('target', message)
    client.wait('history again', lambda: client.contains_text('+Preview and source view'))
    path.write_bytes(subprocess.check_output(['git', '-C', str(project), 'show', ':README.md']))
    switch('cold', '')
    client.wait('file gone', lambda: client.text('No changes match this filter'))
    check('missing path clears diff', not client.contains_text('+Externally revised'))
    shot('gone')
    client.click('Close Git Review')
    switch('target', message)
    client.wait('first history again', lambda: client.contains_text('+Preview and source view'))
    switch('cold', '')
    check('closed review stays closed', not visible('Close Git Review'))
    check('index never mutated', before == index())


def pdf_visit(root, bundle, client, titles, visible, select, composer, shot, check, keys, owned, point):
    first = root / 'project' / 'verification.pdf'
    second = root / 'protocol' / 'delivery.pdf'
    message = '请核对验收报告中的搜索结果'

    def page(number):
        node = visible('PDF page number')
        return node and client.contents(node) == str(number)

    def preview():
        return not visible('PDF text') and (checked('Preview') or visible('Reading mode'))

    def entry():
        return client.find(lambda n: client.showing(n) and n.get_name() == 'Search PDF'
                           and n.get_editable_text_iface())

    def checked(name):
        node = visible(name, 'toggle button')
        return node and any(node.get_state_set().contains(state) for state in
                            (client.api.StateType.CHECKED, client.api.StateType.PRESSED))

    def switch(key, draft):
        select(titles[key])
        client.wait('switched to ' + key, lambda: visible('Connected', 'label')
                    and client.contents(composer()) == draft)

    def loaded(count):
        client.wait('PDF page count', lambda: visible('Close PDF') and visible('/ ' + str(count)))
        time.sleep(.5)

    def open_file(path, count):
        subprocess.run([str(bundle / 'codex-thread-studio-gnome'), str(path)],
                       check=True, timeout=12, capture_output=True)
        loaded(count)

    client.edit(composer(), message)
    open_file(first, 3)
    ctrl, esc, enter = 0xffe3, 0xff1b, 0xff0d

    def click(node):
        point(client, owned, node.get_component_iface().get_extents(client.api.CoordType.WINDOW), 0x110)

    def focused(node):
        if node is None:
            return False
        node.clear_cache()
        return node.get_state_set().contains(client.api.StateType.FOCUSED)

    def find():
        keys([ctrl, ord('f')])
        client.wait('focused PDF search', lambda: focused(entry()), seconds=5)
        return entry()

    def hits():
        client.wait('PDF matches', lambda: visible('Search complete') and visible('Page 3'), seconds=6)

    def dismissed():
        client.wait('dismiss search', lambda: not entry() and not checked('Search PDF')
                    and not visible('Page 3'), seconds=4)

    number = visible('PDF page number')
    click(number)
    query = find()
    check('Ctrl+F in Preview stays in PDF', not visible('Find in conversation', 'entry') and preview())
    client.edit(query, 'Needle')
    hits()
    click(number)
    keys([ctrl, ord('a')])
    keys([ord('3')])
    client.wait('unsubmitted page number', lambda: page(3))
    # Change search through AT-SPI with the real caret still in the page
    # entry. This exercises a background search reply arriving during typing.
    client.edit(query, 'no such content')
    client.wait('empty search finished', lambda: visible('No matching results'), seconds=6)
    check('no results releases the list and keeps page edit', not visible('Page 3')
          and page(3) and focused(number))
    shot('no-results')
    keys([ctrl, ord('a')])
    iface = number.get_text_iface()
    client.wait('pending page selected', lambda: client.api.Text.get_n_selections(iface) == 1)
    client.edit(query, 'Searchable')
    hits()
    check('results preserve selection and focus', focused(number) and page(3)
          and client.api.Text.get_n_selections(iface) == 1)
    keys([ord('9')])
    keys([enter])
    client.wait('invalid page restored', lambda: page(1))
    check('invalid page returns to the actual page', focused(number))
    keys([esc])
    dismissed()
    query = find()
    check('Ctrl+F after Escape restores the PDF query', client.contents(query) == 'Searchable')
    hits()
    keys([esc])
    dismissed()
    check('search exit leaves the chat draft untouched', client.contents(composer()) == message)
    client.click('Next page')
    client.wait('page two', lambda: page(2))
    client.reading_mode('Text')
    text = client.wait('PDF text visible', lambda: visible('PDF text'), seconds=5)
    click(text)
    query = find()
    check('Ctrl+F in Text selects previous query', client.contents(query) == 'Searchable'
          and client.api.Text.get_n_selections(query.get_text_iface()) == 1)
    client.edit(query, 'Needle')
    hits()
    keys([esc])
    dismissed()
    check('Escape returns focus to the PDF text', focused(text))
    client.click('Search PDF')
    hits()
    client.click('Aa')
    client.wait('case-sensitive matches', lambda: checked('Aa') and visible('Search complete') and visible('Page 3'))
    shot('matches')
    switch('other', '')
    check('PDF hidden in other conversation', not visible('Close PDF'))
    open_file(second, 4)
    shot('fresh')
    check('new PDF opens in preview with no inherited search', preview() and not entry()
          and not checked('Search PDF') and not visible('Page 3'))
    client.click('Contents')
    client.click('Final page')
    client.wait('last page', lambda: page(4))
    shot('outline')
    switch('target', message)
    loaded(3)
    client.wait('search restored', lambda: visible('Search complete') and visible('Page 3'))
    shot('returned')
    check('exact search and case setting restored', entry() and client.contents(entry()) == 'Needle'
          and checked('Aa') and checked('Search PDF'))
    check('text mode and page restored', page(2) and visible('PDF text') and not checked('Contents'))
    client.edit(entry(), '')
    client.wait('cleared matches', lambda: not visible('Page 3'))
    client.click('Contents')
    client.wait('one click opens contents', lambda: visible('Introduction') and checked('Contents'))
    client.edit(entry(), 'Searchable')
    client.wait('new search replaces outline', lambda: visible('Page 3') and not checked('Contents'))
    client.activate(visible('Search PDF', 'toggle button'))
    client.wait('dismiss results with search', lambda: not visible('Page 3') and not entry())
    shot('dismissed')
    switch('other', '')
    loaded(4)
    check('independent outline and last page', page(4) and visible('Introduction') and checked('Contents')
          and preview() and not entry())
    shot('other')
    (first.parent / 'replacement.pdf').replace(first)
    switch('target', message)
    loaded(2)
    check('replacement starts fresh', page(1) and not entry() and preview()
          and not visible('Search complete') and not checked('Contents'))
    shot('replaced')
    # Switch immediately. A delayed accessibility click used to close
    # the other session's freshly reopened PDF instead.
    client.click('Close PDF')
    switch('other', '')
    loaded(4)
    check('close cannot dismiss the other session', page(4) and checked('Contents'))
    switch('target', message)
    check('closed PDF stays dismissed', not visible('Close PDF'))


def epub_visit(root, bundle, client, titles, visible, select, composer, shot, check, keys, owned, point):
    import json
    from contextlib import closing

    path = root / 'project' / 'handbook.epub'
    draft = '保留这份阅读笔记，稍后核对章节。'
    toggle = 'Search this section (Ctrl+F)'

    def entry():
        return client.find(lambda n: client.showing(n) and n.get_name() == 'Search this section'
                           and n.get_editable_text_iface())

    def checked(name):
        node = visible(name, 'toggle button')
        return node and any(node.get_state_set().contains(s) for s in
                            (client.api.StateType.CHECKED, client.api.StateType.PRESSED))

    def switch(key, expected):
        select(titles[key])
        client.wait('connected ' + key, lambda: visible('Connected', 'label')
                    and client.contents(composer()) == expected)

    def number():
        return visible('Reading section number')

    def ready(section=None):
        def loaded():
            forward = visible('Next page or chapter')
            return (visible('Close EPUB') and visible('/ 3') and forward and client.sensitive(forward)
                    and (section is None or (number() and client.contents(number()) == str(section))))
        client.wait('book ready ' + str(section), loaded)
        time.sleep(.45)

    def open_file():
        subprocess.run([str(bundle / 'codex-thread-studio-gnome'), str(path)],
                       check=True, timeout=12, capture_output=True)
        ready()

    def bookmark():
        import sqlite3
        # Read only the private fixture database. Wait for the debounced
        # bookmark rather than guessing how far the WebKit surface moved.
        database = root / 'config/codex-thread-studio/epub-reading.sqlite3'
        with closing(sqlite3.connect(database.as_uri() + '?mode=ro', uri=True)) as connection:
            row = connection.execute(
                'SELECT cfi, progress FROM epub_reading_state WHERE canonical_path = ?',
                (str(path),)).fetchone()
        return row

    def goto(section):
        field = client.wait('section number', number)
        point(client, owned, field.get_component_iface().get_extents(client.api.CoordType.WINDOW), 0x110)
        client.edit(field, str(section))
        keys([0xff0d])
        ready(section)

    def search(query):
        if not entry():
            client.click(toggle)
        client.edit(client.wait('section search', entry), query)
        time.sleep(.45)

    client.edit(composer(), draft)
    open_file()
    goto(2)
    client.click('Contents')
    client.wait('contents open', lambda: checked('Contents'))
    search('Needle')
    client.click('Aa')
    client.wait('case active', lambda: checked('Aa'))
    shot('first')
    # Each move schedules a debounced save. A fixed sleep could compare
    # the third bookmark against the fourth even when both views agree.
    def saved_past(progress):
        row = bookmark()
        return row if row and progress < row[1] < .66 and '[p' in row[0] else None

    progress = .34
    for step in range(4):
        client.click('Next page or chapter')
        before = client.wait(f'bookmark after move {step + 1}', lambda: saved_past(progress))
        progress = before[1]
    shot('scrolled')
    check('scrolled into chapter two', .35 < before[1] < .66 and '[p' in before[0])
    switch('cold', '')
    check('fresh session has no open book', not visible('Close EPUB'))
    open_file()
    shot('new')
    check('new session reads the saved chapter', client.contents(number()) == '2')
    check('section search stays private', not entry() and not checked(toggle))
    if checked('Contents'):
        client.click('Contents')
        client.wait('closed outline', lambda: not checked('Contents'))
    goto(3)
    search('Unicode')
    check('case defaults off', not checked('Aa'))
    shot('second')
    switch('target', draft)
    ready()
    shot('returned')
    check('first section and outline retained', client.contents(number()) == '2' and checked('Contents'))
    check('first query restored', entry() and client.contents(entry()) == 'Needle' and checked('Aa'))
    after = client.wait('restored chapter saved', lambda: saved_past(.34))
    (root / 'paragraphs.json').write_text(json.dumps({'before':before,'after':after}))
    check('same passage with search open', before[0] == after[0] and abs(before[1] - after[1]) < .005)
    client.click('Next match')
    client.wait('explicit search moves to first hit', lambda: (b := bookmark()) and b[1] < .34)
    shot('found')
    client.activate(visible(toggle, 'toggle button'))
    client.wait('hide search', lambda: not entry())
    switch('cold', '')
    ready()
    shot('independent')
    check('second section with independent outline', client.contents(number()) == '3' and not checked('Contents'))
    check('second query restored', entry() and client.contents(entry()) == 'Unicode' and not checked('Aa'))
    switch('target', draft)
    ready(2)
    check('dismissed section search stays hidden', not entry() and not checked(toggle))
    client.click(toggle)
    client.wait('reveal own search', lambda: entry() and client.contents(entry()) == 'Needle')
    switch('cold', '')
    ready(3)
    path.with_name('revised.epub').replace(path)
    switch('target', draft)
    ready()
    shot('replaced')
    check('new edition has no stale chapter or query', client.contents(number()) == '1'
          and not entry() and not checked('Contents'))
    client.click('Close EPUB')
    switch('cold', '')
    ready(1)
    check('second session drops stale search too', not entry() and not checked(toggle))
    switch('target', draft)
    check('explicit close stays closed', not visible('Close EPUB'))


def large_source(root):
    path = root/'project/search.rs'
    lines = [f'// repeat line {n}: context\r\n' for n in range(1, 1201)]
    lines[204] = 'let first = "needle 中文😀  ";\r\n'
    lines[800] = 'let second = "needle 中文😀  ";\r\n'
    lines[600] = '// Été été ÉTÉ\r\n'
    path.write_bytes((''.join(lines)+'x'*(4*1024*1024)+'needle 中文😀  \r\n').encode())
    return path


def source_timing(root, bundle, client, visible, check):
    """Do not charge the accessibility tree walk to GTK text insertion."""
    path = large_source(root)
    original = path.read_bytes()
    marker = 'repeat line 1: context'
    events = []
    samples = []
    app = client.application()
    context = client.glib.MainContext.default()

    def inserted(event, *_):
        if marker in str(event.any_data):
            events.append(time.monotonic())

    kind = 'object:text-changed:insert'
    listener = client.api.EventListener.new(inserted, None)
    if not listener.register_with_app(kind, [], app):
        raise RuntimeError('Could not observe private application text insertions')
    try:
        for index in range(4):
            events.clear()
            started = time.monotonic()
            with subprocess.Popen([str(bundle/'codex-thread-studio-gnome'), str(path)],
                                  stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL) as child:
                # GTK may expose the first buffer before the newly mapped
                # text view publishes accessibility events. Record missing
                # samples explicitly and verify visible content independently.
                while not events and time.monotonic()-started < 1.5:
                    # A burst of accessibility events precedes the insert.
                    # Avoid adding a sleep for every unrelated event.
                    if not context.iteration(False):
                        time.sleep(.002)
                try:
                    assert child.wait(timeout=10) == 0
                except subprocess.TimeoutExpired:
                    child.kill()
                    raise
            elapsed = round((events[0]-started)*1000) if events else None
            query = time.monotonic()
            client.wait('visible source', lambda: client.contains_text(marker))
            samples.append(dict(attempt=index+1, launchToInsertMs=elapsed,
                                treeQueryMs=round((time.monotonic()-query)*1000)))
            client.click('Close source')
            client.wait('source closed', lambda: not visible('Close source'))
    finally:
        listener.deregister(kind)
    check('observed insert on repeated open', any(s['launchToInsertMs'] is not None for s in samples[1:]))
    check('source unchanged', path.read_bytes() == original)
    return samples


def image_visit(root, bundle, client, titles, visible, select, composer, shot, check, owned, click):
    from PIL import Image

    path = root / 'project' / 'layout.svg'
    draft = '请核对右下角的测试点。'

    def write(revision):
        colors = ['#dbeaf4', '#fae9d8', '#ebe3f5', '#c3e9dd' if revision == 1 else '#eeced4']
        cells = []
        for i in range(4):
            for j in range(4):
                color = colors[(i // 2) * 2 + j // 2]
                cells.append(f'<g transform="translate({450*j} {350*i})">'
                             f'<rect width="450" height="350" fill="{color}" stroke="#fff" stroke-width="6"/>'
                             f'<text x="48" y="92" font-size="36" fill="#254052">TP {i+1}.{j+1}</text>'
                             f'<path d="M48 210h80v-54h80v54h80v-54h80" fill="none" stroke="#37617a" stroke-width="6"/>'
                             f'<text x="48" y="296" font-size="24" fill="#254052">Timing · Rev {revision}</text></g>')
        path.write_text('<svg xmlns="http://www.w3.org/2000/svg" width="1800" height="1400">' +
                        ''.join(cells) + '</svg>')

    def switch(key, expected):
        select(titles[key])
        client.wait('connected ' + key, lambda: visible('Connected', 'label') and client.contents(composer()) == expected)

    def ready():
        return visible('Close image') and client.find(lambda n: client.showing(n) and n.get_role_name() == 'label'
                                                     and n.get_name().startswith('1800 × 1400 pixels'))

    def open_file():
        subprocess.run([str(bundle/'codex-thread-studio-gnome'), str(path)], check=True, timeout=12, capture_output=True)
        client.wait('loaded SVG', ready)

    def capture(name):
        shot(name)
        with Image.open(root / (name + '.png')) as image:
            counts = image.convert('RGB').getcolors(image.width * image.height)
            return {rgb: count for count, rgb in counts if count > 12000}

    write(1)
    client.edit(composer(), draft)
    open_file()
    client.workspace_action('Zoom in', 'Close image')
    time.sleep(.4)
    rect = ready().get_component_iface().get_extents(client.api.CoordType.WINDOW)
    rect.y -= 200
    click(client, owned, rect, 0x110, hover_only=True)
    for axis in (0, 1):
        for _ in range(28):
            owned.call('NotifyPointerAxisDiscrete', owned.GLib.Variant('(ui)', (axis, 1)))
            time.sleep(.025)
    time.sleep(.4)
    green = (195, 233, 221)
    blue = (219, 234, 244)
    first = capture('detail')
    check('zoomed into lower right', first.get(green, 0) > 150000 and blue not in first)
    switch('cold', '')
    check('no inherited image', not visible('Close image'))
    open_file()
    fresh = capture('fresh')
    check('second chat starts fitted', green in fresh and blue in fresh)
    switch('target', draft)
    client.wait('resumed image', ready)
    again = capture('returned')
    check('restored zoom and pan', abs(first[green] - again.get(green, 0)) < 4000 and blue not in again)
    client.click('Reload image')
    client.wait('same revision', ready)
    reloaded = capture('reloaded')
    check('reload retains detail', abs(first[green] - reloaded.get(green, 0)) < 4000 and blue not in reloaded)
    write(2)
    client.click('Reload image')
    client.wait('new revision', ready)
    updated = capture('updated')
    check('replacement resets zoom and pan', (238, 206, 212) in updated and blue in updated and green not in updated)
    client.click('Close image')
    switch('cold', '')
    client.wait('updated second chat', ready)
    switch('target', draft)
    check('closed image stays closed', not visible('Close image'))


def html_visit(root, bundle, client, titles, visible, select, composer, shot, check, keys):
    path = root / 'project' / 'validation.html'
    rows = ''.join(f'<p>测试记录 {i} · 设备启动与恢复</p>' for i in range(72))
    path.write_text('<h1>Validation · 测试总览</h1><p>Signal 1</p><p>signal 2</p>' + rows +
                    '<h2>第二章 · 时序验证</h2><p>Signal 3</p><p>RESET</p>' +
                    '<table><tr><th>检查项</th><th>结果</th></tr><tr><td>调度周期</td><td>通过</td></tr></table>' + rows)
    draft = '保留第二章的阅读位置。'
    toggle = 'Find in preview'

    def switch(key, expected):
        select(titles[key])
        client.wait('connected ' + key, lambda: visible('Connected', 'label') and client.contents(composer()) == expected)

    def entry():
        return client.find(lambda n: client.showing(n) and n.get_name() == toggle and n.get_editable_text_iface())

    def loaded():
        return visible('Close source') and visible('HTML · Preview', 'label')

    def open_file():
        subprocess.run([str(bundle/'codex-thread-studio-gnome'), str(path)], check=True, timeout=12, capture_output=True)
        client.wait('loaded HTML', loaded)

    def start(text):
        client.workspace_action(toggle, 'Close source')
        client.edit(client.wait('preview search', entry), text)

    def count(n):
        client.wait('HTML result count', lambda: visible('1 match' if n == 1 else f'{n} matches', 'label'))

    def checked():
        case = visible('Aa', 'toggle button')
        return case and any(case.get_state_set().contains(s) for s in
                            (client.api.StateType.CHECKED, client.api.StateType.PRESSED))

    client.edit(composer(), draft)
    open_file()
    start('Signal')
    count(3)
    client.click('Aa')
    count(2)
    client.click('Table of contents')
    def chapter():
        return client.find(lambda n: client.showing(n) and n.get_role_name() == 'label'
                           and n.get_name().strip() == '第二章 · 时序验证' and n.get_parent().get_role_name() == 'list item')
    client.wait('second outline row', chapter)
    keys([0xff57])
    keys([0xff0d])
    client.wait('outline closed', lambda: not chapter())
    shot('second')
    switch('cold', '')
    check('no inherited HTML view', not visible('Close source'))
    open_file()
    check('no inherited search', not entry())
    start('reset')
    count(1)
    check('independent default case', not checked())
    shot('fresh')
    switch('target', draft)
    client.wait('HTML Preview resumed', loaded)
    check('HTML search restored', entry() and client.contents(entry()) == 'Signal' and checked())
    count(2)
    shot('returned')
    client.click('Next match')
    shot('next')
    client.click('Close search')
    switch('cold', '')
    count(1)
    check('independent query', not checked() and client.contents(entry()) == 'reset')
    shot('independent')
    switch('target', draft)
    client.wait('dismissed search', loaded)
    check('dismissed search stays hidden', not entry())
    client.workspace_action(toggle, 'Close source')
    count(2)
    check('hidden query retained', client.contents(entry()) == 'Signal' and checked())
    path.write_text('<h1>新版本 · 验收记录</h1><p>替换原文后重新载入。</p>')
    switch('cold', '')
    client.wait('new revision', loaded)
    check('new revision drops search', not entry())
    shot('updated')
    client.click('Close source')
    switch('target', draft)
    client.wait('new revision both chats', loaded)
    check('same replacement invalidates both searches', not entry())
    switch('cold', '')
    check('closed HTML stays closed', not visible('Close source'))


def source_visit(root, bundle, client, titles, visible, select, composer, shot, check):
    path = root / 'project' / '任务调度' / 'scheduler.rs'
    path.parent.mkdir(exist_ok=True)
    lines = [f'// 周期调度 · task {i}' for i in range(1, 1201)]
    query = 'Signal 中文  '
    lines[4] = 'const DEFAULT: &str = "Signal 中文  ";'
    lines[19] = 'const RESET: &str = "signal 中文  ";'
    lines[781] = 'const SAMPLE: &str = "Signal 中文  ";'
    lines[795] = 'const SINGLE: &str = "Signal 中文 ";'
    path.write_bytes(('\r\n'.join(lines) + '\r\n').encode())
    draft = '检查信号末尾的两个空格。'
    toggle = 'Find in source'

    def switch(key, expected):
        select(titles[key])
        client.wait('connected ' + key, lambda: visible('Connected', 'label')
                    and client.contents(composer()) == expected)

    def entry():
        return client.find(lambda n: client.showing(n) and n.get_name() == toggle and n.get_editable_text_iface())

    def checked():
        case = visible('Aa', 'toggle button')
        return case and any(case.get_state_set().contains(s) for s in
                            (client.api.StateType.CHECKED, client.api.StateType.PRESSED))

    def loaded():
        return visible('Close source') and visible('Next source page') and client.text('lines · Lines')

    def open_file():
        subprocess.run([str(bundle / 'codex-thread-studio-gnome'), str(path)],
                       check=True, timeout=12, capture_output=True)
        client.wait('loaded source', loaded)

    def start(text):
        client.workspace_action(toggle, 'Close source')
        client.edit(client.wait('source search', entry), text)

    def result(label):
        client.wait(label, lambda: visible(label, 'label'))

    client.edit(composer(), draft)
    open_file()
    check('filename on first line', bool(visible('scheduler.rs', 'label')))
    check('directory separate from name', bool(visible('任务调度', 'label')))
    start(query)
    result('1 of 3 matches')
    client.click('Aa')
    result('1 of 2 matches')
    client.click('Next match')
    result('2 of 2 matches')
    shot('second')
    check('exact spaces and case', checked() and client.contents(entry()) == query)
    switch('cold', '')
    check('no source in unvisited session', not visible('Close source'))
    open_file()
    check('fresh file has no open search', not entry())
    start('reset')
    shot('fresh')
    check('new search starts case insensitive', not checked())
    result('1 of 1 matches')
    switch('target', draft)
    client.wait('return to source', loaded)
    result('2 of 2 matches')
    shot('returned')
    check('first search restored', checked() and client.contents(entry()) == query)
    check('second page of source', client.contains_text('const SAMPLE:'))
    client.click('Previous match')
    result('1 of 2 matches')
    check('previous match returns to first page', client.contains_text('const DEFAULT:'))
    client.click('Close search')
    client.wait('search hidden', lambda: not entry())
    switch('cold', '')
    result('1 of 1 matches')
    shot('independent')
    check('case and query stay independent', not checked() and client.contents(entry()) == 'reset')
    switch('target', draft)
    client.wait('return after dismiss', loaded)
    check('closed search stays hidden', not entry())
    client.workspace_action(toggle, 'Close source')
    client.wait('reveal previous query', lambda: entry() and client.contents(entry()) == query)
    result('1 of 2 matches')
    path.write_text('// Newly generated source\n')
    switch('cold', '')
    client.wait('updated source', lambda: loaded() and client.contains_text('Newly generated source'))
    shot('updated')
    check('new revision drops search', not entry())
    client.click('Close source')
    switch('target', draft)
    client.wait('same revision change', lambda: loaded() and client.contains_text('Newly generated source'))
    check('new revision invalidates both searches', not entry())
    switch('cold', '')
    check('closed source stays closed', not visible('Close source'))
