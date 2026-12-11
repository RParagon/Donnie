"""Donnie Alpha build: pins, patch series and packaging, without network or a Windows toolchain."""
import io
import json
from pathlib import Path
import re
import subprocess
import sys
import tempfile
import unittest
import zipfile

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT))
import build  # noqa: E402

HEX40 = re.compile(r'^[0-9a-f]{40}$')
HEX64 = re.compile(r'^[0-9a-f]{64}$')


class Pins(unittest.TestCase):
    def test_each_gpu_is_pinned_to_a_commit_and_a_checked_package(self):
        self.assertTrue(build.PINS['repository'].startswith('https://'))
        self.assertRegex(build.PINS['bundle']['sha256'], HEX64)
        for gpu in build.GPUS:
            pin = build.PINS[gpu]
            self.assertRegex(pin['commit'], HEX40)
            self.assertTrue(pin['branch'].startswith('release/'))
            self.assertRegex(pin['full']['sha256'], HEX64)
            self.assertGreater(pin['full']['dxil'], 0)
            self.assertTrue(pin['full']['urls'])
            for url in pin['full']['urls']:
                self.assertTrue(url.startswith('https://github.com/'), url)

    def test_the_bundle_ref_of_a_pin_is_its_own_or_its_release_branch(self):
        # A release candidate is a tag no branch holds: the pin names the ref the backup bundle has it under.
        self.assertEqual(build.bundle_ref({'branch': 'release/v1.3.0'}), 'refs/heads/release/v1.3.0')
        self.assertEqual(build.bundle_ref({'branch': 'release/v1.3.1', 'ref': 'refs/tags/v1.3.1-rc.4'}), 'refs/tags/v1.3.1-rc.4')
        for gpu in build.GPUS:
            self.assertRegex(build.bundle_ref(build.PINS[gpu]), r'^refs/(heads|tags)/\S+$')

    def test_the_two_gpus_are_built_from_their_own_release(self):
        self.assertNotEqual(build.PINS['nvidia']['commit'], build.PINS['amd']['commit'])
        self.assertNotEqual(build.PINS['nvidia']['full']['sha256'], build.PINS['amd']['full']['sha256'])

    def test_version_is_semantic(self):
        self.assertRegex(build.version(), r'^\d+\.\d+\.\d+$')


class Series(unittest.TestCase):
    def test_each_gpu_has_an_ordered_series_of_small_text_patches(self):
        for gpu in build.GPUS:
            series = build.patches(gpu)
            self.assertGreaterEqual(len(series), 1)
            for path in series:
                data = path.read_bytes()
                self.assertLess(len(data), 640 * 1024, path.name)  # docs/asset-policy.md
                self.assertNotIn(b'\r', data, f'{path.name}: git am needs LF line ends')
                text = data.decode('utf-8')
                self.assertTrue(text.startswith('From 0000000000000000000000000000000000000000 '), path.name)
                self.assertIn('\nSubject: [PATCH', text)

    def test_both_series_end_with_the_donnie_look_and_the_launcher_lock(self):
        for gpu in build.GPUS:
            last = build.patches(gpu)[-1].read_text(encoding='utf-8')
            self.assertIn('apps/larp/src/donnie.rs', last)
            self.assertIn('LAUNCHERDORAFA_DONNIE', last)
            self.assertIn('DONNIE ALPHA', last)

    def test_each_switch_of_the_series_is_in_the_readme(self):
        # A switch nobody can find is a switch nobody can turn off.
        readme = (ROOT / 'README.md').read_text(encoding='utf-8')
        for gpu in build.GPUS:
            added = '\n'.join(line for path in build.patches(gpu)
                              for line in path.read_text(encoding='utf-8').splitlines() if line.startswith('+'))
            for switch in sorted(set(re.findall(r'"(DONNIE_ALPHA_[A-Z_]+)"', added))):
                self.assertIn(switch, readme, f'{gpu}: {switch}')

    def test_the_series_changes_no_shader(self):
        # The FULL package's compiled shaders are kept byte for byte only because of this.
        for gpu in build.GPUS:
            for path in build.patches(gpu):
                touched = re.findall(r'^diff --git a/(\S+)', path.read_text(encoding='utf-8'), re.M)
                self.assertFalse([t for t in touched if t.startswith('shaders/')], path.name)

    def test_a_gap_in_the_numbering_is_refused(self):
        with tempfile.TemporaryDirectory() as tmp:
            folder = Path(tmp) / 'patches' / 'nvidia'
            folder.mkdir(parents=True)
            (folder / '0001-a.patch.txt').write_text('x')
            (folder / '0003-b.patch.txt').write_text('x')
            old = build.ROOT
            try:
                build.ROOT = Path(tmp)
                with self.assertRaisesRegex(ValueError, 'not numbered in order'):
                    build.patches('nvidia')
            finally:
                build.ROOT = old


