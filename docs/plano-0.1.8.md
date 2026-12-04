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
