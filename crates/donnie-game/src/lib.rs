//! Everything specific to the title: its container formats, build
//! identities, and the hooks we place in its code (located by per-build
//! offsets or byte-pattern signatures). What may and may not be stored here
//! is defined in docs/asset-policy.md.

pub mod prompts;
pub mod sgd5;

/// A specific build of the title executable we know how to run.
#[derive(Debug, Clone, Copy)]
pub struct KnownBuild {
    /// Our own label, e.g. "1.0.0 retail".
    pub label: &'static str,
    /// BLAKE3 of the original executable, hex.
    pub blake3: &'static str,
    /// Changes to its code made before it is mapped.
    pub patches: &'static [CodePatch],
    /// The RPF9 archive the title opens first during its start, beside the executable.
    pub startup_archive: &'static str,
    /// The archives beside the executable, by name.
    pub archives: &'static [&'static str],
    /// Files of the package the title cannot start without, checked before
    /// it runs.
    pub required_files: &'static [RequiredFile],
    /// Checked offsets for the keyboard prompt hook.
    pub key_prompts: prompts::HookOffsets,
    /// Offsets in the mapped image of flag stores that `DONNIE_WRITE_SITES=auto`
    /// makes look first (`donnie_loader::write_sites`). Do Darner
    /// (trustno1-coder e contribuidores, tyr0nsur/Darner, GPL-3.0).
    pub write_sites: &'static [u32],
    /// The audio mix's early return that keeps its lock, pointed at the
    /// exit that gives it back ([`AudioUnlock`]).
    pub audio_unlock: Option<AudioUnlock>,
    /// Offset in the mapped image of the title's watchdog heartbeat: an
    /// aligned 8-byte time that three of its functions store as it advances.
    /// Its watchdog thread looks once a second and ends the process (a
    /// write to address 0) when the value has not changed for 30 looks in a
    /// row. Only the watchdog reads it, and only to see whether it changed,
    /// so a value written from outside counts as the title advancing. Fed
    /// while pipelines are queued (`donnie_gpu::pipeline::feed_watchdog_at`).
    /// From larp (gamingwithhomie/larp, GPL-3.0-or-later,
    /// `larp-loader/src/hooks.rs`), where the crash reports of a starved
    /// watchdog are the write to 0 at +0x23cf683 and +0x2215c35.
    pub watchdog_heartbeat: Option<u32>,
}

/// The audio mix's lock (larp's issue #305).
///
/// With no audio output it can use (every playback device unplugged,
/// disabled or missing, or the title's setup of the default one failing),
/// the title's audio engine goes on without one. In that mode the mix that
/// ends every engine update takes the stream manager's lock and, on finding
/// no output stream, returns through a `je` that skips the unlock. The job
/// worker that ran the update keeps the lock, the audio thread blocks on it,
/// nothing empties the effect command buffers the game thread fills every
/// tick, and the title breaks when one is full, about 15 s in (+0x4dcbc9d),
/// or its loading screen waits forever.
///
/// The `je` at [`Self::rva`] is pointed at the function's own unlocking exit
/// ([`Self::exit`]: `mov rcx, rdi`, the same epilogue as the early return's,
/// then a jump to the unlock; `rdi` holds the manager from before the lock
/// on), so the title runs on without sound (whether sound comes back is up
/// to the title, on a device change). Both are checked before anything is
/// written: the `je` with its old target, and the whole exit by its bytes. From larp (gamingwithhomie/larp,
/// GPL-3.0-or-later, commit 1822959 "Fix the audio stall that breaks the
/// title at +0x4dcbc9d", verified there by forcing the manager's stream
/// count to 0).
#[derive(Debug, Clone, Copy)]
pub struct AudioUnlock {
    /// Offset in the image of the early return's `je rel32`.
    pub rva: u32,
    /// Its bytes in the stock image.
    pub expect: [u8; 6],
    /// Offset in the image of the unlocking exit.
    pub exit: u32,
    /// The whole exit's bytes (`mov rcx, rdi`, the epilogue, `vzeroupper`
    /// and the jump to the unlock), checked before the jump is pointed there.
    pub exit_expect: &'static [u8],
}

impl AudioUnlock {
    /// The `je rel32` to [`Self::exit`], of the same length as
    /// [`Self::expect`]; `None` if the distance does not fit.
    pub fn write(&self) -> Option<[u8; 6]> {
        let rel = i32::try_from(i64::from(self.exit) - (i64::from(self.rva) + 6)).ok()?;
        let mut code = [0x0f, 0x84, 0, 0, 0, 0];
        code[2..].copy_from_slice(&rel.to_le_bytes());
        Some(code)
    }

    /// Where the stock `je` goes ([`Self::expect`] read as `je rel32`).
    pub fn stock_target(&self) -> Option<u32> {
        if self.expect[..2] != [0x0f, 0x84] {
            return None;
        }
        let rel = i32::from_le_bytes(self.expect[2..].try_into().ok()?);
        u32::try_from(i64::from(self.rva) + 6 + i64::from(rel)).ok()
    }
}

