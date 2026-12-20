"""Bounded AT-SPI queries/actions restricted to one owned native process."""
import json
import time
from pathlib import Path


class ProcessPeer:
    """Observe a bus-activated fixture process without claiming PID reuse."""
    def __init__(self, pid, executable):
        self.pid = pid
        self.executable = Path(executable).resolve(strict=True)
        self.started = self.identity()
        assert self.started is not None
        assert Path('/proc', str(pid), 'exe').resolve(strict=True) == self.executable

    def identity(self):
        try:
            fields = Path('/proc', str(self.pid), 'stat').read_text().rsplit(')', 1)[1].split()
            return None if fields[0] == 'Z' else fields[19]
        except OSError:
            return None

    def poll(self):
        return None if self.identity() == self.started else 1

    @property
    def returncode(self):
        # Not a child of this fixture; only termination is observable.
        return self.poll()


class Client:
    def __init__(self,process,iterate=None):
        import gi
        gi.require_version('Atspi','2.0')
        from gi.repository import Atspi,GLib
        self.api,self.glib,self.process=Atspi,GLib,process
        self.iterate=iterate or (lambda:None)
        Atspi.init();Atspi.set_timeout(1500,1500)
    def application(self):
        desktop=self.api.get_desktop(0)
        for index in range(desktop.get_child_count()):
            app=desktop.get_child_at_index(index)
            if app and app.get_process_id()==self.process.pid:return app
    def tree(self):
        pending=[self.application()];result=[]
        while pending:
            node=pending.pop()
            if node is None:continue
            if len(result)>=2500:raise RuntimeError('Owned accessibility tree exceeded its bound')
            try:
                node.clear_cache();result.append(node)
                pending.extend(node.get_child_at_index(i) for i in reversed(range(node.get_child_count())))
            except self.glib.Error:continue
        return result
    def find(self,predicate):
        for node in self.tree():
            try:
                if predicate(node):return node
            except self.glib.Error:continue
    def describe(self):
        result=[]
        for node in self.tree():
            try:result.append(dict(name=node.get_name(),role=node.get_role_name()))
            except self.glib.Error:continue
        return result
    def showing(self,node):return node.get_state_set().contains(self.api.StateType.SHOWING)
    def sensitive(self,node):return node.get_state_set().contains(self.api.StateType.SENSITIVE)
    def wait(self,name,test,seconds=25):
        deadline=time.monotonic()+seconds
        while time.monotonic()<deadline:
            self.iterate()
            if self.process.poll() is not None:raise RuntimeError((name,'Owned application exited',self.process.returncode))
            try:
                result=test()
                if result:return result
            except self.glib.Error:pass
            time.sleep(.05)
        raise RuntimeError(('Native control timed out',name))
    def activate(self,node):
        assert node.get_application().get_process_id()==self.process.pid
        interface=node.get_action_iface()
        names=[self.api.Action.get_action_name(interface,i) for i in range(self.api.Action.get_n_actions(interface))] if interface else []
        for name in ['click','activate','toggle']:
            if name in names:
                assert self.api.Action.do_action(interface,names.index(name));return
        raise RuntimeError(('Owned native control has no activation action',node.get_name(),names))
    def select_list_row(self, row):
        # In the sectioned sidebar, headers are accessible siblings. GTK
        # Selection.select_child expects a model position excluding headers.
        assert row.get_application().get_process_id() == self.process.pid
        assert row.get_role_name() == 'list item'
        parent = row.get_parent()
        position = row.get_index_in_parent()
        assert position >= 0
        index = sum(parent.get_child_at_index(i).get_role_name() == 'list item'
                    for i in range(position))
        assert self.api.Selection.select_child(parent.get_selection_iface(), index)

    def focus_by_tab(self, node, keys, scope=None):
        for _ in range(80):
            current = self.find(lambda n: n.get_state_set().contains(self.api.StateType.FOCUSED)
                                and (scope is None or self.within(n, scope)))
            parent = node.get_parent()
            if current and (self.within(current, node) or (parent and parent.get_role_name() == 'list item' and self.within(current, parent))):
                return
            keys([0xff09])
        raise RuntimeError(('Native control not keyboard reachable', node.get_name(), node.get_role_name()))

    def switch_language(self, root, owned, keys, chinese):
        # File chooser and confirmation dialogs can leave Mutter without
        # an active toplevel. Verify keyboard focus before using Ctrl+,.
        def active():
            return self.find(lambda n: n.get_role_name() == 'frame'
                                and n.get_state_set().contains(self.api.StateType.ACTIVE))
        if not active():
            owned.focus_only_window()
        self.wait('active Studio window', active)
        keys([0xffe3, ord(',')])
        self.wait('language controls', lambda: self.text('Apply language') or self.text('应用语言'))
        combo = self.wait('language picker', lambda: self.find(lambda n: n.get_role_name() == 'combo box' and n.get_name() in ['Language', '语言'] and self.showing(n)))
        # The active link in the document can still expose FOCUSED behind
        # a modal settings dialog. Only follow the dialog's keyboard focus.
        dialog = self.wait('language dialog', lambda: self.find(lambda n: n.get_role_name() == 'dialog'
                           and n.get_name() in ('Settings', '设置') and self.within(combo, n)))
        self.focus_by_tab(combo, keys, dialog)
        keys([0x20])
        self.wait('language popup', lambda: self.text('简体中文') and self.text('English'))
        keys([0xff50])
        for _ in range(1 if chinese else 2):
            keys([0xff54])
        keys([0xff0d])
        self.click('Apply language' if chinese else '应用语言')
        self.wait('persisted locale', lambda: json.loads((root / 'config/codex-thread-studio/settings.json').read_text()).get('language') == ('zh-CN' if chinese else 'en-US'))
        settings=self.wait('live Settings title', lambda: self.find(lambda n: n.get_role_name() == 'dialog' and n.get_name() == ('设置' if chinese else 'Settings')))
        close=self.wait('Settings Close',lambda:self.find(lambda n:n.get_name() in ['Close','关闭'] and 'button' in n.get_role_name() and self.within(n,settings) and self.showing(n) and self.sensitive(n)))
        self.activate(close)
        self.wait('closed settings', lambda: not self.find(lambda n: n.get_role_name() == 'dialog' and n.get_name() in ['Settings', '设置'] and self.showing(n)))

    def reading_mode(self, name, menu='Reading mode'):
        def control(label, parent=None):
            return self.find(lambda n: self.showing(n) and n.get_name() == label
                             and n.get_role_name() == 'toggle button' and self.sensitive(n)
                             and (parent is None or self.within(n, parent)))

        compact = control(menu)
        # A diagram in the document can also have a toggle named Source.
        # Only use the mode menu's children while its popover is open.
        parent = compact.get_parent() if compact else None
        if compact:
            self.click(menu)
        self.activate(self.wait('reader mode ' + name, lambda: control(name, parent)))
        if compact:
            self.wait('reader menu dismissed', lambda: not control(name, parent) or not control(menu))
            # Wait out the popover close transition before sending more keys
            # to the document or window. A closing popup can still own the seat.
            time.sleep(.3)

    def workspace_action(self, name, close, menu='More actions'):
        # Start at the pane's unique Close control. The composer can expose
        # an identically named overflow button outside this header.
        def control(label, parent=None):
            return self.find(lambda n: n.get_name() == label and self.showing(n)
                             and 'button' in n.get_role_name()
                             and (parent is None or self.within(n, parent)))
        header = self.wait(close, lambda: control(close)).get_parent()
        while header and header.get_role_name() not in ('frame', 'application'):
            if control(name, header):
                return self.click(name, header)
            if control(menu, header):
                self.click(menu, header)
                return self.click(name)
            header = header.get_parent()
        raise RuntimeError(('Workspace action missing', name, close))

    def workspace_panel(self, title):
        # BreakpointBin exposes a filler on GTK 4.22. Scope panel actions by
        # ancestry so a window decoration or a similarly named label cannot win.
        return self.find(lambda n: n.get_role_name() in ('landmark','section','panel','region','filler')
                         and n.get_name()==title and self.showing(n))
    def click(self,name,parent=None):
        def actionable(node):
            if node.get_name()!=name or not self.showing(node) or not self.sensitive(node):return False
            if parent is not None and not self.within(node,parent):return False
            interface=node.get_action_iface()
            return interface and any(self.api.Action.get_action_name(interface,i) in ('click','activate','toggle') for i in range(self.api.Action.get_n_actions(interface)))
        # GtkMenuButton exports a named wrapper and a named toggle child. Only
        # the child has an action; labels can likewise duplicate button names.
        node=self.wait(name,lambda:self.find(actionable))
        self.activate(node);return node
    def text(self,value):return self.find(lambda n:self.showing(n) and value in n.get_name())
    def contains_text(self,value):
        """Read visible labels and TextViews; their text need not be a name."""
        return self.find(lambda n:self.showing(n) and (value in n.get_name()
            or (n.get_text_iface() and value in (self.contents(n) or ''))))
    def toggle(self,name,keys,parent=None):
        """Use a native check button, including GTK nodes without AT-SPI Action.

        `keys` must send input through the caller's owned private compositor.
        The fallback follows real Tab stops and observes the checked state.
        """
        node=self.wait(name,lambda:self.find(lambda n:n.get_name()==name and n.get_role_name() in ('check box','radio button') and self.showing(n) and self.sensitive(n) and (parent is None or self.within(n,parent))))
        def checked():
            node.clear_cache()
            return node.get_state_set().contains(self.api.StateType.CHECKED)
        before=checked()
        interface=node.get_action_iface()
        actions=[self.api.Action.get_action_name(interface,i) for i in range(self.api.Action.get_n_actions(interface))] if interface else []
        if any(action in actions for action in ('toggle','click','activate')):
            self.activate(node)
        else:
            # GTK 4.22 also omits Action from some radio/check nodes. This is
            # the same ordinary keyboard path used by installed agent-input QA.
            for _ in range(40):
                node.clear_cache()
                if node.get_state_set().contains(self.api.StateType.FOCUSED):
                    keys([0x20])
                    break
                focused=self.find(lambda n:n.get_state_set().contains(self.api.StateType.FOCUSED))
                # Code editors consume Tab as indentation. Ctrl+Tab is GTK's
                # native focus escape and leaves the user's expression intact.
                keys([0xffe3,0xff09] if focused and focused.get_role_name()=='text' else [0xff09])
            else:raise RuntimeError(('Owned check button was not in native Tab traversal',name))
        self.wait('checked state changed: '+name,lambda:checked()!=before)
        return node
    def within(self,node,parent):
        for _ in range(40):
            if node==parent:return True
            node=node.get_parent()
            if node is None:return False
        return False
    def contents(self,node):
        assert node.get_application().get_process_id()==self.process.pid
        interface=node.get_text_iface()
        return self.api.Text.get_text(interface,0,-1) if interface else None
    def edit(self,node,value):
        assert node.get_application().get_process_id()==self.process.pid
        interface=node.get_editable_text_iface()
        assert interface and self.api.EditableText.set_text_contents(interface,value),'Owned control rejected native text editing'
    def open_context_menu(self,keys,labels,shortcut):
        """Reach a named context menu through the owned keyboard focus chain.

        GTK/WebKit can report a focused containing pane rather than document
        focus. Require the actual menu result, not arbitrary ancestor membership.
        Escape unrelated popups and leave text views with Ctrl+Tab to keep drafts.
        """
        self.context_focus_trace=[]
        for _ in range(100):
            current=self.find(lambda n:self.showing(n) and n.get_state_set().contains(self.api.StateType.FOCUSED))
            self.context_focus_trace.append(dict(name=current.get_name(),role=current.get_role_name()) if current else None)
            keys(shortcut)
            time.sleep(.12)
            rows={n.get_name():n for n in self.tree() if self.showing(n) and n.get_role_name()=='menu item'}
            if all(name in rows for name in labels):return {name:rows[name] for name in labels}
            keys([0xff1b])
            keys([0xffe3,0xff09] if current and current.get_role_name()=='text' else [0xff09])
        raise RuntimeError('Named context menu is not keyboard reachable')
