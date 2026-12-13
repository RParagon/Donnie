"""Donnie Alpha: builds the Launcher do Rafa's port on the base of VODKA (skuza, GPL-3.0; a fork of larp).

The base is pinned (upstream.json; VODKA v0.7.0 since Donnie Alpha 2.0.0): the exact upstream commit and the
exact release package it shipped in (vodka-windows.zip), both checked by SHA-256. VODKA is one build for
NVIDIA and AMD, so both GPUs are built from the same commit and the same series, patches/vodka/, applied
with `git am` in order; nothing else in the source changes. The two zips differ only in their name and the
build id, so the Launcher do Rafa keeps its two ports. The release package gives everything that is not built
from Rust: the D3D12 Agility runtime, DLSS/Streamline, FSR, SDL3 and the replacement shaders (with their heap
variants), which the series does not touch and are kept byte for byte. In the Donnie Alpha zip all of it
sits under bin/, beside bin/donnie-alpha.exe, where the launcher looks. The zip carries the complete patched
source (GPL-3.0) and this build.

    python alpha/build.py --gpu nvidia --workspace C:/b/ws --dependencies C:/b/deps --output C:/b/out
"""
import argparse
import hashlib
import json
import os
from pathlib import Path, PurePosixPath
import shutil
import subprocess
import sys
import urllib.request
import zipfile

ROOT = Path(__file__).resolve().parent
PINS = json.loads((ROOT / 'upstream.json').read_text(encoding='utf-8'))
GPUS = ('nvidia', 'amd')
SERIES = 'vodka'
EXE = 'donnie-alpha.exe'
BUILT_AS = 'vodka.exe'
SHADERS = 'shader-replace/'
# VODKA's release files that the launcher does not use: its own launcher (the Launcher do Rafa starts
# donnie-alpha.exe itself, with its own settings), the helpers that set up or start vodka.exe by name, and the
# Linux scripts (the Launcher do Rafa is Windows only).
LEFT_OUT_SUFFIXES = ('.cmd', '.bat', '.ps1', '.sh')
LEFT_OUT = {'vodka.exe', 'vodka-launcher.exe'}
LEFT_OUT_FOLDERS = ('linux/', 'scripts/')
RENAMED = {'README.md': 'vodka-README.md', 'CHANGELOG.md': 'vodka-CHANGELOG.md'}
# Kept at the top of the zip (licences, credits), not under bin/.
TOP = ('LICENSE', 'licenses/', 'vodka-README.md', 'vodka-CHANGELOG.md')
# The identity commits are made under (git am); the authors of each patch are kept.
COMMITTER = {'GIT_COMMITTER_NAME': 'Donnie Alpha', 'GIT_COMMITTER_EMAIL': 'donnie-alpha@users.noreply.github.com'}
# As VODKA's own release build (scripts/build-release.ps1): processors with AVX2 (x86-64-v3).
RUSTFLAGS = '-C target-cpu=x86-64-v3'


def version():
    text = (ROOT / 'version.txt').read_text(encoding='utf-8').strip()
    parts = text.split('.')
    if len(parts) != 3 or not all(p.isdigit() for p in parts):
        raise ValueError(f'version.txt must be MAJOR.MINOR.PATCH, not {text!r}')
    return text


def digest(path):
    h = hashlib.sha256()
    with open(path, 'rb') as stream:
        for block in iter(lambda: stream.read(1 << 20), b''):
            h.update(block)
    return h.hexdigest()


def verify(path, expected):
    got = digest(path)
    if got != expected:
        raise ValueError(f'SHA-256 of {path} is {got}, not the pinned {expected}')


def patches(series=SERIES):
    found = sorted((ROOT / 'patches' / series).glob('*.patch.txt'))
    if not found:
        raise ValueError(f'no patches for {series}')
    for n, path in enumerate(found, 1):
        if not path.name.startswith(f'{n:04d}-'):
            raise ValueError(f'patch series for {series} is not numbered in order at {path.name}')
    return found


def run(*args, cwd=None, env=None):
    print('+', ' '.join(str(a) for a in args), flush=True)
    # A missing repository answers with a login prompt: it fails at once instead (then the backup).
    env = {**(env or os.environ), 'GIT_TERMINAL_PROMPT': '0'}
    subprocess.run([str(a) for a in args], cwd=cwd, check=True, env=env)


def download(urls, destination, expected):
    """The first URL whose bytes match the pinned SHA-256; a kept file that matches is used as is."""
    if destination.is_file():
        if digest(destination) == expected:
            return destination
        destination.unlink()
    errors = []
    for url in urls:
        partial = destination.with_name(destination.name + '.part')
        try:
            print('download', url, flush=True)
            with urllib.request.urlopen(url, timeout=120) as response, open(partial, 'wb') as out:
                shutil.copyfileobj(response, out, 1 << 20)
            verify(partial, expected)
            partial.replace(destination)
            return destination
        except Exception as error:  # the next mirror; all of them are reported if none works
            errors.append(f'{url}: {error}')
            partial.unlink(missing_ok=True)
    raise RuntimeError('no source gave the pinned file:\n  ' + '\n  '.join(errors))


