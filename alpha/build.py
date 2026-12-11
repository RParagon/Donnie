"""Donnie Alpha: builds the Launcher do Rafa's port on the base of larp (LarpCity, GPL-3.0-or-later).

The base is pinned (upstream.json; larp v1.3.1-rc.4 since Donnie Alpha 1.1.0): the exact upstream commit of
each GPU's release and the exact FULL package it shipped in, both checked by SHA-256. Donnie Alpha's changes are the patch series in
patches/<gpu>/, applied with `git am` in order; nothing else in the source changes. The FULL package
gives everything that is not built from Rust: the D3D12 Agility runtime, DLSS/FSR, the VC runtime, and
the replacement shaders (with their heap variants), which the series does not touch and are kept byte
for byte. The zip carries the complete patched source (GPL-3.0) and this build.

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
EXE = 'donnie-alpha.exe'
SHADERS = 'bin/shader-replace/'
# Packaged larp files that the launcher does not use: helpers that start or set up `larp.exe` by name
# (the launcher starts donnie-alpha.exe itself, with its own settings), and larp's own options file.
LEFT_OUT_SUFFIXES = ('.cmd', '.bat', '.ps1')
LEFT_OUT = {'bin/larp.exe', 'options.ini'}
RENAMED = {'README.txt': 'larp-README.txt', 'BUILD.txt': 'larp-BUILD.txt'}
# The identity commits are made under (git am); the authors of each patch are kept.
COMMITTER = {'GIT_COMMITTER_NAME': 'Donnie Alpha', 'GIT_COMMITTER_EMAIL': 'donnie-alpha@users.noreply.github.com'}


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


def patches(gpu):
    found = sorted((ROOT / 'patches' / gpu).glob('*.patch.txt'))
    if not found:
        raise ValueError(f'no patches for {gpu}')
    for n, path in enumerate(found, 1):
        if not path.name.startswith(f'{n:04d}-'):
            raise ValueError(f'patch series for {gpu} is not numbered in order at {path.name}')
    return found


def run(*args, cwd=None, env=None):
    print('+', ' '.join(str(a) for a in args), flush=True)
    # A missing repository answers with a login prompt: it fails at once instead (then the backup bundle).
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


def bundle_ref(pin):
    """Where the backup bundle has the pinned commit: the pin's own ref (a release candidate is a tag that
    no branch holds), else the release branch."""
    return pin.get('ref') or f"refs/heads/{pin['branch']}"


def prepare(gpu, workspace, dependencies):
    """The pinned upstream commit, then the series; upstream first, else the launcher's backup bundle."""
    pin = PINS[gpu]
    source = workspace / f'larp-{gpu}'
    if source.exists():
        raise ValueError(f'the source folder already exists: {source} (use a fresh workspace)')
    run('git', 'init', '-q', source)
    run('git', 'config', 'core.autocrlf', 'false', cwd=source)
    try:
        run('git', 'fetch', '-q', '--depth', '1', PINS['repository'], pin['commit'], cwd=source)
    except subprocess.CalledProcessError:
        bundle = download([PINS['bundle']['url']], dependencies / 'larp-repositorio.bundle', PINS['bundle']['sha256'])
        run('git', 'fetch', '-q', bundle, bundle_ref(pin), cwd=source)
    run('git', 'checkout', '-q', '--detach', pin['commit'], cwd=source)
    env = {**os.environ, **COMMITTER}
    run('git', '-c', f"user.name={COMMITTER['GIT_COMMITTER_NAME']}", '-c', f"user.email={COMMITTER['GIT_COMMITTER_EMAIL']}",
        'am', '-q', '--committer-date-is-author-date', *patches(gpu), cwd=source, env=env)
    return source


def full_members(archive):
    """FULL entries under their path without the Larp/ wrapper; anything else in it is refused."""
    out = []
    for entry in archive.infolist():
        if entry.is_dir():
            continue
        path = PurePosixPath(entry.filename)
        if path.is_absolute() or '..' in path.parts or len(path.parts) < 2 or path.parts[0] != 'Larp':
            raise ValueError(f'unexpected path in the FULL package: {entry.filename}')
        out.append((entry, PurePosixPath(*path.parts[1:]).as_posix()))
    return out


def seed_shaders(gpu, full, source):
    """The FULL's compiled shaders into target/shader-replace, newer than their sources, so the build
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
    if count != PINS[gpu]['full']['dxil']:
        raise ValueError(f"{count} compiled shaders in the FULL package, not {PINS[gpu]['full']['dxil']}")
    return count


def build(gpu, source):
    env = {**os.environ, 'LARP_BUILD': f'{version()}-{gpu}'}
    run('cargo', 'build', '--release', '--locked', '-p', 'larp', cwd=source, env=env)
    exe = source / 'target' / 'release' / 'larp.exe'
    if not exe.is_file():
        raise ValueError(f'the build left no {exe}')
    return exe


def tracked(source):
    out = subprocess.check_output(['git', 'ls-files', '-z'], cwd=source).decode('utf-8')
    return [p for p in out.split('\0') if p]


def leaves_out(relative):
    return relative in LEFT_OUT or relative.endswith(LEFT_OUT_SUFFIXES)


README = """DONNIE ALPHA {version} ({gpu})
==========================

O port Donnie Alpha do Launcher do Rafa, na base do {base}.
Abre pelo Launcher do Rafa: escolha o port Donnie Alpha e clique em JOGAR.
Menu do jogo: F10.

