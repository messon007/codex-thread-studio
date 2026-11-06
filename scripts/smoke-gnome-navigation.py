#!/usr/bin/env python3
"""Loaded-workset contract through the actual release GTK UI on private Wayland.

No application hooks, production profile, model turns or network providers.
Retains screenshots for coordinator review; does not claim overall UX acceptance.
"""
import argparse
import ast
import importlib.util
import json
import os
from pathlib import Path
import resource
import shutil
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
outputs = fixture.load('navigation_outputs', REPO/'scripts/smoke-gnome-outputs.py')
TITLES = {'target':'DCDC 控制逻辑与需求追踪 · 评审和实现验证', 'other':'构建与集成 · 保留独立草稿', 'cold':'未打开的会话 · 后台完成', 'long':'这是一个很长的中文会话标题用于验证状态和置顶图标不会挤掉标题', 'a':'协议兼容性检查', 'b':'发布与安装验证', 'c':'Markdown 阅读器性能'}

def save(path, value):
    path.write_text(json.dumps(value, ensure_ascii=False, indent=2)+'\n')

def prepare(root):
    outputs.runtime.create_profile(root)
    (root/'home/Pictures').mkdir(parents=True)
    (root/'config/user-dirs.dirs').write_text('XDG_PICTURES_DIR="$HOME/Pictures"\n')
    prefs = root/'config/codex-thread-studio/settings.json'
    value=json.loads(prefs.read_text());value.update(language='en-US')
    save(prefs,value)
    save(prefs.parent/'gnome.json',dict(selectedBackend='codex',selectedSession='target',windowWidth=1280,windowHeight=850))
    items=[]
    for i in range(8):
        items.extend([dict(id=f't{i}-user',type='userMessage',content=[dict(type='text',text=f'第 {i+1} 轮：检查这个项目的实现，并保留准确的来源。')]),dict(id=f't{i}-answer',type='agentMessage',text=f'### 第 {i+1} 轮检查结果\n\n复用现有 Rust 服务，保留工作区隔离与会话生命周期。\n\n| 检查项 | 结果 |\n|---|---|\n| 来源映射 | 通过 |\n| 主线程响应 | 待测量 |\n\n```rust\nlet backend = "codex";\n```')])
    items.insert(-1,dict(id='t7-tool',type='commandExecution',command='cargo test --locked',aggregatedOutput='One fixture failed: expected idle, observed running.',status='failed',exitCode=1))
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
    codex=codex[:start]+"    elif method=='thread/list':answer(identity,{'data':[summary(key) for key in TITLES],'nextCursor':None})\n    elif method=='thread/unsubscribe':answer(identity,{'status':'unsubscribed'})\n"+codex[end:]
    codex=codex.replace("'turnId':'output-turn','item':item", "'turnId':item['id'].split('-')[0],'item':item")
    for name,code in [('fake-codex.py',codex),('fake-opencode.py',opencode)]:
        ast.parse(code);p=root/name;p.write_text(code);p.chmod(0o700)
    for directory in ('protocol','release','reader'):(root/directory).mkdir()

