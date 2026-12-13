<p align="center"><img src="docs/marca/donnie-header.jpg" alt="Donnie" width="100%"></p>

# Donnie

**O port do Launcher do Rafa.** O Donnie roda a versão de Xbox Series do jogo no PC, a partir do **seu próprio dump** (nenhum arquivo do jogo vem com ele), e abre pelo [Launcher do Rafa](https://github.com/RParagon/Launcher-do-rafa), que baixa, configura, pré-compila e acompanha cada partida.

## O objetivo

Ser o port com mais compatibilidade e menos quedas, em qualquer PC. O Donnie junta o melhor dos ports da mesma família e aplica as correções que os dados do Launcher do Rafa (milhares de PCs) mostraram. Cada melhoria entra numa versão beta e só vira padrão se o painel mostrar que melhorou.

## Como ele funciona

- **Abre pelo Launcher do Rafa.** O launcher passa `LAUNCHERDORAFA_DONNIE=1`; aberto de outro jeito, o Donnie avisa e fecha (`DONNIE_DEV=1` libera para quem desenvolve). É uma escolha de distribuição: o código é GPL-3.0 e continua aberto.
- **Pasta própria:** `%LOCALAPPDATA%\donnie` (ou `DONNIE_HOME`): cache de shaders, configurações, logs e saves.
- **Configurações:** variáveis `DONNIE_*` e o arquivo `donnie-settings.txt` (o menu F1 e o launcher usam o mesmo).
- **Atualiza pelo launcher.**

## Donnie AMD

O Donnie também tem um pacote para placas AMD (RX 6000 ou mais nova), na pasta [amd/](amd/): a base é o jaxe AMD, o port
que mais funciona nas AMD pelos dados do launcher, com a marca e a trava do Donnie. No Launcher do Rafa é o mesmo port
Donnie, com a troca NVIDIA / AMD. Sai pelo workflow "Donnie AMD: versão", em releases `donnieamd-v<versão>`.

## Donnie Alpha

O Donnie Alpha é o terceiro pacote, na pasta [alpha/](alpha/): desde a 2.0.0 a base é o **VODKA v0.7.0** (skuza; um
fork do larp, LarpCity), fixado por commit e por SHA-256, com as correções do larp e do Clancy (ka1qux) que o VODKA não
tinha, as do próprio Alpha e o visual do Donnie. Precisa de processador com AVX2.
Sai para NVIDIA e AMD pelo workflow "Donnie Alpha: versão", em releases `donniealpha-v<versão>`. O Donnie beta e o
Donnie AMD não mudam.

## Compilar

Windows, com o Rust da versão de `rust-toolchain.toml`:

```
cargo build --release --locked -p donnie      # target\release\donnie.exe
cargo test --workspace --locked
```

A versão para o launcher sai pelo workflow **Donnie: versão** (Actions): compila, monta `donnie-<versão>-windows.zip` e publica a release com o código-fonte. O guia técnico do código está em [AGENTS.md](AGENTS.md); as mudanças de cada versão, em [NOVIDADES.md](NOVIDADES.md).

## Créditos

O Donnie é trabalho derivado, sob a mesma licença, dos ports da família VIctory: começou do [sixmoon](https://github.com/srmooon/sixmoon) do srmoon, que vem do foxhound. Veja [CREDITOS.md](CREDITOS.md). O menu F1 mostra só "Donnie" no rodapé; o aviso da licença fica no texto de FECHAR, na aba AÇÕES.

## Marca

Logo, ícone e artes em [docs/marca](docs/marca). Paleta: rosa `#FF2F93`, violeta `#7A3FFF`, verde-água `#24D6C5`, laranja `#FF8A2A`, branco `#F7F3E8`, azul-noite `#0E0B2A`.

## Licença

GPL-3.0 ([LICENSE](LICENSE)). Nada do jogo é guardado aqui (`docs/asset-policy.md`).
