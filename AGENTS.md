# Repository Guidelines

## Project Overview

donnie-NVIDIA runs an Xbox Series X|S title's **own x86-64 executable natively on Windows**: no CPU emulation. The title image is mapped into our process, its console imports are bound to our implementations, its D3D12.X calls become host D3D12, and its RDNA2 shader binaries are translated to PC DXIL. This checkout is the NVIDIA fork of upstream donnie (DLSS, DLSS frame generation, AMD FSR 3 frame generation, fork ray tracing).

Rule #1, before anything else: **nothing from the game is ever committed** — no assets, no executable bytes, no disassembly, no shader dumps, no screenshots (`docs/asset-policy.md:3-15`). The repository is text-only, enforced statically by `cargo xtask policy` and at run time by `donnie_core::ensure_outside_repo`.

## Architecture & Data Flow

```
game executable ─► donnie-loader ──► title code runs natively (x86-64)
                   prepare/map/bind        │ imports
                                           ▼
                                      donnie-hle ──► host Windows DLLs (HostPolicy)
                                           │ D3D12.X
                                           ▼
                                      donnie-gpu ──► host D3D12 (+ Streamline/DLSS, FSR 3)
                                           │ shader bytes at pipeline creation
                                           ▼
                                      donnie-shader ◄─► cache_dir (content-addressed)
```

- `donnie run --execute` (`apps/donnie/src/run.rs:106`): CPU check → `Config::load` → `streamline::Asked::from_env` → `donnie_loader::prepare` (rewrites the PE: clears `FORCE_INTEGRITY`, zeroes the checksum, neuters the TLS callback and import directory) → `load` (map via `LoadLibraryExW`) → `bind_imports` → `write_sites::apply_asked` → crash reporter → `spawn_main`.
- **Import resolution order** (`docs/architecture.md`, "Import resolution"): our `donnie-hle` registry wins → host DLL if `HostPolicy` allows it → a DLL the title ships → generated stub (`--unimplemented trap` breaks and aborts, `zero` logs once and returns 0).
- **Console objects are not COM objects.** A "pointer" the title holds is a Rust struct whose first field is a `Table<N>` of raw `extern "system"` fn pointers; `QueryInterface` goes through `object::answer` (`crates/donnie-gpu/src/object.rs`). Layouts are `repr(C)` with `const _: () = assert!(size_of::<T>() == N)` checks, and fields the title's inlined code reads stay zero on purpose (`List::put`, `List::reserved`: "all zero, so every inline check fails").
- **Shaders are translated when the title creates a pipeline**, from the bytes it passes, not from files (`docs/architecture.md:24-26`). `pipeline.rs` hashes the container (blake3) → `shader_cache` → `donnie_shader::emit::translate`. Offline `donnie translate`/`warm` only pre-fill the same cache.
- Shader stages: `Container::parse` → `native_programs` (XDAT/XBCH/FSSM, zlib) → `gfx10::decode` → `ir::build` (SSA) → `structure` (removes EXEC: lane masks become per-lane booleans) → `resource::track` (descriptor → root parameter) → `io::raise` → `emit::lower` → DXIL container + optional `dxil.dll` validation.
- Present path (`crates/donnie-gpu/src/host.rs:10219`): `present_planes` → swap chain (FSR-3 / Streamline proxy / plain) → Series-S two-plane compose → `streamline::present_*` → F3 panel and F1 menu drawn onto the back buffer.

## Key Directories

