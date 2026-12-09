# Donnie Alpha

O terceiro pacote do Donnie para o Launcher do Rafa, ao lado do Donnie beta (a raiz deste repositório) e do Donnie
AMD ([amd/](../amd/)), que continuam iguais. A base é o **larp v1.3.0** (LarpCity, GPL-3.0-or-later), com as correções
que os dados do painel do launcher pediram e o visual do Donnie. Sai para NVIDIA e para AMD.

> **Estado:** compila no check de Windows (`cargo check --target x86_64-pc-windows-msvc`), e os patches aplicam e
> dão exatamente a árvore conferida. **Ainda não foi testado em jogo**: a primeira versão é para quem quiser testar.

## Base fixada

`upstream.json` fixa, por GPU, o commit exato do upstream e o pacote FULL que saiu dele, os dois conferidos por SHA-256:

| GPU | Branch | Commit | Pacote FULL |
|---|---|---|---|
| NVIDIA | `release/v1.3.0` | `f2d29fea48a9` | `larp-v1.3.0-windows-nvidia-FULL.zip` (174 shaders) |
| AMD | `release/amd-v1.3.0` | `5abf5e339654` | `larp-v1.3.0-amd-windows-amd-FULL.zip` (176 shaders) |

O código vem do upstream (github.com/larpcity/larp). Se ele não responder, vem do backup completo do repositório que o
launcher guarda (`larp-repositorio.bundle`, release `larp-v1.3.0`). Os pacotes FULL vêm dos backups do launcher, e o
upstream fica como segunda fonte.

## O que muda em relação ao larp v1.3.0

Os patches ficam em `patches/<gpu>/` (`.patch.txt`, pela política de arquivos do repositório), um commit cada, aplicados com `git am` em ordem. Cada mudança de comportamento
tem a sua chave e vem ligada por padrão, menos a nº 1, desligada desde a 1.0.1 (ver abaixo).

| # | Mudança | Por quê (painel do launcher, 7 dias) | Chave para desligar |
|---|---|---|---|
| 1 | Memória em streaming: categorias pequenas (até 32 MiB) mantêm o orçamento, e o jogo pausado pode passar de um orçamento baixo em até 384 MiB (do larp-amd do iceboerg00, 730235c) | `larp.exe+0x2279daa`, a queda mais comum (241): em todos os logs vistos o orçamento tinha sido baixado para 1500–2000 MB, as categorias pequenas encolhiam para 0,4–6 MB, e havia dezenas de milhões de recusas por minuto | **desligada desde a 1.0.1**; para ligar: `DONNIE_ALPHA_STREAM_SMALL=1`, `DONNIE_ALPHA_PAUSE_LOAN=1` |
| 2 | AMD: no máximo 8 compiladores de pipeline por padrão, também com o jogo no menu (só NVIDIA: a base AMD já tem) | quedas no compilador do driver AMD com muitas pipelines ao mesmo tempo | `DONNIE_ALPHA_AMD_WORKERS=0`; `LARP_PRELOAD_THREADS` continua mandando |
| 3 | Proteção (SEH) em volta do `Create*PipelineState` do driver: uma pipeline que derruba o compilador é recusada, e o jogo segue (iceboerg00, fdfe2bd) | `amdxc64.dll+0x861b9f` (52 quedas) | `LARP_COMPILER_GUARD=0` |
| 4 | Orçamento de posicionamento reservado de forma atômica (iceboerg00, b53f699e) | duas threads podiam passar do orçamento ao mesmo tempo | — (correção pura) |
| 5 | Mapas e desmapas de tiles na fila gráfica depois das cópias já enviadas (iceboerg00, be97eb58) | corrida que a camada de debug do D3D12 aponta antes de falhas de página (issue 698) | `LARP_TILES_AFTER_COPIES=0` |
| 6 | Na partida, para com o motivo quando faltam DLLs do próprio jogo ao lado do executável | `larp.exe+0x2237178` (177 quedas): todos os logs com dezenas de imports faltando e título `00000000`, uma cópia do jogo incompleta | `DONNIE_ALPHA_ALLOW_MISSING=1` |
| 7 | Visual do Donnie no menu F10 (painel ameixa, faixa rosa e laranja, título "DONNIE ALPHA"), na janela, no log e no terminal; abre pelo Launcher do Rafa (`LAUNCHERDORAFA_DONNIE=1`, ou `DONNIE_DEV=1`) | identidade do Donnie; erros do Alpha separados dos do larp no painel | — |

### 1.0.1: a nº 1 volta ao comportamento do larp

No primeiro dia da 1.0.0, o painel do launcher mostrou o Alpha pior que o larp v1.3.0, e a diferença ficou nas placas
de 8 GB (RX 6600: 53% das partidas caíram, contra 16% no larp; RX 7600: 37% contra 17%; RTX 3050/3060: 33% contra
14–16%), enquanto as placas grandes foram bem (RX 9070 XT: 0 de 5). A nº 1 é a única mudança que só age com o
orçamento de streaming baixado, o que o larp faz sozinho em placas com menos de 10 GiB. Por isso a 1.0.1 desliga só
ela (uma mudança por versão) e o resto fica igual, para o painel dizer se era ela.

Ficaram de fora por já estarem no larp v1.3.0: o slot da estrutura de RT, o `give_back`, os saves e a reserva abaixo
de 4 GiB. O "device removed" (`0x887A0005`) nas AMD ainda não tem correção: precisa de teste em jogo.

## Montar o pacote (Windows)

Precisa de Git, Python 3.12+, Rust 1.98.1, Visual Studio C++ e Windows SDK. As três pastas ficam fora deste repositório.

```powershell
python -m unittest discover -s alpha/tests -v
python alpha/build.py --gpu nvidia --workspace C:/b/ws --dependencies C:/b/deps --output C:/b/out
python alpha/build.py --gpu amd    --workspace C:/b/ws --dependencies C:/b/deps --output C:/b/out
```

O script baixa e confere o FULL, busca o commit fixado, aplica a série e compila com
`LARP_BUILD=<versão>-<gpu> cargo build --release --locked -p larp`. Os shaders compilados (com as variantes de heap, que
o build não gera) vêm do FULL byte a byte, porque a série não mexe em shaders. Sai
`donnie-alpha-<versão>-windows-<gpu>.zip`, com o `.sha256` ao lado:

- `bin/donnie-alpha.exe`, e ao lado dele o que o FULL traz: D3D12 Agility, DLSS, FSR, runtime do Visual C++ e
  `shader-replace/`.
- Ficam de fora os atalhos `.cmd`/`.bat`/`.ps1` do larp e o `options.ini`, que abrem o `larp.exe` pelo nome. O launcher
  abre o `donnie-alpha.exe` com as próprias configurações.
- `source/larp/`: o código completo, já com os patches (GPL-3.0, com `LICENSE` e `Cargo.lock`). `source/donnie-alpha/`:
  este script, os pins e os patches.
- `DONNIE-ALPHA.json`: commits, SHA-256 de cada patch, do FULL e do exe.

O workflow "Donnie Alpha: versão" faz o mesmo para as duas GPUs. Ele só publica a release `donniealpha-v<versão>`
quando a opção `publicar` é marcada.

## Atualizar a série

Num clone do larp: faça checkout de `f2d29fea` (NVIDIA) ou `5abf5e33` (AMD), aplique `git am alpha/patches/<gpu>/*`,
faça o commit da mudança e exporte com
`git format-patch --no-signature --zero-commit <commit-base>..HEAD -o alpha/patches/<gpu>`. Depois troque a extensão para `.patch.txt` (a política de arquivos do repositório) e suba `version.txt`.
