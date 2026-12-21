#!/usr/bin/env python3
"""Loaded-workset contract through the actual release GTK UI on private Wayland.

No application hooks, production profile or network providers. Test turns use local fixtures.
Retains screenshots for coordinator review; does not claim overall UX acceptance.
"""
import argparse
import ast
import fcntl
import importlib.util
import json
import os
from pathlib import Path
import re
import resource
import shutil
import sqlite3
import subprocess
import sys
import tempfile
import time
sys.dont_write_bytecode = True
REPO = Path(__file__).resolve().parents[1]
spec = importlib.util.spec_from_file_location('navigation_interface', REPO/'scripts/smoke-gnome-interface.py')
fixture = importlib.util.module_from_spec(spec)
spec.loader.exec_module(fixture)
from native_accessibility import Client
from native_startup import native_startup
outputs = fixture.load('navigation_outputs', REPO/'scripts/smoke-gnome-outputs.py')
TITLES = {'target':'DCDC 控制逻辑与需求追踪 · 评审和实现验证', 'other':'构建与集成 · 保留独立草稿', 'cold':'未打开的会话 · 后台完成', 'long':'这是一个很长的中文会话标题用于验证状态和置顶图标不会挤掉标题', 'a':'协议兼容性检查', 'b':'发布与安装验证', 'c':'Markdown 阅读器性能'}

def save(path, value):
    path.write_text(json.dumps(value, ensure_ascii=False, indent=2)+'\n')

def prepare(root):
    outputs.runtime.create_profile(root)
    (root/'home/Pictures').mkdir(parents=True)
    (root/'config/user-dirs.dirs').write_text('XDG_PICTURES_DIR="$HOME/Pictures"\n')
    prefs = root/'config/codex-thread-studio/settings.json'
    # The shared Router fixture forces Standard. This profile inherits Codex settings.
    with sqlite3.connect(prefs.parent/'studio.sqlite3') as db:
        db.execute("UPDATE session_turn_options SET service_tier='' WHERE session_key='codex:target'")
    value=json.loads(prefs.read_text());value.update(language='en-US')
    save(prefs,value)
    save(prefs.parent/'gnome.json',dict(selectedBackend='codex',selectedSession='target',windowWidth=1280,windowHeight=850))
    items=[]
    for i in range(8):
        items.extend([dict(id=f't{i}-user',type='userMessage',content=[dict(type='text',text=f'第 {i+1} 轮：检查这个项目的实现，并保留准确的来源。')]),dict(id=f't{i}-answer',type='agentMessage',text=f'### 第 {i+1} 轮检查结果\n\n复用现有 Rust 服务，保留工作区隔离与会话生命周期。\n\n| 检查项 | 结果 |\n|---|---|\n| 来源映射 | 通过 |\n| 主线程响应 | 待测量 |\n\n```rust\nlet backend = "codex";\n```')])
    items[-1:-1]=[
        dict(id='t7-check',type='reasoning',summary=[dict(text='**检查会话恢复**')]),
        dict(id='t7-read',type='commandExecution',command='rg resume src',aggregatedOutput='Found resume handler',status='completed'),
        dict(id='t7-build',type='commandExecution',command='cargo check',aggregatedOutput='Build completed',status='completed'),
        dict(id='t7-tool',type='commandExecution',command='cargo test --locked',aggregatedOutput='One fixture failed: expected idle, observed running.',status='failed',exitCode=1),
        dict(id='t7-changes',type='fileChange',changes=[dict(path='src/session.rs',diff='+resume();'),dict(path='src/state.rs',diff='+idle();')],status='completed'),
    ]
    save(root/'raw-items.json',items)
    save(root/'titles.json',TITLES)
    codex,opencode=outputs.providers()
    helpers=r'''
TITLES=json.loads((root/'titles.json').read_text())
def summary(identity):
    project={'other':'protocol','a':'protocol','b':'release','c':'reader'}.get(identity,'project')
    return {'id':identity,'name':TITLES.get(identity,identity),'cwd':str(root/project),'status':{'type':'idle'}}
def push_unread():
    while True:
        if (root/'stream-events.json').exists():
            p=root/'stream-events.json'
            events=json.loads(p.read_text())
            p.unlink()
            for event in events:
                with lock:print(json.dumps(event),flush=True)
                if event.get('method')=='item/agentMessage/delta':time.sleep(.025)
            (root/'streamed').touch()
        tier=root/'emit-tier'
        if tier.exists():
            value=json.loads(tier.read_text())
            tier.unlink()
            with lock:print(json.dumps({'method':'thread/settings/updated','params':{'threadId':'target','threadSettings':{'serviceTier':value}}}),flush=True)
        p=root/'emit-unread'
        if p.exists():
            p.unlink()
            with lock:print(json.dumps({'method':'turn/completed','params':{'threadId':'cold','turn':{'id':'cold-done','status':'completed'}}}),flush=True)
        time.sleep(.05)
threading.Thread(target=push_unread,daemon=True).start()
'''
    codex=codex.replace('for raw in sys.stdin:',helpers+'\nfor raw in sys.stdin:',1)
    start=codex.index("    elif method=='thread/list':")
    end=codex.index("    elif method in ('thread/read','thread/resume'):",start)
    codex=codex[:start]+"    elif method=='thread/list':answer(identity,{'data':[summary(key) for key in TITLES],'nextCursor':None})\n    elif method=='thread/delete':answer(identity,error='Cannot delete session with dependent forks.')\n"+codex[end:]
    codex=codex.replace("answer(identity,{'thread':value})","answer(identity,{'thread':value,'serviceTier':'priority' if session=='target' else None})")
    codex=codex.replace("    elif method=='thread/list':answer", "    elif method=='thread/list' and params.get('attachedToThreadId')=='target':answer(identity,{'data':[{'id':'hidden-fork-示例','attachedToThreadId':'target'},summary('other')]})\n    elif method=='thread/list':answer")
    codex=codex.replace("'turnId':'output-turn','item':item", "'turnId':item['id'].split('-')[0],'item':item")
    codex=codex.replace("    elif method=='thread/delete':", "    elif method=='thread/fork':answer(identity,error='Fixture fork rejected')\n    elif method=='thread/delete':")
    # Same ID as the selected Codex thread to exercise backend-qualified routing.
    opencode=opencode.replace("session('oc-target')","session('target')")
    (root/'expected-user.txt').write_text('OpenCode private question')
    (root/'expected-assistant.txt').write_text('OpenCode private answer')
    for name,code in [('fake-codex.py',codex),('fake-opencode.py',opencode)]:
        ast.parse(code);p=root/name;p.write_text(code);p.chmod(0o700)
    for directory in ('protocol','release','reader'):(root/directory).mkdir()

def startup_timing(path):
    """Bound timings to the GTK toplevel. Do not export protocol text."""
    events = {}
    surface = feedback = None
    with path.open(errors='replace') as stream:
        for line in stream:
            stamp = re.match(r'^\[\s*([\d.]+)\]', line)
            if not stamp:
                continue
            t = float(stamp[1])
            events.setdefault('firstWayland', t)
            if not surface:
                match = re.search(r'get_xdg_surface\(new id xdg_surface[#@]\d+, (wl_surface[#@]\d+)\)', line)
                if match:
                    surface = match[1]
                    events['toplevel'] = t
                continue
            if '.feedback('+surface+',' in line:
                match = re.search(r'new id (wp_presentation_feedback[#@]\d+)', line)
                if match:
                    feedback = match[1]
            elif feedback and feedback+'.presented(' in line:
                events.setdefault('presented', t)
            elif feedback and feedback+'.discarded(' in line:
                feedback = None
            elif surface+'.attach(wl_buffer' in line:
                events.setdefault('buffer', t)
            elif 'wl_keyboard' in line and '.enter(' in line and ', '+surface+',' in line:
                events.setdefault('keyboard', t)
    pairs = [('setup','firstWayland','toplevel'),('firstBuffer','toplevel','buffer'),
             ('keyboard','buffer','keyboard'),('firstPresentation','firstWayland','presented')]
    return {name+'Ms':round(events[b]-events[a], 2) for name,a,b in pairs
            if a in events and b in events and events[b] >= events[a]}


