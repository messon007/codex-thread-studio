#!/usr/bin/env python3
"""Check first-use storage and migration through the packaged GNOME gateway."""
import argparse
from concurrent.futures import ThreadPoolExecutor
from contextlib import closing
import importlib.util
import json
import os
from pathlib import Path
import re
import select
import shlex
import shutil
import sqlite3
import subprocess
import sys
import tempfile
import time

sys.dont_write_bytecode = True
spec = importlib.util.spec_from_file_location("router", Path(__file__).with_name("smoke-gnome-router.py"))
router = importlib.util.module_from_spec(spec)
spec.loader.exec_module(router)


def tables(path):
    with closing(sqlite3.connect(f"{path.as_uri()}?mode=ro", uri=True)) as database:
        return {row[0] for row in database.execute("SELECT name FROM sqlite_master WHERE type='table'")}


def remote(binary, root):
    """The standalone Web server still prepares every store before listening."""
    root.mkdir()
    profile = root / 'config/codex-thread-studio'
    environment = dict(PATH='/usr/bin:/bin', HOME=str(root), XDG_CONFIG_HOME=str(root / 'config'),
                       XDG_DATA_HOME=str(root / 'data'), XDG_CACHE_HOME=str(root / 'cache'),
                       CODEX_HOME=str(root / 'codex'), CODEX_THREAD_STUDIO_CODEX_BIN='/bin/false',
                       CODEX_THREAD_STUDIO_OPENCODE_BIN='/bin/false')
    with subprocess.Popen([binary, '--serve', '--listen', '127.0.0.1:0'], cwd=root, env=environment,
                          stdin=subprocess.DEVNULL, stdout=subprocess.PIPE) as process:
        try:
            assert select.select([process.stdout], [], [], 15)[0], 'Standalone startup timed out'
            assert process.stdout.readline().startswith(b'Codex Thread Studio remote server is listening')
            assert {'favorites', 'session_message_queues'} <= tables(profile / 'studio.sqlite3')
            assert 'session_maps' in tables(profile / 'session-maps.sqlite3')
            assert 'epub_reading_state' in tables(profile / 'epub-reading.sqlite3')
            assert process.poll() is None
        finally:
            if process.poll() is None:
                process.terminate()
                process.wait(timeout=5)


def failed_migration(binary, root):
    """The managed endpoint stays usable, but no consumer sees a partial schema."""
    profile = root / 'config/codex-thread-studio'
    profile.mkdir(parents=True)
    studio = profile / 'studio.sqlite3'
    with closing(sqlite3.connect(studio)) as db:
        db.executescript("""
            CREATE TABLE preserved(value TEXT);
            INSERT INTO preserved VALUES ('existing');
            CREATE VIEW session_turn_options AS SELECT value FROM preserved;
        """)
    gateway = router.Gateway(binary, root)
    try:
        # A failed migration must not poison independent routes or expose
        # storage errors to unauthenticated callers.
        assert gateway.api('/studio/backends')[0] == 200
        assert gateway.api('/studio/native/preferences')[0] == 200
        consumers = ['/studio/session-state', '/studio/native/router',
                     '/studio/favorites/count', '/studio/router-history?controller=codex:target',
                     '/studio/native/session-info?sessionKey=codex:target']
        for path in consumers:
            assert gateway.api(path, authorized=False)[0] in (401, 403)
            assert gateway.api(path)[0] == 500, path
        assert tables(studio) == {'preserved'}
        with closing(sqlite3.connect(studio)) as db:
            assert db.execute("SELECT value FROM preserved").fetchone() == ('existing',)
            db.execute("DROP VIEW session_turn_options")
        with ThreadPoolExecutor(max_workers=4) as pool:
            replies = list(pool.map(gateway.api, consumers[:4]))
        assert [status for status, _ in replies] == [200] * 4, replies
        assert 'session_message_queues' in tables(studio)
    finally:
        gateway.close()
    assert gateway.process.returncode == 0
    return dict(recovered=True, protectedRoutes=len(consumers))


