# Estudo: Leila, Darner e sixmoon → o que levar para o Donnie

Data: 2026-12-03. Só leitura: nada foi compilado nem rodado, nenhum repositório foi alterado.
Versões lidas: Donnie `origin/main` **d8b53b4** (0.1.7) · Leila `origin/HEAD` 9f22c1a (v1.0.0; base VIctory NVIDIA 9300875 + 32 patches) · Darner `origin/HEAD` **9213606** (trunk de 2026-12-03) · sixmoon `origin/main` dccd3b4 (= v1.1.7, **não existe versão mais nova**) · Launcher do Rafa 3087a3e.

---

## 1. Resumo

- **O Leila não gasta 5 GB a menos de verdade.** O número "RAM do jogo" do painel é o *working set* (o que está na RAM física naquele instante). O Leila tem uma thread que, a cada 2 s, quando o PC tem menos de **8 GB livres**, tira as páginas do jogo da RAM (patch 0012, ligado por padrão). A memória continua reservada (o "committed" do Leila, 20,5 GB, é quase igual ao do Donnie, 21,1 GB) e o "mínimo de RAM livre" do Leila (4,0 GB) **não é melhor** que o do Donnie (4,2 GB). É, na maior parte, efeito de medição.
- **O resto da diferença vem de o Leila rodar o jogo mais leve por padrão**: o Launcher do Rafa grava no `settings.xml` do jogo a predefinição "Média" do Leila (distância de detalhe 0,7 em vez de 1,0, grama 0,45 em vez de 0,8, sombras longas e de partículas desligadas, reflexo da água 512x256...) e usa sempre o perfil **Series S**. Isso é economia real (menos coisa desenhada e carregada), mas é **imagem mais pobre**, não engenharia melhor. Mesmo assim o Leila tem FPS real menor que o Donnie (19,3 contra 20,7 na RTX 5070 Ti).
- **O sixmoon 1.1.7 é a base do Donnie e não tem versão nova**: tudo dele (inclusive o guarda de memória da 1.1.6 e os alertas da 1.1.7) já está no Donnie. Não há nada do sixmoon para trazer.
- **Do Darner, as melhores peças que faltam no Donnie NVIDIA** (todas ligadas por padrão no Darner): (1) a correção do rastreio de ligações por lista (`follow_host_list`), que evita listas recusadas pelo driver (0x80070057) que hoje o Donnie "recupera" jogando fora o trabalho daquela lista; (2) segurar a janela de endereços do jogo enquanto o DLSS carrega (`DLSS_WINDOW_HOLD`, queda na abertura em PCs menores); (3) espelhos da CPU em arquivo (`CARD_CPU_FILE`, vários GB a menos de memória reservada); (4) teto de prioridade nas threads do jogo (`TITLE_PRIORITY_MAX=0`, quadros mais regulares).
- **Do Leila, para fluidez**: o portão de blocos de textura (`POOL_GATE`, evita passar do orçamento de VRAM e quadros de 160 ms em placas de 8 GB) e o portão/espera de slots dinâmicos (`THIN_GATE`/`DYNAMIC_WAIT`), este último só depois de conferir no log que o Donnie sofre disso.
- **Donnie AMD**: falta a recuperação de lista que não fecha (`CLOSE_RECOVER`, que o Donnie NVIDIA já tem), o mesmo rastreio de ligações, e o "trim" de memória do jaxe (ligado sozinho em PCs de até 20 GB) deveria ser feito aos poucos, como o do Leila, e não numa chamada só que trava 1-2 s.
- **Não fazer agora**: copiar o trim do Leila no Donnie NVIDIA como padrão (baixa o número do painel sem ganho real e pode causar travadas em PCs de 16 GB), `PAGE_BUFFERS`/`TEX_PARK` do Darner (grandes e mudando todo dia), e trocas de padrão em que os autores discordam entre si (`SAMPLED_MARKS`, `TITLE_AFFINITY`, `SUBMIT_SPLIT`, `POOL_SMALL`).

---

## 2. Por que o Leila usa menos RAM

### 2.1 Como o painel mede

`LauncherDoRafa/GameUsage.cs:75`: a cada 10 s o launcher soma `WorkingSetSize` (coluna "RAM do jogo") e `PrivateUsage` (coluna "committed") do processo do jogo; guarda o pico da partida (`:88`). O "mínimo de RAM livre" é `AvailPhys` (`:93`), que **inclui a lista standby** do Windows (páginas que saíram do processo mas ainda estão na RAM).

Consequência: qualquer coisa que tire páginas do *working set* sem liberar a memória baixa a coluna "RAM do jogo", mas **não** baixa o "committed".

### 2.2 Causa 1 — o "trim" do Leila (patch 0012): **efeito de medição, na maior parte**