def safe_members(archive, wrapper=None):
    """Entries under their path, without the `wrapper` folder when one is named; an absolute path, a `..`,
    or (with a wrapper) anything outside it is refused."""
    out = []
    for entry in archive.infolist():
        if entry.is_dir():
            continue
        path = PurePosixPath(entry.filename)
        if path.is_absolute() or '..' in path.parts or '\\' in entry.filename:
            raise ValueError(f'unexpected path in {archive.filename}: {entry.filename}')
        if wrapper is not None:
            if len(path.parts) < 2 or path.parts[0] != wrapper:
                raise ValueError(f'unexpected path in {archive.filename}: {entry.filename}')
            path = PurePosixPath(*path.parts[1:])
        out.append((entry, path.as_posix()))
    return out


def from_backup(source, dependencies):
    """The pinned tree from the launcher's source backup (a GitHub source zip of the tag), made the one commit of
    a fresh repository, for when the upstream repository does not answer."""
    pin = PINS['source_backup']
    backup = download([pin['url']], dependencies / 'vodka-source.zip', pin['sha256'])
    with zipfile.ZipFile(backup) as archive:
        for entry, relative in safe_members(archive, pin['folder']):
            target = source / relative
            target.parent.mkdir(parents=True, exist_ok=True)
            target.write_bytes(archive.read(entry))
    run('git', 'add', '-A', cwd=source)
    run('git', '-c', f"user.name={COMMITTER['GIT_COMMITTER_NAME']}", '-c', f"user.email={COMMITTER['GIT_COMMITTER_EMAIL']}",
        'commit', '-q', '-m', f"VODKA {PINS['tag']} ({PINS['commit']}), from the launcher's source backup", cwd=source)


def prepare(gpu, workspace, dependencies):
    """The pinned upstream commit, then the series; upstream first, else the launcher's source backup."""
    source = workspace / f'vodka-{gpu}'
    if source.exists():
        raise ValueError(f'the source folder already exists: {source} (use a fresh workspace)')
    run('git', 'init', '-q', source)
    run('git', 'config', 'core.autocrlf', 'false', cwd=source)
    try:
        run('git', 'fetch', '-q', '--depth', '1', PINS['repository'], PINS['commit'], cwd=source)
        run('git', 'checkout', '-q', '--detach', PINS['commit'], cwd=source)
    except subprocess.CalledProcessError:
        from_backup(source, dependencies)
    env = {**os.environ, **COMMITTER}
    run('git', '-c', f"user.name={COMMITTER['GIT_COMMITTER_NAME']}", '-c', f"user.email={COMMITTER['GIT_COMMITTER_EMAIL']}",
        'am', '-q', '--committer-date-is-author-date', *patches(), cwd=source, env=env)
    return source


def full_members(archive):
    """The release package's entries (no wrapper folder in VODKA's)."""
    return safe_members(archive)


def seed_shaders(full, source):
    """The package's compiled shaders into target/shader-replace, newer than their sources, so the build
    does not compile them again (the series leaves the shaders alone)."""
    out = source / 'target' / 'shader-replace'
    count = 0
    with zipfile.ZipFile(full) as archive:
        for entry, relative in full_members(archive):
            if relative.startswith(SHADERS):
                target = out / relative[len(SHADERS):]
                target.parent.mkdir(parents=True, exist_ok=True)
                target.write_bytes(archive.read(entry))
                count += relative.endswith('.dxil')
    if count != PINS['full']['dxil']:
        raise ValueError(f"{count} compiled shaders in the release package, not {PINS['full']['dxil']}")
    return count


def build_id(gpu):
    return f'donnie-alpha-{version()}-{gpu}'


def build(gpu, source):
    env = {**os.environ, 'VODKA_BUILD_ID': build_id(gpu), 'RUSTFLAGS': RUSTFLAGS}
    env.pop('CARGO_ENCODED_RUSTFLAGS', None)
    run('cargo', 'build', '--release', '--locked', '-p', 'larp', cwd=source, env=env)
    exe = source / 'target' / 'release' / BUILT_AS
    if not exe.is_file():
        raise ValueError(f'the build left no {exe}')
    return exe


def tracked(source):
    out = subprocess.check_output(['git', 'ls-files', '-z'], cwd=source).decode('utf-8')
    return [p for p in out.split('\0') if p]


def leaves_out(relative):
    return relative in LEFT_OUT or relative.endswith(LEFT_OUT_SUFFIXES) or relative.startswith(LEFT_OUT_FOLDERS)


def placed(relative):
    """Where a kept file of the release package goes in the Donnie Alpha zip: licences at the top, the rest
    under bin/, beside the executable, as VODKA has them beside vodka.exe."""
    relative = RENAMED.get(relative, relative)
    return relative if relative.startswith(TOP) else 'bin/' + relative


