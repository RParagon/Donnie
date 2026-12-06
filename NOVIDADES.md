# Novidades do Donnie

## Próxima versão

## 0.2.2 e Donnie AMD 0.2.2
O que vale a pena do larp (mesma família de código, GPL-3.0). Tudo só vale para o jogo 1.0.2.1: em outra versão nada é mexido.
- O jogo não fecha mais sozinho enquanto os shaders estão sendo feitos. O jogo tem um vigia que fecha tudo quando acha que travou (30 segundos sem avançar). No começo de uma partida, ou ao chegar num lugar novo, o Donnie pode passar mais que isso fazendo shaders, e o vigia fechava o jogo achando que era trava. No Donnie AMD essas eram as quedas em +0x23cf683 e +0x2215c35. Agora, enquanto há shaders na fila e a fila anda, o Donnie avisa o vigia que o jogo está vivo. Se a fila parar de andar por 1 minuto, o aviso para e o vigia volta a julgar sozinho, então uma trava de verdade ainda fecha o jogo em vez de ficar congelado para sempre. Para desligar: `DONNIE_WATCHDOG_FEED=0`.
- O jogo não para mais por volta dos 15 segundos quando o Windows não entrega a saída de som. Quando o jogo não consegue abrir o dispositivo de som padrão, uma parte do áudio saía sem devolver uma trava, o som travava e o jogo parava pouco depois. Agora essa saída devolve a trava e o jogo segue rodando, sem som (o próprio jogo pode trazer o som de volta quando o dispositivo de som muda). Antes de mudar, o Donnie confere que os bytes do jogo são exatamente os esperados. Para deixar como o jogo tem: `DONNIE_AUDIO_UNLOCK=0`.
- Primeira pessoa no **F6** (Donnie e Donnie AMD). É a câmera de primeira pessoa do próprio jogo, que nenhum controle dele alcança: funciona a pé e no carro, com o corte preto rápido de quando o jogo troca de câmera. F6 de novo volta para a câmera de antes. Para começar já em primeira pessoa: `DONNIE_FIRST_PERSON=1`. Para o F6 não fazer nada: `DONNIE_FIRST_PERSON_KEY=0`.
- Mouse no mapa (Donnie, com o mouse nativo, que é o padrão). Com o mapa aberto, o cursor do mapa segue o mouse. Clique põe o marcador (ou escolhe o ícone embaixo do cursor), arrastar com o botão esquerdo ou do meio move o mapa, a rodinha dá zoom onde está o cursor e o botão direito volta. Para desligar: `DONNIE_MAP_MOUSE=0`. No Donnie AMD não entrou, porque ele não tem o mouse nativo em que isso se apoia.
- O que ficou de fora do larp, e por quê: dirigir no teclado o Donnie já tinha (W/S são acelerador e freio ao volante). O ajuste de ritmo do frame gen do larp corrige um marcador de ritmo que só o larp tem; o Donnie usa o do Streamline. As otimizações de CPU do larp mexem fundo no renderizador dele, que é diferente do nosso, e ficam para depois, com teste no jogo.

## Donnie AMD 0.2.1
- Duas decisões das versões passadas voltam atrás, porque foram tomadas com números que enganavam:
  - A textura cinza de espera volta para todos os tipos de vista (1D, 3D e cubo), como na 0.1.6 e na 0.1.7. A 0.1.8 desligou porque o Donnie AMD parecia cair quatro vezes mais que o VIctory AMD, mas a comparação não era justa: as quedas do VIctory AMD iam para um arquivo que o launcher só passou a ler em 04/12. Nos mesmos PCs, a 0.1.8 jogava menos tempo que a 0.1.7 (partidas de 10 minutos ou mais: 27% para 22%). Para desligar: `DONNIE_NEUTRAL_ALL_KINDS=0`.
  - O upscaler Automático volta a usar o FSR 4 nas RX 6000. A 0.2.0 trocou para o FSR 3 por números de PCs diferentes, mas nos mesmos PCs ela ficou mais lenta (16,3 para 15,2 fps). O FSR 3 continua no Upscaler para quem preferir.

