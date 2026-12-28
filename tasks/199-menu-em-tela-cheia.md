# AET-199 — Menu do Fossify Notes derruba o app em tela cheia

**Marco:** M07.5 · **Estado:** Em andamento · **Versão:** 0.16.1+130 · **Depende de:** AET-172, AET-187

## Relato

Do mantenedor, em 23/12/2026, com o app instalado, build 119 (0.15.0). Ele pediu para investigar no fim do M07.5.

1. Abrir o Fossify Notes e escrever numa nota.
2. Maximizar pelo botão verde da janela.
3. Clicar nos três pontinhos.

O app encerrou. Pilha do painel de erro:

```
java.lang.reflect.InvocationTargetException em main
  at java.lang.reflect.Method.invoke(Native Method)
  at FrameworkProbe.main(FrameworkProbe.java:177)
Caused by: java.lang.UnsupportedOperationException
  at android.os.Parcel.createExceptionOrNull(Parcel.java:3254)
  at android.os.Parcel.readException(Parcel.java:3151)
  at android.view.IWindowSession$Stub$Proxy.relayout(IWindowSession.java:1457)
  at android.view.ViewRootImpl.relayoutWindow(ViewRootImpl.java:9262)
  at android.view.ViewRootImpl.performTraversals(ViewRootImpl.java:3667)
```

O launcher não usa `-l`, então não há registro da sessão além desta pilha.

## O que se sabe

O Aether recusou um `relayout` com `EX_UNSUPPORTED_OPERATION`. O app não trata essa resposta e cai. Em `window_session.rs`, o `relayout` responde assim em cinco casos: mudança de política do diálogo, mudança do tipo da janela, janela escondida, limites do diálogo e superfície do diálogo maior que o teto de bytes.

