import importlib.util
from pathlib import Path
import tempfile
import unittest
import zipfile
import sys
sys.path.insert(0, str(Path(__file__).resolve().parents[1]))

ROOT = Path(__file__).resolve().parents[1]

class DistributionTests(unittest.TestCase):
    def test_runtime_product_name_stays_donnie(self):
        patch = (ROOT / 'branding.diff.txt').read_text(encoding='utf-8')
        added = '\n'.join(line for line in patch.splitlines() if line.startswith('+'))
        self.assertIn('w!("Donnie")', added)
        self.assertIn('about = "Donnie - Run', added)
        self.assertNotIn('Donnie - larp', added)
        self.assertNotIn('Donnie (larp base)', added)
        self.assertIn('"look.title": "Donnie"', added)

    def test_complete_package_preserves_dependencies_and_disjoint_release_prefix(self):
        import distribution as d
        import subprocess
        import json
        with tempfile.TemporaryDirectory() as folder:
            source = Path(folder)
            subprocess.run(['git', 'init', '-q', str(source)], check=True)
            (source / 'LICENSE').write_text('fixture source license')
            subprocess.run(['git', 'add', 'LICENSE'], cwd=source, check=True)
            (source / 'target/release').mkdir(parents=True)
            (source / 'target/release/larp.exe').write_bytes(b'new branded runtime')
            full = source / 'full.zip'
            with zipfile.ZipFile(full, 'w') as archive:
                archive.writestr('Larp/bin/larp.exe', b'old runtime')
                archive.writestr('Larp/bin/fsr/vendor.dll', b'vendor bytes')
                archive.writestr('Larp/bin/shader-replace/0.dxil', 'compiled 0')
                for index in range(1, 174):
                    archive.writestr(f'Larp/bin/shader-replace/heap/{index}.dxil', f'compiled {index}')
            original = d.PINS['nvidia']['sha256']
            try:
                d.PINS['nvidia']['sha256'] = d.digest(full)
                d.seed_shaders('nvidia', full, source)
                package = d.package('nvidia', full, source, source / 'output')
                with zipfile.ZipFile(package) as archive:
                    self.assertEqual(archive.read('bin/larp.exe'), b'new branded runtime')
                    self.assertEqual(archive.read('bin/fsr/vendor.dll'), b'vendor bytes')
                    self.assertEqual(archive.read('source/larp/LICENSE'), b'fixture source license')
                    provenance = json.loads(archive.read('DONNIE-PROVENANCE.json'))
                    self.assertEqual(provenance['release_tag_prefix'], 'donnielarp-nvidia-')
                    self.assertFalse(provenance['release_tag_prefix'].startswith('donnie-'))
                    self.assertEqual(provenance['replacement_shaders'], 'verified upstream FULL bytes')
            finally:
                d.PINS['nvidia']['sha256'] = original

    def test_verified_shader_seed_preserves_exact_bytes_and_variants(self):
        import distribution as d
        self.assertTrue(hasattr(d, 'seed_shaders'), 'verified upstream shader reuse is missing')
        with tempfile.TemporaryDirectory() as folder:
            source = Path(folder)
            full = source / 'full.zip'
            with zipfile.ZipFile(full, 'w') as archive:
                for index in range(174):
                    archive.writestr(f'Larp/bin/shader-replace/heap/{index}.dxil', f'compiled {index}')
            original = d.PINS['nvidia']['sha256']
            try:
                d.PINS['nvidia']['sha256'] = d.digest(full)
                d.seed_shaders('nvidia', full, source)
                files = list((source / 'target/shader-replace').rglob('*.dxil'))
                self.assertEqual(len(files), 174)
                self.assertEqual((source / 'target/shader-replace/heap/173.dxil').read_bytes(), b'compiled 173')
                full.write_bytes(b'corrupt')
                with self.assertRaisesRegex(ValueError, 'SHA-256 mismatch'):
                    d.seed_shaders('nvidia', full, source)
            finally:
                d.PINS['nvidia']['sha256'] = original

    def test_partial_replacement_shaders_are_rejected(self):
        import distribution as d
        with tempfile.TemporaryDirectory() as folder:
            source = Path(folder)
            import subprocess
            subprocess.run(['git', 'init', '-q', str(source)], check=True)
            full = source / 'full.zip'
            with zipfile.ZipFile(full, 'w') as archive:
                archive.writestr('Larp/bin/larp.exe', b'upstream')
            (source / 'target/release').mkdir(parents=True)
            (source / 'target/release/larp.exe').write_bytes(b'new')
            (source / 'target/shader-replace').mkdir()
            (source / 'target/shader-replace/one.dxil').write_bytes(b'compiled')
            original = d.PINS['amd']['sha256']
            try:
                d.PINS['amd']['sha256'] = d.digest(full)
                with self.assertRaisesRegex(ValueError, 'Expected 176 replacement shaders'):
                    d.package('amd', full, source, source / 'output')
            finally:
                d.PINS['amd']['sha256'] = original

    def test_corrupt_dependency_is_rejected_before_packaging(self):
        import distribution as d
        with tempfile.TemporaryDirectory() as folder:
            full = Path(folder) / 'corrupt.zip'
            full.write_bytes(b'not the pinned FULL dependency')
            with self.assertRaisesRegex(ValueError, 'SHA-256 mismatch'):
                d.package('amd', full, Path(folder), Path(folder) / 'output')

    def test_missing_engine_cannot_be_distributed(self):
        import distribution as d
        with tempfile.TemporaryDirectory() as folder:
            full = Path(folder) / 'full.zip'
            with zipfile.ZipFile(full, 'w') as archive:
                archive.writestr('Larp/bin/larp.exe', b'upstream executable must never be reused')
            original = d.PINS['amd']['sha256']
            try:
                d.PINS['amd']['sha256'] = d.digest(full)
                with self.assertRaisesRegex(ValueError, 'Release executable'):
                    d.package('amd', full, Path(folder), Path(folder) / 'output')
            finally:
                d.PINS['amd']['sha256'] = original

    def test_builder_exists(self):
        self.assertTrue((ROOT / 'distribution.py').is_file(), 'reproducible Donnie larp builder is missing')

    def test_source_and_full_dependencies_are_pinned_per_gpu(self):
        if not (ROOT / 'distribution.py').exists():
            self.fail('source pin and FULL dependency verification are missing')
        import json
        pins = json.loads((ROOT / 'upstream.json').read_text())
        self.assertEqual(pins['nvidia']['commit'], '05e5f00aa226cfe34a59321f898fce24e9fbbc67')
        self.assertEqual(pins['amd']['commit'], 'e23da0ae27cf804464fc89789bd8dec8e0ba6374')
        self.assertNotEqual(pins['nvidia']['sha256'], pins['amd']['sha256'])
        self.assertTrue(all('FULL.zip' in p['asset'] for p in pins.values()))

if __name__ == '__main__':
    unittest.main()
