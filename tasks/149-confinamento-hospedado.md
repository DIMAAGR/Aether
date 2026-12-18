# AET-149 · Confinamento do worker hospedado

Planejada em 17/12/2026 no Pós-M06, por decisão do mantenedor: isolar primeiro, de forma genérica para aplicativos Android, antes de admitir o primeiro APK de terceiros. [Levantamento](../docs/research/isolamento-hospedado.md) · [AET-062](062-admissao-apks-terceiros.md) · Reaproveita [AET-037](037-perfil-runner-macos.md), [AET-038](038-isolamento-arquivos-e-rede.md) e [AET-039](039-identidade-e-isolamento-ipc.md). ADRs 009, 066, 073, 075, 076 e 077.

**Estado** — Em andamento, build 36. Dependências: AET-148 (sessão em Rust) para o ponto de criação do worker no Core.

## Comportamento atual

app_worker.rs::Worker::start cria `aether __hosted linux-launch dex-high-heap … activity-thread` sem confinamento do host. O mesmo processo executa linker, ART, framework, DEX e bibliotecas nativas do APK. A ponte da Bionic media as chamadas da libc original. Uma `svc` em biblioteca de terceiro alcança o kernel Darwin com as credenciais do usuário. O perfil App Sandbox provado no M05 vive só em tools/android_session e tests/differential/host/hosted_profile.py, na prova headless.

## Comportamento esperado

O Core compõe, por sessão e aplicativo, um perfil que nega por padrão. O worker o aplica em si mesmo antes de carregar o linker, e uma falha na aplicação encerra o worker antes do código convidado. Sem bundle, contêiner, broker ou processo residente. O Core entrega recursos como descritores abertos ou como subcaminhos de leitura dos artefatos verificados. A escrita fica restrita aos dados privados do app. Rede, `fork`, `exec`, serviços Mach e IOKit ficam negados, salvo concessão nomeada e medida. Revogar continua sendo encerrar o worker e retirar os descritores. Os modos Developer e Automation não desligam o perfil.

## Proprietários

| Peça | Dono |
|---|---|
| Composição do perfil e aplicação em processo | `platforms/macos` (novo módulo de confinamento) |
| Decisão das concessões por sessão | `core/app/activity` (QuickCore, ADR 077) |
| Entrada do worker antes do linker | `hosted.rs` → `m03::child` |
| Controles negativos do convidado | fixture nativa própria do Aether Probe |

## Builds

Cada build roda a matriz da série AET-148 com as auditorias e mede a abertura (launch_cost) e o custo de `sandbox_init`. A bateria de APKs externos acompanha a cada 3 a 5 builds.

### Build 36 · perfil do worker visual

- [x] Inventário. Amostragem por lsof de uma abertura do Counter separada por PID: o worker do app lê artefatos verificados em target (framework-probe, graphics-mapper, m05-egl, layer-profile, store/sha256), o snapshot app-session e boot-id dos logs, e os diretórios privados do app no volume. Escreve só por descritores herdados e cria backings anônimos aether-vm.* em TMPDIR. A amostragem pesada atrasou a retirada uma vez (prazo de fechamento em android_window.swift:769) e não serve como medição de tempo. Iteração com o perfil aplicado: mkstemp consulta o diretório e foi trocado por open exclusivo com nome aleatório. confstr(_CS_DARWIN_USER_TEMP_DIR) falha sob o perfil e passou a ser resolvido uma vez antes dele. `/`, /dev/null e /dev/urandom exigem concessão literal.
- [x] Módulo platforms/macos/confinement.rs: SBPL que nega por padrão, concessões tipadas (leitura e escrita por subcaminho, negação por subcaminho e prefixo, prefixo de backing), metadados dos ancestrais deduplicados, recusa de caminhos relativos, não normalizados, com aspas, barra invertida ou controle, limite de 64 KiB e cabeçalho obrigatório. Depois de aplicar, um connect de loopback precisa receber EPERM, senão o worker falha fechado.
- [x] Core decide as concessões em app_worker.rs::profile: leitura de target, negação de activity-*, installed-*, suites e external, leitura dos logs da própria sessão e escrita só em data/data e data/user_de/0 do pacote e nos backings. m03::child aplica antes do snapshot e do linker e sai com 4 se falhar.
- [x] Testes locais: composição com ordem das regras e só três escritas amplas, caminhos recusados, perfis que permitem por padrão recusados, eficácia, e filho confinado real com leitura concedida, EPERM em arquivo externo, link, rede, fork e exec. Counter confinado abriu, apresentou oito quadros e fechou, perfil aplicado em 11,6 e 13,3 ms. Comparado ao binário do build 35, nenhum erro novo no log do worker.
- [x] Matriz, auditorias e custo de abertura com e sem o perfil no mesmo build.

