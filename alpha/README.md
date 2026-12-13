# Donnie Alpha

O terceiro pacote do Donnie para o Launcher do Rafa, ao lado do Donnie beta (a raiz deste repositório) e do Donnie
AMD ([amd/](../amd/)), que continuam iguais. **Desde a 2.0.0 a base é o VODKA v0.7.0** (skuza, GPL-3.0; um fork do larp,
LarpCity), o port com mais FPS no painel do launcher, com as correções do larp e do Clancy que o VODKA ainda não tinha,
as do próprio Alpha e o visual do Donnie. Uma série de patches só; os pacotes NVIDIA e AMD mudam só no nome.

> **Estado:** a série aplica com `git am` no commit fixado e a árvore passa no
> `cargo check --target x86_64-pc-windows-msvc --workspace --all-targets` sem nenhum aviso. **Nada foi testado em
> jogo**: quem diz se ficou melhor é o painel do launcher.

## Base fixada

`upstream.json` fixa o commit exato do VODKA e o pacote de release que saiu dele, os dois conferidos por SHA-256:

| Tag | Commit | Pacote |
|---|---|---|
| `v0.7.0` | `ad61e45734ef` | `vodka-windows.zip` (95 shaders em `shader-replace/`) |

O código vem de github.com/skuza-oss/vodka. Se ele não responder, vem do zip de código que o launcher guarda (release
`vodka-v0.7.0` do Launcher do Rafa), que vira um commit só antes da série. O pacote vem do backup do launcher ou da
release do VODKA.

**Requisito novo:** o VODKA compila para `x86-64-v3`, então o Donnie Alpha 2.0 precisa de processador com **AVX2**
(Intel Haswell/2013 ou mais novo, AMD Ryzen/Excavator ou mais novo). É o mesmo requisito do VODKA.

## 2.0.0: o VODKA como base

Por que o VODKA: no painel (30 dias), o VODKA v0.7.0 tem a maior média de FPS (25,9, contra 21,7 do larp) e o 1% mais
lento mais alto (21,7). Ele já faz, do seu jeito, várias mudanças do Alpha 1.x: não precisa do empréstimo da 1.2.0,
porque mantém o pool total do jogo e baixa só as categorias (a `+0x2279daa` não aparece em nenhum relatório do VODKA);
já limita os compiladores na AMD (nº 2 antiga), reserva o orçamento de posicionamento de forma atômica (nº 4), põe os
tiles depois das cópias (nº 5), troca o `clzero` (nº 7), pausa a compilação com pouca memória (nº 10) e encerra o jogo
num `WM_CLOSE` (metade da nº 9).

O que a série põe em cima, na ordem em que aplica:

