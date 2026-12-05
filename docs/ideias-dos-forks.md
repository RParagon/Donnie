# Ideias dos forks de hardware, por família de placa

Os forks do VIctory feitos para um hardware só (4 GB, 6 GB, Intel Arc, RTX 4060, RDNA 3 com 8 GB) mediram coisas que
servem para o Donnie. Esta lista traz as **ideias**, não o código. Os ports derivados do VIctory sofreram DMCA entre
26/11 e 04/12/2026, e o VIctory original saiu do GitHub em 01/12. Cada ideia entra no Donnie assim:

1. escrita aqui, do zero, atrás de uma chave `DONNIE_*` **desligada**, com o crédito `(From dono/repo)` no `//!`;
2. uma mudança por experimento (`.ldr/experimentos/<id>.toml`), testada às cegas pelo `ldr jogar --auto`;
3. aprovada no `ldr experimento resultado`, vira padrão numa versão que muda **só isso**.

Experimento com `[para]` (família, `vram_max_gb`) só é sorteado nos PCs do alvo: uma ideia de 4 GB não roda numa
placa de 12 GB, onde só faria ruído. Os forks que saíram do GitHub continuam legíveis no git.gtahub.st
(`ldr forks gtahub`).

Fontes (lidas em 05/12/2026, os números são dos autores, cada um num PC só):

| Fork | Feito para | Onde está |
|---|---|---|
| vix0e0e/VIctory-LITE | 4 GB de placa, 8 a 16 GB de RAM (GTX 1650) | gtahub `github/vix0e0e--VIctory-LITE` |
| lmaoroflexe/victory-lowmem | 6 GB de placa, 16 GB de RAM | gtahub `github/lmaoroflexe--victory-lowmem` |
| ImTaneax/VIctory-RTX3050-4gb | RTX 3050 Laptop 4 GB, 16 GB de RAM | gtahub `github/ImTaneax--VIctory-RTX3050-4gb` |
| djesseazy/VIctory-INTEL | Intel Arc A770 16 GB | gtahub `github/djesseazy--VIctory-INTEL` |
| linkoovosh/LinkoArts-build | RTX 4060 8 GB | gtahub `github/linkoovosh--LinkoArts-build` |
| Awakelol/VIvid-8GB | AMD RX 7600 8 GB (RDNA 3) | gtahub `Awakelol/VIvid-8GB` |

Legenda do estado: **experimento** = a chave já existe no Donnie e o rascunho está em `.ldr/experimentos`;
**já tem** = o Donnie já faz (nada a trazer); **precisa código** = ideia nova, ainda sem chave;
**medido o contrário** = o Donnie já testou e saiu pior aqui (vale só com uma diferença clara).

## Qualquer PC com 16 GB de RAM (o caso mais comum)

| Ideia | Fonte | Estado |
|---|---|---|
| Arquivo de paginação grande (32 a 40 GB num SSD) é o que mais evita o jogo fechar sozinho com 16 GB | victory-lowmem ("the biggest difference measured"), VIctory-LITE, LinkoArts | **já tem**: `docs/windows-memory.md`; o `ldr pc` e o `ldr doutor` agora leem a paginação e avisam |
| Vigiar a memória `SHARED` do WDDM (80% pressionado, 88% crítico) junto do commit, porque com 16 GB o teto compartilhado é 8 GB | VIctory-LITE v5.2 | **já tem** em parte: `DONNIE_SHARED_PRESSURE` (ligado); comparar os limiares antes de mexer |
| Janelas de sombra menores e despejo mais rápido quando ociosas (−1,5 a 2 GB nos cortes de cena) | VIctory-LITE v5.2 | **precisa código**, e com cuidado: a 0.2.1 desligou de novo as janelas que crescem (`DONNIE_WINDOW_GROW`) porque as quedas dobraram |

## 4 GB de placa (GTX 1650, RTX 3050 Laptop)

