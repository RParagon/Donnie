//! The title's own first-person view, which no control of its reaches
//! (build 1.0.2.1; RVAs from the preferred base `0x140000000`): F6 in game
//! switches it, `DONNIE_FIRST_PERSON=1` starts with it on
//! (`DONNIE_FIRST_PERSON_KEY=0`: F6 does nothing).
//!
//! The title's test for that view (+0xb79480) calls the accessor of the
//! object that holds its view mode (+0x5073c20, no arguments) and is true
//! when the u32 at +0x98 in it is 2; its camera selector (+0x8317a0, on the
//! title's camera thread) then picks the first-person camera. While the
//! view is on, the mode is kept at 2 from the selector's entry
//! ([`selecting`]); switched off, the value found there is put back. A
//! short black cut, as when the title changes view. Works on foot and in a
//! car.
//!
//! From larp (gamingwithhomie/larp, GPL-3.0-or-later,
//! `larp-hle/src/firstperson.rs` and its camera-selector hook); the hook
//! here is `donnie_loader::callhook::hook_entry`, which keeps every
//! register over our routine, and both the selector's prologue and the
//! accessor's first bytes are checked before anything is placed.

use std::sync::atomic::{AtomicBool, AtomicU32, AtomicUsize, Ordering};

use donnie_loader::callhook::{self, Regs};

const PREFERRED: usize = 0x1_4000_0000;
/// The camera selector: `push r15; push r14; push rsi; push rdi; push rbx`.
const SELECT: usize = 0x0083_17a0;
const SELECT_PROLOGUE: [u8; 7] = [0x41, 0x57, 0x41, 0x56, 0x56, 0x57, 0x53];
/// The accessor of the object that holds the view mode: `sub rsp, 28h;
/// call ...; test al, al` (the call's own bytes are this build's).
const VIEW_STATE: usize = 0x0507_3c20;
const VIEW_STATE_START: [u8; 11] = [0x48, 0x83, 0xec, 0x28, 0xe8, 0xa7, 0x00, 0x00, 0x00, 0x84, 0xc0];
/// The view mode's offset in that object, and the mode of the first-person view.
const VIEW_MODE_AT: usize = 0x98;
const FIRST_PERSON: u32 = 2;

static ON: AtomicBool = AtomicBool::new(false);
/// The mode is ours, and what the title's was.
static HELD: AtomicBool = AtomicBool::new(false);
static SAVED: AtomicU32 = AtomicU32::new(0);
/// The accessor's address once the hook is placed (0: not).
static STATE_FN: AtomicUsize = AtomicUsize::new(0);
static KEY_ON: AtomicBool = AtomicBool::new(true);

/// Switches the view (`true`: first person).
pub fn set(on: bool) {
    ON.store(on, Ordering::Release);
}

/// The view is asked for.
pub fn on() -> bool {
    ON.load(Ordering::Acquire)
}

/// The hook is placed (the build is known).
pub fn hooked() -> bool {
    STATE_FN.load(Ordering::Acquire) != 0
}

/// At the entry of the title's camera selector: the view mode at `mode`
/// is made first person while the view is on, and the title's own again
/// once it is off.
///
/// # Safety
/// `mode` is the title's view mode, readable and writable, on the thread
/// that selects the camera.
pub unsafe fn selecting(mode: *mut u32) {
    // SAFETY: the caller's view mode.
    let now = unsafe { mode.read_unaligned() };
    if on() {
        if now != FIRST_PERSON {
            if !HELD.swap(true, Ordering::Relaxed) {
                SAVED.store(now, Ordering::Relaxed);
            }
            // SAFETY: as above.
            unsafe { mode.write_unaligned(FIRST_PERSON) };
        }
    } else if HELD.swap(false, Ordering::Relaxed) {
        // SAFETY: as above.
        unsafe { mode.write_unaligned(SAVED.load(Ordering::Relaxed)) };
    }
}

