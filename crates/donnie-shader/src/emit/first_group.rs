//! O número do primeiro grupo de um programa de compute, para um dispatch que o host roda em
//! partes (`DONNIE_SPLIT_DISPATCH`; ligado por padrão nas placas de ondas de 32 lanes).
//!
//! O console roda qualquer número de grupos em x num dispatch; o D3D12 roda no máximo 65.535.
//! As listas de tiles do título são dispatches de um grupo por tile 8x4, 115.200 a 2560x1440 e
//! 259.200 a 3840x2160: num quadro capturado uma lista pediu 67.440, e cortada em 65.535 perdia
//! seus últimos 1.905 tiles, os de baixo da imagem (`donnie-gpu`, `indirect::widest`). Para não
//! perdê-los o host mandava até 2^20 grupos num dispatch indireto também nas NVIDIA, fora da
//! especificação do D3D12; os relatórios de "device removed" (0x887A0006) vêm só de placas de 32
//! lanes. Com o interruptor ligado o host roda esse dispatch em partes de até 65.535 grupos e
//! diz ao programa de cada parte o número do seu primeiro grupo numa palavra de user data do
//! tipo [`USER_GROUP_BASE`]; o programa soma a palavra ao número do grupo que lê em x. Fora de um
//! dispatch em partes a palavra é 0. Nenhum grupo se perde e nada sai da especificação.
//!
//! Só os programas de compute que leem o número do grupo apenas em x: as listas do título são
//! de uma dimensão. Não os de tabela de user data derramada (os do construtor de estruturas,
//! contados em threads: `lower::counted_in_threads`). Nem um programa cuja assinatura raiz no
//! host não tem lugar para mais uma palavra: traduzido com ela, é traduzido de novo sem ela e
//! fica com o corte do host ([`take_no_room`] avisa o host, que registra).
//!
//! Portado de Whiplash-NVIDIA (`crates/victory-shader/src/emit/first_group.rs`, GPL-3.0); lá
//! desligado por padrão (`VICTORY_SPLIT_DISPATCH=1`) e ligado pelo `play.rs` deles.

use std::cell::Cell;

use super::UserData;
use super::lower::{Lowered, Parts};
use crate::ShaderError;
use crate::io::Input;
use crate::native::{HwStage, RootType, StageIo};

/// Código `RootType::Other` de uma palavra de user data que o host preenche: o número do
/// primeiro grupo em x da parte do dispatch que roda (0 num dispatch rodado inteiro). Pedida
/// pelos programas que [`takes_base`] escolhe enquanto [`split_dispatch`] está ligado.
pub const USER_GROUP_BASE: u32 = 0x107;

/// As palavras de uma assinatura raiz do host.
const ROOT_DWORDS: u32 = 64;

thread_local! {
    /// [`split_dispatch`] para os testes de uma thread.
    static FOR_TESTS: Cell<Option<bool>> = const { Cell::new(None) };
    /// Se o programa traduzido nesta thread pode pedir a palavra: não enquanto é traduzido de
    /// novo por falta de lugar ([`lower`]).
    static ROOM: Cell<bool> = const { Cell::new(true) };
    /// Se um programa traduzido nesta thread desde [`take_no_room`] ficou sem a palavra por
    /// falta de lugar.
    static NO_ROOM: Cell<bool> = const { Cell::new(false) };
}

/// `DONNIE_SPLIT_DISPATCH`: os programas de compute que leem o número do grupo só em x somam o
/// primeiro grupo da sua parte ([`USER_GROUP_BASE`]), e o host roda um dispatch de mais de
/// 65.535 grupos em x em partes. Por padrão ligado só nas placas de ondas de 32 lanes (NVIDIA,
/// Intel: `set_host_max_wave`), onde o host não manda mais que 65.535 grupos; numa AMD o host
/// manda o dispatch inteiro, como o console, e nada muda. `=1` liga em qualquer placa, `=0`
/// desliga (o host volta a cortar em 65.535, ou a mandar inteiro com `DONNIE_INDIRECT_WIDE=1`).
/// Faz parte da tradução: o cache de shaders tem o interruptor na chave (`KEYED`) e a largura de
/// onda do host (`host_settings`).
pub fn split_dispatch() -> bool {
    #[cfg(test)]
    if let Some(on) = FOR_TESTS.with(Cell::get) {
        return on;
    }
    static ASKED: std::sync::OnceLock<Option<bool>> = std::sync::OnceLock::new();
    let asked = *ASKED.get_or_init(|| match std::env::var("DONNIE_SPLIT_DISPATCH").as_deref().map(str::trim) {
        Ok("0") => Some(false),
        Ok("1") => Some(true),
        _ => None,
    });
    asked.unwrap_or_else(|| super::lower::host_max_wave() == 32)
}