| # | Mudança | De onde | Por quê | Padrão e chave |
|---|---|---|---|---|
| 1 | As flags de modo do tradutor de shaders voltam ao valor anterior mesmo depois de um panic; um shader que dá panic fica marcado como "não traduz", em vez de cada pipeline tentar de novo | larp, pull request 1586 (cf0996a2) | `0xC0000409` (a queda mais comum do VODKA, 84 relatórios) e shaders errados depois de um panic | correção pura |
| 2 | Uma linha de console que não dá para escrever (pipe do launcher fechado ou cheio) é descartada, em vez de virar panic | larp, 2755 (e59310e2) | `0xC0000409` quando o launcher fecha ou entope a saída | correção pura |
| 3 | O panic escreve primeiro o `crashes.log` e só depois o stderr, ignorando falha | larp, 6110 (08ecc819) | o relatório de queda se perdia com a saída presa | correção pura |
| 4 | Views de raiz sem endereço e tabelas de heap vazias leem um buffer de zeros, em vez de ficarem sem nada; views de vértice e índice cortadas ao que a cópia tem; um índice sem bytes descarta o desenho | larp, lysergia25, pull request 6324 (c0c3d19b) | falhas de página na GPU (TDR, "device removed") | correção pura |
| 5 | A memória de GPU de um heap liberado só é solta depois de largar a trava que a guarda | larp, Yahia Kemari, 6276 (134918fa) | travadas e esperas longas na liberação | correção pura |
| 6 | Uma cópia para um sub-recurso além do fim da textura falha fechada, sem gravar `CopyTextureRegion` | larp, Juliano Laranjeira, 2259 (2447376c) | falha de página na GPU | correção pura |
| 7 | A leitura adiada dos retângulos copia sob a trava das peças, e só se a peça ainda é a mesma; o pager solta as peças antes de devolver o bloco | larp, ExzoTikStyle, 6285 (aef59fad) | lixo ou falha de página quando uma peça era liberada no meio | correção pura |
| 8 | A guarda contra estruturas de RT não construídas ganha a chave do Alpha | Clancy 00aa1ce (já no VODKA como `LARP_DROP_UNBUILT_RT`) | "device removed" em RT nas AMD | só AMD por padrão; `DONNIE_ALPHA_SKIP_UNBUILT_RT=1` liga em toda placa, `=0` desliga |
| 9 | Quando a placa é removida, o log diz o contexto da remoção e espera 5 s antes do `abort()` | larp, lysergia25 (bf2956e3) | o relatório de queda dizia só `0xC0000409`, sem o motivo | ligada |
| 10 | Na partida, para com o motivo quando faltam DLLs do próprio jogo ao lado do executável (antiga nº 6) | Alpha | `+0x2237178`: cópia do jogo incompleta (73 relatórios do VODKA) | ligada; `DONNIE_ALPHA_ALLOW_MISSING=1` |
| 11 | A guarda do compilador AMD (`LARP_COMPILER_GUARD`) também pega escritas inválidas dentro do `amdxc64.dll`, não só leituras perto de 0 | Alpha (antiga nº 3) | `amdxc64.dll+0xd5aab0` e `+0xe8f875`, "write 0x2000000c" (133 relatórios do VODKA) | ligada nas AMD; `DONNIE_ALPHA_COMPILER_GUARD_WIDE=0` volta ao filtro do VODKA |
| 12 | Fim de jogo: a limpeza do fim leva no máximo 5 s e o processo acaba no máximo 15 s depois (a outra metade da antiga nº 9) | Clancy 3536414 | o processo ficava aberto sem janela, e o launcher seguia dizendo que o jogo estava aberto | correção pura |
| 13 | Visual do Donnie: menu F10 com o título "Donnie Alpha", paleta "donnie" no painel (ameixa, rosa e laranja; `LARP_OVERLAY_PALETTE` ainda escolhe outra), janela, log e terminal; abre pelo Launcher do Rafa (`LAUNCHERDORAFA_DONNIE=1`, ou `DONNIE_DEV=1`) | Alpha | identidade do Donnie; erros do Alpha separados no painel | — |

O executável é compilado como `vodka.exe` e vai no pacote como `bin/donnie-alpha.exe`. O `vodka-launcher.exe`, os
scripts e a pasta `linux/` do VODKA ficam de fora: o Launcher do Rafa abre o `donnie-alpha.exe` com as próprias
configurações. As chaves do VODKA (`LARP_*`) continuam valendo como no VODKA.

**Como julgar:** contra o VODKA v0.7.0 e o Alpha 1.2.0, nos mesmos PCs: quedas por partida (`0xC0000409`, `amdxc64`,
"device removed"), FPS médio e 1% mais lento, e a `+0x2237178` (agora deve virar uma mensagem clara antes do jogo
abrir). A nº 1 muda o tradutor, então a primeira partida refaz os shaders.

A queda "memory allocation of 4194304 bytes failed" (45 relatórios, quase todos com frame generation em RTX 5060) não
tem correção própria: os buffers de 4 MiB do frame generation são memória da GPU, e o único de CPU desse tamanho é
alocado uma vez e reaproveitado. A leitura é que o Windows ficou sem memória (commit) e esse pedido foi só o último.

## Antes da 2.0 (base larp v1.3.1-rc.4)

### 1.2.0: o conserto do larp para a `+0x2279daa`