Nenhum arquivo do jogo vem aqui: e preciso a sua propria copia.

O que muda em relacao ao larp da base (cada item tem a sua chave):
- Memoria de texturas automatica pelo tamanho da placa: 2300 MB nas de 6 GB e
  2800 MB nas de 8 GB, no lugar de um terco da placa (do Clancy). E a mudanca da
  1.1.0  (para voltar ao terco: DONNIE_ALPHA_STREAM_AUTO=third)
- Fechar o jogo: fechar pelo Gerenciador de Tarefas ou pelo Alt+Tab encerra o
  jogo de verdade, e o processo nunca fica aberto mais de 15 s (do Clancy)
- Lacos de zeragem do jogo sem excecao em processador Intel (do Clancy; o VODKA
  tem a mesma ideia). Desligado por padrao  (para ligar: DONNIE_ALPHA_ZERO_LOOPS=1)
- Compilacao de shaders espera quando a memoria do Windows esta acabando (ideia
  do VODKA). Desligado por padrao  (para ligar: DONNIE_ALPHA_COMPILE_GUARD=1)
- Memoria em streaming: categorias pequenas mantem o orcamento, e o jogo pausado
  pode passar de um orcamento baixo. Desligado por padrao desde a 1.0.1, como no larp
  (para ligar: DONNIE_ALPHA_STREAM_SMALL=1, DONNIE_ALPHA_PAUSE_LOAN=1)
- AMD: no maximo 8 compiladores de pipeline por padrao  (DONNIE_ALPHA_AMD_WORKERS=0)
- Protecao em volta do compilador do driver  (LARP_COMPILER_GUARD=0)
- Orcamento de posicionamento reservado de forma atomica
- Mapas de tiles depois das copias  (LARP_TILES_AFTER_COPIES=0)
- Para com o motivo quando faltam DLLs do proprio jogo  (DONNIE_ALPHA_ALLOW_MISSING=1)
- Visual do Donnie no menu F10, na janela e no terminal

Codigo: GPL-3.0-or-later. O codigo-fonte completo desta versao esta em source/larp/
(com LICENSE e Cargo.lock) e a forma de montar esta em source/donnie-alpha/.
DONNIE-ALPHA.json registra os commits, os patches e o SHA-256 de cada peca.
As DLLs de terceiros (D3D12, DLSS, FSR, runtime do Visual C++) vem do pacote do larp
sem mudanca e seguem as licencas dos seus donos.
"""


def package(gpu, full, source, exe, output):
    verify(full, PINS[gpu]['full']['sha256'])
    ver = version()
    name = f'donnie-alpha-{ver}-windows-{gpu}.zip'
    destination = output / name
    files = tracked(source)
    head = subprocess.check_output(['git', 'rev-parse', 'HEAD'], cwd=source, text=True).strip()
    series = patches(gpu)
    kept, left_out = [], []
    output.mkdir(parents=True, exist_ok=True)
    with zipfile.ZipFile(destination, 'w', zipfile.ZIP_DEFLATED, compresslevel=9) as result:
        with zipfile.ZipFile(full) as upstream:
            for entry, relative in full_members(upstream):
                if leaves_out(relative):
                    left_out.append(relative)
                    continue
                relative = RENAMED.get(relative, relative)
                result.writestr(relative, upstream.read(entry))
                kept.append(relative)
        result.write(exe, 'bin/' + EXE)
        result.writestr('LEIA-ME-DONNIE-ALPHA.txt', README.format(version=ver, gpu=gpu.upper(), base=PINS['base'].split(' (')[0] + ' (LarpCity)'))
        for relative in files:
            result.write(source / relative, 'source/larp/' + relative)
        build_files = ['build.py', 'upstream.json', 'version.txt', 'README.md'] + [p.relative_to(ROOT).as_posix() for p in series]
        for relative in build_files:
            result.write(ROOT / relative, 'source/donnie-alpha/' + relative)
        provenance = {
            'name': 'Donnie Alpha', 'version': ver, 'gpu': gpu,
            'base': PINS['base'], 'repository': PINS['repository'],
            'branch': PINS[gpu]['branch'], 'base_commit': PINS[gpu]['commit'], 'built_commit': head,
            'patches': {p.name: digest(p) for p in series},
            'full_package': {'asset': PINS[gpu]['full']['asset'], 'sha256': PINS[gpu]['full']['sha256']},
            'executable': {'path': 'bin/' + EXE, 'sha256': digest(exe), 'built_as': 'larp.exe'},
            'build': f"LARP_BUILD={ver}-{gpu} cargo build --release --locked -p larp",
            'shaders': 'the FULL package\'s bin/shader-replace, byte for byte (the series changes no shader)',
            'left_out_of_full': sorted(left_out),
            'release_tag': f'donniealpha-v{ver}',
        }
        result.writestr('DONNIE-ALPHA.json', json.dumps(provenance, indent=2) + '\n')
    if not any(k.startswith(SHADERS) for k in kept):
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
    pin = PINS[args.gpu]['full']
    full = download(pin['urls'], args.dependencies / pin['asset'], pin['sha256'])
    source = prepare(args.gpu, args.workspace, args.dependencies)
    seed_shaders(args.gpu, full, source)
    exe = build(args.gpu, source)
    print(package(args.gpu, full, source, exe, args.output))


if __name__ == '__main__':
    sys.exit(main())
