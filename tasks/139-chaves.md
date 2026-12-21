# AET-139 — Validar autorização e prontidão protegida

**Marco de aceite** · [M09](../docs/roadmap/roadmap.md#provas-incrementais)

**Em andamento** · M09 · Identidade, IVold e Keystore · depende de AET-133.

## Implementação

Rastrear IKeystoreAuthorization e o chamador de onDeviceUnlocked. Vincular disponibilidade de CE à prova real do ambiente e à política de chave. Preservar DE e Direct Boot. Invalidar por morte, reset ou troca de ambiente antes de reutilizar o volume.

## Matriz e aceite

Comparar chave autorizada e chave que exige autenticação ausente, recusa cruzada, morte no desbloqueio e reabertura. Exigir zero operação protegida sem prova e zero autorização antiga após revogação. Não sintetizar token.

Aplicar o [protocolo comum e reversão](../docs/research/consolidacao-pos-m06.md#saída-do-pós-m06). Registrar falhas, condições e métricas por tentativa antes de decidir.

## Subtarefas

Checklist derivado em 19/12/2026 dos critérios desta tarefa e dos resultados já registrados abaixo. Marcado só o que tem evidência no próprio arquivo. O texto original foi preservado. 2/8 concluídas.

- [x] S1. Rastrear IKeystoreAuthorization e o chamador de onDeviceUnlocked (contratos r1, sessão 2d86c3908b).
- [x] S2. Prontidão privada, falha do armazenamento externo e confirmação privada de installd.
- [ ] S3. Vincular a disponibilidade de CE à prova real do ambiente e à política de chave.
- [ ] S4. Separar Store::initialize_user da recuperação exclusiva do registro existente.
- [ ] S5. Permissão específica por método em binder/policy.rs com origem autenticada.
- [ ] S6. Invalidar por morte, reset ou troca de ambiente antes de reutilizar o volume.
- [ ] S7. Matriz: credencial ausente, inválida e correta, recusa cruzada, morte no desbloqueio, reabertura.
- [ ] S8. Aceite: zero operação protegida sem prova, zero autorização antiga após revogação, nenhum token sintetizado.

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

## Confirmação privada de installd

AET-132/134/139/141 · rodada de 16/12. No perfil público visual direto, o supervisor mantém o lock do ambiente e cria um socketpair exclusivo. Somente o installd da geração recebe a ponta produtora. m03 rejeita a repetição numérica do descritor Binder. Após reabrir o volume, verificar o layout CE e registrar o serviço, serve envia ICE1 com dispositivo e inode de data. O primeiro createAppData individual ou em lote para o pacote selecionado, volume interno, usuário 0 e flags 3 consome o produtor. Erro fecha sem prova. Sucesso entrega APP1 com UID, SDK, inodes CE e DE e o pacote, seguido de EOF. Os inteiros são little endian. A identidade da geração vem da posse do canal recém-criado, sem arquivo reutilizável.

InstallReceipt compara o registro com o volume, exige o processo vivo, compara a criação com o pacote do catálogo e os dois diretórios na admissão. A leitura tem limite de tamanho e prazo. O supervisor consome o resultado uma vez. Não há permissão implícita de acesso às chaves. Continuam obrigatórios IVold, identidade e rótulos, hash, autorização QuickCore por geração e verificação via descritores de VisualRequest.check_storage. A prova substitui await_line de registro, busca de layout em stdout e extração de UID do Debug em stderr nesse caminho. As verificações de laboratório e de persistência posteriores ainda usam diagnóstico. A ausência de um arquivo de log não foi simulada como sessão aprovada.

- Comandos de reprodução na raiz com keystore. python3 tests/differential/activity-shutdown-test.py -v passou 18/18 (222545.XbRSGeHK). cargo test --locked --features keystore --lib android::installd passou 27/27 (222610.vcURwDqU). A primeira compilação falhou por retorno do builder no teste individual (222545.OtMzzpNn e 222548.uFrnVeBQ). Após correção, cargo clippy --locked --features keystore --all-targets -- -D warnings passou (222621.HyhjZMwm).
- target/release/aether test m06 --only v6-public aprovou build e Counter instalado (222636.7POjZ1FA). O teste usa -l e --hold 3. As execuções adicionais de target/release/aether run dev.aether.probes.counter --hold 1 e com -l --only err retornaram zero (222752.jzV4JYUg e 222802.ob9ZbJWy). Estas últimas não fornecem a mesma telemetria do caso instrumentado.
- [Duas amostras](evidencias/139/receipt.jsonl) do public_sample em tests/differential/graphics_profile.py sobre v6-public/activity-* de 2d86c3908b e ebf7e99a99 (222800.zGITl7pH). Selecionar batch, ms e campos terminados em _ms. Pedido até Metal 8628,120 → 9289,725 ms. Preparo até spawn 6574,557 → 6627,521 ms. Spawn até Metal 1873,418 → 2471,213 ms. Uma observação histórica e uma nova não isolam causalidade. Não promover ganho. Medir criação da VM, primeiro buffer e apresentação separadamente na AET-145. Sem aprovação de WAL, autorização do Keystore, remoção de boot ou da AET-139 integral.
- Baseline integral M00 via target/release/aether test baseline aprovada em 4a76485648 (222844.yJbCZBIz). As baterias integrais de M05 e M06 permanecem para a consolidação transversal.

[Dependência de armazenamento em avaliação](138-wal.md#lote-privado-de-mapeamento-e-retirada) · conferir separadamente as exceções de KeyStoreAuthorization.onDeviceUnlocked e a abertura SQLite durante os controles. A disponibilidade de CE não comprova o aceite da autorização pelo Keystore.

## Chamadores em sessões completas

[Lote de laboratório](138-wal.md#queda-do-escritor-android). Medir exceções por chamada direta de KeyStoreAuthorization.java:94, separando TrustManagerService de LockSettingsService e preservando origens desconhecidas. Comparar com o endpoint ausente e a transição do usuário. Uma linha de pilha repetida não conta como nova chamada. Não registrar argumentos nem alterar autorização.

17/12 · [Dez preparações completas](evidencias/138/services.jsonl) de dfb4c2ee8b e c0aea7555f. Cada uma contém duas exceções de referência nula em onDeviceUnlocked, uma via TrustManagerService.notifyKeystoreOfDeviceLockState e outra via LockSettingsService.unlockKeystore. Nenhuma origem desconhecida. A exceção persiste após recuperar o WAL. Falta provar publicação e autorização do endpoint e testar recusa por identidade e revogação. Não inferir acesso a chaves do desbloqueio do usuário.

### Controle na CLI

No lote de [intervalos da CLI](134-prontidao.md#intervalos-da-cli-com-o-core-integrado), contar apenas mensagens de referência nula de IKeystoreAuthorization.onDeviceUnlocked, por sessão e separadas dos erros SQLite do índice. Verificar a hipótese de persistência após a concessão do WAL. Sem ler valores de chaves nem alterar o controle de acesso.

[Sete lotes](evidencias/134/counter-cost.jsonl) · nos quatro instalados aprovados, quatro erros de mmap por sessão e duas mensagens de referência nula por sessão. Nos três temporários aprovados, as quinze sessões registraram um mapa cada, nenhum erro de mmap e 27 mensagens de referência nula ao todo, uma por instalação e duas por preparo ou abertura. O controle de autorização continua bloqueado independentemente do WAL.