/// A file of the package that the build needs, relative to its folder
/// (`/`-separated), with its size in a copy that runs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RequiredFile {
    pub path: &'static str,
    pub size: u64,
    /// What the title does without it, as told to the player.
    pub without: &'static str,
}

/// A change to title code: at `rva`, the bytes `expect` (a short signature
/// checked before anything is written) become `write`, our own code.
#[derive(Debug, Clone, Copy)]
pub struct CodePatch {
    /// Our name for it, as logged.
    pub name: &'static str,
    pub rva: u32,
    pub expect: &'static [u8],
    pub write: &'static [u8],
}

/// `mov eax, 6; ret`: the upscaler a Series X uses.
const UPSCALER_6: &[u8] = &[0xb8, 0x06, 0x00, 0x00, 0x00, 0xc3];

/// Builds we support.
pub const KNOWN_BUILDS: &[KnownBuild] = &[KnownBuild {
    label: "Xbox Series master",
    blake3: "b99f876b74d4a77f03af5f878223b27bd647b5c35a79d5decd9f716504239e93",
    // The title picks its upscaler by console: on a Series S with the
    // FidelityFX upscaler's capability, FSR 4 (type 7), else its own
    // (type 6, as on a Series X). Both functions that make the choice
    // return 6, so a Series S runs its own render profile with its own
    // upscaler. (From fxceless/sixmoon-fork#798, where FSR 4's frames were
    // black with `--console series-s`.) On this tree FSR 4 runs, through
    // the translator, and costs: in the prologue's cell (RTX 3090 Ti,
    // 4,300 to 4,700 draws a frame) a median of 28.5 frames a second with
    // it against 30.9 without, 88 against 38 MB a frame of title memory
    // copied for the card and 21.6 against 0.8 MB a frame copied back.
    // Not applied when the title's FidelityFX path is asked for (DLSS,
    // frame generation, `DONNIE_FSR_PATH`: `donnie run` says so).
    patches: &[
        CodePatch {
            name: "upscaler choice",
            rva: 0x7e_93f0,
            expect: &[0x48, 0x83, 0xec, 0x28, 0x80, 0x3d],
            write: UPSCALER_6,
        },
        CodePatch {
            name: "upscaler choice (the per-frame copy)",
            rva: 0x540_0190,
            expect: &[0x48, 0x83, 0xec, 0x28, 0x48, 0x8b],
            write: UPSCALER_6,
        },
    ],
    startup_archive: "appdata0.rpf",
    archives: &[
        "anim.rpf",
        "appdata0.rpf",
        "audio.rpf",
        "common.rpf",
        "data.rpf",
        "levels.rpf",
        "movies.rpf",
        "navmeshes.rpf",
        "packs.rpf",
        "script.rpf",
        "shaders.rpf",
        "textures.rpf",
    ],
    // A key the title looks up while loading is registered only from this
    // texture database. A package without it (a `data/ttdb` of another
    // packaging: `ttdb_peds.ttpf`, `ttdb_props.ttpf`, `textures_loose.ttpf`
    // and no `graphics` folder) never opens it, and the title stops at its
    // own breakpoint, +0x3e42541, with nothing saying why (#421, #595,
    // #1622).
    required_files: &[RequiredFile {
        path: "data/ttdb/graphics/ttdb_graphics.ttpf",
        size: 34_411_776,
        without: "the title stops while loading, at its own breakpoint +0x3e42541 (#421)",
    }],
    key_prompts: prompts::HookOffsets {
        movie_address_builder: prompts::PointerOffset(0x62f_3388),
        string_assign: prompts::CodeOffset(0xeb_ba60),
    },
    // `or byte [r9+9eh], 1` e `or byte [r9+31h], 80h`: flags de "desenhado
    // neste quadro" levantadas de novo a quase todo uso, em memória que a
    // placa lê (as places do Darner para este build).
    write_sites: &[0x4e9_d2ae, 0x4e9_d821],
    audio_unlock: Some(AudioUnlock {
        // je +0x526_7cfb (the epilogue and ret that skip the unlock).
        rva: 0x526_7747,
        expect: [0x0f, 0x84, 0xae, 0x05, 0x00, 0x00],
        // mov rcx, rdi; add rsp, 468h; pop rbx, rbp, rdi, rsi, r12, r13,
        // r14, r15; vzeroupper; jmp +0x4d9_dab0 (the unlock).
        exit: 0x526_7c7f,
        exit_expect: &[
            0x48, 0x89, 0xf9, 0x48, 0x81, 0xc4, 0x68, 0x04, 0x00, 0x00, 0x5b, 0x5d, 0x5f, 0x5e, 0x41, 0x5c, 0x41, 0x5d,
            0x41, 0x5e, 0x41, 0x5f, 0xc5, 0xf8, 0x77, 0xe9, 0x13, 0x5e, 0xb3, 0xff,
        ],
    }),
    watchdog_heartbeat: Some(0x71b_6338),
}];

