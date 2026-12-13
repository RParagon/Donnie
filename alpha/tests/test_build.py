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
    def test_the_base_is_pinned_to_a_commit_a_backup_and_a_checked_package(self):
        self.assertTrue(build.PINS['repository'].startswith('https://'))
        self.assertRegex(build.PINS['commit'], HEX40)
        self.assertRegex(build.PINS['source_backup']['sha256'], HEX64)
        self.assertTrue(build.PINS['source_backup']['url'].startswith('https://github.com/'))
        full = build.PINS['full']
        self.assertRegex(full['sha256'], HEX64)
        self.assertGreater(full['dxil'], 0)
        self.assertTrue(full['urls'])
        for url in full['urls']:
            self.assertTrue(url.startswith('https://github.com/'), url)

    def test_the_backup_folder_names_the_pinned_tag_object_or_commit(self):
        # GitHub names a tag's source zip after the tag object; the pin says which folder that is.
        self.assertTrue(build.PINS['source_backup']['folder'].startswith('skuza-oss-vodka-'))

    def test_version_is_semantic(self):
        self.assertRegex(build.version(), r'^\d+\.\d+\.\d+$')

    def test_both_gpus_get_their_own_build_id(self):
        self.assertNotEqual(build.build_id('nvidia'), build.build_id('amd'))
        self.assertIn(build.version(), build.build_id('amd'))


class Series(unittest.TestCase):
    def test_the_series_is_ordered_small_text_patches(self):
        series = build.patches()
        self.assertGreaterEqual(len(series), 1)
        for path in series:
            data = path.read_bytes()
            self.assertLess(len(data), 640 * 1024, path.name)  # docs/asset-policy.md
            self.assertNotIn(b'\r', data, f'{path.name}: git am needs LF line ends')
            text = data.decode('utf-8')
            self.assertTrue(text.startswith('From 0000000000000000000000000000000000000000 '), path.name)
            self.assertIn('\nSubject: [PATCH', text)

    def test_the_series_ends_with_the_donnie_look_and_the_launcher_lock(self):
        last = build.patches()[-1].read_text(encoding='utf-8')
        self.assertIn('apps/larp/src/donnie.rs', last)
        self.assertIn('LAUNCHERDORAFA_DONNIE', last)
        self.assertIn('Donnie Alpha', last)

    def test_each_switch_of_the_series_is_in_the_readme(self):
        # A switch nobody can find is a switch nobody can turn off.
        readme = (ROOT / 'README.md').read_text(encoding='utf-8')
        added = '\n'.join(line for path in build.patches()
                          for line in path.read_text(encoding='utf-8').splitlines() if line.startswith('+'))
        for switch in sorted(set(re.findall(r'"(DONNIE_ALPHA_[A-Z0-9_]+)"', added))):
            self.assertIn(switch, readme, switch)

    def test_the_series_changes_no_shader(self):
        # The release package's compiled shaders are kept byte for byte only because of this.
        for path in build.patches():
            touched = re.findall(r'^diff --git a/(\S+)', path.read_text(encoding='utf-8'), re.M)
            self.assertFalse([t for t in touched if t.startswith('shaders/')], path.name)

    def test_a_gap_in_the_numbering_is_refused(self):
        with tempfile.TemporaryDirectory() as tmp:
            folder = Path(tmp) / 'patches' / 'vodka'
            folder.mkdir(parents=True)
            (folder / '0001-a.patch.txt').write_text('x')
            (folder / '0003-b.patch.txt').write_text('x')
            old = build.ROOT
            try:
                build.ROOT = Path(tmp)
                with self.assertRaisesRegex(ValueError, 'not numbered in order'):
                    build.patches()
            finally:
                build.ROOT = old


def fake_full(path, dxil):
    with zipfile.ZipFile(path, 'w') as z:
        z.writestr('vodka.exe', b'MZupstream')
        z.writestr('vodka-launcher.exe', b'MZlauncher')
        z.writestr('D3D12/D3D12Core.dll', b'agility')
        z.writestr('dlss/nvngx_dlss.dll', b'dlss')
        z.writestr('streamline/sl.interposer.dll', b'sl')
        z.writestr('SDL3.dll', b'sdl')
        z.writestr('scripts/get-runtimes.ps1', 'vodka.exe')
        z.writestr('linux/run.sh', 'x')
        z.writestr('README.md', 'vodka')
        z.writestr('CHANGELOG.md', 'changes')
        z.writestr('LICENSE', 'GPL')
        z.writestr('licenses/D3D12MA-LICENSE.txt', 'MIT')
        for n in range(dxil):
            z.writestr(f'shader-replace/{n:016x}.compute.dxil', bytes([n % 256]) * 7)
        z.writestr('shader-replace/0000000000000000.compute.views', 'v')
        z.writestr('shader-replace/nvidia-od/0000000000000000.compute.dxil', b'od')


