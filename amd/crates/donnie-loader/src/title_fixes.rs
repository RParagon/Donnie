//! Two fixes of the title's own, for <title>.exe 1.0.2.1 only (image
//! offsets; nothing of the title itself), from larp
//! (gamingwithhomie/larp, GPL-3.0-or-later), as in Donnie's `donnie-game`:
//!
//! - **Its audio mix lock** (`DONNIE_AUDIO_UNLOCK=0`: as the title has it).
//!   `aud_mix_output_streams` (+0x5267720) takes the stream manager's lock
//!   and, when the manager has no output stream (the title's setup of the
//!   default playback device failed), returns at once without giving it
//!   back. The audio thread then waits for it forever, nothing empties the
//!   effect command buffers, and the title breaks once one is full, about
//!   15 s in. The early return's `je` is pointed at the function's own
//!   exit that gives the lock back (larp commit 1822959). Both the jump and
//!   the whole exit must be the build's bytes, or nothing is written.
//! - **Its watchdog heartbeat** (+0x71b6338): an aligned 8-byte time three
//!   of its functions store as it advances. Its watchdog thread looks once
//!   a second and ends the process (a write to address 0, the crashes at
//!   +0x23cf683 and +0x2215c35 in Donnie AMD's reports) when it has not
//!   changed for 30 looks. Only the watchdog reads it, so while our workers
//!   make pipelines `donnie-gpu` adds to it (`feed_watchdog_at`). Given for
//!   the build's hash only: a write to another build's data would be a
//!   write to anything.

/// BLAKE3 of the 1.0.2.1 executable, hex.
pub const BUILD_1_0_2_1: &str = "b99f876b74d4a77f03af5f878223b27bd647b5c35a79d5decd9f716504239e93";

/// The watchdog's heartbeat in the image (see the module).
const HEARTBEAT: usize = 0x71b_6338;

/// The early return's `je rel32` (to +0x5267cfb, the epilogue and `ret`
/// that skip the unlock), after the lock and `cmp dword [rdi+52Ch], 0`.
pub const AUDIO_JUMP: usize = 0x526_7747;
/// Its bytes.
pub const AUDIO_JUMP_BYTES: [u8; 6] = [0x0f, 0x84, 0xae, 0x05, 0x00, 0x00];
/// The function's unlocking exit: `mov rcx, rdi`, `add rsp, 468h`, the
/// eight pops, `vzeroupper` and a jump to the unlock (`rdi` holds the
/// manager from before the lock on). The early return's epilogue is the
/// same but for the unlock, so the frame is as the exit expects it.
pub const AUDIO_EXIT: usize = 0x526_7c7f;
/// Its bytes, the whole exit.
pub const AUDIO_EXIT_BYTES: [u8; 30] = [
    0x48, 0x89, 0xf9, 0x48, 0x81, 0xc4, 0x68, 0x04, 0x00, 0x00, 0x5b, 0x5d, 0x5f, 0x5e, 0x41, 0x5c, 0x41, 0x5d,
    0x41, 0x5e, 0x41, 0x5f, 0xc5, 0xf8, 0x77, 0xe9, 0x13, 0x5e, 0xb3, 0xff,
];

/// The address of the title's watchdog heartbeat in the image at `base`,
/// `size` bytes, whose original BLAKE3 is `hash_hex`; `None` for another
/// build.
pub fn watchdog_heartbeat(base: usize, size: usize, hash_hex: &str) -> Option<usize> {
    (hash_hex.eq_ignore_ascii_case(BUILD_1_0_2_1) && HEARTBEAT + 8 <= size).then_some(base + HEARTBEAT)
}

/// A `je rel32` at `from` that goes to `to`; `None` if the distance does
/// not fit.
pub fn je_to(from: usize, to: usize) -> Option<[u8; 6]> {
    let rel = i32::try_from(i64::try_from(to).ok()? - (i64::try_from(from).ok()? + 6)).ok()?;
    let mut code = [0x0f, 0x84, 0, 0, 0, 0];
    code[2..].copy_from_slice(&rel.to_le_bytes());
    Some(code)
}

