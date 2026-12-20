#!/usr/bin/env python3
"""Test an installed GTK bundle against a private, offline Ubuntu userland.

Usage: python3 scripts/smoke-gnome-clean-runtime.py QA_DIRECTORY
The directory contains rootfs/ and installed/ as described in the native
desktop checklist. Set STUDIO_TEST_LANGUAGE=zh-CN for dark mode and OpenCode.
"""

import json
import os
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile
import time

sys.dont_write_bytecode = True
sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "scripts/test-support"))
from native_accessibility import Client
from native_startup import native_startup
from private_wayland import isolated_environment, owned_gnome_shell

name = "codex-thread-studio-gnome"
title = "Launch check · 中文路径测试"
body = (
    "# "
    + title
    + "\n\n| Item | Result |\n| --- | --- |\n| 字体 | 中文 😀 |\n| Formula | $x^2$ |\n"
)
saved = "Saved locally · 已保存"
filename = "离线测试 26.04.md"


def run(base, root):
    runtime = Path(os.environ["XDG_RUNTIME_DIR"])
    home = root / "user"
    zh = os.getenv("STUDIO_TEST_LANGUAGE") == "zh-CN"

    def tr(en, cn):
        return cn if zh else en

    if zh:
        prefs = home / ".config/codex-thread-studio"
        prefs.mkdir(parents=True)
        (prefs / "gnome.json").write_text(
            json.dumps(dict(theme="dark", selectedBackend="opencode"))
        )
        (prefs / "settings.json").write_text(json.dumps(dict(language="zh-CN")))
    source = home / filename
    source.write_bytes(body.encode())
    exe = base / "installed/bin" / name
    bus = os.environ["DBUS_SESSION_BUS_ADDRESS"]
    assert bus.startswith("unix:path=/tmp/"), bus
    socket = Path(bus.split("=", 1)[1].split(",")[0])
    assert socket.is_socket()
    with owned_gnome_shell(root) as (_, owned):
        from gi.repository import GLib

        def keys(*codes):
            for flag, values in [(True, codes), (False, reversed(codes))]:
                for code in values:
                    owned.call(
                        "NotifyKeyboardKeysym", GLib.Variant("(ub)", (code, flag))
                    )
                time.sleep(0.1)

        def shot(label):
            existing = set((root / "home").rglob("*.png"))
            keys(0xFFE9, 0xFF61)
            dest = client.wait(
                "window capture",
                lambda: next(
                    (
                        p
                        for p in (root / "home").rglob("*.png")
                        if p not in existing and p.stat().st_size > 24
                    ),
                    None,
                ),
                seconds=6,
            )
            shutil.copyfile(dest, root / (label + ".png"))

        keys(0xFF1B)
        time.sleep(0.45)
        env = dict(
            PATH="/usr/bin:/bin",
            LANG="C.UTF-8",
            HOME="/home/studio",
            DBUS_SESSION_BUS_ADDRESS=bus,
            GDK_BACKEND="wayland",
            GTK_A11Y="atspi",
            STUDIO_GNOME_STARTUP_TIMING="1",
            XDG_CURRENT_DESKTOP="GNOME",
            XDG_SESSION_TYPE="wayland",
            XDG_RUNTIME_DIR=str(runtime),
            WAYLAND_DISPLAY="studio-shell",
            XDG_DATA_DIRS="/opt/studio/share:/usr/share",
        )
        cmd = [
            "bwrap",
            "--die-with-parent",
            "--unshare-net",
            "--unshare-ipc",
            "--ro-bind",
            str(base / "rootfs"),
            "/",
            "--dev",
            "/dev",
            "--proc",
            "/proc",
            "--tmpfs",
            "/tmp",
            "--tmpfs",
            "/run",
            "--ro-bind",
            str(base / "installed"),
            "/opt/studio",
            "--bind",
            str(home),
            "/home/studio",
            "--bind",
            str(runtime),
            str(runtime),
            "--ro-bind",
            str(socket),
            str(socket),
            "--clearenv",
            "--chdir",
            "/home/studio",
        ]
        for k, v in env.items():
            cmd.extend(["--setenv", k, v])
        with (
            (root / "app.log").open("w") as log,
            (root / "pid.jsonl").open("w") as status,
        ):
            cmd.extend(
                [
                    "--json-status-fd",
                    str(status.fileno()),
                    "/opt/studio/bin/" + name,
                    str(Path("/home/studio") / filename),
                ]
            )
            observed = {}
            started = time.monotonic_ns()

            def mark(event):
                observed.setdefault(event, (time.monotonic_ns() - started) // 1_000_000)

            child = subprocess.Popen(
                cmd, stdout=log, stderr=log, pass_fds=(status.fileno(),)
            )
            client = None
            try:
                for _ in range(200):
                    rows = (root / "pid.jsonl").read_text().splitlines()
                    if rows:
                        pid = json.loads(rows[0])["child-pid"]
                        process = Path("/proc", str(pid))
                        children = (
                            (process / "task" / str(pid) / "children")
                            .read_text()
                            .split()
                        )
                        candidates = [
                            p
                            for p in [pid, *map(int, children)]
                            if Path("/proc", str(p), "exe").exists()
                            and Path("/proc", str(p), "exe").samefile(exe)
                        ]
                        if candidates:
                            (pid,) = candidates
                            mark("executable")
                            break
                    time.sleep(0.05)
                else:
                    raise RuntimeError("no owned client")

                class Peer:
                    def poll(self):
                        return child.poll()

                peer = Peer()
                peer.pid = pid
                client = Client(peer)

                # Keep the original 15 s deadline. These first observations can lag
                # their events by a poll interval or a slow AT-SPI call.
                def ready():
                    if "entryLog" not in observed:
                        with (root / "app.log").open("rb") as stream:
                            if b"studio-startup Start " in stream.read(8192):
                                mark("entryLog")
                    if client.application() is None:
                        return False
                    mark("accessibleApp")
                    return client.contains_text(title)

                client.wait("reader", ready, seconds=15)
                mark("reader")

                def focused(role, name):
                    return client.find(
                        lambda n: n.get_role_name() == role
                        and n.get_name() == name
                        and client.showing(n)
                        and n.get_state_set().contains(client.api.StateType.FOCUSED)
                    )

                # Test the original desktop activation, without clicking the
                # window or switching to it to manufacture initial focus.
                client.wait(
                    "document focus",
                    lambda: focused("button", tr("Close document", "关闭文档")),
                    seconds=4,
                )
                keys(0xFF09)
                preview = client.wait(
                    "Tab into document",
                    lambda: focused("text", tr("Preview", "预览")),
                    seconds=4,
                )
                assert title in client.contents(preview)
                mark("previewFocus")
                missing = tr("Codex CLI not found", "找不到 OpenCode CLI")

                def offline():
                    client.wait("missing CLI", lambda: client.text(missing))
                    assert not client.text(tr("Reconnecting in", "秒后重连"))
                    assert not client.text(tr("Copy error", "复制错误"))
                    send = client.find(
                        lambda node: client.showing(node)
                        and node.get_name() == tr("Send", "发送")
                        and "button" in node.get_role_name()
                    )
                    assert send and not client.sensitive(send)

                offline()
                # Cross the first two normal retry intervals with no interaction.
                for _ in range(4):
                    time.sleep(0.5)
                    offline()
                shot("preview")

                def mode(en, cn):
                    client.reading_mode(tr(en, cn), tr("Reading mode", "阅读模式"))

                mode("Source", "源码")

                def text(label, expected):
                    return client.wait(
                        label,
                        lambda: client.find(
                            lambda n: client.showing(n)
                            and n.get_role_name() == "text"
                            and n.get_name() == label
                            and client.contents(n) == expected
                        ),
                        seconds=8,
                    )

                text(tr("Document source", "文档源码"), body)
                mode("Edit", "编辑")
                editor = text(tr("Source editor", "源码编辑器"), body)
                updated = body + "\n" + saved + "\n"
                client.edit(editor, updated)
                text(tr("Source editor", "源码编辑器"), updated)
                mode("Preview", "预览")
                client.wait("previous version", lambda: client.contains_text(title))
                assert source.read_bytes() == body.encode()
                mode("Edit", "编辑")
                text(tr("Source editor", "源码编辑器"), updated)
                client.workspace_action(
                    tr("Save current page (Ctrl+S)", "保存当前页（Ctrl+S）"),
                    tr("Close document", "关闭文档"),
                    tr("More actions", "更多操作"),
                )
                client.wait(
                    "file saved", lambda: source.read_bytes() == updated.encode()
                )
                mode("Preview", "预览")
                client.wait("saved preview", lambda: client.contains_text(saved))
                time.sleep(0.6)
                offline()
                shot("saved")
                client.click(tr("Reconnect", "重新连接"))
                time.sleep(1)
                offline()
                assert client.contains_text(saved)
                client.click(tr("Close document", "关闭文档"))
                time.sleep(0.65)
                offline()
                shot("chat")
                keys(0xFFE9, 0xFFC1)
                assert child.wait(timeout=12) == 0
                log.flush()
                output = (root / "app.log").read_text()
                assert not any(
                    marker in output
                    for marker in ("CRITICAL", "panicked", "Gtk-WARNING")
                ), output
            except BaseException:
                mark("failure")
                if client and client.process.poll() is None:
                    (root / "tree.json").write_text(
                        json.dumps(client.describe(), ensure_ascii=False)
                    )
                    try:
                        shot("failure")
                    except RuntimeError:
                        pass
                raise
            finally:
                if child.poll() is None:
                    child.terminate()
                    child.wait(timeout=10)
                stages = native_startup(root / "app.log", partial=True)
                report = {
                    "observedFromLaunchMs": observed,
                    "nativeFromEntryMs": stages,
                }
                (root / "startup.json").write_text(json.dumps(report, indent=2) + "\n")
                if "failure" not in observed:
                    assert {"Start", "Activate", "Painted", "GatewayReady"} <= stages.keys()
                    print("Wayland independent bundle check passed", flush=True)


def main():
    if len(sys.argv) not in (2, 3):
        raise SystemExit(__doc__)
    base = Path(sys.argv[1]).resolve(strict=True)
    if len(sys.argv) == 3:
        root = Path(sys.argv[2]).resolve(strict=True)
        if (
            root.parent != base
            or not root.name.startswith("pristine-")
            or Path.cwd() != root
        ):
            raise SystemExit("Expected a private test directory")
        return run(base, root)
    if (
        not (base / "rootfs/usr").is_dir()
        or not (base / "installed/bin" / name).is_file()
    ):
        raise SystemExit(__doc__)
    root = Path(tempfile.mkdtemp(prefix="pristine-", dir=base))
    print(root, flush=True)
    for d in ["config", "data", "cache", "home/Pictures", "user"]:
        (root / d).mkdir(parents=True)
    (root / "config/user-dirs.dirs").write_text('XDG_PICTURES_DIR="$HOME/Pictures"\n')
    env = dict(
        PATH="/usr/bin:/bin",
        HOME=str(root / "home"),
        XDG_CONFIG_HOME=str(root / "config"),
        XDG_DATA_HOME=str(root / "data"),
        XDG_CACHE_HOME=str(root / "cache"),
        GSETTINGS_BACKEND="dconf",
        LANG="C.UTF-8",
        XDG_CURRENT_DESKTOP="GNOME",
        XDG_SESSION_TYPE="wayland",
        STUDIO_TEST_LANGUAGE=os.getenv("STUDIO_TEST_LANGUAGE", "en-US"),
    )
    with isolated_environment(env, headless=True) as private:
        subprocess.run(
            [
                "dbus-run-session",
                "--",
                sys.executable,
                str(Path(__file__).resolve()),
                str(base),
                str(root),
            ],
            cwd=root,
            env=private,
            timeout=130,
            check=True,
        )


if __name__ == "__main__":
    main()
