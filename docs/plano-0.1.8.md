# Plano do Donnie 0.1.8 (anotado em 03/12/2026, ainda não começado)

O dono pediu para deixar anotado e começar depois. Antes de começar: olhar no painel (aba VERSÕES) a 0.1.7 contra a 0.1.6 e a 0.1.5 — FPS em jogo, RAM do jogo, VRAM e a parte das partidas que caíram.

Detalhes, evidências e riscos de cada item: [estudo-leila-darner-sixmoon.md](estudo-leila-darner-sixmoon.md) (seções 4 e 5).

## Donnie NVIDIA (raiz)
1. **Rastreio de ligações por lista** (Darner `draw.rs` `follow_host_list`, commit 585394a): evita as listas recusadas pela placa (0x80070057, "a host command list did not close", report #19 do painel). Proposta: `DONNIE_HOST_LIST_TRACK`, ligado.
2. **Segurar a janela de memória enquanto o DLSS carrega** (Darner `DLSS_WINDOW_HOLD`): o jogo fechando na abertura com DLSS em PCs menores.
3. **Limite na prioridade das threads do jogo** (Darner `TITLE_PRIORITY_MAX=0`): quadros mais regulares (p99 55,6 → 50,5 ms no teste do Darner).
4. Do jaxe NVIDIA (ver também a nota de memória plano-donnie-017): **cópia cruzada de memória** (`JAXE_CROSS_COPY`, host/cross.rs) e **pool de buffers pequenos** (`JAXE_SMALL_BUFFER_POOL`, pool/small.rs); diagnóstico de desenhos descartados e travadas (drops.rs, host/frametime.rs).
5. Depois, numa versão só dele (maior): **espelhos da CPU em arquivo** (Darner `CARD_CPU_FILE`, vários GB a menos de commit).

## Donnie AMD (`amd/`)
1. **Proteção contra lista recusada** (`CLOSE_RECOVER`, que o Donnie NVIDIA já tem; `amd/.../host.rs` ainda encerra a partida).
2. **Rastreio de ligações por lista** (o mesmo do item 1 do NVIDIA; conferir antes se o mesmo estado grava em mais de uma lista).
3. **Devolver memória ao Windows aos poucos**, como o Leila (patch 0012), em vez do `EmptyWorkingSet` de uma vez nos PCs com até 20 GB (o Leila mediu travadas de 1 a 2 s).

## Não fazer agora
- A devolução de memória do Leila ligada por padrão no Donnie NVIDIA (melhora o número do painel, não a memória de verdade).
- `PAGE_BUFFERS`, `TEX_PARK` e o que os autores deixam desligado esperando teste.
- `BAKE_SETTLE` volta a vir ligado só se os números da 0.1.7 mostrarem que ela não era o problema.

## Pré-compilar menos vezes (Donnie + launcher)
O Donnie já guarda o que pré-compilou entre versões: as traduções dos shaders só mudam quando o tradutor muda (`crates/donnie-gpu/build.rs` tira uma impressão do `donnie-shader`, do `shader_cache.rs`, do `Cargo.lock` sem as versões próprias e do toolchain), e o `warm` pula os pipelines já feitos com a mesma impressão, o mesmo driver, a mesma placa e o mesmo caminho do programa. Mas o launcher pede "Donnie novo: refazer" a cada versão nova.
1. Donnie: `donnie_gpu::TRANSLATOR` (o `env!("DONNIE_TRANSLATOR")`) no `launcher-data`, campo `"translator"`.
2. Launcher: guardar o `translator` no `PreloadRecord` e, numa versão nova com o mesmo tradutor (e o mesmo driver), não marcar os shaders como desatualizados nem pedir o preparar antes de jogar.
Vale também para o Donnie AMD se o `amd/` tiver a mesma impressão do tradutor (conferir). Nos outros ports o launcher não tem como saber se o tradutor mudou.

## Carro acelerando com o clique (teclado e mouse)
Um caso visto em 03/12 (Discord): com "Teclado e mouse" ligado, o clique esquerdo acelerava o carro. Dirigindo, o mouse nativo manda o clique como RB (`overlay_mouse_mapping`, `gameinput.rs`) só se `mousehook::vehicle_seat()` disser `Driver`; se a leitura do assento não liga (`BASE` = 0, a mira nativa não instalada, ou um veículo que ela não reconhece), o clique fica como RT, que no carro acelera. Pedir o log da partida (procurar "vehicle seat state changed" e "native mouse hook not installed"). Proposta: avisar na tela e no log quando a mira nativa não instalar (hoje só `tracing::warn!`).

## Controle de PlayStation no Donnie AMD
O Donnie AMD (base jaxe) não lê o DualSense/DualShock direto: só XInput. O Donnie NVIDIA lê pelo `crates/donnie-hle/src/modules/gameinput/playstation.rs` (HID, USB e Bluetooth, com vibração; do VIscosity, GPL-3.0). Report #27 (03/12): DualSense funcionando só no Leila. Proposta: trazer o `playstation.rs` para `amd/crates/donnie-hle/src/modules/gameinput*` (conferir a estrutura do gameinput do jaxe), com XInput tendo prioridade como no NVIDIA.

## Do WelcomeToVice (fork do VIctory, GPL-3.0; estudo de 04/12)
O WelcomeToVice (github.com/oliedevofc/WelcomeToVice, v0.4.0) tem 229 ajustes que o Donnie não tem, quase todos de diagnóstico. Os ganhos de desempenho dele (listas em várias threads, texturas da água devolvidas, mostrar a textura só depois de enviada) o Donnie já tem. Nada aumenta o FPS. Para estudar, um por versão e desligado até os números mostrarem:
1. **Sombra nos cantos** (`VICTORY_AMBIENT_DEPTH`, `crates/victory-gpu/src/ambient.rs`; de TaynanGT 292adb5a8 em Fayberr/Victory-United, via ProjectLeonida/mandy c69d4284): a luz substituta lê a profundidade de verdade em vez do plano de stencil (sem isso, todo ponto fica a 1.000 m e não há sombra nas dobras). O `donnie-gpu/src/ambient.rs` não tem; o Donnie usa a luz substituta ligada (`DONNIE_AMBIENT=0.8`). Proposta: `DONNIE_AMBIENT_DEPTH`, desligado, testar em alguns PCs.
2. **Luz por voxels** (`VICTORY_VOXEL_LIGHT`, `voxlight.rs`): responde os raios que o jogo não acha com uma grade de voxels montada do que a tela mostra (seis grades de 128³ em volta do olho). ~0,4 ms da placa pelo README deles, mas guarda a grade na memória de vídeo: medir em placas de 8 GB antes. Só como opção desligada.
3. **Tetos de RAM**: `VICTORY_STREAM_POOL_MB` (o pool de streaming do jogo) e `VICTORY_WINDOW_BUDGET_MB` (cópias soltas de janelas da memória do jogo, só nas faixas de RAM alta). Sem medição deles; medir no Donnie antes de propor.

Não trazer: `VICTORY_RT_CORES` (ray tracing completo pelos núcleos RT: tira FPS, 31 → 29 numa RTX 5070) e `VICTORY_HELD_NEUTRAL` (o Donnie já tem as texturas borradas em vez de pretas, `DONNIE_PRESSURE_LEVELS`). O teleporte do menu F1 deles foi para o LDR Menu (lugares prontos).

## Medir as quedas igual em todos os ports (launcher; análise de 04/12)
O "caiu" do Donnie AMD subiu de 3,4% (0.1.1) para 19,1% (0.1.6) porque a 0.1.6 passou a escrever o relatório da queda no log da partida (commit 8174411, do Darner). Nos mesmos 60 PCs as partidas de 10 min subiram (26,7% → 32,4%): era medição. O jaxe/VIctory AMD grava as quedas só no `crashes.log`, que o launcher não lê. Antes de comparar o Donnie AMD com o VIctory AMD pelo "caiu": auditar onde cada port grava a queda e fazer o launcher ler todos igual (só medição, numa versão do launcher sem mudança de port).

## Do sixmoon 1.2.0 a 1.2.4 (estudo de 04/12; o Donnie é o sixmoon 1.1.7)
Painel, 7 dias: FPS parecido (Donnie 0.1.7 12,6 / sixmoon 1.2.3 13,2), mas o Donnie tem muito mais partidas curtas (59-64% com menos de 3 min, contra 39-41% no sixmoon 1.1.7 e 1.2.3) e menos de 10 min (15,8% contra 23-25%). O sixmoon 1.2.x cai mais que o 1.1.7 (18,4-18,8% contra 10,5%), então nem tudo dele é melhor. Em ordem, uma por versão:
1. **Economizar memória automático** (sixmoon 19051eb, `apps/sixmoon/src/play.rs` `auto_lean`): sem nada com 46 GB de RAM ou mais; `low` em placa com menos de 10 GB; `high` no resto. No Donnie o modo Desempenho põe `DONNIE_LEAN=1` (Médio: até 6 GB de cópias na placa) para todo mundo: numa placa de 8 GB enche a memória de vídeo e a placa para (report #32, RTX 5060 8 GB, modo Desempenho). Metade dos PCs do painel tem 8 GB. Junto: o launcher mostrar "Automático" em Economizar memória.
2. **Pipeline recusado por falta de memória refeito depois** (sixmoon 1.2.4, 50a6f3e: E_OUTOFMEMORY adiado e refeito até 120 vezes, em vez de recusado a partida inteira): objetos sumindo em placas cheias.
3. **Pré-compilar todos os pipelines conhecidos** (sixmoon 1.2.0: o `--preload` monta todos os do known-pipelines.bin, não só os das partidas anteriores; `--used` para o jeito antigo): menos travadas nas primeiras partidas, pré-compilar mais longo.
4. **Teclado numérico das portas** (1.2.4: `PAINTED_EVERY` ligado; textura pintada pelo jogo olhada a cada 4 quadros): os dígitos digitados sumiam depois de 20 s.

Medir antes (painel): os motivos de "fechou cedo" por port (hoje só o total: "tela preta" 60, "só testando" 16), para saber por que o Donnie tem tanta partida curta com o mesmo motor. Não trazer: o ray tracing RTX dele (desligado em todos os modos) e o "só NVIDIA" (o Donnie AMD é outro pacote). Conquistas e cheats (F4) são recursos dele; o LDR Menu já cobre os cheats no launcher.
