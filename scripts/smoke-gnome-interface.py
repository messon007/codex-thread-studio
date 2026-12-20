#!/usr/bin/env python3
"""Native interface regression checks plus screenshots for human visual review.

Usage: python3 scripts/smoke-gnome-interface.py BUNDLE --output /tmp/studio-native-qa --phase after
Requires GNOME Shell, python3-gi/AT-SPI and the packaged native executable with
its sibling gateway. Uses the existing owned headless Wayland session, private
provider/profile helpers and real native input/accessibility; no application
hooks, host profiles or external models. Turn-order prompts go only to the
private test provider. All screenshots,
clipboard samples and reports contain only private generated fixture data.

The browser-address and browser-address-zh phases check unsent text and selection across tabs.
The browser-find and browser-find-zh phases use a local page to check keyboard search.
The browser phase checks Downloads, Escape, Hide, Back and draft retention.
It exercises workspace counts, browser visibility, archive filtering, read-only
selection, paginated return and recovery.
The archives-large phase repeats the archive checks in dark high contrast with
larger text and a smaller virtual monitor. Both phases require PipeWire,
WirePlumber and GStreamer with the pipewiresrc and pngenc plugins.
The archives-pages phase verifies incomplete, cyclic and recovered page chains.
The templates and templates-zh phases verify localized comment settings.
The files and files-zh phases check tree navigation and a disposable terminal.
The git and git-zh phases compare working, staged and historical diffs.
The map and map-zh phases verify the task tree, keyboard dismissal, current
topic, completion and undo using private English and Chinese profiles.
The archives-mixed phase returns from a Codex archive to an OpenCode draft.
The visits and visits-zh phases verify link navigation and visible text after
reload in English/light and Chinese/dark respectively, recording visits.json.
The long-cell phase checks full cell copy with the shared GTK SDK fixture.
The composer-keys and composer-keys-zh phases exercise keyboard delivery to a private fake.
The turn-order phase checks late events and interruption across two live turns.
The mode-menu and mode-menu-zh phases check a narrow reader header,
keyboard activation, toggle states, and preservation of unsaved edits.
The charts and charts-zh phases check Markdown and CSV, dropdowns, and clipboard.
They also require the PipeWire screen capture dependencies above.
The cell-search and cell-search-zh phases check visible long-cell search hits.
The cell-break phases follow a split match through text and math pages.
The reader-drag phases move rich text into a draft. reader-drag-error tests
Send to a local fake provider and reader-drag-error-zh tests Copy error.
reader-drag-table starts in the left margin and compares all 70 rows.
These phases capture the private monitor through PipeWire.
The formulas phase adds two formula captures to the twenty PNGs for conversation and document views at two sizes, table
paging, selection, comment editing and dark mode, with geometry and selection JSON.
The final interface.json reports checksPassed, not overall UI acceptance: PNGs
still require visual review. --output defaults to STUDIO_NATIVE_QA_DIR or the
system temporary directory; every run creates a fresh private subdirectory.
"""
import argparse
import importlib.util
import json
import os
import re
import resource
import sqlite3
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile
import time

sys.dont_write_bytecode = True
REPO = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(REPO / 'scripts/test-support'))
from private_wayland import isolated_environment, owned_gnome_shell
from native_accessibility import Client

def load(name, path):
    spec = importlib.util.spec_from_file_location(name, path)
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module

def phase_name(value):
    if not re.fullmatch(r'[A-Za-z0-9][A-Za-z0-9_-]{0,31}', value):
        raise argparse.ArgumentTypeError('phase must be 1–32 ASCII letters, digits, underscores or hyphens, starting with a letter or digit')
    return value


LINK = 'notes/%E4%B8%AD%E6%96%87.md?mode=review&part=2#result'
REVIEW_SOURCE = f"""# Project review

This document should be comfortable to read beside a conversation.

[Review notes](review.md#details) · [Verification report]({LINK})

~~~SvG
<svg xmlns="http://www.w3.org/2000/svg" width="420" height="74" viewBox="0 0 420 74">
  <rect width="420" height="74" rx="10" fill="#ecf6f5"/>
  <path d="M76 28H346" stroke="#49978d" stroke-width="2"/>
  <g fill="#16796c"><circle cx="76" cy="28" r="7"/><circle cx="210" cy="28" r="7"/><circle cx="346" cy="28" r="7"/></g>
  <g fill="#164a45" font-size="14" text-anchor="middle">
    <text x="76" y="56">Read</text><text x="210" y="56">Review</text><text x="346" y="56">Verify</text>
  </g>
</svg>
~~~

## Tasks

| Task | Status |
|---|---|
| Session navigation | Review |
| Conversation layout | Review |
| Document reading | Review |

## Details

Readable content, consistent controls and clear focus matter.
"""


def click_window_rect(client, controls, rect, button, *, hover_only=False, monitor=(1600,1000)):
    # The private GNOME Shell has one maximized window below its top bar.
    frame = client.find(lambda n: n.get_role_name() == 'frame' and client.showing(n))
    bounds = frame.get_component_iface().get_extents(client.api.CoordType.WINDOW)
    width,height=monitor
    assert bounds.width == width and height-100 < bounds.height <= height
    assert rect.width > 0 and rect.height > 0
    pointer = [rect.x + rect.width / 2, height - bounds.height + rect.y + rect.height / 2]
    assert 0 <= pointer[0] < width and 0 <= pointer[1] < height
    # Approach from the lower right to avoid GNOME Shell's overview hot corner.
    for delta in [(10000., 10000.), (pointer[0] - (width-1.), pointer[1] - (height-1.))]:
        controls.call('NotifyPointerMotionRelative', controls.GLib.Variant('(dd)', delta))
        time.sleep(.12)
    if hover_only:
        return pointer
    for state in [True, False]:
        controls.call('NotifyPointerButton', controls.GLib.Variant('(ib)', (button, state)))
        time.sleep(.08)
    return pointer


def capture_popover(root, shell, output):
    """One screen frame on the test compositor. Alt+Print omits the popup surface."""
    from private_displays import OwnedDisplays
    display = OwnedDisplays(root, shell)
    Gio, GLib = display.Gio, display.GLib
    monitors = display.state()[1]
    assert len(monitors) == 1
    service = 'org.gnome.Mutter.ScreenCast'
    def call(path, suffix, method, args=None):
        display._verify_owner()
        return display.bus.call_sync(display.target, path, service + suffix, method, args, None,
                                     Gio.DBusCallFlags.NONE, 5000, None).unpack()

    session, = call('/org/gnome/Mutter/ScreenCast', '', 'CreateSession', GLib.Variant('(a{sv})', ({},)))
    try:
        stream, = call(session, '.Session', 'RecordMonitor',
                       GLib.Variant('(sa{sv})', (monitors[0][0][0], {})))
        ids = []
        sub = display.bus.signal_subscribe(display.target, service+'.Stream', 'PipeWireStreamAdded',
            stream, None, Gio.DBusSignalFlags.NONE, lambda *args: ids.append(args[5].unpack()[0]))
        try:
            call(session, '.Session', 'Start')
            deadline = time.monotonic()+6
            while not ids and time.monotonic()<deadline:
                GLib.MainContext.default().iteration(False)
                time.sleep(.01)
            assert ids, 'No screen stream on owned compositor'
            subprocess.run(['gst-launch-1.0', '-q', 'pipewiresrc', 'path='+str(ids[0]),
                            'num-buffers=1', '!', 'videoconvert', '!', 'pngenc', '!', 'filesink',
                            'location='+str(output)], check=True, timeout=12)
        finally:
            display.bus.signal_unsubscribe(sub)
    finally:
        call(session, '.Session', 'Stop')


ARCHIVE_PROVIDER = r"""    elif method=='thread/list':
        if params.get('archived'):
            if (root/'page-check').exists():
                if (root/'delay-archive').exists():
                    def delayed(reply_id):
                        for _ in range(200):
                            if (root/'release-archive').exists():
                                answer(reply_id,{'data':[summary('late')],'nextCursor':'stale'})
                                (root/'late-complete').touch()
                                return
                            time.sleep(.05)
                    (root/'late-start').touch()
                    threading.Thread(target=delayed,args=(identity,),daemon=True).start()
                    continue
                cursor=params.get('cursor')
                names={None:'first', 'page-b':'second', 'page-c':'last'}
                following={None:'page-b','page-b':'page-c','page-c':'page-b'}
                if (root/'page-fixed').exists():
                    following['page-c']=None
                # A repeated row and a hidden root must not inflate the total.
                answer(identity,{'data':[summary(names[cursor]),summary('first'),summary('hidden')],
                                 'nextCursor':following[cursor]})
                continue
            if not (root/'viewed-archive').exists():
                (root/'viewed-archive').touch()
                answer(identity,error='Temporary catalog failure')
                continue
            records=[] if (root/'unarchived').exists() else [{**summary('archived-review'),'name':'Release readiness review (earlier title)'},summary('other-note'),summary('hidden')]
            answer(identity,{'data':records,'nextCursor':None})
        elif (root/'viewed-archive').exists() and not params.get('cursor'):
            answer(identity,{'data':[summary('recent')],'nextCursor':'normal-second-page'})
        else:
            answer(identity,{'data':[summary('target'),summary('router')],'nextCursor':None})
    elif method=='thread/unarchive':
        assert session=='archived-review'
        (root/'unarchived').touch()
        answer(identity,{'thread':summary(session)})
"""


def workspace_item(client,name):
    return client.find(lambda n:n.get_role_name()=='menu item' and client.showing(n) and n.get_name()==name)


def workspace_badge(client,name,value):
    item=workspace_item(client,name)
    if not item:
        return False
    item.clear_cache()
    text=item.get_description() or ''
    labels=[n.get_name() for n in client.tree() if client.showing(n) and
            n.get_role_name()=='label' and n.get_name()!=name and client.within(n,item)]
    expected='99+' if name=='Global favorites' and value and int(value)>99 else value
    return text==value and labels==([expected] if expected else [])


