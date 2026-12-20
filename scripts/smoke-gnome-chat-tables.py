#!/usr/bin/env python3
"""Actual GTK chat table paging and code layout checks in an owned Wayland session."""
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
sys.dont_write_bytecode=True
REPO=Path(__file__).resolve().parents[1]
spec=importlib.util.spec_from_file_location('table_navigation',REPO/'scripts/smoke-gnome-navigation.py')
nav=importlib.util.module_from_spec(spec);spec.loader.exec_module(nav)
Client=nav.Client

CODE = '    let answer = "中文 🦀";'
WRAPPED = '    // ' + 'alpha beta gamma 中文 ' * 8 + 'done'
MULTI = '\n' + WRAPPED + '\n\n    return answer;\n'

LONG = '\n'.join(f'let value_{i} = {i};' for i in range(100))

def prepare(root):
    nav.prepare(root)
    small='## Small table\n\nBoth rows must be readable without an inner vertical scroll.\n\n| Name | Result |\n|---|---|\n| First row | Short cell |\n| Last row | A deliberately longer sentence that wraps at narrower widths and remains fully visible. 中文内容也必须完整显示。 |\n\nAfter small table.'
    small += f'\n\n```rust\n{CODE}\n```\n\n```rust\n{MULTI}\n```'
    large='## Paged table\n\n| Name | Result |\n|---|---|\n'+''.join(f'| row-{i:02d} | Result {i} |\n' for i in range(1,52))+'\nAfter paged table.'
    (root/'project/layout.md').write_text('# Adjacent document\n\nResize the conversation without losing table content.\n')
    nav.save(root/'raw-items.json',[dict(id='t0-answer',type='agentMessage',text=small)])
    nav.save(root/'other-items.json',[dict(id='t1-answer',type='agentMessage',text=large)])
    nav.save(root/'long-code.json', [dict(id='t2-answer', type='agentMessage',
             text=f'```rust\n{LONG}\n```')])
    p = root/'fake-codex.py'
    s = p.read_text().replace("def output_turn(identity):",
                              "OTHER=json.loads((root/'other-items.json').read_text())\n"
                              "LONG=json.loads((root/'long-code.json').read_text())\n"
                              "def output_turn(identity):")
    for key in ('identity', 'session'):
        source = f"SOURCES if {key}=='target' else []"
        assert s.count(source) == 1
        s = s.replace(source, f"SOURCES if {key}=='target' else LONG if {key}=='a' else OTHER")
    ast.parse(s);p.write_text(s)