def controller_storage(binary, root):
    """An optional Router schema failure cannot roll back session migrations."""
    for name, config in [('legacy', {'threadId': 'router'}),
                         ('active', {'controllers': {'codex': 'router'}}),
                         ('conflict', {'controllers': {'codex': 'router'}})]:
        folder = root / name
        profile = folder / 'config/codex-thread-studio'
        profile.mkdir(parents=True)
        (profile / 'settings.json').write_text(json.dumps({'router': config}))
        studio = profile / 'studio.sqlite3'
        if name == 'conflict':
            with closing(sqlite3.connect(studio)) as db:
                db.executescript("CREATE TABLE native_router_source (value TEXT);"
                                 "INSERT INTO native_router_source VALUES ('keep');")
        gateway = router.Gateway(binary, folder)
        try:
            assert gateway.api('/studio/session-state/pin') == (200, dict(pinnedSessions=[]))
            schema = tables(studio)
            assert "session_message_queues" in schema
            if name == 'conflict':
                assert "native_router_jobs" not in schema and "native_router_claims" not in schema
                with closing(sqlite3.connect(studio)) as db:
                    assert db.execute("SELECT value FROM native_router_source").fetchone() == ('keep',)
                    db.execute("DROP TABLE native_router_source")
            else:
                assert {'native_router_jobs', 'native_router_claims', 'router_dispatches'} <= schema
            status, history = gateway.api('/studio/native/router/jobs?controller=codex:router')
            assert status == 200 and history['data'] == []
            assert 'native_router_jobs' in tables(studio)
        finally:
            gateway.close()
        assert gateway.process.returncode == 0
    return dict(legacy=True, configured=True, isolatedRollback=True)


def slow_disk(binary, root):
    """Optional Linux-only measurement. Trace only sync calls on an owned child."""
    tracer = shutil.which('strace')
    if not tracer:
        raise RuntimeError('--slow-disk requires strace with syscall injection support')
    root.mkdir()
    trace = root / 'sync.trace'
    wrapper = root / 'gateway'
    args = [tracer, '-f', '-qq', '-e', 'trace=fsync,fdatasync', '-o', str(trace),
            '-e', 'inject=fsync:delay_enter=500ms', '-e', 'inject=fdatasync:delay_enter=500ms',
            str(binary)]
    wrapper.write_text('#!/bin/sh\nexec ' + shlex.join(args) + ' "$@"\n')
    wrapper.chmod(0o700)
    # Seed a queued turn before the old turn-options schema is upgraded.
    profile = root / 'config/codex-thread-studio'
    profile.mkdir(parents=True)
    queued = [dict(id='first', text='keep queued', input=[], createdAt=10)]
    with closing(sqlite3.connect(profile / 'studio.sqlite3')) as db, db:
        db.execute("CREATE TABLE session_message_queues(session_key TEXT PRIMARY KEY,queue_json TEXT NOT NULL)")
        db.execute("INSERT INTO session_message_queues VALUES('codex:target',?)", (json.dumps(queued),))
        db.execute("CREATE TABLE session_turn_options(session_key TEXT PRIMARY KEY,model TEXT,effort TEXT)")
        db.execute("INSERT INTO session_turn_options VALUES('codex:target','old-model','low')")
    start = time.monotonic()
    gateway = router.Gateway(wrapper, root)
    try:
        assert gateway.api('/studio/native/preferences')[0] == 200
        elapsed = round((time.monotonic() - start) * 1000)
        assert elapsed < 15000, 'Startup exceeded native handshake budget'
        queue = '/studio/session-state/message-queue?sessionKey=codex:target'
        with ThreadPoolExecutor(max_workers=2) as pool:
            pending = pool.submit(gateway.api, queue, timeout=30)
            options = pool.submit(gateway.api, '/studio/session-state/turn-options?sessionKey=codex:target',
                                  timeout=30)
            assert gateway.api(queue, authorized=False)[0] in (401, 403)
            assert gateway.api('/studio/backends')[0] == 200
            assert not pending.done() and not options.done(), 'Storage delayed provider discovery'
            assert pending.result() == (200, queued)
            assert options.result() == (200, dict(model='old-model', effort='low', serviceTier=''))
        storage_ms = round((time.monotonic() - start) * 1000)
        assert storage_ms - elapsed > 1000, 'Expected discovery during the delayed migration'
    finally:
        gateway.close()
    assert gateway.process.returncode == 0
    delayed = len(re.findall(r'\(DELAYED\)', trace.read_text()))
    assert delayed, 'No delayed sync calls observed'
    return dict(syncDelayMs=500, readyMs=elapsed, storageMs=storage_ms, delayedCalls=delayed)


