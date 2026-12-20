"""Composer keyboard behavior on a private GNOME desktop and a fake provider."""
import subprocess
import time


def exercise(root, bundle, client, composer, runtime, shot, keys, zh):
    def text():
        return client.contents(composer)

    def typed(value):
        for ch in value:
            keys([ord(ch)])

    def press(*codes):
        keys(list(codes))
        time.sleep(.15)

    def button(name):
        return client.find(lambda n: n.get_name() == name and n.get_role_name() == 'button'
                           and client.showing(n) and client.sensitive(n))

    send = '发送' if zh else 'Send'
    assert text() == 'interface review'
    client.wait('ready to send', lambda: button(send))
    hint = 'Enter 发送 · Shift+Enter 换行' if zh else 'Enter to send · Shift+Enter for a new line'
    assert composer.get_name() == ('输入消息。Enter 发送；Shift+Enter 换行。' if zh else
                                   'Write a message. Enter sends; Shift+Enter starts a new line.')
    assert client.text(hint)
    # No automatic submission on Shift+Return or Continue with a draft.
    press(0xffe1, 0xff0d)
    client.wait('multiline draft', lambda: text() == 'interface review\n', seconds=3)
    typed('second line')
    value = 'interface review\nsecond line'
    assert text() == value and not runtime.starts(root)
    press(0xffe3, 0xffe1, 0xff0d)
    assert text() == value and not runtime.starts(root)
    shot('multiline')
    # Use the private fixture's first-turn barrier to verify exactly one send.
    press(0xffe3, ord('a'))
    typed('interface review')
    press(0xff0d)
    client.wait('Enter delivered a single request', lambda: runtime.starts(root), seconds=4)
    client.wait('first completed', lambda: client.contains_text('First turn complete') and button(send))
    assert not text()
    shot('sent')
    press(0xff0d)
    assert not text() and len(runtime.starts(root)) == 1
    # A partial slash completion must consume Enter ahead of normal submission.
    copy_notice = '已复制最近一条 Codex 回复' if zh else 'Copied the latest Codex response'
    for modifier in (0xffe1, None, 0xffe3):
        typed('/cop')
        client.wait('copy choice', lambda: client.contains_text('/copy'), seconds=6)
        press(*([modifier] if modifier else []), 0xff0d)
        if modifier == 0xffe1:
            assert text() == '/cop\n'
            press(0xffe3, ord('a'))
        else:
            client.wait('copy command ran locally', lambda: not text(), seconds=4)
            if modifier is None:
                client.wait('localized copy confirmation', lambda: client.contains_text(copy_notice))
        assert len(runtime.starts(root)) == 1
    typed('interface review')
    press(0xffe1, 0xff0d)
    typed('second line')
    assert text() == value
    press(0xffe3, 0xff0d)
    client.wait('legacy send', lambda: len(runtime.starts(root)) == 2)
    client.wait('turn running', lambda: client.contains_text('Previous completion replayed') and not text())
    typed('steer this')
    press(0xff0d)
    client.wait('steer', lambda: client.contains_text('Previous start replayed') and not text())
    turns = [v for v in runtime.requests(root) if v.get('method','').startswith('turn/')]
    assert [v['method'] for v in turns] == ['turn/start', 'turn/start', 'turn/steer']
    assert [v['params']['input'][0]['text'] for v in turns] == ['interface review', value, 'steer this']
    assert turns[-1]['params']['expectedTurnId'] == 'current'
    assert all(v['params']['threadId'] == 'target' for v in turns)
    client.click('停止' if zh else 'Stop')
    client.wait('idle after stop', lambda: client.contains_text('Stop acknowledged after completion')
                and button(send) and client.text(hint))
    subprocess.run([str(bundle / 'codex-thread-studio-gnome'), str(root / 'project/review.md')],
                   check=True, timeout=15, capture_output=True)
    close = '关闭文档' if zh else 'Close document'
    client.wait('beside reader', lambda: button(close) and client.text(hint), seconds=30)
    client.wait('copy confirmation dismissed', lambda: not client.contains_text(copy_notice))
    shot('beside-reader')
    assert not text() and len(runtime.starts(root)) == 2
    return dict(ok=True, besideReader=True, ctrlCompletion=True, localizedCopy=True, shiftWithCompletion=True,
                chinese=zh, newline=True, enter=True, ctrlEnter=True,
                continuePreservesDraft=True, slashCompletion=True, emptyEnterIgnored=True,
                steer=True, isolatedTurns=len(turns))
