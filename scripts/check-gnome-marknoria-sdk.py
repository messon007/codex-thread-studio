#!/usr/bin/env python3
"""Check a separately delivered, fixed MarkNoria GTK SDK against Studio on Wayland."""
import argparse
import hashlib
import json
import os
import re
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile

SCRIPTS = Path(__file__).resolve().parent
sys.path.insert(0, str(SCRIPTS / "test-support"))
from private_wayland import isolated_environment
import long_cell

VERIFIER = "dd7ce51f9e514a379974a0819cdb92e69c05bc119c7ecf3e6e36149e9787fe3b"
SOURCE = "685fb8a694f5b4e198d730b161f8e0eb032b5fc5aed203f78cc4071abcc9ec8e"
REVISION = "667e3ec0beee0a3c0a64269a5173fd7908ac8284"


# Reviewed experiment, applied only to the verified temporary extraction.
# No patch is distributed with Studio or used by the default check.
EXPERIMENT = "066fe829c3b79402677f2cbb1f3113603a09995114ccac9336a0c1aa7ad662f0"


def prepare(delivery, root, experiment=None, desktop=False):
    verifier = root / "verify-reader-package.py"
    shutil.copyfile(delivery / verifier.name, verifier)
    if hashlib.sha256(verifier.read_bytes()).hexdigest() != VERIFIER:
        raise RuntimeError("Unexpected verifier")
    archive = delivery / "gtk-source-667e3ec.tar.gz"
    result = subprocess.check_output([
        sys.executable, "-I", str(verifier), "--archive", str(archive),
        "--sha256", SOURCE, "--kind", "gtk-reader", "--extract", str(root / "package")
    ])
    report = json.loads(result)
    if not report["ok"] or report["revision"] != REVISION or report["archiveSha256"] != SOURCE:
        raise RuntimeError("Unexpected SDK revision")
    if experiment:
        patch = experiment.read_bytes()
        if hashlib.sha256(patch).hexdigest() != EXPERIMENT:
            raise RuntimeError("Unexpected SDK experiment")
        subprocess.run(["patch", "--batch", "--forward", "--fuzz=0", "-p1"],
                       input=patch, cwd=root / "package/marknoria-gtk", check=True)
    # Keep Studio's binding versions in a separate manifest.
    bindings = root / "bindings"
    bindings.mkdir()
    (bindings / "Cargo.toml").write_text("""[package]
name = "studio-gtk-compatible"
version = "0.0.0"
edition = "2024"
[features]
standalone = []
ui-checks = []
[lib]
path = "../package/marknoria-gtk/native/linux/src/lib.rs"
[dependencies]
marknoria = { path = "../package/marknoria-gtk", default-features = false, features = ["syntax-full", "diagram-png"] }
serde_json = "1.0.151"
regex = "=1.13.1"
gtk4 = { version = "=0.11.5", features = ["v4_14"] }
libadwaita = { version = "=0.9.2", features = ["v1_7"] }
sourceview5 = { version = "=0.11.2", features = ["v5_6"] }
""")
    host = root / "combined"
    (host / "src").mkdir(parents=True)
    studio = json.dumps(str(SCRIPTS.parent / "native/gnome"), ensure_ascii=False)
    (host / "Cargo.toml").write_text(f"""[package]
name = "studio-consumer-probe"
version = "0.0.0"
edition = "2024"
[dependencies]
codex-thread-studio-gnome = {{ path = {studio}, features = ["reader-sdk-check"] }}
tokio = {{ version = "1", features = ["rt-multi-thread"] }}
marknoria-gtk = {{ package = "studio-gtk-compatible", path = "../bindings" }}
""")
    entry = "marknoria-desktop.rs" if desktop else "marknoria-host.rs"
    shutil.copyfile(SCRIPTS / "test-support" / entry, host / "src/main.rs")
    shutil.copyfile(SCRIPTS / "test-support/marknoria-pane.rs", host / "src/pane.rs")