def fake_full(path, dxil):
    with zipfile.ZipFile(path, 'w') as z:
        z.writestr('Larp/bin/larp.exe', b'MZupstream')
        z.writestr('Larp/bin/D3D12/D3D12Core.dll', b'agility')
        z.writestr('Larp/bin/dlss/nvngx_dlss.dll', b'dlss')
        z.writestr('Larp/bin/launch.ps1', 'larp.exe')
        z.writestr('Larp/configure.cmd', 'larp.exe')
        z.writestr('Larp/2b-Optional-Defender-Exclusion-RunAsAdmin.bat', 'x')
        z.writestr('Larp/options.ini', 'x')
        z.writestr('Larp/README.txt', 'larp')
        z.writestr('Larp/BUILD.txt', 'build')
        z.writestr('Larp/LICENSE.txt', 'GPL')
        z.writestr('Larp/controls.example.ini', 'x')
        for n in range(dxil):
            z.writestr(f'Larp/bin/shader-replace/{n:016x}.compute.dxil', bytes([n % 256]) * 7)
        z.writestr('Larp/bin/shader-replace/0000000000000000.compute.views', 'v')


class Packaging(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        self.dir = Path(self.tmp.name)
        self.full = self.dir / 'full.zip'
        self.pins = json.loads(json.dumps(build.PINS))
        fake_full(self.full, 3)
        self.pins['nvidia']['full']['sha256'] = build.digest(self.full)
        self.pins['nvidia']['full']['dxil'] = 3
        self.old_pins, build.PINS = build.PINS, self.pins
        self.source = self.dir / 'src'
        self.source.mkdir()
        subprocess.run(['git', 'init', '-q', str(self.source)], check=True)
        (self.source / 'LICENSE').write_text('GPL-3.0')
        (self.source / 'Cargo.lock').write_text('lock')
        (self.source / 'untracked.tmp').write_text('not source')
        subprocess.run(['git', 'add', 'LICENSE', 'Cargo.lock'], cwd=self.source, check=True)
        subprocess.run(['git', '-c', 'user.name=t', '-c', 'user.email=t@t', 'commit', '-qm', 'base'], cwd=self.source, check=True)
        self.exe = self.dir / 'larp.exe'
        self.exe.write_bytes(b'MZdonnie')

    def tearDown(self):
        build.PINS = self.old_pins
        self.tmp.cleanup()

    def test_the_package_keeps_the_full_layout_and_ships_donnie_alpha(self):
        out = build.package('nvidia', self.full, self.source, self.exe, self.dir / 'out')
        self.assertEqual(out.name, f'donnie-alpha-{build.version()}-windows-nvidia.zip')
        with zipfile.ZipFile(out) as z:
            names = set(z.namelist())
            self.assertEqual(z.read('bin/donnie-alpha.exe'), b'MZdonnie')
            self.assertEqual(z.read('bin/D3D12/D3D12Core.dll'), b'agility')
            self.assertEqual(z.read('bin/shader-replace/0000000000000002.compute.dxil'), bytes([2]) * 7)
            self.assertIn('bin/shader-replace/0000000000000000.compute.views', names)
            for gone in ('bin/larp.exe', 'bin/launch.ps1', 'configure.cmd', 'options.ini',
                         '2b-Optional-Defender-Exclusion-RunAsAdmin.bat', 'README.txt', 'BUILD.txt'):
                self.assertNotIn(gone, names)
            self.assertIn('larp-README.txt', names)
            self.assertIn('LICENSE.txt', names)
            self.assertIn('source/larp/LICENSE', names)
            self.assertIn('source/larp/Cargo.lock', names)
            self.assertNotIn('source/larp/untracked.tmp', names)
            self.assertIn('source/donnie-alpha/build.py', names)
            for p in build.patches('nvidia'):
                self.assertIn('source/donnie-alpha/patches/nvidia/' + p.name, names)
            self.assertFalse([n for n in names if n.startswith('Larp/')])
            readme = z.read('LEIA-ME-DONNIE-ALPHA.txt').decode()
            self.assertIn('Launcher do Rafa', readme)
            self.assertIn(build.PINS['base'].split(' (')[0], readme)
            self.assertNotIn('{', readme)
            provenance = json.loads(z.read('DONNIE-ALPHA.json'))
        self.assertEqual(provenance['executable']['sha256'], build.digest(self.exe))
        self.assertEqual(provenance['base_commit'], self.pins['nvidia']['commit'])
        self.assertEqual(provenance['release_tag'], f'donniealpha-v{build.version()}')
        self.assertEqual(set(provenance['patches']), {p.name for p in build.patches('nvidia')})
        sha = (out.parent / (out.name + '.sha256')).read_text()
        self.assertEqual(sha, f'{build.digest(out)}  {out.name}\n')

    def test_a_full_package_with_other_bytes_is_refused(self):
        self.pins['nvidia']['full']['sha256'] = '0' * 64
        with self.assertRaisesRegex(ValueError, 'SHA-256'):
            build.package('nvidia', self.full, self.source, self.exe, self.dir / 'out')

    def test_shaders_are_seeded_and_counted(self):
        self.assertEqual(build.seed_shaders('nvidia', self.full, self.source), 3)
        self.assertTrue((self.source / 'target/shader-replace/0000000000000001.compute.dxil').is_file())
        self.pins['nvidia']['full']['dxil'] = 4
        with self.assertRaisesRegex(ValueError, 'compiled shaders'):
            build.seed_shaders('nvidia', self.full, self.source)

    def test_a_path_outside_the_wrapper_is_refused(self):
        bad = self.dir / 'bad.zip'
        with zipfile.ZipFile(bad, 'w') as z:
            z.writestr('Larp/../evil.dll', b'x')
        with zipfile.ZipFile(bad) as z, self.assertRaisesRegex(ValueError, 'unexpected path'):
            build.full_members(z)


class Downloads(unittest.TestCase):
    def test_a_kept_file_with_the_pinned_bytes_is_used_without_network(self):
        with tempfile.TemporaryDirectory() as tmp:
            kept = Path(tmp) / 'f.zip'
            kept.write_bytes(b'pinned')
            self.assertEqual(build.download(['https://invalid.invalid/x'], kept, build.digest(kept)), kept)

    def test_no_mirror_with_the_pinned_bytes_is_an_error(self):
        with tempfile.TemporaryDirectory() as tmp:
            target = Path(tmp) / 'f.zip'
            target.write_bytes(b'other')
            with self.assertRaisesRegex(RuntimeError, 'no source gave'):
                build.download(['file:///nonexistent/donnie-alpha'], target, '0' * 64)
            self.assertFalse(target.exists())


class Folders(unittest.TestCase):
    def test_build_folders_stay_outside_the_repository(self):
        self.assertFalse(build.outside(ROOT / 'tmp', ROOT.parent))
        with tempfile.TemporaryDirectory() as tmp:
            self.assertTrue(build.outside(Path(tmp), ROOT.parent))
        with self.assertRaises(SystemExit):
            build.main(['--gpu', 'nvidia', '--workspace', str(ROOT / 'ws'), '--dependencies', '/tmp/d', '--output', '/tmp/o'])


if __name__ == '__main__':
    unittest.main()