A mudança da 1.2.0 é a nº 11 (nº 10 na série AMD): o conserto de raiz que o larp publicou em 13/12/2026 para a queda
mais comum do larp e do Alpha (larp main `1543b9a6`, pull request 2203, do Gauss999, com a correção das páginas pequenas
do Gevroska), trazido para a base v1.3.1-rc.4.

A `+0x2279daa` é o próprio jogo parando (um `int3`) quando acha que o streaming travou: com o orçamento de texturas
baixado (pelo launcher ou pelo automático das placas de menos de 10 GiB), o jogo segura a partida até chegar o que está
em volta de um ponto (uma pausa própria dele, o bit 1 de `g_sys_pause_q`), mas o pool está cheio do que ele não pode
devolver, nada novo entra e ele desiste. Agora, **só durante essa pausa**, o pedido que o orçamento baixo recusaria
aumenta o orçamento (o que precisa e mais 64 MiB), até o que o pool usa mais o espaço livre que a placa ainda tem, e
nunca acima do orçamento do próprio jogo. A cada olhada na placa esse teto só pode baixar. Acabou a pausa, o orçamento
volta ao baixo conforme o uso cai. Fora da pausa nada muda. Sem números da placa (o Windows não informa), nada é emprestado.

Ela substitui o empréstimo antigo da nº 1 (`DONNIE_ALPHA_PAUSE_LOAN`, desligado desde a 1.0.1): aquele olhava se o jogo
estava num menu ou no mapa, não a pausa em que a queda acontece, e emprestava 384 MiB fixos sem olhar a placa. A chave
antiga deixa de existir; a parte das categorias pequenas da nº 1 (`DONNIE_ALPHA_STREAM_SMALL`) continua igual.

**Ligada.** Para desligar: `DONNIE_ALPHA_STREAM_LEND=0`.

**Testado:** as duas séries aplicam com `git am` e as duas árvores passam no `cargo check --target
x86_64-pc-windows-msvc` com os testes. Os testes do larp vêm junto; aqui só rodaram os três de funções puras (o
resto precisa de Windows). **Nada foi testado em jogo.**

**Como julgar:** nas placas de 6 e 8 GB, a 1.2.0 contra a 1.1.0, nos mesmos PCs: a `+0x2279daa` por partida (deve
cair muito), as partidas de 10 minutos ou mais e o "device removed" (se subir, o empréstimo está apertando a placa:
`DONNIE_ALPHA_STREAM_LEND=0` volta atrás sem versão nova). No log, as linhas "streamed memory: the title holds the game
for the streaming around a point" mostram cada pausa em que houve empréstimo. Os shaders **não** são refeitos ao
atualizar da 1.1.0 (o tradutor não mudou).

### 1.1.0: o melhor do larp, do Clancy e do VODKA

Como foi escolhido (painel do Launcher do Rafa, 7 dias até 11/12/2026, e o código dos três, dos backups do launcher):

- **larp**: a base sobe do v1.3.0 para o v1.3.1-rc.4. Nos mesmos 181 PCs NVIDIA, o v1.3.0 caiu em 15,4% das partidas e
  o rc.4 em 10,9%, com um pouco mais de FPS (21,6 para 22,2; 1% mais lento de 17,3 para 18,1). Na AMD, nos mesmos 139
  PCs, as quedas ficaram iguais (20,9% e 23,7%) e o FPS subiu (22,6 para 24,5). O rc.4 também já traz o que o Clancy e
  o VODKA pegaram do próprio larp (a maquiagem que deixava o rosto escuro, o pool de alias de 4 GiB, as correções do
  DirectStorage e de ray tracing, o aviso das causas conhecidas no relatório de queda).
- **Clancy** (ka1qux/clancy-larp): acompanha o larp de perto e mede cada mudança. Dele vêm o orçamento de texturas pelo
  tamanho da placa, os laços de zeragem e o fim de jogo que nunca deixa o processo aberto.