/// What is wrong with a package's required files: those not there, and
/// those of another size than in a copy that runs (`(path, size)`).
#[derive(Debug, Default, PartialEq, Eq)]
pub struct PackageCheck {
    pub missing: Vec<&'static RequiredFile>,
    pub other_size: Vec<(&'static RequiredFile, u64)>,
}

/// Checks the build's required files in the package folder `dir`.
pub fn check_package(build: &'static KnownBuild, dir: &std::path::Path) -> PackageCheck {
    let mut check = PackageCheck::default();
    for file in build.required_files {
        let path = file
            .path
            .split('/')
            .fold(dir.to_path_buf(), |p, part| p.join(part));
        match std::fs::metadata(&path) {
            Ok(m) if m.is_file() && m.len() == file.size => {}
            Ok(m) if m.is_file() => check.other_size.push((file, m.len())),
            _ => check.missing.push(file),
        }
    }
    check
}

/// Looks up a build by the BLAKE3 hash of its executable.
pub fn identify(blake3_hex: &str) -> Option<&'static KnownBuild> {
    KNOWN_BUILDS
        .iter()
        .find(|b| b.blake3.eq_ignore_ascii_case(blake3_hex))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn known_builds_are_well_formed() {
        for build in KNOWN_BUILDS {
            assert_eq!(build.blake3.len(), 64);
            assert!(build.blake3.bytes().all(|b| b.is_ascii_hexdigit()));
            assert_eq!(
                identify(&build.blake3.to_uppercase()).map(|b| b.label),
                Some(build.label)
            );
            for patch in build.patches {
                assert!(!patch.write.is_empty(), "{}", patch.name);
                assert_eq!(patch.expect.len(), patch.write.len(), "{}", patch.name);
            }
        }
        assert!(identify("00").is_none());
    }

    #[test]
    fn audio_unlock_points_the_jump_at_the_exit() {
        let a = KNOWN_BUILDS[0].audio_unlock.expect("the retail build has it");
        // The stock je goes past the unlock, to the epilogue after the exit.
        assert_eq!(a.stock_target(), Some(0x526_7cfb));
        assert!(a.exit > a.rva && a.exit < a.stock_target().unwrap());
        // The new one is a je of the same length to the unlocking exit.
        let new = a.write().unwrap();
        assert_eq!(new, [0x0f, 0x84, 0x32, 0x05, 0x00, 0x00]);
        assert_eq!(new.len(), a.expect.len());
        let rel = i32::from_le_bytes(new[2..].try_into().unwrap());
        assert_eq!(i64::from(a.rva) + 6 + i64::from(rel), i64::from(a.exit));
        assert_eq!(a.exit_expect.len(), 30, "the whole exit, up to its jump to the unlock");
    }

    #[test]
    fn watchdog_heartbeat_is_an_aligned_word() {
        for build in KNOWN_BUILDS {
            if let Some(at) = build.watchdog_heartbeat {
                assert_eq!(at % 8, 0, "{}", build.label);
            }
        }
    }

    #[test]
    fn required_files_are_relative_and_sized() {
        for build in KNOWN_BUILDS {
            for file in build.required_files {
                assert!(
                    !file.path.starts_with('/')
                        && !file.path.contains('\\')
                        && !file.path.contains(".."),
                    "{}",
                    file.path
                );
                assert!(file.size > 0 && !file.without.is_empty(), "{}", file.path);
            }
        }
    }

    /// A package folder of our own making, with the build's required files
    /// at the given sizes (`None`: left out).
    fn package(name: &str, sizes: &[Option<u64>]) -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!("donnie-game-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        for (file, size) in KNOWN_BUILDS[0].required_files.iter().zip(sizes) {
            if let Some(size) = size {
                let path = file
                    .path
                    .split('/')
                    .fold(dir.clone(), |p, part| p.join(part));
                std::fs::create_dir_all(path.parent().unwrap()).unwrap();
                std::fs::File::create(&path)
                    .unwrap()
                    .set_len(*size)
                    .unwrap();
            }
        }
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn a_complete_package_passes() {
        let build = &KNOWN_BUILDS[0];
        let sizes: Vec<_> = build.required_files.iter().map(|f| Some(f.size)).collect();
        let dir = package("complete", &sizes);
        assert_eq!(check_package(build, &dir), PackageCheck::default());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_missing_or_resized_file_is_named() {
        let build = &KNOWN_BUILDS[0];
        let none: Vec<_> = build.required_files.iter().map(|_| None).collect();
        let dir = package("missing", &none);
        let check = check_package(build, &dir);
        assert_eq!(check.missing.len(), build.required_files.len());
        assert!(check.other_size.is_empty());
        let _ = std::fs::remove_dir_all(&dir);

        let short: Vec<_> = build
            .required_files
            .iter()
            .map(|f| Some(f.size / 2))
            .collect();
        let dir = package("short", &short);
        let check = check_package(build, &dir);
        assert!(check.missing.is_empty());
        assert_eq!(
            check
                .other_size
                .iter()
                .map(|(f, n)| (f.path, *n))
                .collect::<Vec<_>>(),
            build
                .required_files
                .iter()
                .map(|f| (f.path, f.size / 2))
                .collect::<Vec<_>>()
        );
        let _ = std::fs::remove_dir_all(&dir);
    }
}
