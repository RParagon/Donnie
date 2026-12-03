//! **Abre pelo Launcher do Rafa.** O Donnie AMD é o pacote do Donnie para placas AMD (RX 6000 ou mais nova). O launcher
//! define `LAUNCHERDORAFA_DONNIE=1` ao abrir o jogo, e é ele quem baixa, configura e acompanha as partidas. Aberto de
//! outro jeito, o Donnie diz isso e fecha. `DONNIE_DEV=1` libera para quem desenvolve. O código é GPL-3.0: isto é uma
//! escolha de distribuição, não uma trava.

use std::ffi::OsStr;

/// A variável que o launcher põe ao abrir o Donnie.
pub const LAUNCHER_VAR: &str = "LAUNCHERDORAFA_DONNIE";
/// A que libera o Donnie sem o launcher (desenvolvimento, testes).
pub const DEV_VAR: &str = "DONNIE_DEV";

/// Se o Donnie pode abrir: pelo launcher (`LAUNCHERDORAFA_DONNIE=1`) ou em desenvolvimento (`DONNIE_DEV=1`).
pub fn allowed(launcher: Option<&OsStr>, dev: Option<&OsStr>) -> bool {
    let on = |v: Option<&OsStr>| v.is_some_and(|v| v == "1");
    on(launcher) || on(dev)
}

/// Se o comando abre o jogo: `run` e o duplo clique (sem nada depois do nome). As ferramentas (warm, translate,
/// census, inspect...) rodam sem o launcher: os testes e a pré-compilação chamam o donnie.exe direto.
pub fn gated(first_arg: Option<&str>) -> bool {
    match first_arg {
        None => true,
        Some(a) => a.eq_ignore_ascii_case("run"),
    }
}

/// O aviso de quem abriu o Donnie sem o launcher.
pub const ONLY_FROM_LAUNCHER: &str = "O Donnie abre pelo Launcher do Rafa.\n\n\
Abra o Launcher do Rafa, escolha o port Donnie (AMD) e clique em JOGAR: ele baixa, configura e \
pré-compila tudo para o seu PC.\n\n\
Donnie opens from the Launcher do Rafa: open it, pick Donnie and press PLAY.";

/// Confere a variável do launcher; sem ela, avisa (numa janela, ou no terminal) e diz para fechar.
pub fn check() -> bool {
    if allowed(std::env::var_os(LAUNCHER_VAR).as_deref(), std::env::var_os(DEV_VAR).as_deref()) {
        return true;
    }
    eprintln!("{ONLY_FROM_LAUNCHER}");
    #[cfg(windows)]
    message("Donnie", ONLY_FROM_LAUNCHER);
    false
}

/// Uma janela de aviso do Windows.
#[cfg(windows)]
fn message(title: &str, text: &str) {
    #[link(name = "user32")]
    unsafe extern "system" {
        fn MessageBoxW(hwnd: *mut core::ffi::c_void, text: *const u16, caption: *const u16, kind: u32) -> i32;
    }
    let wide = |s: &str| s.encode_utf16().chain(std::iter::once(0)).collect::<Vec<u16>>();
    let (text, title) = (wide(text), wide(title));
    // SAFETY: both strings end in NUL and live across the call; no owner window.
    unsafe { MessageBoxW(std::ptr::null_mut(), text.as_ptr(), title.as_ptr(), 0x40) };
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_starting_the_game_needs_the_launcher() {
        assert!(gated(None));
        assert!(gated(Some("run")));
        assert!(gated(Some("Run")));
        assert!(!gated(Some("warm")));
        assert!(!gated(Some("translate")));
        assert!(!gated(Some("--help")));
    }

    #[test]
    fn opens_only_from_the_launcher_or_in_development() {
        let one = Some(OsStr::new("1"));
        assert!(allowed(one, None));
        assert!(allowed(None, one));
        assert!(!allowed(None, None));
        assert!(!allowed(Some(OsStr::new("0")), Some(OsStr::new(""))));
    }
}
