# AET-197 — Janela maior dá mais espaço ao app

**Marco:** M07.5 · **Estado:** Em andamento · **Depende de:** AET-142, AET-172

## Problema

Relatado pelo mantenedor em 23/12/2026. Ao alargar a janela, o app não ganha espaço: o conteúdo aparece ampliado e a altura em pixels do app diminui. Num programa comum do Mac, e no Android em janela livre, uma janela maior mostra mais conteúdo.

Repetido no mesmo dia com o File Manager em paisagem. A janela larga mostra uma pasta e meia, com textos, botões e a barra de baixo ampliados. O esperado, nas palavras dele, é "crescer que nem um app cresce e se ajusta à tela": textos do mesmo tamanho e mais pastas na lista.

## Comportamento atual

Leitura de código em 23/12/2026.

- O display é fixo em 1080×2400 a 420 dpi (`src/core/app/display.rs`).
- `PresentationArea.canvas` (`src/platforms/macos/android_window.swift`) converte só a proporção da janela num tamanho dentro desse display. Uma janela larga vira 1080 de largura por uma altura menor.
- `change_size` (`window_session.rs`), `frame_extent` e o `FrameworkProbe` recusam um tamanho maior que o display.

Um app com recursos para telas largas nunca os usa. O Fossify Clock tem textos, botões e margens próprios em `sw600dp`, sem um layout separado de tablet.

## Recorte interativo (24/12) · ADR 108

O Core escolhe o perfil ao abrir a sessão interativa. Validar o mesmo layout inicial em app_worker e window_session. Manter a densidade por sessão, o limite de memória, a sequência de configuração e o recibo de apresentação. O apresentador e a entrada usam o mesmo retângulo. Controles locais em window_checks, frame_reader e fullscreen, seguidos de prova do File Manager e diferencial quando disponíveis. Comparar 300×667, 720×667, aumento proporcional, retorno, margens, entrada, limites inválidos e transição de 600 dp. Risco de recursos de aplicação usarem a configuração global. Reversão conjunta do perfil e da escolha do apresentador. Sem nova preferência no Settings ou CLI.

## Proposta original

O display passa a descrever a tela do Mac e a janela vira uma tarefa livre dentro dele, com a densidade fixa. O tamanho em pixels do app segue o tamanho da janela em pontos. A primeira janela continua com o formato de telefone.

Alternativa: manter o display e mudar só a densidade com o tamanho. Preserva as fixtures, mas o app veria a densidade mudar a cada arraste, o que o Android só faz ao trocar de tela.

## Correção após build 144

A pilha 89/98 de observeClose corresponde à rejeição de geometria no worker v6. Verificar as referências no executável final além do DEX. A captura do File Manager mostra uma área de 408×982 pontos, excedendo o teto anterior de 800 pontos. Provar 816×1964, 2880×1800, largura superior a 1200 e retorno, mantendo escala, entrada e validação do tamanho do arquivo. Ampliar só o limite da base, preservando o de painéis, e limitar a janela normal à região representável.

## Crescer depois de encolher (25/12/2026)

**Fato.** No perfil fixo do QuickCore, `resize 600 1000` seguido de `resize 600 1200` nunca apresenta o segundo tamanho. Repete em Calculadora e Notes, em Legacy e em Zephyr (`run-20261225-193522`, `193549`). O Core envia o pedido, o app refaz o layout e desenha com 600×1000.

**Causa, por leitura do nosso código e do AOSP `android-15.0.0_r1`.** A hipótese se confirma na leitura, e a correção funcionou em execução.

1. O pedido de tamanho chega como `Window.setLayout` (`FrameworkProbe.java`). A configuração da Activity só muda depois que o tamanho está na tela (`WindowSessions::sized`, `ActivityAuthority::change_size`).
2. `ViewRootImpl.relayoutWindow` (9191 a 9228) compara a `windowConfiguration` da Activity com a global da última resposta. Sem diferença, calcula o quadro sozinho e só avisa por `relayoutAsync`.
3. Nesse caminho, `WindowLayout.computeFrames` recebe os limites da Activity, ainda 600×1000, e ajusta o quadro a eles. Os 1200 pedidos viram 1000. Como o tamanho novo nunca aparece, a configuração também nunca muda.
4. Até `0.23.10+168` a global tinha os limites do display, como no r1 (`WindowState.getProcessGlobalConfiguration`). Numa janela reduzida havia diferença, e o app perguntava ao Core.