- Arquivo: `engine/patches/0012-Leila-the-process-s-pages-given-back-to-Windows-whil.patch` → `crates/victory-gpu/src/residency.rs` (na árvore com os patches: `trim_below()` linha 255, limite padrão **8 GiB** linha 258; `trim()` linha 361; a thread é criada sozinha na linha 416).
- Ligado por padrão: `VICTORY_TRIM_BELOW_MB` não definida = 8192 MB. Nem o launcher do Leila (`launcher/src-tauri/src/launch.rs:14-63`) nem o Launcher do Rafa (`LauncherDoRafa/Leila.cs:83-98`) desligam.
- O que faz: com menos de 8 GB livres no PC, no máximo a cada 30 s e só depois de o working set crescer 2 GiB desde a última vez, tira da RAM as páginas do processo (`VirtualUnlock` em pedaços de 16 MiB, com pausa de 2 ms; deixa de fora programas, DLLs e memória write-combined). `VICTORY_TRIM_GENTLE=0` faz um `EmptyWorkingSet` de uma vez.
- Medição do próprio autor (mensagem do patch): 18,1 GB de working set esvaziados, 3,2 GB voltaram em 45 s, FPS igual (27,4-27,6) **num PC de 32 GB**. Com `EmptyWorkingSet` numa chamada só: 1-2 s de espera e FPS caindo de 28 para 20.
- Por que é sobretudo medição:
  - o "committed" do Leila (20,5) é praticamente o do Donnie (21,1): a memória continua reservada para o jogo;
  - o "mínimo de RAM livre" do Leila (4,0) **não é maior** que o do Donnie (4,2). Se o trim liberasse RAM de verdade no pior momento, esse número subiria;
  - em PCs de 32 GB+ com folga a página tirada fica na standby e volta de graça (aí não há custo, mas também não há ganho real); em PCs de 16 GB a página pode ser reaproveitada pelo Windows e precisa voltar do arquivo de paginação (risco de travadas).
- Parte real: em PCs apertados, o Windows passa a tirar páginas frias do jogo antes de tirar páginas de outros programas. É um ganho pequeno e incerto.
- Pode piorar FPS? Em PCs de 16 GB, sim (faltas de página duras). O sixmoon escolheu o caminho contrário: `DONNIE_KEEP_RAM_GB` (`apps/donnie/src/play.rs:1754-1790`) segura o jogo na RAM porque um corte do Windows de 15 GB para 2 GB deixou o jogo "a meia velocidade por minutos".

### 2.3 Causa 2 — predefinição gráfica "Média" gravada no jogo: **economia real, mas com imagem pior**

- O Launcher do Rafa repete o launcher do Leila: antes de cada partida grava no `settings.xml` do jogo (`LauncherDoRafa/Leila.cs:200`, `GameSettings.Apply`; origem `launcher/src-tauri/src/game_settings.rs`).
- Padrão = "Média" (`Leila.cs:258`): `lodScale 0.7`, `grassLod 0.45`, `smallCullThreshold 1.5`, `manualMipBias -0.5`, sombras longas e de partículas **desligadas**, `ssroSampleCount 2`, reflexo da água **512x256**, SSR da água desligado, `treeTessellationEnabled false`, `rtDynamicShadows false`, `motionBlur false`.
- Valores do próprio jogo (documentados em `src/lobomfz_VIctory-xmem/crates/victory-loader/src/detail.rs:20-36`): `lodScale` 1,0 (= 1.000 m de detalhe; 0,7 ≈ 715 m), `grassLod` 0,8, `smallCullThreshold` 1,0.
- Medidas de terceiros com valores parecidos (mesmo arquivo): `lodScale` 1,0→0,6 e `grassLod` 0,8→0,4 com três efeitos desligados: 5.945 desenhos/172 ms → 4.212/125 ms num ponto; outro preset: FPS mediano 17,4 → 21,7.
- O Donnie NVIDIA **não mexe** no `settings.xml` nem tem chave de distância de detalhe (`git grep lodScale origin/main` não acha nada fora do `amd/`). O jogo roda com os valores dele (1,0).
- RAM: menos modelos detalhados e menos grama → menos coisa para o jogo carregar e para a camada copiar. **O tamanho do ganho em RAM não foi medido por ninguém** (marcado como não verificado). Imagem: detalhe cai mais perto da câmera, menos grama, menos sombras.

### 2.4 Causa 3 — perfil Series S sempre: **economia real (VRAM e cópias), imagem mais suave**

- `LauncherDoRafa/Leila.cs:102` e `:205`: `--console series-s` a não ser que o jogador escolha Series X. O Donnie escolhe Series X em PCs com ≥11 GB de VRAM e ≥28 GB de RAM (`crates/donnie-gpu/src/host/menu.rs:473`, `recommend`), ou seja, em muitos PCs o Donnie roda Series X (imagem maior, mais memória para alvos de renderização).
- Na VRAM isso não aparece a favor do Leila (6,8 contra 6,4 do Donnie), então o efeito em RAM deve ser pequeno.

### 2.5 O que **não** explica a diferença (verificado)

- `VICTORY_TEXTURE_ROOM_PERCENT=80` só com geração de quadros (`launch.rs:164-174`); afeta VRAM, não RAM.
- O "aquecimento" (`VICTORY_WARMUP_RESTART`, a primeira abertura de cada versão fecha 10 s depois de entrar no mundo e abre de novo): o Launcher do Rafa trata a reabertura como a mesma partida (`MainWindow.axaml.cs:1999-2010`) e zera as medidas quando o jogo volta (`:1966`). **Provavelmente** não puxa a média para baixo (não conferi o caso exato de `_gameGap`).
- `POOL_GATE` (patch 0004) só mexe na VRAM.
- Diferença de população: o Leila tem só 60 PCs; não há como saber se são PCs menores. Por isso a comparação justa é **mesmo PC, antes e depois** (ver seção 7).

### 2.6 Conclusão desta seção