def check_browser(root, outputs, client, keys, focus, shot, composer, controls):
    """Real workspace transitions without navigating or submitting a prompt."""
    def visible(name):
        return client.find(lambda n: n.get_name() == name and client.showing(n))

    def workspace():
        client.click('Local workspace')
        client.wait('workspace menu', lambda: visible('Global favorites'))

    def browser_status(expected):
        def check():
            item=workspace_item(client,'Browser')
            if not item:
                return False
            item.clear_cache()
            return item.get_description()==expected+' · embedded' and visible('embedded')
        client.wait('browser menu '+expected,check)

    def open_browser():
        workspace()
        browser_status('Hidden')
        client.click('Browser')

    def open_downloads():
        client.click('Browser menu')
        client.click('Downloads')
        return client.wait('downloads in shared pane', lambda: visible('Back to page'))

    workspace()
    for item in ('Global favorites', 'Archived sessions', 'Browser', 'Connections & accounts', 'Settings…', 'About'):
        assert visible(item), item
    browser_status('Not launched')
    client.wait('global favorite count',lambda:workspace_badge(client,'Global favorites','2'))
    assert workspace_badge(client,'Archived sessions','')
    assert not any(r.get('method')=='thread/list' and r['params'].get('archived') for r in outputs.runtime.requests(root))
    time.sleep(.35)
    shot('workspace-menu')
    client.click('Browser')
    client.wait('browser toolbar', lambda: visible('Browser menu'))
    time.sleep(.8)
    entry = client.wait('browser entry', lambda: client.find(lambda n: client.showing(n)
        and n.get_role_name() == 'text' and n.get_name() == 'Browser address'))
    address = 'https://example.invalid/unsent'
    client.edit(entry, address)
    client.wait('address typed', lambda: client.contents(entry) == address)
    time.sleep(.25)
    shot('browser-page')
    workspace()
    browser_status('Visible')
    time.sleep(.35)
    shot('workspace-visible')
    keys([0xff1b])
    client.wait('Escape closes local menu',lambda:not workspace_item(client,'Browser'))
    back = open_downloads()
    time.sleep(.5)
    assert not visible('Browser menu') and visible('No downloads yet')
    clear = visible('Clear completed downloads')
    assert clear and not client.sensitive(clear)
    def center(node):
        rect = node.get_component_iface().get_extents(client.api.CoordType.WINDOW)
        assert rect.height > 0
        return rect.y + rect.height/2

    delta = abs(center(back) - center(clear))
    assert delta <= 1, delta
    shot('browser-downloads')
    back.clear_cache()
    assert back.get_state_set().contains(client.api.StateType.FOCUSED)
    keys([0xff1b])
    client.wait('Escape returns to page', lambda: visible('Browser menu'))
    assert client.contents(entry) == address
    open_downloads()
    focus(composer)
    keys([ord('x')])
    draft = 'interface reviewx'
    client.wait('chat still accepts input', lambda: client.contents(composer) == draft)
    client.click('Hide browser workspace')
    client.wait('browser hidden', lambda: not visible('Back to page'))
    time.sleep(.4)
    shot('browser-hidden')
    open_browser()
    client.wait('downloads retained', lambda: visible('Back to page'))
    client.click('Back to page')
    client.wait('browser returned', lambda: visible('Browser menu'))
    time.sleep(.4)
    assert client.contents(entry) == address and client.contents(composer) == draft
    shot('browser-returned')
    client.click('Hide browser workspace')
    client.wait('browser hidden', lambda: not visible('Browser menu'))
    client.click('Toggle session sidebar')
    client.wait('collapsed sidebar', lambda: not visible('Local workspace'))
    time.sleep(.4)
    client.click('Main menu')
    client.click('Browser')
    client.wait('browser from collapsed sidebar', lambda: visible('Browser menu'))
    assert client.contents(entry) == address
    time.sleep(.4)
    shot('browser-collapsed')
    client.click('Hide browser workspace')
    client.wait('hidden after collapse', lambda: not visible('Browser menu'))
    client.click('Toggle session sidebar')
    client.wait('sidebar returns', lambda: visible('Local workspace'))
    time.sleep(.4)
    workspace()
    client.click('Global favorites')
    client.wait('favorites panel', lambda: visible('Close favorites') and client.text('2 of 2 favorites'))
    time.sleep(.4)
    shot('workspace-favorites')
    client.click('Close favorites')
    client.wait('favorites closed', lambda: not visible('Close favorites'))
    archive=check_archives(root,outputs,client,shot,composer,draft,workspace,visible,controls)
    # Simulate another client changing the private fixture while the menu
    # is closed. The visible badge stays capped, the spoken count must change.
    for total in (100,101):
        keys([0xff1b])
        client.wait('closed before external update',lambda:not workspace_item(client,'Browser'))
        with sqlite3.connect(root/'config/codex-thread-studio/studio.sqlite3') as db:
            first=db.execute('SELECT count(*) FROM favorites').fetchone()[0]
            assert first==(2 if total==100 else 100)
            db.executemany('''INSERT INTO favorites
                SELECT ?,scope,backend,thread_id,thread_title,project_path,turn_id,?,
                       title,question,content,note,tags_json,created_at
                FROM favorites WHERE id='workspace-0' ''',
                [('external-'+str(i),'item-'+str(i)) for i in range(first,total)])
        workspace()
        client.wait('favorite total '+str(total),lambda:workspace_badge(client,'Global favorites',str(total)))
    time.sleep(.35)
    shot('workspace-capped')
    return dict(**archive,localWorkspace=True, exactCount=True, favoriteCount=True, browserStatus=True, collapsedBrowser=True, favorites=True,
                sameAddress=True, chatEditable=True, hideReopen=True, escapeReturns=True,
                backReturns=True, emptyClearDisabled=True, actionCenterDelta=delta)


def seed_git(root):
    folder=root/'project'
    environment=dict(os.environ,GIT_CONFIG_SYSTEM='/dev/null',GIT_CONFIG_GLOBAL='/dev/null')
    def git(*args):
        subprocess.run(['git','-C',str(folder),*args],check=True,env=environment,
                       stdout=subprocess.PIPE,stderr=subprocess.PIPE)
    git('init','--initial-branch=feature/markdown-review','--template=')
    git('config','user.name','Review fixture')
    git('config','user.email','native@example.invalid')
    git('config','core.hooksPath','/dev/null')
    git('config','commit.gpgsign','false')
    for i in range(101):
        git('commit','--allow-empty','-m',f'Older review checkpoint {i:03}')
    (folder/'README.md').write_text('# Markdown review\n\nSource view\n')
    (folder/'CHANGELOG.md').write_text('# Changes\n')
    git('add','README.md','CHANGELOG.md')
    git('commit','-m','Add Markdown review documentation')
    (folder/'README.md').write_text('# Markdown review\n\nPreview and source view\n')
    git('add','README.md')
    git('commit','-m','Preserve the source anchor when returning from preview')
    (folder/'README.md').write_text('# Markdown review\n\nPreview and source view\n\nIndex snapshot\n')
    (folder/'CHANGELOG.md').write_text('# Changes\n\n- Keep table columns\n')
    git('add','README.md','CHANGELOG.md')
    (folder/'README.md').write_text('# Markdown review\n\nPreview and source view\n\nIndex snapshot\nWorking copy\n')


def check_templates(root,client,composer,shot,keys,zh,controls):
    def tr(en,cn):
        return cn if zh else en
    keys([0xffe3,ord(',')])
    settings=tr('Settings','设置')
    def dialog():
        return client.find(lambda n:n.get_name()==settings and n.get_role_name()=='dialog' and client.showing(n))
    scope=client.wait(settings,dialog)
    time.sleep(.45)
    shot('templates-settings')
    def editor():
        return client.find(lambda n:client.showing(n) and n.get_name()==tr('Comment prompt template','批注提示词模板')
                           and n.get_editable_text_iface() and client.within(n,scope))
    def category(en,cn):
        tab=client.wait(en+' category', lambda:client.find(lambda n: n.get_role_name() in ('toggle button','button')
            and n.get_name()==tr(en,cn) and client.showing(n) and client.within(n,scope)))
        rect=tab.get_component_iface().get_extents(client.api.CoordType.WINDOW)
        click_window_rect(client,controls,rect,0x110,monitor=(1280,850) if zh else (1600,1000))
        time.sleep(.35)
    for en,cn in [('Chat','聊天'),('Typography','字体排版'),('Translation','翻译设置'),('Backends','后端设置')]:
        category(en,cn)
        shot('settings-'+en.lower())
    category('Comments','批注')
    field=client.wait('template editor',editor,seconds=4)
    client.wait('default localized prompt',lambda:'{{annotations}}' in (client.contents(field) or ''))
    default=client.contents(field)
    assert default.startswith(tr('Please respond to the quoted conversation','请根据下面引用的会话输出'))
    shot('templates-default')
    path=root/'config/codex-thread-studio/settings.json'
    def read():
        return json.loads(path.read_text())
    locale=tr('en-US','zh-CN')
    other=tr('zh-CN','en-US')
    def saved():
        return read().get('annotationPromptTemplates',{})
    before=saved()
    action=tr('Save','保存')
    def save_button():
        return client.find(lambda n:n.get_name()==action and n.get_role_name()=='button' and client.showing(n) and client.within(n,scope))
    client.edit(field,'No placeholder')
    client.wait('invalid',lambda:client.text(tr('The comment template must contain','批注模板必须包含')))
    assert not client.sensitive(save_button())
    client.click(tr('Cancel','取消'),scope)
    client.wait('cancel restored',lambda:client.contents(field)==default)
    assert saved()==before
    replacement=tr('Review the following items individually.','请逐项核对下列批注。')+'\n\n{{annotations}}\n\n{{additional}}'
    client.edit(field,replacement)
    client.wait('save enabled',lambda:client.sensitive(save_button()))
    shot('templates-edited')
    category('General','通用')
    keys([0xff1b])
    client.wait('discard prompt',lambda:client.text(tr('Discard settings changes?','放弃设置更改？')))
    client.click(tr('Keep editing','继续编辑'))
    time.sleep(.5)
    category('Comments','批注')
    client.wait('preserved editor',lambda:client.contents(field)==replacement and client.sensitive(save_button()))
    client.activate(save_button())
    client.wait('localized write',lambda:saved().get(locale)==replacement and not client.sensitive(save_button()))
    def saved_feedback():
        return client.find(lambda n:n.get_name()==tr('Saved','已保存') and n.get_role_name()=='label'
            and client.within(n,scope) and client.showing(n))
    client.wait('save feedback',saved_feedback)
    assert saved().get(other)==before.get(other)
    client.click(tr('Restore defaults','恢复默认'),scope)
    client.wait('defaults staged',lambda:client.contents(field)==default)
    assert saved()[locale]==replacement
    current=read()
    current['annotationPromptTemplates'][locale]='External\n{{annotations}}'
    path.write_text(json.dumps(current))
    client.activate(save_button())
    client.wait('rejected stale write',lambda:client.text(tr('The saved template changed','其他客户端已修改模板')),seconds=6)
    assert client.contents(field)==default and saved()[locale].startswith('External')
    shot('templates-conflict')
    client.click(tr('Cancel','取消'),scope)
    client.click(tr('Reload saved template','重新载入已保存的模板'),scope)
    client.wait('reloaded persisted version',lambda:client.contents(field)==saved()[locale])
    client.click(tr('Restore defaults','恢复默认'),scope)
    client.wait('restored defaults ready', lambda:client.contents(field)==default and client.sensitive(save_button()))
    client.activate(save_button())
    client.wait('saved default',lambda:saved()[locale]==default and saved_feedback())
    keys([0xff1b])
    client.wait('closed settings',lambda:not dialog())
    assert client.contents(composer)=='interface review'
    def named_dialog(label):
        return client.find(lambda n:n.get_name()==label and n.get_role_name()=='dialog' and client.showing(n))
    def menu(action):
        client.click(tr('Main menu','主菜单'))
        client.click(action)
    time.sleep(.5)
    project=tr('Project environment','项目环境')
    menu(project)
    client.wait(project,lambda:named_dialog(project))
    time.sleep(.7)
    shot('settings-project')
    keys([0xff1b])
    client.wait('project closed',lambda:not named_dialog(project))
    time.sleep(.5)
    menu(tr('Browser','浏览器'))
    client.click(tr('Browser menu','浏览器菜单'))
    client.click(tr('Browser settings','浏览器设置'))
    browser=tr('Browser navigation','浏览器导航')
    client.wait(browser,lambda:named_dialog(browser))
    time.sleep(.7)
    shot('settings-browser')
    keys([0xff1b])
    client.wait('browser settings closed',lambda:not named_dialog(browser) and not named_dialog(tr('Browser settings','浏览器设置')))
    time.sleep(.6)
    client.click(tr('Hide browser workspace','收起浏览器工作区'))
    assert client.contents(composer)=='interface review'
    if zh:
        time.sleep(.6)
        keys([0xffeb,0xff54])  # Restore the 640px fixture window.
        time.sleep(.8)
        keys([0xffe3,ord(',')])
        scope=client.wait(settings,dialog)
        time.sleep(.6)
        chooser=client.wait('narrow categories',lambda:client.find(lambda n:n.get_name() in ('设置分类','通用')
            and client.within(n,scope) and client.showing(n) and n.get_role_name()=='combo box'),seconds=5)
        for _ in range(40):
            current=client.find(lambda n:n.get_state_set().contains(client.api.StateType.FOCUSED))
            if current and client.within(current,chooser):break
            keys([0xff09])
        else:raise RuntimeError('Narrow category selector not keyboard reachable')
        for key in (0x20,0xff57,0xff0d):
            keys([key])
            time.sleep(.25)
        client.wait('narrow template editor',lambda:editor() and client.contents(editor())==default)
        shot('settings-narrow')
        keys([0xff1b])
        client.wait('closed narrow dialog',lambda:not dialog())
        assert client.contents(composer)=='interface review'
    return dict(ok=True,chinese=zh,narrowKeyboard=zh,project=True,browser=True,dirtyGuard=True,defaultLocalized=True,invalidRejected=True,cancel=True,
                save=True,conflictProtected=True,reload=True,restored=True,draft=True)


