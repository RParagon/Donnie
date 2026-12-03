# Créditos e licenças (Donnie AMD)

O Donnie AMD é o pacote do Donnie para placas AMD (RX 6000 ou mais nova), feito para o Launcher do Rafa. É GPL-3.0,
como os projetos de onde vem. Os direitos de cada parte continuam com quem a fez.

## De onde vem (GPL-3.0)

- **jaxe AMD** (eikkapine, branch `amd`): a base inteira deste pacote. https://github.com/eikkapine/jaxe/tree/amd
- Marvisak/VIctory (o projeto original): https://github.com/Marvisak/VIctory
- RAZDA4A-XEN: https://github.com/crossducking/RAZDA4A-XEN
- E os forks que o jaxe AMD cita: hazza, LibsMQG/hle-d3d12-amd, VIctory-RX7600 e OP-lite.

O que o Donnie mudou: o nome, a trava "só abre pelo Launcher do Rafa" (`apps/donnie/src/gate.rs`), as cores da janela
do port e as versões, que chegam pelo launcher. O resto segue o jaxe AMD; as melhorias do Donnie ficam no NOVIDADES.

## No pacote

| Parte | Onde | Licença |
|---|---|---|
| AMD FidelityFX SDK (loader, upscaler e geração de quadros) | `fidelityfx\*.dll` | licença do AMD FidelityFX SDK (estilo MIT, redistribuição permitida, sem engenharia reversa); texto em `fidelityfx\AMD-FidelityFX-SDK-LICENSE.md` |
| Runtime do Microsoft D3D12 Agility SDK | `D3D12\D3D12Core.dll` | termos de redistribuição do Agility SDK (sem modificar, só com o programa) |
| mimalloc (Microsoft) | dentro do `donnie.exe` | MIT |
| Crates do Rust | dentro do `donnie.exe` | MIT / Apache-2.0 e outras permissivas; veja o `Cargo.lock` |

Código-fonte desta versão: o `donnie-amd-v<versão>-source.zip` da release (GPL-3.0, seção 6).