- **VODKA** (skuza-oss/vodka): o de mais FPS no painel (RTX 4060: 23,4 contra 20,8 do larp; RTX 5060: 26,1 contra
  22,2), mas só NVIDIA, com versões que oscilam (de 20% a 29% de quedas entre a 0.5.2 e a 0.5.5) e commits que juntam
  dezenas de otimizações, que não dá para trazer uma a uma sem teste em jogo. Dele vem a ideia de segurar a compilação
  quando a memória do Windows acaba; e ele tem a mesma troca dos laços de zeragem do Clancy, ligada por padrão.

Uma mudança de comportamento por versão, cada uma com a sua chave. Na 1.1.0 a mudança é o orçamento de texturas (nº 8); na 1.2.0, o empréstimo na pausa do streaming (nº 11).
As outras duas novidades de comportamento (nº 7 e nº 10) vêm **desligadas** e ligam pelas opções do launcher, para o
painel medir cada uma (`/api/opcoes`) antes de virarem padrão numa versão seguinte.


**Quem atualiza do 1.0.1 refaz os shaders na primeira partida.** O cache do larp tem no nome de cada shader o hash do
código do tradutor, e o tradutor mudou entre o v1.3.0 e o v1.3.1-rc.4. Nada se perde nem quebra (o cache antigo só não
é achado), mas os primeiros dias da 1.1.0 no painel vão ter mais partidas fazendo shaders, que é quando mais cai: julgar
a versão pelas partidas longas e pela comparação nos mesmos PCs, não pela taxa dos primeiros dias.

### O que muda em relação ao larp da base

Os patches ficam em `patches/<gpu>/` (`.patch.txt`, pela política de arquivos do repositório), um commit cada, aplicados
com `git am` em ordem. A numeração abaixo é a da série NVIDIA; a AMD não tem a nº 2 (a base AMD já faz).

