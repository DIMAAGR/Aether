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

No Binder Probe, a primeira execução com a posse projetada chegou ao `futex` do serial e expôs `EFAULT` do backend anterior. O snapshot de leitura não publica `servicemanager.ready`. [Manifesto de evidências](evidencias/028-029-framework.tsv)

## Espera no serial e transporte

O caminho Linux de `FUTEX_WAIT` relativo em `MAP_SHARED` somente leitura agora usa `os_sync_wait_on_address` do macOS. Antes da espera, uma cópia Mach confere a palavra e carrega a página. A faixa fica protegida de alterações de mapeamento enquanto houver waiters. A operação retorna erro explícito se a primitiva pública do host estiver indisponível. Wake compartilhado de origem convidada continua fora do perfil. [Espera compartilhada no Darwin](https://developer.apple.com/documentation/os/os_sync_wait_on_address_flags_t/os_sync_wait_on_address_shared)

O controle Darwin confirmou timeout e despertar entre processos com uma visão somente leitura após carregar a página. Sem esse acesso inicial, o controle retornou `EFAULT`. No diferencial, Android e Aether observaram a mesma chave, callback, ausência e timeout de 10 ms para o serial inalterado. No Binder Probe de 5 s, o Aether retornou quatro `ETIMEDOUT` e cinco `EAGAIN` após carregar a fixture, com 19 consultas a `clock_gettime` e sem `EFAULT` na espera. O libbinder continuou aguardando a prontidão, com intervalos de um segundo. [Manifesto de evidências](evidencias/028-029-framework.tsv)

O Service Manager upstream publica prontidão após se tornar o gerenciador de contexto e instalar seus callbacks. `RpcServer` oferece bootstrap por socket Unix, objeto raiz por sessão e modos negociados de descritores. Seu filtro recebe o endereço do peer e o próprio código documenta que o objeto raiz comum não é autenticado. Uma prova dessa rota precisa usar um endpoint admitido pelo supervisor e vincular credenciais verificadas ao contexto AIDL. O build Android 15 desabilita `libbinder` para Darwin e a variante `libbinder_rpc_no_kernel` reutiliza a implementação Android, que ainda precisa de transporte e dependências hospedados. O cliente padrão usa `ProcessState` e a UAPI do kernel. [Bootstrap RPC](https://android.googlesource.com/platform/frameworks/native/+/android-15.0.0_r1/libs/binder/include/binder/RpcServer.h) · [Build upstream](https://android.googlesource.com/platform/frameworks/native/+/android-15.0.0_r1/libs/binder/Android.bp) · [Service Manager upstream](https://android.googlesource.com/platform/frameworks/native/+/android-15.0.0_r1/cmds/servicemanager/main.cpp)

Unix Domain Sockets segue candidato por ser usado pelo Binder RPC e pelo controle positivo de credenciais e FDs. Mach IPC e XPC poderiam fornecer o transporte e a identidade do peer por outras APIs, com adaptação adicional ao wire protocol e ao ciclo de vida Binder. A rota pela UAPI preservaria a entrada `ProcessState`, com a obrigação de implementar a área de transações, os comandos `BINDER_WRITE_READ`, a política e as referências do driver. A AET-029 exige um gerenciador em execução e a validação diferencial de autorização, transações, callbacks, handles, FDs e morte.

## Publicação e notificação de propriedade existente

O publicador host atualiza um registro curto e mutável já presente no contexto admitido. Reaproveita o formato de área, o protocolo do serial e o leitor upstream do Bionic. Valida a área e o registro, conserva um único escritor por meio do lock do arquivo de serial global e usa dois mapeamentos compartilhados RW privativos do publicador, sem execução. O convidado conserva seus descritores e mapas somente leitura. O host prepara o backup, publica o serial marcado, grava o valor, libera os seriais e notifica ambos os endereços pela primitiva pública do macOS. Os testes recusam área malformada, chaves `ro.*` e `servicemanager.ready`. [Protocolo upstream do Bionic](https://android.googlesource.com/platform/bionic/+/android-15.0.0_r1/libc/system_properties/system_properties.cpp) · [Notificação Darwin](https://developer.apple.com/documentation/os/os_sync_wake_by_address_all)

O Properties Probe executado em Aether e Android usou os mesmos DEX e ELF e a mesma APEX 0004. Um cliente encontrou `debug.aether.publication=before` e aguardou a mudança. Uma segunda thread aguardou o serial global. O publicador alterou o valor para `after`, despertou os dois waiters nativos no Aether, e os clientes confirmaram os seriais e o valor por APIs do Bionic. O harness conferiu que só a cópia da sessão foi alterada e que o snapshot de origem conservou os bytes iniciais. [Manifesto de evidências](evidencias/028-029-framework.tsv)

O recorte validado atualiza registros existentes sob admissão explícita. A criação de contextos e propriedades, a composição do publicador no supervisor do produto e a prontidão real do Service Manager permanecem abertas. Descoberta, transações e autorização Binder ainda dependem do endpoint em execução.

## Transporte de dados sobre socket Unix concedido

O `libbinder.so` pinado exporta `RpcSession` e `RpcServer`, incluindo o bootstrap por socket Unix. O transporte bruto upstream consulta a fila com `recv` e `MSG_PEEK`, usa `sendmsg` e `recvmsg` para dados e recorre a `poll` com um descritor de cancelamento quando precisa esperar. [Transporte bruto do Binder RPC](https://android.googlesource.com/platform/frameworks/native/+/android-15.0.0_r1/libs/binder/RpcTransportRaw.cpp) · [Cancelamento upstream](https://android.googlesource.com/platform/frameworks/native/+/android-15.0.0_r1/libs/binder/FdTrigger.cpp)

O worker agora aceita do código host um `AF_UNIX/SOCK_STREAM` já conectado. O backend confere família, tipo e conexão, conserva `CLOEXEC` e modo não bloqueante e gerencia o descritor via RAII. O convidado recebe um descritor Linux, sem receber endereço do host. O subsistema valida `msghdr`, `iovec`, proteções e limites antes do I/O, e expõe o recorte de dados de `sendmsg`, `recvmsg`, `recvfrom` e as consultas de tipo e família. Os caminhos de configuração e de concessão da conexão ficam fora do convidado. Control messages com FDs continuam fora do recorte. [Contratos Unix](https://man7.org/linux/man-pages/man7/unix.7.html)

O mesmo ELF ARM64 de 16 KiB passou no Android e no Aether. A prova confere duas regiões de envio e de recepção, `MSG_PEEK` sem consumo, `EAGAIN`, `ENOTSOCK`, `EFAULT`, EOF, `EPIPE` e `EBADF`. O servidor nativo no Mac conferiu o PID do worker no descritor aceito antes da troca de dados. Esse controle autentica o processo do host na prova. A identidade Android ainda precisa ser vinculada à sessão e aplicada na autorização Binder. [Harness](../tests/differential/unix-stream.py) · [Manifesto de evidências](evidencias/028-029-framework.tsv)

O resultado verifica a fronteira de dados, com um peer real em outro processo. A integração com `RpcSession` e a descoberta no Service Manager continuam abertas. `servicemanager.ready` permanece ausente.

## Espera cancelável do transporte

O `FdTrigger` upstream espera no socket e na ponta de leitura de um pipe com `events=0`. Fechar a ponta de escrita sinaliza cancelamento por `POLLHUP`. O Aether agora implementa `pipe2` no recorte `O_CLOEXEC` e `O_NONBLOCK` e `ppoll` para os sockets concedidos e as pontas de leitura dos pipes da sessão. A espera mantém referências aos descritores nativos e libera os locks da tabela de descritores e de memória. Outra thread pode fechar a ponta de escrita durante a espera. O retorno valida novamente a memória convidada antes de escrever `revents`. [FdTrigger upstream](https://android.googlesource.com/platform/frameworks/native/+/android-15.0.0_r1/libs/binder/FdTrigger.cpp) · [Contrato `ppoll`](https://man7.org/linux/man-pages/man2/ppoll.2.html)

O Android devolveu `POLLHUP` para a ponta de leitura mesmo com `events=0`. O primeiro controle Darwin expirou com a mesma máscara. Pedir `POLLHUP` e `POLLERR` explicitamente na chamada ao host preserva a entrega desses eventos na ABI Linux. O recorte usa `pipe2` público no macOS 27 para criar os dois descritores com `CLOEXEC` atômico. Em hosts sem essa API, o perfil informa a capacidade pendente. A troca de máscara de sinais durante `ppoll` e o uso dos pipes para I/O genérico seguem fora do recorte. [Manifesto de evidências](evidencias/028-029-framework.tsv)

## Transferência autorizada de arquivos

`SCM_RIGHTS` aceita arquivos regulares somente leitura concedidos ao endpoint pelo host. A sessão retém o arquivo concedido e verifica a identidade de dispositivo e inode e o modo de acesso de cada descritor recebido. O espaço convidado recebe números virtuais, e os descritores Darwin são fechados em rejeições e falhas de publicação. O recorte recebe até 64 descritores por mensagem, recusa envio de recursos fora da concessão e sinaliza `MSG_CTRUNC` ao descartar um descritor recebido sem autorização. Darwin mantém `CLOEXEC` nativo no worker e o convidado vê `FD_CLOEXEC` conforme `MSG_CMSG_CLOEXEC`. [Contratos Unix e SCM_RIGHTS](https://man7.org/linux/man-pages/man7/unix.7.html)

O mesmo ELF em Android e Aether recebeu e devolveu um arquivo regular. O peer iniciou o offset em 1, o convidado leu `b`, retornou o descritor e o peer leu `c` na mesma descrição aberta. O controle do Aether enviou ainda outro arquivo pelo mesmo socket e confirmou que nenhum descritor convidado foi publicado. Sockets, arquivos graváveis e a autorização Binder de nível AIDL ainda não fazem parte desta prova. [Manifesto de evidências](evidencias/028-029-framework.tsv)

## Bootstrap Binder RPC entre dois workers

O mesmo ELF de 16 KiB executou com o `libbinder` upstream: no Android de referência, sobre loopback, e em dois workers Aether, sobre um socket Unix privado criado pelo supervisor da prova. O cliente descobriu o objeto raiz RPC, confirmou o ping, enviou o valor 21 e recebeu 42 da implementação `BBinder`. Uma chamada one-way sinalizou o encerramento e ambos os processos terminaram com status zero. O teste host também enfileirou uma conexão de outro PID e observou `EACCES` no `accept4` convidado e EOF no peer recusado, antes de completar o fluxo autorizado. A admissão verifica o PID do processo filho no socket do Darwin. Essa prova ainda não projeta UID, SID ou identidade Android por transação.

O trace identificou `getpeername` e a leitura de `/dev/urandom` como dependências da negociação upstream. O primeiro projeta somente o endereço Linux de um peer Unix sem nome. O dispositivo virtual de leitura usa a mesma fonte nativa que atende `getrandom`. O ELF tem SHA-256 `044361749d3359e399382bb7ef5488d1ae937f0338cac2d4a1f63731e0cfe3a2`. [Reprodução](../tests/differential/README.md#bootstrap-binder-rpc) · [Manifesto](evidencias/028-029-framework.tsv)

A descoberta do objeto raiz RPC é local à sessão de transporte. O `defaultServiceManager` no Android 15 busca o gerenciador pelo objeto de contexto do `ProcessState`. O `Access` upstream usa a identidade de chamada de `IPCThreadState` nas decisões de autorização. O `RpcState::onBinderLeaving` recusa passar um objeto Binder remoto de uma sessão RPC por outra. Essas restrições importam para o registro e a devolução de handles de serviços entre processos. A prova ponto a ponto não fecha os critérios do Binder Probe baseado em `activity`, callbacks, morte de serviço nem a composição da sessão do M05. [Bootstrap do cliente](https://android.googlesource.com/platform/frameworks/native/+/android-15.0.0_r1/libs/binder/IServiceManager.cpp) · [Autorização do Service Manager](https://android.googlesource.com/platform/frameworks/native/+/android-15.0.0_r1/cmds/servicemanager/Access.cpp) · [Regras dos objetos RPC](https://android.googlesource.com/platform/frameworks/native/+/android-15.0.0_r1/libs/binder/RpcState.cpp)