def check_files(root,client,composer,shot,keys,zh,controls):
    def label(en,cn):
        return cn if zh else en
    def visible(name):
        return client.find(lambda n:n.get_name()==name and client.showing(n))
    def wait_for(name):
        return client.wait(name,lambda:visible(name),seconds=8)
    def filter_entry():
        return client.find(lambda n:n.get_name()==label('Filter expanded folders','筛选已展开的文件夹')
                           and client.showing(n) and n.get_editable_text_iface())
    def activate_file(name):
        node=wait_for(name)
        rect=node.get_component_iface().get_extents(client.api.CoordType.WINDOW)
        click_window_rect(client,controls,rect,0x110,monitor=(1280,850) if zh else (1600,1000))
    files=label('Files','文件')
    terminal=label('Terminal','终端')
    hide=label('Hide terminal','隐藏终端')
    more=label('Terminal actions','终端操作')
    restart=label('Restart terminal','重新启动终端')
    stop=label('Stop terminal','停止终端')
    cancel=label('Cancel','取消')
    client.click(files)
    wait_for('verification.md')
    activate_file('validation')
    wait_for('coverage.review.md')
    assert not visible('.private.md')
    for kind in ['Markdown · ','CSV · ',label('Source code · ','源码 · ')]:
        client.wait('file metadata '+kind,lambda:client.text(kind),seconds=5)
    # Keep the pointer off the filename tooltip in the review images.
    controls.call('NotifyPointerMotionRelative',controls.GLib.Variant('(dd)',(10000.,10000.)))
    shot('files-tree')
    client.click(label('File visibility','文件显示选项'))
    wait_for(label('Open project in Files','在文件管理器中打开项目'))
    shot('files-visibility')
    keys([0xff1b])
    search=client.wait('files filter',filter_entry,seconds=6)
    for name,action in [('settings.txt',label('Close source','关闭源码')),
                        ('annotations.csv',label('Close table','关闭表格'))]:
        activate_file(name)
        wait_for(action)
        client.click(action)
        wait_for('coverage.review.md')
        assert filter_entry()
    search=filter_entry()
    client.edit(search,'no-entry')
    wait_for(label('No matching files','没有匹配文件'))
    client.edit(search,'review')
    wait_for('review.md')
    wait_for('coverage.review.md')
    assert not visible('paging.md')
    controls.call('NotifyPointerMotionRelative',controls.GLib.Variant('(dd)',(10000.,10000.)))
    shot('files-filter')
    activate_file('review.md')
    close=label('Close document','关闭文档')
    wait_for(close)
    assert not filter_entry()
    shot('files-document')
    client.click(close)
    wait_for('coverage.review.md')
    assert client.contents(filter_entry())=='review' and not visible('paging.md')
    client.click(terminal)
    pidfile=root/'home/terminal.pid'
    def pid():
        return pidfile.read_text().strip() if pidfile.exists() else ''
    def alive(number):
        return number.isdigit() and (Path('/proc')/number).exists()
    def enter(command):
        assert visible(hide)
        for char in command:
            keys([ord(char)])
        keys([0xff0d])
    def connected():
        return client.wait('private PTY',lambda:client.text(label('private-shell · Connected','private-shell · 已连接')),seconds=9)
    connected()
    first=pid()
    assert alive(first)
    enter('pwd')
    enter('ls')
    shot('files-terminal')
    client.click(hide)
    client.wait('hidden',lambda:not visible(hide))
    assert alive(first) and not filter_entry()
    client.click(files)
    wait_for('review.md')
    activate_file('review.md')
    wait_for(close)
    assert alive(first) and not visible(hide)
    client.click(terminal)
    connected()
    assert not visible(close)
    enter('echo resumed > resumed')
    marker=root/'project/resumed'
    client.wait('restored PTY keyboard focus',marker.exists,seconds=6)
    assert marker.read_text().strip()=='resumed' and pid()==first
    def menu_item(action):
        client.wait('dismissed confirmation',lambda:not client.find(lambda n:n.get_role_name()=='alert' and client.showing(n)))
        client.click(more)
        item=client.wait(action,lambda:client.find(lambda n:n.get_role_name()=='menu item' and n.get_name()==action and client.showing(n)))
        time.sleep(.32)
        client.activate(item)
    def answer(title,action):
        alert=client.wait(title,lambda:client.find(lambda n:n.get_role_name()=='alert' and n.get_name()==title and client.showing(n)))
        time.sleep(.4)
        client.click(action,alert)
        client.wait('confirmation dismissed',lambda:not visible(title),seconds=6)
    client.click(more)
    wait_for(restart)
    shot('files-actions')
    client.click(restart)
    title=label('Restart terminal?','重新启动终端？')
    answer(title,cancel)
    assert pid()==first and alive(first)
    menu_item(restart)
    answer(title,restart)
    client.wait('old PTY reaped',lambda:not alive(first) and alive(pid()) and pid()!=first)
    connected()
    second=pid()
    client.click(hide)
    client.wait('hidden for window close',lambda:not visible(hide))
    keys([0xffe9,0xffc1])
    answer(label('Quit Studio and stop the terminal?','退出 Studio 并停止终端？'),cancel)
    assert alive(second)
    client.click(terminal)
    wait_for(hide)
    menu_item(stop)
    title=label('Stop terminal?','停止终端？')
    wait_for(title)
    time.sleep(.4)
    shot('files-stop')
    keys([0xff1b])
    client.wait('escape preserves PTY',lambda:not visible(title) and alive(second))
    menu_item(stop)
    answer(title,stop)
    client.wait('stop reaps PTY',lambda:not alive(second) and not visible(hide))
    assert client.contents(composer)=='interface review'
    # A real window close must also reap a hidden shell and exit cleanly.
    client.click(terminal)
    connected()
    third=pid()
    assert alive(third) and third!=second
    client.click(hide)
    client.wait('hidden before final shutdown',lambda:not visible(hide))
    keys([0xffe9,0xffc1])
    title=label('Quit Studio and stop the terminal?','退出 Studio 并停止终端？')
    wait_for(title)
    time.sleep(.4)
    client.click(label('Quit Studio','退出 Studio'))
    assert client.process.wait(timeout=12)==0
    assert not alive(third)
    return dict(ok=True,chinese=zh,draft=True,filterAndExpansion=True,sourceReturn=True,tableReturn=True,quitReaped=True,hiddenFileExcluded=True,
                restoredFocus=True,exclusivePane=True,hidePreservesShell=True,
                restartReaped=True,cancelWindowClose=True,cancelStop=True,stopReaped=True)


def check_git(root,client,composer,shot,keys,zh):
    def label(en,cn):
        return cn if zh else en
    def row(name):
        def find():
            for node in client.tree():
                if node.get_role_name()=='list item' and name in node.get_name() and client.showing(node):
                    return node
        return client.wait(name,find)
    client.click(label('Git Review','Git 审查'))
    def count(n):
        return client.text(label(f'{n} of {n} changed files',f'已更改的文件：{n} / {n}'))
    def button(name):
        return client.find(lambda n:n.get_name()==name and 'button' in n.get_role_name()
                           and client.showing(n) and client.sensitive(n))
    def check_diff(expected,excluded,shot_name):
        client.select_list_row(row('README.md'))
        client.wait('review '+expected,lambda:client.contains_text(expected))
        assert not client.contains_text(excluded)
        if shot_name!='git-history':
            action=label('Unstage file','取消暂存文件') if shot_name=='git-index' else label('Stage file','暂存文件')
            client.wait('action for '+shot_name,lambda:button(action))
        time.sleep(.45)
        shot(shot_name)
    client.wait('all files',lambda:count(5) and client.text('feature/markdown-review'))
    check_diff('+Working copy','+Index snapshot','git-changes')
    client.click(label('Staged','已暂存'))
    client.wait('two staged paths',lambda:count(2) and not client.contains_text('+Working copy'))
    check_diff('+Index snapshot','+Working copy','git-index')
    client.click(label('Unstaged','未暂存'))
    client.wait('four working paths',lambda:count(4))
    check_diff('+Working copy','+Index snapshot','git-working')
    client.click(label('History','历史'))
    client.select_list_row(row('Preserve the source anchor'))
    client.wait('commit files',lambda:client.text(label('1 commit file','1 个提交文件')))
    check_diff('+Preview and source view','Index snapshot','git-history')
    for action in [label('Stage file','暂存文件'),label('Unstage file','取消暂存文件')]:
        assert not client.find(lambda n:n.get_name()==action and client.showing(n))
    client.click(label('Load more commits','加载更多提交'))
    client.wait('second page retained selected diff',lambda:
                client.text(label('103 of 103 loaded commits','已加载的提交：103 / 103'))
                and client.contains_text('+Preview and source view'))
    search=client.wait('history filter',lambda:client.find(lambda n:n.get_role_name() in ('entry','text')
        and n.get_name()==label('Filter loaded commits','筛选已加载的提交') and client.showing(n)))
    client.edit(search,'older review checkpoint 000')
    client.wait('oldest commit only',lambda:client.text(label('1 of 103 loaded commits','已加载的提交：1 / 103'))
                and not client.contains_text('+Preview and source view'))
    row('Older review checkpoint 000')
    client.edit(search,'match no commit')
    client.wait('no matches',lambda:client.text(label('No commits match this filter','当前筛选没有匹配的提交')))
    client.click(label('Changes','工作区变更'))
    client.wait('scope retained on return',lambda:count(4))
    client.click(label('Staged','已暂存'))
    client.wait('staged on return',lambda:count(2))
    client.select_list_row(row('README.md'))
    client.wait('actual staged version',lambda:client.contains_text('+Index snapshot'))
    client.click(label('Unstage file','取消暂存文件'))
    client.wait('unstage just README',lambda:count(1) and not client.contains_text('+Index snapshot'))
    current=subprocess.check_output(['git','-C',str(root/'project'),'diff','--cached','--name-only','--'])
    assert current==b'CHANGELOG.md\n'
    assert (root/'project/README.md').read_text().endswith('Index snapshot\nWorking copy\n')
    client.click(label('Close Git Review','关闭 Git 审查'))
    client.wait('closed Git',lambda:not client.text('feature/markdown-review'))
    assert client.contents(composer)=='interface review'
    return dict(ok=True,draft=True,chinese=zh,mixedDiff=True,staged=True,
                unstaged=True,unstageMixed=True,historyReadOnly=True,pagedCommits=103,scopeRetained=True)


def check_session_map(client,composer,shot,keys,zh):
    def localized(en,cn):
        return cn if zh else en
    def progress(count,rev):
        return (client.text(localized(f'{count}/6 completed',f'已完成 {count}/6'))
                and client.text(localized(f'rev {rev}',f'版本 {rev}')))
    def actions():
        client.click(localized('Map actions','Map 操作'))
        client.wait('map commands',lambda:client.text(localized('Update with AI','AI 更新'))
                    and client.text(localized('Delete Map','删除 Map')))
    def topic():
        row=client.wait('source topic',lambda:client.find(lambda n:n.get_role_name()=='button'
                        and n.get_name()=='源码与编辑' and client.showing(n)))
        client.click(localized('Item actions','项目操作'),parent=row.get_parent())
        client.wait('topic commands',lambda:client.text(localized('Set current','设为当前')))
    client.click(localized('Main menu','主菜单'))
    client.click(localized('Session Map','会话 Map'))
    client.wait('map opened',lambda:progress(2,1) and client.text('阅读体验 › 大表格与列选择')
                and client.text('分页、可见列、列宽和源行定位'))
    time.sleep(.6)
    shot('map-tree')
    # Wait for the shell's window-screenshot notification to leave before
    # recording the whole monitor, including GTK's separate popup surface.
    time.sleep(6)
    actions()
    shot('map-actions')
    keys([0xff1b])
    client.wait('menu closed',lambda:not client.text(localized('Update with AI','AI 更新')))
    topic()
    shot('map-topic')
    keys([0xff50])
    keys([0xff0d])
    client.wait('current child',lambda:progress(2,2) and client.text('阅读体验 › 源码与编辑'))
    topic()
    keys([0xff57])
    keys([0xff0d])
    client.wait('completed',lambda:progress(3,3) and not client.text('阅读体验 › 源码与编辑'))
    actions()
    client.click(localized('Undo Map change','撤销 Map 更改'))
    client.wait('undo restored current',lambda:progress(2,4) and client.text('阅读体验 › 源码与编辑'))
    actions()
    client.click(localized('Delete Map','删除 Map'))
    client.wait('confirmation',lambda:client.text(localized('The conversation will be kept.','将保留会话。')))
    client.click(localized('Cancel','取消'))
    client.wait('kept',lambda:progress(2,4) and not client.text(localized('Delete Map?','删除 Map？')))
    client.click(localized('Close Session Map','关闭会话 Map'))
    client.wait('closed',lambda:not client.text('大表格与列选择'))
    assert client.contents(composer)=='interface review'
    return dict(ok=True,tree=True,itemMenu=True,mapMenu=True,summary=True,trail=True,
                setCurrent=True,done=True,keyboard=True,undo=True,cancelDelete=True,revision=4,draft=True,chinese=zh)