| # | Mudança | Por quê | Padrão e chave |
|---|---|---|---|
| 1 | Memória em streaming: categorias pequenas (até 32 MiB) mantêm o orçamento (do larp-amd do iceboerg00, 730235c). O empréstimo no menu pausado que vinha junto saiu na 1.2.0: a nº 11 o substitui | `+0x2279daa`, a queda mais comum | **desligada desde a 1.0.1**; para ligar: `DONNIE_ALPHA_STREAM_SMALL=1` |
| 2 | AMD: no máximo 8 compiladores de pipeline por padrão, também com o jogo no menu (só na série NVIDIA) | quedas no compilador do driver AMD com muitas pipelines ao mesmo tempo | ligada; `DONNIE_ALPHA_AMD_WORKERS=0`; `LARP_PRELOAD_THREADS` continua mandando |
| 3 | Proteção (SEH) em volta do `Create*PipelineState` do driver: uma pipeline que derruba o compilador é recusada, e o jogo segue (iceboerg00, fdfe2bd) | `amdxc64.dll+0x861b9f` | ligada nas AMD; `LARP_COMPILER_GUARD=0` |
| 4 | Orçamento de posicionamento reservado de forma atômica (iceboerg00, b53f699e) | duas threads podiam passar do orçamento ao mesmo tempo | correção pura |
| 5 | Mapas e desmapas de tiles na fila gráfica depois das cópias já enviadas (iceboerg00, be97eb58) | corrida que a camada de debug do D3D12 aponta antes de falhas de página (issue 698) | ligada; `LARP_TILES_AFTER_COPIES=0` |
| 6 | Na partida, para com o motivo quando faltam DLLs do próprio jogo ao lado do executável | `+0x2237178`: cópia do jogo incompleta | ligada; `DONNIE_ALPHA_ALLOW_MISSING=1` |
| 7 | **(1.1.0, do Clancy, 6b96c6f)** Os laços de zeragem do jogo (`clzero`) viram escritas comuns em processador sem essa instrução (todo Intel): hoje cada laço custa uma exceção, cerca de 30 mil por segundo no mundo aberto | Clancy mediu, Intel + RX 7800 XT a 1280x720: FPS +9%, 1% mais lento 27% melhor; o VODKA faz o mesmo (`LARP_PATCH_CLZERO`) | **desligada**; para ligar: `DONNIE_ALPHA_ZERO_LOOPS=1` |
| 8 | **(1.1.0, do Clancy, dc2c93f)** Orçamento de texturas automático pelo tamanho da placa: 2300 MB nas de menos de 7 GiB e 2800 MB nas de menos de 10 GiB, no lugar de um terço da placa (uns 1745 MB e 2400 MB) | ver "O orçamento de texturas" abaixo | **ligada: é a mudança da 1.1.0**; `DONNIE_ALPHA_STREAM_AUTO=third` volta ao terço |
| 9 | **(1.1.0, do Clancy, 1fcac45 e 3536414)** Fim de jogo: um `WM_CLOSE` direto (Finalizar tarefa, fechar pelo Alt+Tab) encerra o jogo como o botão de fechar; a limpeza do fim leva no máximo 5 s e o processo acaba no máximo 15 s depois | o processo ficava aberto sem janela, e o launcher seguia dizendo que o jogo estava aberto | correção pura |
| 10 | **(1.1.0, ideia do VODKA, 5120b1b)** Com o jogo parado no menu fazendo os shaders e a memória do Windows (commit) abaixo de 4 GiB, só dois compiladores seguem; os outros esperam (no máximo 15 s por pipeline) até voltar a 6 GiB. Usa a leitura que o larp já faz, que conta o quanto o arquivo de paginação ainda cresce | "memory allocation of N bytes failed" e saídas `0xC0000409` durante a compilação em PCs com muitos núcleos e pouca memória | **desligada**; para ligar: `DONNIE_ALPHA_COMPILE_GUARD=1` |
| 11 | **(1.2.0, do larp main 1543b9a6, pull request 2203)** Durante a pausa em que o jogo espera o streaming em volta de um ponto, o orçamento baixado empresta o que falta (mais 64 MiB), até o uso do pool mais o espaço livre da placa e nunca acima do orçamento do jogo; acabou a pausa, volta ao baixo. Substitui o empréstimo antigo da nº 1. Ver "1.2.0" acima | `+0x2279daa`: o próprio jogo para achando que o streaming travou (larp issue 1523) | **ligada: é a mudança da 1.2.0**; `DONNIE_ALPHA_STREAM_LEND=0` desliga |
| 12 | Visual do Donnie no menu F10 (painel ameixa, faixa rosa e laranja, título "DONNIE ALPHA"), na janela, no log e no terminal; abre pelo Launcher do Rafa (`LAUNCHERDORAFA_DONNIE=1`, ou `DONNIE_DEV=1`) | identidade do Donnie; erros do Alpha separados dos do larp no painel | — |

#### O orçamento de texturas (a mudança da 1.1.0)

A queda mais comum do larp e do Alpha é `0x80000003` em `+0x2279daa`: o próprio jogo para quando fica pausado num
carregamento com o pool de streaming cheio. O larp diz que ainda não tem correção e que acontece com o orçamento muito
abaixo do que o jogo espera. Em placas com menos de 10 GiB o larp baixa o orçamento sozinho para um terço da placa.

O painel confirma, no larp, comparando os mesmos PCs com e sem cada orçamento (7 dias até 11/12/2026):

| Orçamento | PCs | Quedas com | Quedas sem | Partidas de 10 min ou mais (com / sem) |
|---|---|---|---|---|
| 1500 MB | 369 | 21,1% | 12,1% | 28% / 47% |
| 2000 MB | 1547 | 15,2% | 11,8% | 43% / 48% |
| 3000 MB | 649 | 10,0% | 11,5% | 51% / 45% |

Com 1500 MB a causa conhecida mais comum é justamente a `+0x2279daa`. O Clancy chegou aos mesmos valores pelos logs dos
jogadores dele (2200 a 2500 nas placas de 6 GB, 2500 a 3000 nas de 8 GB) e passou a usar 2300 e 2800. Um orçamento
pedido pelo launcher (`--stream-budget`) continua valendo como pedido; o launcher não passa mais valores abaixo de 2000
para o Alpha.

**Como julgar:** nas placas de 6 e 8 GB, a 1.1.0 contra o larp v1.3.1-rc.4 (mesma base): a `+0x2279daa` por partida, as
partidas de 10 minutos ou mais e o "device removed" (se subir, o orçamento maior está apertando a placa e a chave
`DONNIE_ALPHA_STREAM_AUTO=third` volta atrás sem versão nova).