**Defeito que a `0.23.11+169` resolveu.** O ES File Explorer copia a configuração da Application para a Activity. Ela ficava igual à global, e o app calculava sozinho uma superfície de 4096×4096. Voltar à global do display reabriria isso.

**Correção na `0.23.39+197` (26/12/2026).** Quando a tarefa é menor que o display, a global da resposta mantém os limites da tarefa e sai com `WINDOWING_MODE_FREEFORM`. Difere da Activity pelo modo e da Application pelos limites, e o app pergunta nos dois casos. A Activity conserva o modo que tinha. Com a janela do tamanho do display, a resposta continua a original. Custo: o `relayout` da janela menor volta a ser síncrono, como antes da `+169`.

Testes escritos: `a_shrunk_window_asks_again_before_it_grows`, novo, e `relayout_reports_task_bounds_as_merged_global_config`, com duas verificações a mais.

**Segunda mudança, separada: `displayFrame` do `relayout`.** A janela base recebia o display inteiro. No r1, `WindowLayout.computeFrames` parte de `win.getBounds()`, e o app mede os menus com esse valor (`ViewRootImpl.getWindowVisibleDisplayFrame`, `PopupWindow.getMaxAvailableHeight`). Agora a resposta traz os limites da tarefa. Os limites de ±100000 ficam só para janela anexada com `FLAG_LAYOUT_NO_LIMITS`. Não limita o crescimento: na resposta síncrona o tamanho vem de `frame`, e `displayFrame` só serve a consultas do app. Entre o pedido e a configuração nova, um menu ainda é medido pelo tamanho anterior. A configuração força outro `relayout` (`ViewRootImpl.updateConfiguration`), que atualiza o valor. Origem na [AET-199](199-menu-em-tela-cheia.md). Também não compilada nem executada. Testes: `a_recreated_window_starts_with_the_size_of_its_activity` e `attached_dropdown_uses_the_resized_base_frame`, ampliados.

**Hipótese.** No perfil interativo a janela já nasce menor que o display, então crescer falharia desde o início, sem encolher antes.

**Risco em aberto, anterior a esta correção.** Numa troca de idioma, um `relayout` pode levar a sequência global nova antes da transação. O `ActivityThread` aplicaria então ao processo os limites da tarefa e, agora, o modo livre. Vem da `+169` e não foi observado.

**Também no Graphics Lab (26/12/2026).** Mesmo resultado com o app parado (`run-20261226-202800.2biIJLRz`) e animado, nas builds já enviadas (`-202502.uujD5mQD`, `-202529.PHy6NG7y`) e nos três caminhos de mistura da AET-213. Não depende de animação nem do compositor. O perfil também é o fixo.

- [x] Os testes passam com a correção e os de cada mudança falham sem ela (`run-20261226-213442.XbQP8WC6`).
- [x] Perfil fixo: 600×1000, 600×1200, 500×900 e 600×1334 no Graphics Lab, em Legacy e Zephyr (`-213351.RDQ6wnUn`, `-213401.a0sbtQq7`). Calculadora, Notes e Clock também cresceram nos dois motores.
- [ ] Sessão interativa, também sem encolher antes.
- [ ] Repetir o ES File Explorer, que não está no laboratório.

## Formato inicial e tamanho guardado (27/12/2026)

Pedido do mantenedor em 27/12/2026: abrir os apps em 16:9, não em 9:16, com tamanho próximo ao de um programa comum do Mac, e guardar o tamanho da janela.

**Hoje.** A janela sempre nasce com formato de telefone, 300×667 pontos no perfil fixo, e nada é guardado. O tamanho usado ao fechar se perde.

