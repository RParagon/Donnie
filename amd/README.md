# Donnie AMD

O Donnie para placas AMD (RX 6000 ou mais nova), para o Launcher do Rafa. No launcher é o mesmo port Donnie: quem tem
placa AMD fica com este pacote, quem tem NVIDIA com o Donnie de sempre (a raiz deste repositório).

Base: o jaxe AMD (eikkapine/jaxe, branch `amd`), o port que mais funciona nas placas AMD pelo painel do launcher.
Créditos e licenças: [THIRD-PARTY.md](THIRD-PARTY.md). GPL-3.0: [LICENSE](LICENSE).

Compilar: `cargo xtask agility` (o Direct3D 12 novo, para o Windows 10) e depois `cargo build --release -p donnie`.
O pacote sai pelo workflow "Donnie AMD: versão".