def check_archive_pages(root, client, composer, shot, keys, controls):
    def visible(name):
        return client.find(lambda n:client.showing(n) and n.get_name()==name)

    def check_count(expected):
        client.click('Local workspace')
        client.wait('workspace menu', lambda:workspace_item(client,'Archived sessions'))
        time.sleep(.3)
        assert workspace_badge(client,'Archived sessions',expected), 'Incorrect archive total, expected '+repr(expected)
        keys([0xff1b])
        client.wait('closed menu',lambda:not workspace_item(client,'Archived sessions'))

    more='Load more sessions'

    def continuations():
        with (root/'requests.jsonl').open() as log:
            return [r['params'].get('cursor') for r in map(json.loads,log)
                    if r.get('method')=='thread/list' and r['params'].get('archived')]

    def load_page(cursor, expected):
        # GTK completes activation after AT-SPI returns. Wait for the
        # requested cursor. Exercise pointer input after retry as well.
        if expected==1:
            client.click(more)
        else:
            button=client.wait('load button',lambda:client.find(lambda n:n.get_role_name()=='button'
                               and n.get_name()==more and client.showing(n) and client.sensitive(n)))
            rect=button.get_component_iface().get_extents(client.api.CoordType.WINDOW)
            click_window_rect(client,controls,rect,272)
        client.wait('page '+cursor,lambda:continuations().count(cursor)==expected)

    (root/'page-check').touch()
    client.click('Local workspace')
    client.click('Archived sessions')
    client.wait('first page',lambda:visible('Native first') and visible(more))
    check_count('')
    field=client.wait('archive filter',lambda:client.find(lambda n:n.get_role_name()=='entry'
                      and client.showing(n) and n.get_name()=='Search archived sessions'))
    client.edit(field,'last')
    client.wait('partial search',lambda:visible('No matches on loaded pages'))
    assert visible('Read-only history') and not visible('Send')
    time.sleep(.4)
    shot('partial-search')
    load_page('page-b',1)
    load_page('page-c',1)
    client.wait('cyclic page retained',lambda:visible('Native last') and visible('Retry') and not visible(more))
    assert visible('Incomplete session list')
    time.sleep(.4)
    shot('cyclic-archive')
    check_count('')
    (root/'page-fixed').touch()
    client.click('Retry')
    client.wait('fresh first page',lambda:visible(more) and not visible('Retry') and not visible('Native last'))
    assert client.contents(field)=='last'
    load_page('page-b',2)
    load_page('page-c',2)
    client.wait('complete filtered list',lambda:visible('Native last') and not visible(more))
    check_count('3')
    client.click('Back to sessions')
    client.wait('composer returned',lambda:visible('Send') and client.contents(composer)=='interface review')
    sent=continuations()
    assert sent==[None,'page-b','page-c']*2, sent
    (root/'delay-archive').touch()
    client.click('Local workspace')
    client.click('Archived sessions')
    client.wait('delayed archive in flight',lambda:(root/'late-start').exists() and visible('Back to sessions'))
    client.click('Back to sessions')
    client.wait('left before response',lambda:visible('Send') and client.contents(composer)=='interface review')
    (root/'release-archive').touch()
    client.wait('stale response delivered',lambda:(root/'late-complete').exists())
    time.sleep(.5)
    assert not visible('Native late') and not visible(more)
    assert visible('Native target') and not visible('Read-only history') and client.contents(composer)=='interface review'
    return dict(ok=True,pointerPages=True,staleIgnored=True,partialSearch=True,cycleStopped=True,retry=True,exactCount=True,draftRetained=True)


def check_mixed_archive(root, client, composer, shot):
    def visible(name):
        return client.find(lambda n:client.showing(n) and n.get_name()==name)

    def select(title):
        node=client.wait('session '+title,lambda:visible(title))
        while node and node.get_role_name()!='list item':
            node=node.get_parent()
        assert node,title
        client.select_list_row(node)

    client.click('All')
    select('Native oc-target')
    client.wait('OpenCode ready',lambda:visible('OpenCode private answer') and visible('Connected'))
    client.wait('independent OpenCode composer',lambda:not client.contents(composer))
    draft='Review the release after returning to OpenCode'
    client.edit(composer,draft)
    client.wait('OpenCode draft',lambda:client.contents(composer)==draft)
    (root/'viewed-archive').touch()
    client.click('Local workspace')
    client.click('Archived sessions')
    select('Release readiness review (earlier title)')
    client.wait('Codex archive',lambda:visible('This session is archived') and
                client.text('Verification summary') and not visible('Send'))
    time.sleep(.4)
    shot('mixed-archive')
    client.click('Back to sessions')
    client.wait('OpenCode restored',lambda:visible('OpenCode private answer') and
                visible('Send') and client.contents(composer)==draft and not visible('Back to sessions'))
    def selected():
        prefs=json.loads((root/'config/codex-thread-studio/gnome.json').read_text())
        return prefs.get('selectedBackend')=='opencode' and prefs.get('selectedSession')=='oc-target'
    client.wait('persisted OpenCode selection',selected)
    time.sleep(.4)
    shot('mixed-return')
    return dict(ok=True, crossProvider=True, draftRetained=True, selectionRetained=True)


def check_archives(root,outputs,client,shot,composer,draft,workspace,visible,controls=None):
    def activate(name):
        if controls is None:
            client.click(name)
            return
        button=client.wait('pointer target '+name,lambda:client.find(lambda n:n.get_name()==name and
                           n.get_role_name()=='button' and client.showing(n) and client.sensitive(n)))
        time.sleep(.25)
        rect=button.get_component_iface().get_extents(client.api.CoordType.WINDOW)
        click_window_rect(client,controls,rect,272)

    def select_record():
        label=client.wait('archive record',lambda:visible('Release readiness review (earlier title)'))
        row=label.get_parent()
        while row and row.get_role_name()!='list item':
            row=row.get_parent()
        assert row
        if controls is None:
            client.select_list_row(row)
        else:
            rect=row.get_component_iface().get_extents(client.api.CoordType.WINDOW)
            reads=lambda:sum(r.get('method')=='thread/read' and r['params'].get('threadId')=='archived-review'
                             for r in outputs.runtime.requests(root))
            before=reads()
            click_window_rect(client,controls,rect,272,hover_only=True)
            time.sleep(.55)
            assert reads()==before and not visible('Restore session'), 'Hover opened an archive record'
            click_window_rect(client,controls,rect,272)
        client.wait('restore available',lambda:visible('Restore session') and client.sensitive(visible('Restore session')))
        assert visible('This session is archived') and not visible('Send')

    def search(label):
        return client.wait(label,lambda:client.find(lambda n:n.get_name()==label and
                           n.get_role_name()=='entry' and client.showing(n)))

    client.click('Attention')
    client.edit(search('Search sessions or paths'),'target')
    client.wait('filtered conversation',lambda:visible('Native target'))
    workspace()
    client.click('Archived sessions')
    client.wait('archived scope', lambda: visible('Back to sessions') and not visible('Global favorites'))
    client.wait('retry failed catalog',lambda:visible('Unable to load archived sessions') and visible('Retry'))
    time.sleep(.35)
    shot('workspace-retry')
    activate('Retry')
    client.wait('catalog recovered',lambda:visible('Release readiness review (earlier title)') and not visible('Retry'))
    field=search('Search archived sessions')
    assert not any(r.get('method') in ('thread/read','thread/resume') and
                   r['params'].get('threadId')=='archived-review' for r in outputs.runtime.requests(root))
    assert not client.contents(field) and not visible('Attention')
    client.edit(field,'unmatched')
    client.wait('archive empty state',lambda:visible('No matching archived sessions'))
    client.edit(field,'readiness')
    select_record()
    client.wait('archived history',lambda:client.text('Verification summary') and
                visible('Release readiness review') and not visible('Release readiness review (earlier title)'))
    assert not visible('Temporary catalog failure') and not visible('Copy error')
    time.sleep(.4)
    shot('workspace-archived')
    assert json.loads((root/'config/codex-thread-studio/gnome.json').read_text())['selectedSession']=='target'
    assert not any(r.get('method')=='thread/resume' and r['params']['threadId']=='archived-review'
                   for r in outputs.runtime.requests(root))
    activate('Back to sessions')
    client.wait('catalog restored', lambda: not visible('Back to sessions') and visible('Send'))
    client.wait('draft after leaving archives', lambda: client.contents(composer) == draft)
    client.wait('same conversation after leaving archives', lambda: visible('Fast') and client.text('Implementation review'))
    assert client.contents(search('Search sessions or paths'))=='target'
    assert any(r.get('method')=='thread/list' and r['params'].get('cursor')=='normal-second-page'
               for r in outputs.runtime.requests(root))
    btn=visible('Attention')
    assert any(btn.get_state_set().contains(state) for state in (client.api.StateType.CHECKED,client.api.StateType.PRESSED))
    time.sleep(.4)
    shot('workspace-restored')
    client.click('All')
    client.edit(search('Search sessions or paths'),'')
    workspace()
    client.wait('archive count excludes hidden records and ignores search',
                lambda:workspace_badge(client,'Archived sessions','2'))
    if controls:
        client.wait('retained global favorite count',lambda:workspace_badge(client,'Global favorites','2'))
        time.sleep(.35)
        shot('workspace-counts')
    else:
        assert workspace_badge(client,'Global favorites','')
        time.sleep(.35)
        shot('workspace-counts')
    client.click('Archived sessions')
    assert client.contents(search('Search archived sessions'))=='readiness'
    select_record()
    activate('Restore session')
    client.wait('restored session ready',lambda:visible('Send') and not visible('Back to sessions') and
                any(r.get('method')=='thread/resume' and r['params']['threadId']=='archived-review'
                    for r in outputs.runtime.requests(root)))
    assert (root/'unarchived').exists() and not client.contents(composer)
    def restored():
        labels=[n for n in client.tree() if n.get_role_name()=='label' and
                n.get_name()=='Release readiness review' and client.showing(n)]
        return len(labels)>=2 and client.text('Verification summary')
    client.wait('restored row and conversation on first page',restored)
    time.sleep(.4)
    shot('workspace-unarchived')
    workspace()
    client.wait('archive count invalidated on restore',lambda:workspace_badge(client,'Archived sessions',''))
    return dict(ok=True, archiveCount=True, archives=True, archiveRetry=True, archiveSearch=True,
                archiveSecondPage=True, archiveRestore=True, archivePointer=controls is not None)


def check_references(root, client, controls, keys, focus, shot, phase):
    def visible(name):
        return client.find(lambda n: n.get_name() == name and client.showing(n) and client.sensitive(n))

    preview = client.wait('SVG preview', lambda: client.find(lambda n: n.get_role_name() == 'text'
        and n.get_name() == 'Preview' and client.showing(n) and 'Verification report' in (client.contents(n) or '')))
    client.wait('SVG texture ready', lambda: visible('Inspect svg diagram'))
    focus(preview)
    iface = preview.get_text_iface()
    first = client.contents(preview).index('Review notes') + 3
    second = client.contents(preview).index('Verification report') + 4
    assert client.api.Text.set_caret_offset(iface, first)
    keys([0xffe1, 0xffc7])
    client.wait('keyboard link menu', lambda: visible('Copy link address'), seconds=5)
    keys([0xff0d])
    client.wait('keyboard link copied', lambda: not visible('Copy link address'))
    assert controls.clipboard_text() == 'review.md#details'
    client.wait('link copy feedback', lambda: client.text('Link address copied'), seconds=3)
    assert client.api.Text.get_caret_offset(iface) == first
    time.sleep(.4)
    rect = client.api.Text.get_character_extents(iface, second, client.api.CoordType.WINDOW)
    pointer = click_window_rect(client, controls, rect, 273)
    client.wait('secondary click link menu', lambda: visible('Copy link address'), seconds=5)
    (root/'link-menu.json').write_text(json.dumps(client.describe(), ensure_ascii=False, indent=2))
    client.click('Copy link address')
    client.wait('pointer link copied', lambda: not visible('Copy link address'))
    assert controls.clipboard_text() == LINK
    assert client.api.Text.get_caret_offset(iface) == first
    client.click('Inspect svg diagram')
    client.wait('SVG inspector', lambda: visible('Zoom in'))
    client.click('Zoom in')
    client.wait('SVG zoom', lambda: visible('125%'))
    time.sleep(.4)
    shot('svg-zoom-' + phase)
    client.wait('rerasterized SVG', lambda: client.text('1050 × 185 pixels'))
    client.click('Fit')
    client.wait('SVG fit restored', lambda: client.text('840 × 148 pixels'))
    keys([0xff1b])
    client.wait('inspector closed', lambda: not visible('Zoom in'))
    time.sleep(.4)
    client.reading_mode('Source')
    source = client.wait('unmodified Markdown', lambda: client.find(lambda n: n.get_role_name() == 'text'
        and client.showing(n) and client.contents(n) == REVIEW_SOURCE), seconds=6)
    caret = client.api.Text.get_caret_offset(source.get_text_iface())
    assert caret == REVIEW_SOURCE.index('[Review notes]'), caret
    shot('svg-source-' + phase)
    client.reading_mode('Preview')
    client.wait('SVG preview restored', lambda: visible('Inspect svg diagram'))
    time.sleep(.5)
    assert (root/'project/review.md').read_bytes() == REVIEW_SOURCE.encode()
    (root/'references.json').write_text(json.dumps(dict(ok=True, keyboard=True, pointer=pointer,
        destinations=['review.md#details', LINK], unchangedCaret=first, sourceCaret=caret, zoom=125, sourceExact=True), indent=2))


