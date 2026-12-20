"""Check Codex catalog identity and per-session turn controls on private Wayland."""
import ast
import json
import sqlite3
from contextlib import closing


def prepare(root, large_type):
    (root/'model-catalog').touch()
    if large_type:
        shell = root/'config/codex-thread-studio/gnome.json'
        shell.write_text(json.dumps(dict(json.loads(shell.read_text()), theme='dark')))
    catalog = [
        dict(modelID='target-model', serviceTiers=[], isDefault=True, defaultReasoningEffort='low',
             supportedReasoningEfforts=[dict(reasoningEffort='low')]),
        dict(id='priority-only', serviceTiers=[dict(id='priority')],
             supportedReasoningEfforts=[dict(reasoningEffort='high'), dict(reasoningEffort='medium')],
             defaultReasoningEffort='high'),
        dict(model='standard', id='other-id', additionalSpeedTiers=[]),
    ]
    provider = root/'fake-codex.py'
    code = provider.read_text()
    empty = "elif method=='model/list':answer(identity,{'data':[]})"
    assert code.count(empty) == 1
    code = code.replace(empty, empty.replace('[]', repr(catalog)))
    # Only this session inherits an explicit server-side model and effort.
    value = "answer(identity,{'thread':value,'serviceTier':"
    assert code.count(value) == 1
    code = code.replace(value, value.replace("'serviceTier':",
        "**({'model':'priority-only','reasoningEffort':'medium'} if session=='other' else {}),'serviceTier':"))
    # Test turns never leave this isolated provider.
    start = code.index("    elif method=='turn/start':")
    end = code.index("    elif method=='thread/items/list':", start)
    code = code[:start] + '''    elif method=='turn/start':
        turn = {'id':str(identity), 'status':'completed', 'items':[]}
        answer(identity, {'turn': turn})
        with lock:
            print(json.dumps({'method':'turn/completed','params':{'threadId':session,'turn':turn}}),flush=True)
''' + code[end:]
    ast.parse(code)
    provider.write_text(code)


