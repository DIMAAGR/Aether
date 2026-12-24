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
  - Reproduzir manualmente o aviso de certificado no VLC e o menu dos três pontinhos em tela cheia no Fossify Notes com o build 130 (`-l`) para confirmar se o Fossify Notes compartilha a causa ou emite `dialog bounds` com parâmetros numéricos específicos.
  - Verificar regressões visuais nos apps do M07 e preservar a baseline M00.
