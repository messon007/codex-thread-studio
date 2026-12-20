"""Exercise Codex acknowledgements against a deliberately stale history page."""
import ast
import json
import time


def configure(root):
    (root / 'stale-turn').touch()
    provider = root / 'fake-codex.py'
    script = provider.read_text()
    hook = "    elif method=='thread/turns/list':"
    assert script.count(hook) == 1
    script = script.replace(hook, """    elif method in ('turn/interrupt', 'turn/steer'):
        mode = (root/'response-mode').read_text()
        if mode == 'away':
            for _ in range(400):
                if (root/'switched').exists():
                    break
                time.sleep(.025)
            assert (root/'switched').exists()
        if mode == 'race':
            for name, turn, status in [('completed', 'previous', 'completed'), ('started', 'next', 'inProgress')]:
                event = {'method':'turn/'+name, 'params':{'threadId':'target','turn':{'id':turn,'status':status}}}
                with lock: print(json.dumps(event),flush=True)
            time.sleep(.35)
        answer(identity,error={'denied':'Permission denied','steer':'No turn is currently active'}.get(mode,'no active turn to interrupt'))
    elif method=='thread/turns/list' and session=='target' and (root/'active-id').exists():
        answer(identity,{'data':[{'id':(root/'active-id').read_text(),'status':'inProgress','items':[]}], 'nextCursor':None})
""" + hook)
    hook = "        answer(identity,{'thread':value,'serviceTier'"
    assert script.count(hook) == 1
    script = script.replace(hook, """        if session=='target' and (root/'active-id').exists():
            value['status']={'type':'active'}
""" + hook)
    ast.parse(script)
    provider.write_text(script)


def exercise(root, client, visible, composer, shot, check, requests, visit):
    draft = '保留草稿 · never resend 😀'
    client.edit(composer(), draft)

    def calls(method):
        return [r['params'] for r in requests(root)
                if r.get('method') == method and r['params'].get('threadId') == 'target']

    def emit(event):
        path = root / 'pending.json'
        path.write_text(json.dumps([event]))
        path.replace(root / 'stream-events.json')

    def start(identity):
        (root / 'active-id').write_text(identity)
        event = dict(method='turn/started', params=dict(threadId='target', turn=dict(id=identity, status='inProgress')))
        emit(event)
        client.wait('active turn', lambda: visible('Stop', 'button'), seconds=6)

    def reject(mode, identity, button='Stop'):
        method, key = ('turn/interrupt', 'turnId') if button == 'Stop' else ('turn/steer', 'expectedTurnId')
        before = len(calls(method))
        pages = len(calls('thread/turns/list'))
        (root / 'response-mode').write_text(mode)
        client.click(button)
        client.wait('request recorded', lambda: len(calls(method)) > before, seconds=5)
        check(mode + ' targets the right turn', calls(method)[-1][key] == identity)
        if mode == 'race':
            time.sleep(1)
            check('late reply cannot replace newer activity', len(calls('thread/turns/list')) == pages)
        else:
            client.wait('refresh after ' + mode, lambda: len(calls('thread/turns/list')) > pages, seconds=6)
            time.sleep(.45)
        if mode == 'denied':
            client.wait('permission error', lambda: client.text('Permission denied'), seconds=6)
        elif mode != 'race':
            client.wait('recovery notice', lambda: client.text('The turn already ended.'), seconds=8)
        shot(mode)
        if mode != 'race':
            client.wait('notice dismissed', lambda: not client.text('Permission denied')
                        and not client.text('The turn already ended.'), seconds=12)
        check(mode + ' preserves unsent text', client.contents(composer()) == draft)
        if mode in ('race', 'denied'):
            check(mode + ' remains active', visible('Stop','button') is not None)
        else:
            send = visible('Send', 'button')
            check(mode + ' restores Send', send is not None and client.sensitive(send) and not visible('Stop','button'))

    for status in ('idle', {'type': 'systemError'}):
        start('status-' + str(status))
        emit(dict(method='thread/status/changed', params=dict(threadId='target', status=status)))
        label = 'Connected' if status == 'idle' else 'Connected · Turn failed'
        client.wait(label, lambda: visible(label, 'label') and visible('Send', 'button'), seconds=6)
        check(label + ' releases controls without a completion event', not visible('Stop', 'button'))

    start('stale-stop')
    reject('denied', 'stale-stop')
    reject('stop', 'stale-stop')
    start('stale-steer')
    reject('steer', 'stale-steer', 'Steer')
    start('previous')
    reject('race', 'previous')
    (root / 'active-id').write_text('next')
    reject('next-stop', 'next')

    # Hold the error until the original session and queue are offscreen.
    start('offscreen')
    queued = 'Keep this follow-up paused'
    client.edit(composer(), queued)
    client.click('Queue')
    client.wait('saved queue', lambda: client.contains_text(queued) and not client.contents(composer()))
    client.edit(composer(), draft)
    (root / 'response-mode').write_text('away')
    client.click('Stop')
    client.wait('offscreen request', lambda: calls('turn/interrupt')[-1]['turnId'] == 'offscreen')
    visit('other')
    (root / 'switched').touch()
    client.wait('other session', lambda: visible('Connected', 'label') and not visible('Fast', 'label'))
    check('other session unaffected', not client.contents(composer()) and not visible('Stop', 'button'))
    visit('target')
    client.wait('original session', lambda: visible('Connected', 'label') and visible('Fast', 'label'))
    check('reopening cannot resurrect a rejected turn', not visible('Stop', 'button')
          and client.contents(composer()) == draft)
    check('stopped queue remains paused', visible('Resume', 'button') and client.contains_text(queued))
    shot('restored')
    check('no automatic retries or model sends', not calls('turn/start') and len(calls('turn/interrupt')) == 5
          and len(calls('turn/steer')) == 1)