def check(binary, root, legacy):
    profile = root / "config/codex-thread-studio"
    profile.mkdir(parents=True)
    studio = profile / "studio.sqlite3"
    maps = profile / "session-maps.sqlite3"
    epub = profile / "epub-reading.sqlite3"
    if legacy:
        with sqlite3.connect(studio) as database:
            database.execute("CREATE TABLE session_turn_options(session_key TEXT PRIMARY KEY, model TEXT, effort TEXT)")
            database.execute("INSERT INTO session_turn_options VALUES ('codex:target', 'old-model', 'low')")
        database.close()

    started = time.monotonic()
    gateway = router.Gateway(binary, root)
    try:
        assert gateway.api('/studio/native/preferences')[0] == 200
        ready_ms = round(1000 * (time.monotonic() - started))
        assert not maps.exists() and not epub.exists()
        # The managed endpoint can answer preferences before migration.
        assert gateway.api('/studio/session-state/pin') == (200, dict(pinnedSessions=[]))
        initial = tables(studio)
        assert "session_message_queues" in initial and "favorites" not in initial
        options = '/studio/session-state/turn-options?sessionKey=codex:target'
        if legacy:
            assert gateway.api(options) == (200, dict(model='old-model', effort='low', serviceTier=''))
        assert gateway.api('/studio/favorites/count', authorized=False)[0] in (401, 403)
        assert 'favorites' not in tables(studio)
        assert gateway.api('/studio/favorites/count') == (200, {'count': 0})
        assert 'favorites' not in tables(studio) and 'native_router_jobs' not in tables(studio)

        # Restoring the selected session must not replace an identical file.
        preferences = '/studio/native/preferences'
        selected = dict(selectedBackend='codex', selectedSession='target')
        assert gateway.api(preferences, selected, method='PATCH')[0] == 200
        path = profile / 'gnome.json'
        with path.open('rb') as original:
            assert gateway.api(preferences, selected, method='PATCH')[0] == 200
            assert os.path.samefile(path, original.fileno())
            assert gateway.api(preferences, dict(theme='dark'), method='PATCH')[0] == 200
            assert not os.path.samefile(path, original.fileno())
        saved = json.loads(path.read_text())
        assert saved['theme'] == 'dark' and saved['selectedSession'] == 'target'

        # The count and list can race on first use. Neither may see a partial schema.
        with ThreadPoolExecutor(max_workers=4) as pool:
            replies = list(pool.map(gateway.api, ['/studio/favorites/count', '/studio/favorites'] * 4))
        assert all(status == 200 for status, _ in replies), replies
        assert all(value == {'count': 0} for _, value in replies[::2]), replies
        assert "favorites" in tables(studio)
        assert not maps.exists() and not epub.exists()
        assert gateway.api('/studio/session-map/codex/target')[0] == 404
        assert "session_maps" in tables(maps) and not epub.exists()
        book = root / 'test.epub'
        book.write_bytes(b'local reading state fixture')
        reading = dict(root=str(root), path=book.name, bookHash='fnv1a64:1234567890abcdef')
        assert gateway.api('/studio/epub/state', reading)[0] == 204
        assert 'epub_reading_state' in tables(epub)
        assert gateway.api('/studio/epub/state', dict(reading, progress=0.25), method='PUT')[0] == 200
        updated = dict(model='selected', effort='high', serviceTier='fast')
        assert gateway.api('/studio/session-state/turn-options',
                           dict(updated, sessionKey='codex:target'), method='PUT')[0] == 204
    finally:
        gateway.close()
    assert gateway.process.returncode == 0
    gateway = router.Gateway(binary, root)
    try:
        assert gateway.api(options) == (200, updated)
        assert gateway.api('/studio/epub/state', reading)[1]['progress'] == 0.25
        assert gateway.api('/studio/favorites/count') == (200, {'count': 0})
    finally:
        gateway.close()
    assert gateway.process.returncode == 0
    return dict(legacy=legacy, readyMs=ready_ms, concurrentRequests=len(replies), restart=True)


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('gateway', type=Path)
    parser.add_argument('--slow-disk', action='store_true', help='Delay child sync operations with strace')
    args = parser.parse_args()
    executable = args.gateway.resolve(strict=True)
    with tempfile.TemporaryDirectory(prefix='gnome-gateway-startup-') as directory:
        base = Path(directory)
        results = [check(executable, base / name, legacy)
                   for name, legacy in [('clean', False), ('upgrade', True)]]
        remote(executable, base / 'standalone')
        report = dict(ok=True, profiles=results, standalone=True,
                      migration=failed_migration(executable, base / 'repair'),
                      controllers=controller_storage(executable, base / 'controllers'))
        if args.slow_disk:
            report['slowDisk'] = slow_disk(executable, base / 'slow')
    print(json.dumps(report))