def draft_visit(root, client, owned, visible, click_row, selected, composer, keys, shot, check, report):
    # A list selection is for navigation. Activation explicitly resumes editing.
    text = '检查 📑 中文草稿 · review the next change'
    other = 'another draft'
    field = composer()
    api = client.api.Text
    iface = field.get_text_iface()

    def focused():
        field.clear_cache()
        return field.get_state_set().contains(client.api.StateType.FOCUSED)

    def position():
        return dict(caret=api.get_caret_offset(iface), ranges=api.get_n_selections(iface),
                    focused=focused())

    def visit(key):
        click_row(TITLES[key])
        client.wait('selected '+key, lambda: selected(TITLES[key]) and
                    visible('Connected', 'label') and bool(visible('Fast', 'label')) == (key == 'target'))

    def record(name):
        report.setdefault('positions', {})[name] = position()
        save(root / 'navigation.json', report)

    client.wait('first history', lambda: visible('Fast', 'label'))
    client.edit(field, text)
    start = text.index('中文')
    assert api.set_caret_offset(iface, start)
    client.wait('initial caret', lambda: api.get_caret_offset(iface) == start)
    visit('other')
    check('independent empty composer', client.contents(field) == '')
    client.edit(field, other)
    assert api.set_caret_offset(iface, 3)
    visit('target')
    record('beforeEnter')
    keys([0xff0d])
    time.sleep(.25)
    record('afterEnter')
    shot('caret')
    check('caret restored inside CJK draft after emoji', api.get_caret_offset(iface) == start)
    check('activation focuses composer', focused())
    check('activation does not insert or send', client.contents(field) == text and not outputs.runtime.starts(root))
    keys([ord('a')])
    expect = text[:start] + 'a' + text[start:]
    client.wait('insertion at saved offset', lambda: client.contents(field) == expect)
    keys([0xffe1, 0xff53])
    keys([0xffe1, 0xff53])
    client.wait('selected two characters', lambda: api.get_n_selections(iface) == 1)
    record('beforeSwitch')
    visit('other')
    keys([0xff0d])
    client.wait('second composer focus', focused)
    record('second')
    check('other caret is independent', api.get_caret_offset(iface) == 3 and not api.get_n_selections(iface))
    keys([ord('b')])
    client.wait('independent edit', lambda: client.contents(field) == other[:3]+'b'+other[3:])
    (root/'hold-refresh').touch()
    click_row(TITLES['target'])
    client.wait('history held', lambda: (root/'refreshing').exists())
    keys([0xff0d])
    client.wait('return to composer while refreshing', focused)
    record('refreshing')
    check('selection and caret restored', position() == report['positions']['beforeSwitch'])
    shot('selection')
    keys([ord('c')])
    expected = expect.replace('中文', 'c')
    client.wait('replace saved selection', lambda: client.contents(field) == expected)
    (root/'hold-refresh').unlink()
    client.wait('history verified', lambda: visible('Connected','label') and visible('Fast','label'))
    record('fresh')
    check('refresh retains typed text and focus', client.contents(field) == expected and focused())
    check('refresh retains cursor', api.get_caret_offset(iface) == start + 2)
    shot('replaced')


def chat_visit(root, client, owned, visible, click_row, selected, composer, shot, check, report):
    from types import SimpleNamespace
    draft = '保留草稿 · Returning to a previous turn'
    client.edit(composer(),draft)
    client.wait('initial tail',lambda:visible('8 / 8','label'))

    def wheel(count):
        fixture.click_window_rect(client,owned,SimpleNamespace(x=620,y=332,width=2,height=2),
                                  272,hover_only=True)
        for _ in range(abs(count)):
            owned.call('NotifyPointerAxisDiscrete',owned.GLib.Variant('(ui)',(0,1 if count>0 else -1)))
            time.sleep(.04)
        time.sleep(.45)

    def position(name):
        shot(name)
        labels = [n for n in client.tree() if n.get_role_name()=='label' and client.showing(n)]
        turn = next(n.get_name() for n in labels if re.fullmatch(r'\d+ / \d+',n.get_name()))
        headings = {}
        for n in labels:
            if re.fullmatch('第 [0-9]+ 轮检查结果',n.get_name()):
                y = n.get_component_iface().get_extents(client.api.CoordType.WINDOW).y
                if 65 <= y < 740:
                    headings[n.get_name()] = y
        report.setdefault('positions',{})[name]=dict(turn=turn, headings=headings)
        save(root/'navigation.json',report)
        return turn.split(' / ')[0], headings

    def same(before, after):
        return (before[0]==after[0] and bool(before[1]) and
                all(abs(y-after[1].get(h,-1000))<=3 for h,y in before[1].items()))

    def leave():
        click_row(TITLES['other'])
        client.wait('other chat ready',lambda:selected(TITLES['other']) and
                    not visible('Fast','label') and visible('Connected','label'))
        check('draft isolated in second chat',client.contents(composer())!=draft)

    def resume():
        (root/'hold-refresh').touch()
        click_row(TITLES['target'])
        client.wait('cached history displayed',lambda:(root/'refreshing').exists() and
                    selected(TITLES['target']) and client.find(lambda n:client.showing(n) and
                    re.fullmatch(r'\d+ / \d+',n.get_name() or '')),seconds=8)

    def finish():
        (root/'hold-refresh').unlink()
        client.wait('fresh history ready',lambda:visible('Connected','label') and visible('Fast','label'))
        (root/'refreshing').unlink()
        check('draft survives refresh',client.contents(composer())==draft)

    wheel(-28)
    before = position('reading')
    check('left the tail',int(before[0])<7 and bool(before[1]))
    leave()
    rows=json.loads((root/'raw-items.json').read_text())
    def extra_turn(index):
        return [dict(id=f't{index}-user',type='userMessage',
                     content=[dict(type='text',text=f'第 {index+1} 轮：后台刷新')]),
                dict(rows[-1],id=f't{index}-answer',
                     text=re.sub(r'第 [0-9]+ 轮',f'第 {index+1} 轮',rows[-1]['text']))]
    rows.extend(extra_turn(8))
    save(root/'raw-items.json',rows)
    resume()
    cached = position('cached')
    check('cached stage precedes refresh',report['positions']['cached']['turn'].endswith(' / 8'))
    finish()
    fresh = position('refreshed')
    check('cached transcript retains heading and offset',same(before,cached))
    check('adding a later turn preserves reading position',same(before,fresh) and
          visible(f'{fresh[0]} / 9','label'))
    leave()
    resume()
    wheel(-12)
    moved = position('moved')
    finish()
    check('manual scroll wins during restore',int(moved[0])<int(fresh[0]) and same(moved,position('after-move')))
    wheel(80)
    client.wait('manual return to bottom',lambda:visible('9 / 9','label'))
    leave()
    rows.extend(extra_turn(9))
    save(root/'raw-items.json',rows)
    resume()
    finish()
    client.wait('follow at bottom',lambda:visible('10 / 10','label'))
    position('tail')
    check('tail follows the new turn on return',bool(visible('10 / 10','label')))

    # Replace the whole source while away. Old offsets must not be applied
    # to unrelated messages, even if the row count happens to be identical.
    wheel(-32)
    before = position('removed')
    check('reading earlier before replacement',int(before[0])<9)
    leave()
    save(root/'raw-items.json',[item for n in range(10,20) for item in extra_turn(n)])
    resume()
    finish()
    client.wait('old anchor discarded',lambda:visible('10 / 10','label') and visible('第 20 轮检查结果','label'))
    position('replacement')
    check('missing anchor falls back to latest',bool(visible('10 / 10','label')))


