# AET-029 — Validar a primeira transação de serviço

**Estado** — Em investigação.

**Dependências** — [AET-023](023-dex-interpretado.md), [AET-028](028-inventario-framework.md).

## Entrega

Escolher o primeiro serviço exigido pela fixture e provar o transporte Binder no recorte.

## Critérios de conclusão

- [ ] Demonstrar descoberta e chamada entre dois processos com resposta equivalente à referência.
- [ ] Testar perda de serviço, identidade do chamador e limpeza de recursos.
- [ ] Comparar as opções de conservar o caminho upstream e adaptar seu transporte ou fornecer o contrato mínimo observado. Provar descoberta, volta de erro, identidade autenticada, autorização, vida útil e morte do serviço com dois processos. Exercitar handles, FDs, chamadas assíncronas e reentrância quando a transação selecionada os usar. [Host Native First](../docs/compatibility/host-native-first.md)

[Referência de escopo](../docs/roadmap/roadmap.md#provas-incrementais)

## Primeira prova de transporte

O Binder Probe usa `AServiceManager_checkService` de `libbinder_ndk.so` e `AIBinder_ping`. O Android de referência encontrou o serviço `activity`, recebeu resposta ao ping e retornou ausência para o nome de controle. A prova foi executada com a APEX 0004 interpretada da AET-023. DEX `d80e3fa9…`, ELF dependente de libbinder_ndk `28a052b6…`, ambos conferidos pelo harness. A configuração isolada da fixture inclui o SONAME público documentado pela própria imagem. O namespace da prova anterior de JNI foi preservado.

## Localização do timeout

No macOS 27.0 ARM64 (26A428), a repetição com a mesma APEX 0004, o mesmo DEX e ELF e o emulador encerrado mostrou a seguinte cadeia na thread principal. Os endereços da amostra e do trace vieram da mesma execução. Os offsets abaixo foram conferidos com os segmentos `PT_LOAD` dos ELFs.

| Etapa | Aether | Android de referência de 16 KiB |
| --- | --- | --- |
| Inicialização das propriedades | `openat` abre `/dev/__properties__/property_info`. `fstat` retorna UID 501 e GID 20 do arquivo no Mac. Em seguida o fd é fechado sem mapear a área. O parser do Bionic exige UID e GID 0, além de modo e tamanho válidos. | A área `property_info` tem dono `0:0` e modo `0444`. O mesmo caminho abre e mapeia o arquivo `PROT_READ` e `MAP_SHARED`. |
| Inicialização do libbinder | JNI chama `AServiceManager_checkService` (`libbinder_ndk.so` + `0x13740`). A thread principal entra em `defaultServiceManager` (`libbinder.so` + `0x61484`), em `__call_once` e em `WaitForProperty` (`0x5702c`). O ponto `0x56ca4` faz a chamada com o prazo de 1 s. Dentro da procura pela propriedade ausente, `0x80964` chama `__system_property_find` e `0x80978` lê o relógio para recalcular o prazo. | A propriedade `servicemanager.ready` tem valor `true`. A thread principal abre e mapeia o contexto `servicemanager_prop` e prossegue para `ProcessState`. |
| Transporte e resposta | Após a carga da fixture houve 515.538 `clock_gettime`, dois `prctl` e um `write` no trace de 8 s. Nenhum novo `futex`, acesso a `/dev/binder`, ioctl, mapeamento da área de transações ou entrada em espera de resposta foi registrado nesse trecho. As threads auxiliares amostradas estavam nas esperas de sinal e futex já iniciadas pelo runtime. | A thread principal abre `/dev/binder`, consulta `BINDER_VERSION`, configura os threads e mapeia 1.015.808 bytes de área Binder somente para leitura. Os ioctls `BINDER_WRITE_READ` vêm depois. A fixture completa descoberta, ping e consulta do nome ausente e sai com status 0. |

`ContextsSerialized::Initialize` abandona a inicialização se `property_info` for rejeitado. Na criação de uma propriedade, `WaitForProperty` espera uma mudança no serial global. Na versão examinada do Bionic, `SystemProperties::Wait` devolve `-1` no retorno booleano quando a área global está indisponível. `libbase` interpreta esse retorno como verdadeiro e refaz a consulta e o cálculo do prazo. Isso explica o polling observado antes de qualquer transação. O novo `strace` confirma a ordem das operações do cliente no Android. Os argumentos de `BINDER_WRITE_READ` aparecem como ponteiros, portanto esse trace sozinho não decodifica os parcels nem demonstra a identidade ou a autorização do receptor. [Parser de propriedades](https://android.googlesource.com/platform/system/core/+/android-15.0.0_r1/property_service/libpropertyinfoparser/property_info_parser.cpp) · [Espera no Bionic](https://android.googlesource.com/platform/bionic/+/android-15.0.0_r1/libc/system_properties/system_properties.cpp) · [Inicialização do ServiceManager](https://android.googlesource.com/platform/frameworks/native/+/android-15.0.0_r1/libs/binder/IServiceManager.cpp) · [Manifesto de evidências](evidencias/028-029-framework.tsv)

## Fronteiras da implementação

- O bootstrap da sessão precisa publicar a área de propriedades com sua posse **Android** autenticada. O snapshot existente reflete a posse do host no `fstat` e não contém o contexto `servicemanager_prop`. O serviço deve publicar prontidão somente após adquirir o endpoint e registrar a política de acesso. O caminho compartilhado de serial e espera precisa de publicação, notificação e encerramento coerentes entre processos. O futex atual enfileira por endereço dentro do worker e rejeita a palavra em um mapeamento de arquivo compartilhado.
- Depois da prontidão, o caminho original de `ProcessState` precisa de um driver funcional ou de uma adaptação localizada upstream. O perfil atual exporta arquivos regulares somente para leitura e não oferece a UAPI Binder. Corrigir a inicialização das propriedades, por si só, não proverá o handle do gerenciador nem a resolução de `activity`.
- O controle macOS com `AF_UNIX` confirmou PID do peer nos dois lados, dois clientes concorrentes, transferência de um descritor somente leitura com `SCM_RIGHTS`, EOF e encerramento dos processos. Essas primitivas podem servir ao Binder RPC upstream, com um endpoint privado criado pelo supervisor e identidade Android derivada da admissão da sessão. Mach/XPC oferece outra opção de IPC com identidade do peer. As duas rotas precisam demonstrar equivalência de autorização, vida útil, chamadas assíncronas, callbacks, reentrância e morte de serviço. O caminho do Activity Probe usa objetos no parcel e callbacks assíncronos. [API upstream RpcSession](https://android.googlesource.com/platform/frameworks/native/+/3e3161d76831009a15e09c69c5d25cac270569eb/libs/binder/include/binder/RpcSession.h) · [Identidade de peer em XPC](https://developer.apple.com/documentation/xpc/xpc_connection_set_peer_requirement)

O timeout do Aether permanece reproduzível. Os critérios de descoberta, autorização e transporte do M05 continuam abertos. [Reprodução](../tests/differential/README.md#resolução-dex-jni-e-activity-probe)

## Projeção das propriedades Android

O publicador de recursos agora pode associar UID e GID do namespace Android ao descritor admitido. `fstat` e `fstatat` usam os mesmos metadados para o arquivo e seus aliases. Os IDs ficam associados ao objeto aberto e não concedem permissão de escrita. A captura associa posse observada na referência aos bytes conferidos por SHA-256. Os snapshots históricos continuam utilizáveis com suas entradas originais.

Em um snapshot separado da APEX 0004, o Bionic aceitou `property_info` e `properties_serial` e mapeou os contextos publicados. Com os mesmos DEX e ELF nos dois ambientes, o Properties Probe leu `ro.build.version.sdk=35` pelo callback do Bionic, retornou ausência para a chave de controle e saiu com status 0. A inicialização do ART passa pelo fallback upstream quando `membarrier` retorna `ENOSYS`. O runtime não registra nem executa essa barreira.

No Binder Probe, o diagnóstico anterior de polling por ausência da área global deu lugar a `futex` com `EFAULT` sobre o serial mapeado. O snapshot de leitura não publica `servicemanager.ready`. Publicação dinâmica, notificação e descoberta continuam abertas. [Manifesto de evidências](evidencias/028-029-framework.tsv)