def inspect(root,bundle):
    from gi.repository import GLib
    result=dict(ok=False,checks=[],captures=[],artifacts=str(root))
    def check(name,value,details=None):
        result['checks'].append(dict(name=name,passed=bool(value),details=details));nav.save(root/'tables.json',result)
        if not value:raise AssertionError((name,details))
    with nav.fixture.owned_gnome_shell(root,monitors=('1600x1000',)) as (_,owned):
        owned.enable_clipboard_reader()
        def keys(values):
            for key in values:owned.call('NotifyKeyboardKeysym',GLib.Variant('(ub)',(key,True)))
            time.sleep(.07)
            for key in reversed(values):owned.call('NotifyKeyboardKeysym',GLib.Variant('(ub)',(key,False)))
        with (root/'app.log').open('w') as log:
            child=subprocess.Popen([str(bundle/'codex-thread-studio-gnome')],cwd=root,env=dict(os.environ),stdout=log,stderr=log)
            client=Client(child)
            def node(name,role=None):return client.find(lambda n:client.showing(n) and n.get_name()==name and (role is None or n.get_role_name()==role))
            def bounds(n):
                n.clear_cache();b=n.get_component_iface().get_extents(client.api.CoordType.WINDOW)
                return dict(x=b.x,y=b.y,width=b.width,height=b.height)
            def ancestor(n,role):
                for _ in range(20):
                    n=n.get_parent()
                    if n is None:break
                    if n.get_role_name()==role:return n
                raise AssertionError('Missing ancestor '+role)
            def shot(name):
                time.sleep(.4);before=set((root/'home').rglob('*.png'));keys([0xffe9,0xff61])
                p=client.wait('screenshot',lambda:next((p for p in (root/'home').rglob('*.png') if p not in before and p.stat().st_size>24),None))
                dest=root/(name+'.png');shutil.copy2(p,dest);result['captures'].append(str(dest));nav.save(root/'tables.json',result)
            def code_view(expected):
                return client.find(lambda n: client.showing(n) and n.get_role_name() == 'text'
                                   and expected.strip() in (client.contents(n) or ''))
            def code_metrics(expected):
                view = code_view(expected)
                if view is None:
                    return None
                text = client.contents(view)
                viewport = bounds(ancestor(view, 'scroll pane'))
                def extent(offset):
                    box = client.api.Text.get_character_extents(
                        view.get_text_iface(), offset, client.api.CoordType.WINDOW)
                    return dict(x=box.x, y=box.y, height=box.height)
                return dict(text=text, viewport=viewport, first=extent(0),
                            last=extent(len(expected.rstrip())-1))
            def check_code(stage):
                for expected in (CODE, MULTI):
                    metrics = client.wait('source view', lambda: code_metrics(expected))
                    viewport = metrics['viewport']
                    top = viewport['y']
                    bottom = top + viewport['height']
                    last = metrics['last']
                    check(stage + ' shows only logical code lines', metrics['text'] == expected, metrics)
                    check(stage + ' shows the entire short code block',
                          metrics['first']['y'] >= top and last['height'] > 0
                          and last['y'] + last['height'] <= bottom + 1, metrics)
                return metrics['viewport']['height']
            def small_metrics():
                first=node('First row','label');last=node('Last row','label')
                if not first or not last:return None
                viewport=bounds(ancestor(last,'scroll pane'));a=bounds(first);b=bounds(last)
                longer=client.find(lambda n:client.showing(n) and n.get_role_name()=='label' and n.get_name().startswith('A deliberately longer sentence'))
                if not longer:return None
                c=bounds(longer)
                if not all(v['height']>0 and v['y']>=viewport['y'] and v['y']+v['height']<=viewport['y']+viewport['height']+1 for v in (a,b,c)):return None
                first_cell=bounds(ancestor(first,'table cell'));last_cell=bounds(ancestor(longer,'table cell'))
                metrics=dict(viewport=viewport,first=a,last=b,wrapped=c,columns=[first_cell,last_cell])
                if last_cell['height']>c['height']+40 or c['x']+c['width']>last_cell['x']+last_cell['width']+1:
                    nav.save(root/'pending-reflow.json',metrics)
                    return None
                return metrics
            try:
                client.wait('connected',lambda:node('Connected','label'),seconds=40)
                owned.focus_only_window();time.sleep(.3)
                normal=client.wait('both small rows entirely inside table viewport',small_metrics)
                check('normal window renders all small-table cells',True,normal)
                check('untouched columns fill available width',sum(c['width'] for c in normal['columns'])>=normal['viewport']['width']-24,normal)
                shot('small-normal')
                normal_code = check_code('normal')
                client.click('Copy code')
                client.wait('exact code clipboard', lambda: owned.clipboard_text() == CODE + '\n')
                check('Copy code retains indentation and final newline', True)
                keys([0xffeb,0xff52]);time.sleep(.5)
                wide=client.wait('wide small table visible',small_metrics)
                check('maximized columns fill the bounded reading width',sum(c['width'] for c in wide['columns'])>=wide['viewport']['width']-24,wide)
                shot('small-wide')
                keys([0xffeb,0xff54]);time.sleep(.5)
                client.wait('restore small table',small_metrics)
                subprocess.run([str(bundle/'codex-thread-studio-gnome'),str(root/'project/layout.md')],check=True,timeout=15,capture_output=True)
                client.wait('adjacent document',lambda:node('Close document','button'))
                narrow=client.wait('narrow conversation reflows without clipping or stale row height',lambda:(m if (m:=small_metrics()) and m['viewport']['width']<normal['viewport']['width'] else None))
                check('table remeasures wrapped height in split view',True,narrow)
                shot('small-split')
                split_code = check_code('split')
                check('wrapped block grows after split', split_code > normal_code, [normal_code, split_code])
                client.click('Close document');client.wait('document closed',lambda:not node('Close document','button'))
                client.wait('table restored after split',small_metrics)
                client.wait('wrapped code shrinks after closing the document',
                            lambda: (m := code_metrics(MULTI)) and m['viewport']['height'] == normal_code)
                # Single-click row selection, same path as ordinary navigation.
                def select_session(key):
                    label = client.wait('fixture session', lambda: node(nav.TITLES[key], 'label'))
                    row = ancestor(label, 'list item')
                    parent = row.get_parent()
                    # GTK's selection position counts model rows, not section headers.
                    index = sum(parent.get_child_at_index(i).get_role_name() == 'list item'
                                for i in range(row.get_index_in_parent()))
                    assert client.api.Selection.select_child(parent.get_selection_iface(), index)
                select_session('a')
                client.wait('long code block', lambda: code_metrics(LONG))
                shot('long-code')
                metrics = code_metrics(LONG)
                check('long code viewport is capped', metrics['viewport']['height'] == 340,
                      metrics['viewport'])
                client.click('Copy code')
                client.wait('complete long code copy', lambda: owned.clipboard_text() == LONG + '\n')
                # Focus through the real Tab chain and scroll inside the code,
                # leaving the following message actions in the same position.
                source = code_view(LONG)
                for _ in range(80):
                    source.clear_cache()
                    if source.get_state_set().contains(client.api.StateType.FOCUSED):
                        break
                    keys([0xff09])
                else:
                    raise AssertionError('Code view is not accessible with Tab')
                keys([0xffe3, 0xff57])
                def last_visible():
                    m = code_metrics(LONG)
                    if not m:
                        return None
                    v, end = m['viewport'], m['last']
                    if end['height'] > 0 and v['y'] <= end['y'] <= v['y'] + v['height'] - end['height'] + 1:
                        return m
                end = client.wait('Ctrl+End inside the code block', last_visible)
                check('long code scroll stays local', end['viewport'] == metrics['viewport'],
                      dict(viewport=end['viewport'], last=end['last']))
                shot('long-end')
                select_session('other')
                next_button=client.wait('first table page',lambda:node('Next table page','button') and client.sensitive(node('Next table page','button')) and node('1–50 of 51 rows','label'))
                next_button=node('Next table page','button');time.sleep(.3)
                before=bounds(next_button)
                marker=client.wait('after-page marker',lambda:node('After paged table.','label'))
                marker_before=bounds(marker)
                shot('page-first')
                client.click('Next table page')
                client.wait('last page',lambda:node('51 of 51 rows','label') and node('row-51','label'))
                time.sleep(.4);after=bounds(node('Next table page','button'));marker_after=bounds(node('After paged table.','label'))
                check('last page retains toolbar and following-content position',all(abs(before[k]-after[k])<=1 for k in ('x','y')) and abs(marker_before['y']-marker_after['y'])<=1,dict(before=before,after=after,markerBefore=marker_before,markerAfter=marker_after))
                last=node('row-51','label');v=bounds(ancestor(last,'scroll pane'));b=bounds(last)
                check('last page row fully visible',b['y']>=v['y'] and b['y']+b['height']<=v['y']+v['height']+1,dict(row=b,viewport=v))
                shot('page-last')
                client.click('Previous table page');client.wait('first page restored',lambda:node('1–50 of 51 rows','label'))
                time.sleep(.3)
                check('previous page retains toolbar position',all(abs(bounds(node('Next table page','button'))[k]-before[k])<=1 for k in ('x','y')))
                check('no model turns started',not nav.outputs.runtime.starts(root))
                result['ok']=True;nav.save(root/'tables.json',result);print(json.dumps(result),flush=True)
            except BaseException:
                nav.save(root/'failed-tree.json',client.describe());shot('failure');raise
            finally:
                if child.poll() is None:
                    keys([0xffe9,0xffc1])
                    try:child.wait(timeout=15)
                    except subprocess.TimeoutExpired:child.terminate();child.wait(timeout=10)