| Path | Purpose |
|---|---|
| `apps/donnie` | the `donnie` CLI: `run`, `play`, `census`, `inspect`, `translate`, `warm`, `preload`, `replay`, `get-*` |
| `crates/donnie-core` | `Config`, `logging::init`, `ensure_outside_repo` |
| `crates/donnie-pe` | read-only PE32+/COFF import-library parsing (patching lives in the loader) |
| `crates/donnie-loader` | prepare/map/bind/start the title; TLS redirect, threads, crash reporter, Zen 2-only instruction emulation |
| `crates/donnie-hle` | console API surface, one module per DLL under `src/modules/` |
| `crates/donnie-gpu` | 117K lines, the bulk: object model + command path, and `host*`/`streamline*`/`replay*` runtime |
| `crates/donnie-shader` | 51K lines: GFX10 → PC DXIL translator |
| `crates/donnie-formats` | texture layouts, BCPack, XMA — **zero dependencies**, platform-level |
| `crates/donnie-pipeline` | `Converter` trait + content-addressed `Cache` |
| `crates/donnie-game` | the only title-specific crate (build identities, SGD5) |
| `xtask`, `.githooks` | asset policy, git hooks |
| `scripts/`, `*.cmd` | PowerShell/cmd launchers and vendor-SDK fetchers |

## Development Commands

```bash
cargo clippy --workspace --all-targets --locked -- -D warnings      # CI gate 1
cargo clippy --workspace --all-targets --all-features --locked -- -D warnings   # CI gate 2
cargo test --workspace --locked                                     # CI gate 3 (no game data needed)

cargo build --release --locked -p donnie                           # target\release\donnie.exe
cargo build --locked --profile diag -p donnie --features diagnostics   # target\diag\donnie.exe

cargo xtask policy            # asset policy over the tree
cargo xtask policy --staged   # what the pre-commit hook runs
cargo xtask install-hooks     # git config core.hooksPath .githooks
```

Narrower checks while iterating: `cargo test -p donnie-shader --lib`, `cargo test -p donnie-gpu`, `cargo clippy -p donnie-gpu --all-targets -- -D warnings`. There is **no `cargo fmt` gate** anywhere (CI, hook, docs), and the tree is far from rustfmt-clean: `cargo fmt --all -- --check` reports 3777 diff hunks, starting in `apps/donnie/src/main.rs:73`. Never run `cargo fmt` here, and do not reformat lines you did not otherwise change.

Running a title: `donnie run <exe> --console series-s|series-x --execute`, or the launchers `scripts\play-donnie-classico.ps1 -Exe <exe>` (`play-nvidia.ps1` is the same script under its old name) and `PLAY_FRAMEGEN.cmd`.

## Code Conventions & Common Patterns

