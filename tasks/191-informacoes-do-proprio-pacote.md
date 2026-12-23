# AET-191 — O que o app pergunta sobre o próprio pacote

**Marco:** M07 · **Estado:** Concluída · **Depende de:** AET-190 · **Destrava:** AET-154

## Problema

`getPackageInfo` só respondia sem componentes, permissões nem certificados. Qualquer outro pedido lançava `UnsupportedOperationException`. Telas de "sobre", bibliotecas de permissão e de verificação de assinatura fazem exatamente esses pedidos. Outras consultas simples, como `getPackageUid`, `getReceiverInfo` e `getInstallSourceInfo`, eram transações desconhecidas, e o app lia zero ou nulo.

## Plano

| Contrato | Resposta | Onde |
| --- | --- | --- |
| `GET_ACTIVITIES`, `GET_RECEIVERS`, `GET_SERVICES`, `GET_PROVIDERS` | Os componentes habilitados, pelos mesmos geradores das consultas por classe | `package/app_components.rs` |
| `GET_PERMISSIONS` | As pedidas, com o estado vigente da sessão, e as declaradas | `permissions`, `package/app_components.rs` |
| `GET_SIGNATURES`, `GET_SIGNING_CERTIFICATES` | O certificado do APK admitido, relido do bloco de assinatura | `package/settings/signing.rs` |
| `getPackageUid`, `isPackageAvailable`, `getTargetSdkVersion`, `getReceiverInfo`, `getInstallerPackageName`, `getInstallSourceInfo`, `getApplicationEnabledSetting`, `isInstantApp` | Só sobre o próprio pacote | `package/authority.rs` |

**Regra.** Um componente que o Aether não modela recusa a lista inteira. Ele nunca some em silêncio.

**Riscos.** Uma permissão concedida no meio da sessão precisa aparecer na consulta seguinte: o estado vem da autoridade da Activity a cada pedido. **Alternativa descartada.** Guardar as permissões na abertura, porque envelhecem. **Reversão.** Voltar às flags anteriores.

**Fora daqui.** `GET_CONFIGURATIONS`, `GET_GIDS`, `GET_INSTRUMENTATION`, pacotes de terceiros e a chave pública de `SigningInfo.getPublicKeys`, que o Android serializa em Java.

## Critérios de conclusão

- [x] As linhas novas da Services Probe iguais ao Android de referência, ou declaradas.
- [x] Os 14 apps do marco respondem ao pedido completo sobre si mesmos, ou a recusa está registrada.
- [x] Concessão durante a sessão aparece na consulta seguinte. Outro pacote e flag não modelada continuam recusados.
- [x] Clippy e suíte limpos.

## Resultado · 22/12/2026

Vinte e quatro linhas `packages.*` da Services Probe, nos dois sistemas, em [evidencias/191](evidencias/191/): 22 iguais.

- **Diferenças.** `getPublicKeys` devolve nulo, e a tela de toque segue ausente de propósito.
- **Os 14 apps.** Todos os manifestos produzem a resposta completa. Quatro eram recusados pelo Aether, e o motivo valia também para abrir essas telas:

| App | Tela | Causa corrigida |
| --- | --- | --- |
| Clock You | `AlarmActivity`, `TimerAlertActivity` | `launchMode="singleInstance"` não era aceito |
| Calculator++ | `FloatingCalculatorActivity` | O mesmo |
| Unitto | `InvisibleActionTrampolineActivity` | O mesmo |
| Fossify Clock | `ReminderActivity` | `taskAffinity=".ReminderActivity"`, que o r1 aceita |

- **`singleInstance`.** A sessão tem uma única tarefa, então a tela entra nela em vez de ganhar outra. `getTaskId` e a separação de tarefas divergem do Android. Nenhuma dessas telas foi aberta com janela ainda.
- **Concessão durante a sessão.** Coberta por teste unitário sobre a mesma autoridade que responde ao diálogo.
- **Continuam recusados.** `GET_GIDS`, `GET_CONFIGURATIONS`, `singleInstancePerTask`, atividade desabilitada pedida com `MATCH_DISABLED_COMPONENTS` e provedores fora do perfil privado.
- **Suíte.** 1199 aprovados, 0 falhas, 19 ignorados (`run-20261222-210445.c7voe9MH`). Os 14 apps abriram com a tela bloqueada, sem erro fatal.

### Provedor com authority em recurso

`android:authorities="@string/…"` agora vale o texto do recurso, quando há um só e sem qualificador, como `getNonConfigurationString`. Antes o app inteiro era recusado. Entre os APKs locais, Material Files, AntennaPod e VLC usam essa forma, além dos apps de sistema Contacts e LatinIME. O Material Files passou desse ponto e para na causa seguinte. Os outros dois já paravam por outro motivo ([catálogo](154-catalogo-de-compatibilidade.md#catálogo)). Suíte: 1202 aprovados, 0 falhas (`run-20261222-212021.p0jx003F`).
