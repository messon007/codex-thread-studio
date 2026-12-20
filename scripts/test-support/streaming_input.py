"""Time virtual input through AT-SPI text observation, not presentation.
Only private simulated messages and the isolated GNOME keyboard are used.
"""
import json
import time


def seed_text():
    return '# Streaming preview\n\n'+('Stream paragraph 中文😀 has stable formatting and context. '*350)+'\n\n| Name | Value |\n|---|---|\n'+''.join('| Row '+str(i)+' | value |\n' for i in range(80))+'\n```mermaid\nflowchart LR\n  A --> B\n```\n\n$$\nx=\\frac{1}{2}\n$$\n\nStreaming tail'


def measure(root, client, owned, visible, composer, shot, check, report, click):
    from gi.repository import GLib

    def emit(values):
        (root / 'streamed').unlink(missing_ok=True)
        path = root / 'events.tmp'
        path.write_text(json.dumps(values, ensure_ascii=False))
        path.rename(root / 'stream-events.json')

    def event(method, **kwargs):
        return dict(method=method, params=dict(threadId='target', turnId='live-stream', **kwargs))

    def sample(name, count, events=()):
        timings = []
        report[name] = timings
        if events:
            emit(events)
        for _ in range(count):
            key = chr(97 + len(typed) % 26)
            typed.append(key)
            start = time.monotonic()
            for down in (True, False):
                owned.call('NotifyKeyboardKeysym', GLib.Variant('(ub)', (ord(key), down)))
            while client.contents(field) != ''.join(typed):
                if time.monotonic() - start > 3:
                    raise AssertionError(('input', typed, client.contents(field)))
                time.sleep(.002)
            timings.append(round((time.monotonic() - start) * 1000, 1))
            time.sleep(.044)

    field = composer()
    client.wait('ready', lambda: visible('Fast', 'label'))
    box = field.get_component_iface().get_extents(client.api.CoordType.WINDOW)
    click(client, owned, box, 272)
    typed = []
    sample('idleMs', 12)
    item = dict(id='stream-assistant', type='agentMessage', text='')
    seed = seed_text()
    chunks = [f' chunk-{i} 中文😀' for i in range(120)]
    events = [event('turn/started', turn={'id': 'live-stream'}), event('item/started', item=item)]
    events.extend(event('item/agentMessage/delta', itemId=item['id'], delta=delta)
                  for delta in [seed, *chunks])
    sample('streamMs', 46, events)
    check('active Steer', bool(visible('Steer', 'button')))
    client.wait('all events emitted', lambda: (root / 'streamed').exists())
    client.wait('streamed tail', lambda: client.contains_text('chunk-119'))
    shot('active')
    item['text'] = seed + ''.join(chunks) + ' final-tail'
    sample('endMs', 14, [
        event('item/completed', item=item),
        event('turn/completed', turn={'id': 'live-stream', 'status': 'completed'}),
        event('thread/status/changed', status={'type': 'idle'}),
    ])
    client.wait('send recovered', lambda: visible('Send', 'button')
                and client.sensitive(visible('Send', 'button')))
    client.wait('final tail', lambda: client.contains_text('final-tail'))
    check('draft intact', client.contents(field) == ''.join(typed))
    check('steer retired', not visible('Steer', 'button'))
    shot('done')
