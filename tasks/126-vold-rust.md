# AET-126 — IVold do ambiente em Rust

[Sessão protegida](evidencias/030-sessao-protegida.md) · O perfil protegido consome uma confirmação local de preparação por geração. Um segundo reset revoga a concessão antes de recusar a mutação. A reabertura foi provada em nova geração. Reposição de volumes iniciados segue pendente.

**[Abertura direta](evidencias/130-lab/README.md#perfil-direto)** · No perfil direto, validar ordem de reset, inclusão do usuário, CE e morte do listener. A série com HOME ainda exige restauração quando IVold recebe onUserStarted após desbloqueio. Manter essa falha de integração aberta na AET-030.

**Estado** — Concluída para o recorte de diretório do M05 em 12 dez. 2026. [ADR 032](../docs/decisions/decisoes.md#adr-032--ivold-seletivo-para-o-diretório-privado-do-ambiente) · [AET-030](030-inicializacao-sessao.md#ivold-e-serviços-de-rede) · [Evidência](evidencias/030-binder-system-server.tsv)

## Necessidade e fechamento

Sem o serviço, o Watchdog encontrou IVold nulo em monitor e a thread de StorageManagerService morreu em needsCheckpoint. A política permitia find ao SystemServer. No AVD, init informa running e o processo pertence a root. O shell obtém not found e o auditd registra negação de find para vold_service. Storaged é visível ao shell. A ausência de storaged ainda produz tentativas periódicas no Aether e afeta notificações de início e parada de usuário. Esta consulta de manutenção não depende dele.

O [inventário reproduzível](../tests/differential/vold-closure.py) leu a extensão system de system.img fixada em reference.lock sem extrair a partição. Reutilizou read_policy_image.c, libext2fs e llvm-readelf do NDK r28c. O SHA-256 de /system/bin/vold é `44b5e120f0bbc0f3a88f51d8f3847f5b13556db46656fa5ee91ad3ca9ab681ad`. Há 27 DT_NEEDED diretos, 40 nomes únicos na expansão e 23 sem arquivo idêntico nos dois caminhos comparados. Entre eles estão BootControl, KeyMint, Keystore2, libext4_utils, libf2fs_sparseblock e libincfs. A expansão usa os quatro objetos Bionic do APEX runtime verificados pelo manifesto da sessão. Não resolve namespaces, símbolos dinâmicos ou dlopen. O binário do AVD e o código r1 são referências distintas.

No Android 15 r1, [Android.bp](https://android.googlesource.com/platform/system/vold/+/android-15.0.0_r1/Android.bp) inclui libvold, libdm, libfs_mgr, interfaces AIDL e ferramentas auxiliares. [vold.rc](https://android.googlesource.com/platform/system/vold/+/android-15.0.0_r1/vold.rc) define serviço crítico e contextos de fsck e blkid. [main.cpp](https://android.googlesource.com/platform/system/vold/+/android-15.0.0_r1/main.cpp) abre netlink, lê fstab e varre /sys/block. [VolumeManager::start](https://android.googlesource.com/platform/system/vold/+/android-15.0.0_r1/VolumeManager.cpp) começa desmontando volumes e destruindo loops. Nenhuma dessas operações é autorizada no Mac.

## Contratos e composição

O [IVold](https://android.googlesource.com/platform/system/vold/+/android-15.0.0_r1/binder/android/os/IVold.aidl) é SensitiveData. O [serviço upstream](https://android.googlesource.com/platform/system/vold/+/android-15.0.0_r1/VoldNativeService.cpp) exige system ou root nos métodos em questão. O recorte admite somente UID 1000 com SID do SystemServer no domínio. O supervisor entrega um canal por papel. O serviço não recebe o diretório, chaves ou acesso administrativo. A preparação, a reabertura e a validação de identidades continuam em installd. O lock exclusivo antecede a composição. Uma única instância atende os consumidores autorizados do ambiente ativo.

| Transação r1 | Observação e limite |
| --- | --- |
| 1 setListener | O cliente original entrega um objeto Binder. O serviço retém e observa a referência, substitui a anterior e libera na morte. |
| 3 monitor | A fila serializada funciona como barreira de progresso do Watchdog. O método original adquire os locks de volume e criptografia. |
| 45 getUnlockedUsers | [FsCrypt](https://android.googlesource.com/platform/system/vold/+/android-15.0.0_r1/FsCrypt.cpp) enumera políticas CE instaladas. O perfil de diretório não carrega chaves fscrypt. O resultado vazio não declara o usuário 0 bloqueado nem comprova FBE. |
| 53 needsCheckpoint | [Checkpoint.cpp](https://android.googlesource.com/platform/system/vold/+/android-15.0.0_r1/Checkpoint.cpp) considera checkpoint ativo, slot atual sem confirmação de sucesso e conteúdo do marcador /metadata/vold/checkpoint diferente do byte 0 ASCII. A decisão fica estável no boot. Sem BootControl, metadados ou operação de OTA no perfil admitido, nenhum gatilho existe. Estado desconhecido ou rollback ativo impede a admissão. |
| 57 commitChanges | Em 89124101 a recusa levou o ActivityManager ao caminho de reinício do convidado. O [cp_commitChanges r1](https://android.googlesource.com/platform/system/vold/+/android-15.0.0_r1/Checkpoint.cpp#164) retorna antes de tocar em BootControl quando não há checkpoint ativo. Exigir o inventário admitido, a fila serializada, a identidade de SystemServer e a mensagem sem argumentos. Sem operação em slots ou metadados do host. [Prova](030-inicializacao-sessao.md#da-janela-da-home-ao-fim-do-boot) |
| 62 e 63 supportsCheckpoint e supportsBlockCheckpoint | A capacidade vem de checkpoint_fs e checkpoint_blk no fstab. O perfil recusa fstab e dispositivos extras. A consulta 62 foi comparada com sm supports-checkpoint. A 63 é condicional e não ocorre quando a 53 retorna falso. |
| 28 fstrim | [IdleMaint::Trim](https://android.googlesource.com/platform/system/vold/+/android-15.0.0_r1/IdleMaint.cpp) filtra montagens, visita volumes privados montados e encerra a enumeração. A sessão admite apenas projeções de leitura e um diretório sem bloco. O serviço envia onFinished por Binder oneway com bundle vazio e nenhum onStatus. Não há descarte de blocos ou métricas de trim. |

O [StorageManagerService](https://android.googlesource.com/platform/frameworks/base/+/android-15.0.0_r1/services/core/java/com/android/server/StorageManagerService.java) contém 48 nomes distintos de chamadas diretas em mVold. Reset, onUserAdded, onUserStarted, onSecureKeyguardStateChanged, preparação e desbloqueio de usuários têm precondições próprias. Continuam fora do recorte até prova. O serviço recusa as demais operações. A referência de [User Data Checkpoint](https://source.android.com/docs/core/ota/user-data-checkpoint) relaciona UDC à reversão de OTA. Clones APFS, CAS e integridade do PackageManager não constituem um checkpoint Android. F_PUNCHHOLE e F_TRIM_ACTIVE_FILE no SDK Darwin atuam sobre arquivos e não substituem FITRIM do volume.

## Provas

- [x] Comparar o fechamento de dependências e reproduzir a falha do cliente original.
- [x] Verificar registro com papel correto, recusa do shell, consulta pelo SystemServer, retirada e morte do listener.
- [x] Verificar o envio de TF_CLEAR_BUF pelo proxy original e restringir o destino ao serviço nativo. Testar bytes de transporte, flags desconhecidas, SID, UID, offsets de objeto e campos excedentes.
- [x] Recusar inventário adulterado, montagens de escrita e origens de chave desconhecidas. Exercitar a decisão de checkpoint com slots e marcadores positivos e negativos em testes locais.
- [x] Comparar visibilidade e capacidade com o AVD e repetir o boot sobre o mesmo ambiente.
- [x] Verificar M00 após integração.

Os testes locais de checkpoint não executam OTA no AVD. O shell não recebe privilégio para chamar IVold diretamente. O diferencial não cobre FBE, callbacks de volumes físicos, um dispositivo com checkpoint ativo ou armazenamento adotável. A prova com apps simultâneos e o custo de retenção permanecem na AET-125.

## Resultado

As sessões c0fe8420 e 7509f509 atingiram StartNetworkManagementService. Em ambas a política negou registro e consulta pelo shell e permitiu a consulta pelo SystemServer. Dos cinco papéis comparados, somente vold pôde registrar. O controle no Android 15 API 35 e o perfil no macOS 27 coincidiram na visibilidade pelo shell e em supportsCheckpoint falso. A tentativa de manutenção ocorreu somente na primeira execução. Na segunda o mesmo inode conservou o horário da tentativa. A M00 terminou com saída 0, 252 testes convencionais e as 76 classificações esperadas. [Reprodução](../tests/differential/README.md#ivold-do-ambiente)

### Preparação do usuário interno

Em 7c94a870 o serviço recusou a transação 48. A recuperação do Android solicitou destruição, recusada pelo installd. O [ADR 056](../docs/decisions/decisoes.md#adr-056--preparação-interna-dos-dados-do-usuário-0) limita a operação ao inventário verificado sob a trava do ambiente, volume interno, usuário 0 e CE. O teste de parcela cobre outro usuário, volume, combinação de flags e truncamento. [Sessão](030-inicializacao-sessao.md#fase-1000-e-usuário-0)

### Inventário do usuário

Em f9074f4b o carregamento do JNI de mídia permitiu que StorageManagerService pedisse reset e atualização do keyguard. Em af9129ad o [perfil de diretório](../docs/decisions/decisoes.md#adr-063--consulta-original-de-codecs-e-inventário-interno-do-vold) confirmou reset, onUserAdded para usuário e serial zero sem compartilhamento, keyguard ativo, preparação CE e keyguard inativo. O listener foi retirado. O teste do IVold passou. A sessão reprovou no áudio. [Evidência](evidencias/030-binder-system-server.tsv)

## Reposição após reset durante desbloqueio

Na [série AET-130](evidencias/130-policy-before.tsv), d4aa94b5 e 36a851fe falharam com transação 8, mesmo com sete eventos. O [StorageManagerService](https://android.googlesource.com/platform/frameworks/base/+/android-15.0.0_r1/services/core/java/com/android/server/StorageManagerService.java#1109) restaura usuários que já estavam desbloqueando durante o reset. O [VolumeManager](https://android.googlesource.com/platform/system/vold/+/android-15.0.0_r1/VolumeManager.cpp#452) cria o volume emulado de /data/media, publica eventos e mantém o conjunto de usuários iniciados. O cliente também chama storaged. O perfil de diretório não possui esses contratos.

O [ADR 063](../docs/decisions/decisoes.md#adr-063--consulta-original-de-codecs-e-inventário-interno-do-vold) continua aplicável. A transação 8 bem formada recebe UnsupportedOperationException (-7). Antes, o argumento userId sobrava e causava BadParcelableException (-2). Continuar recusando sem mudar inventário, CE ou keyguard. O teste de sessão continua reprovando qualquer recusa. Não inferir suporte a partir da ausência da chamada numa execução. Antes de aceitar, exigir criação e retirada reais, listener, isolamento, tratamento do segundo reset e revogação. [Investigação da corrida](130-consolidacao-qgk.md#política-de-áudio-e-reposição-de-armazenamento).

Seis testes de IVold em 140939.E0Fmb0u1. O controle de inventário 140946.EKCGlo7d falhou sem a árvore de propriedades na fixture. Após criá-la na fixture e testar também a recusa de declaração de criptografia e link simbólico, três testes passaram em 141011.Vnq95YrL. Nenhuma mudança na admissão. O shell do AVD não tem permissão de chamar o método e não houve diferencial direto de onUserStarted.

Reprodução hospedada após a correção da recusa em [c3756548 e b573a2f1](evidencias/130-classpath-storage.tsv). Ambas reprovadas com exceção -7. Nenhuma publicação de volume. Manter a reposição como lacuna de M05.