/// Points the audio mix's early return at its unlocking exit (see the
/// module), unless `DONNIE_AUDIO_UNLOCK=0`; says what was done.
///
/// # Safety
/// `base` is the title's mapped image, `size` bytes, and no thread runs
/// its code yet.
#[cfg(windows)]
pub unsafe fn unlock_audio_mix(base: usize, size: usize) {
    use windows_sys::Win32::System::Diagnostics::Debug::FlushInstructionCache;
    use windows_sys::Win32::System::Memory::{PAGE_EXECUTE_READWRITE, VirtualProtect};
    use windows_sys::Win32::System::Threading::GetCurrentProcess;
    if std::env::var("DONNIE_AUDIO_UNLOCK").as_deref() == Ok("0") {
        println!("title patch    audio mix: left as the title has it (DONNIE_AUDIO_UNLOCK=0)");
        return;
    }
    if AUDIO_EXIT + AUDIO_EXIT_BYTES.len() > size || AUDIO_JUMP + AUDIO_JUMP_BYTES.len() > size {
        println!("title patch    audio mix: not patched, outside the image (another build?)");
        return;
    }
    // SAFETY: inside the mapped image (checked above), read only.
    let (jump, exit) = unsafe {
        (
            std::slice::from_raw_parts((base + AUDIO_JUMP) as *const u8, AUDIO_JUMP_BYTES.len()),
            std::slice::from_raw_parts((base + AUDIO_EXIT) as *const u8, AUDIO_EXIT_BYTES.len()),
        )
    };
    if jump != AUDIO_JUMP_BYTES || exit != AUDIO_EXIT_BYTES {
        println!("title patch    audio mix: not patched, the title's bytes are not the 1.0.2.1 ones");
        return;
    }
    let Some(code) = je_to(AUDIO_JUMP, AUDIO_EXIT) else {
        return;
    };
    let at = base + AUDIO_JUMP;
    let mut old = 0;
    // SAFETY: the jump's own six bytes (checked above), made writable for
    // this and put back; nothing runs them yet. A `je rel32` becomes one of
    // the same length to another exit of the same function.
    let written = unsafe {
        if VirtualProtect(at as *const _, code.len(), PAGE_EXECUTE_READWRITE, &mut old) == 0 {
            false
        } else {
            std::ptr::copy_nonoverlapping(code.as_ptr(), at as *mut u8, code.len());
            VirtualProtect(at as *const _, code.len(), old, &mut old);
            FlushInstructionCache(GetCurrentProcess(), at as *const _, code.len());
            true
        }
    };
    if written {
        println!("title patch    +{AUDIO_JUMP:#x} audio mix lock: the early return gives the lock back");
    } else {
        println!("title patch    audio mix: not patched, Windows would not make it writable");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_jump_goes_from_the_skip_to_the_unlocking_exit() {
        // The stock je goes past the unlock.
        let rel = i32::from_le_bytes(AUDIO_JUMP_BYTES[2..].try_into().unwrap());
        assert_eq!(AUDIO_JUMP as i64 + 6 + i64::from(rel), 0x526_7cfb);
        assert_eq!(je_to(AUDIO_JUMP, 0x526_7cfb), Some(AUDIO_JUMP_BYTES));
        // The new one, same length, to the exit.
        assert_eq!(je_to(AUDIO_JUMP, AUDIO_EXIT), Some([0x0f, 0x84, 0x32, 0x05, 0x00, 0x00]));
        const { assert!(AUDIO_EXIT > AUDIO_JUMP && AUDIO_EXIT < 0x526_7cfb) };
    }

    #[test]
    fn the_heartbeat_is_for_the_build_only() {
        assert_eq!(HEARTBEAT % 8, 0);
        let size = 0x800_0000;
        assert_eq!(watchdog_heartbeat(0x1_4000_0000, size, &BUILD_1_0_2_1.to_uppercase()), Some(0x1_4000_0000 + HEARTBEAT));
        assert_eq!(watchdog_heartbeat(0x1_4000_0000, size, "00"), None);
        assert_eq!(watchdog_heartbeat(0x1_4000_0000, 0x100, BUILD_1_0_2_1), None);
    }
}
