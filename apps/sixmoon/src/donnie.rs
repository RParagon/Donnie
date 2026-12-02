//! Donnie: o port do Launcher do Rafa, feito sobre o sixmoon (srmooon/sixmoon, GPL-3.0).
//!
//! Duas coisas mudam em relação ao sixmoon, antes de qualquer outra:
//! - **A pasta própria.** Sem `SIXMOON_HOME`, o Donnie usa `%LOCALAPPDATA%\Donnie` (o sixmoon usa
//!   `%LOCALAPPDATA%\sixmoon`): cache de shaders, configurações, logs e saves não se misturam com os de
//!   quem também tem o sixmoon. Todo o código lê a pasta por `SIXMOON_HOME`, então basta defini-la aqui.
//!   Os nomes internos (crates, variáveis `SIXMOON_*`) ficam iguais aos do sixmoon de propósito: as
//!   correções novas dele entram no Donnie sem retrabalho.
//! - **Abre pelo Launcher do Rafa.** O launcher define `LAUNCHERDORAFA_DONNIE=1` ao abrir o Donnie, e é ele
//!   quem baixa, configura, pré-compila e acompanha as partidas. Aberto de outro jeito (um duplo clique no
//!   .exe), o Donnie diz isso e fecha. `DONNIE_DEV=1` libera para quem desenvolve. O código é GPL-3.0:
//!   isto é uma escolha de distribuição, não uma trava.

use std::ffi::OsStr;
use std::path::PathBuf;

/// A variável que o Launcher do Rafa define ao abrir o Donnie.
pub const LAUNCHER_VAR: &str = "LAUNCHERDORAFA_DONNIE";
/// A que libera o Donnie sem o launcher (desenvolvimento, testes).
pub const DEV_VAR: &str = "DONNIE_DEV";

/// A pasta do Donnie quando `SIXMOON_HOME` não diz outra: `<base>\Donnie`.
pub fn default_home(local_app_data: &OsStr) -> PathBuf {
    PathBuf::from(local_app_data).join("Donnie")
}

/// Define `SIXMOON_HOME` como a pasta do Donnie, se ninguém definiu (o launcher pode escolher outra,
/// por exemplo num disco com mais espaço). Chamado no começo do `main`, antes de qualquer thread.
pub fn use_own_home() {
    if std::env::var_os("SIXMOON_HOME").is_some_and(|v| !v.is_empty()) {
        return;
    }
    if let Some(base) = std::env::var_os("LOCALAPPDATA") {
        // SAFETY: no começo do `main`, antes de qualquer outra thread existir.
        unsafe { std::env::set_var("SIXMOON_HOME", default_home(&base)) };
    }
}

/// Se o Donnie pode abrir: pelo launcher (`LAUNCHERDORAFA_DONNIE=1`) ou em desenvolvimento (`DONNIE_DEV=1`).
pub fn allowed(launcher: Option<&OsStr>, dev: Option<&OsStr>) -> bool {
    let on = |v: Option<&OsStr>| v.is_some_and(|v| v == "1");
    on(launcher) || on(dev)
}

/// O aviso de quem abriu o Donnie sem o launcher.
pub const ONLY_FROM_LAUNCHER: &str = "O Donnie abre pelo Launcher do Rafa.\n\n\
Abra o Launcher do Rafa, escolha o port Donnie e clique em JOGAR: ele baixa, configura e \
pré-compila tudo para o seu PC.\n\n\
Donnie opens from the Launcher do Rafa: open it, pick Donnie and press PLAY.";

/// Confere a variável do launcher; sem ela, avisa (numa janela, ou no terminal) e diz para fechar.
pub fn check() -> bool {
    if allowed(std::env::var_os(LAUNCHER_VAR).as_deref(), std::env::var_os(DEV_VAR).as_deref()) {
        return true;
    }
    #[cfg(windows)]
    crate::launcher::message("Donnie", ONLY_FROM_LAUNCHER);
    #[cfg(not(windows))]
    eprintln!("{ONLY_FROM_LAUNCHER}");
    false
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn opens_only_from_the_launcher_or_in_development() {
        let one = Some(OsStr::new("1"));
        assert!(allowed(one, None));
        assert!(allowed(None, one));
        assert!(!allowed(None, None));
        assert!(!allowed(Some(OsStr::new("0")), Some(OsStr::new(""))));
    }

    #[test]
    fn its_own_folder_beside_sixmoons() {
        let home = default_home(OsStr::new("C:\\Users\\x\\AppData\\Local"));
        assert!(home.ends_with("Donnie"));
        assert!(!home.to_string_lossy().contains("sixmoon"));
    }
}
