# Donnie larp v1.2.0

An additional Donnie runtime; existing sixmoon-root and jaxe-amd builds are unchanged.
The GPL-3.0-or-later LARP engine and all optimizations remain upstream. The only
source changes are the window/CLI/menu branding and the charcoal/violet F10 menu
palette in `branding.diff.txt`. Internal crate names, flags and `larp.exe` remain.
No game data is used or included. Performance in a real title has not been measured.

## Build and package (Windows)

Requires Git, Python 3.12+, Rust 1.98.1, Visual Studio C++ build tools, Windows SDK
(including DXC), and network access. Put cargo on PATH. From this repository:

```powershell
python -m unittest discover -s larp/tests -v
python larp/distribution.py --gpu nvidia --workspace C:/build/donnie-larp --dependencies C:/build/larp-deps --output C:/build/donnie-packages
python larp/distribution.py --gpu amd --workspace C:/build/donnie-larp --dependencies C:/build/larp-deps --output C:/build/donnie-packages
```

Use fresh source destinations (the builder refuses an existing source tree). All
three directories must be outside the repository. The builder verifies the exact
FULL archive SHA-256, fetches the exact source commit, checks/applies the visual
patch, then executes `cargo build --release --locked -p larp --jobs 2`.
Upstream Cargo.lock, release profile, features and shader sources are unchanged.
By default replacement DXIL (including all heap variants) is reused byte for byte
from the checksum-verified matching FULL archive: 174 NVIDIA / 176 AMD binaries.
This preserves upstream shader output and avoids recompiling unchanged HLSL.
Pass `--rebuild-shaders` for a full clean DXC shader compilation instead.
AMD uses the release's distinct amd-test commit, not the NVIDIA tag source.
`upstream.json` records both pins and dependency archive digests from the upstream
v1.2.0 release metadata: https://github.com/gamingwithhomie/larp/releases/tag/v1.2.0.
The upstream repository currently redirects to larpcity/larp.

Each zip retains the matching upstream FULL layout (including all vendor DLLs
and launch helpers), removing only its Larp/ wrapper directory. These upstream
FULL archives contain no standalone LICENSE/NOTICE files; the build does not
claim to supply vendor redistribution permissions that upstream did not include.
The rebuilt Rust executable is `bin/larp.exe`; verified or freshly compiled shader
replacements are in `bin/shader-replace/`. Complete corresponding patched source is in
`source/larp/` including Cargo.lock, the upstream GPL LICENSE and bundled code.
The build script, pins and patch are in `source/donnie-build/`. Upstream shaders
and DLLs have their original upstream ownership/licenses, not Donnie ownership.
`DONNIE-PROVENANCE.json` records source, patch, exe and dependency hashes.
Each output has a companion SHA-256 file. Build reproducibility means identical
inputs and procedure; binary byte identity across compiler/SDK versions is not promised.
Never publish an executable without the corresponding source in this package.

Outputs are `donnie-larp-v1.2.0-windows-nvidia.zip` and
`donnie-larp-v1.2.0-windows-amd.zip`. Future releases in RParagon/Donnie use
`donnielarp-nvidia-` and `donnielarp-amd-` tag prefixes, disjoint from legacy
launchers' `donnie-` release matching. This workflow uploads
review artifacts only; it does not create tags or publish releases.

## Launcher contract and isolation audit

Use separate installation and user roots `donnie-larp` and `donnie-larp-amd`.
Launch `bin/larp.exe run <title-exe> --execute ...`; runtime menu is F10.
Set child-process environment separately for each port:

- `LARP_CACHE_DIR=<user-root>/cache`
- `LARP_DATA_DIR=<user-root>/data` (saves/logs/persistent title storage)
- `LARP_PIPELINE_CACHE_DIR=<user-root>/cache/pipelines` (wins over settings overrides)
- `LOCALAPPDATA=<user-root>/localappdata` (mods/MFG fallbacks otherwise search shared larp/darner)
- `TEMP` and `TMP=<user-root>/temp` (create directories first; DLSS uses host temp)

Settings live at `<LARP_DATA_DIR>/<title-id>/settings.ini`; menu-style and
controls live beside that file. Launch with the per-port install as working
directory. Never reuse independent larp's `options.ini` or data root.
Packaged launch helpers are retained as upstream references; launcher integration
invokes the exe directly and supplies its own environment. Inherited explicit
`LARP_*` path variables (mods, capture, shader/pipeline overrides, Streamline, etc.)
must be cleared or deliberately mapped to this installation before launching.
No existing saves are copied or overwritten automatically. Game/title location is
user supplied and remains outside all source repositories.