### Resultado do build 36

Aether 0.6.4, build 36. Em 17/12/2026, macOS 27 Apple Silicon, Counter Android 15. Todo worker visual criado pelo Core roda confinado. Matriz 36a 41/42 na primeira execução, com os testes de confinamento e o filho confinado real nos recortes keystore e nativo. A única falha foi de formatação, repetida e aprovada com git diff --check. Nativo d766902eef, CLI 7dbcc98411 3/3, concorrência b2ef7beef5 e sem logs 3ee964e181, todos com o worker confinado. Auditorias 11/11. A nova [auditoria de confinamento](evidencias/148/confinement36a.jsonl) mostra o perfil aplicado nas três aberturas visuais em 11,8, 12,8 e 14,8 ms. Início até a abertura de 4,85 a 5,24 s, contra 4,97 a 5,49 s no build 35c. Apresentações de 7 a 8, 16 processos recolhidos, sem desvio além da dispersão. [Lançamentos](evidencias/148/launch36a.jsonl) · [Counter](evidencias/148/counter36a.jsonl) · [sessões](evidencias/148/session36a.jsonl) · [arquivos](evidencias/148/files36a.jsonl) · [E/S visual](evidencias/148/visual36a.jsonl) · [prontidão](evidencias/148/readiness36a.jsonl).

Limites: a verificação de eficácia e as negativas do teste partem de código Rust do host, não do código nativo do convidado. O worker do instalador, artd e dex2oat continuam sem perfil. O LAB do adaptador Python cria o worker sem o Core e sem perfil. A leitura de target inteiro, menos as áreas negadas, ainda é mais larga que o conjunto observado.

### Replanejamento após o build 36

17/12/2026. Os controles do convidado precisam de um APK próprio com biblioteca JNI. Um quinto APK esbarra em tabelas fixas das quatro fixtures. HeadlessServer.java mapeia os seletores 5 a 8 e o índice de visualInput para os quatro pacotes. InstallActivityProbe.java aceita só os modos visual-hello, -counter, -input e -layout. m03.rs mapeia os quatro nomes de arquivo para esses modos. session.py tem tabelas de tag, seletor e nomes. O Core calcula o seletor como tag + 3 + 4 × interativo, e uma tag 6 colidiria com o Hello interativo (9). Os dois DEX são fixados em build-direct.sh e m03.rs e se reproduzem com javac 25 e build-tools 36.1.0. Ordem revista:

### Build 37 · identidade visual pelo registro do Core

- [x] HeadlessServer: seletores visuais genéricos (5 sem entrada, 9 com entrada) seguidos do pacote em UTF, conferido no PackageManager (UID 10009, instalado e único app do ambiente). Remover a tabela de quatro pacotes.
- [x] InstallActivityProbe: modo visual único, com o pacote recebido do Core e conferido contra o assinante já exigido. Remover os quatro casos.
- [x] Core: seletor genérico e quadro do pacote a partir do registro do catálogo. A tag de zygote continua por fixture.
- [x] m03.rs e session.py: derivar papéis, modos e tabelas de VisualFixture e do registro, sem listas de nomes.
- [x] Rebuild dos dois DEX com os novos pinos. Matriz e auditorias idênticas às do build 36 nas quatro fixtures.

### Resultado do build 37

Aether 0.6.4, build 37. Em 18/12/2026, macOS 27 Apple Silicon, Counter Android 15, javac 25 e build-tools 36.1.0. O HeadlessServer passa a receber dois seletores visuais, 5 sem entrada e 9 com entrada, seguidos do pacote e do launcher em UTF. Os dois vêm de catalog.rs::Entry::identity, a partir do registro fixado. O servidor confere o pacote no PackageManager com o UID 10009 e usa o launcher no controle do IntentFirewall. O InstallActivityProbe tem um único modo, `visual-<pacote>`, validado. A derivação do launcher por nome ficou restrita às fixtures do SDK no caminho diferencial. m03.rs deriva o modo de VisualFixture e session.py deriva a tag do Zygote da linha do signed.lock. O canal Core–adaptador continua com um byte, e o LAB lê o launcher do verified.lock. DEX servidor b30b5d9c…cc097 e cliente 36da326f…f3d94 foram reproduzidos duas vezes. Testes locais: o quadro de identidade confere pacote e launcher nas quatro fixtures, seletores fora de 5 e 9 são recusados e o adaptador rejeita o seletor trocado (hosted_launch_test 19/19).