**Proposta. Implementada em 27/12/2026, ver a evidência abaixo.**

- Janela inicial em 16:9, calculada pela área livre da tela, com limites mínimo e máximo. Nada de tamanho fixo para todos os monitores.
- App que só aceita ficar em pé, ou que recusa redimensionar, abre na vertical, como o r1 decide em `TaskLaunchParamsModifier`. Deitar um app desses o deixaria esticado ou com barras.
- Guardar por app o último tamanho escolhido pela pessoa, no Core e não no apresentador. Tela cheia e tamanho imposto pelo sistema não substituem o escolhido.
- Ao reabrir, ajustar à tela atual: monitor removido ou menor não pode deixar a janela fora de alcance.
- Vale nos dois motores. Os perfis fixos de teste não mudam, para não invalidar as fixtures e as medições anteriores.
- **Settings › Display:** a pessoa escolhe o formato inicial, 16:9 (deitado, padrão) ou 9:16 (em pé). A CLI tem a mesma opção, sobre a mesma preferência do Core. O tamanho guardado de um app tem prioridade sobre a escolha geral.
- Settings e CLI também voltam um app ao tamanho inicial.

**O que foi feito.**

- O Core calcula o tamanho uma vez, em `display::opening`, e o entrega ao perfil da tela e à janela. Antes eram três constantes de 300×667.
- 16:9 usa até dois terços da largura e três quartos da altura da tela principal, com teto de 1280×720 pontos. 9:16 usa três quartos da altura, com teto de 450×800. O r1 usa 1064×600 dp para a janela livre deitada (`LaunchParamsUtil`). A nossa segue a mesma proporção e se ajusta ao monitor.
- A orientação da Activity inicial decide antes da preferência, como em `resolveOrientation`. `resizeMode` ainda não entra na decisão: app que recusa redimensionar e não declara orientação segue a preferência.
- O tamanho escolhido fica em `window-v1`, no `.aet` do app. Atualizar o app preserva, desinstalar apaga. O r1 guarda por componente em `LaunchParamsPersister`.
- A janela escreve oito bytes num arquivo sem nome a cada mudança e o Core lê uma vez no fim da sessão. Não há mensagem nem gravação em disco por quadro do arraste. Tela cheia e o formato imposto por um vídeo não são guardados.
- CLI: `aether display window [16:9|9:16]`, `size PACOTE`, `reset PACOTE`. Linguagem natural: `aether set window shape to 9:16`. Settings: Display › Window e o botão Reset na página do app.
- A janela em Rust (AET-211) abre no tamanho calculado, mas ainda não acompanha o arraste e por isso não guarda.
- Roteiros do laboratório seguem em 300×667, para as fixtures e medições anteriores continuarem válidas. `AETHER_AUDIT_OPENING=1` mede o produto.

[Evidência](evidencias/197/README.md).

**Risco.** Janela larga gasta mais memória por quadro e muitos apps de telefone só esticam. Medir memória e primeiro quadro antes de tornar padrão.

## Critérios de conclusão

- [ ] App redimensionável abre em 16:9 dentro da área livre, em tela comum e 4K. App só vertical abre na vertical. 16:9 provado numa tela de 2048×1332. 4K e orientação fixa só por teste de unidade.
- [x] Trocar entre 16:9 e 9:16 no Settings e na CLI vale na próxima abertura, com valor inválido recusado.
- [ ] Fechar e reabrir devolve o tamanho escolhido, por app. Registro ausente, corrompido ou de monitor removido cai no tamanho inicial. Provado com roteiro, falta arrastar com o mouse. Monitor removido só por teste de unidade.
- [x] Memória e primeiro quadro comparados com a janela de telefone, em ABBA.
- [ ] Ler `TaskLaunchParamsModifier`, `Task` e `DisplayPolicy` do r1 e decidir entre as duas propostas num ADR.
- [ ] Alargar a janela aumenta `screenWidthDp`, com textos e botões do mesmo tamanho na tela.
- [ ] File Manager numa janela larga: a lista mantém o tamanho de textos, ícones e botões, e a altura disponível decide quantas pastas cabem.
- [ ] Passar de 600 dp escolhe os recursos de tela larga, e voltar os desfaz, igual ao Android de referência em janela livre.
- [ ] App com orientação fixa ou que recusa redimensionar segue o que o r1 faz.
- [ ] Tela cheia, dois monitores com escalas diferentes e a volta ao tamanho original.
- [ ] Memória dos buffers medida no maior tamanho, com limite declarado.
- [x] Preferência de tamanho inicial avaliada no Aether Settings e na CLI.
- [ ] Baseline da M00 preservada.

