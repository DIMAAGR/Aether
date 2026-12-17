# AET-139 — Validar autorização e prontidão protegida

**Em andamento** · Pós-M06 · Identidade, IVold e Keystore · depende de AET-133.

## Implementação

Rastrear IKeystoreAuthorization e o chamador de onDeviceUnlocked. Vincular disponibilidade de CE à prova real do ambiente e à política de chave. Preservar DE e Direct Boot. Invalidar por morte, reset ou troca de ambiente antes de reutilizar o volume.

## Matriz e aceite

Comparar chave autorizada e chave que exige autenticação ausente, recusa cruzada, morte no desbloqueio e reabertura. Exigir zero operação protegida sem prova e zero autorização antiga após revogação. Não sintetizar token.

Aplicar o [protocolo comum e reversão](../docs/research/consolidacao-pos-m06.md#saída-do-pós-m06). Registrar falhas, condições e métricas por tentativa antes de decidir.

## Interrupção na primeira instalação

O [controle de 16/12/2026](evidencias/139/recovery-17deab895d.jsonl) recusou a recuperação e bloqueou preparo e reabertura. O diagnóstico de campos sem valores confirmou android_id intacto, inclusão de accessibility_enabled e nas_settings_updated e atualização de zen_settings_updated. Em Android 15 r1, NotificationManagerService.java, linhas 930–962 e 11271–11284, resetDefaultAssistantsIfNecessary grava o marcador de migração antes de aprovar o assistente padrão. Na tentativa interrompida o log de aprovação precedeu a falha de importação em 179 ms. O marcador pode chegar ao disco somente na recuperação.

O oráculo de instalação interrompida exige leitura das permissões e aprovação do padrão para usuário 0 no mesmo PID e TID, nessa ordem. Aceita somente o marcador novo com ID decimal único, proprietário android, valor e padrão 1 e atributo de sistema exato. Não autoriza alterações a permissões, componentes aprovados, registros preexistentes ou dados de identidade. Reabertura comum mantém a verificação integral. Os 11 testes de visual_identity_test.py passaram, incluindo controles negativos de emissor, ordem, usuário, ID, conteúdo, atributos e tentativa de alterar concessão. O diagnóstico não resolve a implementação de IKeystoreAuthorization.

[Repetição seletiva](evidencias/139/recovery-83bf29c0a9.jsonl) aprovada com nova interrupção, recuperação, três preparações e reabertura com o mesmo protetor.