def exercise(root, client, visible, composer, shot, check, keys, owned, select, starts):
    draft = '保留草稿 · Check the model and effort'

    def options(session='target'):
        db = root/'config/codex-thread-studio/studio.sqlite3'
        with closing(sqlite3.connect(db.as_uri()+'?mode=ro', uri=True)) as connection:
            return connection.execute('select model,effort,service_tier from session_turn_options where session_key=?',
                                      ('codex:'+session,)).fetchone()

    def picker(value):
        return visible(value, 'combo box')

    def open_models(current, inherited):
        # GTK labels on Wayland may report zero character extents via AT-SPI.
        # Compare the menu's text allocation to its own single-line selection.
        selection = client.wait('closed model label', lambda: visible(current, 'label'))
        line = selection.get_component_iface().get_extents(client.api.CoordType.WINDOW).height
        client.click(current)
        # Position at row zero. On a constrained monitor GTK virtualizes
        # offscreen entries and may initially expose only the first item.
        first = 'Default model · '+inherited
        client.wait('opened model list', lambda: visible(first, 'label') or
                    visible('target-model' if current != 'target-model' else 'priority-only', 'label'))
        keys([0xff50])
        label = client.wait('default choice', lambda: visible(first, 'label'))
        rect = label.get_component_iface().get_extents(client.api.CoordType.WINDOW)
        with (root/'default-rows.jsonl').open('a') as stream:
            stream.write(json.dumps(dict(selected=current, inherited=inherited, width=rect.width,
                                         height=rect.height, line=line, x=rect.x, y=rect.y))+'\n')
        check('default model fits within two lines after '+current,
              line > 0 and 0 < rect.height <= 2 * line + 2)

    def send(text, expected, session='target'):
        count = len(starts(root))
        client.edit(composer(), text)
        client.click('Send')
        client.wait('test prompt delivered', lambda: len(starts(root)) > count)
        request = starts(root)[-1]['params']
        check('sent '+text, request['threadId'] == session and
              request['input'][0]['text'] == text and
              {key: request[key] for key in ('model', 'effort', 'serviceTier') if key in request} == expected)
        client.wait('session idle', lambda: not visible('Stop', 'button') and
                    visible('Send', 'button') and not client.contents(composer()))

    def layout(dialog, model, tier, chinese=False):
        def fields():
            labels = {client.contents(n): n for n in client.tree()
                      if n.get_role_name() == 'label' and client.showing(n) and client.within(n, dialog)}
            return labels if all(v in labels for v in (*captions, model, tier)) else None

        def bounds(node):
            return node.get_component_iface().get_extents(client.api.CoordType.WINDOW)

        captions = ('模型', '服务层级', '令牌用量') if chinese else ('Model', 'Service tier', 'Token usage')
        labels = client.wait('status fields', fields)
        name, service, usage = [bounds(labels[v]) for v in captions]
        value, speed, box = bounds(labels[model]), bounds(labels[tier]), bounds(dialog)
        check('aligned status columns '+tier, name.x == service.x == usage.x and
              value.x == speed.x and name.x < value.x and name.y == value.y and
              service.y == speed.y and value.x + value.width <= box.x + box.width and
              usage.y + usage.height <= box.y + box.height)
        check('model text unselected on open', not client.api.Text.get_n_selections(labels[model].get_text_iface()))

    def emit(*events):
        path = root/'stream-events.json'
        temp = path.with_suffix('.tmp')
        temp.write_text(json.dumps(events))
        temp.replace(path)
        client.wait('notification consumed', lambda: not path.exists())

    def observe(thread, settings):
        emit(dict(method='thread/settings/updated', params=dict(threadId=thread, threadSettings=settings)))

    def live_status(dialog):
        def fields(*values):
            labels = {client.contents(n) for n in client.tree()
                      if n.get_role_name() == 'label' and client.showing(n) and client.within(n, dialog)}
            return set(values).issubset(labels)

        def usage(thread, count):
            return dict(method='thread/tokenUsage/updated', params=dict(
                threadId=thread, tokenUsage=dict(modelContextWindow=256000, total=dict(totalTokens=count))))

        observe('other', dict(model='target-model', effort='low', serviceTier='default'))
        client.wait('same dialog reflects new model', lambda: fields('other', 'target-model', 'low', 'Standard'), 8)
        observe('other', dict(model='priority-only', effort='medium', serviceTier='priority'))
        emit(usage('other', 4242), usage('target', 9090))
        tokens = json.dumps(dict(modelContextWindow=256000, total=dict(totalTokens=4242)), indent=2)
        client.wait('same dialog reflects Fast and session usage', lambda:
                    fields('other', 'priority-only', 'medium', 'Fast', tokens))
        layout(dialog, 'priority-only', 'Fast')
        def usage_fits():
            value = client.find(lambda n: n.get_role_name() == 'label' and client.showing(n)
                                and client.within(n, dialog) and client.contents(n) == tokens)
            if not value:
                return False
            box = dialog.get_component_iface().get_extents(client.api.CoordType.WINDOW)
            rect = value.get_component_iface().get_extents(client.api.CoordType.WINDOW)
            return (0 < rect.height and rect.y + rect.height <= box.y + box.height
                    and 0 < rect.width and rect.x + rect.width <= box.x + box.width)
        client.wait('updated usage fully visible', usage_fits, 8)
        check('updated usage fits below the gateway row', True)
        shot('live-status')
        client.click('Copy session status', dialog)
        client.wait('updated clipboard', lambda: 'Service tier: Fast' in owned.clipboard_text())
        copied = owned.clipboard_text()
        check('status updates and copies only selected session', 'Session: other' in copied and
              'Model: priority-only' in copied and 'Effort: medium' in copied and
              tokens in copied and '9090' not in copied)
        observe('other', dict(serviceTier='default'))
        client.wait('tier-only update keeps model and usage', lambda:
                    fields('other', 'priority-only', 'medium', 'Standard', tokens))
        check('status handles partial settings without reopening', True)

    def status(model, tier, effort, session='target', project='project'):
        client.edit(composer(), '/status')
        client.click('Send')
        dialog = client.wait('status dialog', lambda: visible('Session status', 'dialog'))
        layout(dialog, model, tier)
        shot('status-' + (tier.lower() if session == 'target' else session))
        client.click('Copy session status', dialog)
        expected = ('Model: '+model, 'Service tier: '+tier, 'Session: '+session,
                    'Effort: '+effort, 'Project: '+str(root/project))
        client.wait('copy complete status', lambda: set(expected).issubset(owned.clipboard_text().splitlines()))
        check('copied '+tier+' status', True)
        if session == 'other':
            live_status(dialog)
        keys([0xff1b])
        client.wait('status dismissed', lambda: not visible('Session status', 'dialog'))

    def toggle(tier):
        menu = client.click('More actions')
        client.click('Fast')
        client.wait('Fast preference saved', lambda: options() == ('priority-only', 'high', tier))
        # The label inside the popover also says Fast. Check the state cue
        # only after closing the popover via its own disclosure button.
        if visible('Fast', 'toggle button'):
            client.activate(menu)
        client.wait('dismissed options', lambda: not visible('Fast', 'toggle button'))
        client.wait('composer Fast cue', lambda: bool(visible('Fast', 'label')) == (tier == 'fast'))
        check('explicit tier '+tier, True)

    client.wait('selected model', lambda: picker('target-model') and picker('low'))
    status('target-model', 'Standard', 'low')
    client.edit(composer(), draft)
    shot('catalog')
    open_models('target-model', 'target-model')
    check('modelID with explicit empty tiers suppresses inherited Fast',
          not visible('Fast', 'label'))
    # The popover may show only three rows with large text. Scroll to the
    # final row and back before checking the two different identifier forms.
    keys([0xff57])
    client.wait('last model visible', lambda: visible('standard', 'label'))
    check('model takes precedence over id', not visible('other-id', 'label'))
    # Anchor the keyboard cursor before advancing to the second model.
    keys([0xff50])
    keys([0xff54])
    keys([0xff54])
    client.wait('id-only model available', lambda: visible('priority-only', 'label'))
    keys([0xff0d])
    client.wait('id-only model selected', lambda: picker('priority-only'))
    client.wait('supported effort selected', lambda: picker('high'))
    client.wait('priority inherited', lambda: visible('Fast', 'label'))
    client.wait('persisted model and effort', lambda: options() == ('priority-only', 'high', ''))
    shot('priority')
    toggle('default')
    toggle('fast')
    shot('override')
    select('other')
    client.wait('other ready', lambda: visible('Connected', 'label') and not visible('Fast', 'label'))
    shot('inherited')
    check('resume model and effort visible', bool(picker('priority-only') and picker('medium')))
    client.click('medium')
    client.wait('distinct inherited effort', lambda: visible('Default effort · medium', 'label'))
    keys([0xff1b])
    client.wait('effort choices closed', lambda: not visible('Default effort · medium', 'label'))
    status('priority-only', 'Standard', 'medium', 'other', 'protocol')
    send('Inherited turn', {}, 'other')
    client.edit(composer(), 'Unsent text in the second session')
    observe('other', dict(model='target-model', effort='low', serviceTier='default'))
    client.wait('external model switch', lambda: picker('target-model') and picker('low'))
    observe('other', dict(model='priority-only', effort=None, serviceTier='priority'))
    client.wait('reset to model default', lambda: picker('priority-only') and picker('high')
                and visible('Fast', 'label'))
    check('no persisted overrides from observed settings', options('other') is None)
    check('external switch keeps draft', client.contents(composer()) == 'Unsent text in the second session')
    shot('live-settings')
    # Exercise row zero after an explicit choice. Matching labels do not
    # imply matching persistence: a pinned model must survive server changes.
    open_models('priority-only', 'priority-only')
    keys([0xff50])
    keys([0xff54])
    keys([0xff0d])
    client.wait('pinned model', lambda: options('other') == ('target-model', 'low', ''))
    observe('other', dict(model='priority-only', effort='medium', serviceTier='priority'))
    client.wait('effort stays pinned', lambda: picker('target-model') and picker('low'))
    open_models('target-model', 'priority-only')
    keys([0xff50])
    keys([0xff0d])
    client.wait('inherited model restored', lambda: picker('priority-only') and picker('medium')
                and visible('Fast', 'label') and options('other') in (None, ('', '', '')))
    check('return to inheritance keeps draft', client.contents(composer()) == 'Unsent text in the second session')
    shot('restored')
    select('cold')
    client.wait('catalog defaults', lambda: visible('Connected', 'label') and picker('target-model')
                and picker('low') and not visible('Fast', 'label'))
    check('catalog default does not create an override', options('cold') is None)
    shot('catalog-default')
    select('target')
    client.wait('restored model', lambda: picker('priority-only') and picker('high')
                and visible('Fast', 'label') and client.contents(composer()) == draft)
    check('restored model, effort, tier and draft', options() == ('priority-only', 'high', 'fast'))
    open_models('priority-only', 'target-model')
    keys([0xff57])
    client.wait('standard choice', lambda: visible('standard', 'label'))
    keys([0xff0d])
    client.wait('unsupported model clears override', lambda: picker('standard') and
                not visible('Fast', 'label') and options() == ('standard', '', 'default'))
    check('incompatible overrides cleared without losing draft', client.contents(composer()) == draft)
    shot('standard')
    # Only send after checking the original unsent draft.
    send('Standard turn', dict(model='standard', serviceTier='default'))
    open_models('standard', 'target-model')
    keys([0xff57])
    keys([0xff52])
    client.wait('priority choice', lambda: visible('priority-only', 'label'))
    keys([0xff0d])
    client.wait('previous explicit standard survives', lambda:
                picker('priority-only') and picker('high') and not visible('Fast', 'label'))
    client.edit(composer(), '/fast')
    client.click('Send')
    client.wait('slash command restored Fast', lambda: visible('Fast', 'label')
                and options() == ('priority-only', 'high', 'fast'))
    status('priority-only', 'Fast', 'high')

    send('Fast turn', dict(model='priority-only', effort='high', serviceTier='fast'))
    editor = composer()
    client.switch_language(root, owned, keys, True)
    client.edit(editor, '/status')
    client.click('发送')
    dialog = client.wait('Chinese status', lambda: visible('会话状态', 'dialog'))
    layout(dialog, 'priority-only', 'Fast', chinese=True)
    client.click('复制会话状态', dialog)
    client.wait('Chinese status clipboard', lambda: {'模型: priority-only', '推理强度: high',
                '服务层级: Fast', '会话: target'}.issubset(owned.clipboard_text().splitlines()))
    check('Chinese field names and unmodified values', True)
    shot('status-zh')
    keys([0xff1b])
    client.wait('Chinese status dismissed', lambda: not visible('会话状态', 'dialog'))
    shot('composer-zh')
    client.click('priority-only')
    client.wait('translated inherited model', lambda: visible('默认模型 · target-model', 'label'))
    check('translated default preserves literal model ID', True)
    keys([0xff1b])