## Evidência parcial · 24/12/2026

macOS 27.0, Swift 6.4, Rust 1.100.1, checkout em 7afa010a. A parte de android_window.swift entrou no commit paralelo 7afa010a durante a validação. A seleção do perfil pertence ao QuickCore interativo. Manter juntos a escolha do apresentador, o perfil, o leitor e o worker v7. O DEX foi gerado por javac --release 11 e d8 36.1.0, SHA-256 28a0547a855fa298c8bd93dd398583a4712656e951eb0be74e678dba11d2bf27 (dmt2Kg64). Reproduzir com tests/fixtures/framework-probe/build-direct.sh visual. O v6 permanece intacto.

- cargo check --offline --features bundled-runtime --bin aether passou (haAFubTA). Sem keystore a árvore paralela falhou em verify_for_storage no instalador. O teste de configuração isolado em d06fa7d6 passou (H28rpFCX).
- window_checks.swift --resize passou (Zgffv28i), incluindo 12 geometrias desktop simuladas e 30 transições legadas. A chamada inicial parou antes da geometria em UTType jpg (DqgVld4m). A opção --resize agora executa isoladamente, mantendo a verificação de tipos na chamada padrão. app_script.swift compilou (8ZwXJb8L).
- cargo test --offline --features keystore --lib display:: (BEgSXLYj) teve 195 aprovações e 11 falhas EPERM em shared_memory. Depois, o filtro desktop_ (QBe4e7Fv) confirmou 400×889 → 960×889 dp, retorno e limiar a 600 dp. O novo teste de admissão parou em shared_memory da fixture antes da verificação. frame_reader.c compilou, mas a prova parou na criação de shm (e8mwFQ8V).
- Próxima prova no host com memória compartilhada disponível. Usar app_script com snapshot inicial, resize 1440 1334, snapshot largo, resize 600 1334 e snapshot retorno. Conferir File Manager, interação, orientação, recursos, monitores e memória real. Sem prova visual, diferencial ou M00. Os 15,625 MiB são por quadro calculado, sem estimativa de memória total.

## Reteste da geometria do Material Files · 24/12/2026

No build 144, os executáveis debug e release ainda referenciavam o worker v6, que recusa larguras superiores a 1200. A pilha 89/98 corresponde a invalid window geometry. Não há pacote capturado para afirmar as dimensões exatas do evento fatal. A faixa vertical é consistente com 800 pontos de conteúdo centralizado numa janela de 982. O teto novo é 1920×1280 pontos. Mesmo passo de 2 pixels por ponto. Base máxima de 37,5 MiB por imagem, sem alteração no limite de painéis.

Worker v8 gerado com javac 25 e D8 36.1.0 (DI7dHVWf). SHA-256 785c0c7cf82b243b35df55084165dddda55362140c741d0010c221bd0e38816c. Teste local da condição Java extraída do fonte 12/12 (paeAcUfa), sem ART. window_checks --resize (5DnMmC3q) aprovou 18 geometrias desktop em 1×/2× e 30 transições legadas, inclusive controles C de tamanho, margens e retorno. frame_reader.c compilou (maPvyoLg). Pendente abrir me.zhanghai.android.files no host, conferir resize 816 1964, resize 1440 1334, resize 2880 1800 e volta a 600 1334, com recibo, clique, barra inferior e ausência de exceção Java.

