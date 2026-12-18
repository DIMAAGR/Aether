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

### Build 38 · controles do convidado

- [ ] Quinto APK próprio, dev.aether.probes.isolation, com biblioteca JNI arm64 alinhada a 16 KiB, sem compressão. Chamadas Darwin cruas (`svc #0x80`) para abrir /private/etc/hosts, conectar a 127.0.0.1:9 e sinalizar o processo pai, todas negadas. Abrir /dev/null permitido. Escrita e leitura nos próprios dados pela Bionic permitidas.
- [ ] Carregamento de `.so` a partir do APK no ambiente hospedado, pré-requisito da calculadora.
- [ ] Repetir com dois aplicativos e duas sessões (AET-039).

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
- [ ] Controles negativos originados no código nativo do convidado, inclusive `svc` direto.
- [ ] Custo de abertura dentro da dispersão sem perfil, ou custo publicado e aceito.
- [ ] Matrizes da série AET-148 aprovadas em cada build.
