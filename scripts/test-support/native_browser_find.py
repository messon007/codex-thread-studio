"""Exercise the installed browser's GTK find bar on a private loopback page."""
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

    def entry():
        return client.find(lambda n: n.get_role_name() in ('text', 'entry') and client.showing(n) and focused(n))

    def controls(ready):
        for name in [prev, nxt]:
            button = visible(name)
            if not button:
                return False
            button.clear_cache()
            if client.sensitive(button) != ready:
                return False
        return True

    def bounds():
        positions = {}
        for name in [prev, nxt, close]:
            rect = visible(name).get_component_iface().get_extents(client.api.CoordType.WINDOW)
            assert rect.height > 0 and rect.width > 0
            positions[name] = (rect.x, rect.y, rect.width, rect.height)
        assert len({pos[1:] for pos in positions.values()}) == 1, positions
        return positions

    events = []

    def hit():
        return next((path.rsplit('/', 1)[1] for path in reversed(events)
                     if path.startswith('/selection/')), None)

    def move(action, step):
        order = ['first', 'second', 'third']
        target = order[(order.index(hit()) + step) % len(order)]
        action()
        client.wait('selection moved to ' + target, lambda: hit() == target, seconds=4)

    class Pages(BaseHTTPRequestHandler):
        def do_GET(self):
            events.append(self.path)
            if self.path != '/review':
                self.send_response(204)
                self.end_headers()
                return
            body = """<!doctype html><meta charset="utf-8"><title>Release review</title>
<style>body{font:17px/1.6 sans-serif;margin:6%;color:#183332;background:#fafcfb}
h1{font-size:1.45em}h2{font-size:1.15em;color:#17685f}p{max-width:56ch}</style>
<h1>Release review · 发布验证</h1>
<h2>Desktop integration</h2>
<p id="first">Verify the workspace layout after opening a document.</p>
<h2>Keyboard navigation</h2>
<p id="second">Return to the WORKSPACE. Confirm the draft is intact.</p>
<h2>Files</h2>
<p id="third">Check the Workspace. Reopen the previous file.</p>
<script>let last;
setInterval(()=>{let s=getSelection(), id=s.anchorNode?.parentElement?.id;
let hit=s.toString().toLowerCase()==='workspace' ? id : '';
if(last!==hit){last=hit;fetch('/selection/'+hit)}},40)</script>""".encode()
            self.send_response(200)
            self.send_header('Content-Type', 'text/html; charset=utf-8')
            self.send_header('Content-Length', str(len(body)))
            self.end_headers()
            self.wfile.write(body)

        def log_message(self, *_):
            pass

    close = tr('Close search', '关闭搜索')
    prev = tr('Previous match', '上一个匹配')
    nxt = tr('Next match', '下一个匹配')
    menu = tr('Browser menu', '浏览器菜单')
    find = tr('Find in page', '在网页中查找')
    total = tr('3 matches', '3 个匹配')
    case = 'Aa'  # GTK exposes the visible toggle label in both locales.
    missing = tr('No matches found', '未找到匹配内容')
    ctrl, shift, enter, esc = 0xffe3, 0xffe1, 0xff0d, 0xff1b
    with ThreadingHTTPServer(('127.0.0.1', 0), Pages) as server:
        thread = threading.Thread(target=server.serve_forever, daemon=True)
        thread.start()
        try:
            url = f'http://127.0.0.1:{server.server_port}/review'
            client.click(tr('Local workspace', '本机工作区'))
            client.click(tr('Browser', '浏览器'))
            client.wait('browser ready', lambda: visible(menu))
            address = client.wait('address focus', lambda: client.find(
                lambda n: n.get_name() == tr('Browser address', '浏览器地址')
                and n.get_role_name() == 'text' and client.showing(n) and focused(n)), seconds=6)
            client.edit(address, url)
            keys([enter])
            client.wait('local page loaded', lambda: '/review' in events and visible(url), seconds=12)
            keys([ctrl, ord('f')])
            client.wait('page search opened', lambda: visible(close), seconds=4)
            query = client.wait('search focus', entry)
            assert query != composer and query != address
            assert query.get_name() == find and controls(False)
            initial = bounds()
            for char in 'workspace':
                keys([ord(char)])
            client.wait('selected matching text', lambda: hit() and visible(total) and controls(True), seconds=6)
            assert initial == bounds(), (initial, bounds())
            shot('find-active')
            move(lambda: keys([enter]), 1)
            move(lambda: keys([shift, enter]), -1)
            move(lambda: keys([0xffc0]), 1)
            move(lambda: keys([ctrl, shift, ord('g')]), -1)
            move(lambda: client.click(nxt), 1)
            move(lambda: client.click(nxt), 1)
            move(lambda: client.click(nxt), 1)
            move(lambda: client.click(prev), -1)
            move(lambda: client.click(nxt), 1)
            keys([ctrl, ord('f')])
            keys([esc])
            client.wait('Escape closed Find', lambda: not visible(close), seconds=4)
            shot('find-escape')
            client.click(menu)
            client.click(find)
            client.wait('menu reopens Find', lambda: visible(close) and controls(True) and visible(total), seconds=5)
            client.click(case)
            client.wait('case-sensitive', lambda: visible(tr('1 match', '1 个匹配')), seconds=4)
            client.click(case)
            client.wait('case-insensitive', lambda: visible(total), seconds=4)
            client.edit(query, 'workspace ')
            client.wait('literal trailing space', lambda: visible(tr('1 match', '1 个匹配')), seconds=4)
            client.edit(query, 'unmatched')
            client.wait('missing query', lambda: visible(missing) and controls(False), seconds=4)
            assert initial == bounds(), (initial, bounds())
            shot('find-missing')
            client.edit(query, 'workspace')
            client.wait('recovered query', lambda: visible(total) and controls(True), seconds=4)
            keys([ctrl, ord('t')])
            client.wait('blank tab clears actions', lambda: controls(False) and not visible(total), seconds=4)
            keys([ctrl, ord('w')])
            client.wait('original tab resumes', lambda: visible(total) and controls(True), seconds=4)
            client.click(close)
            client.wait('close find', lambda: not visible(close), seconds=4)
            before = len(events)
            keys([ctrl, ord('t')])
            client.wait('new tab after dismissing Find', lambda: focused(address) and not client.contents(address), seconds=4)
            keys([ctrl, ord('w')])
            client.wait('returned without restarting Find', lambda: visible(url), seconds=4)
            time.sleep(.4)
            assert not visible(close) and not visible(total)
            assert not any(e.startswith('/selection/') and e != '/selection/' for e in events[before:]), events
            assert client.contents(composer) == 'interface review'
            client.click(menu)
            client.click(tr('Exit browser and clear session', '退出浏览器并清除会话'))
            client.wait('exit browser', lambda: not visible(close) and not visible(url), seconds=5)
            keys([ctrl, ord('l')])
            client.wait('blank address', lambda: focused(address), seconds=6)
            keys([ctrl, ord('f')])
            client.wait('new private browser has no saved query', lambda: visible(close)
                        and focused(query) and client.contents(query) == '' and controls(False), seconds=5)
            return dict(ok=True, chinese=chinese, events=events, geometry=initial)
        finally:
            (root/'find-events.json').write_text(json.dumps(events))
            server.shutdown()
            thread.join(timeout=2)
