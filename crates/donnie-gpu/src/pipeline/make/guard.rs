//! A guarda do compilador do driver durante o jogo. O compilador de shaders da
//! AMD (`amdxc64.dll`) cai em alguns pipelines numa RX 9060 XT / 9070 XT (RDNA4),
//! e não nos mesmos em toda partida: uma leitura das primeiras páginas da
//! memória (`0xc0000005 at amdxc64.dll+0x861b9f (read 0x8)` no painel). Antes,
//! só o `donnie warm` isolava o compilador (em processos filhos, ver
//! `known.rs`); durante o jogo a queda levava o processo inteiro.
//!
//! Aqui um tratador vetorado pega essa queda numa thread que monta pipelines:
//! anota onde foi, sinaliza e deixa a thread dormindo para sempre (sem alocar,
//! sem travar, sem arquivo: a queda pode ter sido debaixo de qualquer um
//! deles). Uma thread de vigia põe o pipeline em `warm-bad.txt`, diz que ele
//! não foi feito (os draws dele são largados, como os de um pipeline recusado),
//! devolve o lugar da thread nas contas da fila e põe outra no lugar. O jogo
//! segue. Cada queda pegada vaza a pilha da thread parada (só reservada).
//!
//! Portado de Whiplash-AMD (`victory-gpu/src/pipeline/make.rs`, `guard_start` /
//! `compiler_crashed` / `watch`) e de eikkapine/jaxe (`jaxe-gpu/src/pipeline/make.rs`,
//! a mesma guarda com a impressão digital nas linhas de `warm-bad.txt`), ambos
//! GPL-3.0. Desta versão: só pega a queda se a instrução que caiu está fora da
//! nossa própria imagem (um erro do tradutor continua indo para o relatório de
//! queda), e uma linha só vale para a mesma impressão digital (tradutor, driver,
//! samplers): trocar de driver tenta de novo. `DONNIE_COMPILER_GUARD=0`: sem
//! guarda, como antes.

use std::collections::HashSet;
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, OnceLock};

use super::Pending;

/// Se as quedas do compilador do driver são pegas (`DONNIE_COMPILER_GUARD=0`: não).
pub(super) fn on() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| std::env::var_os("DONNIE_COMPILER_GUARD").is_none_or(|v| v != "0"))
}

/// Threads que a guarda distingue, na partida toda (as substitutas contam).
pub(super) const MAX_SLOTS: usize = 128;
/// Por lugar: a montagem caiu (marcado pelo tratador), onde e em que instrução.
static CRASHED: [AtomicBool; MAX_SLOTS] = [const { AtomicBool::new(false) }; MAX_SLOTS];
static FAULT_ADDR: [AtomicU64; MAX_SLOTS] = [const { AtomicU64::new(0) }; MAX_SLOTS];
static FAULT_RIP: [AtomicU64; MAX_SLOTS] = [const { AtomicU64::new(0) }; MAX_SLOTS];
/// O evento que o tratador sinaliza (um handle Win32; 0: sem guarda).
static CRASH_EVENT: AtomicUsize = AtomicUsize::new(0);
/// Onde fica a nossa própria imagem (o executável): uma queda com a instrução
/// ali dentro é nossa, não do driver, e não é pega.
static IMAGE_START: AtomicUsize = AtomicUsize::new(0);
static IMAGE_END: AtomicUsize = AtomicUsize::new(0);
/// Quedas pegas na partida.
pub(super) static CAUGHT: AtomicU64 = AtomicU64::new(0);

/// O que a thread de cada lugar está montando, e o tipo dela (só passes sobre a
/// tela, só o que os draws pedem). Nunca travado pelo tratador.
static ACTIVE_JOBS: Mutex<Vec<Option<(Arc<Pending>, bool, bool)>>> = Mutex::new(Vec::new());