class Packaging(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        self.dir = Path(self.tmp.name)
        self.full = self.dir / 'full.zip'
        self.pins = json.loads(json.dumps(build.PINS))
        fake_full(self.full, 3)
        self.pins['full']['sha256'] = build.digest(self.full)
        self.pins['full']['dxil'] = 4  # three, and the heap variant
        self.old_pins, build.PINS = build.PINS, self.pins
        self.source = self.dir / 'src'
        self.source.mkdir()
        subprocess.run(['git', 'init', '-q', str(self.source)], check=True)
        (self.source / 'LICENSE').write_text('GPL-3.0')
        (self.source / 'Cargo.lock').write_text('lock')
        (self.source / 'untracked.tmp').write_text('not source')
        subprocess.run(['git', 'add', 'LICENSE', 'Cargo.lock'], cwd=self.source, check=True)
        subprocess.run(['git', '-c', 'user.name=t', '-c', 'user.email=t@t', 'commit', '-qm', 'base'], cwd=self.source, check=True)
        self.exe = self.dir / 'vodka.exe'
        self.exe.write_bytes(b'MZdonnie')

    def tearDown(self):
        build.PINS = self.old_pins
        self.tmp.cleanup()

    def test_the_package_puts_the_release_under_bin_and_ships_donnie_alpha(self):
        out = build.package('amd', self.full, self.source, self.exe, self.dir / 'out')
        self.assertEqual(out.name, f'donnie-alpha-{build.version()}-windows-amd.zip')
        with zipfile.ZipFile(out) as z:
            names = set(z.namelist())
            self.assertEqual(z.read('bin/donnie-alpha.exe'), b'MZdonnie')
            self.assertEqual(z.read('bin/D3D12/D3D12Core.dll'), b'agility')
            self.assertEqual(z.read('bin/SDL3.dll'), b'sdl')
            self.assertIn('bin/streamline/sl.interposer.dll', names)
            self.assertEqual(z.read('bin/shader-replace/0000000000000002.compute.dxil'), bytes([2]) * 7)
            self.assertIn('bin/shader-replace/nvidia-od/0000000000000000.compute.dxil', names)
            for gone in ('vodka.exe', 'bin/vodka.exe', 'bin/vodka-launcher.exe', 'bin/scripts/get-runtimes.ps1',
                         'bin/linux/run.sh', 'README.md', 'bin/README.md'):
                self.assertNotIn(gone, names)
            for top in ('LICENSE', 'licenses/D3D12MA-LICENSE.txt', 'vodka-README.md', 'vodka-CHANGELOG.md'):
                self.assertIn(top, names)
            self.assertIn('source/vodka/LICENSE', names)
            self.assertIn('source/vodka/Cargo.lock', names)
            self.assertNotIn('source/vodka/untracked.tmp', names)
            self.assertIn('source/donnie-alpha/build.py', names)
            for p in build.patches():
                self.assertIn('source/donnie-alpha/patches/vodka/' + p.name, names)
            readme = z.read('LEIA-ME-DONNIE-ALPHA.txt').decode()
            self.assertIn('Launcher do Rafa', readme)
            self.assertIn('VODKA', readme)
            self.assertNotIn('{', readme)
            provenance = json.loads(z.read('DONNIE-ALPHA.json'))
        self.assertEqual(provenance['executable']['sha256'], build.digest(self.exe))
        self.assertEqual(provenance['base_commit'], self.pins['commit'])
        self.assertEqual(provenance['gpu'], 'amd')
        self.assertIn('x86-64-v3', provenance['build'])
        self.assertEqual(provenance['release_tag'], f'donniealpha-v{build.version()}')
        self.assertEqual(set(provenance['patches']), {p.name for p in build.patches()})
        sha = (out.parent / (out.name + '.sha256')).read_text()
        self.assertEqual(sha, f'{build.digest(out)}  {out.name}\n')

    def test_a_release_package_with_other_bytes_is_refused(self):
        self.pins['full']['sha256'] = '0' * 64
        with self.assertRaisesRegex(ValueError, 'SHA-256'):
            build.package('nvidia', self.full, self.source, self.exe, self.dir / 'out')

    def test_shaders_are_seeded_and_counted(self):
        self.assertEqual(build.seed_shaders(self.full, self.source), 4)
        self.assertTrue((self.source / 'target/shader-replace/0000000000000001.compute.dxil').is_file())
        self.assertTrue((self.source / 'target/shader-replace/nvidia-od/0000000000000000.compute.dxil').is_file())
        self.pins['full']['dxil'] = 5
        with self.assertRaisesRegex(ValueError, 'compiled shaders'):
            build.seed_shaders(self.full, self.source)

    def test_a_path_that_climbs_out_is_refused(self):
        bad = self.dir / 'bad.zip'
        with zipfile.ZipFile(bad, 'w') as z:
            z.writestr('../evil.dll', b'x')
        with zipfile.ZipFile(bad) as z, self.assertRaisesRegex(ValueError, 'unexpected path'):
            build.full_members(z)

    def test_the_source_backup_is_unwrapped_and_made_one_commit(self):
        backup = self.dir / 'deps' / 'vodka-source.zip'
        backup.parent.mkdir()
        folder = 'skuza-oss-vodka-0000000'
        with zipfile.ZipFile(backup, 'w') as z:
            z.writestr(f'{folder}/Cargo.toml', '[workspace]')
            z.writestr(f'{folder}/apps/larp/src/main.rs', 'fn main() {}')
        self.pins['source_backup'] = {'url': 'https://invalid.invalid/x', 'sha256': build.digest(backup), 'folder': folder}
        repo = self.dir / 'fresh'
        subprocess.run(['git', 'init', '-q', str(repo)], check=True)
        build.from_backup(repo, backup.parent)
        self.assertEqual(sorted(build.tracked(repo)), ['Cargo.toml', 'apps/larp/src/main.rs'])
        with zipfile.ZipFile(backup, 'a') as z:
            z.writestr('elsewhere/x', 'x')
        self.pins['source_backup']['sha256'] = build.digest(backup)
        with self.assertRaisesRegex(ValueError, 'unexpected path'):
            build.from_backup(self.dir / 'other', backup.parent)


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
