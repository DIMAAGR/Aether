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

## Separar descoberta, credencial e disponibilidade de CE

[Extrato da sessão pública 2d86c3908b](evidencias/139/authorization-2d86c3908b.log), numeração de managed.stderr. O PID 96577 registra uma falha em KeyStoreAuthorization.onDeviceUnlocked pelo TrustManager no TID principal e outra via LockSettings no TID 14, 405 ms depois. CE é reportado disponível em seguida. O término de finishUserUnlocked ocorre no TID 21. A abertura do Counter convive com os dois erros. O intervalo entre chamadas não é custo atribuível ao Keystore. Os quatro registros de mmap com erro 9 continuam na AET-138.

### Contratos do Android 15 r1

- O [cliente](https://android.googlesource.com/platform/frameworks/base/+/android-15.0.0_r1/keystore/java/android/security/KeyStoreAuthorization.java#49) procura android.security.authorization. O marcador keystore de first_use.rs cobre IKeystoreService/default, uma interface diferente. Não contar o marcador como autorização.
- [TrustManagerService:1112](https://android.googlesource.com/platform/frameworks/base/+/android-15.0.0_r1/services/core/java/com/android/server/trust/TrustManagerService.java#1112) envia senha ausente. [LockSettingsService:2217–2244](https://android.googlesource.com/platform/frameworks/base/+/android-15.0.0_r1/services/core/java/com/android/server/locksettings/LockSettingsService.java#2217) valida o protetor e, sob o flag correspondente, chama unlockKeystore com derivação antes de solicitar CE. O mesmo arquivo, linha 2828, adquire Gatekeeper e registra morte. A pilha indica o caminho, sem capturar o segredo.
- [Interface sensível](https://android.googlesource.com/platform/system/security/+/android-15.0.0_r1/keystore2/aidl/android/security/authorization/IKeystoreAuthorization.aidl#26), [autorização](https://android.googlesource.com/platform/system/security/+/android-15.0.0_r1/keystore2/src/authorization.rs#129) e [superchaves](https://android.googlesource.com/platform/system/security/+/android-15.0.0_r1/keystore2/src/super_key.rs#1225). O estado lógico de bloqueio é distinto da disponibilidade das chaves. Ausência de senha não fornece o segredo necessário para a primeira recuperação. Não presumir biometria ou credencial do usuário do Mac.

### Plano para o lote transversal

1. Em src/subsystems/android/keystore/mod.rs, serve publica apenas serviço e manutenção. Auditar registro adicional com contexto de segurança no mesmo worker, sem processo extra. Reservar identidade estável sem colisão com Store::open (store.rs, next_operation inicia em 4), Store::begin (operation.rs:88) e a faixa 4.. do broker binder/domain.rs:936. Um callback de autorização não pode consumir a operação de outra chave.
2. Em binder/policy.rs e domain.rs conferir permissão específica por método usando a política original, origem autenticada, flags sensíveis, ausência de objetos e FDs, rejeição de oneway e limites do Parcel. Verificar limpeza nas cópias, erros e cancelamento. Não inspecionar ou registrar material secreto.
3. Separar Store::initialize_user, que pode criar registro, da recuperação exclusiva do existente. Validar proprietário, ambiente, inode, usuário, formato, autenticação do envelope e autoridade antes de acoplar UserKeys. Não criar registro no desbloqueio. Auditar Drop em platforms/macos/key_wrapping.rs. Separar chaves posteriores ao primeiro desbloqueio das que exigem estado ainda desbloqueado.
4. Matriz com credencial ausente antes e depois da prova, inválida, correta, registro ausente ou corrompido, UID e SID incorretos, concessão retirada, ambiente trocado, morte durante operação, lock, expiração e reabertura. Verificar códigos AIDL, ausência de uso prematuro e descarte por geração. Sem prova de superchaves e política, manter limitação explícita. Reverter o conjunto de registro, numeração e despacho atomicamente em nova sessão.

## Prontidão privada e falha do armazenamento externo

[Linhas originais de quatro aberturas públicas e um controle de reset](evidencias/139/private-external.jsonl). Em cada sessão procurar no mesmo managed.stderr a primeira mensagem de erro de MediaStore e a transição RUNNING_UNLOCKING para RUNNING_UNLOCKED. O intervalo foi 32, 34, 49 e 33 ms em de553a3d8e, eea5477955, fee3d7114d e 2d86c3908b, respectivamente. O controle c2a4d72a18 registrou o mesmo erro 34 ms antes da transição. Não é o custo da exceção. Os números de linha de vold e storaged só ordenam seus próprios logs.

[StorageSessionController:269–272 e 356–381](https://android.googlesource.com/platform/frameworks/base/+/android-15.0.0_r1/services/core/java/com/android/server/storage/StorageSessionController.java#269) tenta resolver o provedor de sistema MediaStore para o usuário zero, antes de validar o serviço e BIND_EXTERNAL_STORAGE_SERVICE. A ausência lança ExternalStorageServiceException. O filtro de volumes em shouldHandle não protege a chamada onUnlockUser. [StorageManagerService:1202–1211](https://android.googlesource.com/platform/frameworks/base/+/android-15.0.0_r1/services/core/java/com/android/server/StorageManagerService.java#1202) agrupa a resolução, IVold.onUserStarted e IStoraged.onUserStarted no mesmo try. A exceção interrompe a sequência antes das duas notificações. H_COMPLETE_UNLOCK_USER continua sendo enfileirado.

- Privado. installd/layout.rs:72 verifica identidades e árvore do perfil. session.py:3098–3114 transmite verified-ce após ler installd.stdout. IVold em vold.rs:113–147,310–323,359–365 só publica o byte de aquisição após reset e serial zero. O supervisor verifica duplicação e EOF em consume_storage, cruza inodes, UID, APK e ambiente em supervise_ui e acompanha a revogação. Esse vínculo de diretório não demonstra FBE ou autorização de chaves.
- Externo. No perfil público não há diretório de mídia concedido a IVold nem processo storaged. No controle reset-restored há ambos. A primeira tentativa ainda falhou. Só o segundo reset registrou volume emulado desmontado e início do usuário após retirada da concessão antiga. O controle de recuperação não prova o caminho inicial.
- Histórico. StorageManagerService:2025–2092 notifica onDaemonConnected tanto por vold como por storaged. A descoberta tardia pode chamar resetIfBootedAndConnected novamente. O serviço Rust em storaged.rs só aceita onUserStarted autenticado com histórico vazio. Não ativá-lo como forma de calar as oito buscas. A autorização para o diretório não cobre parada, persistência ou histórico não vazio.

### Matriz de separação com AET-134 e AET-140

| Estado ou perturbação | Efeito observável exigido |
|---|---|
| Apenas dados privados, sem provedor de mídia | Zero resolução externa automática, zero retry de storaged e nenhuma oferta de volume externo na rota migrada. Preservar o controle Android, layout DE/CE, política de chave e revogação |
| Demanda externa legítima | Resolver provedor, componente e permissão sob o usuário correto. Falhar sem conceder volume quando ausente ou inválido. Exigir montagem, isolamento, retirada e confirmação do consumidor antes de alegar suporte |
| storaged aparece após CE, morre ou reinicia | Nenhuma segunda concessão implícita. Em reset legítimo revogar antes de restaurar. Isolar inventário, falha de histórico e reconexão de listener |
| Troca de geração, diretório ou credencial | Recusar prova antiga mesmo com broadcast já entregue. Nenhum acesso CE antecipado ou após retirada. Repetir com duas sessões e UID Android igual |

Conservar AET-126 e ADR 063 como referência do volume restrito. O candidato terá de separar a aquisição privada dos efeitos externos na origem. Capturar a exceção ou alterar só o verificador direct_storage_order não satisfaz a matriz.

O [erro anterior na reconciliação de usuários](138-wal.md#verificação-de-usuários-interrompida) ocorre inclusive em controles que chegam a RUNNING_UNLOCKED. A investigação de autorização pode prosseguir isolada. Para aceitar a mudança integrada na AET-134, comprovar separadamente reconciliação de serial, autorização da chave, volume ativo e revogação.