| Causa | Real ou medição | Afeta FPS/imagem? |
|---|---|---|
| Trim 0012 (8 GB livres) | **Medição**, quase toda | Pode travar em PCs de 16 GB |
| Preset "Média" no settings.xml | **Real** (tamanho não medido) | Imagem pior; FPS melhor |
| Series S por padrão | Real, pequeno | Imagem mais suave; FPS melhor |

Mesmo com o jogo mais leve, o Leila tem FPS real **menor** que o Donnie na RTX 5070 Ti. O motor do Donnie é mais rápido; o Leila só mostra um número de RAM menor.

---

## 3. O que o Darner e o sixmoon fazem de bom que falta no Donnie NVIDIA

### 3.1 sixmoon

O Donnie NVIDIA **é** o sixmoon 1.1.7 (`Cargo.toml` versão 1.1.7). Conferi que os itens das versões 1.1.6 e 1.1.7 estão no Donnie: `DONNIE_COMMIT_FLOOR_MB` (guarda que cede), `DONNIE_LEAN` em níveis, `DONNIE_CARD_ROOM_HIGH`, `DONNIE_ALERTS`, `DONNIE_DXR_MIRROR`. Não existe tag nem branch mais novo no sixmoon (`git ls-remote --tags` termina em v1.1.7). A fama de "suave" do sixmoon é o próprio código que o Donnie já usa (mais as decisões de padrão dele, como `SUBMIT_SPLIT=1`, `PORT_GUARD=1`, `ASK_FIRST=1`, que o Donnie manteve).

### 3.2 Darner — itens ligados por padrão no Darner e ausentes no Donnie (grep em `origin/main`)

| Item Darner | Onde | Padrão no Darner | No Donnie? | Para quê |
|---|---|---|---|---|
| Rastreio de ligações por lista (`follow_host_list`) | `crates/darner-gpu/src/draw.rs:2980` (+ commit 585394a) | sempre (sem chave) | **Não**: `draw.rs` do Donnie não tem `host_list` | Listas recusadas no `Close` (0x80070057) |
| `DARNER_DLSS_WINDOW_HOLD=1` | `crates/darner-gpu/src/title_window.rs` (160 linhas), `play.rs:257`, commit c897396 | ligado | **Não** (o Donnie tem a mesma mensagem "no room at first", `crates/donnie-hle/src/modules/xmem.rs:419`) | Jogo fechando na abertura com DLSS |
| `DARNER_CARD_CPU_FILE=1` | `crates/darner-gpu/src/fileback.rs` (97 linhas), `shadow.rs:200-260`, `play.rs:212` | ligado | **Não**: `CardCpu` do Donnie só tem `Shared`/`Private` (`crates/donnie-gpu/src/shadow.rs:131`) | Memória reservada (commit) menor |
| `DARNER_TITLE_PRIORITY_MAX=0` | `crates/darner-hle/src/modules/kernel.rs:798-830`, `play.rs:132`, commit a606a44 | ligado | **Não** (o Donnie tem `title_priority` com teto só no modo de partida, `kernel.rs:768`) | Ritmo de quadros |
| `DARNER_KEEP_SHOWN=2` | `play.rs:80` | 2 | Código existe, **padrão 1** (`crates/donnie-gpu/src/descriptor/host.rs:7075`) | Menos texturas "cinzas" piscando |
| `DARNER_WAIT_SHARE=1` | `crates/darner-gpu/src/list.rs:1141`, `play.rs:203` | ligado | **Não** (o Donnie trouxe o resto desse conjunto, `play.rs:173-187`, mas não este) | Menos esperas inúteis na placa |
| Relatório de GPU removida espera a outra thread | `crates/darner-gpu/src/host.rs:1507-1525`, commit 6520fb2 | sempre | **Não**: `log_removal_context` do Donnie volta na hora (`host.rs:1065-1067`) | Diagnóstico de quedas (5 de 13 quedas sem relatório) |
| `DARNER_ASK_JOIN_COST=1` | `crates/darner-gpu/src/askcost.rs` (251 linhas), `play.rs:111` | ligado | **Não** (e o Donnie não tem a peça de base `ASK_ONCE_GAP_KB`) | Thread que envia 30,1 → 27,5 ms |
| `DARNER_HEAP_TWIN=1` + `DARNER_CBV_ALIGN=1` | `heap_twin.rs` (739 linhas) + `darner-game` | ligados | **Não** | +15 % FPS (precisa de ReBAR) |
| `DARNER_PAGE_BUFFERS=3` | `pagebuf.rs` (3.250 linhas) | ligado desde 2026-12-02 | **Não** | −2,7 a −2,9 GB de commit |
| `DARNER_TEX_PARK=1` | `draw.rs:1260-1290`, `resource.rs` | ligado | **Não** | Texturas sem espaço "estacionadas" |
| `DARNER_NONCOHERENT_NO_BACK=1`, `DARNER_EXACT64` | `xmem.rs:782`, `lower/analysis.rs:359` | ligados | **Não** | Desempenho / reflexos |
| Build com PGO | `scripts/pgo.ps1`, commit 88884ee | build | **Não** | CPU (ganho não medido) |

