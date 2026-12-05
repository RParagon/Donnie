# .ldr: o que o LDR CLI lê do Donnie

O [LDR CLI](https://github.com/RParagon/Launcher-do-rafa/tree/main/ldr-cli) é a ferramenta de terminal do Launcher do
Rafa para melhorar o Donnie aos poucos e com segurança. Esta pasta é a parte dele que fica junto do código (cada
mudança aqui passa por PR, como o código):

| Arquivo | Para quê |
|---|---|
| `release.toml` | o que conta como **medição** (o que o launcher lê para contar quedas e FPS) e os trechos de código que são mudança de comportamento sem ser chave; o `ldr release checar` usa |
| `medicao.toml` | as versões em que a forma de medir mudou: o `ldr avaliar` não compara o "caiu" através delas |
| `experimentos/<id>.toml` | os experimentos A/B: uma mudança atrás de uma chave `DONNIE_*`, testada às cegas pelos testers antes de virar padrão. `[para]` (opcional: `familias = [...]` e `vram_max_gb`) limita o sorteio aos PCs do alvo. Ideias para os próximos: [docs/ideias-dos-forks.md](../docs/ideias-dos-forks.md) |

## O caminho de uma mudança

1. **Código**: a mudança entra atrás de uma chave nova e **desligada** (`asked_for!("DONNIE_X")`), com o `//!` do
   porquê e o crédito `(From dono/repo sha)`.
2. **Experimento**: `ldr experimento novo <id> --chave DONNIE_X=1 --objetivo quedas` cria o arquivo aqui
   (`estado = "rascunho"`). `ldr experimento validar` confere contra o código (o CI também).
3. **Versão de teste**: `ldr release checar`, depois o workflow "Donnie: versão" com `canal = teste`
   (`donnieteste-v<versão>`: o launcher não vê; só os testers, pelo `ldr instalar --canal teste`). O experimento
   passa a `estado = "teste"`.
4. **Testers**: `ldr jogar --auto` sorteia o lado (A = como hoje, B = a mudança), não diz qual foi, mede a partida e
   manda para o painel numa tabela só dos testes (fora do `/recomenda` e das contas públicas).
5. **Decisão**: `ldr experimento resultado <id>` junta PC a PC quem jogou os dois lados e diz `aprovar`, `reprovar`,
   `atencao` ou `faltam_dados` (quedas, partidas de 10 min ou mais, FPS no mesmo PC, nota às cegas).
6. **Padrão**: aprovado, a chave vira ligada (ou entra no `donnie play`) numa versão estável que muda **só isso**.
   `estado = "aprovado"`. Um dia de dados depois, `ldr avaliar <versão>` confere nos mesmos PCs do painel.