def inspect(root,bundle):
    from gi.repository import GLib
    report=dict(ok=False,assertions=[],screenshots=[],artifacts=str(root),scope='GTK controls on a virtual GNOME monitor including injected pointer and arrow keys, plus accessible selection for additional switches. No physical devices.')
    def check(name,value):
        report['assertions'].append(dict(name=name,passed=bool(value)));save(root/'navigation.json',report)
        if not value:raise AssertionError(name)
    chinese = (root/'outline-tree-zh').exists() or (root/'type-zh').exists() or (root/'source-guard-zh').exists()
    monitor = (1280, 800) if chinese or (root/'compact-find').exists() else (1600, 1000)
    with fixture.owned_gnome_shell(root, monitors=('%dx%d' % monitor,)) as (_,owned):
        if any((root / kind).exists() for kind in ('chat-find', 'pdf-visit', 'outline-visit', 'sdk-zh-dark')):
            # Alt+Print generates a stack of screenshot banners over the
            # split view's Next button. Only change the owned Shell profile,
            # after its private bus and configuration have been verified.
            subprocess.run(['gsettings', 'set', 'org.gnome.desktop.notifications',
                            'show-banners', 'false'], check=True)
        if (root/'startup-scale').exists():
            # Application typography arrives after the gateway. Exercise the
            # waiting and retry surfaces with GNOME's own Large Text first.
            subprocess.run(['gsettings', 'set', 'org.gnome.desktop.interface',
                            'text-scaling-factor', '1.25'], check=True)
        owned.enable_clipboard_reader()
        def keys(values):
            for key in values:owned.call('NotifyKeyboardKeysym',GLib.Variant('(ub)',(key,True)))
            time.sleep(.06)
            for key in reversed(values):owned.call('NotifyKeyboardKeysym',GLib.Variant('(ub)',(key,False)))
        if (root/'startup-input').exists():
            # A fresh private GNOME login opens the overview. Dismiss it
            # before launch so keyboard events reach the application's window.
            from gi.repository import Gio
            def overview():
                return owned.bus.call_sync(owned.target, '/org/gnome/Shell',
                    'org.freedesktop.DBus.Properties', 'Get',
                    GLib.Variant('(ss)', ('org.gnome.Shell','OverviewActive')),
                    GLib.VariantType.new('(v)'), Gio.DBusCallFlags.NONE, 3000, None).unpack()[0]
            report['startupOverview'] = overview()
            # Mutter creates the virtual keyboard lazily on the first
            # event. Establish the seat before launch, even outside overview.
            keys([0xff1b])
            if report['startupOverview']:
                deadline = time.monotonic()+5
                while overview():
                    if time.monotonic()>deadline:
                        raise RuntimeError('Owned Shell overview did not close before launch')
                    time.sleep(.05)

        def run(restarted=False):
            started=time.monotonic()
            log_path = root/('restart.log' if restarted else 'app.log')
            with log_path.open('w') as log:
                env=dict(os.environ)
                if (root/'sdk-reader').exists():
                    env['TMPDIR']=str(root/'sdk-temp')
                if (root/'startup-input').exists():
                    if not (root/'cold-open').exists():
                        env['WAYLAND_DEBUG']='client'
                        env['STUDIO_GNOME_STARTUP_TIMING']='1'
                    if (root/'delay-gateway').exists():
                        env['CODEX_THREAD_STUDIO_GATEWAY_BIN']=str(root/'delay-gateway')
                command = [str(bundle/'codex-thread-studio-gnome')]
                if (root/'cold-open').exists():
                    command.append(str(root/'project/first.md'))
                child=subprocess.Popen(command,cwd=root,env=env,stdout=log,stderr=log)
                client=Client(child)
                def visible(name,role=None):return client.find(lambda n:client.showing(n) and n.get_name()==name and (role is None or n.get_role_name()==role))
                def title_rows():
                    result=set()
                    for node in client.tree():
                        if node.get_role_name()!='label' or not client.showing(node) or node.get_name() not in TITLES.values():continue
                        parent=node
                        for _ in range(6):
                            parent=parent.get_parent()
                            if parent is None:break
                            if parent.get_role_name()=='list item':result.add(node.get_name());break
                    return result
                def choose_scope(current,index):
                    expected=['All','Pinned sessions','Archived sessions','Active','Attention'][index]
                    if index in (1,2):client.click('Session views')
                    button=client.click(expected)
                    def checked():
                        button.clear_cache()
                        return button.get_state_set().contains(client.api.StateType.CHECKED) or button.get_state_set().contains(client.api.StateType.PRESSED)
                    client.wait('selected scope '+expected,checked)
                def counts():
                    result=[]
                    for name in ('All','Active','Attention'):
                        button=visible(name,'toggle button')
                        if button is None:return None
                        pending=[button];labels=[]
                        while pending:
                            n=pending.pop()
                            if n.get_role_name()=='label' and n.get_name().isdigit():labels.append(n.get_name())
                            pending.extend(n.get_child_at_index(i) for i in range(n.get_child_count()))
                        if len(labels)!=1:return None
                        result.append(int(labels[0]))
                    return result
                def section_labels():
                    tree=client.tree()
                    headings=[n for n in tree if n.get_role_name()=='heading' and client.showing(n)]
                    return {n.get_name() for n in tree if n.get_role_name()=='label' and any(client.within(n,h) for h in headings)}

                def sidebar_bounds(name='project 3'):
                    heading = client.wait('project title '+name, lambda: client.find(lambda n:
                        n.get_role_name() == 'heading' and n.get_name() == name))
                    pane = heading.get_parent()
                    while pane and pane.get_role_name() != 'scroll pane':
                        pane = pane.get_parent()
                    assert pane

                    def bounds(node):
                        rect = node.get_component_iface().get_extents(client.api.CoordType.WINDOW)
                        return [rect.y, rect.y + rect.height]

                    return dict(heading=bounds(heading), viewport=bounds(pane))

                def check_first_project(stage):
                    stage['sidebar'] = bounds = sidebar_bounds()
                    top, bottom = bounds['viewport']
                    y, end = bounds['heading']
                    check('first project heading inside sidebar', top <= y < end <= bottom)

                def composer():
                    return client.wait('composer',lambda:client.find(lambda n:n.get_name().startswith('输入消息。' if chinese else 'Write a message.') and n.get_role_name()=='text' and client.showing(n)))
                def session_row(title):
                    # The selected title is also shown in the chat header.
                    for label in client.tree():
                        if label.get_role_name()!='label' or label.get_name()!=title or not client.showing(label):
                            continue
                        row=label.get_parent()
                        while row and row.get_role_name() not in ('frame','application'):
                            if row.get_role_name()=='list item':
                                return row
                            row=row.get_parent()

                def select(title):
                    client.select_list_row(client.wait('session row '+title,lambda:session_row(title)))

                def selected(title):
                    row=session_row(title)
                    return row and row.get_state_set().contains(client.api.StateType.SELECTED)

                def click_row(title):
                    row=client.wait('visible session row '+title,lambda:session_row(title))
                    box=row.get_component_iface().get_extents(client.api.CoordType.WINDOW)
                    assert 0 <= box.x < 300 and box.width <= 320
                    fixture.click_window_rect(client,owned,box,272)
                    client.wait('pointer selection '+title,lambda:selected(title))
                def shot(name, *, screen=False):
                    time.sleep(.4)
                    before = set((root/'home').rglob('*.png'))
                    keys([0xffe1 if screen else 0xffe9, 0xff61])
                    found=client.wait('screenshot',lambda:next((p for p in (root/'home').rglob('*.png') if p not in before and p.stat().st_size>24),None))
                    path=root/(name+'.png');shutil.copy2(found,path);report['screenshots'].append(str(path));save(root/'navigation.json',report)
                    save(root/(name+'-tree.json'),client.describe())
                def loaded_requests():
                    return {r.get('params',{}).get('threadId') for r in outputs.runtime.requests(root) if r.get('method') in ('thread/resume','thread/items/list')}
                try:
                    if (root/'cold-open').exists():
                        import session_workspace
                        session_workspace.cold_open(root, client, visible, composer, shot, check)
                        check('only saved session restored', loaded_requests()=={'target'})
                        check('no turn submitted', not outputs.runtime.starts(root))
                        return
                    if (root/'startup-input').exists():
                        def elapsed():
                            return round(1000*(time.monotonic()-started))

                        def focused():
                            return [(n.get_role_name(), n.get_name()[:60]) for n in client.tree()
                                    if n.get_state_set().contains(client.api.StateType.FOCUSED)]

                        field = composer()
                        stage = dict(composerMs=elapsed())
                        report['repeatStartup' if restarted else 'startup'] = stage
                        # Wait for Shell to activate the window, never Alt+Tab
                        # or click the composer to manufacture initial focus.
                        stage['initialFocus'] = client.wait('window focus', focused)
                        early = (root/'delay-gateway').exists()
                        if early:
                            client.wait('gateway held before launch', lambda: (root/'gateway-waiting').exists())
                        else:
                            client.wait('provider blocked on resume', lambda: (root/'resume-waiting').exists())
                        stage['keyMs'] = elapsed()
                        save(root/'navigation.json',report)
                        keys([ord('a')])
                        try:
                            client.wait('first typed character', lambda: client.contents(field) == 'a', seconds=3)
                        except RuntimeError:
                            stage['wayland'] = startup_timing(log_path)
                            stage['draft'] = client.contents(field)
                            save(root/'navigation.json', report)
                            (root/'allow-resume').touch()
                            raise
                        stage['observedMs'] = elapsed()
                        send = client.wait('send action', lambda: visible('Send','button'))
                        check('draft while history pending', not (root/'resume-complete').exists()
                              and not client.sensitive(send))
                        if early:
                            stage['beforeGateway'] = client.contents(field)
                            (root/'allow-gateway').touch()
                            if not restarted and (root/'startup-empty').exists():
                                client.wait('catalog without selection', lambda: session_row(TITLES['target']))
                                check('unassigned draft before first selection', client.contents(field)=='a')
                                if (root/'startup-create').exists():
                                    client.click('New session')
                                    path = client.wait('project entry', lambda: visible('Project directory','entry') or visible('Project directory','text'))
                                    client.edit(path, str(root/'project'))
                                    client.click('Create')
                                    client.wait('new chat', lambda: visible('new-chat','label') and not visible('Project directory'))
                                    stage['afterCreate'] = client.contents(field)
                                    save(root/'navigation.json', report)
                                    check('draft survives first Create',stage['afterCreate']=='a')
                                    keys([ord('b')])
                                    client.wait('continue composing in new chat', lambda: client.contents(field)=='ab')
                                    stage['finalText']=client.contents(field)
                                    check('no model turn started',not outputs.runtime.starts(root))
                                    check('no existing history loaded',not loaded_requests())
                                    shot('startup-create')
                                    return
                                # The archive hides the composer and has no live draft owner.
                                field_name = field.get_name()
                                client.click('Session views')
                                client.click('Archived sessions')
                                client.wait('archive hides composer', lambda: visible('Back to sessions') and not visible(field_name,'text'))
                                client.click('Back to sessions')
                                client.wait('catalog after archives', lambda: session_row(TITLES['target']) and visible(field_name,'text'))
                                field = composer()
                                check('unassigned draft survives archives', client.contents(field)=='a')
                                click_row(TITLES['target'])
                                keys([0xff0d])  # Explicitly return from list browsing to editing.
                            client.wait('provider blocked on resume', lambda: (root/'resume-waiting').exists())
                            stage['afterGateway'] = client.contents(field)
                            save(root/'navigation.json', report)
                            check('draft survives backend selection', stage['afterGateway']=='a')
                        search = None
                        if (root/'startup-search').exists():
                            search = client.wait('session search', lambda: visible('Search sessions or paths','entry'))
                            box = search.get_component_iface().get_extents(client.api.CoordType.WINDOW)
                            fixture.click_window_rect(client, owned, box, 0x110)
                            for ch in 'dcd':
                                keys([ord(ch)])
                            client.wait('search accepts input',lambda: client.contents(search)=='dcd')
                        stage['beforeResumeFocus'] = focused()
                        (root/'allow-resume').touch()
                        client.wait('restored idle session', lambda: visible('Connected','label')
                                    and visible('Fast','label'), seconds=40)
                        client.wait('selected title', lambda: selected(TITLES['target']))
                        stage['readyMs'] = elapsed()
                        stage['connectedFocus'] = focused()
                        # A second activation must not retarget keyboard focus.
                        subprocess.run([str(bundle/'codex-thread-studio-gnome')],cwd=root,
                                       capture_output=True,timeout=10,check=True)
                        keys([ord('c') if search else ord('b')])
                        if search:
                            client.wait('search keeps focus',lambda: client.contents(search)=='dcdc')
                            client.wait('filtered catalog after reactivation',
                                        lambda: counts()==[1,0,1] and title_rows()=={TITLES['target']})
                            stage['query'] = client.contents(search)
                            check('search owns keyboard after resume and reactivation',client.contents(field)=='a')
                        else:
                            client.wait('second typed character',lambda: client.contents(field)=='ab')
                        stage['finalText'] = client.contents(field)
                        stage['wayland'] = startup_timing(log_path)
                        shot(('repeat-' if restarted else '') +
                             ('startup-search' if search else 'startup-input'))
                        if not search and not (root / 'startup-empty').exists():
                            check_first_project(stage)
                        stage['nativeMs'] = native_startup(log_path)
                        check('startup draft retained',stage['finalText']==('a' if search else 'ab'))
                        check('only restored history loaded',loaded_requests()=={'target'})
                        check('no model turn started',not outputs.runtime.starts(root))
                        return
                    client.wait('connected idle session',lambda:visible('已连接' if chinese else 'Connected','label'),seconds=40)
                    client.wait('catalog titles',lambda:TITLES['other'] in title_rows())
                    owned.focus_only_window()
                    time.sleep(.3)
                    if (root/'model-catalog').exists():
                        import model_catalog
                        model_catalog.exercise(root, client, visible, composer, shot, check, keys, owned,
                                               lambda key: select(TITLES[key]), outputs.runtime.starts)
                        check('only the three explicit test turns started', len(outputs.runtime.starts(root)) == 3)
                        return
                    if (root/'sdk-reader').exists():
                        import sdk_reader
                        sdk_reader.exercise(root,client,visible,composer,shot,check,keys,owned,
                            lambda key: select(TITLES[key]),
                            lambda rect: fixture.click_window_rect(client,owned,rect,272,monitor=monitor))
                        check('no model turn started',not outputs.runtime.starts(root))
                        return
                    if (root/'chat-find').exists():
                        import conversation_find
                        conversation_find.exercise(root, bundle, client, visible, composer, shot, check, keys,
                            lambda rect: fixture.click_window_rect(client, owned, rect, 0x110, monitor=monitor))
                        check('no model turn started', not outputs.runtime.starts(root))
                        return
                    if (root/'opencode-error').exists():
                        import opencode_error
                        opencode_error.exercise(root, client, visible, composer, select, counts,
                                                shot, check, TITLES['target'], owned, keys)
                        check('no Codex model turn', not outputs.runtime.starts(root))
                        return
                    if (root/'stale-turn').exists():
                        import stale_turn
                        stale_turn.exercise(root, client, visible, composer, shot, check,
                                            outputs.runtime.requests, lambda key: select(TITLES[key]))
                        return
                    if (root/'stream-input').exists():
                        import streaming_input
                        streaming_input.measure(root, client, owned, visible, composer, shot, check, report,
                                                fixture.click_window_rect)
                        check('no model turn started',not outputs.runtime.starts(root))
                        return
                    if (root/'draft-visit').exists():
                        draft_visit(root, client, owned, visible, click_row, selected, composer, keys, shot, check, report)
                        check('no model turn started',not outputs.runtime.starts(root))
                        return
                    if (root/'chat-visit').exists():
                        chat_visit(root, client, owned, visible, click_row, selected, composer, shot, check, report)
                        check('no model turn started',not outputs.runtime.starts(root))
                        return
                    if (root / 'session-workspace').exists():
                        import session_workspace
                        if (root/'link-visit').exists():
                            session_workspace.link_visit(root, client, TITLES, visible, select, composer, shot, check,
                                keys, owned, lambda rect: fixture.click_window_rect(client, owned, rect, 0x110))
                        elif (root/'terminal-exit').exists():
                            session_workspace.terminal_exit(root, client, TITLES, visible, select, composer, shot, check, keys)
                        elif (root/'source-guard').exists():
                            session_workspace.source_guard(root, client, visible, composer, shot, check, keys, chinese)
                        elif (root/'replace-opening').exists():
                            session_workspace.replace_opening(root, client, visible, composer, shot, check, keys)
                        elif (root/'type-profile').exists():
                            report['weights'] = session_workspace.weight_profile(root, bundle, client, visible, composer, shot, check)
                        elif (root / 'image-visit').exists():
                            session_workspace.image_visit(root, bundle, client, TITLES, visible, select, composer, shot, check,
                                                            owned, fixture.click_window_rect)
                        elif (root / 'html-visit').exists():
                            session_workspace.html_visit(root, bundle, client, TITLES, visible, select, composer, shot, check, keys)
                        elif (root / 'source-timing').exists():
                            report['sourceTiming'] = session_workspace.source_timing(root, bundle, client, visible, check)
                        elif (root / 'source-visit').exists():
                            session_workspace.source_visit(root, bundle, client, TITLES, visible, select, composer,
                                                           shot, check)
                        elif (root / 'epub-visit').exists():
                            session_workspace.epub_visit(root, bundle, client, TITLES, visible, select, composer,
                                                         shot, check, keys, owned, fixture.click_window_rect)
                        elif (root / 'pdf-visit').exists():
                            session_workspace.pdf_visit(root, bundle, client, TITLES, visible, select, composer,
                                                        shot, check, keys, owned, fixture.click_window_rect)
                        elif (root / 'git-visit').exists():
                            session_workspace.git_visit(root, client, TITLES, visible, select, composer, shot, check, keys,
                                lambda rect: fixture.click_window_rect(client, owned, rect, 0x110))
                        elif (root / 'tabular-visit').exists():
                            session_workspace.tabular_visit(root, bundle, client, TITLES, visible, select,
                                                            composer, shot, check, keys, owned,
                                                            fixture.click_window_rect)
                        elif (root / 'favorites-visit').exists():
                            def wheel(rect):
                                fixture.click_window_rect(client,owned,rect,0x110,hover_only=True)
                                for _ in range(14):
                                    owned.call('NotifyPointerAxisDiscrete',owned.GLib.Variant('(ui)',(0,1)))
                                    time.sleep(.06)
                                time.sleep(.5)
                            session_workspace.favorites_visit(root, client, TITLES, visible, select, composer, shot, check,
                                lambda rect: fixture.click_window_rect(client, owned, rect, 0x110), wheel)
                        elif (root / 'outline-visit').exists():
                            run_case = session_workspace.outline_tree if (root / 'outline-tree').exists() else session_workspace.outline_visit
                            run_case(root, bundle, client, TITLES, visible, select, composer,
                                shot, check, keys, owned, fixture.click_window_rect)
                        elif (root / 'workspace-focus').exists():
                            check_first_project(report)
                            if (root / 'sidebar-overflow').exists():
                                from types import SimpleNamespace
                                fixture.click_window_rect(client, owned,
                                    SimpleNamespace(x=100, y=370, width=2, height=2), 272, hover_only=True)
                                # The first heading is virtualized away as we scroll.
                                origin = sidebar_bounds('protocol 2')
                                owned.call('NotifyPointerAxisDiscrete', GLib.Variant('(ui)', (0, 1)))
                                time.sleep(.5)
                                before = sidebar_bounds('protocol 2')
                                check('wheel scrolls the sidebar', before['heading'][0] < origin['heading'][0])
                                (root/'emit-unread').touch()
                                client.wait('unread update', lambda: visible('Unread activity'))
                                shot('scrolled')
                                after = sidebar_bounds('protocol 2')
                                report['scroll'] = dict(origin=origin, before=before, after=after)
                                check('background activity keeps sidebar scrolled',
                                      after['heading'] == before['heading'])
                                for _ in range(4):
                                    owned.call('NotifyPointerAxisDiscrete', GLib.Variant('(ui)', (0, -1)))
                                time.sleep(.5)
                                check_first_project(report)
                            session_workspace.workspace_focus(root, bundle, client, visible, composer, shot, check, keys,
                                lambda rect: fixture.click_window_rect(client, owned, rect, 0x110))
                        elif (root / 'tree-visit').exists():
                            session_workspace.tree_visit(root, client, TITLES, visible, select, shot, check, keys,
                                lambda rect: fixture.click_window_rect(client, owned, rect, 0x110))
                        elif (root / 'reader-actions').exists():
                            import reader_actions
                            reader_actions.run(root,client,visible,composer,shot,check,
                                lambda key: select(TITLES[key]),owned,
                                lambda rect, hover=False: fixture.click_window_rect(
                                    client,owned,rect,272,monitor=monitor,hover_only=hover))
                        elif (root / 'table-visit').exists():
                            session_workspace.table_visit(root, bundle, client, TITLES, visible, select, composer,
                                                          shot, check, keys, owned, fixture.click_window_rect)
                        else:
                            session_workspace.exercise(root, bundle, client, TITLES, visible, select, composer, shot, check, keys)
                        check('no model turn started', not outputs.runtime.starts(root))
                        return
                    if not restarted:
                        client.wait('catalog counts',lambda:counts()==[9,0,1])
                        check('primary counts reflect visible catalog and loaded membership',True)
                        client.wait('project headers',lambda:{'project','protocol'}.issubset(section_labels()))
                        check('project headings are real non-session sections',True)
                        draft='Keep this draft while filtering sessions.'
                        client.edit(composer(),draft)
                        client.wait('priority wire tier shown as Fast',lambda:visible('Fast','label'))
                        client.wait('activity summary counts',lambda:visible('Explored 1 · Ran 2 commands · Changed 2 files','label'))
                        check('single failed work summary with hidden output',bool(visible('1 failed','label')) and not client.text('One fixture failed') and sum(1 for n in client.tree() if client.showing(n) and n.get_name()=='Worked' and n.get_role_name()=='label')==1)
                        shot('all-project-sections')
                        client.click('Worked')
                        client.wait('expanded activity anchored at summary',lambda:visible('Worked','toggle button') and client.text('One fixture failed'))
                        client.wait('multiple activity entries',lambda:client.text('Build completed') and client.text('Found resume handler') and visible('Inspect activity snapshot'))
                        check('separate work entries retain output and draft',client.contents(composer())==draft and client.text('One fixture failed') is not None and visible('Worked','toggle button') is not None)
                        check('expanded summary renders emphasis without literal markers',
                            not client.text('**检查会话恢复**') and
                            sum(1 for node in client.tree() if client.showing(node) and node.get_name()=='检查会话恢复' and node.get_role_name()=='label')>=2)
                        shot('activity-expanded')
                        # Scope Copy to this detail, not another visible message.
                        parent=visible('Reasoning','label')
                        while parent and parent.get_role_name()!='list item':
                            parent=parent.get_parent()
                        assert parent is not None
                        client.click('Copy message Markdown',parent)
                        client.wait('exact original Markdown on private clipboard',
                                    lambda:owned.clipboard_text()=='**检查会话恢复**')
                        check('copy retains Markdown source',True)
                        client.click('Worked')
                        client.wait('collapsed activity',lambda:not client.text('One fixture failed'))
                        check('disclosure reveals and hides output without losing draft',client.contents(composer())==draft)
                        client.click('Toggle session sidebar')
                        client.wait('sidebar hidden',lambda:not visible('New session'))
                        shot('sidebar-hidden')
                        client.click('Toggle session sidebar')
                        client.wait('sidebar restored',lambda:visible('New session') and counts()==[9,0,1])
                        check('sidebar preserves selection and draft',client.contents(composer())==draft and visible('Fast','label'))
                        client.click('New session')
                        client.wait('new session backend',lambda:visible('CX · Codex') and visible('Project directory'))
                        shot('new-session')
                        client.click('Cancel')
                        client.wait('new session dismissed',lambda:not visible('Project directory'))
                        check('cancel keeps the current backend and draft',client.contents(composer())==draft and visible('Fast','label'))
                        for tier in [None,'priority']:
                            save(root/'pending-tier',tier)
                            (root/'pending-tier').rename(root/'emit-tier')
                            client.wait('live tier update',lambda:bool(visible('Fast','label'))==bool(tier))
                        with sqlite3.connect(root/'config/codex-thread-studio/studio.sqlite3') as db:
                            check('observed tier never persisted',db.execute("SELECT service_tier FROM session_turn_options WHERE session_key='codex:target'").fetchone()==('',))
                        choose_scope('All',3)
                        client.wait('empty active list',lambda:not title_rows())
                        check('scope changes preserve counts and draft',counts()==[9,0,1] and client.contents(composer())==draft)
                        choose_scope('Active',0)
                        client.wait('all restored',lambda:TITLES['other'] in title_rows())
                        search=client.wait('session search',lambda:visible('Search sessions or paths','entry'))
                        client.edit(search,'protocol')
                        client.wait('search-restricted rows, counts and sections',lambda:counts()==[2,0,0] and title_rows()=={TITLES['other'],TITLES['a']} and 'protocol' in section_labels())
                        check('search restricts counts and sections',True)
                        client.edit(search,'')
                        client.wait('cleared search counts',lambda:counts()==[9,0,1])
                        client.click('Main menu')
                        client.click('Pin selected session')
                        client.wait('pinned section',lambda:'Pinned' in section_labels())
                        choose_scope('All',1)
                        client.wait('pinned only',lambda:title_rows()=={TITLES['target']})
                        check('secondary pinned view preserves catalog counts',counts()==[9,0,1])
                        choose_scope('Pinned sessions',0)
                        client.click('Main menu')
                        client.click('Pin selected session')
                        client.wait('unpinned sections',lambda:'Pinned' not in section_labels())
                        check('group and filter actions never load another history',loaded_requests()=={'target'})
                    choose_scope('All sessions',4)
                    expected={TITLES['target']} if not restarted else {TITLES['other']}
                    client.wait('loaded idle workset',lambda:title_rows()==expected)
                    check('restart only reloads selected history' if restarted else 'loaded idle appears without unread completion',title_rows()==expected)
                    if restarted:return
                    check('filter does not eagerly load other histories',loaded_requests()=={'target'})
                    shot('attention-loaded-idle')
                    choose_scope('Attention',0)
                    (root/'emit-unread').touch()
                    client.wait('cold unread indicator',lambda:visible('Unread activity'))
                    shot('all-literal-titles-and-unread')
                    client.wait('literal long title',lambda:TITLES['long'] in title_rows())
                    check('long title remains literal',True)
                    choose_scope('All sessions',4)
                    client.wait('cold unread excluded',lambda:title_rows()=={TITLES['target']})
                    check('background completion alone does not load a session',loaded_requests()=={'target'})
                    choose_scope('Attention',0)
                    # Maximize on the isolated 1600x1000 monitor. The pointer
                    # helper validates the window and coordinates before input.
                    keys([0xffeb,0xff52])
                    def maximized():
                        frame=client.find(lambda n:n.get_role_name()=='frame' and client.showing(n))
                        return frame and frame.get_component_iface().get_extents(client.api.CoordType.WINDOW).width==1600
                    client.wait('maximized sidebar for pointer input',maximized)
                    time.sleep(.4)
                    row=client.wait('hover target',lambda:session_row(TITLES['other']))
                    box=row.get_component_iface().get_extents(client.api.CoordType.WINDOW)
                    fixture.click_window_rect(client,owned,box,272,hover_only=True)
                    time.sleep(.55)
                    check('hover preserves selection without loading another history',
                          selected(TITLES['target']) and 'other' not in loaded_requests())
                    click_row(TITLES['other'])
                    client.wait('other history loaded',lambda:'other' in loaded_requests() and visible('Connected','label'))
                    choose_scope('All sessions',4)
                    client.wait('both loaded rows retained',lambda:title_rows()=={TITLES['target'],TITLES['other']})
                    client.wait('flat loaded workset counts',lambda:counts()==[9,0,2] and not section_labels())
                    check('other session does not inherit priority',not visible('Fast','label'))
                    before=sum(r.get('method')=='thread/resume' and r.get('params',{}).get('threadId')=='target' for r in outputs.runtime.requests(root))
                    # Re-focus the current row after changing filters. Up should
                    # return to the adjacent loaded session without another click.
                    click_row(TITLES['other'])
                    keys([0xff52])
                    client.wait('Up selects previous session',lambda:selected(TITLES['target']))
                    client.wait('selected target',lambda:sum(r.get('method')=='thread/resume' and r.get('params',{}).get('threadId')=='target' for r in outputs.runtime.requests(root))>before and visible('Connected','label'))
                    check('returning to original session restores its draft',client.contents(composer())==draft)
                    # Cached rows can be replaced by the resume response during layout.
                    # Verify the settled turn as well as the connection and draft.
                    client.wait('return to latest turn', lambda: visible('8 / 8', 'label'), seconds=8)
                    report['pointerAndKeyboard']=True
                    shot('keyboard-return')
                    check('resume keeps the latest turn visible', visible('8 / 8', 'label') is not None)
                    keys([0xffeb,0xff54])
                    client.wait('restore normal window after pointer input',lambda:not maximized())
                    time.sleep(.4)
                    client.click('Main menu')
                    client.wait('session menu opened',lambda:visible('Fork session'))
                    check('obsolete release action removed',not visible('Release session to CLI'))
                    client.click('Delete session…')
                    client.wait('delete confirmation',lambda:visible('Delete session permanently?'))
                    client.click('Delete')
                    client.wait('dependent child is identified',lambda:visible('hidden-fork-示例'))
                    shot('delete-dependencies')
                    client.click('Close')
                    client.wait('failed deletion closed',lambda:not visible('hidden-fork-示例'))
                    check('failed deletion preserves draft and selection',client.contents(composer())==draft and visible('Fast','label'))
                    check('no cascading deletion or resume',sum(r.get('method')=='thread/delete' for r in outputs.runtime.requests(root))==1 and 'hidden-fork-示例' not in loaded_requests())
                    choose_scope('Attention',0)
                    client.wait('mixed tags', lambda:visible('CX','label') and visible('OC','label') and visible('RT','label'))
                    check('background catalog does not resume OpenCode', '/message' not in (root/'opencode-requests.jsonl').read_text())
                    # A virtual list may not mount the final project at this height.
                    search=client.wait('search after sidebar restore',lambda:visible('Search sessions or paths','entry'))
                    client.edit(search,'project-oc')
                    client.wait('OpenCode search',lambda:counts()==[1,0,0])
                    assert client.api.Text.set_caret_offset(composer().get_text_iface(), 7)
                    select('Native target')
                    client.edit(search,'')
                    client.wait('OpenCode history',lambda:visible('OpenCode private answer') and visible('Connected','label'))
                    check('same ID does not leak Codex draft',client.contents(composer())=='')
                    client.edit(composer(),'An independent OpenCode draft')
                    assert client.api.Text.set_caret_offset(composer().get_text_iface(), 3)
                    shot('mixed-opencode')
                    choose_scope('All',4)
                    client.wait('three distinct loaded sessions',lambda:counts()==[9,0,3])
                    select(TITLES['target'])
                    client.wait('Codex restored',lambda:client.contents(composer())==draft and visible('Fast','label'))
                    check('same ID restores Codex independently',not visible('OpenCode private answer'))
                    check('same ID keeps Codex caret', client.api.Text.get_caret_offset(composer().get_text_iface()) == 7)
                    select('Native target')
                    client.wait('OpenCode draft restored',lambda:client.contents(composer())=='An independent OpenCode draft' and visible('OpenCode private answer'))
                    check('same ID restores OpenCode independently', client.api.Text.get_caret_offset(composer().get_text_iface()) == 3)
                    before=sum(r.get('method')=='thread/resume' and r.get('params',{}).get('threadId')=='other' for r in outputs.runtime.requests(root))
                    select(TITLES['other'])
                    client.wait('other selected for restart',lambda:sum(r.get('method')=='thread/resume' and r.get('params',{}).get('threadId')=='other' for r in outputs.runtime.requests(root))>before and visible('Connected','label'))
                    shot('attention-after-switch')
                    # Activate the last mounted response in the original thread.
                    select(TITLES['target'])
                    client.wait('turn fork ready',lambda:visible('Fast','label') and visible('Connected','label') and client.find(lambda n:n.get_name()=='Fork from here' and client.sensitive(n) and client.showing(n)))
                    time.sleep(.5)
                    forks=[n for n in client.tree() if n.get_name()=='Fork from here' and client.showing(n) and client.sensitive(n)]
                    client.activate(forks[-1])
                    request=client.wait('fork request',lambda:next((r for r in outputs.runtime.requests(root) if r.get('method')=='thread/fork'),None))
                    check('fork passes the selected turn to the provider',request['params']=={'threadId':'target','lastTurnId':'t7'})
                    client.wait('fork fixture finished',lambda:client.text('Fixture fork rejected'))
                    select(TITLES['other'])
                    client.wait('restore other for restart',lambda:not visible('Fast','label') and visible('Connected','label'))
                    check('no model turn started',not outputs.runtime.starts(root))
                except BaseException:
                    if not (root/'sdk-reader').exists() or not (root/'project/large.md').exists():
                        save(root/'failed-tree.json',client.describe())
                    raise
                finally:
                    if child.poll() is None:
                        keys([0xffe9,0xffc1])
                        try:child.wait(timeout=15)
                        except subprocess.TimeoutExpired:
                            child.terminate();child.wait(timeout=10)
                    # Restart returns early after checking the restored session.
                    # Both launches must release the profile before we return.
                    assert child.returncode == 0
                    with (root/'config/codex-thread-studio/studio-instance.lock').open('r+b') as lock:
                        fcntl.flock(lock, fcntl.LOCK_EX | fcntl.LOCK_NB)
                    report['restartLockReleased' if restarted else 'initialLockReleased'] = True
        run()
        if (root/'sdk-reader').exists():
            check('clean shutdown',not any((root/'sdk-temp').glob('studio-snapshot-*')))
        elif (root/'cold-open').exists() or (root/'model-catalog').exists():
            check('initial lock released', report['initialLockReleased'])
        elif (root/'startup-create').exists():
            check('created one session',sum(r.get('method')=='thread/start' for r in outputs.runtime.requests(root))==1)
        elif (root/'startup-input').exists():
            if (root/'delay-gateway').exists():
                (root/'gateway-waiting').unlink()
                (root/'allow-gateway').unlink()
            # Keep the profile, but re-arm the simulated history delay.
            for marker in ('resume-waiting','allow-resume','resume-complete'):
                (root/marker).unlink()
            run(restarted=True)
        elif not (root/'opencode-error').exists() and not (root/'stale-turn').exists() and not (root/'session-workspace').exists() and not (root/'chat-visit').exists() and not (root/'stream-input').exists():
            run(restarted=True)
    report['ok']=True;save(root/'navigation.json',report);print(json.dumps(report),flush=True)

