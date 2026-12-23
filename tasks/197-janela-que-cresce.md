# AET-197 — Janela maior dá mais espaço ao app

**Marco:** M12 · **Estado:** Planejada · **Depende de:** AET-142, AET-172

## Problema

Relatado pelo mantenedor em 23/12/2026. Ao alargar a janela, o app não ganha espaço: o conteúdo aparece ampliado e a altura em pixels do app diminui. Num programa comum do Mac, e no Android em janela livre, uma janela maior mostra mais conteúdo.

Repetido no mesmo dia com o File Manager em paisagem. A janela larga mostra uma pasta e meia, com textos, botões e a barra de baixo ampliados. O esperado, nas palavras dele, é "crescer que nem um app cresce e se ajusta à tela": textos do mesmo tamanho e mais pastas na lista.

## Comportamento atual

Leitura de código em 23/12/2026.

- O display é fixo em 1080×2400 a 420 dpi (`src/core/app/display.rs`).
- `PresentationArea.canvas` (`src/platforms/macos/android_window.swift`) converte só a proporção da janela num tamanho dentro desse display. Uma janela larga vira 1080 de largura por uma altura menor.
- `change_size` (`window_session.rs`), `frame_extent` e o `FrameworkProbe` recusam um tamanho maior que o display.

Um app com recursos para telas largas nunca os usa. O Fossify Clock tem textos, botões e margens próprios em `sw600dp`, sem um layout separado de tablet.

## Proposta, sem decisão

O display passa a descrever a tela do Mac e a janela vira uma tarefa livre dentro dele, com a densidade fixa. O tamanho em pixels do app segue o tamanho da janela em pontos. A primeira janela continua com o formato de telefone.

Alternativa: manter o display e mudar só a densidade com o tamanho. Preserva as fixtures, mas o app veria a densidade mudar a cada arraste, o que o Android só faz ao trocar de tela.

## Critérios de conclusão

- [ ] Ler `TaskLaunchParamsModifier`, `Task` e `DisplayPolicy` do r1 e decidir entre as duas propostas num ADR.
- [ ] Alargar a janela aumenta `screenWidthDp`, com textos e botões do mesmo tamanho na tela.
- [ ] File Manager numa janela larga: a lista mantém o tamanho de textos, ícones e botões, e a altura disponível decide quantas pastas cabem.
- [ ] Passar de 600 dp escolhe os recursos de tela larga, e voltar os desfaz, igual ao Android de referência em janela livre.
- [ ] App com orientação fixa ou que recusa redimensionar segue o que o r1 faz.
- [ ] Tela cheia, dois monitores com escalas diferentes e a volta ao tamanho original.
- [ ] Memória dos buffers medida no maior tamanho, com limite declarado.
- [ ] Preferência de tamanho inicial avaliada no Aether Settings e na CLI.
- [ ] Baseline da M00 preservada.