| Ideia | Fonte | Estado |
|---|---|---|
| Teto fixo de 1024 (ou 512) no lado das texturas, não só quando a placa enche | VIctory-LITE | **experimento** `textura-teto-pouca-vram` (`DONNIE_TEXTURE_MAX=1024`, até 4 GB) |
| Teto menor para as texturas auxiliares (normais e máscaras, BC4/BC5) do que para as de cor | VIctory-LITE | **precisa código**: o `DONNIE_TEXTURE_MAX` é um só |
| Pular os passes só de ray tracing com o BVH desligado | VIctory-LITE | **experimento** `rt-pular-mortos` (`DONNIE_RT_SKIP_DEAD=1`, até 6 GB) |
| Blocos de 4 MB no pool de texturas, para menos buracos presos | VIctory-LITE | **precisa código**; comparar com `DONNIE_TEXTURE_POOL` e `DONNIE_EXACT_POOL_MB` antes |
| Juntar `ResourceBarrier` seguidos numa chamada só | VIctory-LITE v5.1 | **precisa código** (medição: `DONNIE_BARRIER_STATS` já conta) |
| Rostos e corpos pretos: o slot mostra a textura anterior de qualquer tamanho até a nova chegar | VIctory-RTX3050-4gb | **experimento** `keep-shown-2` (`DONNIE_KEEP_SHOWN=2`; hoje o padrão é 1) |
| Sincronia do heap de descritores em trabalhos menores (−30 a −50 ms por quadro no A/B deles) | VIctory-RTX3050-4gb, portado do Belobug | **experimento** `sync-fine` (`DONNIE_SYNC_FINE=1`, já no código, desligado) |
| Travas de slot por hash (4096) em vez de por índice (512): espera de 40 para 14 ms por quadro | VIctory-RTX3050-4gb | **precisa código** |
| Pipelines de compute do código de console pré-compilado (método 0x218): draws perdidos de 100–226 para 0 | VIctory-RTX3050-4gb (de Whiplash-NVIDIA) | **medido o contrário**: `DONNIE_LOOSE_COMPUTE=1` perdeu 29% dos draws contra 3% sem (`docs/loose-pipelines.md`). Eles traduzem antes, com o índice de programas pré-compilados do `shaders <pasta>`; só vale um experimento novo se o Donnie montar esse índice |

## 6 a 8 GB de placa

| Ideia | Fonte | Estado |
|---|---|---|
| Geração de quadros FSR 3 nas RTX 20/30 (DLSS FG não existe nelas) | victory-lowmem | **já tem**: F1, tipo de geração FSR 3 (`DONNIE_FSR_FRAMEGEN`); o `ldr pc` já aconselha |
| Placa de 8 GB cai depois de 10 a 15 min de mundo aberto quando a memória chega no limite | VIvid-8GB (problema conhecido deles) | é o que o modo Leve (`DONNIE_PRESET=lite`) e o teto por pressão já atacam; acompanhar pelo painel as partidas de 10 min+ das classes `*-8g-*` |
| Perfis Series S (desempenho) e Series X (4K de saída, 1080p renderizado) para 8 GB | VIvid-8GB | **já tem** os dois consoles; o que falta é a recomendação por classe, que o `ldr perfil sugerir` traz do painel |
| Gráficos do jogo no Médio ou Baixo: +25% de quadros reais na RTX 4060 (19,2 → 24,4) | LinkoArts | não é código: vira conselho no `/recomenda` quando o painel confirmar em mais PCs |
| "Aplicar a recomendação" por PC no launcher | LinkoArts | **já tem**: `ldr perfil sugerir --aplicar` |

## Intel Arc

| Ideia | Fonte | Estado |
|---|---|---|
| Tradutor ajustado às waves da Intel ("pair meetings"): de menos de 1 para 8–10 fps | VIctory-INTEL | **já tem** a base: `DONNIE_WAVE_PAIR` (ligado); falta tester com Arc (`intel-arc` nunca apareceu num resultado) |
| XeSS no lugar do FSR do jogo, e XeSS-FG: de 11 para cerca de 20 fps | VIctory-INTEL | **precisa código** (e as DLLs da Intel, que não vêm com o Donnie, como as do FSR) |

## Como escolher a próxima

As quatro com chave pronta podem ir para `estado = "teste"` uma de cada vez, numa versão de teste. Ordem sugerida,
da mais segura para a menos: `sync-fine` (já portado, só desempenho), `rt-pular-mortos` (só placas pequenas),
`textura-teto-pouca-vram` (só 4 GB, troca nitidez por estabilidade), `keep-shown-2` (mexe na imagem de todos).
Das que precisam código, a de mais retorno medido é a trava de slot por hash; a de mais risco, as janelas de sombra.
