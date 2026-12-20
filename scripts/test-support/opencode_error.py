"""Real GTK controls with an isolated OpenCode event stream and no model."""
import json


def exercise(root, client, visible, composer, select, counts, shot, check, codex_title, owned, keys):
    def emit(kind, **props):
        path = root / 'output-navigation-events.json'
        event = dict(type=kind, properties=dict(sessionID='target', **props))
        temp = path.with_suffix('.new')
        temp.write_text(json.dumps([event]))
        temp.replace(path)
        client.wait('OpenCode consumed ' + kind, lambda: not path.exists())

    def active_count(value):
        current = counts()
        return current and current[1] == value

    def idle():
        send = visible('Send', 'button')
        return send and client.sensitive(send) and not visible('Stop', 'button')

    codex_draft = 'Independent Codex draft 中文😀'
    client.edit(composer(), codex_draft)
    search = client.wait('session search', lambda: visible('Search sessions or paths', 'entry'))
    client.edit(search, 'project-oc')
    client.wait('OpenCode project', lambda: counts() == [1, 0, 0])
    select('Native target')
    client.edit(search, '')
    client.wait('OpenCode controls', lambda: visible('OpenCode private answer') and idle())
    emit('session.status', status=dict(type='busy'))
    client.wait('running OpenCode', lambda: visible('Stop', 'button'))
    queued = 'Keep queued after the error 中文😀'
    draft = 'Unsent OpenCode message 中文😀 '
    client.edit(composer(), queued)
    client.click('Queue')
    client.wait('saved OpenCode queue', lambda: visible('Pause', 'button')
                and client.contains_text(queued) and not client.contents(composer()))
    field = composer()
    client.edit(field, draft)
    message = 'Private model unavailable'
    emit('session.error', error=dict(name='APIError', data=dict(message=message)))
    client.wait('server error visible', lambda: client.text(message))
    shot('session-error')
    client.wait('failed session leaves Active', lambda: active_count(0))
    check('session.error alone restores Send and removes Stop', idle())
    check('failed turn pauses the saved queue', visible('Resume', 'button') and client.contains_text(queued))
    check('failure preserves draft', client.contents(field) == draft)
    emit('session.idle')
    shot('late-idle')
    check('late idle keeps failure status', visible('Connected · Turn failed', 'label') and idle())
    client.switch_language(root, owned, keys, True)
    client.wait('translated paused queue', lambda: visible('恢复', 'button')
                and client.text('上一轮未正常完成，请核对会话后再恢复队列。')
                and client.text('已连接 · 本轮失败'))
    check('Chinese queue leaves pending message and draft literal',
          client.contains_text(queued) and client.contents(field) == draft)
    shot('queue-zh')
    client.switch_language(root, owned, keys, False)
    client.wait('English queue restored', lambda: visible('Resume', 'button')
                and client.text('The previous turn did not finish.'))
    check('language round trip preserves pending message and draft',
          client.contains_text(queued) and client.contents(field) == draft)
    emit('session.status', status='active')
    client.wait('next active turn', lambda: visible('Stop', 'button'), seconds=6)
    emit('session.status', status=dict(type='retry'))
    emit('session.status', status=dict(type='error'))
    client.wait('terminal status restores controls', idle, seconds=6)
    check('failed status preserves draft and paused queue', client.contents(field) == draft
          and visible('Resume', 'button') and client.contains_text(queued))
    client.wait('failed status leaves Active', lambda: active_count(0))
    select(codex_title)
    client.wait('Codex draft restored', lambda: visible('Fast', 'label')
                and client.contents(composer()) == codex_draft and idle())
    emit('session.status', status=dict(type='busy'))
    client.wait('background OpenCode active', lambda: active_count(1))
    background = 'Background OpenCode failure'
    emit('session.error', error=dict(message=background))
    client.wait('background OpenCode idle', lambda: active_count(0))
    shot('isolated')
    check('background failure leaves same-ID Codex idle with its own draft',
          idle() and client.contents(composer()) == codex_draft and visible('Fast', 'label')
          and not client.text(background) and not visible('Resume', 'button')
          and not client.contains_text(queued))
    requests = (json.loads(line) for line in (root / 'opencode-requests.jsonl').read_text().splitlines())
    check('no abort or automatic send', not any(r['path'].endswith(('/prompt_async', '/abort')) for r in requests))