# Same source through the code literal as main 7f8241e, scripts/smoke-reader-math-links.mjs.
FORMULA_SOURCE = r'''# Formula and link regression

Inline $\gamma + x^2$ and \(\beta \ge 0\), with a readable TARGET anchor.

\[\begin{aligned}a &= b + c \\ d &= e + f\end{aligned}\]

$$T_{\mathrm{同步}} = T_{\mathrm{计算}} + T_{\mathrm{通信}}$$

| Expression | Meaning |
| --- | --- |
| $E = mc^2$ | Energy |
| $\alpha + \beta$ | Sum |

AFTER_TABLE must remain below every table row.

Literal code: `$x$`.

'''


def formula_ink(path, client, preview, appearance):
    """Measure glyphs inside the actual two image allocations, excluding adjacent prose."""
    import gi
    gi.require_version('GdkPixbuf', '2.0')
    from gi.repository import GdkPixbuf
    image = GdkPixbuf.Pixbuf.new_from_file(str(path))
    pixels = image.get_pixels()
    stride, channels = image.get_rowstride(), image.get_n_channels()
    measured = []
    for i in range(preview.get_child_count()):
        panel = preview.get_child_at_index(i)
        if not panel or panel.get_child_count() != 1:
            continue
        picture = panel.get_child_at_index(0)
        if not picture or picture.get_role_name() != 'image':
            continue
        box = picture.get_component_iface().get_extents(client.api.CoordType.WINDOW)
        x, y, w, h = box.x, box.y, box.width, box.height
        assert 12 <= w <= 100 and 6 <= h <= 32, (x, y, w, h)
        assert 0 <= x <= image.get_width()-w and 0 <= y <= image.get_height()-h
        values = [pixels[j*stride+k*channels+1]
                  for j in range(y, y+h) for k in range(x+1, x+w-1)]
        count = sum(v >= 150 if appearance == 'dark' else v <= 140 for v in values)
        measured.append(dict(rect=[x,y,w,h], inkPixels=count))
        assert count >= 8, (appearance, measured)
        if len(measured) == 2:
            break
    assert len(measured) == 2, (appearance, measured)
    return measured


def check_formulas(root, bundle, client, composer, shot, appearance):
    path = root / 'project/formulas.md'
    subprocess.run([str(bundle / 'codex-thread-studio-gnome'), str(path)], check=True, timeout=15, capture_output=True)
    def ready():
        return [node for node in client.tree() if node.get_name() == 'Inspect math diagram'
                and client.showing(node) and client.sensitive(node)]
    client.wait('formula document',lambda:client.text('formulas.md'),seconds=15)
    time.sleep(1)
    (root/('math-'+appearance+'-tree.json')).write_text(json.dumps(client.describe(),ensure_ascii=False,indent=2))
    client.wait('formula table', lambda: client.text('Energy') and client.text('Sum'))
    client.wait('aligned and Chinese display formulas rendered', lambda: len(ready()) >= 2, seconds=12)
    def preview():
        return client.find(lambda n:n.get_name() == 'Preview' and client.showing(n)
            and n.get_role_name() == 'text' and 'AFTER_TABLE' in (client.contents(n) or ''))
    text = client.wait('following paragraph in Preview', preview)
    time.sleep(.7)
    shot('math-'+appearance)
    ink = formula_ink(root/('math-'+appearance+'.png'), client, text, appearance)
    info = text.get_text_iface()
    after = client.api.Text.get_character_extents(info, client.contents(text).index('AFTER_TABLE'), client.api.CoordType.WINDOW)
    label = client.find(lambda n:n.get_name()=='Sum' and n.get_role_name()=='label' and client.showing(n))
    last = label.get_component_iface().get_extents(client.api.CoordType.WINDOW)
    assert after.height>0 and last.height>0 and after.y>=last.y+last.height, (after.y,last.y,last.height)
    client.reading_mode('Source')
    client.wait('formula delimiters preserved', lambda:client.find(lambda n:n.get_role_name()=='text'
                and client.showing(n) and client.contents(n)==FORMULA_SOURCE))
    client.reading_mode('Preview')
    client.wait('formula preview restored',lambda:len(ready())>=2)
    client.click('Close document')
    client.wait('formula reader dismissed',lambda:not client.find(lambda n:n.get_name()=='Close document' and client.showing(n)))
    assert path.read_bytes()==FORMULA_SOURCE.encode() and client.contents(composer)=='interface review'
    (root/('math-'+appearance+'.json')).write_text(json.dumps(dict(ok=True,appearance=appearance,
        inlineInk=ink,sourceExact=True,draftRetained=True,lastRowLabelBottom=last.y+last.height,followingTop=after.y)))


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('bundle', metavar='BUNDLE', type=Path,
                        help='Package directory containing the native executable and sibling gateway')
    parser.add_argument('--output', type=Path,
                        default=Path(os.environ.get('STUDIO_NATIVE_QA_DIR') or tempfile.gettempdir()),
                        help='Artifact base directory (default: STUDIO_NATIVE_QA_DIR or the temporary directory)')
    parser.add_argument('--phase', type=phase_name, default='review',
                        help='Safe short screenshot suffix (default: review)')
    parser.add_argument('--inner', type=Path, help=argparse.SUPPRESS)
    args = parser.parse_args()
    resource.setrlimit(resource.RLIMIT_CORE, (0, 0))
    bundle = args.bundle.expanduser().resolve(strict=True)
    for name in ['codex-thread-studio-gnome', 'codex-thread-studio-gateway']:
        executable = bundle / name
        if not executable.is_file() or not os.access(executable, os.X_OK):
            parser.error('Missing packaged executable: ' + str(executable))
    base = args.output.expanduser().resolve()
    if args.inner:
        root = args.inner.resolve(strict=True)
        if root.parent != base:
            parser.error('Private child root must be inside the explicit output base')
        return inspect(root, bundle, args.phase)
    base.mkdir(exist_ok=True, parents=True)
    root = Path(tempfile.mkdtemp(prefix='interface-' + args.phase + '-', dir=base))
    outputs = load('quality_outputs', REPO / 'scripts/smoke-gnome-outputs.py')
    outputs.runtime.create_profile(root)
    if args.phase in ('git','git-zh'):
        seed_git(root)
    if args.phase in ('map','map-zh'):
        runtime=outputs.runtime
        runtime.fixture.BACKEND,runtime.fixture.OPENCODE_BACKEND=runtime.CODEX,runtime.IDLE_OPENCODE
        api=runtime.fixture.Gateway(bundle/'codex-thread-studio-gateway',root,'codex')
        try:
            topics=[
                ('baseline',None,'核对目标基线','区分旧输入域与当前验收条件','done'),
                ('check','baseline','检查重复和漏识别目标','27 项重复，8 项漏识别需要复核','done'),
                ('reading',None,'阅读体验','在真实报告上重复阅读与定位','notStarted'),
                ('tables','reading','大表格与列选择','分页、可见列、列宽和源行定位','active'),
                ('source','reading','源码与编辑','保存冲突检测与视图切换','notStarted'),
                ('review',None,'用户验收','在 Wayland 下检查交互与可读性','notStarted'),
            ]
            status,value=api.api('/studio/session-map',dict(backend='codex',threadId='target',
                goal='验证 DCDC 需求基线，并改善大文档的阅读体验',
                definitionOfDone='完成条件：保留真实源行映射，翻页与列筛选不打断阅读。',
                structure='hierarchy',items=[dict(id=i,parentId=p,title=t,summary=s,state=state,position=n)
                    for n,(i,p,t,s,state) in enumerate(topics)]))
            assert status==201,(status,value)
        finally:
            api.close()
    if args.phase=='browser':
        runtime=outputs.runtime
        runtime.fixture.BACKEND,runtime.fixture.OPENCODE_BACKEND=runtime.CODEX,runtime.IDLE_OPENCODE
        api=runtime.fixture.Gateway(bundle/'codex-thread-studio-gateway',root,'codex')
        try:
            for i,title in enumerate(['Implementation review','Release notes']):
                record=dict(id='workspace-'+str(i),scope='message',backend='codex',threadId='target',
                            threadTitle='Native target',projectPath=str(root/'project'),turnId='review-turn',
                            itemId='entry-'+str(i),title=title,question='Which changes need attention?',
                            content='## '+title+'\n\nVerify the saved notes alongside the conversation.',
                            note='',tags=['review'],createdAt='2026-12-18T12:00:00Z')
                status,_=api.api('/studio/favorites',record,method='POST')
                assert status==201,status
        finally:
            api.close()
    with sqlite3.connect(root / 'config/codex-thread-studio/studio.sqlite3') as database:
        database.execute("UPDATE session_turn_options SET service_tier='fast' WHERE session_key='codex:target'")
    (root / 'home/Pictures').mkdir(parents=True)
    (root / 'config/user-dirs.dirs').write_text('XDG_PICTURES_DIR="$HOME/Pictures"\n')
    prefs = root / 'config/codex-thread-studio/settings.json'
    chinese = args.phase in ('browser-address-zh','browser-find-zh','visits-zh','map-zh','git-zh','files-zh','templates-zh','cell-search-zh','cell-break-zh','charts-zh','reader-drag-error-zh','composer-keys-zh','mode-menu-zh')
    value = json.loads(prefs.read_text())
    value['language'] = 'zh-CN' if chinese else 'en-US'
    if args.phase in ('browser-address-zh','browser-find-zh','archives-large','map-zh','git-zh','files-zh','templates-zh','cell-search-zh','cell-break-zh','charts-zh','reader-drag-error-zh','composer-keys-zh','mode-menu-zh'):
        value['typography']=dict(uiFontFamily='DejaVu Sans',uiFontSize=20,uiFontWeight=400,
            contentFontFamily='DejaVu Sans',contentFontSize=24,contentFontWeight=400,
            workspaceFontFamily='DejaVu Sans',workspaceFontSize=20,
            codeFontFamily='monospace',codeFontSize=20,codeFontWeight=400,highContrast=True)
    if args.phase in ('browser-address', 'browser-address-zh'):
        value.setdefault('browser', {})['restoreTabs'] = True
    prefs.write_text(json.dumps(value))
    native = dict(selectedBackend='codex', selectedSession='target')
    if args.phase in ('mode-menu','mode-menu-zh'):
        native.update(windowWidth=820,windowHeight=780,sidebarCollapsed=True,maximized=False)
    if args.phase=='templates-zh':
        native.update(windowWidth=640,windowHeight=700,sidebarCollapsed=True)
    if chinese or args.phase=='archives-large':
        native['theme'] = 'dark'
    (root / 'config/codex-thread-studio/gnome.json').write_text(json.dumps(native))
    (root / 'raw-items.json').write_text(json.dumps([
        dict(id='user', type='userMessage', content=[dict(type='text', text='Review the implementation and explain the next steps.')]),
        dict(id='assistant', type='agentMessage', text='## Implementation review\n\nThe backend reuses the existing session and document services.\n\n- Review the changes\n- Open the document beside this conversation\n- Send a follow-up message\n\n```rust\nfn main() { println!("Hello, Studio"); }\n```\n\nSee [the project notes](review.md).')
    ]))
    if args.phase in ('charts','charts-zh'):
        import native_chart
        native_chart.prepare(root)
    elif args.phase in ('reader-drag', 'reader-drag-table', 'reader-drag-error', 'reader-drag-error-zh'):
        import native_reader_drag
        source = native_reader_drag.TABLE if args.phase == 'reader-drag-table' else native_reader_drag.SOURCE
        (root/'project/review.md').write_text(source)
    elif args.phase in ('cell-break', 'cell-break-zh'):
        import long_cell
        (root / 'project/review.md').write_bytes(long_cell.document(long_cell.split_value(chinese)))
    elif args.phase in ('long-cell', 'cell-search', 'cell-search-zh'):
        import long_cell
        content = None if args.phase == 'long-cell' else long_cell.search_value()
        (root / 'project/review.md').write_bytes(long_cell.document(content))
    else:
        (root / 'project/review.md').write_text(REVIEW_SOURCE)
    if args.phase=='formulas':
        (root / 'project/formulas.md').write_text(FORMULA_SOURCE)
    (root / 'project/paging.md').write_text('# Table paging\n\n'+('Context before the final table.\n\n'*18)+'| Task | Status |\n|---|---|\n'+''.join('| row-'+str(i)+' | Review |\n' for i in range(1,52)))
    # Long enough to make the matching source invisible in the 160-character snippet.
    columns = ['Requirement', 'Owner', 'Release', 'Priority', 'State', 'Component',
               'Platform', 'Cycle', 'Source', 'Review', 'Verification', 'Decision']
    (root / 'project/verification.md').write_text(
        '# Release verification\n\n| ' + ' | '.join(columns) + ' |\n|' + '---|'*len(columns) + '\n' +
        ''.join(f'| Power control {i:03} | Firmware | December | High | Reviewed | Power management '
                '| Ubuntu 26.04 | Monthly | Integration tests | Release candidate | '
                f'Verified on Wayland | {"Ready for rollout" if i == 63 else "Under review"} |\n'
                for i in range(1, 135)))
    for name, code in zip(('fake-codex.py', 'fake-opencode.py'), outputs.providers()):
        if args.phase in ('reader-drag-error', 'reader-drag-error-zh') and name == 'fake-opencode.py':
            # Let the first stream end normally after selection. Refuse retries.
            branch = "        if path=='/global/event':"
            assert code.count(branch) == 1
            code = code.replace(branch, branch + """
            if (root/'disconnect-stream').exists():
                return self.response({}, 502)""")
            loop = "                while True:\n                    path=root/'output-navigation-events.json'"
            assert code.count(loop) == 1
            code = code.replace(loop, """                while True:
                    if (root/'disconnect-stream').exists():
                        return
                    path=root/'output-navigation-events.json'""")
        if args.phase in ('turn-order','reader-drag-error','composer-keys','composer-keys-zh') and name=='fake-codex.py':
            import native_turn_order
            code = native_turn_order.provider(code)
        if args.phase=='archives-mixed' and name=='fake-opencode.py':
            (root/'expected-user.txt').write_text('OpenCode private question')
            (root/'expected-assistant.txt').write_text('OpenCode private answer')
        if args.phase in ('browser','archives-large','archives-mixed','archives-pages') and name=='fake-codex.py':
            code=outputs.history.replace_region(code,"    elif method=='thread/list':",
                                                "    elif method in ('thread/read','thread/resume'):",ARCHIVE_PROVIDER)
            # The catalog deliberately predates the latest title from read and resume.
            code=code.replace('def summary(identity):',"""def summary(identity):
    if identity=='archived-review':
        return {**summary('target'),'id':identity,'name':'Release readiness review','updatedAt':1797542100}""",1)
            code=code.replace("SOURCES if session=='target' else []",
                              "SOURCES if session=='target' else ARCHIVE_ITEMS if session=='archived-review' else []")
            code=code.replace("for raw in sys.stdin:",r"""
ARCHIVE_ITEMS=[
    {'id':'review-question','type':'userMessage','content':[{'type':'text','text':'Which checks passed before we archived this release?'}]},
    {'id':'review-answer','type':'agentMessage','text':'## Verification summary\n\nThe release was tested on Ubuntu 26.04 under GNOME Wayland.\n\n| Workflow | Result |\n|---|---|\n| Restore the selected conversation | Passed |\n| Preserve unsent messages | Passed |\n| Keep document position | Passed |\n\nPhysical display scaling still needs a manual check.'}
]
for raw in sys.stdin:""",1)
        p = root / name; p.write_text(code); p.chmod(0o700)
    env = dict(os.environ, HOME=str(root / 'home'),
        CODEX_THREAD_STUDIO_CODEX_BIN=str(root / 'fake-codex.py'),
        CODEX_THREAD_STUDIO_OPENCODE_BIN=str(root / 'fake-opencode.py'),
        CODEX_THREAD_STUDIO_BACKENDS_CONFIG=str(root / 'config/codex-thread-studio/backends.json'),
        CODEX_HOME=str(root / 'codex'), XDG_CONFIG_HOME=str(root / 'config'),
        XDG_DATA_HOME=str(root / 'data'), XDG_CACHE_HOME=str(root / 'cache'),
        READER_CACHE_DIR=str(root / 'reader-cache'), GDK_BACKEND='wayland',
        GTK_A11Y='atspi', GTK_USE_PORTAL='1', GIO_USE_VFS='local', GIO_USE_VOLUME_MONITOR='unix')
    if args.phase in ('files','files-zh'):
        shell=root/'private-shell'
        shell.write_text('#!/bin/sh\nprintf "%s" "$$" > "$HOME/terminal.pid"\nexec /bin/sh\n')
        shell.chmod(0o700)
        env.update(SHELL=str(shell),ENV='',BASH_ENV='',HISTFILE='/dev/null',PS1='project $ ')
        project=root/'project'
        (project/'validation').mkdir()
        (project/'annotations.csv').write_text('Requirement,Status\nDCDC-1297561,Reviewed\n')
        (project/'validation'/'coverage.review.md').write_text('# Coverage\n\nValidation report.\n')
        (project/'.private.md').write_text('Hidden')
        (project/'settings.txt').write_text('Native fixture')
    if args.phase in ('git','git-zh'):
        env.update(GIT_CONFIG_GLOBAL='/dev/null',GIT_CONFIG_SYSTEM='/dev/null')
    for key in list(env):
        if key.startswith('STUDIO_GNOME_SMOKE_') or key in ('CODEX_THREAD_STUDIO_GATEWAY_BIN', 'AT_SPI_BUS_ADDRESS', 'STUDIO_OWNED_MUTTER_INPUT'):
            env.pop(key)
    print('Review root:', root, flush=True)
    def run(private):
        subprocess.run(['dbus-run-session', '--', sys.executable, str(Path(__file__).resolve()),
                        str(bundle), '--output', str(base), '--phase', args.phase, '--inner', str(root)],
                       env=private, cwd=root, check=True, timeout=150)

    if args.phase.startswith('reader-drag') or args.phase in ('browser','archives-large','map','map-zh','git','git-zh','files','files-zh','templates','templates-zh','charts','charts-zh','mode-menu','mode-menu-zh'):
        # Use a private PipeWire socket for the popup surface. Never use the
        # logged-in user's screen or audio session.
        with isolated_environment(env, headless=True) as private:
            private['PIPEWIRE_RUNTIME_DIR'] = private['XDG_RUNTIME_DIR']
            private.pop('PIPEWIRE_REMOTE', None)
            private.pop('DBUS_SESSION_BUS_ADDRESS', None)
            private['XDG_STATE_HOME'] = str(root/'state')
            with (root/'pipewire.log').open('w') as log:
                pipe = subprocess.Popen(['pipewire'], env=private, cwd=root, stdout=log, stderr=log)
                try:
                    deadline = time.monotonic()+6
                    while not (Path(private['XDG_RUNTIME_DIR'])/'pipewire-0').is_socket():
                        if pipe.poll() is not None or time.monotonic() > deadline:
                            raise RuntimeError('Private PipeWire did not start')
                        time.sleep(.04)
                    # Only link streams on this private socket. No hardware
                    # discovery, physical audio or camera profile.
                    policy = subprocess.Popen(['wireplumber', '-p', 'policy'], env=private,
                                              cwd=root, stdout=log, stderr=log)
                    try:
                        run(private)
                    finally:
                        policy.terminate()
                        policy.wait(timeout=6)
                finally:
                    pipe.terminate()
                    pipe.wait(timeout=6)
    else:
        with isolated_environment(env, headless=True) as private:
            run(private)


