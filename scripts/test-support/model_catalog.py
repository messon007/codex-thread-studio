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
        dict(modelID='target-model', serviceTiers=[], isDefault=True,
             supportedReasoningEfforts=[dict(reasoningEffort='low')]),
        dict(id='priority-only', serviceTiers=[dict(id='priority')],
             supportedReasoningEfforts=[dict(reasoningEffort='high')], defaultReasoningEffort='high'),
        dict(model='standard', id='other-id', additionalSpeedTiers=[]),
    ]
    provider = root/'fake-codex.py'
    code = provider.read_text()
    empty = "elif method=='model/list':answer(identity,{'data':[]})"
    assert code.count(empty) == 1
    code = code.replace(empty, empty.replace('[]', repr(catalog)))
    # Only this isolated provider receives the two test prompts.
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

    def options():
        db = root/'config/codex-thread-studio/studio.sqlite3'
        with closing(sqlite3.connect(db.as_uri()+'?mode=ro', uri=True)) as connection:
            return connection.execute('select model,effort,service_tier from session_turn_options where session_key=?',
                                      ('codex:target',)).fetchone()

    def picker(value):
        return visible(value, 'combo box')

    def send(text, expected):
        count = len(starts(root))
        client.edit(composer(), text)
        client.click('Send')
        client.wait('test prompt delivered', lambda: len(starts(root)) > count)
        request = starts(root)[-1]['params']
        check('sent '+text, request['threadId'] == 'target' and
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

    def status(model, tier):
        client.edit(composer(), '/status')
        client.click('Send')
        dialog = client.wait('status dialog', lambda: visible('Session status', 'dialog'))
        layout(dialog, model, tier)
        shot('status-' + tier.lower())
        client.click('Copy session status', dialog)
        expected = ('Model: '+model, 'Service tier: '+tier, 'Session: target',
                    'Project: '+str(root/'project'))
        client.wait('copy complete status', lambda: set(expected).issubset(owned.clipboard_text().splitlines()))
        check('copied '+tier+' status', True)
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
    status('target-model', 'Standard')
    client.edit(composer(), draft)
    shot('catalog')
    client.click('target-model')
    client.wait('model list open', lambda: visible('Default model', 'label'))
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
    select('target')
    client.wait('restored model', lambda: picker('priority-only') and picker('high')
                and visible('Fast', 'label') and client.contents(composer()) == draft)
    check('restored model, effort, tier and draft', options() == ('priority-only', 'high', 'fast'))
    client.click('priority-only')
    client.wait('opened model list', lambda: visible('target-model', 'label'))
    keys([0xff57])
    client.wait('standard choice', lambda: visible('standard', 'label'))
    keys([0xff0d])
    client.wait('unsupported model clears override', lambda: picker('standard') and
                not visible('Fast', 'label') and options() == ('standard', '', 'default'))
    check('incompatible overrides cleared without losing draft', client.contents(composer()) == draft)
    shot('standard')
    # Only send after checking the original unsent draft.
    send('Standard turn', dict(model='standard', serviceTier='default'))
    client.click('standard')
    client.wait('model list reopened', lambda: visible('target-model', 'label'))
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
    status('priority-only', 'Fast')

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