/// F6 went down since the last look, with the title's window in front and
/// F1 closed: the view switches.
fn key_pressed() -> bool {
    use windows_sys::Win32::UI::Input::KeyboardAndMouse::{GetAsyncKeyState, VK_F6};
    use windows_sys::Win32::UI::WindowsAndMessaging::{GetForegroundWindow, GetWindowThreadProcessId};
    static DOWN: AtomicBool = AtomicBool::new(false);
    if !KEY_ON.load(Ordering::Relaxed) {
        return false;
    }
    // SAFETY: a plain query.
    let down = unsafe { GetAsyncKeyState(i32::from(VK_F6)) } < 0;
    if DOWN.swap(down, Ordering::Relaxed) || !down {
        return false;
    }
    if donnie_gpu::SETTINGS_MENU_OPEN.load(Ordering::Relaxed) {
        return false;
    }
    let mut process = 0;
    // SAFETY: plain queries; room for the answer.
    unsafe { GetWindowThreadProcessId(GetForegroundWindow(), &mut process) };
    process == std::process::id()
}

/// Before the title's camera selector, on its camera thread (every
/// register is kept by the thunk).
unsafe extern "C" fn select_entered(_regs: *mut Regs) {
    if key_pressed() {
        let now = !on();
        set(now);
        tracing::info!(first_person = now, "first-person view switched (F6)");
    }
    if !on() && !HELD.load(Ordering::Relaxed) {
        return; // nothing to hold, nothing to give back
    }
    let at = STATE_FN.load(Ordering::Acquire);
    if at == 0 {
        return;
    }
    // SAFETY: the title's own accessor (its bytes checked at `install`),
    // which takes no arguments, called on the camera thread as the title's
    // own view test calls it.
    let state = unsafe { std::mem::transmute::<usize, extern "C" fn() -> usize>(at) }();
    if state >= 0x1_0000 && (state >> 47) == 0 {
        // SAFETY: the live object whose view mode the title's own test reads.
        unsafe { selecting((state + VIEW_MODE_AT) as *mut u32) };
    }
}

/// Hooks the camera selector if its prologue and the accessor's first
/// bytes are build 1.0.2.1's; `DONNIE_FIRST_PERSON=1` starts in first
/// person, `DONNIE_FIRST_PERSON_KEY=0` turns F6 off.
///
/// # Safety
/// `base` is the mapped title image, `size` bytes, and no title thread runs yet.
pub unsafe fn install(base: usize, size: usize) {
    let var = |name: &str| std::env::var(name).ok().map(|v| v.trim().to_owned());
    set(var("DONNIE_FIRST_PERSON").as_deref() == Some("1"));
    KEY_ON.store(var("DONNIE_FIRST_PERSON_KEY").as_deref() != Some("0"), Ordering::Relaxed);
    if VIEW_STATE + VIEW_STATE_START.len() > size || SELECT + SELECT_PROLOGUE.len() > size {
        tracing::info!("first-person view: not for this image (too small)");
        return;
    }
    // SAFETY: inside the mapped image (checked above), read only.
    let start = unsafe { std::slice::from_raw_parts((base + VIEW_STATE) as *const u8, VIEW_STATE_START.len()) };
    if start != VIEW_STATE_START {
        tracing::info!(found = ?start, "first-person view: off, the view mode's accessor is not 1.0.2.1's");
        return;
    }
    STATE_FN.store(base + VIEW_STATE, Ordering::Release);
    // SAFETY: the caller's promise; `hook_entry` checks the prologue.
    match unsafe { callhook::hook_entry(base + SELECT, &SELECT_PROLOGUE, select_entered) } {
        Ok(()) => tracing::info!(
            at = format_args!("{:#x}", PREFERRED + SELECT),
            on = on(),
            key = KEY_ON.load(Ordering::Relaxed),
            "first-person view hook installed (F6)"
        ),
        Err(e) => {
            STATE_FN.store(0, Ordering::Release);
            tracing::info!(error = %e, "first-person view: off, the camera selector is not 1.0.2.1's");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn holds_first_person_and_gives_the_titles_mode_back() {
        let mut mode = 1u32;
        // SAFETY: a u32 of the test's own.
        let mut select = || unsafe {
            selecting(&mut mode);
            mode
        };
        assert_eq!(select(), 1);
        set(true);
        assert_eq!(select(), FIRST_PERSON);
        // Held: a second look does not take 2 for the title's mode.
        assert_eq!(select(), FIRST_PERSON);
        set(false);
        assert_eq!(select(), 1);
        assert_eq!(select(), 1);
    }
}