def inspect(root, bundle, phase):
    chinese = phase in ('browser-address-zh','browser-find-zh','visits-zh','map-zh','git-zh','files-zh','templates-zh','cell-search-zh','cell-break-zh','charts-zh','reader-drag-error-zh','composer-keys-zh','mode-menu-zh')
    send = '发送' if chinese else 'Send'
    prompt = '输入消息。' if chinese else 'Write a message.'
    from gi.repository import GLib
    outputs = load('quality_outputs', REPO / 'scripts/smoke-gnome-outputs.py')
    monitor='1280x850' if phase in ('browser-address-zh','browser-find-zh','archives-large','map-zh','git-zh','files-zh','templates-zh','cell-search-zh','cell-break-zh','charts-zh','reader-drag-error-zh','composer-keys-zh') else '1600x1000'
    if phase in ('mode-menu','mode-menu-zh'):
        monitor='1280x900'
    with owned_gnome_shell(root, monitors=(monitor,)) as (shell, input):
        input.enable_clipboard_reader()
        def keys(codes):
            for key in codes: input.call('NotifyKeyboardKeysym', GLib.Variant('(ub)', (key, True)))
            time.sleep(.08)
            for key in reversed(codes): input.call('NotifyKeyboardKeysym', GLib.Variant('(ub)', (key, False)))
        with (root / 'app.log').open('w') as log:
            child = subprocess.Popen([str(bundle / 'codex-thread-studio-gnome')], env=dict(os.environ), cwd=root, stdout=log, stderr=log)
            try:
                client = Client(child)
                def focus(node):
                    input.focus_only_window()
                    for _ in range(80):
                        node.clear_cache()
                        if node.get_state_set().contains(client.api.StateType.FOCUSED):return
                        keys([0xff09])
                    raise RuntimeError('Control is not reachable through the native Tab chain: '+node.get_name())
                client.wait('application mapped', client.application)
                client.wait('conversation controls', lambda: client.find(lambda n: n.get_name()==send and client.showing(n)), seconds=40)
                time.sleep(2)
                if phase not in ('mode-menu','mode-menu-zh'):
                    keys([0xffeb, 0xff52])
                time.sleep(.6)
                shots=[]; samples=[]
                def shot(name):
                    before=set((root/'home').rglob('*.png'))
                    if phase.startswith('reader-drag') or name.startswith(('git-','files-','templates-','settings-','chart-settings','column-picker-','mode-menu-')) or name in ('map-actions','map-topic','workspace-menu','workspace-visible','workspace-counts','workspace-capped'):
                        capture_popover(root, shell, root/'home'/(name+'.png'))
                    else:
                        keys([0xffe9, 0xff61])
                    deadline=time.monotonic()+15
                    while time.monotonic()<deadline:
                        found=next((p for p in (root/'home').rglob('*.png') if p not in before and p.stat().st_size>24),None)
                        if found:
                            dest=root/(name+'.png'); shutil.copy2(found,dest); shots.append(str(dest))
                            (root/'screenshots.json').write_text(json.dumps(shots,indent=2))
                            controls=[]
                            names={'Close','Minimize','Maximize','Main menu','Send','Stop','Queue','Continue','Open document','Close document','Toggle session sidebar'}
                            for node in client.tree():
                                if client.showing(node) and (node.get_name() in names or node.get_name().startswith('Write a message.')):
                                    component=node.get_component_iface()
                                    if component:
                                        b=component.get_extents(client.api.CoordType.WINDOW)
                                        controls.append(dict(name=node.get_name(),role=node.get_role_name(),x=b.x,y=b.y,width=b.width,height=b.height))
                            samples.append(dict(name=name,controls=controls))
                            (root/'control-geometry.json').write_text(json.dumps(samples,ensure_ascii=False,indent=2))
                            return
                        time.sleep(.1)
                    raise RuntimeError('GNOME screenshot timed out: '+name)
                client.wait('effective Fast visible without opening overflow', lambda: client.find(lambda n: n.get_name() == 'Fast' and n.get_role_name() == 'label' and client.showing(n)))
                if phase not in ('browser','git','git-zh','files','files-zh','templates','templates-zh'):
                    shot('conversation-'+phase)
                (root/'conversation-accessibility.json').write_text(json.dumps(client.describe(),ensure_ascii=False,indent=2))
                composer=client.wait('composer',lambda:client.find(lambda n:n.get_name().startswith(prompt) and n.get_role_name()=='text' and client.showing(n)))
                # GTK/Wayland intentionally does not expose global coordinates;
                # reach the editor through the real native keyboard focus chain.
                focus(composer)
                for character in 'interface review': keys([ord(character)])
                client.wait('ordinary keyboard draft',lambda:client.contents(composer)=='interface review')
                if phase in ('composer-keys', 'composer-keys-zh'):
                    import native_composer_keys
                    try:
                        result = native_composer_keys.exercise(root, bundle, client, composer, outputs.runtime, shot, keys, chinese)
                    except Exception:
                        shot('composer-failure')
                        raise
                    print(json.dumps(result),flush=True)
                    return
                if phase == 'turn-order':
                    import native_turn_order
                    result = native_turn_order.exercise(root, client, composer, outputs.runtime, shot)
                    print(json.dumps(result), flush=True)
                    return
                if phase in ('templates','templates-zh'):
                    try:
                        result=check_templates(root,client,composer,shot,keys,chinese,input)
                    except Exception:
                        if child.poll() is not None:
                            raise
                        (root/'templates-accessibility.json').write_text(json.dumps(client.describe(),ensure_ascii=False))
                        shot('templates-failure')
                        raise
                    assert not outputs.runtime.starts(root)
                    (root/'templates.json').write_text(json.dumps(result,indent=2))
                    print(json.dumps(result),flush=True)
                    return
                if phase in ('files','files-zh'):
                    try:
                        result=check_files(root,client,composer,shot,keys,chinese,input)
                    except Exception:
                        if child.poll() is not None:
                            raise
                        (root/'files-accessibility.json').write_text(json.dumps(client.describe(),ensure_ascii=False))
                        shot('files-failure')
                        raise
                    assert not outputs.runtime.starts(root)
                    (root/'files.json').write_text(json.dumps(result,indent=2))
                    print(json.dumps(result),flush=True)
                    return
                if phase in ('git','git-zh'):
                    try:
                        result=check_git(root,client,composer,shot,keys,chinese)
                    except Exception:
                        (root/'git-accessibility.json').write_text(json.dumps(client.describe(),ensure_ascii=False))
                        shot('git-failure')
                        raise
                    assert not outputs.runtime.starts(root)
                    (root/'git.json').write_text(json.dumps(result,indent=2))
                    print(json.dumps(result),flush=True)
                    return
                if phase in ('map','map-zh'):
                    try:
                        result=check_session_map(client,composer,shot,keys,chinese)
                    except Exception:
                        (root/'map-accessibility.json').write_text(json.dumps(client.describe(),ensure_ascii=False))
                        raise
                    assert not outputs.runtime.starts(root)
                    (root/'map.json').write_text(json.dumps(result,indent=2))
                    print(json.dumps(result),flush=True)
                    return
                if phase=='archives-pages':
                    result=check_archive_pages(root,client,composer,shot,keys,input)
                    assert not outputs.runtime.starts(root)
                    (root/'pages.json').write_text(json.dumps(result,indent=2))
                    print(json.dumps(result),flush=True)
                    return
                if phase=='archives-mixed':
                    try:
                        result=check_mixed_archive(root,client,composer,shot)
                    except Exception:
                        (root/'mixed-accessibility.json').write_text(json.dumps(client.describe(),ensure_ascii=False))
                        raise
                    assert not outputs.runtime.starts(root)
                    (root/'mixed.json').write_text(json.dumps(result,indent=2))
                    print(json.dumps(result),flush=True)
                    return
                if phase=='archives-large':
                    def visible(name):
                        return client.find(lambda n:n.get_name()==name and client.showing(n))
                    result=check_archives(root,outputs,client,shot,composer,'interface review',
                                          lambda:client.click('Local workspace'),visible)
                    assert not outputs.runtime.starts(root)
                    (root/'archives.json').write_text(json.dumps(result,indent=2))
                    print(json.dumps(result),flush=True)
                    return
                if phase in ('browser-find', 'browser-find-zh', 'browser-address', 'browser-address-zh'):
                    if phase.startswith('browser-address'):
                        import native_browser_address as browser_test
                        name = 'address'
                    else:
                        import native_browser_find as browser_test
                        name = 'find'
                    try:
                        result = browser_test.exercise(root, client, composer, keys, shot, chinese)
                    except Exception:
                        (root/f'{name}-accessibility.json').write_text(json.dumps(client.describe(), ensure_ascii=False))
                        raise
                    assert not outputs.runtime.starts(root)
                    (root/f'browser-{name}.json').write_text(json.dumps(result, indent=2))
                    print(json.dumps(result), flush=True)
                    return
                if phase == 'browser':
                    try:
                        result = check_browser(root, outputs, client, keys, focus, shot, composer, input)
                    except Exception:
                        (root/'browser-accessibility.json').write_text(json.dumps(client.describe(), ensure_ascii=False))
                        raise
                    assert not outputs.runtime.starts(root)
                    (root/'browser.json').write_text(json.dumps(result, indent=2))
                    print(json.dumps(result), flush=True)
                    return
                if phase in ('visits', 'visits-zh'):
                    from reader_links import check
                    check(root, bundle, client, input, keys, focus, shot, composer, click_window_rect, chinese)
                    assert not outputs.runtime.starts(root)
                    print((root/'visits.json').read_text().replace('\n',''),flush=True)
                    return
                if phase=='formulas':
                    check_formulas(root,bundle,client,composer,shot,'light')
                subprocess.run([str(bundle / 'codex-thread-studio-gnome'), str(root/'project/review.md')],check=True,timeout=15,capture_output=True)
                client.wait('document opened',lambda:client.find(lambda n:n.get_name()==('关闭文档' if chinese else 'Close document') and client.showing(n)),seconds=30)
                time.sleep(1)
                if phase in ('mode-menu','mode-menu-zh'):
                    import native_mode_menu
                    try:
                        native_mode_menu.exercise(client, shot, keys, chinese)
                    except Exception:
                        shot('mode-menu-failure')
                        raise
                    assert client.contents(composer)=='interface review'
                    assert (root/'project/review.md').read_text()==REVIEW_SOURCE
                    assert not outputs.runtime.starts(root)
                    print(json.dumps(dict(ok=True, chinese=chinese, draft=True, unchanged=True,
                        readingModes=True, keyboardSource=True, checkedStates=True,
                        alignedRows=True, preservedEdits=True, noModelTurns=True)), flush=True)
                    return
                if phase in ('charts','charts-zh'):
                    import native_chart
                    native_chart.exercise(root, bundle, client, composer, shot, chinese, keys, input)
                    assert not outputs.runtime.starts(root)
                    print(json.dumps(dict(ok=True, chinese=chinese, draft=True, unchanged=True,
                        inlineTable=True, inlineCsv=True, columns=True, chartClipboard=True, noModelTurns=True,
                        columnDraft=True, restoredAfterEscape=True, equalSizeProjection=True,
                        literalColumnSearch=True, globalSelectAll=True)), flush=True)
                    return
                if phase in ('reader-drag', 'reader-drag-table', 'reader-drag-error', 'reader-drag-error-zh'):
                    import native_reader_drag
                    try:
                        result = native_reader_drag.exercise(root, client, input, keys, shot,
                            click_window_rect, composer, phase, chinese, outputs.runtime)
                    except Exception:
                        shot('reader-drag-failure')
                        raise
                    print(json.dumps(result),flush=True)
                    return
                if phase in ('cell-break', 'cell-break-zh'):
                    import long_cell
                    try:
                        result = long_cell.split_search(client, input, keys, shot, chinese)
                    except Exception:
                        shot('split-failure')
                        raise
                    assert client.contents(composer) == 'interface review'
                    assert (root/'project/review.md').read_bytes() == long_cell.document(long_cell.split_value(chinese))
                    assert not outputs.runtime.starts(root)
                    result.update(ok=True, draftRetained=True, unchanged=True, noModelTurns=True)
                    print(json.dumps(result),flush=True)
                    return
                if phase in ('long-cell', 'cell-search', 'cell-search-zh'):
                    import long_cell
                    def capture(name):
                        time.sleep(.45)
                        shot(name)
                    if phase == 'long-cell':
                        result = long_cell.interact(client, input, sdk=False, capture=capture)
                        result['search'] = long_cell.search(
                            client, input, focus, keys, capture, chinese, stress=True)
                    else:
                        result = long_cell.search(client, input, focus, keys, capture, chinese)
                    assert client.contents(composer) == 'interface review'
                    content = None if phase == 'long-cell' else long_cell.search_value()
                    assert (root/'project/review.md').read_bytes() == long_cell.document(content)
                    assert not outputs.runtime.starts(root)
                    result.update(ok=True, draftRetained=True, unchanged=True)
                    (root/(phase+'.json')).write_text(json.dumps(result, indent=2))
                    print(json.dumps(result), flush=True)
                    return
                def small_table_visible():
                    metrics=[]
                    for name in ['Session navigation','Conversation layout','Document reading']:
                        node=client.find(lambda n:n.get_name()==name and n.get_role_name()=='label' and client.showing(n))
                        if not node:return False
                        parent=node
                        for _ in range(18):
                            if parent is None:return False
                            if parent.get_role_name()=='scroll pane':break
                            parent=parent.get_parent()
                        else:return False
                        cell=node.get_component_iface().get_extents(client.api.CoordType.WINDOW)
                        viewport=parent.get_component_iface().get_extents(client.api.CoordType.WINDOW)
                        if cell.height<=0 or cell.y<viewport.y-1 or cell.y+cell.height>viewport.y+viewport.height+1:return False
                        metrics.append(dict(text=name,y=cell.y,height=cell.height,viewportY=viewport.y,viewportHeight=viewport.height))
                    return metrics
                visible=client.wait('all three small-table rows actually visible',small_table_visible)
                (root/'small-table-visibility.json').write_text(json.dumps(visible,indent=2))
                check_references(root, client, input, keys, focus, shot, phase)
                def marked_preview():
                    return client.find(lambda n:n.get_name()=='Preview' and n.get_role_name()=='text'
                        and client.showing(n) and 'comfortable to read' in (client.contents(n) or ''))
                doc=client.wait('Preview ready to annotate',marked_preview)
                text=doc.get_text_iface()
                begin=client.contents(doc).index('comfortable to read')
                assert client.api.Text.add_selection(text,begin,begin+len('comfortable to read'))
                client.workspace_action('Comment on selected text', 'Close document')
                def selected_note():
                    return client.find(lambda n:n.get_name()=='Comment text' and client.showing(n) and client.sensitive(n))
                note=client.wait('Preview note editor',selected_note)
                client.edit(note,'Check line spacing at larger font sizes.')
                client.click('Save')
                client.wait('saved annotation',lambda:client.text('Saved comments'))
                time.sleep(.45)
                shot('comment-edit-'+phase)
                client.click('Open source')
                doc=client.wait('annotated document restored',marked_preview)
                client.wait('exact annotation caret',lambda:client.api.Text.get_caret_offset(doc.get_text_iface())==begin)
                time.sleep(.5)
                rect=client.api.Text.get_character_extents(doc.get_text_iface(),begin,client.api.CoordType.WINDOW)
                viewport=doc.get_component_iface().get_extents(client.api.CoordType.WINDOW)
                assert rect.height>0 and viewport.y<=rect.y and rect.y+rect.height<=viewport.y+viewport.height, (
                    'Saved passage must be visible after opening its source',rect.y,rect.height,viewport.y,viewport.height)
                shot('document-'+phase)
                client.click('Table of contents')
                time.sleep(.4)
                def outline_row():
                    return client.find(lambda n:n.get_role_name()=='label' and n.get_name()=='Tasks' and client.showing(n))
                row=client.wait('outline heading',outline_row)
                box=row.get_component_iface().get_extents(client.api.CoordType.WINDOW)
                frame=client.find(lambda n:n.get_role_name()=='frame' and client.showing(n))
                bounds=frame.get_component_iface().get_extents(client.api.CoordType.WINDOW)
                for delta in [(10000.,10000.),(box.x+box.width/2-1599.,1.-bounds.height+box.y+box.height/2)]:
                    input.call('NotifyPointerMotionRelative',GLib.Variant('(dd)',delta))
                    time.sleep(.15)
                time.sleep(.45)
                assert client.api.Text.get_caret_offset(marked_preview().get_text_iface())==begin,'Opening or hovering the outline moved the caret'
                shot('outline-'+phase)
                for attempt in range(2):
                    if attempt:
                        assert client.api.Text.set_caret_offset(marked_preview().get_text_iface(),begin)
                    click_window_rect(client,input,box,272)
                    def at_tasks():
                        view=marked_preview()
                        if not view:return False
                        pos=client.api.Text.get_caret_offset(view.get_text_iface())
                        return client.contents(view)[pos:].startswith('Tasks')
                    client.wait('explicit outline heading jump '+str(attempt),at_tasks,seconds=6)
                    time.sleep(.45)
                (root/'outline-navigation.json').write_text(json.dumps(dict(ok=True,retainedPosition=begin,activations=2)))
                client.click('Table of contents')
                time.sleep(.3)
                (root/'document-accessibility.json').write_text(json.dumps(client.describe(),ensure_ascii=False,indent=2))
                keys([0xffeb,0xff54])
                time.sleep(.7)
                shot('document-normal-'+phase)
                client.click('Close document')
                client.wait('document actually closed',lambda:not client.find(lambda n:n.get_name()=='Close document' and client.showing(n)))
                time.sleep(.35)
                composer=client.wait('composer after document close',lambda:client.find(lambda n:n.get_name().startswith('Write a message.') and n.get_role_name()=='text' and client.showing(n)))
                client.wait('draft retained after document close',lambda:client.contents(composer)=='interface review')
                shot('conversation-normal-'+phase)
                for tool in ('Favorites', 'Comments'):
                    close='Close '+tool.lower()
                    client.click('View session favorites' if tool=='Favorites' else tool+'…')
                    def controls():
                        return [n for n in client.tree() if n.get_name()==close and client.showing(n) and n.get_role_name()=='button']
                    client.wait(tool+' opened',controls)
                    time.sleep(.5)
                    assert len(controls())==1, (tool,'ambiguous close')
                    assert client.showing(composer) and client.contents(composer)=='interface review'
                    shot(tool.lower()+'-'+phase)
                    client.click(close)
                    client.wait(tool+' closed',lambda:not controls())
                    time.sleep(.35)
                    assert client.contents(composer)=='interface review'
                # Real end-of-document paging, not simulated row-height math.
                keys([0xffeb,0xff52]);time.sleep(.4)
                subprocess.run([str(bundle/'codex-thread-studio-gnome'),str(root/'project/paging.md')],check=True,timeout=15,capture_output=True)
                preview=client.wait('paging Preview',lambda:client.find(lambda n:n.get_name()=='Preview' and n.get_role_name()=='text' and client.showing(n) and (client.contents(n) or '').startswith('Table paging')))
                focus(preview);keys([0xffe3,0xff57]);time.sleep(.8)
                next_button=client.wait('next table page',lambda:client.find(lambda n:n.get_name()=='Next table page' and n.get_role_name()=='button' and client.showing(n) and client.sensitive(n)))
                def table_position(node):
                    node.clear_cache()
                    b=node.get_component_iface().get_extents(client.api.CoordType.WINDOW)
                    return dict(x=b.x,y=b.y,width=b.width,height=b.height)
                def same_position(first,current):
                    assert all(abs(first[k]-current[k])<=1 for k in ('x','y','width','height')), (
                        'Table paging moved the next-page button',first,current)
                first=table_position(next_button)
                assert first['y']>0 and first['height']>0,first
                shot('paging-first-'+phase)
                client.activate(next_button)
                client.wait('last actual row',lambda:client.find(lambda n:n.get_name()=='row-51' and n.get_role_name()=='label' and client.showing(n)))
                time.sleep(.4)
                client.wait('single final row range',lambda:client.text('51 of 51 rows'))
                last=table_position(next_button)
                same_position(first,last)
                shot('paging-last-'+phase)
                client.click('Previous table page')
                client.wait('first actual row restored',lambda:client.find(lambda n:n.get_name()=='row-1' and n.get_role_name()=='label' and client.showing(n)))
                time.sleep(.4)
                restored=table_position(next_button)
                same_position(first,restored)
                field=client.wait('editable table page',lambda:client.find(lambda n:
                    n.get_name()=='Go to page (Enter)' and n.get_role_name()=='text'
                    and client.showing(n) and client.within(n,next_button.get_parent())))
                rect=field.get_component_iface().get_extents(client.api.CoordType.WINDOW)
                click_window_rect(client,input,rect,272)
                def enter_page(number):
                    keys([0xffe3,ord('a')])
                    keys([ord(number)])
                    keys([0xff0d])
                enter_page('9')
                client.wait('invalid page reset',lambda:client.contents(field)=='1',seconds=5)
                enter_page('2')
                client.wait('typed last page',lambda:client.find(lambda n:n.get_name()=='row-51'
                    and n.get_role_name()=='label' and client.showing(n)),seconds=6)
                typed=table_position(next_button)
                same_position(first,typed)
                enter_page('1')
                client.wait('typed first page',lambda:client.find(lambda n:n.get_name()=='row-1'
                    and n.get_role_name()=='label' and client.showing(n)),seconds=6)
                (root/'table-paging-position.json').write_text(json.dumps(dict(
                    first=first,last=last,restored=restored,typed=typed,invalidReset=True),indent=2))
                focus(preview)
                iface=preview.get_text_iface()
                count=client.api.Text.get_character_count(iface)
                keys([0xffe3,0xff57]);keys([0xffe3,0xffe1,0xff50])
                client.wait('native ShiftCtrlHome selection',lambda:client.api.Text.get_n_selections(iface)==1)
                selected=client.api.Text.get_selection(iface,0)
                assert (selected.start_offset,selected.end_offset)==(0,count),(selected.start_offset,selected.end_offset,count)
                keys([0xffe3,0xff50]);keys([0xffe3,0xffe1,0xff57])
                client.wait('native ShiftCtrlEnd selection',lambda:client.api.Text.get_n_selections(iface)==1)
                selected=client.api.Text.get_selection(iface,0)
                assert (selected.start_offset,selected.end_offset)==(0,count)
                keys([0xffe3,ord('c')])
                copied=input.clipboard_text()
                assert 'row-51' in copied and 'Table paging' in copied,copied[-250:]
                shot('selection-across-table-'+phase)
                keys([0xffe3,0xff57]);time.sleep(.2)
                assert client.api.Text.get_caret_offset(iface)==count
                assert client.api.Text.get_n_selections(iface)==0
                shot('object-caret-'+phase)
                (root/'native-keyboard-selection.json').write_text(json.dumps(dict(characters=count,selection=[selected.start_offset,selected.end_offset],copiedBytes=len(copied.encode()),tableLastRowCopied=True,caretRestored=True),indent=2))
                contents=client.contents(preview)
                target=contents.rfind('Context before the final table.')+len('Context before the final table.')
                assert target>=len('Context before the final table.')
                iface=preview.get_text_iface()
                before_offset=client.api.Text.get_caret_offset(iface)
                assert client.api.Text.set_caret_offset(iface,target)
                time.sleep(.3)
                after_offset=client.api.Text.get_caret_offset(iface)
                assert after_offset==target,(after_offset,target)
                after_caret=table_position(next_button)
                same_position(restored,after_caret)
                shot('caret-in-text-'+phase)
                (root/'caret-confirmation.json').write_text(json.dumps(dict(beforeOffset=before_offset,afterOffset=after_offset,tableBefore=restored,tableAfter=after_caret),indent=2))
                client.click('Main menu')
                time.sleep(.4)
                (root/'menu-accessibility.json').write_text(json.dumps(client.describe(),ensure_ascii=False,indent=2))
                client.wait('Git Review remains available',lambda:client.find(lambda n:n.get_name()=='Git Review' and n.get_role_name()=='menu item' and client.showing(n)))
                assert not client.find(lambda n:n.get_name()=='Compare Markdown files' and client.showing(n))
                dark=client.wait('dark appearance menu item',lambda:client.find(lambda n:n.get_name()=='Dark appearance' and n.get_role_name()=='menu item'))
                for _ in range(80):
                    dark.clear_cache()
                    if dark.get_state_set().contains(client.api.StateType.FOCUSED):break
                    keys([0xff54])
                else:raise RuntimeError('Dark appearance is not keyboard-reachable in Main menu')
                keys([0x20])
                client.wait('dark appearance persisted',lambda:json.loads((root/'config/codex-thread-studio/gnome.json').read_text()).get('theme')=='dark')
                time.sleep(.6)
                shot('document-dark-'+phase)
                client.click('Close document')
                client.wait('dark document actually closed',lambda:not client.find(lambda n:n.get_name()=='Close document' and client.showing(n)))
                time.sleep(.35)
                shot('conversation-dark-'+phase)
                if phase=='formulas':
                    check_formulas(root,bundle,client,composer,shot,'dark')
                subprocess.run([str(bundle/'codex-thread-studio-gnome'), str(root/'project/review.md')],
                               check=True, timeout=15, capture_output=True)
                client.wait('SVG in dark appearance', lambda: client.find(lambda n: n.get_name() == 'Inspect svg diagram'
                    and client.sensitive(n) and client.showing(n)))
                time.sleep(.5)
                shot('svg-dark-'+phase)
                doc=client.wait('dark annotated preview',marked_preview)
                rect=client.api.Text.get_character_extents(doc.get_text_iface(),begin+4,client.api.CoordType.WINDOW)
                click_window_rect(client,input,rect,272)
                client.wait('open highlighted note',lambda:selected_note() and client.contents(selected_note())=='Check line spacing at larger font sizes.',seconds=6)
                time.sleep(.45)
                shot('comment-edit-dark-'+phase)
                client.click('Close comments')
                client.wait('back to dark annotated preview',marked_preview)
                (root/'comment-marks.json').write_text(json.dumps(dict(ok=True,previewCaret=begin,click=True,retainedDraft=client.contents(composer)=='interface review')))
                assert client.contents(composer) == 'interface review'
                client.click('Close document')
                client.wait('annotated document closed',lambda:not client.find(lambda n:n.get_name()=='Close document' and client.showing(n)))
                subprocess.run([str(bundle/'codex-thread-studio-gnome'),str(root/'project/verification.md')],check=True,timeout=15,capture_output=True)
                client.wait('wide table', lambda:client.text('Columns 12/12'))
                client.click('Search document')
                field=client.wait('outline search',lambda:client.find(lambda n:client.showing(n)
                    and n.get_name()=='Search exact source text' and n.get_editable_text_iface()))
                focus(field)
                client.edit(field,'Ready for rollout')
                keys([0xff0d])
                time.sleep(.5)
                (root/'table-search-controls.json').write_text(json.dumps(client.describe(), ensure_ascii=False, indent=2))
                hit=client.wait('wide search result',lambda:client.find(lambda n:n.get_role_name()=='button'
                    and n.get_name().startswith('67 · ') and client.showing(n)))
                client.activate(hit)
                client.wait('numbered second page',lambda:client.text('43–84 of 134 rows'))
                client.wait('last column on next page',lambda:client.find(lambda n:n.get_role_name()=='label'
                    and n.get_name()=='Ready for rollout' and client.showing(n)))
                time.sleep(.8)
                shot('table-search-dark-'+phase)
                assert client.contents(composer)=='interface review'
                client.click('Close document')
                (root/'screenshots.json').write_text(json.dumps(shots,indent=2))
                assert len(shots) == (22 if phase=='formulas' else 20), ('Missing visual review screenshots', shots)
                assert not outputs.runtime.starts(root), 'Interface review unexpectedly sent a Codex prompt'
                requests = root/'opencode-requests.jsonl'
                if requests.exists():
                    assert not any(json.loads(line)['path'].endswith(('/prompt_async', '/command'))
                                   for line in requests.read_text().splitlines()), 'Interface review unexpectedly sent an OpenCode prompt'
                result = dict(checksPassed=True, visualReviewRequired=True, effectiveFastCue=True,
                              bundle=str(bundle), phase=phase, artifacts=str(root), screenshots=shots,
                              scope='Actual native package; private generated profiles/data and mock providers only. Checks passed; PNG review is still required for UI acceptance.')
                (root/'interface.json').write_text(json.dumps(result,indent=2))
                print(json.dumps(result),flush=True)
            finally:
                if child.poll() is None:
                    child.terminate()
                    try:child.wait(timeout=12)
                    except subprocess.TimeoutExpired:child.kill();child.wait(timeout=5)

if __name__ == '__main__': main()