def inspect(root,bundle):
    from gi.repository import GLib
    report=dict(ok=False,assertions=[],screenshots=[],artifacts=str(root),scope='actual GTK controls and model-position selection: primary scopes, sections, counts, drafts and workset; physical pointer and ordinary keyboard row navigation are not established')
    def check(name,value):
        report['assertions'].append(dict(name=name,passed=bool(value)));save(root/'navigation.json',report)
        if not value:raise AssertionError(name)
    with fixture.owned_gnome_shell(root,monitors=('1600x1000',)) as (_,owned):
        def keys(values):
            for key in values:owned.call('NotifyKeyboardKeysym',GLib.Variant('(ub)',(key,True)))
            time.sleep(.06)
            for key in reversed(values):owned.call('NotifyKeyboardKeysym',GLib.Variant('(ub)',(key,False)))
        def run(restarted=False):
            with (root/('restart.log' if restarted else 'app.log')).open('w') as log:
                child=subprocess.Popen([str(bundle/'codex-thread-studio-gnome')],cwd=root,env=dict(os.environ),stdout=log,stderr=log)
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
                def composer():
                    return client.wait('composer',lambda:client.find(lambda n:n.get_name().startswith('Write a message.') and n.get_role_name()=='text' and client.showing(n)))
                def select(title):
                    label=client.wait('session row '+title,lambda:visible(title,'label'))
                    row=label
                    while row.get_role_name()!='list item':row=row.get_parent()
                    parent=row.get_parent()
                    # The GTK selection interface uses model positions. Section
                    # headers are accessible siblings but are not model rows.
                    index=sum(parent.get_child_at_index(i).get_role_name()=='list item' for i in range(row.get_index_in_parent()))
                    assert client.api.Selection.select_child(parent.get_selection_iface(),index)
                def shot(name):
                    time.sleep(.4);before=set((root/'home').rglob('*.png'));keys([0xffe9,0xff61])
                    found=client.wait('screenshot',lambda:next((p for p in (root/'home').rglob('*.png') if p not in before and p.stat().st_size>24),None))
                    path=root/(name+'.png');shutil.copy2(found,path);report['screenshots'].append(str(path));save(root/'navigation.json',report)
                    save(root/(name+'-tree.json'),client.describe())
                def loaded_requests():
                    return {r.get('params',{}).get('threadId') for r in outputs.runtime.requests(root) if r.get('method') in ('thread/resume','thread/items/list')}
                try:
                    client.wait('connected idle session',lambda:visible('Connected','label'),seconds=40)
                    client.wait('catalog titles',lambda:TITLES['other'] in title_rows())
                    owned.focus_only_window()
                    time.sleep(.3)
                    if not restarted:
                        client.wait('catalog counts',lambda:counts()==[7,0,1])
                        check('primary counts reflect visible catalog and loaded membership',True)
                        client.wait('project headers',lambda:{'project','protocol'}.issubset(section_labels()))
                        check('project headings are real non-session sections',True)
                        draft='Keep this draft while filtering sessions.'
                        client.edit(composer(),draft)
                        shot('all-project-sections')
                        choose_scope('All',3)
                        client.wait('empty active list',lambda:not title_rows())
                        check('scope changes preserve counts and draft',counts()==[7,0,1] and client.contents(composer())==draft)
                        choose_scope('Active',0)
                        client.wait('all restored',lambda:TITLES['other'] in title_rows())
                        search=client.wait('session search',lambda:visible('Search sessions or paths','entry'))
                        client.edit(search,'protocol')
                        client.wait('search-restricted rows, counts and sections',lambda:counts()==[2,0,0] and title_rows()=={TITLES['other'],TITLES['a']} and 'protocol' in section_labels())
                        check('search restricts counts and sections',True)
                        client.edit(search,'')
                        client.wait('cleared search counts',lambda:counts()==[7,0,1])
                        client.click('Pin selected session')
                        client.wait('pinned section',lambda:'Pinned' in section_labels())
                        choose_scope('All',1)
                        client.wait('pinned only',lambda:title_rows()=={TITLES['target']})
                        check('secondary pinned view preserves catalog counts',counts()==[7,0,1])
                        choose_scope('Pinned sessions',0)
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
                    check('long title remains literal',TITLES['long'] in title_rows())
                    choose_scope('All sessions',4)
                    client.wait('cold unread excluded',lambda:title_rows()=={TITLES['target']})
                    check('background completion alone does not load a session',loaded_requests()=={'target'})
                    choose_scope('Attention',0)
                    select(TITLES['other'])
                    client.wait('other history loaded',lambda:'other' in loaded_requests() and visible('Connected','label'))
                    choose_scope('All sessions',4)
                    client.wait('both loaded rows retained',lambda:title_rows()=={TITLES['target'],TITLES['other']})
                    client.wait('flat loaded workset counts',lambda:counts()==[7,0,2] and not section_labels())
                    check('selection keeps previously loaded idle session',True)
                    before=sum(r.get('method')=='thread/resume' and r.get('params',{}).get('threadId')=='target' for r in outputs.runtime.requests(root))
                    select(TITLES['target'])
                    client.wait('selected target',lambda:sum(r.get('method')=='thread/resume' and r.get('params',{}).get('threadId')=='target' for r in outputs.runtime.requests(root))>before and visible('Connected','label'))
                    check('returning to original session restores its draft',client.contents(composer())==draft)
                    client.click('Main menu');client.click('Release session to CLI')
                    client.wait('release removes source',lambda:title_rows()=={TITLES['other']})
                    check('confirmed release removes only source from Attention',True)
                    before=sum(r.get('method')=='thread/resume' and r.get('params',{}).get('threadId')=='other' for r in outputs.runtime.requests(root))
                    select(TITLES['other'])
                    client.wait('other selected for restart',lambda:sum(r.get('method')=='thread/resume' and r.get('params',{}).get('threadId')=='other' for r in outputs.runtime.requests(root))>before and visible('Connected','label'))
                    shot('attention-after-release')
                    check('no model turn started',not outputs.runtime.starts(root))
                except BaseException:
                    save(root/'failed-tree.json',client.describe());raise
                finally:
                    if child.poll() is None:
                        keys([0xffe9,0xffc1])
                        try:child.wait(timeout=15)
                        except subprocess.TimeoutExpired:
                            child.terminate();child.wait(timeout=10)
        run();run(restarted=True)
    report['ok']=True;save(root/'navigation.json',report);print(json.dumps(report),flush=True)