def desktop_result(output):
    # Keep navigation results even when GTK could not fit its table controls.
    workset, = output.glob("navigation-workset-*")
    navigation = json.loads((workset / "navigation.json").read_text())
    log = (workset / "app.log").read_text(errors="replace")
    clipped = sorted(set(re.findall(
        r"Trying to measure (mn-table-[\w-]+) [^\n]*?for width of (\d+), but it needs at least (\d+)",
        log)))
    bounds = json.loads((workset / "table-bounds.json").read_text())
    outside = [name for name, rect in bounds.items()
               if rect["width"] <= 0 or rect.get("height", 1) <= 0
               or rect["x"] < max(0, rect.get("left", 0))
               or rect["x"] + rect["width"] > rect["window"]]
    checks = navigation["assertions"]
    passed = navigation["ok"] and bool(checks) and all(item["passed"] for item in checks)
    result = dict(ok=passed and not clipped and not outside, navigation=passed, checks=len(checks),
                  outsideWindow=outside,
                  tableOverflow=[dict(widget=name, available=int(width), minimum=int(needed))
                                 for name, width, needed in clipped])
    (output / "result.json").write_text(json.dumps(result, indent=2) + "\n")
    print(json.dumps(result))
    if not result["ok"]:
        raise SystemExit("Desktop checks failed. Inspect result.json and the saved screenshots.")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("delivery", type=Path, help="Verified M4 handoff directory")
    source = parser.add_mutually_exclusive_group()
    source.add_argument("--long-table", action="store_true", help="Generate a large UTF-8 table row and check its neighbors")
    source.add_argument("--document", type=Path, help="Test a private copy of a Markdown file with headings")
    parser.add_argument("--desktop", type=Path, help="Run full Studio under private Wayland and save reports in a new directory")
    parser.add_argument("--gateway", type=Path, help="Use a private Linux gateway built with --features reader-sdk-check")
    parser.add_argument("--interrupt", action="store_true",
                        help="Replace and cancel in-flight gateway transfers after receiving bytes")
    parser.add_argument("--interrupt-index", action="store_true",
                        help="Cancel, close and replace active GTK index workers on Linux")
    parser.add_argument("--line", type=int, help="Source target (default 7, or 6 with --long-table)")
    parser.add_argument("--verify-table-line", type=int, action="append", default=[], metavar="LINE",
                        help="Compare a plain pipe row, including <br>, with both SDK projections (repeatable)")
    parser.add_argument("--zh-dark", action="store_true",
                        help="Check the Chinese dark host and SDK table labels")
    parser.add_argument("--snapshots", type=Path, help="New private output directory for four reader widths")
    parser.add_argument("--experiment", type=Path, help="Apply the pinned local long-row patch inside scratch only")
    parser.add_argument("--cell-dialog", action="store_true", help="Open and copy the generated full cell on private Wayland")
    args = parser.parse_args()
    if args.desktop and (not args.gateway or args.long_table or args.line or
                         args.verify_table_line or args.interrupt or args.interrupt_index or args.snapshots or args.cell_dialog):
        parser.error("--desktop requires --gateway and supports --experiment, --document and --zh-dark")
    if args.zh_dark and args.cell_dialog:
        parser.error("--cell-dialog uses English accessibility names")
    if args.interrupt_index and not args.gateway:
        parser.error("--interrupt-index requires --gateway")
    if args.interrupt and not args.gateway:
        parser.error("--interrupt requires --gateway")
    if args.cell_dialog and (not args.long_table or args.line not in (None, 6)):
        parser.error("--cell-dialog requires --long-table targeting line 6")
    if args.line is None:
        args.line = 6 if args.long_table else 7
    if args.long_table:
        args.verify_table_line.extend((5, 6, 7))
    checks = sorted(set(args.verify_table_line))
    if args.line < 1 or any(line < 1 for line in checks) or len(checks) > 32:
        parser.error("Expected positive lines and at most 32 table checks")
    if args.snapshots and args.snapshots.exists():
        parser.error("Use a new output directory")
    if args.document and (not args.document.is_file() or args.document.stat().st_size > 64 * 1024**2):
        parser.error("Expected a regular file up to 64 MiB")
    with tempfile.TemporaryDirectory(prefix="studio-sdk-") as scratch:
        root = Path(scratch).resolve()
        prepare(args.delivery.resolve(), root, args.experiment, desktop=bool(args.desktop))
        target = Path(os.environ.get("CARGO_TARGET_DIR", root / "target")).resolve()
        build = dict(os.environ, CARGO_TARGET_DIR=str(target), CARGO_PROFILE_DEV_DEBUG="0")
        cargo = ["cargo", "build", "--offline", "--locked", "-j", "2"]
        subprocess.run([*cargo, "--features", "gnome", "--bin", "marknoria-native-worker"],
                       cwd=root / "package/marknoria-gtk", env=build, check=True)
        host = root / "combined"
        subprocess.run(["cargo", "generate-lockfile", "--offline"], cwd=host, env=build, check=True)
        subprocess.run(cargo, cwd=host, env=build, check=True)
        if args.desktop:
            bundle = root / "bundle"
            bundle.mkdir(mode=0o700)
            for source, filename in [
                (target / "debug/studio-consumer-probe", "codex-thread-studio-gnome"),
                (target / "debug/marknoria-native-worker", "marknoria-native-worker"),
                (args.gateway.resolve(strict=True), "codex-thread-studio-gateway"),
            ]:
                shutil.copy2(source, bundle / filename)
            cmd = [sys.executable, str(SCRIPTS / "smoke-gnome-navigation.py"), str(bundle),
                   "--output", str(args.desktop.resolve()), "--sdk-reader"]
            if args.zh_dark:
                cmd.append("--sdk-zh-dark")
            if args.document:
                cmd.extend(["--sdk-document", str(args.document.resolve())])
            output = args.desktop.resolve()
            output.mkdir(mode=0o700, parents=True, exist_ok=False)

            def digest(path):
                with path.open('rb') as stream:
                    return hashlib.file_digest(stream, 'sha256').hexdigest()

            inputs = dict(sdk=REVISION, archive=SOURCE, profile="dev", readOnly=True, zhDark=args.zh_dark,
                          experiment=EXPERIMENT if args.experiment else None,
                          binaries={p.name: digest(p) for p in sorted(bundle.iterdir())})
            if args.document:
                inputs["documentBytes"] = args.document.stat().st_size
                original = digest(args.document)
            (output / "inputs.json").write_text(json.dumps(inputs, indent=2) + "\n")
            subprocess.run(cmd, check=True)
            if args.document and digest(args.document) != original:
                raise RuntimeError("Original document changed during testing")
            desktop_result(output)
            return
        home = root / "home"
        home.mkdir()
        fixture = home / "review.md"
        if args.document:
            shutil.copyfile(args.document, fixture)
        elif args.long_table:
            fixture.write_bytes(long_cell.document())
        else:
            fixture.write_text("# Project review\n\n| Stage | State |\n| --- | --- |\n| GTK | Ready |\n\n## Details\n\nSource anchor\n")
        fixture.chmod(0o400)
        with fixture.open("rb") as source:
            original = hashlib.file_digest(source, "sha256").digest()
        env = dict(os.environ, HOME=str(home), XDG_CONFIG_HOME=str(home / "config"),
                   XDG_DATA_HOME=str(home / "data"), XDG_CACHE_HOME=str(home / "cache"),
                   GDK_BACKEND="wayland", GIO_USE_VFS="local", GIO_USE_VOLUME_MONITOR="unix")
        env.pop("STUDIO_SDK_CAPTURE", None)
        env.pop("STUDIO_SDK_CELL_DIALOG", None)
        env.pop("STUDIO_SDK_GATEWAY", None)
        env.pop("STUDIO_SDK_INTERRUPT", None)
        env.pop("STUDIO_SDK_INTERRUPT_INDEX", None)
        if args.gateway:
            gateway = args.gateway.resolve(strict=True)
            if not gateway.is_file() or not os.access(gateway, os.X_OK):
                parser.error("Expected an executable gateway")
            project = home / "project"
            project.mkdir(mode=0o700)
            (home / "outside.md").write_text("# Outside project")
            (project / "external.md").symlink_to(home / "outside.md")
            fixture.rename(project / "review.md")
            fixture = project / "review.md"
            if args.interrupt or args.interrupt_index:
                # A separate completed read-only snapshot is required for GTK.
                old = project / "pending.md"
                with old.open("wb") as out:
                    for i in range(1024):
                        out.write(f"## Pending {i}\n\n".encode() + b"x" * 4096 + b"\n\n")
                old.chmod(0o400)
            if args.interrupt:
                env["STUDIO_SDK_INTERRUPT"] = "1"
            if args.interrupt_index:
                env["STUDIO_SDK_INTERRUPT_INDEX"] = "1"
            # A regular file cannot contain a MarkNoria document cache.
            # A regression to the gateway's indexed open must fail here.
            (home / "reader-cache").write_bytes(b"no gateway index")
            snapshots = home / "snapshots"
            snapshots.mkdir(mode=0o700)
            env.update(STUDIO_SDK_GATEWAY="1", CODEX_THREAD_STUDIO_GATEWAY_BIN=str(gateway),
                       CODEX_HOME=str(home / "codex"), READER_CACHE_DIR=str(home / "reader-cache"),
                       CODEX_THREAD_STUDIO_CODEX_BIN="/nonexistent/sdk-codex",
                       CODEX_THREAD_STUDIO_OPENCODE_BIN="/nonexistent/sdk-opencode", TMPDIR=str(snapshots))
            env.pop("CODEX_THREAD_STUDIO_BACKENDS_CONFIG", None)
        driver = [sys.executable, str(Path(long_cell.__file__).resolve())] if args.cell_dialog else []
        env.pop("STUDIO_SDK_ZH", None)
        if args.zh_dark:
            env["STUDIO_SDK_ZH"] = "1"
        env.pop("STUDIO_SDK_SEARCH", None)
        exercise_search = not args.long_table and not args.document
        if exercise_search:
            env["STUDIO_SDK_SEARCH"] = "1"
        if args.snapshots:
            env["STUDIO_SDK_CAPTURE"] = "1"
        with isolated_environment(env, headless=True) as private:
            subprocess.run([
                "dbus-run-session", "--", "mutter", "--headless", "--wayland", "--no-x11",
                "--wayland-display", "studio-sdk", "--virtual-monitor", "1600x1000", "--",
                "env", "G_DEBUG=fatal-criticals", *driver, str(target / "debug/studio-consumer-probe"),
                str(target / "debug/marknoria-native-worker"), str(args.line), *map(str, checks)
            ], cwd=home, env=private, timeout=160 if args.gateway else 60, check=True)
        if args.gateway and not (home / "snapshot-removed").is_file():
            raise RuntimeError("Gateway snapshot cleanup was not verified")
        if args.gateway and (home / "reader-cache").read_bytes() != b"no gateway index":
            raise RuntimeError("Gateway index sentinel changed")
        if args.gateway and any(snapshots.glob("studio-snapshot-*")):
            raise RuntimeError("Gateway export left a private snapshot directory")
        if args.interrupt and not (home / "interrupt-verified").is_file():
            raise RuntimeError("Gateway interrupt checks were skipped")
        if args.interrupt_index and not (home / "index-verified").is_file():
            raise RuntimeError("GTK index interrupt checks were skipped")
        if args.interrupt_index and any((home / "indexes").glob("mn-reader-*")):
            raise RuntimeError("GTK index directory survived close")
        if args.cell_dialog and (home / "dialog-verified").read_text() != str(len(long_cell.value().encode())):
            raise RuntimeError("Incomplete clipboard check")
        if (home / "probe-completed").read_text() != str(args.line):
            raise RuntimeError("Incomplete host run")
        with fixture.open("rb") as source:
            if hashlib.file_digest(source, "sha256").digest() != original:
                raise RuntimeError("Fixture changed")
        layouts = []
        if exercise_search and not (home / "search-verified").is_file():
            raise RuntimeError("Missing Studio search check")
        if args.snapshots:
            if exercise_search and not (home / "menu-verified").is_file():
                raise RuntimeError("Missing compact mode switch check")
            for line in (home / "layout").read_text().splitlines():
                width, actions, clipped = map(int, line.split())
                layouts.append(dict(width=width, actions=actions, clipped=clipped))
            if [row["width"] for row in layouts] != [700, 500, 420, 920]:
                raise RuntimeError("Missing layout observations")
            args.snapshots.mkdir(mode=0o700)
            for width in (700, 500, 420, 920):
                name = f"review-{width}.png"
                shutil.copyfile(home / name, args.snapshots / name)
        valid = all(not row["clipped"] for row in layouts)
        if exercise_search or args.long_table:
            valid = valid and all(row["actions"] >= 8 for row in layouts)
        print(json.dumps({"ok": valid, "revision": REVISION, "readOnly": True,
                          "zhDark": args.zh_dark, "search": exercise_search, "modeMenu": bool(exercise_search and args.snapshots), "layouts": layouts,
                          "experiment": EXPERIMENT if args.experiment else None, "verifiedRows": checks, "cellDialog": args.cell_dialog,
                          "gatewayCacheBlocked": bool(args.gateway), "gatewaySnapshot": bool(args.gateway), "interrupt": args.interrupt,
                          "interruptIndex": args.interrupt_index, "sourceLine": args.line, "bytes": fixture.stat().st_size}))
        if not valid:
            raise SystemExit("Table controls are missing or outside the reader. See the saved captures.")


if __name__ == "__main__":
    main()
