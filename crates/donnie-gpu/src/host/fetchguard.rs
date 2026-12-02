//! Com a busca do relay na fila de cópia (`relay_copy`, `DONNIE_RELAY_COPY=1`): a busca
//! nunca roda ao lado de trabalho da fila de desenho que escreve as cópias que ela lê.
//!
//! A busca na fila de cópia das peças de um voo que pousou rodava ao lado das submissões
//! mandadas depois dele, que podem escrever as mesmas cópias no cartão (escritas UAV dos
//! seus shaders, os envios de bytes do título da lista de sincronia). O D3D12 só deixa uma
//! fila escrever um buffer enquanto outra o lê quando as duas não tocam os mesmos bytes;
//! aqui tocavam. Nas placas RDNA2 a fila de desenho e a fila de cópia de alta prioridade
//! nos mesmos bytes é o único acesso entre filas que o relay acrescenta, e o jaxe viu o
//! cartão ser reiniciado com o relay ligado e nunca sem ele (issue #376); o teste dele
//! pegou a busca no meio do voo seguinte 12 vezes em 12.
//!
//! Duas regras fazem os acessos nunca se sobreporem:
//!
//! - uma cópia é contada desde o `Host::card_record` da submissão que a escreve (antes que
//!   qualquer coisa dela vá para a fila de desenho), com o valor da cerca principal que a
//!   submissão sinaliza no fim, até o plano dela ser largado (depois que rodou). Uma busca de
//!   cópias que uma submissão contada escreve espera na própria fila de cópia (no cartão, não
//!   na CPU) que a cerca principal chegue ao valor da última delas;
//! - uma busca que vai à fila de cópia nomeia aqui as suas cópias antes de ser mandada, e uma
//!   submissão contada enquanto ela está a caminho faz a fila de desenho esperar por ela (no
//!   cartão) antes da sua primeira lista.
//!
//! As duas usam a mesma trava: uma submissão é contada antes de a busca olhar, ou espera
//! pela busca. Não há ciclo: a busca só espera submissões contadas antes de ser nomeada, que
//! nunca esperam por ela, e as contagens seguem a ordem dos valores da cerca (o `sender`
//! conta e manda as publicadas na ordem; as outras esperam as publicadas e levam valores
//! maiores). Depois de contada, uma submissão vai à fila sem esperar a thread que pousa os
//! voos, então a espera da busca acaba.
//!
//! Diferente do jaxe, a busca nunca vai para a fila de desenho: com `DONNIE_SUBMIT_SPLIT`
//! (ligado pelo `donnie play`) uma busca ali tomaria por mandados voos só publicados. Ela
//! espera na fila de cópia pelos que escrevem as suas cópias.
//!
//! Adaptado de eikkapine/jaxe a60ac13 (`jaxe-gpu/src/host/fetchguard.rs`), GPL-3.0.
//! Desligada por padrão na beta 1 (mexe no caminho de envio e não foi testada numa placa): `DONNIE_FETCH_GUARD=1` liga.

use std::collections::HashMap;
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};
use std::sync::{Mutex, OnceLock};

use windows::Win32::Graphics::Direct3D12::{ID3D12CommandQueue, ID3D12Fence};

/// Se a guarda está ligada (`DONNIE_FETCH_GUARD=1`: sim; desligada por padrão). Só vale com o relay e a busca na
/// fila de cópia.
pub(super) fn on() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| std::env::var_os("DONNIE_FETCH_GUARD").is_some_and(|v| v == "1"))
}

#[derive(Default)]
struct Guard {
    /// Por cópia ([`crate::shadow::Shadow::id`]): os valores da cerca principal das
    /// submissões ainda não largadas que a escrevem no cartão.
    writers: HashMap<u64, Vec<u64>>,
    /// As cópias da busca na fila de cópia, em ordem, a cerca que ela sinaliza e o valor.
    fetching: Vec<u64>,
    fence: Option<ID3D12Fence>,
    value: u64,
    /// O valor da cerca principal que essa busca espera (0: nenhum): as submissões até ele
    /// não esperam por ela.
    covered: u64,
}

// SAFETY: objetos D3D12 de uso livre entre threads, debaixo da trava.
unsafe impl Send for Guard {}

static GUARD: Mutex<Option<Guard>> = Mutex::new(None);

/// Desde a última linha de quadros: buscas na fila de cópia, das quais as que esperaram
/// submissões no ar que escrevem as suas cópias, e esperas da fila de desenho por uma busca.
pub(super) static STATS: [AtomicU64; 3] = [const { AtomicU64::new(0) }; 3];

/// As cópias que uma submissão escreve no cartão e o valor da cerca principal que ela
/// sinaliza no fim, contadas até ela ser largada.
pub(super) struct Writes {
    copies: Vec<u64>,
    fence: u64,
}