def main():
    parser=argparse.ArgumentParser(description=__doc__);parser.add_argument('bundle',type=Path);parser.add_argument('--output',type=Path,default=Path('/tmp/studio-native-quality'));parser.add_argument('--inner',type=Path,help=argparse.SUPPRESS);args=parser.parse_args()
    resource.setrlimit(resource.RLIMIT_CORE,(0,0))
    bundle=args.bundle.resolve();base=args.output.resolve();base.mkdir(parents=True,exist_ok=True)
    if args.inner:return inspect(args.inner.resolve(),bundle)
    root=Path(tempfile.mkdtemp(prefix='navigation-workset-',dir=base));prepare(root)
    env=dict(os.environ,HOME=str(root/'home'),CODEX_HOME=str(root/'codex'),CODEX_THREAD_STUDIO_CODEX_BIN=str(root/'fake-codex.py'),CODEX_THREAD_STUDIO_OPENCODE_BIN=str(root/'fake-opencode.py'),CODEX_THREAD_STUDIO_BACKENDS_CONFIG=str(root/'config/codex-thread-studio/backends.json'),XDG_CONFIG_HOME=str(root/'config'),XDG_DATA_HOME=str(root/'data'),XDG_CACHE_HOME=str(root/'cache'),READER_CACHE_DIR=str(root/'reader-cache'),GDK_BACKEND='wayland',GTK_A11Y='atspi',GTK_USE_PORTAL='1',GIO_USE_VFS='local',GIO_USE_VOLUME_MONITOR='unix')
    for key in list(env):
        if key.startswith('STUDIO_GNOME_SMOKE_') or key in ('CODEX_THREAD_STUDIO_GATEWAY_BIN','AT_SPI_BUS_ADDRESS','STUDIO_OWNED_MUTTER_INPUT'):env.pop(key)
    print('Review root:',root,flush=True)
    with fixture.isolated_environment(env,headless=True) as private:
        subprocess.run(['dbus-run-session','--',sys.executable,str(Path(__file__).resolve()),str(bundle),'--output',str(base),'--inner',str(root)],env=private,cwd=root,check=True,timeout=240)
if __name__=='__main__':main()