Darner também tem padrões **contrários** aos do Donnie (o Donnie decidiu com medidas próprias): `SAMPLED_MARKS=0` (Donnie 1), `SAMPLED_EVICT=0` (Donnie 1), `POOL_SMALL=0` (Donnie 1), `SUBMIT_SPLIT` desligado (Donnie 1), `TITLE_AFFINITY=free` (Donnie `fast`), `CARD_ALL=1` (Donnie deixou de fora de propósito: pesa em PCs de 16 GB, `play.rs:182-183`). Ver seção 6.

### 3.3 Leila — itens de fluidez/estabilidade ausentes no Donnie

| Item | Patch | Padrão no Leila | No Donnie? |
|---|---|---|---|
| `VICTORY_THIN_GATE` (a tradução espera slots dinâmicos) | 0002, `list/thin.rs:217` | ligado no código | **Não** |
| `VICTORY_DYNAMIC_WAIT` (desenho sem slot espera sem a trava de envio) | 0002, `host.rs:3830` | desligado no código, **ligado no launcher dele** (`launch.rs:54`) | **Não** |
| `VICTORY_POOL_GATE` (bloco de textura novo só com espaço no orçamento) | 0004, `pool.rs:94-118` | ligado | **Não** |
| `VICTORY_LDS_START`, `WAVE_PAIRS`, `WAVE_LOOP_SKIPS` | 0002, 0008 | LDS_START ligado; WAVE_PAIRS ligado como 2ª tentativa (`emit/mod.rs:988`) | **Não** |
| `VICTORY_PLACED_TITLE`, `VICTORY_FILL_TITLE` | 0010 | desligados no código, ligados no launcher dele | `FILL_TITLE` existe, desligado (`host.rs:5175`); `PLACED_TITLE` não |
| Trim 0012 | 0012 | ligado | **Não** (de propósito, ver 2.2) |

Já estão no Donnie (desde a 0.1.0): HDR com NaN (0013), tamanho de vista nula (`DONNIE_NULL_VIEW_SIZE`, 0011), MAD legado (0011).

---

## 4. Plano para o Donnie NVIDIA

Ordem pelas regras do dono: quedas e RAM primeiro, nada que possa baixar FPS, respeitar o padrão de cada autor, uma chave `DONNIE_*` por mudança, portes pequenos e com crédito.