def main():
    parser=argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--model-catalog', action='store_true', help='Check model IDs, compatible effort and Fast overrides')
    parser.add_argument('--sdk-zh-dark',action='store_true',help='Switch the embedded reader to Chinese and back on a dark desktop')
    parser.add_argument('--sdk-reader',action='store_true',help='Exercise the embedded GTK reader with a separate SDK build')
    parser.add_argument('--sdk-document',type=Path)
    parser.add_argument('--cold-open', choices=['replace','close','retry'], help='Open Markdown before gateway readiness and monitor cancelled file reads')
    parser.add_argument('--startup-create', action='store_true', help='Start the first new session with an unassigned draft')
    parser.add_argument('--startup-empty', action='store_true', help='Type before explicitly choosing the first chat with no saved session')
    parser.add_argument('--startup-gateway', action='store_true', help='Type a draft before the private gateway is ready')
    parser.add_argument('--startup-search', action='store_true', help='Select the sidebar search while initial history is pending')
    parser.add_argument('--stream-input', action='store_true', help='Measure released GTK typing during an incoming long formatted reply')
    parser.add_argument('--draft-visit', action='store_true', help='Exercise keyboard activation and per-session draft cursor and selection')
    parser.add_argument('--chat-visit', action='store_true', help='Check transcript reading position across session changes and delayed refresh')
    parser.add_argument('--startup-input', action='store_true', help='Type into the initial chat before and after history loads')
    parser.add_argument('--image-visit', action='store_true', help='Check image zoom and pan across chats')
    parser.add_argument('--html-visit', action='store_true', help='Check passive HTML preview search across chats')
    parser.add_argument('--source-timing', action='store_true', help='Time desktop file activations and AT-SPI insert notifications')
    parser.add_argument('--source-visit', action='store_true', help='Check source search and exact result across chats')
    parser.add_argument('--epub-visit', action='store_true', help='Check reading the same EPUB in two conversations')
    parser.add_argument('--pdf-visit', action='store_true', help='Check PDF reading state across sessions')
    parser.add_argument('--git-visit', action='store_true', help='Check session-local Git selections and fresh diffs')
    parser.add_argument('--tabular-visit', action='store_true', help='Check session-local table queries and draft recovery')
    parser.add_argument('--favorites-visit', action='store_true', help='Check session and global favorites independently')
    parser.add_argument('--terminal-exit', choices=['single', 'multiple', 'browser'], help='Quit with unsaved edits and live session terminals')
    parser.add_argument('--source-guard', choices=['en','zh'], help='Check overlapping source and Markdown edits on desktop Open and Quit')
    parser.add_argument('--replace-opening', action='store_true', help='Replace opening Markdown and verify unsaved edits, conflicts, close and quit')
    parser.add_argument('--type-profile', choices=['light','dark','zh'], help='Check live Markdown weights in chat and the reader')
    parser.add_argument('--outline-tree-zh', action='store_true', help='Check the Chinese outline at 1280x800 with high contrast')
    parser.add_argument('--outline-tree', action='store_true', help='Check collapsing and filtering Markdown sections')
    parser.add_argument('--outline-visit', action='store_true', help='Check session-local contents and exact search')
    parser.add_argument('--compact-find', action='store_true',
                        help='Run chat find at 1280x800 with large type and high contrast')
    parser.add_argument('--chat-find', action='store_true', help='Check scoped search keys and result navigation beside a document')
    parser.add_argument('--link-visit', action='store_true', help='Check linked Markdown history across a session change')
    parser.add_argument('--workspace-focus', action='store_true', help='Check keyboard focus after closing a viewer and its parent workspace')
    parser.add_argument('--tree-visit', action='store_true', help='Check per-session file tree navigation')
    parser.add_argument('--reader-actions',choices=['light','dark'],help='Check Markdown cell copy and wrapping')
    parser.add_argument('--table-visit', action='store_true', help='Check per-session Markdown table navigation')
    parser.add_argument('--opencode-error', action='store_true', help='Check OpenCode terminal errors without idle')
    parser.add_argument('--stale-turn', action='store_true', help='Check Stop and Steer after a missed completion')
    parser.add_argument('--session-workspace', action='store_true', help='Check session-local workspace restoration')
    parser.add_argument('bundle',type=Path);parser.add_argument('--output',type=Path,default=Path('/tmp/studio-native-quality'));parser.add_argument('--inner',type=Path,help=argparse.SUPPRESS);parser.add_argument('--large-type', action='store_true', help='Use the 20px interface and 24px content profile');args=parser.parse_args()
    resource.setrlimit(resource.RLIMIT_CORE,(0,0))
    bundle=args.bundle.resolve();base=args.output.resolve();base.mkdir(parents=True,exist_ok=True)
    if args.inner:return inspect(args.inner.resolve(),bundle)
    root=Path(tempfile.mkdtemp(prefix='navigation-workset-',dir=base));prepare(root)
    if args.model_catalog:
        import model_catalog
        model_catalog.prepare(root, args.large_type)
    if args.sdk_zh_dark and not args.sdk_reader:
        parser.error('--sdk-zh-dark requires --sdk-reader')
    if args.sdk_reader:
        import sdk_reader
        sdk_reader.prepare(root)
        if args.sdk_zh_dark:
            (root/'sdk-zh-dark').touch()
            prefs = root/'config/codex-thread-studio/gnome.json'
            save(prefs, dict(json.loads(prefs.read_text()), theme='dark'))
    if args.startup_create:
        if args.startup_search:
            parser.error('--startup-create does not load history for --startup-search')
        (root/'startup-create').touch()
        args.startup_empty = True
    if args.startup_empty:
        (root/'startup-empty').touch()
        prefs=root/'config/codex-thread-studio/gnome.json'
        save(prefs,dict(json.loads(prefs.read_text()),selectedSession='',maximized=True))
    if args.cold_open:
        args.startup_gateway = True
        (root/'cold-open').write_text(args.cold_open)
        if args.large_type:
            (root/'startup-scale').touch()
        for name in ('first', 'second', 'final'):
            (root/'project'/f'{name}.md').write_text(f'# Opening report\n\nVerified {name} content 中文。\n')
        (root/'allow-resume').touch()
    if args.startup_gateway or args.startup_empty:
        # Hold the real gateway before exec, preserving its arguments and pipes.
        gate = root/'delay-gateway'
        gate.write_text(f'''#!/usr/bin/env python3
import os, sys, time
from pathlib import Path
root = Path(__file__).parent
gateway = {str(bundle/'codex-thread-studio-gateway')!r}
(root/'gateway-waiting').touch()
for _ in range(480):
    if (root/'allow-gateway').exists():
        if (root/'fail-once').exists():
            (root/'fail-once').unlink()
            sys.exit(1)
        os.execv(gateway, [gateway, *sys.argv[1:]])
    time.sleep(.025)
sys.exit(1)
''')
        gate.chmod(0o700)
    if args.startup_input or args.startup_search or args.startup_gateway or args.startup_empty:
        (root/'startup-input').touch()
        if args.startup_search:
            (root/'startup-search').touch()
            prefs=root/'config/codex-thread-studio/gnome.json'
            save(prefs,dict(json.loads(prefs.read_text()),maximized=True))
        provider=root/'fake-codex.py'
        script=provider.read_text()
        hook="    elif method in ('thread/read','thread/resume'):"
        assert script.count(hook)==1
        if args.startup_create:
            script=script.replace(hook, """    elif method=='thread/start':
        answer(identity,{'thread':{**summary('new-chat'),'turns':[]},'model':'target-model'})
"""+hook)
        provider.write_text(script.replace(hook,hook+'''
        (root/'resume-waiting').touch()
        for _ in range(800):
            if (root/'allow-resume').exists(): break
            time.sleep(.025)
        (root/'resume-complete').touch()'''))
    if args.opencode_error:
        (root/'opencode-error').touch()
    if args.stale_turn:
        import stale_turn
        stale_turn.configure(root)
    if args.stream_input:
        (root/'stream-input').touch()
        prefs=root/'config/codex-thread-studio/gnome.json'
        save(prefs,dict(json.loads(prefs.read_text()),maximized=True))
    if args.draft_visit:
        (root/'draft-visit').touch()
    if args.chat_visit or args.draft_visit:
        (root/'chat-visit').touch()
        prefs=root/'config/codex-thread-studio/gnome.json'
        save(prefs,dict(json.loads(prefs.read_text()),maximized=True))
        provider=root/'fake-codex.py'
        script=provider.read_text()
        hook="    elif method=='thread/items/list':"
        assert script.count(hook)==1
        provider.write_text(script.replace(hook,hook+'''
        if session=='target' and (root/'hold-refresh').exists():
            (root/'refreshing').touch()
            for _ in range(800):
                if not (root/'hold-refresh').exists(): break
                time.sleep(.025)
            SOURCES=json.loads((root/'raw-items.json').read_text())'''))
    if args.image_visit:
        args.session_workspace=True
        (root / 'image-visit').touch()
    if args.html_visit:
        args.session_workspace=True
        (root / 'html-visit').touch()
    if args.source_timing:
        args.session_workspace=True
        (root / 'source-timing').touch()
    if args.source_visit:
        args.session_workspace=True
        (root / 'source-visit').touch()
    if args.epub_visit:
        args.session_workspace=True
        (root / 'epub-visit').touch()
        epub = fixture.load('navigation_epub', REPO/'scripts/smoke-gnome-epub.py')
        epub.book(root/'project/handbook.epub', 'https://example.invalid')
        epub.book(root/'project/revised.epub', 'https://example.invalid', version=2)
    if args.pdf_visit:
        args.session_workspace=True
        (root / 'pdf-visit').touch()
        pdf = fixture.load('navigation_pdf', REPO/'scripts/smoke-gnome-pdf.py')
        pdf.document(root/'project/verification.pdf')
        pdf.document(root/'protocol/delivery.pdf', pages=4)
        pdf.document(root/'project/replacement.pdf', pages=2)
    if args.git_visit:
        args.session_workspace=True
        (root / 'git-visit').touch()
        fixture.seed_git(root)
    if args.tabular_visit:
        args.session_workspace=True
        (root / 'tabular-visit').touch()
    if args.favorites_visit:
        args.session_workspace=True
        (root / 'favorites-visit').touch()
        import session_workspace
        session_workspace.seed_favorites(root, bundle, outputs.runtime.fixture, TITLES)
    if args.outline_tree_zh:
        args.outline_tree = args.large_type = True
        (root/'outline-tree-zh').touch()
        prefs = root / 'config/codex-thread-studio/settings.json'
        save(prefs, dict(json.loads(prefs.read_text()), language='zh-CN'))
    if args.outline_tree:
        args.outline_visit = True
        (root / 'outline-tree').touch()
    if args.outline_visit:
        args.session_workspace=True
        (root / 'outline-visit').touch()
    if args.compact_find:
        args.chat_find = args.large_type = True
        (root/'compact-find').touch()
    if args.chat_find:
        args.session_workspace = True
        (root / 'chat-find').touch()
        provider = root / 'fake-codex.py'
        src = provider.read_text()
        hook = "    elif method=='thread/items/list':"
        assert src.count(hook) == 1
        provider.write_text(src.replace(hook, "    elif method=='thread/searchOccurrences':answer(identity,error='method not found')\n" + hook))
    if args.large_type and (args.chat_find or args.pdf_visit or args.outline_visit):
        prefs = root / 'config/codex-thread-studio/gnome.json'
        save(prefs, dict(json.loads(prefs.read_text()), theme='dark'))
    if args.link_visit:
        args.session_workspace = True
        (root/'link-visit').touch()
    if args.workspace_focus:
        args.session_workspace=True
        (root / 'workspace-focus').touch()
        if args.large_type:
            (root / 'sidebar-overflow').touch()
    if args.tree_visit:
        args.session_workspace=True
        (root / 'tree-visit').touch()
    if args.reader_actions:
        args.session_workspace=True
        (root / 'reader-actions').write_text(args.reader_actions)
        prefs = root / 'config/codex-thread-studio/gnome.json'
        save(prefs, dict(json.loads(prefs.read_text()), theme=args.reader_actions))
    if args.table_visit:
        args.session_workspace=True
        (root / 'table-visit').touch()
    if args.terminal_exit:
        args.session_workspace = True
        (root / 'terminal-exit').write_text(args.terminal_exit)
    if args.source_guard:
        args.session_workspace = True
        (root/'source-guard').touch()
        if args.source_guard == 'zh':
            (root/'source-guard-zh').touch()
            prefs = root / 'config/codex-thread-studio/gnome.json'
            save(prefs, dict(json.loads(prefs.read_text()), theme='dark'))
            settings = root / 'config/codex-thread-studio/settings.json'
            save(settings, dict(json.loads(settings.read_text()), language='zh-CN'))
    if args.replace_opening:
        args.session_workspace = True
        (root/'replace-opening').touch()
        large = fixture.load('large_opening', REPO/'scripts/smoke-gnome-release-large.py')
        large.generate(root/'project/pending.md')
    if args.type_profile:
        args.session_workspace = True
        (root/'type-profile').write_text(args.type_profile)
        if args.type_profile == 'zh':
            (root/'type-zh').touch()
        import session_workspace
        session_workspace.prepare_weights(root, args.type_profile)
    if args.session_workspace:
        (root / 'session-workspace').touch()
    if args.session_workspace or args.sdk_reader:
        prefs = root / 'config/codex-thread-studio/gnome.json'
        save(prefs, dict(json.loads(prefs.read_text()), maximized=True))
    if args.large_type:
        settings=root/'config/codex-thread-studio/settings.json'
        raw=json.loads(settings.read_text())
        raw['typography']=dict(uiFontFamily='DejaVu Sans',uiFontSize=20,uiFontWeight=400,
            contentFontFamily='DejaVu Sans',contentFontSize=24,contentFontWeight=400,
            workspaceFontFamily='DejaVu Sans',workspaceFontSize=20,
            codeFontFamily='monospace',codeFontSize=20,codeFontWeight=400,highContrast=args.compact_find or args.outline_tree_zh or args.source_guard == 'zh')
        save(settings,raw)
    env=dict(os.environ,HOME=str(root/'home'),CODEX_HOME=str(root/'codex'),CODEX_THREAD_STUDIO_CODEX_BIN=str(root/'fake-codex.py'),CODEX_THREAD_STUDIO_OPENCODE_BIN=str(root/'fake-opencode.py'),CODEX_THREAD_STUDIO_BACKENDS_CONFIG=str(root/'config/codex-thread-studio/backends.json'),XDG_CONFIG_HOME=str(root/'config'),XDG_DATA_HOME=str(root/'data'),XDG_CACHE_HOME=str(root/'cache'),READER_CACHE_DIR=str(root/'reader-cache'),GDK_BACKEND='wayland',GTK_A11Y='atspi',GTK_USE_PORTAL='1',GIO_USE_VFS='local',GIO_USE_VOLUME_MONITOR='unix')
    if args.session_workspace:
        shell = root / 'private-shell'
        shell.write_text('#!/bin/sh\nprintf "%s" "$$" > "$HOME/${PWD##*/}.pid"\nexec /bin/sh\n')
        shell.chmod(0o700)
        env.update(SHELL=str(shell), ENV='', BASH_ENV='', HISTFILE='/dev/null', PS1='project $ ')
    for key in list(env):
        if key.startswith('STUDIO_GNOME_SMOKE_') or key in ('CODEX_THREAD_STUDIO_GATEWAY_BIN','AT_SPI_BUS_ADDRESS','STUDIO_OWNED_MUTTER_INPUT'):env.pop(key)
    print('Review root:',root,flush=True)
    with fixture.isolated_environment(env,headless=True) as private:
        if args.chat_find or args.pdf_visit or args.outline_visit or (args.cold_open and args.large_type):
            private.pop('DCONF_PROFILE', None)
            private['GSETTINGS_BACKEND'] = 'dconf'
        try:
            if args.sdk_reader and args.sdk_document:
                if not args.sdk_document.is_file() or args.sdk_document.stat().st_size > 64 * 1024**2:
                    parser.error('Expected a regular Markdown file up to 64 MiB')
                shutil.copyfile(args.sdk_document, root/'project/large.md')
            subprocess.run(['dbus-run-session','--',sys.executable,str(Path(__file__).resolve()),str(bundle),'--output',str(base),'--inner',str(root)],env=private,cwd=root,check=True,timeout=240)
        finally:
            if args.sdk_reader and args.sdk_document:
                (root/'project/large.md').unlink(missing_ok=True)
if __name__=='__main__':main()