Matriz 37a 41/42 na primeira execução. Nativo e4bf01e855, CLI 16475b3c92 3/3 e concorrência 3fa58c9a39 passaram. O volume-off f73d170a89 terminou com "Visual preview input revoked" depois da apresentação, com logs desligados por definição do caso. A abertura passou pelo seletor e pela identidade. Isolado, o caso passou três vezes (5cc7549e5a, 67e0427868, 3cdc174fec). Classificado como intermitência de janela do mesmo grupo do 35a, e não como regressão. Segue aberta. Auditorias 11/11. Início até a abertura de 4,79 a 5,17 s, contra 4,85 a 5,24 s no 36a. Confinamento em 11,6 a 12,4 ms. Houve uma queda do primeiro quadro em cada abertura, recuperada pelo DropRetry. A abertura nativa apresentou 5 quadros, contra 7 no 36a, dentro do hold de 1 s. [Lançamentos](evidencias/148/launch37a.jsonl) · [confinamento](evidencias/148/confinement37a.jsonl) · [Counter](evidencias/148/counter37a.jsonl) · [sessões](evidencias/148/session37a.jsonl).

Preparação do build 38 fora do Rust: tests/fixtures/visual-probes/build.sh gera um quinto APK sem assinatura reproduzível, isolation-unsigned.apk (e0aff93a…c2909). Os quatro anteriores continuam idênticos ao sha256.lock. A biblioteca libaetherisolation.so do NDK 29 fica armazenada sem compressão, alinhada a 16 KiB, com extractNativeLibs=false. A chave das quatro fixtures (e057dfe6…) não está neste host. sign.sh cria uma autoridade própria em .git/aether-visual-isolation-authority-v1, que nunca é rotacionada, e assina com EC P-384, v1 VISUAL-P, v3 e v4. Signed 291ce375…62fa, assinante a038bf7f…7632. Prova avulsa no scratchpad: com o mesmo perfil, `svc #0x80` cru recebeu EPERM em open de /private/etc/hosts, connect a 127.0.0.1:9, kill(pai, 0) e fork. /dev/null e o sinal ao próprio processo foram permitidos.

### Build 38 · código nativo do APK e controles do convidado

Replanejado em 18/12/2026 depois da exploração com a quinta fixture. Fatos levantados no build em curso:

- O PackageInstaller original chama NativeLibraryHelper.nativeCopyNativeBinaries no commit, mesmo com extractNativeLibs=false (verificação de entrada armazenada e alinhada). O JNI do system_server só registrava os quatro métodos de leitura (register_package_abi.cpp), e a sessão de instalação morria com UnsatisfiedLinkError.
- PackageInstallerSession cria lib/ e lib/arm64 no staging. O fts do restoreconRecursive faz fstatat relativo nesses nomes, e o volume só admitia base.apk.
- ProcessList passa --instruction-set=arm64 ao Zygote só para app com primaryCpuAbi, ou seja, com código nativo. A tupla exata do Zygote não o previa.
- visual_product listava as quatro fixtures. Uma quinta caía na recusa do domínio Binder.
- O host só publica RX de ELF inventariado por SHA-256 do arquivo inteiro (thread_pointer/library.rs). Antes de publicar, reescreve todo `svc #0` para a mediação e recusa a imagem inteira se houver `svc` com outro imediato. Portanto um `svc #0x80` em código do convidado nunca chega a executar. O que sobra contra o kernel Darwin é reuso de código do host (desvio de fluxo para stubs da libsystem), e é isso que o perfil `sandbox_init` cobre. O levantamento foi corrigido.
- O worker do app recebe só cache e code_cache do próprio app. Não há volume, busca de filhos nem criação de diretórios no restante dos dados privados. getFilesDir() falha em mkdirat /data/user/0/<pacote>/files ("alteração fora do diretório de sistema admitido"). O Volume de descriptors/volume.rs está escrito para o UID 1000 (constante UID, grupos e rótulos de APK).

