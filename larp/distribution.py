"""Build the matching pinned LARP engine; change presentation only."""
import argparse
import hashlib
import json
from pathlib import Path
import subprocess
import urllib.request
import zipfile

ROOT = Path(__file__).resolve().parent
PINS = json.loads((ROOT / 'upstream.json').read_text(encoding='utf-8-sig'))
REPO = 'https://github.com/gamingwithhomie/larp.git'


def run(*args, cwd=None):
    subprocess.run(args, cwd=cwd, check=True)


def digest(path):
    with open(path, 'rb') as stream:
        return hashlib.file_digest(stream, 'sha256').hexdigest()


def verify(path, expected):
    if digest(path) != expected:
        raise ValueError(f'SHA-256 mismatch: {path}')


def prepare(gpu, workspace):
    source = workspace / f'source-{gpu}'
    if source.exists():
        raise ValueError(f'Source destination already exists: {source}')
    run('git', 'init', str(source))
    run('git', 'remote', 'add', 'origin', REPO, cwd=source)
    run('git', 'fetch', '--depth', '1', 'origin', PINS[gpu]['commit'], cwd=source)
    run('git', 'checkout', '--detach', 'FETCH_HEAD', cwd=source)
    run('git', 'apply', '--check', str(ROOT / 'branding.diff.txt'), cwd=source)
    run('git', 'apply', str(ROOT / 'branding.diff.txt'), cwd=source)
    return source


def seed_shaders(gpu, full, source):
    """Reuse release DXIL only from the GPU's verified, immutable FULL input."""
    verify(full, PINS[gpu]['sha256'])
    prefix = 'Larp/bin/shader-replace/'
    with zipfile.ZipFile(full) as archive:
        entries = [entry for entry in archive.infolist()
                   if entry.filename.startswith(prefix) and not entry.is_dir()]
        expected = {'nvidia': 174, 'amd': 176}[gpu]
        if sum(entry.filename.endswith('.dxil') for entry in entries) != expected:
            raise ValueError(f'Expected {expected} replacement shaders for {gpu}')
        for entry in entries:
            relative = Path(entry.filename[len(prefix):])
            if relative.is_absolute() or '..' in relative.parts:
                raise ValueError(f'Unexpected shader path: {entry.filename}')
            output = source / 'target/shader-replace' / relative
            output.parent.mkdir(parents=True, exist_ok=True)
            data = archive.read(entry)
            output.write_bytes(data)
            if output.read_bytes() != data:
                raise ValueError(f'Shader seed verification failed: {relative}')


def package(gpu, full, source, output):
    """Keep every upstream FULL dependency, replacing only the built engine/shaders."""
    verify(full, PINS[gpu]['sha256'])
    exe = source / 'target/release/larp.exe'
    shaders = source / 'target/shader-replace'
    if not exe.is_file() or not any(shaders.glob('*.dxil')):
        raise ValueError('Release executable and compiled replacement shaders are required')
    expected = {'nvidia': 174, 'amd': 176}[gpu]
    if len(list(shaders.rglob('*.dxil'))) != expected:
        raise ValueError(f'Expected {expected} replacement shaders for {gpu}')
    output.mkdir(parents=True, exist_ok=True)
    name = f'donnie-larp-v1.2.0-windows-{gpu}.zip'
    destination = output / name
    prefix = 'Larp/bin/shader-replace/'
    with zipfile.ZipFile(full) as archive:
        shader_entries = [entry for entry in archive.infolist()
                          if entry.filename.startswith(prefix) and not entry.is_dir()]
        reused = all((shaders / entry.filename[len(prefix):]).is_file()
                     and (shaders / entry.filename[len(prefix):]).read_bytes() == archive.read(entry)
                     for entry in shader_entries)
    provenance = {
        'brand': 'Donnie', 'version': 'v1.2.0', 'gpu': gpu,
        'upstream_repository': REPO, **PINS[gpu],
        'patch_sha256': digest(ROOT / 'branding.diff.txt'),
        'executable_sha256': digest(exe),
        'build_command': 'cargo build --release --locked -p larp',
        'replacement_shaders': 'verified upstream FULL bytes' if reused else 'compiled from pinned source with DXC',
        'release_tag_prefix': f'donnie-larp-{gpu}-',
    }
    # Complete corresponding source (including upstream Cargo.lock and third party notices).
    tracked = subprocess.check_output(['git', 'ls-files', '-z'], cwd=source).decode().split('\0')
    with zipfile.ZipFile(destination, 'w', zipfile.ZIP_DEFLATED) as result:
        with zipfile.ZipFile(full) as upstream:
            for entry in upstream.infolist():
                if entry.is_dir():
                    continue
                path = Path(entry.filename)
                if path.parts[0] != 'Larp' or '..' in path.parts:
                    raise ValueError(f'Unexpected FULL archive path: {entry.filename}')
                relative = Path(*path.parts[1:]).as_posix()
                if relative == 'bin/larp.exe' or relative.startswith('bin/shader-replace/'):
                    continue
                # Flatten only the wrapper folder; retain the entire FULL dependency layout.
                result.writestr(relative, upstream.read(entry))
        result.write(exe, 'bin/larp.exe')
        for path in sorted(shaders.rglob('*')):
            if path.is_file():
                result.write(path, 'bin/shader-replace/' + path.relative_to(shaders).as_posix())
        for relative in tracked:
            if relative:
                result.write(source / relative, 'source/larp/' + relative)
        for relative in ['distribution.py', 'upstream.json', 'branding.diff.txt', 'README.md']:
            result.write(ROOT / relative, 'source/donnie-build/' + relative)
        result.writestr('DONNIE-PROVENANCE.json', json.dumps(provenance, indent=2) + '\n')
    (output / (name + '.sha256')).write_text(f'{digest(destination)}  {name}\n')
    return destination


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--gpu', choices=PINS, required=True)
    parser.add_argument('--workspace', type=Path, required=True)
    parser.add_argument('--dependencies', type=Path, required=True)
    parser.add_argument('--output', type=Path, required=True)
    parser.add_argument('--rebuild-shaders', action='store_true',
                        help='Compile unchanged shader sources with DXC instead of reusing verified release DXIL')
    args = parser.parse_args()
    # Never create SDK binaries or the fetched source in the Donnie repository.
    for path in [args.workspace, args.dependencies, args.output]:
        if path.resolve().is_relative_to(ROOT.parent):
            parser.error('Build, dependency and output directories must be outside the Donnie repository')
        path.mkdir(parents=True, exist_ok=True)
    full = args.dependencies / PINS[args.gpu]['asset']
    if not full.exists():
        urllib.request.urlretrieve('https://github.com/gamingwithhomie/larp/releases/download/v1.2.0/' + full.name, full)
    verify(full, PINS[args.gpu]['sha256'])
    source = prepare(args.gpu, args.workspace)
    if not args.rebuild_shaders:
        seed_shaders(args.gpu, full, source)
    run('cargo', 'build', '--release', '--locked', '-p', 'larp', '--jobs', '2', cwd=source)
    print(package(args.gpu, full, source, args.output))

if __name__ == '__main__':
    main()