def main():
    parser=argparse.ArgumentParser(description=__doc__);parser.add_argument('bundle',type=Path);parser.add_argument('--output',type=Path,default=Path(tempfile.gettempdir()));parser.add_argument('--inner',type=Path,help=argparse.SUPPRESS);args=parser.parse_args()
    resource.setrlimit(resource.RLIMIT_CORE,(0,0));base=args.output.resolve();base.mkdir(parents=True,exist_ok=True);bundle=args.bundle.resolve()
    if args.inner:return inspect(args.inner.resolve(),bundle)
    root=Path(tempfile.mkdtemp(prefix='chat-tables-',dir=base));prepare(root)
    env=dict(os.environ,HOME=str(root/'home'),CODEX_HOME=str(root/'codex'),CODEX_THREAD_STUDIO_CODEX_BIN=str(root/'fake-codex.py'),CODEX_THREAD_STUDIO_OPENCODE_BIN=str(root/'fake-opencode.py'),CODEX_THREAD_STUDIO_BACKENDS_CONFIG=str(root/'config/codex-thread-studio/backends.json'),XDG_CONFIG_HOME=str(root/'config'),XDG_DATA_HOME=str(root/'data'),XDG_CACHE_HOME=str(root/'cache'),READER_CACHE_DIR=str(root/'reader-cache'),GDK_BACKEND='wayland',GTK_A11Y='atspi',GTK_USE_PORTAL='1',GIO_USE_VFS='local',GIO_USE_VOLUME_MONITOR='unix')
    for key in list(env):
        if key.startswith('STUDIO_GNOME_SMOKE_') or key in ('CODEX_THREAD_STUDIO_GATEWAY_BIN','AT_SPI_BUS_ADDRESS','STUDIO_OWNED_MUTTER_INPUT'):env.pop(key)
    print('Review root:',root,flush=True)
    with nav.fixture.isolated_environment(env,headless=True) as private:
        subprocess.run(['dbus-run-session','--',sys.executable,str(Path(__file__).resolve()),str(bundle),'--output',str(base),'--inner',str(root)],env=private,cwd=root,check=True,timeout=160)
if __name__=='__main__':main()