| # | Item | Origem | Padrão na origem | Prova de que falta | Benefício | Risco | Tam. | Como entra no Donnie |
|---|---|---|---|---|---|---|---|---|
| 1 | **Rastreio de ligações por lista**: zerar o que a lista "já tem ligado" quando muda a lista ou a gravação (desenhos **e** dispatches) | Darner `crates/darner-gpu/src/draw.rs:2851-2858` (prepare_for), `:2980` (`follow_host_list`), `:2997-3001` (bind); commit 585394a | Sempre ligado | `git grep host_list origin/main -- crates/donnie-gpu/src/draw.rs` = nada; o Donnie só zera em `reset`/`replay` (`draw.rs:1943`, `:2302`) | **Quedas/piscadas**: listas recusadas (0x80070057) que hoje o `DONNIE_CLOSE_RECOVER` fecha vazias (perdendo o quadro, `host.rs:10435`) | Baixo: só apaga o rastreio; no pior caso uma chamada `Set*` a mais | S | `DONNIE_HOST_LIST_TRACK`, **ligado** (o Darner trata como correção, sem chave). Crédito: Darner (trustno1-coder e contribuidores) |
| 2 | **Segurar a janela do jogo enquanto o DLSS carrega** | Darner `crates/darner-gpu/src/title_window.rs`, `streamline.rs:1307`, `darner-hle/src/modules/xmem.rs:553`; commits 0509cad (desligado, em teste) → c897396 (ligado) | Ligado no `play` | Nenhum `title_window`/hold no Donnie; o Donnie tem o mesmo aviso "no room at first" (`xmem.rs:419`) | **Quedas na abertura** com DLSS: NGX/CUDA reservam 36.864 MB + 20.480 MB dentro da janela do jogo; o heap de 6,5 GB não acha lugar e um pedido de 2,2-2,5 GB é recusado (Darner #238, #291; 4 partidas sem o erro) | Baixo: só reserva endereços (sem memória) durante o carregamento do DLSS | S/M | `DONNIE_DLSS_WINDOW_HOLD`, **ligado** (padrão do autor depois de testar) |
| 3 | **Espelhos da CPU em arquivo temporário** | Darner `fileback.rs`, `shadow.rs:200-260` (`CardCpu::File`), `play.rs:212`; Linux: `play.rs:287-320` (`MIRRORS_TMPFS`) | Ligado no `darner.exe` | `CardCpu` do Donnie sem `File` (`shadow.rs:131-134`) | **RAM/commit**: as cópias da CPU deixam de contar como memória reservada ("vários GiB", `fileback.rs:1-3`); menos quedas por falta de commit em PCs de 16 GB | Médio: páginas sujas vão para o disco quando o Windows quiser; no Linux/btrfs o Darner mediu 28-31 % da CPU no kernel (#144) e criou o `/dev/shm` | M | `DONNIE_CARD_CPU_FILE`, **ligado no Windows**, desligado no Wine até trazer também o `MIRRORS_TMPFS`. Atenção: baixa o "committed" do painel, **não** o working set |
| 4 | **Teto de prioridade nas threads do jogo** (alta/acima do normal → normal; "tempo crítico" mantido) | Darner `darner-hle/src/modules/kernel.rs:798-830`; commits 1ce7cc4 → a606a44 | `0` no `play` | Não existe `TITLE_PRIORITY_MAX` no Donnie; o `title_priority` dele (`kernel.rs:768`) só limita com `STARTUP_PRIORITIES` | **Fluidez**: 10 threads do jogo pedem "highest" e tiram a CPU da thread que envia. Bench Series S, RTX 5070 + Ryzen 5 7500X3D: 44,7 → 40,8 ms por quadro, p99 55,6 → 50,5 ms | Baixo; ganho maior em CPUs de 6 núcleos | S | `DONNIE_TITLE_PRIORITY_MAX`, **padrão 0** |
| 5 | **Manter a textura antiga até a nova chegar, para qualquer textura da mesma dimensão** | Darner `play.rs:76-80` (discussão #4669, PR #4602); jaxe/Donnie AMD também usam 2 (`amd/release/donnie.ps1:93`) | 2 | O código existe no Donnie; o padrão é 1 (`descriptor/host.rs:7075`) | **Fluidez/imagem**: "textura cinza de espera" mostrada 77.554 vezes por minuto no modo 1, 0 no modo 2, mesmo FPS | Baixo/médio: por um instante pode aparecer a textura anterior do slot. O sixmoon criou o modo `checked` por causa de "ruído arco-íris" no modo 1; acompanhar relatos | S (1 linha) | Mesmo nome `DONNIE_KEEP_SHOWN`, padrão **2** na lista do `play.rs` |
| 6 | **Relatório de GPU removida: a outra thread espera (até 3 s)** | Darner `host.rs:1507-1525`, commit 6520fb2 (patch de PerchShorthair) | Sempre | `log_removal_context` do Donnie retorna na hora se outra thread já começou (`host.rs:1065-1067`) | **Diagnóstico de quedas**: 5 de 13 quedas numa RTX 3090 saíram sem relatório | Muito baixo | S | Sem chave (só diagnóstico) ou `DONNIE_REMOVAL_WAIT_MS` (padrão 3000) |
| 7 | **Pular a espera total repetida** (duas esperas seguidas só com ligações entre elas) | Darner `list.rs:1141-1160` (`wait_share`, `thin::binds_only`) | Ligado no `play` | Não existe no Donnie; o próprio comentário do Donnie (`play.rs:173-183`) cita o conjunto do Darner e não traz este | **Fluidez** (tempo de placa). Fez parte do conjunto 15,7 → 17,4-18,4 fps; o ganho só dele não foi medido | Baixo: só em listas gravadas por inteiro (`thin`) | M | `DONNIE_WAIT_SHARE`, **ligado** |
| 8 | **Portão de blocos de textura** (bloco novo de 64 MiB só se couber no orçamento da placa) | Leila patch 0004 → `pool.rs:94-118` (`gate`), `resource.rs` (`block_room`, `weighed`) | Ligado | Não existe `POOL_GATE`/`block_room` no Donnie | **Fluidez em placas de 8 GB**: 0,8-1,0 GB acima do orçamento por 7 minutos com 1,5-2,6 GB livres dentro dos blocos, quadros de 162 ms contra 90 | Baixo/médio: uma textura pode esperar um passe (o slot mostra a anterior) | M | `DONNIE_POOL_GATE`, **ligado**. Conferir junto do `DONNIE_SLOT_EVICT_KEPT` (0.1.6) |
| 9 | **Portão e espera de slots dinâmicos** | Leila patch 0002 → `list/thin.rs` (`THIN_GATE`, `:217`), `host.rs:3799-3830` (`DYNAMIC_WAIT`), `queue/behind.rs` | THIN_GATE ligado; DYNAMIC_WAIT ligado pelo launcher do autor | Ausentes no Donnie | **Fluidez em cenas cheias**: ~6 → ~15 fps com 3-5 mil desenhos (RTX 4070, contra o VIctory base) | Médio: ordem de esperas. O Donnie já tem um heap dinâmico maior (`descriptor/host.rs:3052-3089`), então o ganho pode ser menor | M/L | **Primeiro conferir** no log do Donnie o contador de tabelas que não acharam slots (`copystat.rs:169`, `draw.rs:7584`). Se houver falta: `DONNIE_THIN_GATE` e `DONNIE_DYNAMIC_WAIT`, ligados |
| 10 | **Distância de detalhe como opção** (segurar o `lodScale` do jogo) | Já existe **no próprio repositório**: `amd/crates/donnie-hle/src/lod_scale.rs` (jaxe); padrão do jaxe pelo script: 0,5 ("Performance", `amd/release/donnie.ps1:72`, `:244`, "~10 % mais fps") | Desligado no código; 0,5 pelo script | O Donnie NVIDIA não tem `LOD_SCALE` | **FPS e provavelmente RAM** (menos modelos detalhados). Explica parte dos números do Leila | Imagem: detalhe cai mais perto. Não baixa FPS | S | `DONNIE_LOD_SCALE`, **desligado (1,0)** nos modos Qualidade e Equilibrado; oferecer no F1 e no CONFIGURAR. Avaliar 0,75 só no modo Desempenho depois de medir |

Fora da lista por tamanho/risco (ver seção 6): `HEAP_TWIN`+`CBV_ALIGN`, `ASK_JOIN_COST`, `PAGE_BUFFERS`, `TEX_PARK`, PGO.

---

## 5. Plano para o Donnie AMD (`amd/`, base jaxe)

Só itens cujo código de base existe no `amd/` (conferido por grep).

| # | Item | Origem | Padrão na origem | Prova de que falta no `amd/` | Benefício | Risco | Tam. | Como entra |
|---|---|---|---|---|---|---|---|---|
| 1 | **Lista que não fecha não encerra o jogo** | Darner, já portado no Donnie NVIDIA (`crates/donnie-gpu/src/host.rs:10435`, `close_empty_after_failure`) | Ligado | `amd/crates/donnie-gpu/src/host.rs:8111` ainda encerra com "a command recorded into it was invalid"; `CLOSE_RECOVER` não existe no `amd/` | **Quedas** | Baixo (um quadro com algo faltando em vez de queda) | S | `DONNIE_CLOSE_RECOVER`, **ligado** |
| 2 | **Rastreio de ligações por lista** | Darner `draw.rs:2980` | Sempre | `amd/crates/donnie-gpu/src/draw.rs` não tem `host_list` (só `clear_host_roots` em `replay`/`external_compute`, `:2032`, `:2341`) | Quedas (0x80070057) | Baixo | S | `DONNIE_HOST_LIST_TRACK`, ligado. **Conferir antes** se no jaxe o mesmo `State` grava em mais de uma lista (`JOIN_PARTS=16`, `THIN=1` sugerem que sim) |
| 3 | **Trim aos poucos no lugar de `EmptyWorkingSet` de uma vez** | Leila 0012 (`trim_gently`) aplicado ao trim que o jaxe já tem | O jaxe liga o trim sozinho em PCs de até 20 GB (`amd/release/donnie.ps1:152`, `DONNIE_TRIM_SET_MB='auto'` = abaixo de 1.536 MB livres); o Leila usa o modo gentil por padrão | `amd/crates/donnie-gpu/src/residency.rs:709-713` chama `K32EmptyWorkingSet` numa chamada | **Fluidez em PCs de 16-20 GB**: o Leila mediu 1-2 s de espera numa chamada só e FPS caindo de 28 para 20 depois; em pedaços, nenhuma thread espera muito | Baixo (só muda *como* o trim que já acontece é feito; mantém as travas do jaxe: nada até 60 s depois de criar pipeline, intervalo de 30 s) | S | `DONNIE_TRIM_GENTLE`, **ligado** (só tem efeito quando `TRIM_SET_MB` está ativo) |
| 4 | **Teto de prioridade nas threads do jogo** | Darner `kernel.rs:798` | 0 | `amd/crates/donnie-hle/src/modules/kernel.rs:418` tem `title_priority(asked)` sem teto | Fluidez (CPU de 6 núcleos) | Baixo. O script já baixa `HELPER_PRIORITY` em CPUs de ≤12 threads (`donnie.ps1:169`): medir junto | S | `DONNIE_TITLE_PRIORITY_MAX`, padrão 0 |
| 5 | **Relatório de GPU removida espera a outra thread** | Darner 6520fb2 | Sempre | `amd/crates/donnie-gpu/src/host.rs:1282-1285` igual ao do NVIDIA | Diagnóstico | Muito baixo | S | Sem chave |
| 6 | **Espelhos da CPU em arquivo** | Darner `fileback.rs` | Ligado | `amd/crates/donnie-gpu/src/shadow.rs:126` só `Shared`/`Private` | Commit menor (o Donnie AMD tem o menor "mínimo de RAM livre" das AMD: 3,3 contra 4,6 do jaxe) | Médio (disco; Linux) | M | `DONNIE_CARD_CPU_FILE`, ligado no Windows |

Não se aplicam ao AMD: `DLSS_WINDOW_HOLD` (sem DLSS/NGX nas AMD), `KEEP_SHOWN=2` e `LOD_SCALE` (o `amd/` já tem).

Observação do painel: o Donnie AMD está um pouco mais pesado que o jaxe (RAM 16,0 × 15,6; commit 21,6 × 20,6; RAM livre mínima 3,3 × 4,6). Vale comparar no painel por versão do Donnie AMD (0.1.3 → 0.1.6) para achar qual mudança subiu isso; não deu para descobrir só pelo código.

---

## 6. O que NÃO fazer agora, e por quê

- **Copiar o trim do Leila no Donnie NVIDIA como padrão.** Baixaria a coluna "RAM do jogo" do painel em uns 5 GB sem liberar memória de verdade (commit e RAM livre mínima iguais), e em PCs de 16 GB pode causar travadas ao trazer páginas de volta do disco. O sixmoon decidiu o contrário (`KEEP_RAM_GB`). Se quiser estudar: só como opção desligada (`DONNIE_TRIM_BELOW_MB`, modo gentil), comparando quedas e travadas em PCs de 16 GB.
- **Gravar o preset "Média" do Leila no `settings.xml` sem o jogador escolher.** Os números ficam bonitos, mas é imagem pior. Se for oferecer, que seja uma opção visível (item 10).
- **`DARNER_PAGE_BUFFERS=3` e `DARNER_TEX_PARK=1`.** São as maiores economias de memória do Darner (−2,7 a −2,9 GB de commit), mas são grandes (`pagebuf.rs` tem 3.250 linhas), dependem do `CARD_ALL` (que o Donnie deixou de fora de propósito), ficaram ligados para todos só em 2026-12-02 (60574ec), tiveram a fase das "texturas arco-íris", e o `TEX_PARK` recebeu 6 correções em 3 dias (bf6567f, 3390c88, b3fbcb3, fcca3f0, 9c6fe0c, d8a3dec). E o painel ainda mostra o Darner **mais pesado** que o Donnie (17,9 GB / commit 23,7). Voltar a olhar em 1-2 semanas, com o painel por versão do Darner.
- **`HEAP_TWIN` + `CBV_ALIGN`** (+15 % FPS no Darner): grandes (739 linhas + endereços do executável do jogo), exigem Resizable BAR (72 de 266 logs no Darner rodavam sem), o nível 2 do `CBV_ALIGN` matou o jogo duas vezes, e o código diz "experimental". É desempenho, não queda/RAM: depois.
- **`ASK_JOIN_COST`**: o Donnie não tem a peça de base do Darner (`ASK_ONCE_GAP_KB`); o ganho é pequeno (thread de envio 30,1 → 27,5 ms). Depois.
- **Trocar padrões em que os autores discordam**:
  - `SAMPLED_MARKS=0` (Darner mediu 62,8 → 52,1 ms de placa numa RTX 3090 em 1440p nativo) contra o Donnie, que mediu o mesmo FPS numa RTX 5090 e usa as marcas para soltar texturas (`SAMPLED_EVICT=1`, VRAM mais baixa do painel). Trocar pode subir VRAM/RAM. Só com teste A/B em placa média.
  - `TITLE_AFFINITY=free` (Darner: `fast` 4,7 ms mais lento num i9-13900K) contra o Donnie, que usa `fast` por causa dos núcleos lentos dos Intel híbridos (`kernel.rs:929-940`). Medida de um processador só.
  - `SUBMIT_SPLIT` (Darner desligou: árvores distantes piscando) e `POOL_SMALL` (Darner e Leila desligaram: árvores piscando) — o Donnie mediu ganho com os dois ligados. Manter, mas se aparecerem relatos de árvores piscando no Donnie, estes são os primeiros suspeitos.
- **`PLACED_TITLE`/`FILL_TITLE`** (ligados pelo launcher do Leila): o código do próprio Leila e o do Donnie deixam desligados e documentam leituras de dados velhos como risco (`host.rs:5169-5171`).
- **`CARD_AWAKE`** (ligado pelo Leila): o Darner mediu mais lento (17,4 × 19,0 fps) e um menu travado (#771).
- **`WAVE_PAIRS`/`LDS_START` do Leila (patch 0008, ~3.300 linhas no tradutor)**: mexem na chave do cache de shaders e não têm medida de queda no Donnie; ficam para um estudo próprio de "device removed".
- **PGO do Darner**: precisa de um PC com o jogo para gerar o perfil, o build final leva 45-70 min num núcleo, e o Darner não publicou o ganho.
- Itens que os autores mantêm desligados "em teste": `TEX_PARK_LESS_SETTLE` (fora do caso de FG), `PLACED_REUSE`, `SCRATCH_CARD`, `REFRESH_WITHIN`, `ALIAS_SHARE`, `UAV_FOLD`, `NO_NEUTRAL=2`, `PACK_SMALL`, `OFF_LINE`.

---

## 7. Como medir

Regra geral: comparar **os mesmos PCs** antes e depois (versão N contra N+1), não ports diferentes, porque as populações são diferentes (o Leila tem 60 PCs). Para dizer que a RAM caiu de verdade, olhar **"committed" e "RAM livre mínima"**, não só "RAM do jogo".

| Mudança | Número do painel que confirma | O que esperar |
|---|---|---|
| 1 Rastreio de ligações | Linhas "a host command list did not close" / recuperações do `CLOSE_RECOVER` nos logs; parcela de partidas com queda | Menos recuperações; nenhuma subida de quedas |
| 2 Janela segura no DLSS | Quedas nos primeiros 2 minutos com DLSS ligado, em PCs de 16-24 GB; linha "no room at first" no log | Menos quedas na abertura |
| 3 Espelhos em arquivo | **Committed** por versão e "memória virtual livre mínima"; quedas por falta de memória | Committed menor; RAM do jogo pode ficar igual; FPS igual |
| 4 Teto de prioridade | FPS real e 1 % baixo em CPUs de 6-8 núcleos | FPS igual ou maior, menos quadros longos |
| 5 `KEEP_SHOWN=2` | FPS igual; relatos de texturas erradas/piscando | Menos "cinza" piscando |
| 6 Relatório espera | Parcela de quedas "sem motivo" no painel | Menos quedas sem relatório |
| 7 `WAIT_SHARE` | FPS real em placas médias (RTX 3060-4070) | FPS igual ou maior |
| 8 `POOL_GATE` | VRAM usada em placas de 8 GB; quadros longos | VRAM não passa do orçamento; menos quadros > 100 ms |
| 9 `THIN_GATE`/`DYNAMIC_WAIT` | Contador de tabelas sem slots dinâmicos no log; FPS em cenas cheias | Contador perto de zero |
| 10 Distância de detalhe | FPS e RAM do jogo **de quem ligou** contra quem não ligou, mesma placa | FPS maior; RAM um pouco menor (não medido) |
| AMD 3 Trim gentil | FPS 1 % baixo e quadros longos em PCs AMD de ≤20 GB; RAM livre mínima | Menos travadas de 1-2 s |

FPS de referência: RTX 5070 Ti, real e com geração de quadros (hoje Donnie 20,7/72,6). Nenhuma mudança deve baixar esses dois números.

---

## 8. Apêndice técnico

### 8.1 Comandos usados (resumo)

```
git -C /home/user/donnie fetch origin            # main = d8b53b4
git -C <cada upstream> fetch --all --tags
git -C .../NootNoot1234_VIctory-NVIDIA archive 9300875 | tar -x -C <scratchpad>/leila-tree
#   + git apply dos 32 patches de engine/patches (todos aplicaram) → árvore do Leila
grep -rhoE 'VICTORY_[A-Z0-9_]+' leila-tree/crates leila-tree/apps | sort -u      # 517 chaves
git grep -hoE 'DONNIE_[A-Z0-9_]+' origin/main -- crates apps | sort -u            # 973 chaves (NVIDIA)
git grep -hoE 'DONNIE_[A-Z0-9_]+' origin/main -- amd/crates amd/apps | sort -u    # 527 chaves (AMD)
git grep -hoE 'DARNER_[A-Z0-9_]+' origin/HEAD -- crates apps | sort -u            # 1242 chaves
comm -23 leila donnie   → DYNAMIC_WAIT LDS_START PLACED_TITLE POOL_GATE THIN_GATE TRIM_BELOW_MB TRIM_GENTLE WAVE_PAIRS ...
git show origin/HEAD:apps/darner/src/play.rs   (lista SETTINGS, linhas 56-258)
git show origin/main:apps/donnie/src/play.rs   (lista SETTINGS, linhas 56-193)
git log origin/HEAD -S'DARNER_<CHAVE>'          (quando cada padrão foi ligado)
git grep -n host_list origin/main -- crates/donnie-gpu/src/draw.rs amd/crates/donnie-gpu/src/draw.rs   (nada)
```

As listas de chaves ficaram em `/tmp/claude-0/-home-user/722048c6-3070-5afa-82c0-8256c935bdf1/scratchpad/{leila,donnie,donnieamd,darner}_vars.txt` e a árvore do Leila com os patches em `/tmp/claude-0/-home-user/722048c6-3070-5afa-82c0-8256c935bdf1/scratchpad/leila-tree`.

### 8.2 Arquivos-chave

- Medição do painel: `/home/user/Launcher-do-rafa/LauncherDoRafa/GameUsage.cs:66-97`.
- Como o Launcher do Rafa abre o Leila: `/home/user/Launcher-do-rafa/LauncherDoRafa/Leila.cs` (variáveis `:83-159`, preset `:254-259`, valores gravados `:263-290`, `PlayInfo` `:198-219`).
- Launcher do Leila: `launcher/src-tauri/src/launch.rs:14-63` (BASE), `:112-182` (`environment`), `launcher/src-tauri/src/game_settings.rs`.
- Trim do Leila: patch 0012 → `crates/victory-gpu/src/residency.rs:253-420` (árvore com patches).
- Padrões do jogo no `settings.xml`: `src/lobomfz_VIctory-xmem/crates/victory-loader/src/detail.rs:1-36`.
- Donnie: `apps/donnie/src/play.rs:56-193` (padrões), `:782-806` (`DONNIE_LEAN`), `:1754-1790` (`KEEP_RAM_GB`); `crates/donnie-gpu/src/host/menu.rs:470-497` (modo recomendado: LEAN em PCs < 48 GB, Series S fora de "PC grande"); `crates/donnie-gpu/src/shadow.rs:131` (`CardCpu`); `crates/donnie-hle/src/modules/kernel.rs:768-790`, `:929-962`.
- Donnie AMD: `amd/release/donnie.ps1:71-72` (padrões do CONFIGURAR), `:120-170` (camadas por PC, trim em `:152`), `:244` (LOD); `amd/crates/donnie-gpu/src/residency.rs:660-720` (trim do jaxe); `amd/crates/donnie-hle/src/lod_scale.rs`.
- Darner: `apps/darner/src/play.rs:56-258`; `crates/darner-gpu/src/title_window.rs`; `fileback.rs`; `pagebuf.rs`; `askcost.rs`; `heap_twin.rs`; `darner-hle/src/modules/kernel.rs:798-830`.

### 8.3 O que não deu para verificar

- Quanto de RAM a predefinição "Média" do Leila economiza de fato (ninguém mediu RAM; só desenhos e FPS).
- Se a reabertura do "aquecimento" do Leila vira uma partida separada no painel em algum caso (`_gameGap`); pela leitura do código, não.
- Se no Donnie NVIDIA e no AMD o mesmo `State` realmente grava em listas diferentes sem passar por `replay` (o que torna o item 1 necessário). O desenho do código (listas finas, `JOIN_PARTS`) indica que sim; a prova é o número de "did not close" nos logs.
- Se o `GlobalMemoryStatusEx` sem filtro no `amd/` (o NVIDIA tem o `TITLE_MEMORY` em `xmem.rs:3593-3610`; o AMD não tem esse shim) causa o mesmo "0 MB disponíveis" em sessões longas. Por isso não entrou no plano do AMD.
- O ganho de FPS do PGO e do `WAIT_SHARE` sozinho (os autores não publicaram).
- Os dados do painel podem misturar versões de cada port (o Darner muda de padrão quase todo dia).