#### Histórico

- **1.0.1**: a nº 1 voltou ao comportamento do larp. No primeiro dia da 1.0.0 o Alpha pareceu pior que o larp v1.3.0
  nas placas de 8 GB. Com ela desligada os números da AMD não mudaram (39% de quedas na 1.0.0 e na 1.0.1, contra 26% do
  larp AMD v1.3.0), então a causa não era ela. Parte da diferença é de quem testa (RX 580 e vídeo integrado, onde quase
  toda partida cai em qualquer larp, são 7% das partidas do Alpha AMD) e de todo PC estar fazendo os shaders pela
  primeira vez, na pasta de cache própria do Alpha; o resto ainda não tem explicação.
- **1.0.0**: larp v1.3.0 com as mudanças nº 1 a nº 6 e o visual.

Ficaram de fora, e por quê: as otimizações de CPU do VODKA (ver acima); do Clancy, as cópias em memória mapeada
(`CLANCY_BUFOBJ_MAPPED`, +3% de FPS, mexe fundo nas cópias), o áudio em thread própria e o ritmo uniforme com o frame
gen do FSR, que dependem de partes que só o Clancy tem; e as mudanças no texto do relatório de queda, para não mudar
como o painel agrupa os erros junto com mudanças de comportamento. O "device removed" (`0x887A0005`) nas AMD ainda não
tem correção: precisa de teste em jogo.

## Montar o pacote (Windows)

Precisa de Git, Python 3.12+, Rust 1.98.1, Visual Studio C++ e Windows SDK. As três pastas ficam fora deste repositório.

```powershell
python -m unittest discover -s alpha/tests -v
python alpha/build.py --gpu nvidia --workspace C:/b/ws --dependencies C:/b/deps --output C:/b/out
python alpha/build.py --gpu amd    --workspace C:/b/ws --dependencies C:/b/deps --output C:/b/out
```

O script baixa e confere o pacote do VODKA, busca o commit fixado (ou usa o zip de código do launcher), aplica a série
e compila com `VODKA_BUILD_ID=donnie-alpha-<versão>-<gpu>`, `RUSTFLAGS=-C target-cpu=x86-64-v3` e
`cargo build --release --locked -p larp`. Os shaders compilados vêm do pacote do VODKA byte a byte, porque a série não mexe em shaders. Sai
`donnie-alpha-<versão>-windows-<gpu>.zip`, com o `.sha256` ao lado:

- `bin/donnie-alpha.exe`, e ao lado dele o que o pacote do VODKA traz: SDL3, D3D12 Agility, DLSS, Streamline, FSR e
  `shader-replace/`. Na raiz do zip: `LICENSE`, `licenses/`, `vodka-README.md` e `vodka-CHANGELOG.md`.
- Ficam de fora o `vodka.exe`, o `vodka-launcher.exe`, os scripts (`.cmd`/`.bat`/`.ps1`/`.sh`, `scripts/`) e `linux/`.
- `source/vodka/`: o código completo, já com os patches (GPL-3.0, com `LICENSE` e `Cargo.lock`). `source/donnie-alpha/`:
  este script, os pins e os patches.
- `DONNIE-ALPHA.json`: commits, SHA-256 de cada patch, do pacote do VODKA e do exe.

O workflow "Donnie Alpha: versão" faz o mesmo para as duas GPUs. Ele só publica a release `donniealpha-v<versão>`
quando a opção `publicar` é marcada.

## Atualizar a série

Num clone do VODKA: faça checkout de `ad61e457` (tag `v0.7.0`), aplique `git am alpha/patches/vodka/*`, faça o commit
da mudança antes do commit do visual (que fica sempre por último) e exporte com
`git format-patch --no-signature --zero-commit v0.7.0..HEAD -o alpha/patches/vodka`. Depois troque a extensão para
`.patch.txt` (a política de arquivos do repositório) e suba `version.txt`.
