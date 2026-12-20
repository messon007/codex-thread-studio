"""Seed only graphics caches between successful, same-suite Wayland fixtures."""
import hashlib
import json
import os
from pathlib import Path
import shutil


def seed_graphics_cache(source, root, prefix):
    source = source.absolute()
    if (source.parent != root.parent.absolute() or not source.name.startswith(prefix)
            or source.is_symlink() or not source.is_dir() or source.stat().st_uid != os.getuid()):
        raise ValueError(f'expected an owned {prefix} fixture')
    record = source/'measurement.json'
    if record.is_symlink() or not record.is_file():
        raise ValueError('fixture has no measurement')
    previous = json.loads(record.read_text())
    if not all(previous.get(k) is True for k in ('ok', 'sourcesUnchanged', 'ownedCleanup')):
        raise ValueError('expected a completed successful fixture')
    cache = source/'cache'
    if any(p.is_symlink() for p in [cache, cache/'nvidia']) or (root/'cache').exists():
        raise ValueError('expected private cache directories and a fresh destination')
    seeds = []
    size = 0
    for name in ('nvidia/GLCache', 'mesa_shader_cache', 'mesa_shader_cache_db', 'mesa_shader_cache_sf'):
        directory = cache/name
        if directory.is_symlink():
            raise ValueError('GPU cache must be a directory, not a link')
        if not directory.exists():
            continue
        if not directory.is_dir():
            raise ValueError('GPU cache must be a directory')
        for item in directory.rglob('*'):
            if item.is_symlink() or not (item.is_dir() or item.is_file()):
                raise ValueError('GPU cache contains a link or special file')
            if item.is_file():
                size += item.stat().st_size
                seeds.append(item)
                if len(seeds) > 8192 or size > 128*1024*1024:
                    raise ValueError('GPU cache exceeds 8192 files or 128 MiB')
    if not seeds:
        raise ValueError('no GPU caches in fixture')
    manifest = {}
    for item in seeds:
        relative = item.relative_to(cache)
        target = root/'cache'/relative
        target.parent.mkdir(parents=True, exist_ok=True)
        with item.open('rb') as stream:
            expected = hashlib.file_digest(stream, 'sha256').hexdigest()
        shutil.copyfile(item, target)
        with target.open('rb') as stream:
            if hashlib.file_digest(stream, 'sha256').hexdigest() != expected:
                raise ValueError('GPU cache changed during copy')
        manifest[str(relative)] = expected
    (root/'graphics-cache-seed.json').write_text(json.dumps(dict(
        source=source.name, files=manifest), indent=2)+'\n')