/// Define [`split_dispatch`] para os testes desta thread (`None`: como o ambiente disser).
#[cfg(test)]
pub(super) fn set_for_tests(on: Option<bool>) {
    FOR_TESTS.with(|c| c.set(on));
}

/// Se o programa de `parts` soma [`USER_GROUP_BASE`] ao número do grupo que lê em x.
pub(super) fn takes_base(parts: &Parts) -> bool {
    let reads = |c| parts.io.inputs.iter().any(|i| i.1 == Input::GroupId(c));
    split_dispatch()
        && ROOM.with(Cell::get)
        && parts.native.stage == HwStage::Cs
        && matches!(parts.native.io, StageIo::Cs(_))
        && reads(0)
        && !reads(1)
        && !reads(2)
        && !crate::spill::is_spilled(parts.native)
}

/// O máximo de palavras que a assinatura raiz do host toma para um programa de `user_data` e
/// `views` views raiz: o user data, arredondado para 4 palavras como o host o declara
/// (`HostShader::user_data_dwords`), e 2 por view raiz (1 onde o host a faz tabela de uma view).
fn root_dwords(user_data: &[UserData], views: usize) -> u32 {
    let user = user_data.iter().map(|u| u.index + 1).max().unwrap_or(0).next_multiple_of(4);
    user + 2 * views as u32
}

/// `lower::lower_counted`, com o primeiro grupo do programa onde ele o pede e a assinatura raiz
/// tem lugar para ele; senão traduzido de novo sem ele.
pub(super) fn lower(parts: &Parts, counted: bool) -> Result<Lowered, ShaderError> {
    let l = super::lower::lower_counted(parts, counted)?;
    let took = l.user_data.iter().any(|u| u.root == RootType::Other(USER_GROUP_BASE));
    let views = l.root_cbvs.len() + l.root_srvs.len() + l.root_uavs.len();
    if !took || root_dwords(&l.user_data, views) <= ROOT_DWORDS {
        return Ok(l);
    }
    NO_ROOM.with(|c| c.set(true));
    ROOM.with(|c| c.set(false));
    let again = super::lower::lower_counted(parts, counted);
    ROOM.with(|c| c.set(true));
    again
}

/// Se um programa traduzido nesta thread desde a última chamada ficou sem o primeiro grupo por
/// falta de lugar na assinatura raiz: seus dispatches de mais de 65.535 grupos em x são
/// cortados, como sem o interruptor. A chamada limpa.
pub fn take_no_room() -> bool {
    NO_ROOM.with(|c| c.replace(false))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// O lugar que `user` palavras de user data e `views` views raiz tomam.
    fn room(user: u32, views: usize) -> u32 {
        let user: Vec<UserData> = (0..user).map(|index| UserData { index, slot: 0, root: RootType::Constants, dword: index }).collect();
        root_dwords(&user, views)
    }

    /// O lugar é contado como o host monta a assinatura raiz: user data de 4 em 4, duas
    /// palavras por view raiz.
    #[test]
    fn the_root_signature_is_counted_as_the_host_makes_it() {
        assert_eq!(room(0, 0), 0);
        assert_eq!(room(5, 0), 8);
        assert_eq!(room(8, 3), 14);
        assert!(room(61, 0) <= ROOT_DWORDS);
        assert!(room(57, 4) > ROOT_DWORDS);
    }

    /// A escolha dos testes fica na thread deles.
    #[test]
    fn the_switch_is_set_by_its_tests_alone() {
        set_for_tests(Some(true));
        assert!(split_dispatch());
        set_for_tests(Some(false));
        assert!(!split_dispatch());
        set_for_tests(None);
        assert!(!take_no_room());
    }
}
