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
- **Correção estrutural (Android 15 r1 `Gravity.apply` + `Gravity.applyDisplay`).** Em [dialog.rs](file:///Users/italomatos/developer/miscelaneous/aether/src/subsystems/android/display/window_session/dialog.rs):
  - Extraída `anchored_axis` que aplica `DISPLAY_CLIP_VERTICAL` / `DISPLAY_CLIP_HORIZONTAL` (clipando frames que intersectam `[0, parent]` em vez de recusar) e deslocamento quando `FLAG_LAYOUT_NO_LIMITS == 0`, mantendo rejeição de âncoras totalmente fora de `parent`, tamanhos inválidos (`0`, `> 16384`) e offsets fora do limite.
  - Expandido `TYPE_APPLICATION_SUB_PANEL` para gravidades LTR válidas (`0x33`/`0x35`/`0x53`/`0x55`), `WRAP_CONTENT`/`MATCH_PARENT`, popups com `NO_LIMITS == 0` e flags de layout seguras (`FLAG_LAYOUT_IN_SCREEN`, `FLAG_LAYOUT_INSET_DECOR`, `FLAG_FULLSCREEN`, `FLAG_DIM_BEHIND`), preservando bloqueio de `FLAG_SECURE`, `FLAG_SCALED`, `FLAG_NOT_TOUCHABLE` e `FLAG_NOT_TOUCH_MODAL`.
  - Aplicado recorte `DISPLAY_CLIP_*` também em `menu_geometry`.
- **Evidências (`0.22.4+143`).**
  - Novo teste `fullscreen_landscape_overflow_menu_clips_and_returns_cleanly` em [tests.rs](file:///Users/italomatos/developer/miscelaneous/aether/src/subsystems/android/display/window_session/tests.rs) validando menu de 1512 px em `1080×675`, `y = -40` puxado por `tryFitVertical`, retorno de tela cheia (`1080×2400`) com menu aberto, foco/dispensa e controles negativos.
  - Suíte `keystore`: **1337 aprovados, 0 falhas, 20 ignorados** (`run-20261224-164812.Z3ZFYwdb`).
  - Build release `aether 0.22.4 (build 143)` (`run-20261224-165014.qm3gh567`) e dashboard **55 aprovados** (`run-20261224-165114.yOcXOJm8`).
  - Lançamento real de `org.fossify.notes` em `--regime quickcore` (`run-20261224-165130.Xc8pR1oJ`, saída `0`, sem `SIGABRT`/exceções).

## Validação visual interativa (25/12/2026 · 0.23.15+173)

- `run-20261225-144256.cEIteo92` (`activity-85f520396515f0f16e94f79676bea5de`, `target/release/aether-audit-172`): digitou `fsmenu`, entrou em tela cheia nativa (`points=2048x1286`), retornou (`points=300x667`), `exit=0`, `complete=true`, `fatal: []`, `refused: []`.
- `run-20261225-144408.YxoYxtUH` (`activity-e4e010a3a03ea6e2383e7edc214cf428`): abriu menu de três pontinhos em `600×1334` (`0-5-menu-normal.png`: `Share`…`About`), redimensionou para `600×400`, abriu o menu recortado (`0-13-menu-short.png`: `Share`…`Open file`), entrou em tela cheia nativa com o menu aberto (`0-16-menu-fs.png`, `points=2048x1286`, `drawable=600x400`), saiu de tela cheia com o menu aberto (`0-19-menu-restored.png`, `points=300x240`), `exit=0`, `complete=true`, `fatal: []`, `refused: []`, `input_ms p50=75.8 ms / p95=99.1 ms`.
- Resta para encerrar a AET-199: confirmar os menus dos demais apps do M07 em tela cheia, aviso de certificado do VLC (`AET-204`) e baseline M00 no encerramento do marco.