## 0.2.1
- Correção de estabilidade. Pelo painel do Launcher do Rafa, nos mesmos PCs, as quedas dobraram na 0.1.9 (13% para 26%) e de novo na 0.2.0 (20% para 38%). Três mudanças, cada uma com uma chave no donnie-settings.txt para voltar como estava:
  - Janelas de memória que crescem (do sixmoon) desligadas de novo, como até a 0.1.9. Na 0.2.0 elas entraram junto com o salto das quedas, e a queda "a host command list did not close" dobrou. Para religar: `DONNIE_WINDOW_GROW=1`.
  - Economizar memória no Personalizado sem nada escolhido volta a ser desligado, como até a 0.1.8. Desde a 0.1.9 ele virava automático sem avisar: quem tinha escolhido Desligado (e quem usa os presets do launcher, que deixam o F1 no Personalizado) passou a economizar memória. Nos modos continua escolhendo pelo PC. Para o automático no Personalizado: `DONNIE_LEAN_AUTO_CUSTOM=1`.
  - Quando a placa recusa uma lista de desenho (a queda mais comum do Donnie), o jogo continua: uma lista vazia roda no lugar dela e, no pior caso, falta um pedaço de um quadro. O Donnie já tentava isso, mas reiniciando a lista que falhou, e o sixmoon 1.2.6 mostrou que essa lista nunca pode ser reiniciada: a tentativa falhava e o jogo fechava do mesmo jeito. Para fechar como antes: `DONNIE_CLOSE_RECOVER=0`.

## 0.2.0
- Mais estável, pelos números do painel do Launcher do Rafa (os mesmos PCs jogando as duas versões): a 0.1.9 caía em 23% das partidas, contra 11% na 0.1.8, e a partida média caiu de 8,3 para 4,4 minutos. Três correções:
  - Economizar memória automático em placa de 10 GB ou mais volta ao Médio, como até a 0.1.8 (a 0.1.9 punha o Alto, que deixa cópias e texturas ocuparem até 88% da placa e trouxe de volta as quedas por falta de memória). Placa de menos de 10 GB continua no Baixo. O Alto segue em F1 > VELOCIDADE para quem quiser.
  - Janelas de memória que crescem só quando precisam (do sixmoon 1.2.0): no teste do sixmoon, 1,7 GB a menos na placa de vídeo, com o mesmo FPS e a mesma imagem. Ajuda principalmente as placas de 8 GB.
  - Um shader que a placa recusa por falta de memória é feito de novo um pouco depois, em vez de ficar recusado até fechar o jogo (do sixmoon 1.2.4). Antes, um teclado de porta ou um efeito podia sumir pelo resto da partida.
- O modo Qualidade agora é 1440p com DLAA (sem upscale). Ele era 4K com DLAA, uma cena que não cabe nos limites de memória do próprio jogo, que parava sozinho (41 paradas em 18 PCs). A saída 4K continua no Personalizado.
- Seis modos no F1 (Imagem > Modo), como no Darner: Qualidade, Alto (1440p com DLSS Qualidade), Equilibrado (o que cabe no seu PC), Médio (1080p para 1440p com DLSS Equilibrado), Desempenho e o novo Leve, para placa fraca ou de 6 a 8 GB: Series S, DLSS Desempenho, sem geração de quadros (ela ocupa 1,5 a 2 GB da placa) e economia de memória Baixa. Pelo painel, o DLSS Ultra desempenho não dá mais FPS que o Desempenho (11,1 contra 12,1 numa RTX 3060), então o Leve economiza memória em vez de baixar mais a imagem.
- Donnie AMD: o upscaler Automático usa o FSR 3 nas RX 6000 (o FSR 4 continua nas RX 7000 e 9000). Nas RX 6000 o FSR 4 é a versão INT8 da AMD, mais lenta ali: uma RX 6600 fazia 8,1 fps com o FSR 4 e 11 a 13 com o FSR 3. Quem quiser o FSR 4 ainda escolhe ele.
- Modo: ao passar por um modo e voltar para Personalizado, as escolhas da pessoa voltam. Antes vinham os valores do modo e "padrão" em tudo.
- F3 apertado de novo abre "mais informações", no nível do sixmoon e do Darner: FPS médio e 1% mais lentos dos últimos 2 minutos, o modo, o limite de fps, a placa, o processador, a placa usando a RAM do PC, os shaders sendo feitos e avisos (placa cheia, RAM quase cheia, outros programas pesando, engasgos de shaders). Mais um F3 fecha.
- O cabeçalho do F3 tem o banner do Donnie bem leve ao fundo.
- O rodapé do F1 mostra só "Donnie"; créditos e licença ficam no README (e no texto de ajuda de FECHAR).

