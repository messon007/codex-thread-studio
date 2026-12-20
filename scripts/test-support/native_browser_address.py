"""Exercise the installed browser address entry with two private tabs."""
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
import json
import threading
import time


def exercise(root, client, composer, keys, shot, chinese):
    def tr(en, zh):
        return zh if chinese else en

    def visible(name):
        return client.find(lambda n: n.get_name() == name and client.showing(n))

    def focused(node):
        node.clear_cache()
        return node.get_state_set().contains(client.api.StateType.FOCUSED)

    def selection():
        field = address.get_text_iface()
        text = client.api.Text
        if text.get_n_selections(field):
            bounds = text.get_selection(field, 0)
            return [bounds.start_offset, bounds.end_offset]
        return []

    def edit(value, forward=False):
        keys([ctrl, ord('l')])
        client.wait('address focus', lambda: focused(address), seconds=4)
        client.edit(address, value)
        keys([0xff57])
        if forward:
            for _ in range(3):
                keys([0xff51])
        for _ in range(3):
            keys([shift, 0xff53 if forward else 0xff51])
        client.wait('selected address suffix', lambda: selection() == [len(value)-3, len(value)], seconds=3)

    def inspect(label):
        time.sleep(.25)
        records[label] = dict(text=client.contents(address), selection=selection(), focus=focused(address))
        shot(label)

    events = []
    records = {}
    change = threading.Event()

    class Pages(BaseHTTPRequestHandler):
        def do_GET(self):
            events.append(self.path)
            if self.path == '/wait':
                change.wait(30)
                self.send_response(204)
                self.end_headers()
                return
            if self.path == '/redirect':
                self.send_response(302)
                self.send_header('Location', '/final')
                self.end_headers()
                return
            if self.path not in ('/review', '/final'):
                self.send_response(204)
                self.end_headers()
                return
            body = """<!doctype html><meta charset="utf-8"><title>Release notes</title>
<style>body{font:17px/1.6 sans-serif;margin:6%;color:#183332;background:#fafcfb}
h1{font-size:1.45em}h2{font-size:1.15em;color:#17685f}p{max-width:56ch}</style>
<h1>Release notes · 版本记录</h1>
<h2>Desktop integration</h2>
<p>Review the updated workspace without leaving the conversation.</p>
<h2>Reading a document</h2>
<p>Return to the previous tab to continue your review.</p>
<script>if(location.pathname==='/review')fetch('/wait').then(()=>{
document.title='Updated notes'; fetch('/updated')})</script>""".encode()
            self.send_response(200)
            self.send_header('Content-Type', 'text/html; charset=utf-8')
            self.send_header('Content-Length', str(len(body)))
            self.end_headers()
            self.wfile.write(body)

        def log_message(self, *_):
            pass

    ctrl, shift, enter, esc, tab = 0xffe3, 0xffe1, 0xff0d, 0xff1b, 0xff09
    menu = tr('Browser menu', '浏览器菜单')
    back = tr('Back to page', '返回网页')
    saved = root/'config/codex-thread-studio/gnome-browser-tabs.json'
    with ThreadingHTTPServer(('127.0.0.1', 0), Pages) as server:
        thread = threading.Thread(target=server.serve_forever, daemon=True)
        thread.start()
        try:
            base = f'http://127.0.0.1:{server.server_port}'
            url = base + '/review'
            first, second = base + '/草稿/one', base + '/other/two'
            client.click(tr('Local workspace', '本机工作区'))
            client.click(tr('Browser', '浏览器'))
            client.wait('browser ready', lambda: visible(menu))
            address = client.wait('address', lambda: client.find(
                lambda n: n.get_name() == tr('Browser address', '浏览器地址')
                and n.get_role_name() == 'text' and client.showing(n) and focused(n)), seconds=8)
            client.edit(address, url)
            keys([enter])
            client.wait('local page loaded', lambda: '/wait' in events and visible(url), seconds=12)
            edit(first)
            change.set()
            client.wait('title change', lambda: '/updated' in events, seconds=5)
            inspect('after-title')
            edit(first)
            client.click(menu)
            client.click(tr('Downloads', '下载内容'))
            client.wait('downloads', lambda: visible(back))
            keys([esc])
            client.wait('page again', lambda: visible(menu))
            inspect('after-downloads')
            edit(first)
            keys([ctrl, ord('t')])
            client.wait('new blank tab', lambda: focused(address) and not client.contents(address), seconds=4)
            client.wait('localized prompt', lambda: visible(tr(
                'Enter an address to start browsing', '输入网址开始浏览')), seconds=4)
            keys([ctrl, ord('z')])
            time.sleep(.2)
            assert not client.contents(address), 'Undo leaked text from a different tab'
            edit(second, forward=True)
            keys([ctrl, tab])
            inspect('first-tab')
            keys([ctrl, shift, tab])
            inspect('second-tab')
            keys([shift, 0xff51])
            client.wait('restored forward selection', lambda: selection() == [len(second)-3, len(second)-1], seconds=3)
            keys([ctrl, ord('w')])
            inspect('after-close')
            assert client.contents(composer) == 'interface review'
            for name in ('after-title', 'after-downloads', 'first-tab', 'second-tab', 'after-close'):
                draft = second if name == 'second-tab' else first
                assert records[name] == dict(text=draft, selection=[len(draft)-3, len(draft)], focus=True), records
            keys([shift, 0xff51])
            client.wait('restored backward selection', lambda: selection() == [len(first)-4, len(first)], seconds=3)
            keys([shift, 0xff53])
            keys([ord('x')])
            client.wait('selection replaced', lambda: client.contents(address) == first[:-3]+'x', seconds=3)
            keys([esc])
            client.wait('restore page address', lambda: client.contents(address) == url, seconds=3)
            client.wait('only submitted URL saved', lambda: saved.exists() and json.loads(saved.read_text())['tabs']==[url], seconds=5)
            close = tr('Close search', '关闭搜索')
            keys([ctrl, ord('f')])
            client.wait('page search opened', lambda: visible(close), seconds=4)
            edit('file:///must-not-open')
            keys([enter])
            time.sleep(.25)
            assert client.contents(address) == 'file:///must-not-open' and visible(close)
            keys([esc])
            client.wait('Escape cancels address first', lambda: client.contents(address) == url
                        and visible(close) and focused(address), seconds=4)
            keys([esc])
            client.wait('next Escape closes Find', lambda: not visible(close), seconds=4)
            edit(base+'/redirect')
            keys([enter])
            client.wait('redirect target', lambda: client.contents(address)==base+'/final' and visible(base+'/final'), seconds=6)
            inspect('redirect')
            assert not any('other' in path or 'one' in path for path in events), events
            return dict(ok=True, chinese=chinese, events=events, records=records)
        finally:
            (root/'address-events.json').write_text(json.dumps(dict(events=events, records=records), ensure_ascii=False))
            change.set()
            server.shutdown()
            thread.join(timeout=2)
