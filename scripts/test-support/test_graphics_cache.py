from pathlib import Path
import json
import tempfile
import unittest

from graphics_cache import seed_graphics_cache


class GraphicsCache(unittest.TestCase):
    def setUp(self):
        temp = tempfile.TemporaryDirectory()
        self.addCleanup(temp.cleanup)
        self.base = Path(temp.name)
        self.source = self.base/'source-search-old'
        self.target = self.base/'source-search-new'
        self.target.mkdir()
        self.cache = self.source/'cache'
        self.driver = self.cache/'mesa_shader_cache'
        self.driver.mkdir(parents=True)
        (self.driver/'shader').write_bytes(b'fixture')
        (self.cache/'studio').write_text('application data')
        self.record = self.source/'measurement.json'
        self.record.write_text(json.dumps(dict(ok=True, sourcesUnchanged=True, ownedCleanup=True)))

    def seed(self):
        seed_graphics_cache(self.source, self.target, 'source-search-')

    def test_only_graphics_are_seeded(self):
        self.seed()
        self.assertEqual((self.target/'cache/mesa_shader_cache/shader').read_bytes(), b'fixture')
        self.assertFalse((self.target/'cache/studio').exists())
        manifest = json.loads((self.target/'graphics-cache-seed.json').read_text())
        self.assertEqual(list(manifest['files']), ['mesa_shader_cache/shader'])
        with self.assertRaises(ValueError):
            self.seed()

    def test_requires_completed_same_suite(self):
        with self.assertRaises(ValueError):
            seed_graphics_cache(self.source, self.target, 'flow-pipeline-')
        self.record.write_text('{"ok":true}')
        with self.assertRaises(ValueError):
            self.seed()

    def test_symlinked_file_or_parent_is_rejected(self):
        for item in (self.driver/'link', self.cache/'nvidia', self.source, self.record, self.cache):
            with self.subTest(item=item):
                orig = item.with_suffix('.orig')
                if item.exists():
                    item.rename(orig)
                item.symlink_to(orig)
                with self.assertRaises(ValueError):
                    self.seed()
                item.unlink()
                if orig.exists():
                    orig.rename(item)
                self.assertFalse((self.target/'cache').exists())

    def test_reject_large_sparse_file(self):
        with (self.driver/'large').open('wb') as stream:
            stream.truncate(129*1024*1024)
        with self.assertRaises(ValueError):
            self.seed()
        self.assertFalse((self.target/'cache').exists())


if __name__ == '__main__':
    unittest.main()