impl Drop for Writes {
    fn drop(&mut self) {
        let mut guard = GUARD.lock().unwrap_or_else(|e| e.into_inner());
        let Some(guard) = guard.as_mut() else {
            return;
        };
        for id in &self.copies {
            if let Some(fences) = guard.writers.get_mut(id) {
                if let Some(at) = fences.iter().position(|&f| f == self.fence) {
                    fences.swap_remove(at);
                }
                if fences.is_empty() {
                    guard.writers.remove(id);
                }
            }
        }
    }
}

/// Uma submissão que sinaliza `fence` vai escrever `copies` no cartão: contada, e se uma
/// busca na fila de cópia está lendo uma delas sem esperar por esta submissão, `drawing`
/// espera por ela antes de qualquer coisa mandada depois desta chamada.
pub(super) fn writing(drawing: &ID3D12CommandQueue, fence: u64, mut copies: Vec<u64>) -> Writes {
    copies.sort_unstable();
    copies.dedup();
    let mut guard = GUARD.lock().unwrap_or_else(|e| e.into_inner());
    let guard = guard.get_or_insert_with(Guard::default);
    for id in &copies {
        guard.writers.entry(*id).or_default().push(fence);
    }
    if let Some(fetch) = &guard.fence
        && fence > guard.covered
        && copies.iter().any(|id| guard.fetching.binary_search(id).is_ok())
    {
        // SAFETY: uma fila e uma cerca vivas; o valor é sinalizado depois da busca, que não
        // espera por esta submissão.
        if unsafe { drawing.Wait(fetch, guard.value) }.is_ok() {
            STATS[2].fetch_add(1, Relaxed);
        } else {
            super::fail(format_args!("the drawing queue could not wait for a fetch on the copy queue (DONNIE_FETCH_GUARD)"));
        }
    }
    Writes { copies, fence }
}

/// Uma busca de `copies` (cada uma pode vir várias vezes) que vai à fila de cópia e
/// sinaliza `value` em `fence`: nomeada aqui. Devolve o valor da cerca principal que a fila
/// de cópia deve esperar antes dela (o da última submissão contada que escreve uma delas),
/// se houver.
pub(super) fn fetching(copies: impl Iterator<Item = u64>, fence: &ID3D12Fence, value: u64) -> Option<u64> {
    let mut copies: Vec<u64> = copies.collect();
    copies.sort_unstable();
    copies.dedup();
    let mut guard = GUARD.lock().unwrap_or_else(|e| e.into_inner());
    let guard = guard.get_or_insert_with(Guard::default);
    let latest = copies.iter().filter_map(|id| guard.writers.get(id)).flatten().copied().max();
    guard.fetching = copies;
    guard.fence = Some(fence.clone());
    guard.value = value;
    guard.covered = latest.unwrap_or(0);
    STATS[0].fetch_add(1, Relaxed);
    latest
}

/// A busca que sinaliza `value` rodou.
pub(super) fn fetched(value: u64) {
    let mut guard = GUARD.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(guard) = guard.as_mut()
        && guard.value == value
    {
        guard.fetching.clear();
        guard.fence = None;
        guard.covered = 0;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use windows::Win32::Graphics::Direct3D12::D3D12_FENCE_FLAG_NONE;

    /// As contagens vêm e vão com as submissões; uma busca espera a última que escreve as
    /// suas cópias; uma submissão contada depois de a busca ser nomeada espera por ela, uma
    /// que a busca espera não.
    #[test]
    fn a_fetch_waits_for_writers_and_later_writers_wait_for_it() {
        let Some(host) = super::super::host() else {
            return;
        };
        // SAFETY: criação simples de objetos.
        let fence: ID3D12Fence = unsafe { host.device.CreateFence(0, D3D12_FENCE_FLAG_NONE) }.unwrap();
        // (Ids que nenhuma cópia tem: as contagens são do teste.)
        let (a, b) = (u64::MAX - 7, u64::MAX - 8);
        let first = writing(&host.queue, 10, vec![a]);
        let second = writing(&host.queue, 11, vec![a, a]);
        assert_eq!(fetching([b].into_iter(), &fence, 1), None, "nothing writes b");
        fetched(1);
        assert_eq!(fetching([a, b].into_iter(), &fence, 2), Some(11), "the latest writer of a");
        // O valor é sinalizado antes: outros testes usam a fila, ela não pode ficar parada.
        // SAFETY: uma cerca viva.
        unsafe { fence.Signal(2) }.unwrap();
        let waits = STATS[2].load(Relaxed);
        let covered = writing(&host.queue, 11, vec![a]);
        assert_eq!(STATS[2].load(Relaxed), waits, "the fetch waits for this one");
        let later = writing(&host.queue, 12, vec![b]);
        assert!(STATS[2].load(Relaxed) > waits, "the drawing queue waits for the fetch");
        fetched(2);
        assert!(GUARD.lock().unwrap().as_ref().unwrap().fence.is_none());
        drop((first, second, covered, later));
        let guard = GUARD.lock().unwrap();
        let writers = &guard.as_ref().unwrap().writers;
        assert!(!writers.contains_key(&a) && !writers.contains_key(&b));
    }
}