**Outro caso, corrigido (27/12/2026).** O Gmail original caía com `hidden window`. [Janela escondida pelo app](#janela-escondida-pelo-app-27122026).

**Hipótese, sem prova.** O menu recebe um tamanho ou posição que não cabe na janela depois de maximizada.

## Critérios de conclusão

- [ ] Reproduzir com `-l`, com e sem texto escrito, em tela cheia nativa e com a janela só ampliada.
- [ ] Causa identificada pelo texto da recusa, e o mesmo pedido comparado com o Android de referência.
- [ ] Correção pelo contrato do `relayout`, sem condição por app, com teste que falha antes.
- [ ] Menus dos outros apps do M07 abertos em tela cheia.
- [ ] Voltar da tela cheia com o menu aberto.
- [ ] Baseline da M00 preservada.

## Implementação de 24/12/2026 (0.16.1+130)

- **Causa das Activities em formato de diálogo (`unsupported window bounds`).** `Window::frame_extent` tratava apenas janelas `TYPE_BASE_APPLICATION` em tela cheia (`MATCH_PARENT`) ou redimensionamento top-left após o primeiro layout. Uma Activity com tema de diálogo (`WRAP_CONTENT`, tamanho menor que a tela, `Gravity.CENTER`/`NO_GRAVITY`/`BOTTOM`/`START|TOP`, `FLAG_DIM_BEHIND`) era recusada no primeiro `relayout` com `EX_UNSUPPORTED_OPERATION`.
- **Posicionamento e dimensionamento (Android 15 r1 `WindowLayout` / `Gravity.apply`).** Em `src/subsystems/android/display/window_session/dialog.rs` foram adicionados `is_dialog_activity`, `supported_activity`, `gravity_axis` (perfil hosted LTR, com `START`/`END`, `CENTER`/`NO_GRAVITY`, `TOP`/`BOTTOM`, `FILL`, offsets `x`/`y`, margens, `FLAG_DIM_BEHIND`, `surface_insets`, escala de compatibilidade e clamp quando `FLAG_LAYOUT_NO_LIMITS` está ausente) e `activity_geometry`.
- **Activity subjacente preservada.** Em `src/subsystems/android/display/window_session.rs`, `window_authority.rs`, `surface_flinger.rs` e `surface_flinger/presentation.rs`:
  - Quando uma Activity em formato de diálogo é adicionada logo após `PUSH_ACTIVITY` sobre uma base viva do mesmo processo e pacote, a base é restaurada visível (`show_base` + foco de cena sem notificar o app pausado), o dreno pendente é cancelado (`Queue::restore`), e a nova Activity é composta acima dela como `scene::Dialog` com `z = 1`, `frame_origin`, `dim` e foco/entrada.
  - Ao remover a Activity em formato de diálogo (`REMOVE`), a base subjacente permanece pausada até `POP_ACTIVITY`, que executa o retorno normal (`uncover`).
  - Quando não há base subjacente (Activity de diálogo standalone), o `relayout` aceita `activity_geometry`, devolve `client_frame` posicionado e marca `floating = true` para que `sized(...)` não comunique ao `ActivityAuthority` que a tela inteira encolheu para o tamanho do diálogo.
  - Recusas de `dialog bounds` e `unsupported window bounds` passam a incluir apenas parâmetros numéricos (`size`, `x`/`y`, `gravity`, `flags`, `requested`, `limit`/`parent`).
- **Controles e testes.** Adicionados em `window_session/tests.rs`:
  - `dialog_activity_geometry_follows_android_gravity_and_bounds` (incluindo controles negativos para `FLAG_SCALED`, `alpha != 1`, `dim > 1`, `measured = 0`, margem `NaN`, e regressão garantindo que resize top-left comum não vira diálogo).
  - `standalone_dialog_activity_centers_and_resizes_without_changing_activity_config`.
  - `dialog_activity_preserves_underlying_activity_focus_and_return`.
  - `cargo test --lib display`: 213 aprovados, 0 falhas.
  - `cargo test --all-targets --no-fail-fast`: 1060 aprovados, 0 falhas, 3 ignorados.
  - `cargo test --features keystore --all-targets --no-fail-fast`: 1317 aprovados, 0 falhas, 20 ignorados (`run-20261224-112611.7gAIYAY7`).
- **Pendente para fechar a AET-199.**
  - Validação visual interativa em tela cheia nativa no macOS (maximizar e abrir os três pontinhos nos apps do M07) e baseline M00 no encerramento do marco.

## Implementação de 24/12/2026 (0.22.4+143)

- **Causa raiz do crash do menu em tela cheia (`dialog bounds`).** Ao maximizar pelo botão verde numa tela 16:10, o `android_window.swift` redimensiona a janela base para `1080×675` (`parent.bottom = 675`). O menu de três pontinhos (`TYPE_APPLICATION_SUB_PANEL`, `gravity = START|TOP|DISPLAY_CLIP_VERTICAL = 0x1080_0033`) do Fossify Notes possui 22 itens (altura medida `> 675`), fazendo `y + height > parent.bottom`. Em `dialog.rs`, `axis(..., anchored: true)` recusava `end > parent` e `offset < 0` retornando `None`, levando `IWindowSession.relayout` a lançar `EX_UNSUPPORTED_OPERATION` — exatamente a pilha relatada.
- **Correção estrutural (Android 15 r1 `Gravity.apply` + `Gravity.applyDisplay`).** Em [dialog.rs](../src/subsystems/android/display/window_session/dialog.rs):
  - Extraída `anchored_axis` que aplica `DISPLAY_CLIP_VERTICAL` / `DISPLAY_CLIP_HORIZONTAL` (clipando frames que intersectam `[0, parent]` em vez de recusar) e deslocamento quando `FLAG_LAYOUT_NO_LIMITS == 0`, mantendo rejeição de âncoras totalmente fora de `parent`, tamanhos inválidos (`0`, `> 16384`) e offsets fora do limite.
  - Expandido `TYPE_APPLICATION_SUB_PANEL` para gravidades LTR válidas (`0x33`/`0x35`/`0x53`/`0x55`), `WRAP_CONTENT`/`MATCH_PARENT`, popups com `NO_LIMITS == 0` e flags de layout seguras (`FLAG_LAYOUT_IN_SCREEN`, `FLAG_LAYOUT_INSET_DECOR`, `FLAG_FULLSCREEN`, `FLAG_DIM_BEHIND`), preservando bloqueio de `FLAG_SECURE`, `FLAG_SCALED`, `FLAG_NOT_TOUCHABLE` e `FLAG_NOT_TOUCH_MODAL`.
  - Aplicado recorte `DISPLAY_CLIP_*` também em `menu_geometry`.
- **Evidências (`0.22.4+143`).**
  - Novo teste `fullscreen_landscape_overflow_menu_clips_and_returns_cleanly` em [tests.rs](../src/subsystems/android/display/window_session/tests.rs) validando menu de 1512 px em `1080×675`, `y = -40` puxado por `tryFitVertical`, retorno de tela cheia (`1080×2400`) com menu aberto, foco/dispensa e controles negativos.
  - Suíte `keystore`: **1337 aprovados, 0 falhas, 20 ignorados** (`run-20261224-164812.Z3ZFYwdb`).
  - Build release `aether 0.22.4 (build 143)` (`run-20261224-165014.qm3gh567`) e dashboard **55 aprovados** (`run-20261224-165114.yOcXOJm8`).
  - Lançamento real de `org.fossify.notes` em `--regime quickcore` (`run-20261224-165130.Xc8pR1oJ`, saída `0`, sem `SIGABRT`/exceções).

## Validação visual interativa (25/12/2026 · 0.23.15+173)

- `run-20261225-144256.cEIteo92` (`activity-85f520396515f0f16e94f79676bea5de`, `target/release/aether-audit-172`): digitou `fsmenu`, entrou em tela cheia nativa (`points=2048x1286`), retornou (`points=300x667`), `exit=0`, `complete=true`, `fatal: []`, `refused: []`.
- `run-20261225-144408.YxoYxtUH` (`activity-e4e010a3a03ea6e2383e7edc214cf428`): abriu menu de três pontinhos em `600×1334` (`0-5-menu-normal.png`: `Share`…`About`), redimensionou para `600×400`, abriu o menu recortado (`0-13-menu-short.png`: `Share`…`Open file`), entrou em tela cheia nativa com o menu aberto (`0-16-menu-fs.png`, `points=2048x1286`, `drawable=600x400`), saiu de tela cheia com o menu aberto (`0-19-menu-restored.png`, `points=300x240`), `exit=0`, `complete=true`, `fatal: []`, `refused: []`, `input_ms p50=75.8 ms / p95=99.1 ms`.
- Resta para encerrar a AET-199: confirmar os menus dos demais apps do M07 em tela cheia, aviso de certificado do VLC (`AET-204`) e baseline M00 no encerramento do marco.

## Revisão da causa por leitura (26/12/2026)

Fontes: código atual, commit do relato (`479a058f`, 0.15.0+119) e AOSP `android-15.0.0_r1`. Nada foi compilado nem executado.

**Fatos**

1. **O runtime informa ao app uma área maior que a janela.** Em `window_session.rs:1878-1890`, o `relayout` síncrono da janela base devolve `displayFrame = whole(full)`, o display inteiro. Era igual no build 119. No r1, `WindowLayout.computeFrames` parte dos limites da janela (`outDisplayFrame.set(windowBounds…)`), e `DisplayPolicy.layoutWindowLw` passa `win.getBounds()`.
2. **O app mede o menu com esse valor.** `ViewRootImpl.getWindowVisibleDisplayFrame` lê `mTmpFrames.displayFrame`. `PopupWindow.getMaxAvailableHeight` e `findDropDownPosition` usam o resultado. Um menu medido assim pode ser mais alto que a janela.
3. **No build 119, a recusa era certa quando o menu passava da borda.** O `axis(…, anchored)` de `dialog.rs` devolvia `None` com `end > parent`, e o `relayout` respondia `EX_UNSUPPORTED_OPERATION`. O r1 não recusa o pedido por posição.
4. **A correção de 24/12 cobre o recorte vertical, não a origem.** O `displayFrame` continua errado. No modo desktop o display reservado tem 4096×4096 (`display.rs`).
5. **Resta uma recusa equivalente na horizontal.** `anchored_axis` termina em `None` quando o popup passa da borda, não tem `DISPLAY_CLIP_HORIZONTAL` e tem `FLAG_LAYOUT_NO_LIMITS`. O `ListPopupWindow` sempre pede `setIsClippedToScreen(true)`, que liga essa flag, e o `PopupWindow` só acrescenta o recorte vertical. Exemplo: `x=400`, largura 515, janela de 600.

**Correções ao registro anterior**

- O texto da recusa da sessão do relato não foi guardado. `dialog bounds` vem da leitura. Os "22 itens" e os `1080×675` não têm evidência de sessão. A 420 dpi, itens de 48 dp têm 126 px, e seis já passam de 675 px.
- As provas de 25/12 não repetem o relato. `cEIteo92` não abriu menu. `YxoYxtUH` abriu o menu antes da tela cheia, e o `drawable` ficou em 600×400. Falta maximizar e **depois** abrir o menu.

**Hipótese:** a sessão do relato caiu por esse caminho. É a única das cinco recusas que depende do tamanho da janela e da medida do menu, fora o teto de bytes da superfície.

### Mudança proposta (arquivos de outra frente, não aplicada)

A. `window_session.rs`, `relayout`. `bounds` já existe na função:

```rust
display_frame: if attached && window.flags & 0x200 != 0 {
    /* ±100_000, como hoje */
} else {
    whole(bounds)
},
```

`InsetsState::for_display` fica como está: no r1 ele descreve o display.

B. `dialog.rs`, `anchored_axis`. Trocar a recusa final pelo deslocamento para dentro da janela, também com `NO_LIMITS`, e usar o mesmo caminho quando o popup recortável estiver todo fora. O r1 deixaria o popup sair da janela. O Aether o traz para dentro porque a janela do Mac é o limite visível. Isso muda os controles `x = -1` (`anchored_geometry_limits_the_frame_and_offsets_the_shadow`) e `y = 700` (`fullscreen_landscape_overflow_menu_clips_and_returns_cleanly`), que hoje exigem a recusa. Exige decisão registrada. Tamanho zero e valores acima de 16384 continuam recusados.

Testes que falham antes:

- A: em `a_recreated_window_starts_with_the_size_of_its_activity`, conferir que o `displayFrame` do `relayout` (`bytes[28..44]`) é `whole(expected)`. Com 1080×1640, hoje vem 1080×2400.
- B: `dialog::geometry` com `x=400`, medida 515×294, `flags=0x41860200`, `gravity=0x10800033` e pai 600×400. Hoje devolve `None`. Esperado: `left=85`, `right=600`.

### Experimento que decide

Com `-l`: abrir o Notes, escrever, maximizar, esperar `activity-authority: window size`, e só então tocar nos três pontinhos. Repetir com a janela apenas ampliada. No build 119, `dialog bounds` com `requested` mais alto que `parent` confirma a hipótese. `dialog surface` ou outra recusa a derruba. No build atual, o menu deve abrir. Depois de A, a altura pedida deve caber na janela sem recorte.

## Janela escondida pelo app (27/12/2026)

Encontrado no Gmail original, entre a tela de contas e a caixa de entrada. Lido no r1 em `WindowManagerService.relayoutWindow`.

| Situação | Android 15 r1 | Antes | Agora |
| --- | --- | --- | --- |
| Janela pede `INVISIBLE` ou `GONE` | Perde a superfície e o foco, sem erro | Recusa, o app caía | Igual ao Android para diálogo, menu e janela ainda não mostrada |
| Janela volta a `VISIBLE` | Recebe outra superfície | Não chegava aqui | Outra superfície e o foco |
| Tela que volta já abrindo outra, sem se mostrar | Pode ser coberta | O Aether esperava o desenho dela para sempre | Coberta na hora |
| Tela que abre outra antes do próprio primeiro quadro | A próxima entra depois da pausa, sem esperar desenho (`TaskFragment.completePause`) | Esperava um desenho que podia não vir | Coberta logo depois da pausa desde a `0.23.57+215`. Um quadro atrasado dela não aparece |

**Limite.** Esconder a tela base que está visível ainda é recusado, com o motivo no registro. Nenhum app do laboratório fez isso até agora.

**Prova.** Testes `a_hidden_dialog_gives_the_focus_back_and_returns_with_another_surface`, `an_activity_that_stays_hidden_can_be_covered_and_a_late_one_cannot` e `drawing_waits_for_the_surface_and_a_hidden_window_gets_none`. Suíte `keystore` inteira: 1535 aprovados, 0 falhas, 22 ignorados (`run-20261227-214851.l4sVRbEt`). Percurso real no [Gmail](evidencias/235/README.md#primeira-vez-do-começo-ao-fim). Sem comparação com o Android de referência.

## Tela sem desenho e fechamento com pergunta aberta (0.23.55+213)

**Tela sem desenho.** Encontrado na Play Store original. A primeira Activity tinha superfície, mas foi pausada antes do primeiro quadro, e a segunda nunca entrava. Teste `an_activity_that_drew_nothing_can_be_covered_and_its_late_frame_stays_hidden`. Na loja, uma abertura falhou antes da correção.

A `0.23.55+213` corrigiu só metade. O gerenciador de janelas passou a aceitar a troca, mas a autoridade das Activities ainda só a pedia depois de um quadro na tela. As duas aberturas da loja que passaram nela tinham desenhado a tempo. O AntennaPod mostrou a falha: a `SplashActivity` dele não desenha nada. Na `0.23.57+215` a troca é pedida logo na pausa. Uma janela com quadro a caminho responde ocupada, e o aviso do quadro tenta de novo. AntennaPod e Play Store abriram três vezes em três.

**Fechamento.** Com uma pergunta de permissão aberta, `--hold` não fechava a janela: `performClose` não age sobre janela com folha. Mesmo estado, uma execução de cada, com a Fossify Gallery recém-instalada no laboratório:

| Build | Pergunta na tela | Resultado |
| --- | --- | --- |
| 211 | Sim | Não fechou. Falha depois de 77 s |
| 213 | Sim | Fechou em 11 s, sem erro |

`aether stop` já fechava nesse caso.

**Prova.** Suíte `keystore`: 1539 aprovados, 0 falhas, 22 ignorados (`run-20261227-224945.QDMJAL3i`). Sem comparação com o Android de referência. Não verificado: o tempo de abertura dos apps que passam por uma tela intermediária.

## Tela translúcida mostra a de baixo (0.23.67+225)

Uma Activity com tema translúcido ou flutuante aparecia sobre preto. No r1 ela não cobre a de baixo (`ActivityInfo.isTranslucentOrFloating`), que só é pausada e continua visível.

- O tema declarado no manifesto decide, com os estilos pais do APK e os 51 estilos públicos da plataforma (`package/theme.rs`).
- A de baixo mantém a janela, recebe `onPause` e, na volta, só `onResume`. Quando uma terceira cobre as duas, ambas recebem `onStop`.
- Três falhas corrigidas junto: a tela em formato de diálogo que abria outra ficava esperando sem fim, a volta pedia de novo um foco que a de baixo já tinha, e o quadro de uma janela já escondida era recusado. Neste caso o buffer não voltava, e o app ficou 16 s preso.

**Limites.**

- Só duas imagens são compostas. Uma segunda translúcida sobre a primeira mostra preto no lugar das de baixo. O mesmo acontece ao voltar de uma terceira tela para a translúcida, porque a de baixo dela continua parada. No Android todas aparecem.
- A leitura do tema ignora as variantes de noite e de tamanho.

**Prova.** [`see-through-probe`](../tests/fixtures/see-through-probe), build reproduzível. Toda a pilha (abrir, voltar, reabrir, translúcida sobre translúcida, opaca sobre translúcida, translúcida sobre opaca) em dois roteiros com fotos, `rc=0`, com a ordem do ciclo de vida lida no registro do app. No AntennaPod, o cartão de um podcast abre sobre o resultado da busca. Suíte `keystore`: 1568 aprovados, 0 falhas, 22 ignorados (`run-20261228-065127.R8zsrWUO`). Nove apps do laboratório reabertos sem falha fatal. Sem comparação com o Android de referência.

## Diálogo grande e balão antes do primeiro quadro (0.23.69+227)

Duas quedas vistas pelo mantenedor em 28/12/2026.

**Markor, depois do "Done".** Com zoom de 150% e janela 16:9, a pergunta de permissão pede uma superfície de 2704×1584. O teto era de 16 MiB por diálogo, e o `relayout` respondia `EX_UNSUPPORTED_OPERATION`. O teto agora é o da maior janela, 4096×4096, com 256 pixels de sombra de cada lado. Vale nos três pontos que o conferem: `scene.rs`, `window/packet.rs` e `frame_reader.h`. A memória usada continua sendo a que o diálogo pede.

**Play Store, ao redimensionar.** A Activity é recriada e abre um balão antes de desenhar o primeiro quadro. O Aether exigia a janela dona na tela. O r1 (`WindowManagerService.addWindow`) exige só que ela exista. Agora o balão é aceito e aparece depois da dona.

**Prova.** As duas quedas foram reproduzidas no laboratório com as mesmas mensagens. Depois da correção, Markor passa do "Done", abre os arquivos com a permissão e muda de tamanho. A loja aguentou duas rodadas de 14 e 15 mudanças, e antes caía na quarta. Teste: `a_popup_of_a_window_that_has_not_drawn_waits_for_it`. O teste dos cursores exigia a recusa antiga e foi alinhado ao r1. Conferências da janela em Swift: `rc=0`.

**Não verificado.** Tamanho visual do diálogo do Markor sobre a tela dele: o fundo aparece quase preto enquanto a pergunta está aberta.

## Menu ancorado além da borda (0.23.70+228)

O ⋮ da tela de abas da Wikipedia pede o menu em x=602 numa janela de 600. A conta anterior à primeira medida recusava a âncora fora da janela, e o app caía em `addToDisplayAsUser`. No r1 `Gravity.applyDisplay` leva o menu para dentro, e a nossa conta já fazia isso depois da medida. Agora faz nas duas.

**Prova.** Queda reproduzida três vezes no laboratório. Depois da correção o menu abre inteiro. Teste: `an_anchor_past_the_edge_moves_inside_before_and_after_the_measure`. Suíte `keystore`: 1573 aprovados, 0 falhas, 22 ignorados (`run-20261228-091920.eVKG7yKZ`).

**Aberto.** Popup com `FLAG_LAYOUT_NO_LIMITS` fora da janela continua recusado, e no Android ele aparece cortado. O mesmo vale para um popup com recorte (`DISPLAY_CLIP_*`) todo fora da janela, que no Android fica invisível.