- **Module docs explain *why*, with evidence.** 231 of 238 tracked `.rs` files open with a `//!` essay citing measured runs, dates, hardware, issue numbers and upstream commits (`(donnie upstream 0b35b7f)`, `(From fxceless/sixmoon-fork c36971b2.)`). Keep that voice; `shortcut:` tags (170 in-tree) mark deliberate simplifications. Spelling leans British in prose (`colour` 186 vs `color` 132 occurrences, the latter mostly in API identifiers like `Target::Color`).
- **Errors by layer.** Binaries and the pipeline use `anyhow::Result` with `.with_context(|| format!("reading {}", path.display()))`; leaf crates define `thiserror` enums (`PeError`, `PolicyError`, `ShaderError::{NotDxbc, Malformed, Isa, Unsupported}`); HLE and GPU code facing the title return **`HRESULT` `i32`** (`S_OK`, `E_NOTIMPL`) and otherwise `tracing::warn!` and degrade. A fatal GPU loss goes through `host::fail` → `tracing::error!` → `abort()` or the hook given to `on_failure`. Do not `unwrap()` on a title thread; poisoned mutexes are recovered with `.unwrap_or_else(|e| e.into_inner())` (620 uses in `donnie-gpu`).
- **Logging** is `tracing` only (`info!`/`warn!`/`debug!` with structured fields such as `hr = format_args!("{:#010x}", hr)`); title output goes to `target: "title"`. `donnie_core::logging::init` reads `DONNIE_LOG`, falling back to `RUST_LOG`; the level is capped at INFO unless the `diagnostics` feature is on (`crates/donnie-core/src/logging.rs:16-28`).
- **Env switches are the configuration system.** 482 distinct `DONNIE_*` names exist (`grep -rhoE 'DONNIE_[A-Z0-9_]+' crates apps --include='*.rs' | sort -u | wc -l`), 389 in `donnie-gpu` alone; there is no central registry, only the F1 menu's curated `ITEMS` (`crates/donnie-gpu/src/host/menu.rs`) and the table in `docs/dlss.md`. Read them through the established helpers, never ad hoc: `toggled!("DONNIE_X")` = on unless the value is exactly `"0"`; `asked_for!("DONNIE_X")` = on only when `"1"` (`crates/donnie-gpu/src/switch.rs:5-69`). Values are cached in a `OnceLock` and read **once**, so a knob cannot change mid-run except via `DONNIE_AB` or the two `live: true` menu items.
- **No async runtime anywhere.** `std::thread::Builder` with named threads (`donnie-relay`, `donnie-window`, `donnie-heap-sync`, `donnie-pipelines-{i}`, `donnie-list-{i}`), `Mutex`/`Condvar`/`mpsc`/`OnceLock`/atomics. Async-shaped console APIs are implemented on top of threads: `xasync::pending_with` spawns a thread and completes the `XOVERLAPPED` call it began.
- **No dependency injection**: crates call each other directly (`crates/donnie-hle/src/modules/d3d12x.rs` does `use donnie_gpu::device;` and calls `device::create`), and process-wide state lives in `static` `OnceLock`/`Mutex`/`RwLock` (`DEVICE`, `RETIRED`, `SHADER_HEAPS`).
- **Unsafe is pervasive and documented**: 2444 `// SAFETY:` comments for ~2461 `unsafe` blocks. `unsafe_op_in_unsafe_fn` and `unused_must_use` are **denied** workspace-wide; `undocumented_unsafe_blocks` is allowed because, as `Cargo.toml` records, eleven blocks in the fork's newer GPU code still lack a comment — do not add a twelfth.
- **Naming**: crates `donnie-*`, files single-word snake_case (`descriptor.rs`, `copystat.rs`); a module with children is either `foo.rs` + `foo/` (`host`, `pipeline`, `streamline`) or `foo/mod.rs` (`replay`, `emit`, `gfx10`, `hle`'s `modules`) — follow the directory you are in; `extern "system"` for Win32-shaped functions and `extern "C"` for CRT ones (`__p___argc`); `SCREAMING_CASE` consts; test functions as snake_case sentences without a `test_` prefix (`loads_binds_and_calls_probe`, `rejects_paths_inside_this_repo`).
- **Adding a console import** (`crates/donnie-hle/src/modules/mod.rs:3-5`): write a `pub extern "system" fn` named exactly like the import, then list it with `hle_export!(Name)` in that module's `exports` in its `module()` function; `HleModule::serves` matches DLL names, with a trailing `*` as a prefix (API sets), and ordinals resolve as `"#42"`. A new module also needs its `pub mod` line and a place in `all()`. `donnie census` lists what is still missing; registering nothing is what makes an import fall through to the host, a title DLL, or a stub.

## Important Files

| File | Why it matters |
|---|---|
| `docs/architecture.md` | the authoritative 99-line overview; read it before any cross-crate change |
| `docs/asset-policy.md`, `xtask/src/policy.rs` | what may exist in the repo — the policy source is the authority |
| `apps/donnie/src/main.rs` | the clap `Command` enum (`:198`); doc comments are the `--help` text |
| `crates/donnie-core/src/config.rs` | `Config::load`: env > `donnie.toml` (`DONNIE_CONFIG`) > defaults |
| `crates/donnie-gpu/src/switch.rs` | `toggled!`/`asked_for!`, the only correct way to read a switch |
| `crates/donnie-gpu/src/host.rs` | the one host device, queue, window, submission and present path |
| `crates/donnie-shader/src/emit/mod.rs` | `translate`, `emit`, `translation_fingerprint` |
| `donnie.example.toml` | copy to `donnie.toml` (git-ignored); every path must be outside the repo |
| `.github/workflows/ci.yml` | the full definition of "green" |

## Runtime/Tooling Preferences

- **Rust, pinned.** `rust-toolchain.toml` pins `1.98.1` with target `x86_64-pc-windows-msvc` and components rustfmt + clippy; `rust-version = 1.88` is the declared MSRV. Workspace `resolver = "3"`, `edition = "2024"` — 2024 syntax is in use (`#[unsafe(no_mangle)]`, `unsafe extern`, let-chains).
- **Windows-only in practice.** Nothing fails to compile elsewhere (there is no `compile_error!`), but `cfg(not(windows))` paths are stubs and CI only runs `windows-latest`. Never claim Linux support from green CI; `docs/linux-proton.md` covers cross-building with `cargo xwin` plus Proton.
- **Cargo only; `--locked` everywhere.** Commit `Cargo.lock` with any dependency change. Note that the lockfile is hashed into `DONNIE_TRANSLATOR` (`crates/donnie-gpu/build.rs:24-28`), so churning it invalidates every user's shader cache.
- **`cargo xtask` is the repo tool** (`.cargo/config.toml` aliases it to `run --quiet --package xtask --`).
- **Vendor SDKs are never in the tree.** `Get-NVIDIA-DLSS.cmd` (Streamline, `nvngx_dlss.dll`, `sl.interposer.dll` → `nvidia-sdk\`), `Get-AMD-FSR.cmd` (FidelityFX → `amd-sdk\`) and `donnie get-d3d12` (Agility SDK → `D3D12\` beside the exe) fetch them at run time. They are not needed to build.
- **Line endings**: `*.ps1` and `*.cmd` are CRLF, everything else LF (`.gitattributes`).

## Testing & QA

- Plain `cargo test` with the built-in harness: **1233 `#[test]` functions**, no tokio, criterion, proptest or snapshot tooling; mostly inline `#[cfg(test)] mod tests` beside the code, plus ten sibling `*_tests.rs` files in `crates/donnie-shader/src/emit/` included as `#[cfg(all(test, windows))] mod valu_tests;`.
- Integration tests: `crates/donnie-loader/tests/{load_probe,title_dlls}.rs`, `crates/donnie-hle/tests/no_dll_planting.rs`, `crates/donnie-gpu/tests/replay{,_big}.rs`, `apps/donnie/tests/census.rs`. `load_probe` builds `tests/fixtures/hle-probe` (a `cdylib` standalone crate, excluded from the workspace) by shelling out to `$CARGO` with its own `--target-dir`, because the outer cargo holds the lock on the main one.
- **The suite must pass on a bare runner**: no game data, no GPU, no fixtures. Tests that need real files take paths from env vars and return early when unset; tests needing the adapter return early when `host()` is `None`, WARP ones when `WarpHarness::new()` is `None`. Never add a test that needs a title, and never commit reference data: a golden-style test pins its `(len, hash)` pairs in source (`crates/donnie-shader/src/emit/bitcode.rs:1248-1257`).
- `#[ignore]` means "needs a rig", and the reason is the runbook: `#[ignore = "benchmark"]`, `#[ignore = "a measurement, not a check"]`, `#[ignore = "wants DONNIE_RELAY=2 DONNIE_RELAY_COPY=1 and a process of its own"]`. Run them as `cargo test --release -p <crate> <name> -- --ignored --nocapture`. The only `[[bench]]` target is `cargo bench -p donnie-shader` (`guard_runs`, `harness = false`, not run by CI).
- **Coverage trap**: `cargo test --workspace` never compiles `crates/donnie-gpu/tests/replay*.rs` — they are `#![cfg(all(windows, feature = "diagnostics"))]`, and CI only type-checks them in the `--all-features` clippy step. Use `cargo test -p donnie-gpu --features diagnostics` when touching replay.
- Before committing, assume `cargo xtask policy --staged` will run: a new `.bin`, `.png`, `.log` or any file over 640 KiB is refused, as is any long hex/base64 run. Allowed extensions are listed in `xtask/src/policy.rs:17-19`; the single exception in the tree is `crates/donnie-formats/src/bcpack-tables.bin`, and `docs/asset-policy.md` says nothing else of that kind is accepted. A violation that lands needs a history rewrite, not a follow-up commit.

## Shipping Changes Safely (LDR CLI)

Changes reach players gradually, through the Launcher do Rafa's terminal tool, the **LDR CLI** (`ldr-cli/` in RParagon/Launcher-do-rafa; Python 3.11+, standard library only: `python -m ldr` from that folder, or `ldr.exe`). Start a session with `ldr contexto --repo .` (rules, published versions, open PRs, panel numbers, experiments); the same commands are MCP tools via `ldr mcp` (`claude mcp add ldr -- python -m ldr mcp`).

- **One behaviour change per release**, each behind its own `DONNIE_*` switch; never a measurement change (what goes into the play log, how a stop is recorded) in the same release. `ldr release checar --repo . --versao X` enforces it against the last `donnie-v*` tag (new default-on switches, flipped defaults, `donnie play` SETTINGS changes and F1 mode/recommendation changes each count as one; turning several switches off together counts as one revert), and the `LDR` workflow runs it on every PR. 0.1.6 (five default-on switches plus the crash-log change) and 0.2.0 (the 1440p Quality mode plus `DONNIE_WINDOW_GROW`) both fail it.
- **New work lands off** (`asked_for!`), then becomes an A/B experiment in `.ldr/experimentos/<id>.toml` (`ldr experimento novo <id> --chave DONNIE_X=1`; `ldr experimento validar` checks the switches exist). Testers install the `canal = teste` build (`donnieteste-v*`, `donnieamdteste-v*`: tags the launcher never offers) side by side with `ldr instalar --canal teste` and play blind with `ldr jogar --auto`; results go to a separate table on the server (`/teste`, never `/recomenda` or the public panel numbers). `ldr experimento resultado <id>` pairs PCs that played both sides and answers `aprovar`/`reprovar`/`atencao`/`faltam_dados`.
- **Judge releases with detection-independent numbers**: `ldr avaliar <versão>` compares two versions on the same PCs (`/api/comparar`) with 95% intervals, leans on 10-minute-plus sessions and FPS, and ignores the crash rate across the measurement changes listed in `.ldr/medicao.toml`.
- **Bringing work from other forks**: `ldr forks novidades --desde 7d` ranks recent commits of the VIctory forks by relevance; `ldr forks portar <owner/repo> <sha>` gives the files, a commit message with the `(From owner/repo sha)` credit and the steps above.
- **Every PC is different**: a result only holds for the GPU families that tested it. `ldr experimento resultado` breaks the verdict down by family (`ldr pc` gives a PC's class, e.g. `nvidia-rtx30-12g-32r`, `amd-polaris-8g-16r`) and lists the families with no paired tester; `ldr compat` shows how each port and Donnie version run on a given GPU.
- **Adapting Donnie to one machine (the community's "give the folders to the AI" workflow)**: a machine-specific setting goes in that PC's profile (`ldr perfil set DONNIE_X=v --motivo "..."`, applied with `--set` on every `ldr jogar`, stored outside Donnie's folder so no update overwrites it), never in the defaults. Never edit files inside an installed version. Local code changes: build, `ldr instalar --local <build dir>` (channel `local`, never reported to the panel), and `ldr patch salvar <name>`; when a new version ships, `ldr patch checar|aplicar <name>` replays it on a new worktree and branch (no reset, stash or checkout over your work). `ldr ia preparar` writes an `AGENTS.md` briefing (machine, paths, versions, profile, last session, panel numbers for that GPU, these rules) plus `opencode.json`/`.mcp.json` for the `ldr` MCP server.
- The CLI never publishes. `ldr release preparar --versao X` only prints the workflow command; releasing and merging are the owner's call, each time.
