# Donnie

**O port do Launcher do Rafa.** O Donnie roda a versão de Xbox Series do jogo no PC, a partir do **seu próprio dump** (nenhum arquivo do jogo vem com ele), e é feito para abrir pelo [Launcher do Rafa](https://github.com/RParagon/Launcher-do-rafa), que baixa, configura, pré-compila e acompanha cada partida.

## De onde ele vem

O Donnie começa do **[sixmoon](https://github.com/srmooon/sixmoon)** do **srmoon** (GPL-3.0), com todo o histórico e os créditos dele. O sixmoon saiu da mesma base que o Victory e os outros ports da família (foxhound, cool_fox, jaxe/VIctory AMD, ReVIctory, VIctory xmem, Leila). Por isso as correções de um podem ir para o outro.

Por que o sixmoon como base: pelos dados do Launcher do Rafa (14 dias, 3 mil PCs), é o port com **menos quedas** (4,2% das partidas, contra 8,4% do Victory NVIDIA), roda em NVIDIA e AMD e já tem DLSS, geração de quadros (DLSS e FSR 3), ray tracing nativo e economia de memória.

## O que muda

- **Abre pelo Launcher do Rafa.** O launcher passa `LAUNCHERDORAFA_DONNIE=1`; aberto de outro jeito, o Donnie avisa e fecha. (`DONNIE_DEV=1` libera para quem desenvolve.) É uma escolha de distribuição: o código é GPL-3.0 e continua aberto.
- **Pasta própria:** `%LOCALAPPDATA%\Donnie` (cache, configurações, logs, saves), separada da do sixmoon.
- **Atualiza pelo launcher:** o `update` do sixmoon não baixa nada por cima.
- Os nomes internos (crates `sixmoon-*`, variáveis `SIXMOON_*`) ficam iguais aos do sixmoon de propósito: as correções novas dele entram sem retrabalho.

## O plano

1. **Fundação:** a base, a compilação no GitHub, o pacote e a integração no launcher (beta).
2. **Correções que os dados já mostraram:** as quedas e os erros que o painel do launcher aponta em cada port, trazidos para cá.
3. **O melhor de cada port:** o ritmo de quadros do jaxe (melhor FPS em AMD), a economia de memória do xmem, as correções do Victory NVIDIA, ReVIctory e Leila, o que for melhor em DLSS e geração de quadros do foxhound. Uma melhoria por vez, numa beta, e só vira padrão se o painel mostrar que melhorou.
4. **Compatibilidade ampla:** perfis por placa, memória de vídeo e RAM a partir dos dados reais (16 GB, AMD, Intel Arc, notebooks).

As mudanças de cada versão ficam em [NOVIDADES.md](NOVIDADES.md). O README original do sixmoon está em [docs/sixmoon-README.md](docs/sixmoon-README.md); o guia técnico do código, em [AGENTS.md](AGENTS.md).

## Compilar

Windows, com o Rust da versão de `rust-toolchain.toml`:

```
cargo build --release --locked -p sixmoon      # target\release\sixmoon.exe (o pacote o chama de donnie.exe)
cargo test --workspace --locked
```

A versão para o launcher sai pelo workflow **Donnie: versão** (Actions), que compila, monta `donnie-<versão>-windows.zip` e publica a release com o código-fonte.

## Licença

GPL-3.0, como o sixmoon ([LICENSE](LICENSE)). Nada do jogo é guardado aqui (`docs/asset-policy.md`).