thread_local! {
    /// O lugar desta thread (`usize::MAX`: nenhum).
    static WORKER_SLOT: std::cell::Cell<usize> = const { std::cell::Cell::new(usize::MAX) };
    /// Se esta thread está dentro da montagem de um pipeline.
    static COMPILING: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// Diz à guarda qual é o lugar da thread atual.
pub(super) fn set_slot(slot: usize) {
    WORKER_SLOT.set(slot);
}

/// A montagem de `p` por uma thread: anotada para a guarda enquanto dura.
pub(super) struct Compile {
    slot: usize,
}

impl Compile {
    pub(super) fn begin(slot: usize, p: &Arc<Pending>, screens_only: bool, asked_only: bool) -> Compile {
        if slot < MAX_SLOTS && on() && CRASH_EVENT.load(Ordering::Relaxed) != 0 {
            let mut jobs = ACTIVE_JOBS.lock().unwrap_or_else(|e| e.into_inner());
            if jobs.len() < MAX_SLOTS {
                jobs.resize(MAX_SLOTS, None);
            }
            jobs[slot] = Some((p.clone(), screens_only, asked_only));
            COMPILING.set(true);
        }
        Compile { slot }
    }
}

impl Drop for Compile {
    fn drop(&mut self) {
        if COMPILING.replace(false) && self.slot < MAX_SLOTS {
            let mut jobs = ACTIVE_JOBS.lock().unwrap_or_else(|e| e.into_inner());
            if let Some(job) = jobs.get_mut(self.slot) {
                *job = None;
            }
        }
    }
}

/// Instala o tratador e a thread de vigia, uma vez (antes das threads que
/// montam pipelines).
pub(super) fn start() {
    use windows_sys::Win32::System::Diagnostics::Debug::AddVectoredExceptionHandler;
    use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
    use windows_sys::Win32::System::Threading::CreateEventW;
    static ONCE: std::sync::Once = std::sync::Once::new();
    if !on() {
        return;
    }
    ONCE.call_once(|| {
        // SAFETY: uma consulta simples; o cabeçalho PE do executável está
        // mapeado como o carregador o deixou (`e_lfanew` em 0x3c, `SizeOfImage`
        // em 0x38 do cabeçalho opcional, que começa 0x18 depois de "PE\0\0").
        unsafe {
            let base = GetModuleHandleW(std::ptr::null()) as usize;
            if base != 0 {
                let headers = base + (((base + 0x3c) as *const u32).read_unaligned() as usize);
                let size = ((headers + 0x18 + 0x38) as *const u32).read_unaligned() as usize;
                IMAGE_START.store(base, Ordering::Relaxed);
                IMAGE_END.store(base + size, Ordering::Relaxed);
            }
        }
        // SAFETY: um evento sem nome, de reinício automático, sem atributos.
        let event = unsafe { CreateEventW(std::ptr::null(), 0, 0, std::ptr::null()) };
        if event.is_null() {
            tracing::warn!("no event for the driver's compiler crashes: they are not caught");
            return;
        }
        let spawned = std::thread::Builder::new().name("donnie-pipeline-watch".into()).spawn(watch);
        if let Err(e) = spawned {
            tracing::warn!(error = %e, "no thread for the driver's compiler crashes: they are not caught");
            return;
        }
        CRASH_EVENT.store(event as usize, Ordering::Release);
        // SAFETY: um tratador que vive tanto quanto o processo.
        unsafe {
            AddVectoredExceptionHandler(1, Some(compiler_crashed));
        }
        tracing::info!("the driver's compiler crashing on a pipeline worker is caught (DONNIE_COMPILER_GUARD=0: not)");
    });
}

/// O tratador: uma thread que monta pipelines leu ou escreveu numa das
/// primeiras páginas, numa instrução fora da nossa imagem. Ver [`start`].
unsafe extern "system" fn compiler_crashed(
    info: *mut windows_sys::Win32::System::Diagnostics::Debug::EXCEPTION_POINTERS,
) -> i32 {
    use windows_sys::Win32::System::Threading::{SetEvent, Sleep};
    const ACCESS_VIOLATION: i32 = 0xc000_0005_u32 as i32;
    const CONTINUE_SEARCH: i32 = 0;
    // SAFETY: o sistema passa um registro vivo.
    let record = unsafe { &*(*info).ExceptionRecord };
    if record.ExceptionCode != ACCESS_VIOLATION || record.NumberParameters < 2 || record.ExceptionInformation[1] >= 0x10000 {
        return CONTINUE_SEARCH;
    }
    if !COMPILING.try_with(|c| c.get()).unwrap_or(false) {
        return CONTINUE_SEARCH;
    }
    let slot = WORKER_SLOT.try_with(|s| s.get()).unwrap_or(usize::MAX);
    if slot >= MAX_SLOTS {
        return CONTINUE_SEARCH;
    }
    // SAFETY: o sistema passa um contexto vivo.
    let rip = unsafe { (*(*info).ContextRecord).Rip };
    let ours = (IMAGE_START.load(Ordering::Relaxed)..IMAGE_END.load(Ordering::Relaxed)).contains(&(rip as usize));
    if ours {
        return CONTINUE_SEARCH;
    }
    let event = CRASH_EVENT.load(Ordering::Acquire);
    if event == 0 {
        return CONTINUE_SEARCH;
    }
    let _ = COMPILING.try_with(|c| c.set(false));
    FAULT_ADDR[slot].store(record.ExceptionInformation[1] as u64, Ordering::Relaxed);
    FAULT_RIP[slot].store(rip, Ordering::Relaxed);
    CRASHED[slot].store(true, Ordering::Release);
    // SAFETY: o evento vive tanto quanto o processo.
    unsafe { SetEvent(event as windows_sys::Win32::Foundation::HANDLE) };
    loop {
        // SAFETY: uma espera simples.
        unsafe { Sleep(u32::MAX - 1) };
    }
}

/// A thread que cuida das threads debaixo das quais o compilador caiu.
fn watch() {
    use windows_sys::Win32::System::Threading::{INFINITE, WaitForSingleObject};
    // (O evento é guardado logo depois de esta thread nascer.)
    let event = loop {
        let event = CRASH_EVENT.load(Ordering::Acquire);
        if event != 0 {
            break event;
        }
        std::thread::sleep(std::time::Duration::from_millis(10));
    };
    loop {
        // SAFETY: o evento vive tanto quanto o processo.
        unsafe { WaitForSingleObject(event as windows_sys::Win32::Foundation::HANDLE, INFINITE) };
        for slot in 0..MAX_SLOTS {
            if CRASHED[slot].swap(false, Ordering::AcqRel) {
                lost(slot);
            }
        }
    }
}

/// A thread do lugar `slot` se foi com o pipeline que montava.
fn lost(slot: usize) {
    let job = {
        let mut jobs = ACTIVE_JOBS.lock().unwrap_or_else(|e| e.into_inner());
        jobs.get_mut(slot).and_then(Option::take)
    };
    let Some((p, screens_only, asked_only)) = job else {
        return;
    };
    let caught = CAUGHT.fetch_add(1, Ordering::Relaxed) + 1;
    tracing::error!(
        key = p.key,
        shaders = ?p.shaders,
        rip = format_args!("{:#x}", FAULT_RIP[slot].load(Ordering::Relaxed)),
        address = format_args!("{:#x}", FAULT_ADDR[slot].load(Ordering::Relaxed)),
        caught,
        "the driver's compiler crashed making a pipeline: it is left out, the worker is replaced (DONNIE_COMPILER_GUARD)"
    );
    let known = bad_keys(|keys| !keys.insert(p.key.clone()));
    if !known && let Some(dir) = super::super::library::folder() {
        use std::io::Write;
        let file = std::fs::OpenOptions::new().create(true).append(true).open(dir.join(WARM_BAD_FILE));
        if let Ok(mut f) = file {
            let fingerprint = super::super::known::fingerprint();
            let _ = writeln!(f, "{} fp={fingerprint} ended the driver's compiler in a run: {:?}", p.key, p.shaders);
        }
    }
    super::lost_worker(&p, screens_only, asked_only);
}

/// O arquivo das chaves dos pipelines que derrubaram o compilador (o mesmo do
/// `donnie warm`).
const WARM_BAD_FILE: &str = "warm-bad.txt";

/// As chaves dos pipelines em que o compilador caiu numa partida com a mesma
/// impressão digital, carregadas no primeiro uso. `DONNIE_WARM_BAD=0`: o
/// arquivo não é lido.
static BAD_KEYS: Mutex<Option<HashSet<String>>> = Mutex::new(None);

fn bad_keys<R>(f: impl FnOnce(&mut HashSet<String>) -> R) -> R {
    let mut keys = BAD_KEYS.lock().unwrap_or_else(|e| e.into_inner());
    let keys = keys.get_or_insert_with(|| {
        if std::env::var_os("DONNIE_WARM_BAD").is_some_and(|v| v == "0") {
            return HashSet::new();
        }
        let listed = super::super::library::folder()
            .and_then(|d| std::fs::read_to_string(d.join(WARM_BAD_FILE)).ok())
            .unwrap_or_default();
        if listed.is_empty() {
            return HashSet::new();
        }
        listed_for(&listed, &super::super::known::fingerprint())
    });
    f(keys)
}

/// As chaves de `text` gravadas com a impressão digital `fingerprint`
/// (`<chave> fp=<impressão> <por quê>`). As linhas do `donnie warm` levam outra
/// impressão (com o caminho do programa e a placa) e as antigas, nenhuma: essas
/// são do warm, onde um processo filho que estourou o tempo também entra, e
/// durante o jogo continuam sendo montadas como antes.
fn listed_for(text: &str, fingerprint: &str) -> HashSet<String> {
    let hex = |word: &str, len| word.len() == len && word.bytes().all(|b| b.is_ascii_hexdigit());
    text.lines()
        .filter_map(|line| {
            let mut words = line.split_whitespace();
            let key = words.next()?;
            let fp = words.next()?.strip_prefix("fp=")?;
            (hex(key, 32) && fp.eq_ignore_ascii_case(fingerprint)).then(|| key.to_owned())
        })
        .collect()
}

/// Se o compilador já caiu em `key` numa partida como esta.
pub(super) fn is_bad_key(key: &str) -> bool {
    on() && bad_keys(|keys| keys.contains(key))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_lines_of_this_fingerprint_count() {
        let (a, b, c) = ("a".repeat(32), "b".repeat(32), "c".repeat(32));
        let text = format!(
            "# comment\n{a} fp=0123456789abcdef ended the driver's compiler\n{b} fp=fedcba9876543210 timed out\n{c} timed out\nnotakey fp=0123456789abcdef x\n"
        );
        assert_eq!(listed_for(&text, "0123456789ABCDEF"), HashSet::from([a.clone()]));
        assert_eq!(listed_for(&text, "fedcba9876543210"), HashSet::from([b]));
        assert!(listed_for(&text, "1111111111111111").is_empty());
    }
}