- [x] NativeLibraryHelper original da libandroid_runtime registrado no JNI audio-policy (dcba4833…, usado na instalação) e no visual (92d76d98…), por link-window-manager.py. Layouts atualizados em art-images.tsv. O recorte de leitura continua igual.
- [x] Volume: apk_tree_child e published_apk_entry admitem lib/, lib/<abi>/ e lib/<abi>/*.so no staging e no pacote publicado, com as mesmas checagens de dono, rótulo, nlink e política. Teste apk_tree_admits_only_the_native_library_layout.
- [x] Zygote: aceita `--instruction-set=arm64` logo após --seinfo, só para fixture visual. Recusas passam a registrar a tupla recebida no stderr.
- [x] visual_product genérico sobre VisualFixture::ALL.
- [x] Admissão de código nativo do pacote: elf::executable_ranges lê os PT_LOAD executáveis com a validação de 16 KiB e W^X. package::native_code_images devolve cada lib arm64 pelo próprio SHA-256 com faixas relativas, para a cópia extraída, e o APK com faixas absolutas quando a entrada está armazenada e alinhada. linux::admit_package_code relê pelo descritor já verificado, confere o digest e registra uma vez no inventário antes do linker. A reescrita de SVC e do registrador de thread continua obrigatória.
- [x] Sonda redesenhada: libaetherisolation.so usa syscalls Linux cruas (`svc #0`): openat de /private/etc/hosts e /Users, /dev/null, socket e connect a 127.0.0.1:9 e kill do pai. libaetherdarwin.so contém `svc #0x80` e precisa ser recusada no carregamento. Dados próprios pela Bionic. Unsigned afe71669…, signed 37b6eec2…, mesmo assinante a038bf7f….
- [x] Diretório privado genérico do app. `Descriptors::grant_app_data` (descriptors/volume.rs) dá ao worker um volume com escopo: /data/user/0/<pacote> e /data/data/<pacote> respondem pelo diretório CE, /data/user_de/0/<pacote> pelo DE. As credenciais são do app: UID, grupos de cache, compartilhado e everybody (ProcessList.computeGidsForProcess) e o nível MLS do contexto do processo, que os novos inodes recebem. Antes de anexar, confere a identidade dos dois diretórios (UID, GID, 0700 e app_data_file no nível do app) e pede a access inicial à política. Outros pacotes, o próprio diretório do pacote e o restante de /data continuam fora do volume. Também não há índice de recuperação, trava exclusiva nem remoção em /metadata (has_data_volume). O m03 concede os dois diretórios pelo caminho que o Core já vincula no perfil SBPL, com o filesystem de referência de /data. Observado: files criado com 10009 10009 0771 e u:object_r:app_data_file:s0:c9,c256,c512,c768, como no Android (mkdir com umask 077 e chmod do ContextImpl). A checagem do installd em session.py aceita no CE e no DE do app em execução entradas criadas pelo app, desde que tenham o UID e o nível dele. Teste app_volume_reaches_only_its_private_directories_with_app_credentials.
- [x] Contratos do convidado que a sonda alcançou, com a resposta do Android de referência. socket(AF_INET/AF_INET6) de um app sem o grupo inet devolve EACCES (paranoid networking, inet_create). Nenhum app da sessão recebe o grupo 3003. getppid devolve o pai no host, coerente com getpid. kill de app para outro pid devolve EPERM (sem CAP_KILL e sem UID comum), e kill(self, 0) devolve 0. Grupos de processos e sinais próprios continuam fora do perfil. /dev/null é um dispositivo virtual somente leitura, sempre no fim do arquivo. Testes kill_tests e null_device_is_virtual_and_always_at_end_of_file.
- [x] Código do pacote com `svc` de imediato não Linux é recusado no mmap com EACCES, antes de tocar o espaço de endereços (thread_pointer::inspect_fixed_code). O linker do convidado falha o dlopen, e o app recebe UnsatisfiedLinkError, em vez de o processo morrer. Teste only_a_non_linux_svc_immediate_is_foreign. Teste de native_code_images com ELF mínimo, entrada armazenada alinhada, desalinhada, comprimida, outra ABI e biblioteca inválida.
- [x] Resultado da sonda, idêntico em todas as execuções: `isolation: hosts=-2 users=-2 null=0 socket=-13 connect=-13 parent=-1 data=ok darwin=refused`. O `.so` do APK carregou pelo namespace clns-1 direto de base.apk!/lib/arm64-v8a, sem extração.
- [x] Dois aplicativos em duas sessões simultâneas (counter e isolation, nas duas ordens). Na primeira dupla, o counter terminou antes de receber o segundo `screen_state=on` do áudio (contenção de CPU em 8 GB, um parâmetro a menos na validação). Sozinho e na dupla invertida, passou. A sonda deu o mesmo resultado em todas.
- [x] Matriz 38a e auditorias com as cinco fixtures, e custo da admissão nativa na abertura.

### Resultado do build 38

Aether 0.6.4, build 38. Em 18/12/2026, macOS 27 Apple Silicon, Android 15, NDK 29 e build-tools 36.1.0. O quinto APK, dev.aether.probes.isolation (signed 37b6eec2…beb7, assinante a038bf7f…7632), instala, prepara e abre pelo mesmo caminho genérico das outras fixtures. O código nativo dele roda no worker confinado. Os controles negativos partem desse código, por syscalls Linux cruas, e todos devolvem a resposta do Android de referência para um app sem INTERNET. A biblioteca com `svc #0x80` é recusada no carregamento, e o app continua vivo.

Matriz 38a 44/44 na primeira execução, inclusive volume-off, que falhou uma vez no 37a. Nativo b38eb7e0…a892, CLI 8f560f23…3684. Os casos isolation e isolation-pair (tasks/evidencias/149/isolation.py) conferem a linha exata da sonda, a admissão nativa e a recusa da imagem Darwin, sozinha e ao lado do counter em outra sessão. A admissão de 3 imagens custou 95 e 166 µs, menos de 0,01% da abertura. Auditorias 11/11. Do início até a abertura, de 3,03 a 4,07 s, contra 4,79 a 5,17 s no 37a. A diferença acompanha a máquina ociosa durante a madrugada, e o código do caminho de abertura não mudou. Confinamento entre 5,6 e 13,3 ms. Houve uma queda do primeiro quadro por abertura, recuperada pelo DropRetry. A abertura nativa apresentou 8 quadros (5 no 37a) dentro do hold de 1 s. [Lançamentos](evidencias/148/launch38a.jsonl) · [confinamento](evidencias/148/confinement38a.jsonl) · [Counter](evidencias/148/counter38a.jsonl) · [sessões](evidencias/148/session38a.jsonl).

Limites: a sonda não tem INTERNET, então a rede do app com permissão continua sem contrato. O kill de grupos de processos e os sinais ao próprio processo ainda estão fora do perfil. A leitura de target inteiro, menos as áreas negadas, continua mais larga que o necessário. O artd e o worker do instalador seguem sem perfil (build 39).

### Build 39 · artd e dex2oat

- [ ] Mesmo mecanismo: leitura do DEX e escrita somente do artefato de saída.

### Build 40 · admissão genérica

- [ ] Registro de admissão por digest e assinante em tempo de execução, no lugar da enumeração em compilação, com resolução de launcher pelo PackageManager, inclusive alias. Critérios da AET-062.

### Build 41 · calculadora

- [ ] Admitir Fossify Calculator 1.4.0 (7c5443c2…, assinante affdb124…f292).
- [ ] Bateria funcional: abertura, quadro, entrada, cálculo, persistência, fechamento e reabertura.

## Riscos e reversão

`sandbox_init` é API pública deprecada, e o SBPL não tem contrato estável. Cada versão do macOS precisa dos controles positivos e negativos na matriz. Uma concessão ampla (leitura global, rede ou Mach genérico) reprova o recorte. Reverter o módulo e a chamada juntos para o build anterior. O App Sandbox da AET-037 permanece como referência.

## Critérios de conclusão

- [ ] Worker visual hospedado confinado em produção, com falha fechada.
- [x] Controles negativos originados no código nativo do convidado, inclusive `svc` direto. [Build 38](#resultado-do-build-38).
- [ ] Custo de abertura dentro da dispersão sem perfil, ou custo publicado e aceito.
- [ ] Matrizes da série AET-148 aprovadas em cada build.