README = """DONNIE ALPHA {version} ({gpu})
==========================

O port Donnie Alpha do Launcher do Rafa, na base do {base}.
Abre pelo Launcher do Rafa: escolha o port Donnie Alpha e clique em JOGAR.
Menu do jogo: F10.

Nenhum arquivo do jogo vem aqui: e preciso a sua propria copia.
Precisa de processador com AVX2 (como o VODKA).

A 2.0 troca a base do larp pelo VODKA, o port com mais FPS do painel do launcher, e
traz por cima as correcoes de estabilidade do larp e do proprio Donnie Alpha. Cada
mudanca, com a sua chave, esta em source/donnie-alpha/README.md.

Codigo: GPL-3.0. O codigo-fonte completo desta versao esta em source/vodka/
(com LICENSE e Cargo.lock) e a forma de montar esta em source/donnie-alpha/.
DONNIE-ALPHA.json registra o commit, os patches e o SHA-256 de cada peca.
As DLLs de terceiros (D3D12, DLSS, Streamline, FSR, SDL3) vem do pacote do VODKA
sem mudanca e seguem as licencas dos seus donos.
"""


def package(gpu, full, source, exe, output):
    verify(full, PINS['full']['sha256'])
    ver = version()
    name = f'donnie-alpha-{ver}-windows-{gpu}.zip'
    destination = output / name
    files = tracked(source)
    head = subprocess.check_output(['git', 'rev-parse', 'HEAD'], cwd=source, text=True).strip()
    series = patches()
    kept, left_out = [], []
    output.mkdir(parents=True, exist_ok=True)
    with zipfile.ZipFile(destination, 'w', zipfile.ZIP_DEFLATED, compresslevel=9) as result:
        with zipfile.ZipFile(full) as upstream:
            for entry, relative in full_members(upstream):
                if leaves_out(relative):
                    left_out.append(relative)
                    continue
                target = placed(relative)
                result.writestr(target, upstream.read(entry))
                kept.append(target)
        result.write(exe, 'bin/' + EXE)
        result.writestr('LEIA-ME-DONNIE-ALPHA.txt', README.format(version=ver, gpu=gpu.upper(), base=PINS['base'].split(' (')[0]))
        for relative in files:
            result.write(source / relative, 'source/vodka/' + relative)
        build_files = ['build.py', 'upstream.json', 'version.txt', 'README.md'] + [p.relative_to(ROOT).as_posix() for p in series]
        for relative in build_files:
            result.write(ROOT / relative, 'source/donnie-alpha/' + relative)
        provenance = {
            'name': 'Donnie Alpha', 'version': ver, 'gpu': gpu,
            'base': PINS['base'], 'repository': PINS['repository'], 'tag': PINS['tag'],
            'base_commit': PINS['commit'], 'built_commit': head,
            'patches': {p.name: digest(p) for p in series},
            'full_package': {'asset': PINS['full']['asset'], 'sha256': PINS['full']['sha256']},
            'executable': {'path': 'bin/' + EXE, 'sha256': digest(exe), 'built_as': BUILT_AS},
            'build': f"VODKA_BUILD_ID={build_id(gpu)} RUSTFLAGS='{RUSTFLAGS}' cargo build --release --locked -p larp",
            'shaders': "the release package's shader-replace, byte for byte (the series changes no shader)",
            'left_out_of_full': sorted(left_out),
            'release_tag': f'donniealpha-v{ver}',
        }
        result.writestr('DONNIE-ALPHA.json', json.dumps(provenance, indent=2) + '\n')
    if not any(k.startswith('bin/' + SHADERS) for k in kept):
        raise ValueError('the package has no replacement shaders')
    (output / (name + '.sha256')).write_text(f'{digest(destination)}  {name}\n', encoding='utf-8')
    return destination


def outside(path, repository):
    try:
        path.resolve().relative_to(repository.resolve())
    except ValueError:
        return True
    return False


def main(argv=None):
    parser = argparse.ArgumentParser(description=__doc__.split('\n\n')[0])
    parser.add_argument('--gpu', choices=GPUS, required=True)
    parser.add_argument('--workspace', type=Path, required=True, help='a fresh folder for the source')
    parser.add_argument('--dependencies', type=Path, required=True, help='where the pinned downloads are kept')
    parser.add_argument('--output', type=Path, required=True)
    args = parser.parse_args(argv)
    for path in (args.workspace, args.dependencies, args.output):
        if not outside(path, ROOT.parent):
            parser.error(f'{path}: build, download and output folders stay outside the Donnie repository')
        path.mkdir(parents=True, exist_ok=True)
    pin = PINS['full']
    full = download(pin['urls'], args.dependencies / pin['asset'], pin['sha256'])
    source = prepare(args.gpu, args.workspace, args.dependencies)
    seed_shaders(full, source)
    exe = build(args.gpu, source)
    print(package(args.gpu, full, source, exe, args.output))


if __name__ == '__main__':
    sys.exit(main())