## 0.1.9
- Economizar memória automático, como no sixmoon 1.2.0: o Donnie escolhe pelo PC. Nada com 48 GB de RAM ou mais, Baixo com placa de vídeo de menos de 10 GB, Alto no resto. Antes, os modos Equilíbrio e Desempenho punham o Médio para todo PC com menos de 48 GB de RAM, e numa placa de 8 GB as cópias enchiam a memória de vídeo e a placa parava (report #32 do Launcher do Rafa: RTX 5060 8 GB no Desempenho). Vale também para quem já tinha o Médio gravado nesses modos. No modo Personalizado, a escolha da pessoa continua valendo (F1 > VELOCIDADE > Economizar memória: Automático, Desligado, Baixo, Médio ou Alto). O modo Qualidade continua sem economizar.
- O nível Baixo deixa na placa as janelas de memória que cabem nela (os 4 GB padrão), como no sixmoon 1.2.0: sem elas, uma placa de 8 GB lia tudo pelo barramento (7,3 fps no teste do sixmoon, contra 21,4).

## 0.1.8
- De volta ao jeito da 0.1.5 nas mudanças de memória e de travas que vieram do Darner na 0.1.6. Pelo painel, o FPS caiu da 0.1.5 (14,5 de verdade, 49 com geração de quadros) para a 0.1.6 e a 0.1.7 (12,5 e 36), e não dá para saber qual das cinco foi, porque entraram juntas. Elas continuam no Donnie, desligadas, e voltam uma por vez, só quando o painel mostrar que não custam nada: `DONNIE_HEAP_WINDOWS_USED=1`, `DONNIE_SLOT_EVICT_KEPT=1`, `DONNIE_NEUTRAL_ALL_KINDS=1`, `DONNIE_KEPT_APART=1`, `DONNIE_ALIAS_CHECK_UNLOCKED=1`.
- Ficam ligadas as correções de queda da 0.1.6 (saves, chamadas assíncronas, filas, shaders inválidos) e o motivo da queda no log da partida.
- Donnie AMD: a textura de espera para todos os tipos de vista (`DONNIE_NEUTRAL_ALL_KINDS`) volta a vir desligada, como na 0.1.1.

## 0.1.7
- "Pele sem ruído colorido" (F1 > SISTEMA) agora vem desligada. Ela faz a camada esperar a placa a cada pele montada, e depois da 0.1.6, que trouxe a opção ligada, o jogo ficou menos fluido para muita gente. O ruído que ela corrige é raro; quem vir pode ligar de volta no F1 (ou `DONNIE_BAKE_SETTLE=1`).

## 0.1.6
- Correções trazidas do Darner: saves do formato antigo que não dão para ler não são mais apagados; chamadas assíncronas que falham são limpas uma vez só; shaders de compute com dados inválidos são recusados em vez de derrubar o jogo; uma fila de envio não fica mais esquecida fora da lista de espera.
- Memória: janelas da memória do jogo lidas pelo heap contam como usadas (`DONNIE_HEAP_WINDOWS_USED`), espaços de textura postos de lado quando a memória enche (`DONNIE_SLOT_EVICT_KEPT`) e texturas de espera para todos os tipos de vista (`DONNIE_NEUTRAL_ALL_KINDS`).
- O motivo de uma queda vai para o log da partida (antes ficava só num arquivo à parte), e a perda da placa diz quantos envios ainda estavam nela. Por isso o Launcher do Rafa passou a contar quedas que antes não via.
- Avisos mais cedo de memória virtual quase no fim (`DONNIE_LOW_COMMIT_MB`, padrão 2048) e de Resizable BAR desligado.
- Menos espera entre threads ao devolver descritores (`DONNIE_KEPT_APART`) e ao conferir as páginas de um alias.

## 0.1.5
- Mais duas correções do Darner, sem custo de memória nem de fps:
  - um heap reserva de descritores que não pôde ser criado (com a memória de vídeo cheia) é tentado de novo, e o desenho espera até os dois heaps existirem (antes ligava só um, e a placa caía: "device removed"; do VIctory NVIDIA);
  - o pool de memória devolve ao driver os blocos que solta depois de largar a trava, inclusive antes de pedir um bloco novo (menos travadas das outras threads).
- Correção (em teste, desligada por padrão) para os piscos de pele preta e cartazes sem transparência com as listas finas: os envios de texturas e as atualizações do heap passam a seguir a ordem de envio das listas. Fica desligada porque um envio pode esperar até 50 ms; para ligar, use `DONNIE_THIN_UPLOAD_ORDER=1` e `DONNIE_THIN_HEAP_ORDER=1`. Trazida do Darner (PR #302).
- Donnie AMD: duas proteções que o Donnie NVIDIA já tinha: os espaços de descritor devolvidos só ao heap de onde saíram (um heap novo criado no mesmo lugar recebia de volta espaços em uso: manchas pretas), e a espera pela placa para quando ela cai, em vez de seguir como se o trabalho tivesse rodado.

## 0.1.4
- Correções trazidas do Darner (o VIctory NVIDIA com o nome novo), todas sem custo de memória nem de fps:
  - a janela de desenhos indiretos não lê mais além do fim dos argumentos, e os envios divididos fazem a preparação de antes do envio (risco de "device removed");
  - a memória do jogo não dá mais o mesmo número de página duas vezes em sessões longas;
  - a memória de rascunho da placa volta ao pool mesmo quando os lotes terminam fora de ordem (menos memória de vídeo presa);
  - os passes de tela entram na fila cedo (antes chegavam a esperar 104 s e o jogo fechava sozinho);
  - placas de vídeo com menos de 7,5 GB deixam 512 MB livres para o DLSS, o driver e a tela (numa RTX 4050 de 6 GB, de 3-13 para 10-18 fps).
- Ultrawide (F1 > SISTEMA, em teste): num monitor mais largo que 16:9 (21:9, 32:9), o jogo no tamanho do monitor, com o campo de visão e o HUD certos, sem as faixas pretas. Usa o mod VI-Ultrawide da comunidade (baixado uma vez, versão fixa e conferida), do mesmo jeito que o Donnie AMD. Pode quebrar o mapa do menu de pausa; num monitor 16:9 não muda nada.

## 0.1.3
- Donnie AMD: o pacote do Donnie para placas AMD (RX 6000 ou mais nova), na pasta amd/. A base é o jaxe AMD, o port que mais funciona nas AMD pelo painel do launcher (85% dos PCs jogam bem), com o nome e a marca do Donnie e a trava do launcher. Sai pelo workflow "Donnie AMD: versão", em releases donnieamd-v<versão> (não começam com "donnie-", para o launcher nunca oferecer o pacote AMD a quem tem NVIDIA).
- Aberto pelo Launcher do Rafa, o Donnie baixa sozinho, uma vez, os arquivos do FSR 3 da AMD quando a geração de quadros vai usar ele (antes ficava desligada sem aviso: "AMD's FSR 3 files were not found").
- "Comparar na placa de (KB)" (F1 > VELOCIDADE) ganhou 4, 8, 16 e 32 KB, pedido de um jogador.
- A aba CONTROLES voltou ao F1: "Teclado e mouse" (ligar e desligar dentro do jogo), sensibilidade do mouse, ícones de controle, câmera atrás do veículo, inverter e prender o mouse, e as teclas. São as mesmas opções que o CONFIGURAR do Launcher do Rafa mostra (ele lê a lista do próprio Donnie), então o jogo e o launcher batem.

## 0.1.2
- O painel de números (F3) também ganhou a cara do Donnie, com todos os números de antes: o cabeçalho "DONNIE PAINEL", a faixa rosa e laranja, os títulos com a marca laranja, o FPS grande na cor do desempenho e os gráficos dos últimos 2 minutos nas cores da marca.
- O mostrador de FPS (F1 > SISTEMA > FPS no canto da tela) ganhou a cara do Donnie: a faixa rosa e laranja, "DONNIE" e o número com a cor do desempenho (verde-água de 55 para cima, branco de 28, laranja de 18, rosa abaixo), e a geração de quadros em verde-água.

## 0.1.1
- F1 > VELOCIDADE > "Comparar na placa de (KB)": agora vai de 64 a 65536. Valores maiores deixam mais buffers na memória do PC (mais trabalho do processador, menos memória de vídeo), para testar quanto a CPU segura.

## 0.1.0 (beta 1)
O primeiro Donnie: a base do sixmoon 1.1.7 com o melhor dos outros ports e as correções que os dados do Launcher do Rafa apontaram. Cada mudança pode ser desligada por uma variável `DONNIE_*` (está entre parênteses).

**Quedas e travamentos nas NVIDIA ("device removed")**
- Dispatches de mais de 65.535 grupos rodam em partes nas placas de 32 lanes, dentro do limite do D3D12, sem perder pedaços da imagem (`DONNIE_SPLIT_DISPATCH`; do Whiplash).
- Shaders de mesh acima de 32 KiB são ligados ao shader de pixel por padrão (`DONNIE_MESH_LINK`; do Darner).
- O atlas de luz das partículas sai da forma que perdia a placa (`DONNIE_LIGHT_ATLAS_WIDE`; do Darner). Para testar: barreiras de grupo só onde todas as threads chegam (`DONNIE_WIDE_UNIFORM=1`, desligado nesta beta; do Whiplash).
- A espera de 32 bits respeita a máscara do jogo (`DONNIE_WAIT_MASK`; do Whiplash e do ReVIctory).

**Estabilidade em qualquer placa**
- O jogo não para mais por achar que passou do limite de memória em sessões longas (`DONNIE_TITLE_MEMORY`; do Darner).
- Uma lista de comandos que falha não encerra mais o jogo (`DONNIE_CLOSE_RECOVER`; do Darner).
- A corrida nas cópias write-combined, que corrompia dados, foi corrigida (`DONNIE_WC_TRACK`; do Whiplash).
- A thread do relay que morria congelava o jogo; agora vira um erro claro.
- Textura sem memória é tentada de novo depois de 500 ms (`DONNIE_TEXTURE_RETRY`; do Whiplash).
- Constantes desatualizadas depois de um corte de lista (`DONNIE_CUT_TABLES`; do Whiplash).
- 512 MB reservados abaixo de 4 GiB: com geração de quadros, o jogo fechava antes de abrir a janela (`DONNIE_LOW_SPARE_MB`; do VIctory NVIDIA, pelo foxhound).
- Pilha de 32 MiB nas threads que montam pipelines (`DONNIE_PIPELINE_STACK_MB`; do Whiplash).

**AMD**
- O compilador do driver (amdxc64) que cai ao montar um pipeline não derruba mais o jogo: o pipeline vai para a lista de pular (`DONNIE_COMPILER_GUARD`; do jaxe e do Whiplash AMD).
- Proteções para RDNA 4 no tradutor e o pipeline conhecido que derruba o driver das RX 9000 fica de fora (`DONNIE_SIZE_QUERIES_KEPT`, `DONNIE_RDNA4_LEAVE_OUT`; do jaxe).
- O dobro do heap de views: menos coisas sumindo em cenas cheias (`DONNIE_VIEW_HEAP_BITS`; do jaxe).

**Memória e PCs mais fracos**
- Pressão da memória compartilhada com a placa (o Windows dá a ela metade da RAM): menos quedas por falta de memória em PCs de 16 e 24 GB (`DONNIE_SHARED_PRESSURE`; do cool_fox).
- Limites de pressão pelo tamanho da RAM do PC (`DONNIE_PRESSURE_RELATIVE`; do foxhound).
- Com a VRAM cheia, texturas um pouco mais borradas em vez de pretas (`DONNIE_TEXTURE_MAX`, `DONNIE_PRESSURE_LEVELS`; do jaxe e do Whiplash AMD).
- O DLSS sem VRAM baixa o orçamento aos poucos, e a geração de quadros guarda um espaço (`DONNIE_DLSS_SHED`, `DONNIE_FRAMEGEN_RESERVE_MB`; do foxhound).
- Cuidados para PCs de 16 GB sem Resizable BAR (`DONNIE_SEGMENT_TIGHT`, `DONNIE_STAGING_MAX_MB`; do jaxe).

**Desempenho**
- Ritmo de quadros mais uniforme (`DONNIE_PRESENT_PACE`; do Darner).
- Menos espera na thread que envia para a placa (`DONNIE_SWEEP_THREAD`, `DONNIE_RESIDENT_AHEAD`; do Darner) e os padrões de espera do Darner.

**Imagem**
- Cenas pretas por NaN no HDR e shaders que rodavam demais com textura vazia (do Leila); pixels pretos no multiply-add legado (`DONNIE_LEGACY_MAD`; do Leila).

**O Donnie**
- Nome, ícone e pasta próprios (`%LOCALAPPDATA%\donnie`); abre e atualiza pelo Launcher do Rafa.