Compilações locais 0.22.6+145 com cargo build --offline --locked --features keystore --bin aether, debug (aKIlvwWT) e --release (KYcPkFE1). Ambos referenciam visual-worker-v8 e o digest do DEX gerado, sem referência v6/v7. Teste Rust desktop_resize_preserves_density_height_and_resource_thresholds aprovado (RX8V9Ndj). Nenhum processo pessoal reiniciado.

## Tamanho definido pelas telas · 24/12/2026

Pedido do mantenedor. Consultar CoreGraphics uma vez, antes do vínculo interativo. Calcular o máximo por eixo dos monitores ativos, incluindo telas em retrato, sem somar origens. O Core entrega o mesmo perfil à Activity e ao apresentador. Não consultar em headless nem durante o arraste. Registrar o custo no diagnóstico. Sem cache persistente no Settings até existir evidência de custo. Preservar o último perfil conservador na ausência de WindowServer. Limitar o fio pelo campo de largura de 13 bits e validar dimensões e bytes no transporte. Provas de 4K lógico, 4K Retina, rotação, entrada inválida, monitor ausente e retorno. Reverter o conjunto se a projeção inicial ou o transporte divergir.

### Bloqueio em tela cheia · sessão b57870703f263bb764153eb65fb88ed7

preview.stdout confirma 2044×2028 no quadro 101. O pedido 2256×2078 não recebe confirmação. graphics-allocator.stderr registra 18.751.872 bytes alocados, activity-probe.stderr registra erro -129, falha de dequeue e parada do HWUI. Binder e ashmem recusavam regiões gráficas maiores que 16 MiB mesmo com concessão do alocador até 64 MiB. Unificar a verificação de bytes gráficos no limite do alocador, preservando direitos, recibos e orçamento global. O transporte GL limita uma transferência a 64 MiB. Selecionar escala por sessão antes da abertura e ajustar dpi junto, evitando exigir 126,6 MiB por quadro em 4K lógico.

### Reteste com perfil por monitor · macOS 27.0

O ADR 108 substitui os tetos anteriores. Uma chamada CGGetActiveDisplayList no início do QuickCore interativo, seguida de CGDisplayBounds por tela (até oito). A sonda isolada ZoztpeO5 retornou status 0 e zero telas sob sandbox. Sem medição válida de custo no desktop. No host, registrar display points e query_us com log de terminal. Sem cache. Mudanças de resolução ou nova tela maior que a projeção inicial podem exigir nova sessão. O modo 1× prioriza cobertura quando não cabe 2× no transporte.

- MxBd59YT, Swift 6.4, window_checks --resize. Passaram os tamanhos do incidente, tela cheia simulada, 4K lógico e em retrato, testes negativos e retorno. App script e leitor C compilados (653Mervc, w8LQ9fcj).
- 5jumL5iR, Rust 1.100.1, quatro testes de projeção, densidade, agregação e bytes de buffer passaram. O teste desktop_window_starts_inside continua bloqueado por shm e foi excluído dessa repetição seletiva. Não houve reteste integrado com memória compartilhada.
- 6zndtyKj e 01To8pup, worker v10, javac 25 e D8 36.1.0. SHA-256 aa054724058d09451b03452da6b3a9fca908603a0cb307f81a6bce3f86c9bb73. 17/17 controles da condição Java extraída. O DEX e o app real não foram executados na sandbox.
- Confirmar em sessão nova o recibo do tamanho final no preview.stdout e ausência de falhas de alocação, dequeue e HWUI no activity-probe.stderr. Não usar a imagem anterior como confirmação do build novo.

Build local 0.22.7+146, cargo build --offline --locked --features keystore --bin aether, debug cGuSbrOf e --release J1b9NYVd aprovados. Referência v10 e digest conferidos nos dois executáveis.

## Monitor conectado durante a sessão, arraste e zoom · 24/12

O perfil da abertura limitava a janela a telas já presentes. Manter reserva lógica do transporte independente do tamanho da janela, atualizar o limite da janela ao mudar de monitor e reavaliar a amostragem em 4K lógico. Conservar dp por ponto com densidade correspondente, mesmo no retorno. Preservar validação e recibos. Durante o arraste, ancorar no alto à esquerda, usar a cor do quadro vigente enquanto aguarda e conferir entrada nas bordas. Preferência de zoom global no Core, CLI e Settings > Display. Quatro escolhas (100 padrão, 125, 150, 200), aplicadas a novas sessões interativas. Provar persistência, rejeição de valor inválido, 4K, retorno, densidade e recorte legado. Não mudar headless nem reinstalar apps pessoais.

### Build local 147 · 0.22.8 sobre ba975b80 · 24/12

O limite da sessão passou a representar a capacidade de transporte (4096×4096), sem alocação antecipada. A janela usa a tela atual e recebe mudanças de configuração do AppKit. Uma sessão iniciada em 2× usa 1× quando a tela ou a área de conteúdo ultrapassa 2048 pontos em qualquer eixo e volta ao reduzir. Uma sessão que iniciou em 1× mantém a escala. A Activity recebe a densidade correspondente pelo canal de configuração após o quadro, inclusive quando a dimensão física coincide. O tamanho lógico dos controles é escolhido em Display. Durante o arraste, a origem do último quadro permanece no topo à esquerda e o fundo usa a mediana de cinco amostras da borda direita. Isso reduz o contraste da transição, mas não cria conteúdo antes de o Android desenhar.

- Swift 6.4, window_checks --resize (T2eQ8QM0). Projeção simulada de 1470×956 para 3840×2160 e volta, escala do quadro, origem na espera e limites. Rust 1.100.1, cargo test --features keystore --lib desktop_ -- --skip desktop_window_starts_inside (dFvFadfl), cinco testes passaram, incluindo largura em dp nas quatro densidades. A prova com memória compartilhada permanece bloqueada.
- CLI debug oyLV9A8b e release 8zXkudr4, com keystore. Teste com HOME temporário jaD7f57v confirmou padrão 100, ida e volta pelos quatro níveis, rejeição de seis entradas inválidas e preservação do valor. Settings QGZrYsG8 14 testes, bundle kwZbBd9V, assinatura ad hoc verificada YNig9LTs. A cópia em /Applications segue no 119. O bundle local usa o ícone ICNS de contingência.
- Pendente teste físico. Abrir em display interno, conectar 4K após a abertura, arrastar, maximizar, clicar nas bordas, restaurar e voltar sem reiniciar. Conferir foco, escala e latência da atualização, inclusive em fundo escuro. Verificar cada zoom escolhido em Settings na próxima abertura. Sem instalação no Mac, sem diferencial ou M00.

## O aplicativo mede a janela · 28/12/2026

A Activity recebia o tamanho da janela, e o `Application` recebia a reserva de 4096×4096. Um app que mede por ele desenhava grande demais: a imagem de um artigo da Wikipedia ocupava 1638 pixels de altura numa janela de 1334.

- No r1 o processo segue a configuração da sua última Activity (`WindowProcessController.registerActivityConfigurationListener`). O Aether passa a fazer o mesmo na abertura, no redimensionamento e na troca de idioma.
- `DisplayInfo.appWidth` e `appHeight` são a parte da tela que os apps têm. Aqui é a janela. Sem isso, os recursos do `Application` voltavam a 4096 quando uma `WebView` entrava. Quem ouve a tela recebe `EVENT_DISPLAY_CHANGED`.
- `getRealSize` e os modos continuam com o tamanho da reserva.

Prova com [`metrics-probe`](../tests/fixtures/metrics-probe): 4096×4096 antes da primeira Activity, 600×1334 depois. O redimensionamento só tem teste de unidade. Falta comparar com o Android de referência.

## Redimensionar com um diálogo aberto · 28/12/2026

O Core segura o tamanho novo enquanto há um diálogo e o entrega quando ele fecha. Provado com a Fossify Gallery, em 16:9, zoom 150 e Zephyr: pedido de 1900×1250 com o diálogo na tela, quadro do app nesse tamanho logo depois do "Cancel". No Android o app e o diálogo mudam na hora. Fica para o compositor da [AET-213](213-zephyr-compositor.md), que passa a compor as duas janelas juntas.
