# Decisões arquiteturais

| Estado | Como interpretar |
| --- | --- |
| **Confirmado por documentação ou código-fonte** | Fato sobre o Android, o hospedeiro ou uma tecnologia. Medições locais indicam o ambiente observado. |
| **Decisão aprovada** | Direção já definida para o projeto. |
| **Proposta** | Escolha recomendada, aberta a revisão conforme evidências e necessidades. |
| **Hipótese técnica** | Explicação ou caminho de implementação que precisa ser testado. |
| **Questão aberta** | Ponto sem evidência suficiente para escolher uma abordagem. |
| **Dependente de prova de conceito** | Decisão de adoção condicionada ao resultado de um experimento específico. |

A [pesquisa comparativa](../research/ecosystem/recomendacoes.md) registra propostas de revisão e critérios para decidir com novas provas.

A [viabilidade](../research/viabilidade.md) reúne evidências externas e hipóteses. O [roadmap](../roadmap/roadmap.md) registra testes e critérios de aceitação.

## ADR 001 — Implementar a compatibilidade da plataforma Android

**Estado** — Aprovado.

**Decisão e motivo.** Implementar em espaço de usuário os contratos Android exigidos pelos apps, começando em Apple Silicon com CLI e infraestrutura Rust. A versão do Android identifica a referência de um contrato. Componentes upstream entram individualmente quando reduzem o custo de reproduzir o comportamento.

**Alternativas.** Uma implementação integral em Rust concentraria conhecimento e manutenção de um runtime e de serviços já existentes. Uma VM permitiria reaproveitar a pilha Android e Linux juntas, ao custo de adotar um modelo de execução fora do escopo. Adaptações locais continuam cabendo quando um componente original trouxer dependências desproporcionais ao comportamento necessário.

**Consequências.** A composição inclui somente dependências comprovadas dos apps. Builds Android fornecem artefatos seletivos e referência externa. A cobertura publicada é por contratos, com versões do Aether, das APIs e dos componentes upstream registradas separadamente.

**Revisão.** Reavaliar o reaproveitamento por componente quando build, contrato de kernel, licença ou qualidade de manutenção inviabilizar a opção. Uma mudança no escopo de execução do projeto exige uma decisão nova.

## ADR 002 — Módulos Rust e núcleo mínimo

**Estado** — Proposta.

**Decisão e motivo.** Usar um pacote Cargo com binário e biblioteca, módulos de responsabilidade clara e fronteiras explícitas com o hospedeiro. A estrutura permite validar a execução cedo e concentra o custo de separação onde já houver consumidores. Da inspiração no QGK, usar o núcleo mínimo e a separação de responsabilidades, com dependências diretas e composição estática. [QGK no Aether](../architecture/qgk.md)

**Alternativas.** Um workspace com crates desde o início impõe fronteiras de compilação e facilita distribuição separada, mas congela divisões ainda especulativas. Uma estrutura totalmente plana fica barata para um teste curto, mas mistura rapidamente análise de ELF, memória do host e supervisão.

**Consequências.** A primeira prova tem menos fronteiras internas. O pacote poderá ganhar módulos e crates conforme aparecerem responsabilidades com fronteiras próprias.

**Revisão.** Extrair crates quando houver consumidores independentes, necessidades diferentes de build, testes ou distribuição, ou uma fronteira estável que ganhe isolamento de compilação. Introduzir contratos de plataforma conforme capacidades reais surgirem.

## ADR 003 — CLI supervisora e runner em processo filho

**Estado** — Proposta.

**Decisão e motivo.** Iniciar com um runner em processo filho, potencialmente como um modo do próprio executável. A CLI mantém controle sobre timeout, status e falhas e pode executar em modo headless.

**Alternativas.** Rodar tudo no processo da CLI simplifica o protótipo, com risco de a falha do convidado derrubar a supervisão. Um binário separado oferece um limite de distribuição e assinatura mais explícito. Um daemon atende a sessões persistentes ou serviços compartilhados, ao custo de IPC e ciclo de vida adicionais.

**Consequências.** A CLI continua disponível após falha controlada no filho. Assinatura, isolamento e autenticação de IPC permanecem decisões verificadas em separado.

**Revisão.** Separar o binário quando entitlements, assinatura ou isolamento de acesso exigirem políticas diferentes. Considerar daemon se testes de serviços reais mostrarem estado compartilhado ou persistência além da vida da CLI.

A prova ad hoc confirmou que o modo em processo filho funciona em um bundle com App Sandbox para fixtures dos próprios recursos. Hardened Runtime impediu a execução do mesmo ELF na primeira instrução. A escolha de empacotamento para distribuição segue em aberto. [AET-037](../../tasks/037-perfil-runner-macos.md) A AET-092 mediu as rotas de publicação sob Hardened Runtime. Se `allow-jit` for adotado, restringir o entitlement ao runner é um motivo previsto acima para separar o binário. A proposta segue sem decisão. [AET-092](../../tasks/092-publicacao-codigo-hardened-runtime.md) A AET-093 implementou a rota `MAP_JIT` atrás do recurso `jit-publication`, desligado por padrão, sem alterar assinatura nem entitlements de produção; a validação de segurança ficou inconclusiva e nenhuma ADR é aberta até a promoção. [AET-093](../../tasks/093-publicacao-jit-experimental.md)

## ADR 004 — Começar por uma função ELF Android ARM64

**Estado** — Aprovado para o objetivo da primeira prova. A estratégia de carregamento permanece dependente de prova de conceito.

**Decisão e motivo.** Exercitar via CLI um ELF ARM64 do NDK compatível com 16 KiB e sem dependências externas, executado no filho, com uma função de assinatura fixa e resultados observáveis. Isso separa a viabilidade do carregamento e da chamada dos problemas de DEX, Bionic, syscalls e framework.

**Alternativas.** Transcodificar o artefato para Mach-O pode facilitar integração com o carregador do host, mas adiciona decisões de conversão antes de entender as dependências reais do ELF. Adaptar o linker completo da Bionic desde o início amplia o teste para sua inicialização e seu conjunto de contratos Linux. Inspecionar ELF sem executá-lo é uma etapa de diagnóstico.

**Consequências.** Uma resposta correta prova um recorte de ELF e chamada. Linking dinâmico, Bionic e comportamento de apps ganham critérios próprios.

**Revisão.** Reavaliar o carregador escolhido se o mapeamento com proteção adequada falhar, o conjunto de relocações crescer ou os artefatos reais justificarem preservar mais do linker do AOSP.

## ADR 005 — Hospedar o ART Android original

**Estado** — Preferência inicial aprovada. A viabilidade e o caminho de integração dependem de provas.

**Decisão e motivo.** Priorizar ART e bibliotecas da variante Android/Linux ARM64 em ELF, com interpretação antes do JIT. Essa rota preserva mais componentes upstream e valida o ambiente de que os apps dependem.

**Alternativas.** Recompilar para Darwin/Mach-O permite usar diretamente recursos do Mac, com custo de adaptar build, tamanho de página, sinais, TLS e dependências. Converter DEX para uma JVM ou usar um interpretador próprio muda as hipóteses de compatibilidade de classes, JNI e comportamento gerenciado. Comparar as alternativas com a mesma fixture e seus resultados. [Auditoria do build e dos contratos](../research/art.md) · [Rotas comparadas](../research/ecosystem/recomendacoes.md#provas-que-decidem-a-rota)

**Consequências.** O carregador, a Bionic e as interfaces Linux ganham provas antes de DEX. Os artefatos selecionados precisam ser coerentes. JIT terá configuração e validação próprias.

**Revisão.** Medir a inicialização do processo com Bionic, TLS, sinais e a primeira classe DEX em modo interpretado. Se houver bloqueio, identificar a dependência precisa e medir o custo de uma adaptação localizada antes de trocar de estratégia. Usar o resultado de JIT em decisão separada sobre compilação em runtime.

## ADR 006 — Contrato de 16 KiB e fronteira de memória

**Estado** — Recorte inicial aprovado. Os artefatos de referência e os mecanismos de mapeamento ainda precisam de validação.

**Decisão e motivo.** Usar o comportamento de páginas de 16 KiB documentado no AOSP desde o Android 15 e exigir ELF ARM64 compatível com essa granularidade nas primeiras provas. A escolha coincide com a granularidade medida no Mac de referência e elimina a necessidade inicial de representar proteções menores que uma página do host. Manter a semântica Linux/Android de memória na camada convidada e o mapeamento real e as proteções W^X no backend.

**Alternativas.** Aceitar layouts de 4 KiB desde o início exigiria tratar conflitos de proteção e offsets, com cobertura limitada. Para a referência dos testes, outra build ou revisão upstream pode fornecer evidência do mesmo contrato de 16 KiB. [Viabilidade e alternativas futuras](../research/viabilidade.md#android-15-arm64-com-páginas-de-16-kib)

**Consequências.** Layouts exclusivos de 4 KiB são rejeitados por ora. A camada Linux continua responsável pela semântica convidada enquanto o backend aplica as proteções reais do host.

**Revisão.** Reavaliar os artefatos de referência se uma prova não conseguir obter um conjunto coerente de 16 KiB. Avaliar ELF de 4 KiB quando um app-alvo exigir esse suporte e houver uma estratégia testável que preserve a proteção de memória.

## ADR 007 — Composição de capacidades por sessão

**Estado** — Proposta. Ativação no primeiro uso, cache e compartilhamento dependem de medição.

**Decisão e motivo.** Começar com uma composição explícita das dependências comprovadas pela fixture. Isso permite testar ordem, segurança e limpeza antes de introduzir serviços persistentes ou inicialização preguiçosa.

**Alternativas.** Inicializar todos os serviços simplifica descoberta, mas amplia o custo e a superfície exposta de cada sessão. Ativar tudo sob demanda desde o início exige coordenação de dependências, concorrência e falhas antes de conhecer os casos reais.

**Consequências.** A prova registra quais recursos iniciam e em que ordem. Otimizações de memória são decisões locais quando houver ganho observável e evidência de isolamento. A CLI segue sendo o primeiro ponto de integração.

**Revisão.** Medir startup e memória das mesmas sessões, custo de primeiro uso, duplicação entre apps e efeitos do encerramento. Introduzir compartilhamento ou parada por ociosidade quando o caso justificar e os testes de separação passarem. [Arquitetura de sessão](../architecture/arquitetura.md#inicialização-sob-demanda)

## ADR 008 — Aplicar o QGK ao comportamento por posse, tipos e composição

**Estado** — Decisão aprovada em 4 de dezembro de 2026.

**Decisão e motivo.** A filosofia do QuickGate Kernel orienta o comportamento do Aether, e não apenas a organização dos diretórios. O ciclo Gate In → Couple → Execute → Gate Out é expresso por posse, estados representados por tipos, RAII e composição explícita. Uma capacidade é resolvida uma vez e depois invocada diretamente, sem intermediário nos caminhos frequentes. A composição por sessão do [ADR 007](#adr-007--composição-de-capacidades-por-sessão) é a direção para os componentes de um app. O Aether não cria mecanismos paralelos aos que o Android upstream já fornece, como linker, namespaces, `servicemanager` e PackageManager, sem justificativa técnica registrada. Os oito critérios para introduzir abstrações do [QGK no Aether](../architecture/qgk.md#18-critérios-para-introduzir-abstrações) são permanentes. A auditoria do M00 mostrou que o fluxo de execução já segue esse modelo.

**Alternativas.** Um gerenciador de Gates com registro, roteador e estados em runtime reproduz a terminologia original, mas acrescenta indireção, estado compartilhado e falhas parciais sem consumidor, e não isola código nativo convidado. Tratar o QGK apenas como inspiração de diretórios perde a disciplina de ciclo de vida e de resolução que ele oferece.

**Consequências.** Novas capacidades começam como tipos e funções concretas com dono claro. Registro, roteamento, ciclo de vida compartilhado e política entram somente quando cumprem os oito critérios. A diferença entre capacidades globais, por processo, por sessão e adquiridas sob demanda passa a orientar o modelo de posse, conforme essas capacidades surgirem.

**Revisão.** Revisar quando a primeira sessão ou o primeiro serviço com ciclo de vida próprio existir, ou se uma medição mostrar que resolução repetida ou despacho estático limita o desempenho. Mudar os critérios exige um novo registro neste documento.

## ADR 009 — Container de aplicativo AET e integração com o host

**Estado** — Decisão aprovada quanto aos elementos e responsabilidades, em 4 de dezembro de 2026. Layout, schema e detalhes de integração em proposta. Questões abertas em [Aplicativos](../architecture/aplicativos.md#9-questões-abertas).

**Decisão e motivo.** O Aether guarda apps instalados em um container próprio, `.aet`, separado de quatro outros elementos:

- o APK original, preservado sem alterações;
- o ambiente de dados;
- o launcher nativo `.app`, opcional e só de integração;
- o runtime compartilhado, que não é duplicado por app.

O formato lógico do container é independente de plataforma. No macOS, o `.aet` é um diretório apresentado como pacote pelo Finder. O Aether.app declara os tipos `.aet` (exportado) e `.apk` (importado) e recebe os eventos de abertura. Duplo clique em `.apk` abre a confirmação de instalação, e duplo clique em `.aet` executa o app sem depender de launcher. A integração com o host fica em `platform`, e a instalação e a execução ficam com `core/app` e os subsistemas. O motivo é oferecer uma experiência nativa sem recompilar apps, sem duplicar o runtime e sem acoplar o formato a um sistema operacional.

**Alternativas.**

- **Executar o APK a cada abertura, sem instalação:** não guarda dados, identidade nem validação reaproveitável. Continua disponível como ambiente descartável.
- **Um `.app` por aplicativo com o runtime embutido:** duplica o runtime e prende o formato ao macOS.
- **Container em arquivo único:** facilita mover e exportar, mas dificulta a atualização atômica e o acesso aos dados. É candidato para a exportação e para o Windows.
- **Árvore compartilhada no estilo `/data/app` e `/data/data`:** fica mais próxima do Android, mas não é portátil por app.

**Consequências.** Surge uma camada de ambiente com container, índice, transações e migrações, e o app ganha identidade estável (`instance_id`) além do pacote e do signatário. A execução de APKs de terceiros continua condicionada à admissão ([AET-062](../../tasks/062-admissao-apks-terceiros.md)). Nada disso entra antes de M05 ter um app executando, salvo especificação, assinatura e política, que não dependem do runtime.

**Revisão.** Revisar o layout quando a primeira instalação real ([AET-074](../../tasks/074-instalacao-aet.md)) ou o perfil Windows mostrarem limitações. Uma mudança do schema maior exige migração ([AET-081](../../tasks/081-migracao-aet.md)).

## ADR 010 — Modos de uso sobre um único runtime

**Estado** — Decisão aprovada em 4 de dezembro de 2026. Integração com ADB e Flutter em hipótese, dependente das provas do M10.

**Decisão e motivo.** O Aether atende três modos de uso:

- **Consumer:** instalador, Finder, `.aet` e `.app`;
- **Developer:** ADB, Flutter Tools, IDEs, hot reload e DevTools, como alternativa potencial ao emulador Android;
- **Automation:** CLI, execução headless, ambientes descartáveis, resultados estruturados e CI/CD.

Os três consomem as mesmas capacidades: um gerenciamento de aplicativos em `core/app` sobre um único runtime. O runtime não depende de interface gráfica, Finder, Launch Services, launchers nem container persistente. Uma sessão precisa de pacotes, de um ambiente (descartável, reutilizável ou persistente) e de uma decisão de autorização.

Ferramentas Android existentes são atendidas sem modificar o Flutter SDK nem os projetos. Componentes upstream do ADB são reaproveitados antes de implementar protocolos próprios. Os modos Developer e Automation têm políticas próprias de autorização de deployment, sem desligar a verificação de assinatura nem o isolamento do host. Afirmações de desempenho exigem benchmarks reproduzíveis contra o Android Emulator e um dispositivo.

**Alternativas.**

- **Um runtime por modo:** triplica manutenção e diverge em comportamento.
- **Modo Developer como plugin do Flutter SDK:** exige modificar as ferramentas e não atende Android Studio nem ADB.
- **ADB reimplementado do zero:** custa mais e diverge do protocolo real. Fica como alternativa caso o upstream não seja hospedável.

**Consequências.**

- Pontos de entrada e políticas variam por modo; o runtime não.
- O primeiro app roda em ambiente descartável, e a instalação persistente é uma camada adicional.
- O planejamento ganha os marcos M09 · Application Management e M10 · Developer Workflow, que reúnem tarefas existentes e novas.

**Revisão.** Revisar após o inventário das operações ADB e Flutter ([AET-084](../../tasks/084-inventario-adb-flutter.md)) e a primeira medição do ciclo de desenvolvimento ([AET-088](../../tasks/088-bench-ciclo-dev.md)).

## Decisão de admissão da consolidação pré-AET-008

Admitir o pedido PF_X em PT_GNU_STACK mantendo a pilha do host NX, confirmada antes da chamada. Manter a rejeição de segmentos exclusivamente executáveis enquanto a primitiva disponível no Mac permitir leitura. A alternativa de instrumentar cada acesso tem custo de complexidade e desempenho na execução direta. Reavaliar com nova primitiva do host e uma prova de bloqueio efetivo de leitura. Preservar a rejeição antecipada de alvos de relocação sem escrita e RELRO fora dos limites graváveis. [Experimentos](../engineering/consolidacao-pre-aet-008.md)

No perfil de 16 KiB, o Aether rejeita esta fixture ao validar o alinhamento de PT_LOAD, antes de reservar memória. O Android de referência entra em dlopen e reporta tabela de hash dinâmica ausente. Antecipar a rejeição evita mapear uma imagem fora do perfil. A suíte conserva a divergência estrita e verifica os dois diagnósticos na baseline. Reavaliar a admissão se um aplicativo real justificar suporte ao layout de 4 KiB. [AET-061](../../tasks/061-compatibilidade-4k.md)

## Recorte da primeira importação ELF

A AET-008 usa ABS64 e um provedor folha identificado por SONAME ao lado do consumidor. O objetivo é testar resolução, ABI e propriedade com os mesmos binários do Android. O loader grava o endereço antes de selar RELRO e a CPU executa a instrução de chamada emitida pelo NDK. Um dispatcher por chamada acrescentaria trabalho após a resolução. Um linker genérico exigiria definir busca, interposição e namespaces antes de validar a inicialização do Bionic. O recorte atual conserva um diagnóstico explícito para dependências além da prova. Reavaliar essa escolha nas provas da entrada ELF e do linker upstream, ou quando uma nova fixture exigir outro contrato. [AET-008](../../tasks/008-importacao-elf.md) · [AET-012](../../tasks/012-bionic-e-linker.md)

## ADR 011 — Ponteiro de thread Android no backend macOS

**Decisão aprovada e medida na AET-014.** Preservar o ELF original em disco. Na carga do linker identificado por SHA-256, adaptar na cópia privada os acessos a `TPIDR_EL0` com endereços e opcodes validados contra o inventário da desassemblagem. Cada acesso desvia diretamente para um trecho ARM64 que lê ou escreve a célula TLS da thread Darwin e retorna à instrução seguinte. A célula pertence à sessão. A adaptação ocorre antes da publicação das páginas RX. Execução ARM64 direta descreve a CPU que executa o código. A identidade integral das instruções só se aplica às posições que conservaram os bytes do ELF.

| Alternativa | Consequência para a prova |
| --- | --- |
| Usar o registrador físico | Menor custo de instruções. A suspensão confirmada perdeu o ponteiro nas duas threads do M3. |
| Reservar x18 ou inferir a thread pela pilha | x18 tem contrato próprio no Darwin e no ShadowCallStack. Uma troca de pilha pode ocorrer dentro da mesma thread. |
| Adaptar Bionic e recompilar | Exige outra revisão binária e uma auditoria dos acessos inline gerados pela toolchain. |
| Adaptar somente os acessos auditados, com TLS nativo do host | Mantém o mesmo arquivo upstream. A consulta à célula e a preservação de estado custam tempo por acesso e duas páginas RX para os trechos auxiliares do linker testado. |

O perfil admite um único linker e as janelas próprias de teste. Cada acesso preserva os GPR da ABI, SP, SIMD, NZCV, FPCR e FPSR. x18 permanece reservado no host. O classificador exige evidência viva do ponteiro, do PC, dos desvios e das permissões. As diferenças de ASLR são normalizadas somente para o pool de literais no início da área de stubs. Revisar com outra build, uso efetivo de x18, entrega de sinal dentro de um stub ou um custo demonstrado na aplicação.

**Atualização da AET-090 — estratégia `tlv` em produção.** Cada sítio desvia para um stub que chama diretamente o thunk TLV do Mach-O pelo descritor da célula, em vez da ponte de 688 bytes. A convenção do thunk é a do compilador (`CSR_Darwin_AArch64_TLS` no LLVM): ele preserva tudo exceto x0, x16, x17 e LR, e o stub salva só esses e NZCV, num quadro de 32 bytes, com o destino como temporário. Destinos x0, x16, x17, x18 e LR e o `msr` usam um quadro de 48 bytes. `mrs xzr` vira NOP. O acoplamento da sessão instancia o bloco TLV da thread, e o stub percorre só o caminho rápido do dyld. Uma thread sem acoplamento cai no caminho lento, coberto pela mesma convenção. A estratégia é resolvida antes da publicação RX e fica gravada nos bytes, sem despacho no acesso. A ponte continua selecionável como referência (`Strategy::Bridge`).

| Alternativa medida na AET-090 | Classificação | Decisão |
| --- | --- | --- |
| Ponte de 688 bytes (AET-014) | Produção | Referência no harness. O quadro custa 11.4 ns dos 11.9 ns por acesso. |
| Stub da convenção TLV | Produção | Adotada. 1.95 ns por leitura independente e 3.54 ns por par leitura e escrita. |
| A: `pthread_getspecific` com quadro completo | Produção | Descartada. Mesmo custo da ponte. |
| B: `pthread_getspecific` com o corpo conferido | Requer ADR | Descartada. Empata com a TLV e depende de um corpo que não é contrato. |
| C: TSD direto por `TPIDRRO_EL0` | Experimento | Limite inferior (0.86 ns), só no build `tls-variants`. |

Consequências: a correção passa a depender da convenção do thunk TLV e do primeiro campo do descritor, o mesmo que o código gerado pelo clang lê. Os stubs ocupam 29 272 bytes no linker auditado, contra 26 560 da ponte. Com o modo `custom-x18-abi` ativo, o thunk vira chamada ao Darwin e cada acesso volta ao custo da ponte (12.6 ns medidos). Revisar se a convenção do thunk mudar, se o thunk do descritor não for o `_tlv_get_addr` esperado, se a AET-091 adotar o modo custom ou se surgir contrato público para estado por thread sem chamada. [Resultados da AET-090](../../tasks/090-otimizacao-tls.md#resultados) [Prova e benchmarks](../../tasks/014-tls-e-registros.md) · [Otimização do hot path (AET-090)](../../tasks/090-otimizacao-tls.md) · [x18 e ShadowCallStack (AET-091)](../../tasks/091-x18-e-shadow-call-stack.md)

## ADR 012 — Proteções de dados e RELRO no espaço convidado

**Decisão aprovada.** A AET-006 publica segmentos com sua proteção final e a AET-007 sela o RELRO das bibliotecas após a relocação. O linker upstream sela seu próprio RELRO após a autorrelocação e alterna a proteção de outros dados ao longo da sessão. Na revisão fixada, o trace mostra a proteção R em +0x160000..+0x16c000 para o RELRO e a sequência R → RW → R em +0x178000..+0x17c000, dentro da BSS. [AET-015](../../tasks/015-contratos-linux-memoria.md) · [AOSP](https://github.com/aosp-mirror/platform_bionic/blob/android-15.0.0_r1/linker/linker.cpp)

O loader possui e libera a reserva. O espaço Linux recebe autorização sobre as páginas de PT_LOAD, com finalidade definida pelo ELF validado. O backend aplica a proteção efetiva. A primeira transição para R sela cada página de RELRO após sucesso do host. Dados originalmente graváveis fora do RELRO podem alternar entre R e RW. Código RX, dados de leitura estática, guardas, stubs e memória do host ficam protegidos pela finalidade ou pela ausência de autorização. MAP_FIXED, munmap e mremap ficam limitados aos mapeamentos administrados pelo espaço Linux.

**Alternativas.** Autorizar toda a reserva para mprotect permitiria atravessar guardas e reabrir RELRO. Tornar todas as reduções de proteção definitivas interromperia a alternância observada no linker. A autorização por página mantém explícitos o dono e o ciclo de vida da região.

**Contrato de arquivo.** A AET-067 resolve o descritor convidado para um arquivo aberto com identidade, acesso e vida útil explícitos. A AET-015 valida offset, tamanho, destino, modalidade privada ou compartilhada e proteção. Ela possui o mapeamento até sua liberação. Um close no convidado não invalida um mapeamento existente. O número do descritor convidado nunca é usado como descritor Darwin.

**Revisão.** Reavaliar após a primeira carga de biblioteca pelo mapeamento de arquivo, ao introduzir múltiplas threads no processo ou diante de um pedido para alterar uma página selada. Preservar a observação das proteções efetivas e a prova de exclusão das regiões do host.

**Validação no M02.** Os cinco ELF de biblioteca aceitos usam janelas PT_LOAD RX identificadas pelo hash do arquivo inteiro. O backend prepara os bytes em páginas privadas, publica como RX e substitui o destino de `MAP_FIXED` pelo objeto RX via Mach VM. O espaço Linux retém os stubs enquanto qualquer página correspondente permanece mapeada. O perfil publica também os offsets de RELRO auditados. O linker sela as cinco regiões com `mprotect`, e a política impede a reabertura para escrita. Sessões com builds diferentes exigem novo inventário e diferencial. [Evidência de memória](../../tasks/015-contratos-linux-memoria.md)

## ADR 013 — x18 auditado e sinais no processo de prova

**Decisão adotada para o M02.** Os acessos explícitos a x18 no linker e na libc fixados são adaptados na carga para uma célula por thread, com o conjunto fechado de opcodes e offsets conferido pelo SHA-256. A ponte preserva o contexto Darwin. A estratégia TLV de TPIDR_EL0 continua independente. O gate recusa o padrão SCS auditado antes de mapear. O processo de prova usa assinatura ad-hoc e os binários Android permanecem intactos em disco. [AET-091](../../tasks/091-x18-e-shadow-call-stack.md)

O backend instala uma pilha de sinal Darwin sobre dados graváveis do convidado e a mantém reservada até a restauração. O subsistema Linux traduz a máscara e a disposição, projeta o contexto AArch64 no formato Linux e usa a retomada do Darwin para aplicar o contexto após o handler. A prova de `SIGSEGV` usa código RX admitido, pilha alternativa e retomada dentro da mesma janela RX, com SP preservado. O contexto do convidado leva o x18 lógico. O Darwin retém seu x18 físico. Sinais sem equivalente Darwin têm disposição consultável no espaço Linux, com entrega ainda fora do perfil. [AET-017](../../tasks/017-sinais-e-contexto.md)

**Alternativas.** O modo público `custom-x18-abi` protege o x18 físico e exige entitlement e transições em todas as chamadas ao Darwin. Ele recolocaria o quadro completo no caminho do TLS e requer testes adicionais de assinatura e entrega de sinais. Recompilar Bionic com outra ABI mudaria o artefato de referência. Adaptar somente os sítios conhecidos tem custo localizado e mantém as instruções restantes na execução ARM64 direta.

**Consequências e revisão.** A admissão atual é específica da build e a recusa SCS é heurística. Revisar ao aceitar um ELF com outros usos de x18, ao suportar ShadowCallStack, ao entregar sinais dentro das pontes ou ao habilitar o perfil distribuído. O gate segue limitado a artefatos próprios. [R12 e Q04](../research/registro.md)

## ADR 014 — Mediação localizada de syscalls Linux

**Decisão aprovada para o M02.** Os `svc` auditados no ELF original mudam para desvios diretos em uma cópia da imagem. A ponte preserva os registradores e o estado SIMD, NZCV, FPCR e FPSR. x0 recebe o resultado Linux, inclusive `-errno` quando aplicável. O subsistema Linux interpreta o número da syscall, valida a posse dos argumentos e aplica a política convidada. O backend executa apenas operações Darwin selecionadas para atender aos contratos. A syscall fora do perfil termina o worker com o número e o motivo registrados. [Prova de bootstrap](../../tasks/012-bionic-e-linker.md)

**Alternativas.** Encaminhar números Linux ao Darwin usaria outra tabela e poderia efetuar operações diferentes. Recompilar todos os consumidores reduziria a cobertura dos binários originais. Instrumentação contínua acrescentaria despacho às instruções fora das fronteiras.

**Consequências e revisão.** O perfil combina ELF upstream com recursos explícitos e uma tabela de contratos exigidos pelas provas. Toda nova syscall exige um consumidor e validação do resultado. Revisar se um novo artefato exigir outro layout de contexto, caminhos além das exportações ou outra política de execução do host.

**Validação no M03.** No Android de referência, o vDSO executou `svc #0` para consultar o relógio de CPU do DEX Probe. No Aether, o auxv sem `AT_SYSINFO_EHDR` leva o Bionic original ao seu próprio wrapper, já mediado. O diferencial confirmou o retorno, `EFAULT`, a estrutura de saída e a retomada de um sinal entre chamadas. A escolha conserva o fallback upstream. Revisar diante de um consumidor que dependa diretamente do vDSO, de outra operação observada ou de uma interrupção dentro da ponte. [AET-019](../../tasks/019-syscall-direta.md)

## ADR 015 — Endereços baixos do heap ART

**Estado** — Decisão aprovada e consolidada em 6 dez. 2026, com a conclusão da [AET-024](../../tasks/024-alternativas-art.md). A rota provisionada é alternativa opcional e depende de prova.

**Decisão registrada no M03.** A primeira prova mantém o `dalvikvm64`, a `libart.so` e a libcore originais da mesma build. O perfil usa interpretação, JIT desativado e o fallback sem imagem de boot observado na referência. O Bionic mantém o papel de linker e a política dos namespaces. O Aether mede o pedido real do ART por um intervalo baixo e a decisão do host, desfaz o mapeamento alternativo e encerra o diagnóstico quando o host só oferece endereços altos. [Prova do ART](../../tasks/023-dex-interpretado.md) · [AET-024](../../tasks/024-alternativas-art.md)

**Motivo.** A build emprega referências comprimidas de 32 bits sem base de heap. No runner ARM64 convencional, o limite inferior de 4 GiB impediu o pedido fixo e fez a tentativa por preferência produzir um endereço alto. A mesma faixa foi confirmada disponível por mmap no Android de referência. [Prova isolada](../../tasks/evidencias/024-low4g.txt) · [XNU da regra convencional](https://github.com/apple-oss-distributions/xnu/blob/f6217f891ac0bb64f3d375211650a4c1ff8ca1ea/bsd/kern/mach_loader.c#L895-L904)

**Revisão em 4 dez. 2026.** A rota autorizada no macOS 27 usa o layout ARM64 do Wine com `__PAGEZERO` de 8 GiB, `.app` assinado e entitlement restrito provisionado pela Apple. A prova ad hoc confirmou o Mach-O e o cache do dyld acima de 8 GiB. O mapeamento baixo de 64 MiB continuou recusado. A hipótese de que o perfil provisionado ofereça a faixa necessária em páginas de 16 KiB está em aberto. [Evidência](../../tasks/evidencias/024-layout-macos.txt) · [Wine !12716](https://gitlab.winehq.org/wine/wine/-/merge_requests/12716)

**Alternativas e consequências.** Um porto com outro layout de referências exige mudanças no runtime e em seus consumidores. Tradução adicional mudaria o caminho quente. O layout provisionado pode preservar ART e Bionic originais, com W^X e execução direta no restante da imagem. A dependência de assinatura, validade do perfil e disponibilidade para distribuição precisa de evidência própria antes de uma adoção geral.

**Revisão da estratégia.** A AET-024 demonstrou uma arena alta alinhada de 4 GiB em ARM64 nativo, páginas de 16 KiB e SIP ativo. A prova usou assinatura ad hoc. O caminho Wine fica opcional. Para heap alto, priorizar uma variante mínima em fonte da revisão ART pinada, com ELF e ABI Android na fronteira. A auditoria do ELF encontrou opcodes idênticos com tipos diferentes, além de consumidores JNI e GC que exigem contratos próprios. A variante em fonte preserva essa informação. [Arena alta](../research/art-high-heap.md) · [Auditoria da build](../research/art-reference-contracts.md)

**Consequências e critérios de integração.** Manter slots de 32 bits e base estabelecida na carga. Testar `ADD ... UXTW` como forma geral e fundir com o acesso onde o deslocamento e a ISA permitirem. O proprietário mantém regiões e proteções no backend. CPU e memória têm o mesmo peso na validação. Registrar pressão de cache e registradores, código e metadados, footprint, residência, picos, páginas modificadas e recuperação. A variante exige binários coerentes, DEX real e exceções, prova de GC e comparação com o Android de referência. Para a rota provisionada, continuam exigidos os 64 MiB abaixo de 4 GiB, proteção, liberação e ausência de conflito com dyld. Revisar a escolha quando uma execução de DEX revelar um custo ou requisito que a faça perder para outra rota. [Baseline da arena](../engineering/baseline-heap-art.md) · [Provisionamento opcional](../research/art-layout-macos.md)

**Decisão consolidada em 6 dez. 2026.** No runner macOS convencional, o ART roda pela variante Android ELF da revisão pinada com os patches 0001 a 0004. A variante usa arena alta alinhada de 4 GiB, slots de 32 bits com offset em bytes, base do processo e `ADD … UXTW` no decoder. Bionic, namespaces, ABI Android e loader padrão ficam na fronteira, com W^X e sem `MAP_JIT`. A APEX `d07ebc31…` cumpriu os critérios acima:

- binários coerentes e auditados;
- DEX real com exceções;
- GC móvel com heap verificado, raízes, barreiras e recuperação, equivalentes ao Android;
- CPU, memória e GC medidos contra a mesma variante e contra o ART original no emulador.

A rota inspirada no Wine continua independente e opcional. [AET-023](../../tasks/023-dex-interpretado.md#apex-com-o-0004) · [Evidência final](../../tasks/evidencias/023-apex-0004.txt) · [AET-024](../../tasks/024-alternativas-art.md)

**Limites e condições de revisão.** O recorte vale para o interpretador C++, sem imagem de boot, JIT ou AOT, e para o SemiSpace. Ampliar para JIT, AOT, imagem de boot, outro coletor ou cartões consumidos pelo coletor exige nova prova. A chamada JNI de Java para C fica na AET-025. Revisar a decisão se:

- a [AET-102](../../tasks/102-sincronizacao-e-codec.md) atribuir ao codec a diferença de pausa de GC, hoje de 1,7 a 1,9 vez a da mesma variante no emulador;
- uma ampliação exigir referências mais largas ou registrador reservado;
- a rota provisionada for demonstrada com custo menor.

Toda nova APEX ou novo patch exige build reproduzível, auditoria e admissão por hash. [Limites atuais](../../tasks/024-alternativas-art.md#limites-atuais)

## ADR 016 — ProcFS por sessão e threads do Bionic

**Decisão aplicada no M03.** Resolver cada nó virtual no subsistema Linux e entregar seu conteúdo pelos descritores da sessão. Renderizar `stat` e `maps` sob demanda, conservar o cursor durante leituras parciais e atualizar após voltar ao início. A identidade, o SP, os nomes e os intervalos vêm do convidado. Consultar o backend para a proteção efetiva apenas nos intervalos autorizados. Novos consumidores acrescentam nós e testes ao mesmo caminho de descritores. [ProcFS no Linux](https://kernel.org/doc/html/v6.15/filesystems/proc.html)

**Motivo e alternativas.** Bionic descobre a pilha inicial pelos dois arquivos, e o ART cria threads pelo Bionic original. Ler um inventário do processo Darwin poderia expor regiões alheias à sessão. Monitorar continuamente custaria trabalho sem leitores. Respostas fixas perderiam as mudanças de proteção, offset e propriedade. O recorte atual conserva o domínio dos dados no convidado e usa o backend para a operação efetiva.

**Contrato de threads.** Admitir somente os sítios de `clone` e desmontagem de pilha auditados na libc pinada. Estabelecer contexto Darwin, pilha, TID e TLS antes de iniciar o código da thread. A thread destacada troca para a pilha Darwin antes de liberar a reserva convidada. O subsistema Linux mantém a posse, sincronização e entrega de sinais entre as threads registradas. [Clone do Bionic ARM64](https://android.googlesource.com/platform/bionic/+/361ba86734fb2821a6adcfdf775db8abd04e0de0/libc/arch-arm64/bionic/__bionic_clone.S)

**Consequências e revisão.** O formato de `stat` mantém os campos e as posições do Linux. Parte da contabilidade de processo e memória ainda é ausente. O snapshot de `maps` corresponde ao recorte de proteção efetiva do host e aos nomes do convidado. Revisar ao adicionar métricas como PSS e RSS, novos perfis de `clone` ou consumidores externos de diagnóstico. [Diferencial e limites](../../tasks/023-dex-interpretado.md#dex-real-com-procfs-e-threads)

**Amostragem de memória.** O ProcFS de memória consulta somente os intervalos do convidado e conserva o maior RSS observado. Usar números do processo Darwin inteiro misturaria pilhas, código e metadados do host no resultado. A análise por intervalo preserva a atribuição e evita instrumentar os acessos do convidado. RSS e páginas privadas refletem o backing Mach. Picos entre leituras e PSS compartilhado continuam sem observação equivalente ao Linux. Revisar quando houver contabilidade por página de memória compartilhada ou requisito de pico contínuo. [Métricas e teste diferencial](../../tasks/023-dex-interpretado.md#procfs-de-memória)

## ADR 017 — Cinco pilares físicos e composição estática do QuickCore

**Estado** — Aprovado pelo mantenedor em 6 dez. 2026. A revisão 2 define a direção oficial. A execução autorizada nesta entrega cobre os lotes 1 e 2.

**Decisão.** Manter um pacote Cargo. Em `src`, `main.rs` entra em `interfaces/cli`, `lib.rs` preserva a API, `core/app` compõe operações e supervisiona o worker, `subsystems` possui os contratos do convidado, `platforms` fornece primitivas nativas e `shared` reúne operações independentes de domínio. Adotar a [árvore de destino e os donos de cada responsabilidade](../research/architecture-proposal.md#árvore-proposta-e-destinos). Os seis grupos conceituais do QuickCore recebem código à medida que suas responsabilidades se materializam. Posse, invariantes, coesão e direção da dependência podem justificar uma fronteira com um único consumidor.

**Alternativas.** Conservar os nomes da primeira prova manteria em desacordo o código e a convenção escolhida. Separar crates agora congelaria APIs internas. Uma tabela dinâmica de capacidades no caminho SVC introduziria um novo acesso onde já há destinos ligados. Usar módulos privados, valores concretos, seleção no preparo e reexports permite alterar a organização sem esse custo.

**Contratos.** Linux possui errno, validação, autorização de páginas e semântica de entrega de sinais. O backend possui VM, publicação física, contexto e TLS Darwin. A integração ARM64 contém cinco chamadas Assembly → Linux documentadas na [auditoria de ligação](../research/architecture-audit.md#a-ponte-estática-arm64--linux). A ligação direta, a continuação, os registradores e a pilha são parte da ABI. Na entrada, o chamador conserva as reservas do PIE, do intérprete e da pilha. Na publicação de arquivos executáveis, os mapeamentos Linux retêm por referência a reserva auxiliar dos stubs enquanto houver fragmentos vivos. O worker termina em falha fechada após publicação parcial e o supervisor recolhe o filho. Preservar W^X, a configuração experimental de MAP_JIT, hashes, API, diferenciais Bionic/ART e desempenho medido em condições comparáveis.

**Consequências e revisão.** Cada movimento leva seus consumidores físicos e os oráculos na mesma unidade de reversão. O protocolo de reutilização de workers, a revogação dinâmica e otimizações dos lotes 12/13 são condicionais e estão fora da autorização. Mudanças de ABI convidada, isolamento, política de falha ou custo do caminho quente exigem decisão explícita e provas específicas antes da adoção. A matéria mais ampla do ADR 002 conserva seu próprio estado. [Convenções](../../RULES.md) · [Migração](../research/architecture-migration.md) · [Matriz](../compatibility/matriz.md) · [Dependências](../compatibility/componentes.md) · [Riscos R01–R03](../research/registro.md)

**Execução.** Os lotes 1 a 11 materializaram os cinco pilares e a composição estática. A fachada de sinais mantém a restauração e as operações de máscara. O catálogo ARM64/Linux e as pontes têm fontes próprias. A admissão Rust e a publicação ficaram agrupadas após a validação de x18. [Resultados e diferenças da árvore aprovada](../engineering/quickcore-migration-results.md)

## ADR 018 — Host Native First — Native Capability Reuse

**Estado** — Aprovado em 7 dez. 2026 como princípio de seleção de implementação. A matriz identifica reutilização existente e opções ainda sujeitas a prova.

**Contexto.** O app espera contratos Android de ABI, runtime, serviços e ambiente. Aether já hospeda o ART e o linker Bionic e fornece, no mesmo caminho de execução, operações de memória, threads e arquivos do macOS. A mesma análise deve orientar escolhas de infraestrutura em todos os subsistemas. Windows poderá satisfazer os mesmos contratos com backends próprios. [Arquitetura](../architecture/arquitetura.md#escolha-de-implementação-por-contrato) · [Matriz de reaproveitamento](../compatibility/host-native-first.md)

**Decisão.** Selecionar a implementação por capacidade observada, com o contrato Android como oráculo. Investigar primeiro o reaproveitamento de APIs públicas e primitivas nativas do host. Escolher essa rota quando a equivalência, a segurança, o custo de integração e a manutenção justificarem. Conservar ou adaptar componentes Android upstream quando preservarem melhor a semântica ou a viabilidade. Combinar ambas as estratégias quando o componente upstream puder preservar o protocolo ou runtime e delegar operações específicas ao host. Implementar apenas a parte necessária de um contrato quando as opções anteriores não o satisfizerem. Upstream First orienta a seleção, atualização e proveniência de componentes externos.

**Composição.** O QGK e os cinco pilares do ADR 017 determinam os donos. `subsystems` define ABI, tipos, autorização e estados observáveis do convidado. `platforms` implementa as operações nativas e traduz seus resultados na fronteira acordada. `core/app` compõe dependências concretas e supervisiona a sessão. CLI, launcher e ferramentas são entradas do mesmo runtime. Tipos do macOS, handles Windows e políticas locais ficam em seus backends. Interfaces estreitas surgem quando uma fronteira concreta exigir teste ou substituição. Registro genérico, descoberta dinâmica de backends e composição paralela ficam fora desta proposta. [ADR 008](#adr-008--aplicar-o-qgk-ao-comportamento-por-posse-tipos-e-composição) · [ADR 017](#adr-017--cinco-pilares-físicos-e-composição-estática-do-quickcore)

**Autorização.** A identidade do app e da sessão deve ser autenticada na fronteira que recebe a operação. A política Android e as permissões efetivas do host se aplicam conjuntamente. Descritores, credenciais, referências, arquivos, superfícies e dispositivos são concedidos com escopo mínimo e vida útil explícita. Negação, cancelamento, revogação e encerramento parcial preservam o contrato do convidado e liberam recursos. Os modos Consumer, Developer e Automation usam as mesmas verificações, e o headless é preservado quando aplicável. Compatibilidade inclui concorrência, semântica de memória e W^X. [ADR 009](#adr-009--container-de-aplicativo-aet-e-integração-com-o-host) · [ADR 010](#adr-010--modos-de-uso-sobre-um-único-runtime) · [Risco R14](../research/registro.md#riscos)

**Alternativas.** Hospedar todos os serviços Android reduziria parte do trabalho de adaptação inicial, com maior carga de transitividade, integração e manutenção. Usar APIs nativas de forma generalizada exigiria reimplementar contratos sem equivalência direta, como ART e Binder. A seleção por capacidade mantém o componente que possui a semântica e permite usar o host na fronteira adequada. Uma recusa explícita é o resultado para capacidades fora do perfil quando a equivalência e a autorização ainda não forem demonstradas.

**Adoção e revisão.** Registrar contrato, caminho observado no Android, alternativas, origem e revisão dos componentes, backend, autorização, resultado e limites. Comparar sucesso, falhas, cancelamento, concorrência e limpeza contra o Android de referência, com os mesmos artefatos e entradas. Testar a contenção do host separadamente. Exigir M00 e atualização da matriz antes de declarar suporte. Reavaliar a estratégia quando a prova mostrar divergência observável, proteção insuficiente, alto custo de manutenção ou API pública indisponível no perfil distribuído. A seleção inicial do M05 e M06 usa as provas existentes. ART e Bionic hospedados, mediação do ADR 014, backend Mach e MAP_JIT experimental desativado por padrão permanecem vigentes. [Roteiro](../roadmap/roadmap.md#prioridade-atual) · [Método](../engineering/validacao.md)

## ADR 019 — Mediação experimental da UAPI Binder por sessão

**Estado.** Investigação e implementação experimental aprovadas. Cada capacidade só passa a integrar o perfil compatível após prova diferencial e validação de isolamento. [AET-029](../../tasks/029-binder-transacao.md)

**Motivo.** O Binder RPC upstream funcionou entre dois workers, incluindo reentrância e notificação de morte. O mesmo ELF confirmou, no Android e no Aether, que um handle remoto de uma sessão RPC não pode ser exportado por outra. A Activity exige referências compartilhadas entre o gerenciador de serviços, o processo que oferece o serviço e o app. O cliente padrão também exige o gerenciador de contexto da UAPI, e o Service Manager upstream depende da identidade de transação para aplicar sua política. [Evidência](../../tasks/029-binder-transacao.md#decisão-de-arquitetura-para-o-binder-do-framework)

**Decisão.** Preservar `libbinder`, AIDL e `servicemanager` upstream e investigar a mediação da UAPI Binder ARM64 observada. A sessão Aether é a unidade de supervisão e admissão. Um domínio de comunicação Android tem gerenciador de contexto, processos admitidos e namespace de referências próprios. Vários processos convidados podem pertencer ao mesmo domínio dentro da sessão. Uma sessão do protocolo Binder RPC tem seu próprio protocolo de objetos e é uma unidade distinta. A fronteira deve permitir comunicação entre aplicações admitidas no mesmo domínio quando a política Android autorizar a operação.

**Posse e autorização.** O subsistema Binder é dono dos nós, handles locais ao processo, ciclos de vida e transações pendentes. A admissão deriva a identidade Android de dados confiáveis do compositor e a vincula ao canal do processo supervisionado. Credenciais e handles recebidos do convidado são entradas para validação, nunca prova de identidade ou autorização. A política Android verificável e as concessões do host se aplicam em conjunto a chamadas, transferência de referências e descritores, registro e descoberta. Validações de memória e de offsets antecedem traduções e publicação. Revogação, cancelamento e morte liberam recursos e notificam apenas participantes autorizados, sem reatribuir referências antigas.

**Composição.** A ABI de syscalls continua em Linux, a semântica Binder pertence ao subsistema Android, as primitivas nativas ficam no backend de plataforma e o compositor cria o domínio e supervisiona os processos. As ligações são estáticas e os recursos têm donos explícitos. A descoberta de serviços continua no Service Manager. O domínio Binder não é um roteador genérico do QuickCore. Reutilizar IPC e sinalização nativos quando preservarem a semântica. Preservar o Binder RPC e os contratos de transporte demonstrados. [ADR 017](#adr-017--cinco-pilares-físicos-e-composição-estática-do-quickcore) · [ADR 018](#adr-018--host-native-first--native-capability-reuse)

**Condições de adoção.** Exigir diferenciais de registro e descoberta, referência compartilhada por três processos, identidade, recusas de política, descritores, chamadas síncronas e assíncronas, reentrância, encerramento normal e abrupto, revogação e isolamento entre sessões. O compositor só publica `servicemanager.ready` após o Service Manager real assumir o endpoint do domínio e a política estar instalada. O escopo experimental é admitido explicitamente, com M00, W^X, modo headless e baselines preservados. Reavaliar a alternativa de adaptação do RPC se houver evidência de equivalência para referências, identidade e revogação. [Contrato Binder no Android](https://source.android.com/docs/core/architecture/hidl/binder-ipc)

## ADR 020 — Property Service Bionic por sessão

**Estado.** Arquitetura aprovada para M05. A cobertura publicada depende das provas da [AET-030](../../tasks/030-inicializacao-sessao.md#property-service-por-sessão).

**Decisão e motivo.** O compositor possui o endpoint de propriedades, a autoridade de admissão e as áreas privadas de cada sessão. O Android original continua lendo e escrevendo pelo Bionic. O serviço implementa o protocolo e o formato de publicação do Android 15. O trie `property_info` fornece contexto e tipo ao escritor. O avaliador SELinux verificado na AET-029 decide a permissão `property_service set` com a identidade Android autenticada na admissão. A política de escrita e a lista de arquivos projetados para leitura têm escopos próprios. Participantes recebem conexões Unix individuais por um canal privado do compositor. O endereço convidado nunca é usado como caminho no host.

**Posse e concorrência.** Um escritor possui o lock da área serial e a mutação das áreas daquela sessão. Os leitores recebem mapeamentos somente para leitura. O escritor publica entradas completas com semântica release, preserva a cópia de referência durante atualização concorrente e notifica os seriais individual e global. O Binder conserva sua autoridade sobre a condição de prontidão do Service Manager. O mesmo escritor aplica a transição e sua revogação. Os canais de mutação têm prazos e acompanham os processos admitidos. O armazenamento persistente pertence ao userdata privado, com carga explícita no bootstrap e publicação em memória durante a fase anterior. Propriedades privadas do host ficam fora do namespace convidado.

**Composição.** O subsistema Android possui protocolo, nomes, tipos, seriais, persistência e contextos. Linux projeta a ABI do socket e o backend Darwin fornece descritores, mapeamentos, espera e sinalização. A composição permanece estática e headless. O avaliador SELinux pode servir ao Binder e às propriedades sem transformar o Binder em ponto de descoberta para o Property Service. [ADR 017](#adr-017--cinco-pilares-físicos-e-composição-estática-do-quickcore) · [ADR 018](#adr-018--host-native-first--native-capability-reuse) · [ADR 019](#adr-019--mediação-experimental-da-uapi-binder-por-sessão)

**Alternativa e revisão.** Portar o serviço inteiro do `init` traria dependências de gerenciamento de serviços, ações de boot, montagem e restauração de contextos. O recorte usa o formato e a política upstream com primitivas públicas do host. Reavaliar a incorporação de componentes do `init` quando um contrato de ação ou userdata exceder o recorte. Validar paridade do protocolo, permissões, tipos e limites, atualização concorrente, persistência, isolamento e encerramento antes de ampliar o perfil. [Property Service do init](https://android.googlesource.com/platform/system/core/+/refs/tags/android-15.0.0_r1/init/property_service.cpp) · [Bionic SystemProperties](https://android.googlesource.com/platform/bionic/+/refs/tags/android-15.0.0_r1/libc/system_properties/system_properties.cpp)

## ADR 021 — Mediação experimental de escalonamento por thread

**Estado.** Direção aprovada para M05. A admissão inicial pertence ao principal `system_server` no worker supervisionado. A compatibilidade segue o recorte demonstrado na [AET-030](../../tasks/030-inicializacao-sessao.md#perfis-de-escalonamento-por-thread).

**Decisão.** O registro Linux existente possui o nice e o grupo Android da thread viva. O compositor concede a autoridade pelo principal autenticado. O JNI upstream mantém a validação e o caminho de exceções. No perfil experimental, a operação de cgroup do JNI usa a mediação estática do worker. O backend Darwin traduz a combinação em precedência de CPU, política de disco e tier de latência. Darwin conserva o escalonamento efetivo e o estado do processo hospedeiro permanece fora da operação.

**Consistência.** A tabela do worker serializa acesso, herança e revogação. A publicação lógica ocorre depois da aplicação e leitura do estado nativo. Se uma etapa falhar, o backend restaura o estado anterior. Uma falha irreversível de restauração encerra o worker isolado. A chamada de grupo está limitada à thread chamadora porque a política pública de disco usa esse escopo. A atualização de nice mantém a seleção prévia de uma thread viva do mesmo worker. A política de grupo nunca recebe um identificador de thread do host a partir do convidado. A [revisão de 11 dez. 2026](#revisão-grupo-e-cpuset-entre-threads) ampliou esse limite às outras threads do worker.

**Divergências.** Os perfis `BACKGROUND`, `FOREGROUND`, `SYSTEM` e `TOP_APP` são mapeamentos experimentais. As diferenças de compartilhamento de CPU, hierarquia de I/O, cgroups e granularidade de temporizador são explícitas. O tier de latência do Darwin não especifica uma janela em microssegundos. O backend usa precedência e política de latência Mach em vez de combinar políticas explícitas com a classe de QoS de pthread, cuja adoção é invalidada por essas operações no Darwin observado. Grupos e escopos que exigem outra implementação retornam erro.

**Composição.** Linux e o subsistema Android conservam as regras observáveis do convidado. Primitivas públicas específicas do macOS ficam no backend. A entrada continua limitada à composição estática, headless e sem mudança de prioridade global. [ADR 017](#adr-017--cinco-pilares-físicos-e-composição-estática-do-quickcore) · [ADR 018](#adr-018--host-native-first--native-capability-reuse) · [Contrato QoS do Darwin](https://github.com/apple-oss-distributions/libpthread/blob/main/include/pthread/qos.h)

### Revisão: grupo e cpuset entre threads

**Motivo.** No boot, o DisplayManager muda o grupo de três outras threads com `setThreadGroupAndCpuset`. Com o erro que esta decisão previa, o SystemServer não terminava de iniciar.

**Fato.** Na imagem Android 15 r1 do AVD, todo cpuset contém todos os processadores (0–3) e todo grupo de CPU tem o mesmo peso. O `libprocessgroup` original aceitou todos os perfis para a própria thread e para outra. Também aceitou para uma thread inexistente, sem efeito.

**Decisão.**
- Uma thread admitida pode mudar o grupo de outra thread viva do mesmo worker. O nome usado continua sendo o TID do convidado.
- A precedência e o tier de latência mudam na hora. A política de disco fica pedida à thread alvo, que a aplica antes da próxima chamada ao sistema. O Darwin só deixa cada thread mudar a sua.
- O cpuset não restringe processadores, como na referência. O perfil `CPUSET_SP` aplica o restante do que ele pede.

**Diferenças.**
- Uma thread inexistente continua recebendo `ESRCH`. O worker não sabe distinguir uma thread que acabou de uma thread de outro worker, e aceitar a segunda sem efeito esconderia a falta. Por isso o ActivityManager ainda registra `Setting background thread cpuset failed`, ao usar o TID -1.
- Os grupos -1, 6 e 7 de `setThreadGroup` continuam recusados.
- Entre o pedido e a próxima chamada ao sistema, uma leitura por arquivo mapeado ainda usa a política de disco anterior.

**Alternativas.** Devolver sucesso sem efeito esconderia a falta. Esperar a thread alvo aplicar tudo travaria quem pede quando ela dorme.

**Revisão.** Reavaliar se um app ou a referência usar cpusets que de fato restringem processadores, ou quando a AET-031 pedir grupos para threads de outro worker.

### Revisão experimental: prioridade do próprio worker de aplicativo

**Autorização (20/12/2026).** O mantenedor aprovou o planejamento e a implementação experimental de prioridade limitada da própria thread, com controles negativos e revisão técnica antes da integração. Preservar a admissão anterior do SystemServer e as recusas da AET-030.

**Candidato.** O principal autenticado de aplicativo da sessão visual pode solicitar, para o TID chamador vivo ou zero (PRIO_PROCESS), somente o delta Android observado entre nice 0 e −2. Usar a classe QoS pública USER_INITIATED do pthread atual quando a classe inicial for DEFAULT e reversível. Restaurar exatamente a classe e prioridade relativa originais em retorno a zero ou retirada. Comparar o estado nativo que antecede e sucede a chamada. O valor Linux é publicado depois da confirmação nativa. O estado do processo, o grupo, cpuset, política de disco, latência e as demais threads ficam sob as regras anteriores. A equivalência física de nice e QoS permanece experimental.

**QGK e isolamento.** A concessão só existe durante a vida do registro Linux de uma thread autenticada, no mesmo worker; o estado da autorização não é copiável pelo clone Bionic nem derivado do nome da thread, classe Java ou pacote. Cada filha parte de sua condição nativa independente e precisa solicitar sua própria capacidade. Se a thread não tiver uma classe restaurável, a operação retorna erro. Erro de readback exige restauração, falha dessa restauração encerra o worker. A ausência de concessão mantém o comportamento anterior. A conservação do nice nativo do processo deve ser comprovada junto ao peer e à filha.

**Revisão local da implementação (20/12/2026).** [G10.3ak](../../tasks/evidencias/169/prioridade-thread.md) preservou os controles nativos, do registro Linux e a fixture AET-030 nas duas sessões (231126.hmK0N3D8). A revisão técnica autoriza a composição experimental de C. A equivalência e aceite integrado seguem D–G.

**Condições de integração.** Revisar caminhos de TID zero, TID próprio, TID alheio/vencido, sessão sem domínio, domínio shell/referência, faixa fora do recorte, setThreadGroup/cpuset, readback e rollback. Preservar o negativo shell do scheduler_probe.c da AET-030. Provar em laboratório thread descartável e registro Linux autenticado antes do uso por app. Comparar a sequência Android 15 da G10.3ag–ai e registrar a diferença de herança da pthread nativa. A série manual de cinco amostras inválidas requer causa por execução; sem logs individuais não imputar uma causa retroativa. Usar um caso dirigido de benchmark com retenção e diagnóstico causal antes/depois. D–G e regressão conforme o lote.

## ADR 022 — Bloqueio do repouso ocioso durante o bootstrap

**Decisão aprovada para o M05.** O PowerManager original mantém as referências Java e solicita um bloqueio parcial por nome nas transições entre zero e uma referência. A adaptação JNI pede à autoridade da sessão uma asserção pública IOKit `kIOPMAssertionTypePreventUserIdleSystemSleep`. A tela pode apagar. Fechamento da tampa, repouso pelo menu e bateria crítica continuam sob controle do macOS. A asserção não tem efeito em Dark Wake. Nenhuma preferência de energia é gravada. [Contrato Darwin](https://developer.apple.com/documentation/iokit/kiopmassertiontypepreventuseridlesystemsleep) · [JNI do PowerManager](https://android.googlesource.com/platform/frameworks/base/+/android-15.0.0_r1/services/core/jni/com_android_server_power_PowerManagerService.cpp)

**Posse e autorização.** A autoridade dá a cada participante um conjunto de nomes. Exige o principal SystemServer atribuído pelo compositor, UID 1000 e as permissões da política da imagem para encontrar o serviço de suspensão e chamar e transferir Binder para seu domínio. O processo Android só fornece a operação e os bytes do nome. Reaquisições de um nome são idempotentes. Cada conjunto ativo possui uma asserção, com liberação ao remover o último nome ou ao encerrar o canal. O backend Darwin possui o identificador por RAII. A morte da autoridade revoga seus identificadores no macOS. [Semântica por processo do Android](https://android.googlesource.com/platform/hardware/libhardware_legacy/+/android-15.0.0_r1/power.cpp)

**Alternativas e revisão.** Uma asserção por nome repetiria o mesmo efeito físico. Uma única asserção global exigiria coordenação adicional entre autoridades independentes. A agregação por participante preserva a revogação independente. A API Android de aplicativos também aplica regras de elegibilidade ao UID. A ponte é exclusiva do JNI interno do SystemServer. O serviço público de wake locks para APKs e suas regras exigirão prova própria. A mediação conserva o erro nativo e o JNI o comunica por exceção. Reavaliar ao admitir outro consumidor ou outro tipo de bloqueio. [Provas da AET-030](../../tasks/030-inicializacao-sessao.md#bloqueios-parciais-do-powermanager)

**Autosuspend no recorte headless.** Desativar o autosuspend no bootstrap cria uma posse parcial interna separada dos nomes; reativá-lo libera essa posse e permite a política ociosa já definida pelo host. A autorização e a agregação são as mesmas dos outros bloqueios. O perfil não chama APIs de acendimento da tela. [Prova](../../tasks/030-inicializacao-sessao.md#inicialização-de-energia-e-dependência-do-display-padrão)

### Revisão: proteger notificações internas do EventHub

**Decisão aprovada para o M05 em 11 dez. 2026.** Conceder `CAP_BLOCK_SUSPEND` ao SystemServer na ABI convidada após autenticar o endpoint de energia, conceder o `/dev` privado e verificar a permissão Android `block_suspend`. O `EPOLLWAKEUP` desse contexto protege as notificações do inotify que observa a raiz virtual e do pipe não bloqueante do mesmo epoll. A autoridade que já atende o PowerManager mantém a asserção de repouso ocioso quando a fila publica uma notificação e a libera na próxima espera após o consumo, na remoção do interesse ou no encerramento. As duas origens compartilham a mesma asserção nativa quando seus intervalos se sobrepõem. [AET-030](../../tasks/030-inicializacao-sessao.md#systemclocktime-e-chegada-ao-inputmanager)

**Alternativas e consequências.** Manter uma asserção durante toda a vida do EventHub impediria repouso ocioso mesmo sem eventos. Adquirir depois de retornar do epoll deixaria a fila pronta sem a proteção que a API Linux promete. A aquisição do lado que publica a notificação permite preservar esse intervalo para as fontes controladas da sessão. A asserção do IOKit protege do repouso ocioso e permite repouso solicitado, fechamento da tampa e desligamento do display. Uma falha irrecuperável do endpoint encerra a posse pela autoridade. [Contrato de epoll](https://man7.org/linux/man-pages/man7/epoll.7.html) · [IOKit](https://developer.apple.com/documentation/iokit/kiopmassertiontypepreventuseridlesystemsleep)

**Revisão.** Avaliar as garantias para eventos físicos quando a AET-033 admitir dispositivos ou eventos de janela. [AET-033](../../tasks/033-entrada-e-foco.md)

## ADR 023 — Display lógico privado por sessão

**Decisão aprovada para M05 e M06.** O compositor do Aether cria um display lógico com configuração imutável e entrega sua posse a um único endpoint autenticado do SystemServer. O ID Android padrão é 0 em cada namespace. Uma identidade aleatória de 128 bits distingue os dispositivos. A fixture usa 1080 × 2400 e 420 dpi, valores do display padrão do AVD. O descritor do compositor é a fonte da geometria e densidade. A sessão lógica independe de uma janela, buffer ou dispositivo físico. A consulta e a composição não enumeram monitores nem capturam conteúdo do Mac.

**Confiança.** A autoridade verifica o papel, o UID, as permissões da política da imagem para publicar display, descobrir SurfaceFlinger e chamar o seu domínio, e a concessão exclusiva do compositor. O identificador não concede acesso a outro participante. O convidado não cria o display nem fornece flags de confiança. O encerramento do endpoint destrói a concessão. A revogação explícita invalida a identidade naquele endpoint durante o restante da sessão. A confiança da via de controle lógica foi testada antes da integração do perfil JNI. O LocalDisplayAdapter original publicou FLAG_TRUSTED ao conectar o dispositivo criado pelo compositor. A interpretação pelo WindowManager exige validação própria. [Fronteira verificada](../../tasks/030-inicializacao-sessao.md#display-lógico-privado)

**Evolução.** O M06 poderá anexar recursos de apresentação à mesma identidade, com posse própria e revogação conjunta. Camadas, composição de pixels, overlays de hardware e buffers protegidos só poderão ser anunciados após prova do backend. As referências Android suportam uma análise separada do dispositivo lógico, da criação de superfícies e do transporte dos frames. A presença de um dispositivo físico e do SurfaceFlinger no AVD não obriga a importar o HWC para o M05. Reavaliar ao demonstrar uma operação indispensável sem equivalente isolado no host. [ADR 018](#adr-018--host-native-first--native-capability-reuse)

O compositor possui o escritor de um pipe Darwin de ciclo de vida por display. Participantes autorizados recebem apenas leitores. O fechamento do escritor sinaliza HUP a todos os inscritos, inclusive após morte do processo. A MessageQueue original observa esse descritor por Looper, epoll e kqueue. O canal não gera pulsos de apresentação. [Integração e controles](../../tasks/030-inicializacao-sessao.md#display-lógico-privado)

O compositor conserva um identificador de revogação fraco, vinculado à mesma concessão. Revogar fecha o único escritor durante a vida do worker e impede novas consultas e inscrições. Na prova, o evento percorreu kqueue, epoll e o Looper até a remoção pelo repositório original. O encerramento do endpoint também fecha o escritor, mesmo com o identificador do compositor ainda existente. [Revogação com o processo vivo](../../tasks/030-inicializacao-sessao.md#revogação-com-o-processo-vivo)

**Extensão aprovada para o M05 em 11 dez. 2026.** O compositor Rust usa o transporte Binder do domínio e publica `SurfaceFlingerAIDL` no Service Manager original como `u:r:surfaceflinger:s0`. O serviço observa a mesma concessão de display consumida pelo SystemServer. A concessão continua responsável pela geometria e revogação. O registro e as chamadas usam a política do domínio. A implementação headless verifica também o contexto autenticado do SystemServer para abrir conexões e inscrever listeners. Cada conexão possui seu próprio objeto Binder. O compositor retira inscrições na morte do cliente e publica o estado lógico real, inclusive a remoção do display. A confirmação de atualização usa o campo de correlação do protocolo. Camadas, pixels e sincronização gráfica entram com o backend do M06 sobre essa autoridade. [AET-030](../../tasks/030-inicializacao-sessao.md#compositor-binder-headless)

**VSync headless aprovado para o M05 em 11 dez. 2026.** A concessão do display também possui a cadência e a revogação dos receptores. O compositor calcula os pulsos lógicos no relógio monotônico e agenda apenas pedidos pendentes. A fonte temporal é independente do canal dos eventos. A sincronização com sessões gráficas e a apresentação de frames permanecem no M06. [AET-030](../../tasks/030-inicializacao-sessao.md#vsync-lógico-sob-demanda)

**Camadas lógicas aprovadas para o M05 em 11 dez. 2026.** O mesmo compositor possui a cena. A criação passa por `ISurfaceComposerClient` e as mudanças atômicas passam pelo `ISurfaceComposer` legado, como no Android 15 r1. Cada camada tem identidade, processo dono, parentesco e estado próprios. O endpoint Binder dá acesso à camada enquanto sua referência está viva. A hierarquia pode manter uma criança após a última referência direta. Revogar o display recolhe a cena. A composição gráfica do M06 consumirá essa mesma autoridade e anexará recursos apenas às camadas que os exigirem. [AET-030](../../tasks/030-inicializacao-sessao.md#camadas-lógicas-do-windowmanager)

## ADR 024 — Integridade persistente por ambiente Android

O cadastro de usuários e suas reservas no Android de referência têm o atributo de verity. O compositor deve conservar a identidade do ambiente após encerramento, manter a autoridade fora do namespace convidado e verificar os dados antes de entregá-los. Cada ambiente recebe uma identidade aleatória de 128 bits e duas capacidades de diretório privadas. A abertura exige a identidade esperada e o diretório de objetos vinculado à raiz. Uma sessão descartável recebe uma nova autoridade. O bloqueio exclusivo do Darwin impede duas autoridades simultâneas sobre o mesmo ambiente.

Para o perfil do M05, o Aether mede o descritor fs-verity v1, SHA-256, bloco de 4096 bytes, sem salt nem assinatura. Os objetos e o manifesto de uma nova geração são escritos e sincronizados antes da troca atômica da referência vigente. A referência confiável fixa o digest do manifesto, a identidade e a geração. O manifesto fixa nome lógico, modo, digest e inode do objeto. O acesso verifica os mesmos bytes entregues. Na abertura, a autoridade verifica todos os objetos alcançáveis. A proteção cobre a restauração isolada dos dados ou do manifesto com a referência confiável preservada. Um administrador que restaure também a própria autoridade está fora da fronteira demonstrada. A quota por arquivo é 1 MiB. [Contrato Linux](https://docs.kernel.org/filesystems/fsverity.html)

O Keychain foi avaliado para custodiar chaves. Esta composição usa uma capacidade do compositor para autenticar uma referência local e não cria chave privada. O Keychain com proteção de dados exige identidade de assinatura e grupo de acesso adequados no macOS. A revisão cabe ao introduzir distribuição assinada com autoridade compartilhada entre processos ou material criptográfico exportável. APFS oferece isolamento por descritores, sincronização e troca de nomes. A verificação por paginação e as assinaturas embutidas do Linux ficam fora do perfil demonstrado. [Apple TN3137](https://developer.apple.com/documentation/technotes/tn3137-on-mac-keychains) · [Provas da AET-030](../../tasks/030-inicializacao-sessao.md#integridade-persistente)

O adaptador do UserManager concede os seis nomes de ResilientAtomicFile a um único SystemServer autenticado pelo domínio. A política binária da imagem autoriza a operação estendida de ativação antes de publicar a capacidade. Os descritores de trabalho privados ficam sujeitos a verificação, exclusão de escritores e restrições de transferência e mapeamento. O cadastro principal e a reserva mantêm nomes e modos Android distintos no manifesto. [Prova com o serviço original](../../tasks/030-inicializacao-sessao.md#integridade-persistente)

A exclusão da reserva temporária por ResilientAtomicFile ocorre depois do fsync e antes da medição do principal. A projeção da sessão atende ao unlink imediatamente. A autoridade conserva a última reserva autenticada até publicar o principal e retirar a reserva na mesma geração. Um descritor já aberto retém a identidade do objeto inclusive após unlink. Cada leitura verifica o objeto persistente e compara a projeção de trabalho. [Provas de recuperação](../../tasks/evidencias/030-binder-system-server.tsv)

## ADR 025 · Autoridade experimental das fixtures AOSP

**Decisão aprovada.** O perfil hospedado experimental é composto a partir de módulos da mesma revisão do AOSP, com uma autoridade local exclusiva das fixtures. A imagem Google de 16 KiB continua sendo o oráculo independente. A varredura original chegou à exigência de um instalador privilegiado único. Os titulares desse papel e do gerenciamento de permissões na imagem Google têm certificados diferentes do APK da plataforma. As receitas abertas do instalador e do controlador solicitam a identidade de plataforma. [Varredura e papéis](../../tasks/030-inicializacao-sessao.md#varredura-do-pacote-da-plataforma)

O produto parcial compila `framework-res` e `ExtShared` e aplica a política MAC da plataforma com o gerador upstream. Cada uma das seis identidades mencionadas na política tem seu próprio par de chaves. A receita assina somente as duas saídas provenientes das fontes fixadas que solicitam `platform`. A localização e a allowlist de um aplicativo privilegiado, a identidade para permissões de assinatura e o seinfo determinado pelo certificado são controles independentes. A incorporação de um APEX requer a chave AVB do payload, a assinatura do contêiner e as identidades dos APKs internos previstas no produto. [Assinatura Android](https://source.android.com/docs/core/ota/sign_builds) · [Formato APEX](https://source.android.com/docs/core/ota/apex)

A composição usa o manifesto de release `2f91a1ccd8a14ab34358ef141bfb1fc68d200bb4`. O diretório de produto é distinto dos exports do worker Google. A prova de SigningDetails usa a capacidade PERMISSION real entre os dois APKs da fixture e testa ambas as direções com o certificado Google. A admissão na sessão exige ainda demonstrar o conjunto de papéis, classpaths e políticas das partições efetivamente escolhidas. Reavaliar a custódia com uma identidade de distribuição independente antes de qualquer entrega para terceiros. [Receita](../../tests/fixtures/aosp-profile/README.md) · [Manifesto AOSP](https://android.googlesource.com/platform/manifest/+/2f91a1ccd8a14ab34358ef141bfb1fc68d200bb4/default.xml)

O perfil com instalador aguarda a verificação exata do APK sem assinatura de com.android.packageinstaller antes de aplicar a chave de plataforma. A posição é system/priv-app/PackageInstaller e a allowlist é o arquivo system original da mesma revisão. O AVD confirmou a correspondência dos intents pelos filtros do manifesto do build local. A composição preserva a distinção entre essa correspondência e a admissão privilegiada na sessão. [Receita e divergências do frontend](../../tests/fixtures/aosp-profile/README.md#instalador-privilegiado-do-perfil)

**Extensão autorizada em 13 dez. 2026 para o M05.** O [APEX seletivo com.android.tethering](../../tests/fixtures/aosp-profile/README.md#apex-seletivo-comandroidtethering-do-m05) reúne o APK ServiceConnectivityResources r1 sob identidade própria, os JARs e os arquivos de classpath fixados do diagnóstico, o JNI seletivo do ADR 034 e seu fechamento nativo. A autoridade conserva as identidades existentes e acrescenta uma identidade de app, um certificado de contêiner e uma chave AVB de payload. Exigir a assinatura do APK, a assinatura do contêiner e a verificação do hashtree, com inventário, contexto SELinux e classpaths coerentes. O PackageManager original descobre a atividade do APK dentro do módulo ativo. Não substituir a consulta por um caminho fixo.

O APK Google permanece exclusivo da comparação. Esta fixture local depende dos binários de referência já utilizados no M05. O módulo integral do Soong incluiria componentes de controle de rede, executáveis privilegiados e BPF sem uso autorizado no perfil. O recorte mantém o serviço de conectividade standalone e exclui essas capacidades. A presença do pacote não concede acesso IP nem modifica os ADRs 033 a 036. Reavaliar a composição ao exigir os componentes omitidos, trocar a versão dos JARs ou preparar distribuição.

## ADR 026 · Divergência conhecida do R8 do system server

**Decisão aprovada em 10 dez. 2026.** O perfil AOSP mantém o produto já compilado, com seus APKs e os três APEX. Os jars de serviço `service-permission.jar` e `service-sdksandbox.jar` divergem do que o R8 r1 produziria com o contexto de bibliotecas upstream. A divergência é aceita sob a condição de preservar os contratos funcionais e de segurança. O Aether não declara equivalência binária integral desses dois módulos. Nenhuma compilação nova no Colab será feita por causa dela. Reproduzir exatamente o build AOSP só é requisito quando a compatibilidade do Aether depende disso. [Diagnóstico](../../tests/fixtures/aosp-profile/colab/README.md#bibliotecas-do-r8-do-system-server)

**Causa.** Com o SDK compilado do fonte, o Soong r1 entrega ao R8 os header jars de `legacy.core.platform.api.stubs`, `core-lambda-stubs`, `ext` e `framework` como `proguard-raise`, antes do bootclasspath. O jar de `framework` declara os métodos `@hide` `Binder.getTransactionName(int)` e `Binder.getMaxTransactionId()`. A receita usa o SDK pré-compilado, e `AlwaysUsePrebuiltSdks` vale para todo o build. Ela fornece ao R8 o `android.jar` system e dois jars module-lib por `-libraryjars` no arquivo de regras. Esses jars não declaram os dois métodos. O R8 não vê as sobrescritas dos `Stub` AIDL e remove os métodos como não usados. Pela mesma diferença, conserva as chamadas `invoke-interface List/Set.equals` que, com o contexto upstream, passam a `invoke-virtual Object.equals`. O R8 usa a primeira definição de uma classe de biblioteca duplicada. Por isso, acrescentar jars ao arquivo de regras não reproduz a ordem upstream. [Soong r1](https://android.googlesource.com/platform/build/soong/+/refs/tags/android-15.0.0_r1/java/java.go) · [Prova de ordem](../../tests/fixtures/aosp-profile/colab/r8_library_order_probe.sh)

**Escopo medido.** O R8 r1 foi reexecutado fora de `out/` com as entradas do build. O controle reproduziu o build byte a byte, e o contexto r1 foi comparado em classes, membros, referências, código normalizado, `unused.txt` e mapping. `service-adservices` é idêntico. Nos outros dois módulos, nenhuma classe ou campo muda, e só há duas diferenças:
- `getTransactionName`, `getMaxTransactionId` e o estático `getDefaultTransactionName` faltam em 8 `Stub`: `IAndroidFuture` (jarjar de permission) e 7 de sdksandbox. São 24 métodos.
- 10 chamadas de `equals` mudam de forma: 6 em `SafetyCenterConfigReader$Broadcast.equals`, 2 em `SafetyCenterIssueDeduplicator$DeduplicationInfo.equals` e 2 em `SdkSandboxStorageManager$SubDirectories.isValid`.

As javalibs Google mantêm os métodos nas mesmas 8 classes e usam a mesma forma de chamada.

**Efeito pelo fonte.** O JNI de `Binder` e `Trace` não consulta os métodos removidos. `execTransactInternal` só monta o nome do trace com `Trace.isTagEnabled(TRACE_TAG_AIDL)`. Sem os métodos, a fatia AIDL do servidor recebe `::#<código>::server` em vez do nome do método. Em interfaces com mais de um método, códigos fora da faixa recebem nome até 1024 em vez de `null`. `BinderTransactionNameResolver`, usado nas estatísticas de chamadas Binder, devolve o código numérico. O despacho por `onTransact`, a verificação do token de interface e o resultado de `equals` não dependem dessas diferenças.

**Prova diferencial.** Os dex exatos das duas variantes rodam no mesmo processo, cada módulo em seu class loader, sobre o `framework.jar` da referência. A prova cobre:
- `transact` e `execTransactInternal` nos 8 `Stub`, com `SecurityException` para token errado;
- os nomes de trace e do resolvedor, comparados com a regra derivada do fonte;
- o estado do tag AIDL;
- as três classes alteradas, com listas e conjuntos de várias implementações;
- as duas formas de chamada em código próprio.

Na referência e no Aether, as verificações internas passaram. As duas transcrições de 483 linhas são idênticas (`9932505d…`), e o caso é equivalente. [Caso e harness](../../tests/differential/README.md#variantes-r8-do-system-server)

**Alternativas.**
- Compilar com o contexto r1 completo exigiria abandonar o SDK pré-compilado para todo o build. A tentativa anterior reintroduziu os stubs de todos os módulos mainline e o panic do Virtualization.
- Regras de keep artificiais e as javalibs Google como entrada de build foram rejeitadas, porque substituiriam a semântica upstream por uma correção local.
- Corrigir só os 28 métodos do `unused.txt` deixaria de fora a diferença das chamadas de `equals`.

**Consequências.**
- Os bytes, o payload e a assinatura futura dos APEX `com.android.permission` e `com.android.adservices` partem desse produto.
- A compatibilidade desses módulos é declarada por contratos verificados.
- Traços AIDL e estatísticas Binder desses 8 servidores mostram códigos em vez de nomes.
- A matriz e o [registro de riscos](../research/registro.md) apontam esta decisão.

**Condições de revisão.** Reabrir a decisão quando ocorrer qualquer um destes casos:
- o Aether passar a oferecer como contrato tracing AIDL por atrace ou Perfetto, `dumpsys binder_calls_stats` ou outro consumidor de nomes de transação;
- a prova diferencial divergir entre o Aether e a referência, ou entre as variantes fora do que esta decisão descreve;
- uma nova revisão, versão do R8, configuração de SDK ou módulo de system server alterar o contexto de bibliotecas, ou o `r8_compare` mostrar outra diferença;
- o `unused.txt` de outro módulo remover uma sobrescrita de método oculto do framework;
- uma entrega para terceiros exigir build reproduzível equivalente ao upstream.

## ADR 027 · installd da sessão em Rust

**Decisão aprovada em 10 dez. 2026.** A sessão oferece o `installd` por uma implementação própria em Rust, que porta a lógica do Android 15 r1. O PackageManager, o Service Manager e os APKs continuam originais. A escolha estava em aberto na [auditoria do M05 e do M06](../research/fechamento-dependencias-m05-m06.md#questões-abertas). [AET-121](../../tasks/121-installd-rust.md)

**Motivo.** O `installd` é o executor privilegiado do PackageManager: cria diretórios e troca dono, rótulo SELinux, cota e montagem. No Mac, essas operações do Linux não existem ou não são permitidas a um processo comum. O binário original dependeria de emular cada uma delas na fronteira de syscalls, e a decisão de segurança ficaria no mesmo lugar. O fonte é público e tem licença Apache 2.0, e o contrato AIDL é pequeno e estável na revisão fixada.

**Alternativas.**
- Rodar o binário da imagem. Preserva a implementação upstream, mas exige ampliar a ABI Linux do worker com operações de root.
- Esperar a [AET-119](../../tasks/119-substituicao-seletiva-componentes.md). O boot da AET-030 depende do serviço agora.
- Responder sucesso sem executar. Rejeitada: o PackageManager registraria dados que não existem.

**Consequências.**
- Esta é uma exceção à regra da AET-119 de não substituir componentes antes do fim do M06. A exceção vale só para o `installd`. O restante da AET-119 não muda. O [ADR 028](#adr-028--lmkd-da-sessão-em-rust-e-serviços-ligados-ao-kernel-linux) revisou essa regra depois.
- O contrato observável precisa de comparação com o Android de referência. Ler o fonte do AOSP não conta como essa prova.
- Métodos não portados devolvem erro.
- Código derivado do AOSP mantém a indicação de origem e a licença.

**Condição de revisão.** Reavaliar se o diferencial mostrar comportamento que a porta não consiga reproduzir, se o boot passar a exigir a maior parte dos 52 métodos, ou se a revisão do Android fixada mudar.

## ADR 028 · lmkd da sessão em Rust e serviços ligados ao kernel Linux

**Atualização de 15 dez. 2026.** O ADR 066 autoriza especificamente a autoridade de janelas no intervalo entre M05 e M06. As demais substituições continuam sujeitas às regras deste ADR e à AET-129.

**Decisão aprovada em 10 dez. 2026.** A sessão oferece o `lmkd` por uma implementação própria e permanente em Rust. A mesma decisão revisa a restrição da [AET-119](../../tasks/119-substituicao-seletiva-componentes.md): um componente fortemente dependente do kernel Linux pode receber implementação nativa antes do fim do M06. [AET-122](../../tasks/122-lmkd-rust.md)

**Motivo.** O `lmkd` original mede a pressão de memória por PSI, memcg, `zoneinfo` e `vmstat`, que o macOS não tem, e encerra quando não consegue ativar os monitores. Rodá-lo exigiria inventar essas medidas. O protocolo com o ActivityManager e a escolha da vítima não dependem do kernel e podem ser portados.

**Regra para novos componentes ligados ao kernel.** Para aplicar esta exceção antes do M06, registrar os quatro itens abaixo na tarefa e em ADR. O recorte de janelas tem fundamento próprio no ADR 066.
- uma necessidade concreta, demonstrada por um bloqueio na execução;
- a justificativa arquitetural, com a dependência do kernel apontada no fonte;
- a preservação do contrato observado pelos clientes, com diferencial;
- provas de segurança: autorização, isolamento e casos negados.

A regra não autoriza substituir os serviços Android em geral. Um serviço Java do SystemServer, por exemplo, continua fora dela. O recorte de janelas segue o ADR 066 e os demais candidatos seguem a AET-129.

**Alternativas.**
- Rodar o binário da imagem com arquivos de `/proc` sintéticos. Rejeitada: o `lmkd` decidiria com medidas falsas.
- Aceitar a conexão e descartar os comandos. Rejeitada: o ActivityManager registraria processos que ninguém acompanha.
- Deixar o macOS encerrar processos por conta própria. O jetsam não conhece as prioridades do Android.

**Consequências.**
- A prioridade dos processos segue o Android. O momento de encerrar segue o macOS, e não é equivalente ao do Linux.
- A pressão do Mac sozinha não basta para encerrar: o consumo da sessão também decide.
- O `lmkd` só alcança processos admitidos na própria sessão, pela identidade do processo, e não pelo PID.
- O ADR 027 continua valendo. A exceção dele deixa de ser única.

**Condição de revisão.** Reavaliar se o diferencial mostrar comportamento que a implementação não reproduza, se o macOS mudar a interface de pressão de memória, ou se a revisão do Android fixada mudar.

## ADR 029 · HAL de bateria da sessão em Rust

**Decidido em 11 dez. 2026, pela regra do [ADR 028](#adr-028--lmkd-da-sessão-em-rust-e-serviços-ligados-ao-kernel-linux).** A sessão oferece `android.hardware.health.IHealth/default` por uma implementação própria e permanente em Rust. [AET-124](../../tasks/124-hal-bateria-rust.md)

**Os quatro itens da regra.**
- Necessidade: o `BatteryService` original não inicia sem o HAL, e o SystemServer para nele.
- Dependência do kernel: o original lê `/sys/class/power_supply`, netlink e `timerfd` de alarme. O macOS não tem nenhum deles.
- Contrato: a interface `IHealth` versão 3, comparada com 14 respostas da referência.
- Segurança: papel próprio, registro recusado a outro papel, serviço oculto a quem a política não autoriza e retirada após a morte.

**Alternativas.**
- Rodar o HAL da imagem com um `sysfs` sintético. Rejeitada: seria um intermediário entre o IOKit e um formato de kernel que ninguém mais usa.
- Entregar valores fixos, como faz o emulador. Rejeitada: o app veria uma bateria que não existe.

**Consequências.**
- A sessão passa a projetar um manifesto VINTF de aparelho, que declara só este HAL.
- Os apps veem a bateria real do Mac. O que o macOS não informa sai como ausente. O número de série não é entregue.
- O `BatteryService` cria também o callback HIDL antigo, mesmo sem usá-lo. O JNI da sessão inclui o `HwBinder` original, sem `/dev/hwbinder`.

**Condição de revisão.** Reavaliar se um app depender de medida hoje ausente, se a interface `IHealth` fixada mudar, ou se a Apple mudar as chaves públicas de energia.

## ADR 030 · Raiz de dispositivos privada no M05

**Estado** — Aprovado em 11 dez. 2026 para a sessão headless.

**Decisão e motivo.** A sessão fornece ao SystemServer um diretório privado que representa `/dev`. A concessão exige o papel e o UID do SystemServer na thread inicial e autorização de leitura, busca e observação para o rótulo Android `device`. O EventHub upstream admite a ausência de `/dev/input` e exige observar o diretório pai. A prova de referência confirmou a máscara de criação e remoção. [AET-030](../../tasks/030-inicializacao-sessao.md#systemclocktime-e-chegada-ao-inputmanager)

**Alternativas.** Expor o `/dev` do Mac entregaria dispositivos e nomes fora da autoridade da sessão. Alterar o EventHub para dispensar o watch removeria a transição upstream que detecta mudanças no diretório. A projeção privada mantém o watch vinculado a um inode próprio da sessão.

**Consequências.** A listagem usa o namespace mediado e a concessão não inclui filhos graváveis nem dispositivos de entrada. Os serviços que já recebem dispositivos específicos mantêm suas próprias concessões. O funcionamento do EventHub depende também dos contratos de suspensão e de epoll.

**Revisão.** Reavaliar a projeção e a publicação de dispositivos na AET-033, quando a entrega de eventos de janelas do hospedeiro puder ser verificada. [AET-033](../../tasks/033-entrada-e-foco.md)

## ADR 031 — Ciclo de vida por ambiente e por consumidor

**Atualização de 15 dez. 2026.** O ADR 066 antecipa a posse e revogação das janelas no recorte pré-M06. Compartilhamento, dormência e otimizações gerais permanecem na AET-125.

**Estado** — Direção aprovada em 12 dez. 2026. Implementação e medições na [AET-125](../../tasks/125-qgk-servicos-sob-demanda.md), depois do M06 e antes do M07. Complementa os ADRs 007, 008, 009, 017, 019, 023 e 024.

**Decisão e motivo.** O ambiente Android persistente define a unidade de compartilhamento. Sua sessão ativa compõe um domínio Binder, SystemServer com PackageManager e ActivityManager, compositor e demais dependências comuns conforme a demanda. Uma execução de app consome essa sessão. Cada app tem processo próprio, identidade autenticada, permissões, espaço de endereçamento, classloader e dados privados. A associação ao ambiente exige autorização explícita. Mesmo APK, caminho do container ou UID numérico igual em dois ambientes não conferem acesso. O isolamento precisa ser imposto também pelo host.

O [QGK](../architecture/qgk.md#vida-útil-do-ambiente) rege cada aquisição. Fechar uma janela, perder um cliente ou falhar durante a abertura libera apenas as respectivas posses. Trabalho legítimo em segundo plano tem dono, dependências e condição de término próprios. Sem demanda, a sessão devolve os componentes pesados após a retenção limitada pela política. A próxima ativação recompõe autoridades efêmeras e reabre o estado durável validado.

**Alternativas.** Uma pilha por app duplica o custo e cria donos concorrentes do estado do mesmo ambiente. Um domínio global mistura autoridades de ambientes distintos. Manter a pilha inteira residente cobra o custo mesmo sem trabalho. Comparar retenção limitada, saída completa e ativação opcional pelo launchd antes de escolher a política padrão.

**Consequências.** A posse exclusiva do armazenamento e do display permanece no escopo da sessão do ambiente. Apps recebem acessos específicos, revogáveis por execução. O QuickCore mantém composição explícita e caminhos diretos. Não se aprova aqui um daemon obrigatório, um novo registro central ou uma mudança no bootstrap do M05.

**Revisão.** Antes do M07, confrontar identidade, fechamento independente, reativação, custo e compatibilidade com a matriz da AET-125. Rever a granularidade se um contrato Android exigir outra duração ou se a separação não puder ser imposta pelo host. As metas de dormência continuam pendentes de medição.

**Refinamento de 15 dez. 2026.** O [QGK aplicado](../architecture/qgk.md#aquisição-assíncrona-no-aether) distingue a aquisição da demanda, a espera pela prontidão, a posse individual, a chamada direta, a saída e a liberação física. A revisão do ADR 008 encontrou mecanismos locais suficientes para observar e testar esses limites. Uma máquina central acrescentaria despacho e confundiria o prazo de um consumidor com a vida de todos. Reavaliar somente perante duplicação comprovada e custo medido. AET-125 continua depois do M06, com os requisitos de segurança e posse de AET-119 e 128 preservados nos respectivos marcos.

## ADR 032 — IVold seletivo para o diretório privado do ambiente

**Direção autorizada em 12 dez. 2026.** Aplicar a regra do ADR 028 ao contrato Android 15 r1 de IVold. A [AET-126](../../tasks/126-vold-rust.md) delimita as provas e as lacunas. A autoridade do armazenamento continua no ambiente dos ADRs 024, 027 e 031.

**Necessidade observada.** Sem vold, o monitor do Watchdog encontrou um objeto nulo. Depois de gravar a hora da manutenção, a thread do StorageManagerService morreu em needsCheckpoint. A recusa do shell no Android de referência é uma decisão de acesso distinta da ausência do serviço.

**Alternativas e motivo.** O daemon original exige o contexto de init, root Android, gerenciamento de montagens e loop, netlink e dispositivos Linux. A projeção do M05 tem um diretório privado e nenhuma partição Android. O Mac administra os próprios blocos. O inventário encontrou 27 dependências dinâmicas diretas e 40 transitivas incluindo as diretas. Resolver a ligação ainda deixaria as operações de dispositivo sem equivalente autorizado. O original continua como referência diferencial.

**Composição.** Reutilizar preparação e reabertura do installd, trava por ambiente, identidade de inode, política Android, Service Manager e HostService. O registro de participantes associa um papel a cada PID e o serviço nativo ocupa um nó por processo. Um segundo canal com o mesmo PID substituiria o papel anterior e juntaria a autoridade de escrita de installd ao serviço de consulta. Usar um participante Rust separado por ambiente ativo, limitado ao canal Binder e ao inventário fornecido pelo supervisor. Nenhum descritor de dados, dispositivo ou administração de APFS é entregue ao serviço. O UID Android 0 de vold não eleva privilégios no Mac.

**Contrato e segurança.** O supervisor valida o perfil antes da publicação. O serviço confirma UID e contexto do SystemServer, mantém a referência do listener até substituição, morte ou revogação e serializa o monitor com as operações da sessão. O domínio aceita buffers sensíveis apenas na rota síncrona SystemServer → vold e apaga as cópias privadas. Métodos fora do recorte falham explicitamente. Uma enumeração sem alvos elegíveis termina sem relatar bytes, duração ou êxito de trim sobre um dispositivo.

**Revisão.** Reavaliar ao introduzir FBE, metadados de OTA, slots, volumes adicionais ou um segundo papel autenticado no mesmo processo. Comparar permanência e saída por demanda na AET-125 depois do M06. Continua pendente a prova simultânea com aplicativos. Um novo backend precisa demonstrar autorização, isolamento e revogação antes de receber acesso.

## ADR 033 — INetd privado por ambiente

**Aceito em 12 dez. 2026 pelo mantenedor.** O NetworkManagementService original depende do registro de eventos mesmo sem concessão IP. O daemon r1 reúne esse contrato e administração Linux de interfaces, rotas, marcas e firewall. Executá-lo integralmente exigiria capacidades ausentes no Darwin e alheias ao ambiente. Acrescentar o papel a vold ou ao cliente confundiria os principais autenticados por PID. [AET-127](../../tasks/127-netd-rust.md)

**Decisão.** Compor um participante Rust do domínio Binder existente durante a sessão que requer INetd. Uma instância por ambiente ativo, sem registro global ou por aplicativo. O supervisor atribui o SID netd e UID Android 0 sem elevação no host. O principal autorizado é o SystemServer original. Reter a referência do listener somente após adquirir a referência Binder e instalar o aviso de morte. A morte desfaz ambos. A saída do participante revoga o nome no domínio. Nenhuma thread de sondagem.

**Fronteira.** INetd cuida do plano de controle. O tráfego continua sujeito às permissões do aplicativo e às concessões do ambiente no caminho de sockets. Nenhum tráfego passa pelo registro. O perfil Unix não concede interfaces IP. Não enumerar interfaces do Mac como se fossem redes Android. Não instalar proxy, NAT, interfaces, DNS, rotas ou regras no host. Recusar métodos não implementados.

**Revisão.** Antes de admitir outros clientes, exigir as permissões upstream correspondentes. Para uma concessão IP, provar a interseção das capacidades reais do Darwin com a política do ambiente, a entrega de eventos autorizados e a revogação. Avaliar retenção e simultaneidade na AET-125 conforme ADR 031 após M06.

**Extensão de 13 dez. 2026 pelo ADR 038.** NetworkController.cpp:586 e 907 mantém permissões de seleção por UID completo. Usar a mesma instância de INetd e a ordem de transações do seu laço Binder. Reter apenas decisões diferentes do padrão. Limpar um UID de sistema deve impor NONE explicitamente, pois a ausência restauraria SYSTEM. O orçamento por ambiente segue o limite de proprietários do controle privado. Recusar o lote inteiro se excedido. Os bits INTERNET e UPDATE_DEVICE_STATS por appId continuam exclusivos do contrato do ADR 035. Nenhum desses registros cria uma interface.

**Alerta de tráfego.** NetworkStatsService pede um limiar global. Darwin não expõe uma quota Android por ambiente e o perfil não concede sockets IP. Não há fonte elegível para ativar o alerta. AIDL prevê ServiceSpecificException. Retornar ERANGE para zero, como BandwidthController, e EOPNOTSUPP na ausência da capacidade. EREMOTEIO do caminho iptables r1 descreve uma tentativa de instalação que não existe no Mac. Não criar contador, timer ou sucesso sem entrega. Antes de conceder IP, rever a seleção por UID, a aplicação efetiva e os alertas com os provedores nativos.

## ADR 034 — NetworkStats seletivo e medição nativa

**Autorizado em 12 dez. 2026.** O registro do JNI integral no UID system exige clatd privilegiado, programas e mapas Linux. A verificação do CLAT falhou no worker antes de criar NetworkStatsService. O perfil de rede atual admite apenas sockets Unix. O ADR 028 permite selecionar os registros realmente usados. [Provas e limites](../../tasks/030-inicializacao-sessao.md#networkstats-e-contabilização-no-darwin)

**Decisão.** Preservar o JAR de referência, a autoridade Java e o ELF integral como controle separado. O perfil seletivo reúne os registros upstream de ServiceManagerWrapper, NetworkStatsFactory e NetworkStatsService. CLAT e TestNetworkService não são capacidades deste perfil. Não há alteração de UID, rótulos, verificações do ELF original, regras de rede ou permissões de aplicativo. A ausência de CLAT não decide a futura admissão de IPv4 e IPv6 nativos. Nesta etapa o vínculo com libnetworkstats mantém a ABI de referência. Não instalar eBPF nem iniciar um coletor para suprir chamadas ainda não observadas.

**Darwin primeiro.** Preferir a consulta ao socket concedido. TCP_CONNECTION_INFO mede bytes e pacotes TCP por conexão enquanto o descritor está vivo. A amostra não substitui os totais IP do Android. O IFMIB agrega a interface do Mac, inclusive tráfego de outros consumidores. getrusage relata mensagens do processo. Os campos de proc_pid_rusage para bytes de I/O do SDK examinado são de disco. PROC_PIDFDSOCKETINFO fornece identidade e estado de fila. Nenhum deles fornece, sozinho, os totais exigidos por UID Android, ambiente, tag e interface ao longo de transferências e encerramentos. Não atribuir a um UID o tráfego total do PID do host, de lo0 ou de uma interface compartilhada.

**Limites.** Sem concessão IP ou fonte válida, uma leitura não pode produzir uma entrada medida de valor zero. No contrato JNI, uma entrada indisponível chega como null e o consumidor Java retorna UNSUPPORTED. Uma falha na leitura detalhada retorna erro e o framework lança IOException. Preservar a causa de coleta no diagnóstico. Distinguir esses casos do zero medido num recurso concedido. A leitura não autoriza abrir sockets de rede.

**Revisão.** Ao admitir IP, correlacionar o recurso com o ambiente e a identidade Android autenticada pelo supervisor no momento da concessão. Considerar duplicação, transferência autorizada, reutilização de PID e FD, encerramento e revogação. Medir a diferença entre payload, cabeçalhos, retransmissões, UDP e os contadores da referência antes de integrar o adaptador Rust. Somente então definir o que precisa ser acumulado ao fechar um recurso. Conservar a persistência do serviço original. Não introduzir contagem por pacote, polling ou residência sem consumidores. AET-125 permanece depois do M06.

## ADR 035 — Controle privado de rede do SystemServer

**Autorizado em 12 dez. 2026.** No Android 15 r1, [BpfNetMaps](https://android.googlesource.com/platform/packages/modules/Connectivity/+/android-15.0.0_r1/service/src/com/android/server/BpfNetMaps.java) configura diretamente o estado consultado por [netd.c](https://android.googlesource.com/platform/packages/modules/Connectivity/+/android-15.0.0_r1/bpf_progs/netd.c). O registro de um listener no INetd do ADR 033 não cobre essas operações. O JNI original reproduziu ENOSYS no primeiro BPF_OBJ_GET. Uma política exclusiva do worker criaria duas autoridades. O Darwin não fornece esse contrato Linux por appId Android. Emular eBPF, alterar o firewall do Mac ou estender o AIDL público excederia a necessidade demonstrada.

**Decisão.** Reusar o transporte local do supervisor e a identidade de cada participante do domínio Binder. O supervisor autentica o processo do handshake e associa a função concedida ao endpoint. O netd registra primeiro o serviço real e ativa o controle. A conexão do serviço mantém a única referência forte duradoura ao estado. O domínio guarda uma referência fraca e a geração. A execução das operações ocorre no supervisor, vinculada à conexão de netd. Não há réplica de política no daemon. Apenas um endpoint SystemServer autenticado por vez pode abrir a configuração. O encerramento desse cliente libera a exclusividade. A saída do serviço descarta o estado e a reativação invalida os descritores anteriores. Nenhum novo processo, thread, timer ou canal de dados.

**Alcance.** Mensagens fixas de 17 bytes após o opcode identificam somente ativação, abertura e operações tipadas de configuração, associação de UID a cadeias inativas e permissões por appId. O cliente não escolhe ambiente, papel ou PID. A camada Linux traduz três caminhos exatos, metadados e exclusividade da descrição aberta. Não aceita programas, criação arbitrária, interfaces físicas ou pacotes. A ausência de chave é uma resposta completa e não encerra o transporte. A máscara inicial e o seletor A não comprovam coleta. Ativar cadeias, alterar o conjunto ativo ou instalar regras de interface continua indisponível.

**Revisão obrigatória ao admitir IP.** Intersectar a concessão do ambiente com a identidade autenticada, a permissão Android e as regras efetivas desta mesma autoridade. Garantir efeito em abertura, conexão, transferência, sockets existentes e revogação antes de expor cada operação. Recusar uma operação sem suporte para impor seus efeitos. O valor padrão INTERNET para uma chave ausente pertence ao consumidor Android e nunca concede acesso no host. Testar os caminhos positivos e negativos com tráfego real e comparar com Android. A atribuição por cookie e a medição nativa do ADR 034 permanecem separadas. Preservar o ciclo por ambiente do ADR 031. [Evidência e limites](../../tasks/030-inicializacao-sessao.md#controle-privado-do-inetd)

**Extensão autorizada em 13 dez. 2026.** O contrato de consulta de tags usa o mesmo canal de 17 bytes. A chave é o cookie de 64 bits e a resposta contém UID e tag de 32 bits nessa ordem. A identidade acompanha a descrição aberta. O índice do serviço só mantém referências fracas e nunca retém o socket para medir tráfego. O JNI pede F_RDLCK para a visão compartilhada. O bloqueio não concede ao chamador o direito de criar atribuições. O identificador opaco observado em PROC_PIDFDSOCKETINFO permanece privado do Darwin. A prova de duplicação não demonstra unicidade após a destruição.

O perfil atual admite somente AF_UNIX. A enumeração sem IP concedido termina em ENOENT. A leitura de um contador indisponível ou uma escrita que exigiria efeitos de rede retorna EOPNOTSUPP. A seleção de primeiro plano é um estado por UID, independente dos bytes transferidos. A mudança futura da admissão IP exige ligar a publicação e a retirada das atribuições aos recursos efetivamente concedidos e substituir a projeção sem IP antes de expô-la. A prova local com UDP não autoriza sockets do convidado. [Provas de identidade e limites](../../tasks/030-inicializacao-sessao.md#identidade-dos-sockets-e-networkstats)

## ADR 036 — IDnsResolver no processo INetd

**Autorizado em 13 dez. 2026.** No boot 2b7be13d o SystemServer tinha autorização para buscar dnsresolver, mas o registro faltava. A criação de ConnectivityService parou em getDnsResolver. A regra do ADR 028 aplica-se ao provedor nativo. Preservar o cliente Java e a interface [IDnsResolver r1](https://android.googlesource.com/platform/packages/modules/DnsResolver/+/android-15.0.0_r1/binder/android/net/IDnsResolver.aidl).

**Composição.** Usar o processo netd autenticado pelo supervisor, o domínio Binder por ambiente e o mesmo laço de atendimento. HostService.add_service, já usado pelo compositor, publica dnsresolver com nó 2 e contexto de segurança, separado de netd no nó 1. O registro é optativo na composição de diagnóstico. Falhar na publicação secundária mantém INetd e o erro é visível ao observador. A última liberação forte do nó secundário retira sua capacidade de atendimento sem tocar nos listeners de INetd. A morte do processo revoga ambos. Não há outra autoridade, thread, timer ou processo. O contrato de controle do ADR 035 permanece inalterado.

**Limite do M05.** A descoberta é obrigatória. A transação isAlive confirma exclusivamente que o serviço responde. A política de Service Manager decide add e find. O método exige token de interface e o principal system_server autenticado com UID 1000, o único consumidor com a permissão interna admitido neste perfil. O [serviço original](https://android.googlesource.com/platform/packages/modules/DnsResolver/+/android-15.0.0_r1/DnsResolverService.cpp) admite AID_SYSTEM e verifica as permissões de outros clientes por callback. Novos consumidores exigem prova dessa autorização. Recusar métodos sem implementação. Não autorizar consulta, tráfego IP, alteração de configuração, assinatura de eventos ou criação de cache pela presença do serviço.

**Alternativas.** O [módulo original](https://android.googlesource.com/platform/packages/modules/DnsResolver/+/android-15.0.0_r1/DnsResolver.cpp) exige callbacks de netd e inicia DnsProxyListener antes do registro. Configuração e transporte usam netId, marcas de roteamento Linux e o ciclo de redes que o perfil ainda não concede. Executar o fechamento integral ou manter outro daemon exigiria recursos sem consumidor. A publicação seletiva preserva o serviço original como referência e o ciclo do ADR 031.

**Revisão ao admitir redes.** O [ResolverController](https://android.googlesource.com/platform/packages/modules/DnsResolver/+/android-15.0.0_r1/ResolverController.cpp) verifica a existência do cache antes de configurar uma rede. Flush, destruição e troca de Private DNS têm efeitos distintos. Destruir remove o cache, interrompe descoberta de prefixos e limpa estado privado e TLS. Comparar esses efeitos com as APIs públicas do Darwin. Para nomes comuns avaliar getaddrinfo. Para consulta por interface avaliar DNSServiceGetAddrInfo com cancelamento por DNSServiceRefDeallocate. Um índice Darwin exige associação autorizada ao netId. Avaliar Network.framework e [NWParameters.PrivacyContext](https://developer.apple.com/documentation/network/nwparameters/privacycontext) para resolução cifrada por contexto, incluindo validação de nome, modo estrito e fallback. Não deduzir equivalência com Private DNS, não limpar o cache global do Mac e não manter uma segunda cópia dos resultados. A futura integração exige provas de isolamento, invalidação, cancelamento e ausência de consultas após revogação. [AET-030](../../tasks/030-inicializacao-sessao.md#idnsresolver-no-netd-e-recursos-de-conectividade)

## ADR 037 — Política de áudio do ambiente no M05

**Autorizado em 13 dez. 2026.** Em 1f5f8fea o cliente original bloqueou à procura de media.audio_policy. O [AudioPolicyManager r1](https://android.googlesource.com/platform/frameworks/av/+/android-15.0.0_r1/services/audiopolicy/managerdefault/AudioPolicyManager.cpp#6473) tenta abrir saídas dos módulos HAL e exige um dispositivo padrão alcançável. O audioserver completo inicializa também AudioFlinger e threads de comandos antes de publicar os serviços. Não há HAL de dispositivo Android concedido no ambiente. A dependência demonstrada é do provedor de hardware, não de uma syscall Linux na enumeração. O mantenedor autorizou especificamente essa separação sob o ADR 028. Substituir o AudioService Java ou preencher o cache Java com estratégias vazias perderia os contratos observados.

**Decisão.** Atender seletivamente [IAudioPolicyService r1](https://android.googlesource.com/platform/frameworks/av/+/android-15.0.0_r1/media/libaudioclient/aidl/android/media/IAudioPolicyService.aidl) em Rust. Reutilizar ServiceManager, supervisão e Binder. Um endpoint audioserver (UID Android 1041, domínio u:r:audioserver:s0) por ambiente tem permissão de publicar. Outros serviços existentes e o SystemServer não têm essa permissão. O nome Android audio pertence ao serviço Java. O perfil permite leitura das estratégias por shell e system_server e limita as inscrições ao consumidor autenticado system_server. O escopo de aplicativos exige validar suas identidades e permissões antes de admitir outras chamadas.

**Ciclo.** A sonda ativa o processo na primeira espera do cliente. Esse marcador é um instrumento de teste. Ativação de produto deve vir do trabalho admitido pelo supervisor. A tabela imutável vem do perfil padrão r1, sem dados do dispositivo. O laço bloqueante de HostService atende os clientes do domínio. Cada inscrição pertence ao UID e PID autenticados e retém o objeto Binder até a morte. A saída do processo retira a publicação. O supervisor encerra a instância da prova após a retirada dos consumidores. Não criar um gerenciador paralelo de retenção nem manter o serviço entre ambientes.

**Limites e revisão.** Estratégias, grupos e atributos descrevem a classificação das solicitações. Não concedem reprodução, entrada ou captura. Para dispositivos reais avaliar notificações de Core Audio somente enquanto houver consumidores. Para I/O avaliar AudioToolbox e o processamento nativo. Nunca mudar dispositivo padrão ou volume global do Mac. Exigir permissões Android, AppOps e autorização do host para microfone, com revogação por consumidor. A existência da política não autoriza inferir nenhum dispositivo. A composição de um eventual IAudioFlingerService deve reutilizar a mesma identidade e laço com nó Binder independente, como o ADR 036. Reavaliar o escopo na primeira dependência observada, com o servidor original como referência. [Evidências](../../tasks/030-inicializacao-sessao.md#política-de-áudio-do-ambiente)

### Consulta indispensável de AudioFlinger no bootstrap

A exceção autorizada para dependência indispensável foi atingida em 07b1f936. Depois de obter as estratégias, o [AudioDeviceBroker](https://android.googlesource.com/platform/frameworks/base/+/android-15.0.0_r1/services/core/java/com/android/server/audio/AudioDeviceBroker.java#1136) chama setParameters mesmo com SCO desligado. O JNI original bloqueou na busca de media.audio_flinger. O [servidor r1](https://android.googlesource.com/platform/frameworks/av/+/android-15.0.0_r1/services/audioflinger/AudioFlinger.cpp#1802) consulta settingsAllowed e, sem módulos HAL, mantém NO_INIT para esses parâmetros globais. Publicar o nó secundário apenas na composição que exige essa chamada. Preservar registro e morte do cliente e a indicação de ausência de HAL pelo transporte Binder. Só o SystemServer autenticado está admitido para essa solicitação. Não registrar portas ou dispositivos, iniciar mixer, consultar microfone ou alterar Bluetooth. Qualquer concessão de HAL invalida o perfil sem hardware e exige reavaliar esse contrato. Nenhuma operação de reprodução foi autorizada por essa espera.

## ADR 038 — Delegação técnica para concluir M05 e M06

**Decisão do mantenedor em 13 dez. 2026.** Até concluir o M06, quem conduz o desenvolvimento pode decidir e executar as adaptações internas necessárias sem pedir autorização individual por contrato. O ADR 028 continua exigindo evidência, justificativa, diferencial e provas de segurança. Esta delegação permite registrar a decisão no próprio fluxo de trabalho. Cobre seleção e integração upstream, serviços Rust, identidades Binder restritas ao ambiente, JNI, contratos Linux sobre Darwin, composição e ciclo de vida, tarefas, ADRs, recuperação de insumos, builds locais, testes, benchmarks e commits locais.

**Critério de aplicação.** Priorizar a primeira Activity real. Reproduzir o impedimento, conferir o contrato e a eventual indisponibilidade legítima no upstream, procurar soluções existentes e avaliar as APIs do host antes de implementar o menor recorte correto. Preservar QGK, Host Native First, Upstream First, Existing Solutions First, a autoridade por ambiente, o isolamento, a integridade e a liberação sob demanda. Registrar alternativas, consequências, condições de revisão e evidências positivas, negativas, diferenciais e de regressão. Não preencher lacunas com dados inventados, sucesso sem efeito, desvios de fluxo ou oráculos enfraquecidos. Preservar CAS, clones APFS, chaves, checkpoints e evidências. A quantidade de testes não mede a conclusão.

**Limites.** Consultar o mantenedor antes de gastos ou contratação externa, ações destrutivas ou irreversíveis sobre dados importantes, redução de segurança, mudança de permissões do macOS ou alteração fundamental do produto como introduzir VM, kernel convidado ou emulação integral. Também interromper por dependência externa indispensável inacessível ou impasse técnico depois de investigar alternativas viáveis. Uma nova autoridade interna por si só não requer consulta.

**Revisão.** AET-030 e AET-031 exigem a sessão e a Activity headless reais, com recursos, identidade, autorização, callbacks e encerramento comparados com Android. Só então avançar ao M06 gráfico com interação e isolamento. Preservar os critérios do roadmap e revisar a delegação ao fim do M06. A AET-125 continua entre M06 e M07.

## ADR 039 — Controle local de exposição sonora e registro JNI na VM da sessão

**Decisão sob os ADRs 028, 037 e 038.** O callback de SoundDoseHelper é obrigatório no construtor de AudioService. Em 2e87819a, a exceção na transação 71 virou null no JNI e o Java prosseguiu. Esse resultado perde a configuração inicial e não atende ao contrato. Em 866227b6, o serviço existente entregou um objeto privado a esse consumidor, reteve o callback, recebeu setCsdEnabled(false) e liberou a referência por morte. Reutilizar o broker, a identidade e o laço de audioserver. Nenhuma publicação adicional no ServiceManager. A geração do objeto fica vinculada ao callback. A transação assíncrona tem PID zero por contrato e exige o handle do domínio, o UID e o contexto de system_server. O estado de habilitação só governa processadores admitidos. Sem saída não existem processadores MEL ou medição. A permissão de captura permanece independente.

**Integração.** O registro de funções isoladas foi útil para determinar os contratos. Com os ELFs fixados já disponíveis, usar register_android_media_AudioSystem do próprio libandroid_runtime. O processo admitido tem uma VM ART criada pelo bootstrap antes do registro. Usar o símbolo de dados exportado de AndroidRuntime para associar essa mesma VM no lugar onde startVm a publicaria, durante a inicialização serial, antes de registrar callbacks. Recusar outra VM ou divergência entre GetJavaVM, AndroidRuntimeGetJavaVM e getJNIEnv. O símbolo é ABI interna específica do binário verificado. Não armazenar JNIEnv entre threads. Revalidar em toda troca de ELF ou modelo de vida da VM. O registro de métodos não inicia uma captura nem concede acesso a hardware.

**Complemento de política.** Manter no mesmo ambiente os UIDs de assistentes, RTT e modo mono configurados pelo serviço original. O perfil padrão não habilita call screening. Sem HAL primário, initCheck do AudioFlinger devolve NO_INIT para balance e mute e getMicMute retorna false. A consulta não indica autorização. A configuração de memória recebida do ActivityManager define uma única vez o limite do heap de cliente segundo AudioFlinger.cpp, sem reservar o heap. Reavaliar quando houver saída, captura ou efeitos. Core Audio e AudioToolbox continuam candidatos para operações reais. [Provas](../../tasks/030-inicializacao-sessao.md#controle-de-exposição-sonora)

## ADR 040 — HwBinder local sem provedor HIDL e transporte Binder de duas páginas

**Motivo.** A consulta r1 isHidlSupported verifica a instalação de hwservicemanager pela libhwbinder. O ambiente não instala esse serviço. O próprio framework usa HwNoService, que atende debugDump localmente. Mesmo nesse caminho, Parcel::releaseObjects adquire ProcessState antes de percorrer objetos e o construtor de ProcessState termina o processo quando não consegue abrir /dev/hwbinder. Em 832da820, a falha antecedeu o syscall 121 de abort. Implementar esse syscall não resolveria a causa.

**Decisão.** Permitir ao SystemServer admitido abrir um descritor virtual privado e separado. Usar o OpenFile e a arena somente leitura existentes para versão, parâmetros de threads, detecção de spam e mmap. O descritor não recebe o canal de notificação do Binder comum e rejeita tráfego remoto, acesso ao gerenciador e consultas de referências. Sem novo daemon, thread ou domínio HIDL. Descartar a abertura se não houver a identidade exata. Não alterar as propriedades de prontidão nem interceptar debugDump. Rever se um HAL HIDL real for necessário.

**Capacidade.** O avanço do display produziu um parcel de 21272 bytes com 42 offsets, acima dos limites experimentais de 12288 e 24. Admitir até 28 KiB e 64 offsets na representação existente. Manter a arena limitada a 32 páginas, alocar por demanda e conferir o mapeamento de cada página, incluindo os offsets e o contexto. O início da extensão é o único endereço de liberação. Preservar as referências e a limpeza integral em cada entrega. Não dividir a transação do compositor, que deve continuar atômica. Reavaliar se houver provas de necessidade de outras dimensões ou fragmentação. [Evidências](../../tasks/evidencias/030-binder-system-server.tsv)

## ADR 041 — Consulta GateKeeper no ambiente sem credencial

**Motivo.** Em f1eb253a o construtor obrigatório de BiometricService depende de GateKeeper.getService. No Android 15 r1, system/core/gatekeeperd/main.cpp publica android.service.gatekeeper.IGateKeeperService e gatekeeperd.rc atribui UID system. GateKeeperProxy tenta AIDL e HIDL e pode existir sem dispositivo. A consulta 4 lê o registro do usuário independentemente desses provedores. A composição completa exige libgatekeeper, libgsi, KeyMint, interfaces de HAL e suporte a credenciais que o perfil não fornece. A presença de um usuário macOS ou de Touch ID não constitui um vínculo de credencial Android.

**Decisão pelos ADRs 028, 031 e 038.** Servir somente a consulta de SID do usuário 0 a system_server autenticado, pelo mesmo broker e supervisor. Usar um participante isolado com domínio gatekeeperd e UID 1000. O volume privado do ambiente mantém o diretório de registros. Ausência comprovada do registro equivale ao SID nulo de read_sid. Erro de leitura, presença de estado sem proveniência verificável ou usuário desconhecido não autorizam uma resposta de ausência. Não aceitar cadastro, verificação, limpeza nem emissão de tokens. Nenhuma autoridade sobre credenciais do Mac. Não compartilhar descritores de dados com serviços de áudio ou aplicativos. Revogar a publicação no fim da sessão. Rever antes de admitir credenciais, perfis adicionais ou hardware. Exigir um provedor real, persistência autenticada e proteção contra reversão antes de interpretar registros existentes.

## ADR 042 — Registro de estatísticas do compositor no perfil headless

**Motivo.** No Android 15 r1, StatsPullAtomService agenda initializeNativePullers em android.bg na fase 500. A perda dessa thread por ausência do JNI impediu o SyncManager de criar o Handler usado durante a concessão de permissões padrão. O registro AOSP depende de libstatspull e do decodificador de TimeStats do SurfaceFlinger. O compositor privado ainda não produz amostras. Os contadores do macOS não identificam os frames nem as camadas Android dessa sessão.

**Decisão pelos ADRs 028, 031 e 038.** Manter a classe Java e registrar os dois callbacks originais de GlobalInfo e LayerInfo (atoms.proto, 10062 e 10063) na libstatspull verificada do APEX já carregado. Usar SurfaceComposerClient::onPullAtom de libgui para consultar a autoridade Binder da sessão somente sob demanda. A fila, a tentativa de conexão e o encerramento do worker da biblioteca continuam sob controle upstream. Os callbacks pertencem ao processo do SystemServer e não mantêm referências Java nem estado entre sessões. Não criar outro coletor ou iniciar serviços de telemetria do host.

**Limites e revisão.** Erro ou indisponibilidade do produtor resulta em PULL_SKIP, como em SurfaceFlingerPuller.cpp. Somente uma resposta bem-sucedida do produtor com wrapper protobuf vazio representa zero registros. Payload não vazio gera erro explícito e PULL_SKIP. Antes de publicar amostras no M06, integrar o decodificador upstream e comparar atom por atom com o Android. Registrar callbacks não comprova que statsd os recebeu. [Evidências](../../tasks/030-inicializacao-sessao.md#reconciliação-do-usuário-e-permissões-padrão).

## ADR 043 — Custódia do protetor de LockSettings por ambiente

**Motivo.** Depois da fase 600, o usuário sem credencial também precisa de um protetor persistente. A chamada de importação parte do AndroidKeyStore original. O executável keystore2 da referência depende de KeyMint, da política Android e de uma cadeia ELF de 53 bibliotecas. Publicar o serviço sem garantir recuperação posterior pode tornar o usuário inacessível.

**Decisão pelos ADRs 028, 031 e 038.** Preservar o provedor Java e o AIDL. Restringir o primeiro recorte à identidade keystore separada do convidado, ao chamador system_server autenticado, ao namespace SELINUX 103 e às operações efetivamente autorizadas pela política da imagem. Usar CryptoKit para envolver a chave importada com HPKE autenticado e uma chave P-256 do Secure Enclave por ambiente. Vincular o registro ao ambiente confiável, domínio, identidade, alias, geração e política. Persistir somente a representação opaca e o registro protegido na área privada existente, fora do CAS e da projeção Android. Revogar referências Binder e operações ao fim da sessão. Preservar a custódia para reabertura. Falha na abertura nunca deve gerar outro proprietário automaticamente.

**Alternativas e limites.** O Keychain de proteção de dados recusou a gravação pela fixture local. Não mudar a assinatura do usuário. O Secure Enclave não importa AES. Informar execução AES em software. A seleção da rota padrão TRUSTED_ENVIRONMENT pelo SPI não comprova proteção de hardware. Recusar resistência a rollback, StrongBox, autenticação por credencial e atestação indisponíveis. Não inserir dados de chaves em logs. Sem suporte nativo ou sem vínculo verificável, falhar explicitamente.

**Revisão.** A [AET-128](../../tasks/128-keystore-locksettings.md) separa a prova criptográfica da integração. Exigir persistência atômica, autorização efetiva e reabertura em ambiente descartável antes de tocar no protetor persistente. Reavaliar o serviço original quando houver fornecedor KeyMint compatível ou quando o contrato exceder esse recorte.

### Manutenção e diretório sem FBE Android

O erro observado em `IKeystoreMaintenance.initUserSuperKeys` exige a interface `android.security.maintenance` no mesmo processo keystore, com nó distinto, SID do remetente, `keystore2 change_user` e limpeza do parcel. O perfil recebe somente a inicialização v2 do usuário 0 sem credencial. Seguir [maintenance.rs](https://android.googlesource.com/platform/system/security/+/android-15.0.0_r1/keystore2/src/maintenance.rs) e [super_key.rs](https://android.googlesource.com/platform/system/security/+/android-15.0.0_r1/keystore2/src/super_key.rs). Usar CryptoKit para duas chaves AES-256 e uma de acordo P-521. Derivar a chave de proteção por HKDF-SHA256 com salt aleatório de 16 bytes e informação vazia. Publicar as três numa única geração autenticada por AES-GCM, vinculada ao ambiente e proprietário. O formato privado difere do SQLite do Android. Reabrir exige autenticação, inclusive quando allowExisting permite o uso de um conjunto já inicializado. As chaves em memória pertencem ao serviço da sessão. Antes de admitir bloqueio de tela ou chaves de aplicativos vinculadas ao desbloqueio, implementar a retirada seletiva das duas chaves de tela e o fluxo de reautenticação.

O [vold r1](https://android.googlesource.com/platform/system/vold/+/android-15.0.0_r1/FsCrypt.cpp#733) termina a operação de proteção CE antes de acessar o segredo quando [IsFbeEnabled](https://android.googlesource.com/platform/system/extras/+/android-15.0.0_r1/libfscrypt/fscrypt.cpp) é falso. A admissão do diretório rejeita propriedade Android de criptografia presente, fstab, chaves fscrypt e alvos de bloco. O contrato 44 verifica chamador, usuário, vetor e limpeza de memória. Não cria uma chave CE, não afirma criptografia por arquivo e não altera o APFS. Rever o recorte se qualquer premissa de admissão mudar.

## ADR 044 — Alarmes da sessão sem autorização para despertar o Mac

Decisão em 14 dez. 2026 conforme os ADRs 028, 031 e 038. No Android 15 r1, o caminho sem driver de [AlarmManagerService](https://android.googlesource.com/platform/frameworks/base/+/android-15.0.0_r1/apex/jobscheduler/service/java/com/android/server/alarm/AlarmManagerService.java) tenta entregar todos os alarmes por PendingIntent. Um alarme com listener pode ter operação nula. Isso derrubou a thread principal após StartServices em duas sessões. O caminho normal já entrega ambos os tipos. Descartar o alarme perderia trabalho legítimo.

No perfil de instalação, preservar o serviço Java, o AlarmThread e o [JNI AOSP](https://android.googlesource.com/platform/frameworks/base/+/android-15.0.0_r1/apex/jobscheduler/service/jni/com_android_server_alarm_AlarmManagerService.cpp). Após EPERM nos dois relógios com despertar, o adaptador pede o relógio correspondente sem despertar, em descritor próprio, mantendo os índices e a máscara de retorno. A espera usa EPOLLIN. A concessão de energia do EventHub continua exclusiva. O ELF integral permanece no controle sem essa opção. Falhas de criação ou registro continuam observáveis e invalidam a prova.

O serviço programa prazos ELAPSED_REALTIME em kqueue com tempo contínuo do Darwin. A sessão só entrega eventos enquanto o Mac executa. Um descritor de notificação de kNotifyClockSet pertence ao timer civil desarmado e termina com ele. Não há polling, gravação no relógio global ou asserção de energia. Não há prova de despertar, ajuste manual do relógio ou equivalência geral de timerfd. Rever se o framework exigir outros modos, se o upstream corrigir a entrega por listener sem driver ou se mudar o contrato de suspensão. [Provas e limites](../../tasks/evidencias/030-binder-system-server.tsv)

## ADR 045 — Admissão e lançamento separados na sessão headless

Decisão de 14 dez. 2026 conforme os ADRs 028, 031 e 038. A instalação e o lançamento são operações independentes no mesmo ambiente. Um callback ausente não autoriza repetir a instalação. O Android pode ter consolidado o pacote antes da falha. O cliente shell de lançamento confere o certificado pelo PackageManager e consulta a Activity com o estado corrente do usuário. Um Intent aceito ainda exige prova do processo, dos callbacks e do encerramento.

O [artd original](https://android.googlesource.com/platform/art/+/android-15.0.0_r1/artd/artd.cc) consulta a montagem ancestral antes de selecionar o destino dos artefatos. O perfil com aplicativos inclui o volume Android de dados no inventário já usado pelo vold. A entrada descreve a geometria virtual da sessão. O hospedeiro continua usando o diretório APFS privado. Não há dispositivo de bloco ou alvo físico de trim. A montagem é gravável pelo SystemServer e a concessão inicial ao artd cobre somente a leitura do base.apk publicado. Cada abertura exige identidade Binder do artd, travessia autorizada, arquivo regular com um único link, proprietário do sistema, rótulo apk_data_file e política da sessão. Sem credenciais administrativas no host. Reavaliar a escrita separadamente para o diretório oat. A tentativa sem essa concessão falhou e não comprovou otimização.

Para o usuário bloqueado, avaliar primeiro a [HOME do framework](https://android.googlesource.com/platform/frameworks/base/+/android-15.0.0_r1/core/java/com/android/internal/app/SystemUserHomeActivity.java). O ActivityManager decide habilitá-la com a propriedade de produto ro.system_user_home_needed, publicada uma única vez antes dos consumidores. A resolução implícita exige CATEGORY_DEFAULT, ausente no filtro dessa Activity. Avaliar a chamada explícita apenas se o PackageManager confirmar a habilitação, a exportação e a identidade do componente do sistema. A FallbackHome de Settings depende de outro launcher e volta a consultar o resolvedor a cada 500 ms na ausência dele. A sessão não deve depender desse ciclo. Preservar o manifesto do Probe e o desbloqueio real pelo Android. Rever a escolha se o contrato da HOME não puder ser atendido ou quando houver um launcher funcional.

[Provas, falhas e limites atuais](../../tasks/evidencias/030-binder-system-server.tsv) · [Caminho da primeira Activity](../engineering/primeira-activity.md)

## ADR 046 — Solicitação de processo pelo ZygoteProcess da sessão

Decisão de 14 dez. 2026 sob os ADRs 028, 031 e 038. A [HOME do ADR 045](#adr-045--admissão-e-lançamento-separados-na-sessão-headless) precisa de um processo próprio. O [ProcessList original](https://android.googlesource.com/platform/frameworks/base/+/android-15.0.0_r1/services/core/java/com/android/server/am/ProcessList.java) escolhe o participante e gera a sequência. Preservamos a consulta de ABI e as mensagens de [ZygoteProcess](https://android.googlesource.com/platform/frameworks/base/+/android-15.0.0_r1/core/java/android/os/ZygoteProcess.java). O [buffer r1](https://android.googlesource.com/platform/frameworks/base/+/android-15.0.0_r1/core/jni/com_android_internal_os_ZygoteCommandBuffer.cpp) limita cada comando a 32 KiB. A resposta de criação exige o PID e um indicador de wrapper.

A prova usa o supervisor de processos já empregado para artd. A autoridade Binder autentica o SystemServer e verifica as duas permissões de conexão ao Zygote. O canal Unix usa um par local sem caminho publicado no Mac. A sessão pode revogá-lo durante uma leitura parcial. Só a composição de lançamento concede o canal. Uma única ativação de android:ui confere os parâmetros da plataforma, inclusive classe, grupos, flags, pacote e rótulo. Apenas a sequência e os três inodes seguem ao supervisor. Ele confronta esses números com os dados privados daquele ambiente e seleciona o executável previamente admitido. Nenhum texto do convidado vira comando do host. A identidade Binder system_app tem UID 1000 e permanece distinta de system_server. O perfil não concede os volumes do servidor, armazenamento externo, rede IP ou privilégios macOS.

O pré-carregamento, a inicialização do ART e a criação de um processo são decisões independentes. O supervisor inicia outro worker do ART em vez de manter uma VM pré-carregada para fork. Ajustes de amostragem da VM residente indisponíveis devolvem erro. A lista de grupos e os flags identificam o perfil solicitado. A validação desses campos não comprova que o ART aplique cada opção nem que todas as operações sobre grupos estejam disponíveis. A criação do processo tampouco comprova attach, entrega do Intent ou primeiro frame. Rever a admissão antes de permitir outro pacote, simultaneidade de filhos ou nova geração. [Evidências](../../tasks/evidencias/030-binder-system-server.tsv).

O pedido bloqueante de HOME e o attach concorrente precisam de capacidade no pool Binder. A implementação acompanha o pedido pendente, os loopers em espera e o limite configurado por libbinder. Na entrega de uma transação a um looper ocupado sem outro disponível, BR_SPAWN_LOOPER ocupa o lugar inicial de BR_NOOP e a própria libbinder cria a thread e envia BC_REGISTER_LOOPER. O recorte não cobre todas as condições de despertar do driver Linux.

O [Typeface original](https://android.googlesource.com/platform/frameworks/base/+/android-15.0.0_r1/graphics/java/android/graphics/Typeface.java) serializa as fontes em fontMap, desmonta a vista de escrita e restringe novos mapeamentos a leitura. O Darwin permite obter uma segunda abertura O_RDONLY antes de remover o nome do objeto POSIX. A transferência usa SCM_RIGHTS apenas após a restrição Android. O supervisor exige os participantes, a interface, o nome do processo e a operação unidirecional bindApplication, mais as consultas de política Binder e fd use. A região recebida não pode ser reenviada. Os descritores comuns continuam sujeitos à concessão de arquivo regular. O tamanho lógico Android permanece separado do número de páginas do objeto nativo.

## ADR 047 — Eventos nativos do display para a HOME da sessão

Decisão de 14 dez. 2026 sob os ADRs 031, 038 e 046. O preload do HWUI usa o [DisplayEventReceiver nativo](https://android.googlesource.com/platform/frameworks/native/+/android-15.0.0_r1/libs/gui/DisplayEventReceiver.cpp) diretamente. A ponte Java do SystemServer não atende esse caminho. Preservamos o HWUI e o Choreographer originais. O compositor da sessão atende a criação de uma conexão de aplicação sem camada ou registros extras, a entrega única do canal e o pedido assíncrono de um pulso.

A conexão usa o mesmo relógio monotônico, fase, limite de assinaturas e revogação do display. Cada pedido arma a espera Darwin até a próxima borda. Sem pedido não há timer periódico. A linha temporal é uma previsão. Não há confirmação de apresentação, buffer gráfico ou nova autoridade de display.

A [BitTube r1](https://android.googlesource.com/platform/frameworks/native/+/android-15.0.0_r1/libs/gui/BitTube.cpp) duplica as duas pontas ao ler o Parcel. O broker só admite a forma exata na resposta do SurfaceFlinger à identidade SystemUi da sessão com autorização para FDs. O nó exige UID e contexto do endpoint, além do PID síncrono para aquisição. No pedido oneway o Binder suprime o PID e preserva a identidade e a referência forte. Não há concessão para modificar camadas. A liberação do nó encerra a conexão e a revogação encerra a escrita mesmo com a cópia do emissor no cliente.

Rever com outro consumidor, registros de mudanças, múltiplas linhas temporais ou uma fonte de sincronização gráfica no M06. Manter a [prova da Activity](../engineering/primeira-activity.md) separada da prova de transporte.

## ADR 048 — Política gráfica da HOME persistente no perfil headless

Decisão de 14 dez. 2026 sob os ADRs 038, 045 e 047. Em 17d6ea71 o preload do HWUI passou pela abertura do canal de eventos e a libEGL abortou ao procurar um provedor GLES. O display lógico do M05 não oferece aceleração gráfica. O [manifesto da plataforma](https://android.googlesource.com/platform/frameworks/base/+/android-15.0.0_r1/core/res/AndroidManifest.xml) declara o pacote android persistente e atribui a HOME ao processo android:ui. Ele tem UID 1000, identidade system_app e ciclo próprio. Continua usando ActivityThread.main e o attach de aplicativo.

No perfil de lançamento headless, a autoridade de propriedades publica ro.config.avoid_gfx_accel uma vez antes dos consumidores. A projeção do cliente verifica o hash da área config_prop inteira, a permissão de leitura e o valor. O bootstrap exclusivo desse processo da plataforma invoca [ThreadedRenderer.initForSystemProcess](https://android.googlesource.com/platform/frameworks/base/+/android-15.0.0_r1/core/java/android/view/ThreadedRenderer.java) e confere a decisão. O [ActivityManager](https://android.googlesource.com/platform/frameworks/base/+/android-15.0.0_r1/core/java/android/app/ActivityManager.java) lê a configuração para decidir isHighEndGfx. A chamada adicional no processo da HOME é uma decisão de composição do Aether. No AOSP ela ocorre em ActivityThread.systemMain.

A alternativa de inicializar um driver para o preload exigiria uma capacidade ainda ausente. Preservar os flags de ActivityInfo, a identidade do processo e a decisão de aceleração forçada do ViewRootImpl. Não modificar sRendererEnabled diretamente, classificar a máquina como low RAM ou marcar o processo como isolado. Não aplicar esse inicializador a aplicativos comuns. Reavaliar o perfil quando o M06 conceder um provedor gráfico. Esta escolha não demonstra desenho nem apresentação.

## ADR 049 — Leitura da geração de configurações pela HOME

Decisão de 14 dez. 2026 sob os ADRs 038 e 046. Durante Activity.attach, PhoneWindow consulta Settings.Global. O [GenerationRegistry](https://android.googlesource.com/platform/frameworks/base/+/android-15.0.0_r1/packages/SettingsProvider/src/com/android/providers/settings/GenerationRegistry.java) mantém 1.024 inteiros atômicos por região. O [JNI de MemoryIntArray](https://android.googlesource.com/platform/frameworks/base/+/android-15.0.0_r1/core/jni/android_util_MemoryIntArray.cpp) mantém o mapeamento inicial gravável e limita novos mapeamentos à leitura. Copiar o conteúdo perderia as invalidações. Duplicar a descrição de escrita daria ao leitor mais acesso que o necessário.

Reutilizamos a segunda abertura O_RDONLY de shm_open já usada pelas fontes. O nome privado do Darwin desaparece antes da entrega. A forma do objeto é um filtro inicial. O broker exige também uma resposta síncrona do SystemServer para o participante SystemUi da mesma sessão, permissão fd use e autorização para receber descritores. A transação original deve ser IContentProvider.call para settings com um dos métodos GET_global, GET_secure ou GET_system. O provedor original verifica o chamador e a chave. Só ele controla o conteúdo. A HOME registra a implementação original do JNI e não recebe capacidade de republicar a região.

A referência aberta acompanha a vida do leitor. O encerramento do processo fecha a descrição e desfaz o mapeamento. Não presumir que fechar o descritor do emissor revogue um mapeamento vivo no leitor. Rever a autorização para qualquer outro participante ou contrato.

### Complemento ao ADR 047 · SurfaceSession da HOME

Na sessão 290555db a construção de ViewRootImpl solicitou createConnection pelo nó raiz. [SurfaceSession](https://android.googlesource.com/platform/frameworks/base/+/android-15.0.0_r1/core/jni/android_view_SurfaceSession.cpp) cria um SurfaceComposerClient. A primeira referência forte abre a conexão no [compositor](https://android.googlesource.com/platform/frameworks/native/+/android-15.0.0_r1/services/surfaceflinger/SurfaceFlinger.cpp). Reutilizamos a tabela limitada de clientes, com PID do endpoint autenticado, retirada na última referência e revogação por sessão. A HOME pode consultar a interface de sua conexão. Continuam restritas ao servidor a criação de camadas e a modificação da cena. Revisar quando houver uma operação efetiva sobre camadas do cliente.

## ADR 050 — Identidade Binder do display na transação do WindowManager

**Decidido no M05 sob o ADR 038.** Na sessão 5633fbab, o registro original de SurfaceControl permitiu que o [DisplayDevice](https://android.googlesource.com/platform/frameworks/base/+/android-15.0.0_r1/services/core/java/com/android/server/display/DisplayDevice.java) enviasse a projeção da tela junto às alterações das camadas. A rejeição encerrou android.anim. A tentativa posterior de ajustar a prioridade dessa thread cancelou o lançamento da HOME.

O identificador de porta 0 pertence à concessão do display lógico. O SystemServer usa [SurfaceComposerClient](https://android.googlesource.com/platform/frameworks/native/+/android-15.0.0_r1/libs/gui/SurfaceComposerClient.cpp) para resolver o token no compositor da sessão. O Binder local criado pelo antigo perfil de inspeção não podia demonstrar essa identidade ao compositor. A porta não identifica a tela do Mac. O token tem vida limitada pelo domínio Binder e pela concessão. O cliente da HOME não recebe autorização para configurar o display.

O [DisplayState](https://android.googlesource.com/platform/frameworks/native/+/android-15.0.0_r1/libs/gui/LayerState.cpp) só pode reafirmar a configuração fixa já publicada, com pilha zero, orientação nativa, entrada habilitada e projeção integral nas dimensões concedidas. O compositor valida o conjunto antes de publicar qualquer alteração nas camadas. Uma mudança incompatível reprova a transação. O perfil não adquire GPU nem apresenta frames. Rever ao admitir rotação, outra escala, múltiplos displays ou alteração de roteamento de entrada.

## ADR 051 — Entrada da janela da HOME e espera Binder

**Decidido sob o ADR 038.** O [ActivityRecordInputSink](https://android.googlesource.com/platform/frameworks/base/+/android-15.0.0_r1/services/core/java/com/android/server/wm/ActivityRecordInputSink.java) fornece uma janela de proteção sem destino de eventos. A cena lógica conserva essa informação e deriva a região, a ordem e a visibilidade da hierarquia antes de publicar a transação. O listener confirma a atualização pelo mecanismo existente. O perfil inicial admite contêiner sem buffer, sem transformação e com recorte herdado. A consulta síncrona de VSync usa a fase do BitTube sem armar um novo pulso. Criar a camada de estado do BLAST não aloca um buffer nem comprova a apresentação.

A janela interativa tem outro contrato. O [ViewRootImpl](https://android.googlesource.com/platform/frameworks/base/+/android-15.0.0_r1/core/java/android/view/ViewRootImpl.java) recebe o lado cliente do par criado pelo [InputTransport](https://android.googlesource.com/platform/frameworks/native/+/android-15.0.0_r1/libs/input/InputTransport.cpp). O SystemServer pode entregar esse descritor na resposta síncrona de IWindowSession.addToDisplayAsUser ao processo da HOME do mesmo domínio. Verificamos o contrato de chamada, a forma de InputChannelCore, o objeto Binder, a origem em um par privado não bloqueante, a aceitação de descritores e a autorização fd use. O par admite uma exportação. O primeiro envio de arquivos pelo par impede exportá-lo e a exportação exclui envio de arquivos nos dois sentidos. O transporte continua direto. Fechamento e falha de entrega seguem a posse dos descritores Binder. Rever ao admitir outro cliente ou tipo de canal.

O perfil de execução 4b46e05d mostrou contenção em RemoteContext.receive_parcel. A espera de 5 ms no broker retinha a exclusão mútua do canal de todo o processo. O leitor Linux de SystemServer e da HOME agora solicita espera explícita. O broker registra o leitor sob o mesmo bloqueio da fila. O fechamento da ponta de escrita acorda todos os leitores dessa geração ao chegar trabalho, liberar a entrega assíncrona ou encerrar o domínio. A thread libera antes o slot e o transporte. Cada leitor volta a comprovar a elegibilidade da mensagem. A operação anterior continua disponível aos serviços com outras condições de espera. Revisar se houver contenção por acordar leitores sem trabalho elegível.

**Extensão de 21/12/2026.** O leitor Linux de qualquer processo solicita a espera explícita. A lista por processo deixava o `artd` na consulta anterior, com a mesma contenção, e uma instalação chegou a passar de 60 s. Os serviços do host não mudam. [Evidência](../../tasks/evidencias/130/espera-artd.md)

## ADR 052 — Armazenamento de pixels da HOME headless

**Decisão parcial sob o ADR 038.** Para o primeiro produtor por CPU, usar a primitiva Darwin de memória compartilhada já empregada por ashmem. Manter a cena independente do armazenamento. O proprietário lógico é a alocação do ambiente. O compositor recebe uma visão de leitura. Importações precisam de identidade estável vinculada à alocação e autorização da sessão. O número do descritor e os campos fornecidos pelo cliente não provam a propriedade. A retirada de permissões deve bloquear novas importações e o encerramento deve liberar os mapeamentos dos participantes.

**Dependência demonstrada.** Em 03a30311, após criar a camada 50, o libui original abortou em GraphicBufferMapper. O Android 15 r1 seleciona Gralloc5 quando o IAllocator declarado oferece versão pelo menos 2, retorna o sufixo do mapper e a biblioteca entrega AIMapper v5. O caminho `allocate2` envia BufferDescriptorInfo e recebe stride e NativeHandle. A declaração VINTF fica condicionada a um provedor funcional. Manter o libui e a BLAST originais como clientes. Não publicar a HAL ou conceder passagem de descritores genéricos com base na sonda.

**Alternativas.** O mapper Stable C do minigbm importa handles pelo cros_gralloc_driver. O Aether não fornece DRM. O gralloc legado de libhardware usa o contrato antigo de framebuffer. No M3, IOSurface com direito Mach preservou a identidade e a leitura por Metal, mas o transporte Binder atual transfere descritores Unix. A segunda prova obteve leitura de textura em outro processo com memória compartilhada, sem novo transporte. Preferir essa alternativa enquanto o consumidor exigir leitura e o produtor trabalhar por CPU. Reavaliar IOSurface quando o contrato de apresentação ou sincronização nativa exigir outra representação.

**Limites.** O uso 0x933 inclui GPU_TEXTURE e COMPOSER_OVERLAY. O teste Metal exercita a leitura do armazenamento. Importação externa por EGL e Vulkan, composição, fences, ciclo de vida Binder e autorização por camada ainda requerem provas próprias. Um mapeamento de CPU somente leitura não estabelece por si só a segurança do acesso à GPU. A sonda roda em processos próprios de teste. Nenhuma capacidade Metal é concedida ao convidado. Não aceitar conteúdo protegido com CPU.

[Resultados e limites](../engineering/primeira-activity.md#armazenamento-dos-pixels) · [Registros](../../tasks/evidencias/030-binder-system-server.tsv)

## ADR 053 — IAllocator da sessão e mapper Stable C

**Escopo do ADR 038.** O abort em GraphicBufferMapper impediu o primeiro desenho da HOME. O cliente libui do Android 15 r1 procura primeiro IAllocator AIDL de versão 2 e mapper v5. O AVD usa HIDL 3.0 Ranchu, com hwbinder e backend do emulador. A implementação de minigbm requer o driver DRM. O [ADR 052](#adr-052--armazenamento-de-pixels-da-home-headless) fundamenta a escolha de memória compartilhada no M3. Usar o cliente original, o AIDL de hardware/interfaces e o ABI Stable C. Manter a HAL do AVD como referência independente.

**Fronteiras.** No perfil de lançamento a autoridade tem UID 1000 e domínio hal_graphics_allocator_default observados no AVD. Reusar o broker, o ServiceManager, a avaliação SELinux e a supervisão. O domínio surfaceflinger não é titular do registro dessa HAL. Um participante separado conserva essa distinção sem aumentar os poderes do compositor. A concessão existe só na sessão da prova de lançamento. A alocação de páginas ocorre no pedido. Não iniciar Metal, dispositivo, composição ou apresentação para importar uma região de CPU.

**Recorte.** Restringir allocate2 ao processo da HOME autorizado e ao pedido síncrono de uma única imagem linear RGBA ou RGBX com leitura e escrita por CPU. Recusar conteúdo protegido, parâmetros fora do perfil, lotes, campos desconhecidos e operações sem suporte. Limites defensivos do diagnóstico de 16 MiB por objeto e 64 MiB cumulativos por sessão. Não confundir a cota de emissão com memória residente. A resposta transporta um descritor de memória Darwin desvinculada, dimensões, stride, formato, uso e identificador aleatório de alocação. O importador valida o tamanho e duplica a referência. Nem o ID nem os campos visíveis ao convidado provam autorização. Descritores de fontes e Settings continuam somente leitura.

**Revisão.** A memória gravável permanece exclusiva do produtor. Para a operação assíncrona setTransactionState da HOME, transportar somente a visão O_RDONLY aberta antes de desvincular o objeto, após comparar o GraphicBuffer com o layout emitido. O broker conserva o PID zero visível no Binder assíncrono e comunica a identidade autenticada ao compositor pelo transporte privado. O UID e o PID devem coincidir com os campos 1 e 6 da camada de buffer viva criada pelo WindowManager. A entrega não transfere autoridade sobre a hierarquia. Antes de aceitar a transação de pixels no compositor, exigir vínculo verificável entre região, domínio, camada e geração do produtor, visão de leitura realmente restrita e liberação ao retirar a última referência. Revisar orçamento, reutilização, fences, metadados mutáveis, apresentação e os requisitos de importação gráfica antes de afirmar compatibilidade completa. A publicação do serviço e a prova direta do mapper não demonstram execução da Activity.

## ADR 054 — Janela da HOME e foco na conclusão do boot

**Atualização de 15 dez. 2026.** O caminho com HOME e WMS original permanece como controle. O ADR 066 preserva as verificações de origem, token, cena e confirmação na rota nativa sem exigir HOME visível.

**Escopo dos ADRs 028 e 038.** Em `3dab7bd2` o WindowAnimator encerrou ao aplicar a entrada da janela. Em `a9ab8766` o Parcel confirmou três referências remotas e um recorte local. Uma janela sem canal perderia a identidade que o InputDispatcher usa. Manter o produtor restrito ao envio de pixels. Aceitar a alteração da cena somente do SystemServer do ambiente e exigir que o UID e o PID do canal correspondam aos metadados da camada BLAST viva. O recorte precisa pertencer à cadeia de ancestrais. Reter as referências autenticadas antes de devolver o Parcel, desfazer a aquisição em falha e liberá-las na retirada da janela ou do display. A janela sem canal continua com vida vinculada à hierarquia.

**Contrato.** Aplicar a escala inversa da janela conforme LayerSnapshotBuilder. Antes de incorporar um buffer e sem recorte válido, a região tocável permanece vazia. Preservar a prioridade de seleção mesmo com um único modo de 60 Hz. Exigir o mesmo token no pedido de foco e na janela. A primeira integração em `cb8aab95` enviou foco antes da conclusão do boot. A revisão de SurfaceFlinger.cpp mostrou que o Android vincula o InputFlinger em bootFinished. Reter o pedido até essa transição e até a confirmação da atualização de janelas pelo cliente do sistema. O perfil já distribui informações lógicas de janela durante a preparação do display. Não injetar eventos de entrada.

**Limites.** A sessão não executa uma animação de boot separada. O WindowManager original escreve a propriedade de saída na área privada vazia autorizada por política. O compositor deve resolver window e inputflinger no ServiceManager e observar a morte de window. Reavaliar para outros displays, produtores, escalas, modos de atualização, animação real, foco concorrente e apresentação no M06. [Execuções e limitações](../engineering/primeira-activity.md)

**Transição do Zygote.** No r1, ZygoteConnection.handleBootCompleted responde com um inteiro e informa a VM residente. No perfil do Aether não há VM pai de fork. Em vez de ignorar o comando, enviar ao supervisor um quadro reservado com sequência e inodes zero, impossíveis no pedido normal. Encerrar a concessão de início da HOME inclusive após reconexão e devolver zero em ordem de rede somente após a confirmação. Uma resposta truncada invalida a conexão. O próprio ActivityManager chama VMRuntime.bootCompleted na VM do SystemServer. O aviso não autoriza outro processo nem desbloqueia o usuário. Rever em caso de VM residente ou múltiplos clientes.

## ADR 055 — Operação de uso único do Keystore2 da sessão de prova

**Motivo.** Em 087a36b7 o SystemServer concluiu a fase 1000 e o provedor Java consultou a chave, mas a criação da operação não estava implementada. A reabertura do envelope isoladamente não satisfaz esse contrato. O binário upstream e a dependência de KeyMint continuam com os limites do ADR 043. A sessão de teste mantém a política de LockSettings do Android 15, o provedor Java e o ambiente sem credencial já admitido. Não aplicar ao armazenamento pessoal.

**Decisão.** Usar o caminho restrito de AES-GCM já exercitado com CryptoKit. O broker exige a autorização use, o contexto do SystemServer e limpeza do pedido. O serviço exige o identificador devolvido na última consulta ao mesmo processo e revalida a geração ao concluir. Recusar parâmetros extras e operação forçada. Em c0ad9af6 o cliente original chamou update antes de finish. Acumular até 1.024 bytes cifrados por operação da fixture e aceitar a parte final ausente conforme IKeystoreOperation.aidl. Recusar excesso e invalidar a operação. Não devolver dados antes de autenticar a mensagem. Não reutilizar o nó da operação. Consumir a autorização de operação no término, cancelamento ou liberação. Preservar a indicação de limpeza pelos saltos internos da resposta, sem alterar os flags da ABI Linux. A arena permanece somente leitura para o convidado.

**Revisão.** Uma operação por vez no perfil experimental. Reavaliar antes de usuários com credencial, clientes concorrentes, mensagens maiores, KeyMint real ou novos fins de uso. Manter a [AET-128](../../tasks/128-keystore-locksettings.md) aberta para isolamento de ambientes e falhas de persistência. O ensaio descartável exige geração divergente, PID incorreto, adulteração, revogação, reabertura, autenticação e uso único. [Evidências](../../tasks/evidencias/030-binder-system-server.tsv)

## ADR 056 — Preparação interna dos dados do usuário 0

**Decisão sob os ADRs 028, 032 e 038.** Em 7c94a870 o Android iniciou o desbloqueio e solicitou IVold.prepareUserStorage para o volume interno, usuário 0 e apenas CE. A rejeição acionou a recuperação de usuário novo, inclusive duas tentativas de destroyUserData recusadas pelo installd. Preservar esse ambiente. O manifesto persistente vincula inodes e impede reproduzir a prova com uma cópia comum.

**Escopo.** Manter o dono do volume no installd e a trava do supervisor. Preparar os diretórios de FsCrypt.cpp e vold_prepare_subdirs.cpp no provisionamento, com identidades de init.rc e file_contexts r1, incluindo a APEX com diretório projetado. Verificar o conjunto antes de iniciar o vold e novamente no createUserData. No mesmo volume preparado, sem montagem adotável nem FBE Android, o vold só confirma a operação idempotente para CE interna. Atribuir os números de série continua a cargo do UserDataPreparer. No r1, InstalldNativeService.cpp, linha 2017, cria configuração adicional apenas para DE. Não admitir recuperação destrutiva, correção silenciosa de rótulos nem migração de ambientes antigos. O escopo exclui gravação e herança de ACL de mídia, novos usuários e volumes adicionais. Reavaliar antes de admitir qualquer consumidor de mídia ou alterar o inventário entre verificação e uso.

**Artefatos.** Em 7dfa9693 o artd original tentou criar oat ao lado do APK. O processo tem somente leitura do APK publicado. Devolver EACCES nessa operação, sem consultar o caminho no Mac. Conceder gravação exige o contrato próprio de publicação atômica, cancelamento e invalidação. A ausência de compilação e o encerramento do serviço continuam mensurados separadamente. [Sessões](../../tasks/evidencias/030-binder-system-server.tsv)

## ADR 057 — Processo próprio do Activity Probe

**Motivo e escopo.** Em dccd5d9d o Android pediu a criação do processo após resolver o APK. O perfil da HOME tem UID 1000, grupos distintos, permissão de desenho e inicialização de renderer de sistema. Usá-lo para o APK invalidaria a prova. O Zygote hospedado mantém a execução por processo novo do Mac e a entrada original ActivityThread.main. A sequência vem do pedido do ProcessList e a classe de entrada é fixa.

**Decisão sob o ADR 038.** Admitir exclusivamente a fixture assinada de teste, com UID e GID 10009, grupos solicitados 50009, 20009 e 9997, seinfo e mapa de dados conferidos. O domínio Binder deriva de plat_seapp_contexts com nível do usuário e aplicativo. Preservar a avaliação da política. A autorização do supervisor exige confirmação do boot, HOME viva, diretório CE do pacote, rótulo, inode, resultado do installd e SHA-256 do APK publicado. Transferir ao worker só o código instalado em clone APFS verificado outra vez, no caminho Android emitido pelo PackageManager. Nenhum acesso geral ao volume, à autoridade da HOME ou a comandos definidos pelo convidado. O perfil não implementa acesso geral a dados privados, grupos suplementares ou montagens externas.

**Revisão.** Reavaliar ao mudar o conjunto instalado, UID, flags, grupos, seinfo, montagem, perfil de dados ou número de processos. Uma execução válida exige os sete registros pelo PID admitido, além da comparação de identidade, recursos e Intent. Continuam independentes as provas de liberação, isolamento de aplicativos e suporte a APKs externos. [AET-031](../../tasks/031-activity-headless.md#pedido-aceito-com-falha-de-criação)

**Extensão observada.** A transferência de fontMap exige SystemServer, IApplicationThread, método 5 assíncrono e nome coincidente com o perfil de destino. A política ainda precisa autorizar o descritor de leitura. Em 0af4793d, 30c6d41c e dfaec12d o ContextImpl procurou caches previamente criados pelo installd. Restringir a projeção aos diretórios cache e code_cache de CE e DE. Conferir UID, GID, modo, nível de segurança e permissões de consulta e travessia sobre o descritor aberto. Um mkdir concorrente sobre o diretório já publicado encontra EEXIST. A projeção não concede escrita, criação de filhos ou a raiz de dados ao aplicativo. Rever ao exigir escrita real de cache. [Evidência](../../tasks/evidencias/030-primeiro-processo.md)

## ADR 058 — Consulta do display EGL pelo pré-carregamento da Activity

**Necessidade sob os ADRs 028 e 038.** A primeira execução de ProbeApplication.onCreate em cdf78f74 antecedeu a falha do RenderThread. Em 058058f9 o compositor concedeu o canal de eventos aos dois processos em objetos separados. O pedido assíncrono exige que o UID ainda seja o dono do canal. A libEGL original abortou por falta de provedor. O ADR 048 exclui usar a decisão da HOME no APK. Manter os flags de aceleração, o pré-carregamento, o RenderThread e o APK originais.

**Alternativas.** O gfxstream do vendor depende de transporte goldfish ou virtio-gpu, ausente na sessão. O SwiftShader Android exige validar o JIT com W^X. O SDK instalado oferece ANGLE nativo arm64 com Metal. A [prova do host](../../tests/differential/host/angle_display.c) inicializou EGL 1.5, criou uma superfície fora da tela e contexto ES 2, leu o pixel RGBA esperado e liberou os recursos. O sucesso local não prova a ligação ao Android.

**Contrato experimental.** RenderThread.cpp r1, linha 518, chama eglGetDisplay na rota GL. O Loader.cpp procura libGLES.so em /vendor/lib64/egl e egl_display.cpp aceita a consulta legada sem atributos. O [adaptador](../../tests/fixtures/egl_probe/display.c) atende somente EGL_DEFAULT_DISPLAY por uma conexão privada de uso exclusivo do processo do APK. Cada consulta exige resposta real da instância Metal. O identificador local representa o mesmo display durante a conexão e nenhum ponteiro do Mac cruza a fronteira. O processo do provedor só abre as bibliotecas conferidas depois do pedido. EOF encerra a posse. O perfil não oferece extensões, inicialização de contexto pelo convidado, superfícies nem desenho. eglInitialize indica indisponibilidade. Reavaliar antes de qualquer consumidor dessas operações e comparar pixels de ponta a ponta na AET-034. [Evidências](../../tasks/evidencias/030-binder-system-server.tsv)

### Extensão do ADR 058 para o contexto headless

**Motivo e alternativas.** Em [e55ddd43](../../tasks/evidencias/031-e55ddd43.log) a aquisição chegou ao Metal, mas o HWUI exigiu inicialização. O bootstrap de teste usa a API pública [HardwareRenderer.setDrawingEnabled](https://developer.android.com/reference/android/graphics/HardwareRenderer#setDrawingEnabled(boolean)) apenas no processo da fixture headless. O aplicativo, os flags de aceleração e a criação do renderer permanecem originais. Em ebcaeec6 o bootstrap confirmou a política e o processo ainda precisou de EGL. No [CanvasContext r1](https://android.googlesource.com/platform/frameworks/base/+/android-15.0.0_r1/libs/hwui/renderthread/CanvasContext.cpp) a política afeta a alocação antecipada e o desenho. O [pipeline GL](https://android.googlesource.com/platform/frameworks/base/+/android-15.0.0_r1/libs/hwui/pipeline/skia/SkiaOpenGLPipeline.cpp) pode exigir o contexto antes disso. Manter o controle com desenho habilitado separado. Para M06, o perfil com saída desativada nunca conta como apresentação.

**Decisão.** Ampliar o adaptador experimental para os pedidos de [EglManager](https://android.googlesource.com/platform/frameworks/base/+/android-15.0.0_r1/libs/hwui/renderthread/EglManager.cpp). O protocolo privado seleciona listas fixas de atributos, sem enviar ponteiros, nomes de funções ou comandos GL arbitrários. A versão exposta ao wrapper fica limitada às entradas anteriores a EGL 1.5. O [wrapper Android](https://android.googlesource.com/platform/frameworks/native/+/android-15.0.0_r1/opengl/libs/EGL/egl_platform_entries.cpp) implementa sua própria extensão de swap com dano. O adaptador não anuncia extensões adicionais. O provedor verifica disponibilidade de configuração, cria um contexto ES 2 e pbuffer de 1 × 1 sob demanda e devolve as strings GL da implementação. Limite de um contexto e uma superfície ativos por processo. Ao fim da conexão, desfazer a associação, destruir os objetos restantes e terminar o display. A prova cobre chamadas individuais. Rever antes de admitir desenho, novas operações GLES ou janelas. [Testes do canal](../../tests/differential/host/angle_channel.py)

## ADR 059 — Capacidades de display e memória da primeira Activity

**Decisão experimental no escopo do ADR 038.** A consulta de configurações durante Activity.attach requer a geração compartilhada do SettingsProvider. Preservar a verificação do provedor e transportar a visão de leitura de MemoryIntArray apenas em respostas síncronas às consultas GET já delimitadas. O display conectado informa zero combinações de overlay e nenhuma mistura de espaços de cor. O leitor original de [OverlayProperties](https://android.googlesource.com/platform/frameworks/base/+/android-15.0.0_r1/core/java/android/hardware/OverlayProperties.java) interpreta a parcela. A ausência do objeto causou exceção em 984059d1.

**Posse.** O [GraphicsStatsService](https://android.googlesource.com/platform/frameworks/base/+/android-15.0.0_r1/graphics/java/android/graphics/GraphicsStatsService.java) cria uma região gravável por PID. Restringir a resposta ao pedido original do pacote de prova, ao servidor do sistema e ao PID autenticado. Conferir o tamanho de [ProfileData](https://android.googlesource.com/platform/frameworks/base/+/android-15.0.0_r1/libs/hwui/ProfileData.h) ARM64, o arquivo de memória e a forma do ParcelFileDescriptor. Manter a decisão de aceitar a janela no WindowManager. Permitir a devolução do canal ao solicitante da chamada síncrona de IWindowSession já exercitada pela HOME.

**Revisão.** Uma permissão genérica de escrita permitiria misturar regiões de processos distintos. Desligar o HWUI mudaria a execução observada. Rever o perfil antes de mudar a versão da ABI, receber outro pacote ou implementar rotação e persistência de estatísticas. [Execuções](../../tasks/evidencias/030-binder-system-server.tsv)

## ADR 060 — Consultas de ADisplay no processo do APK

**Decisão sob o ADR 038.** Em 48e43893, [DeviceInfo](https://android.googlesource.com/platform/frameworks/base/+/android-15.0.0_r1/libs/hwui/DeviceInfo.cpp) exigiu um display interno para consultar o formato de cor após a associação ao contexto de teste. [ADisplay](https://android.googlesource.com/platform/frameworks/native/+/android-15.0.0_r1/libs/nativedisplay/ADisplay.cpp) consulta o compositor. Preservar a identidade do processo e o caminho Binder do Android. Usar a configuração revogável que sustenta o display de DisplayManager e seu relógio. Um modo lógico, interno, sRGB, RGBA de oito bits, sem HDR, proteção, dados de produto ou promessa de apresentação. Nenhum identificador de monitor do Mac é exposto.

**Limites e alternativas.** Restringir a leitura aos métodos 6, 12, 13 e 33 de [ISurfaceComposer](https://android.googlesource.com/platform/frameworks/native/+/android-15.0.0_r1/libs/gui/aidl/android/gui/ISurfaceComposer.aidl). A conexão usada por SurfaceSession pertence ao PID e só admite consultas de identidade. Manter negados o token da tela e as alterações de camadas pelo aplicativo. Marcar o processo como isolado mudaria a identidade da prova. Reavaliar a autorização e os modos para buffers, troca de display ou apresentação no M06. [Histórico](../../tasks/evidencias/030-binder-system-server.tsv)

**Limite da janela no M05.** A libEGL da plataforma valida e conecta a janela Android antes de chamar o provedor. O perfil de teste oferece apenas a superfície fora da tela. O handle nativo de Android é incompatível com a configuração de janela do Metal. Responder com EGL_NO_SURFACE e EGL_BAD_MATCH. Preservar a desconexão e a restauração do formato pelo wrapper da plataforma, bem como a decisão de SkiaOpenGLPipeline sobre a superfície ausente. A adaptação não pode converter a superfície de 1 × 1 em prova de desenho, enviar o endereço da janela ao host ou confirmar swap sem apresentação. A sessão gráfica exigirá uma ponte com os buffers reais e a entrega ao compositor.

## ADR 061 — Retirada dos processos da sessão headless

**Decisão sob o ADR 038.** Em a5bf9a3d a manutenção do ensaio reativou artd depois de destroy. Aguardar o término por ociosidade das duas gerações após seus clientes, com prazo finito. Encerrar explicitamente a sessão de teste e recolher também o aplicativo que o framework mantém em cache. Manter os erros de contrato até conferir a revogação dos serviços independentes. Uma falha de validação continua reprovando a sessão. Em d0c27985 o provedor Metal tratou como erro a desconexão durante a resposta. EPIPE e ECONNRESET indicam retirada do cliente e exigem liberar os objetos. Pedidos inválidos continuam sendo erros.

**Consequências.** Os [três cenários](../../tasks/030-inicializacao-sessao.md#encerramento-supervisionado-do-apk) distinguem saída supervisionada, morte do cliente e expiração da espera. Matar o grupo inteiro impediria verificar a liberação de cada dependência. Rever a política antes de compartilhar serviços entre aplicativos. Na cena lógica de modo único, conservar as preferências de taxa e seleção recebidas em [LayerState](https://android.googlesource.com/platform/frameworks/native/+/android-15.0.0_r1/libs/gui/LayerState.cpp) com os valores de [window.h](https://android.googlesource.com/platform/frameworks/native/+/android-15.0.0_r1/libs/nativewindow/include/system/window.h). Reavaliar a seleção antes de admitir modos concorrentes.

## ADR 062 — Reafirmação do estado inicial de INetd

**Decisão sob o ADR 038.** Em a5bf9a3d a partida de NetworkManagementService atingiu o método 76 de [INetd](https://android.googlesource.com/platform/packages/modules/Connectivity/+/android-15.0.0_r1/staticlibs/netd/binder/android/net/INetd.aidl). O [FirewallController](https://android.googlesource.com/platform/system/netd/+/android-15.0.0_r1/server/FirewallController.cpp) começa em DENYLIST e distingue a repetição do modo atual de uma mudança. Confirmar somente a repetição pelo SystemServer autorizado, com parcela exata, sem objetos e sem IP disponível. Recusar mudanças. Não modificar a rede do Mac. Rever se houver regras mutáveis ou concessão de IP. [Prova](../../tasks/127-netd-rust.md#estado-inicial-do-firewall)

## ADR 063 — Consulta original de codecs e inventário interno do vold

**Decisão sob o ADR 038.** [StorageManagerService](https://android.googlesource.com/platform/frameworks/base/+/android-15.0.0_r1/services/core/java/com/android/server/StorageManagerService.java) calcula a configuração de transcodificação consultando [MediaCodecList](https://android.googlesource.com/platform/frameworks/base/+/android-15.0.0_r1/media/java/android/media/MediaCodecList.java). Em 54775d19 faltava a biblioteca do [JNI](https://android.googlesource.com/platform/frameworks/base/+/android-15.0.0_r1/media/jni/android_media_MediaCodecList.cpp). Usar os oito ELF faltantes do system ARM64 da referência no perfil de teste do servidor. O [build do AOSP](https://android.googlesource.com/platform/frameworks/base/+/android-15.0.0_r1/media/jni/Android.bp) liga também DRM, transporte e bibliotecas de terceiros. Preservar as licenças da imagem e dos componentes. Manter os binários locais, sem redistribuição. Conferir hashes, alinhamentos, janelas executáveis e RELRO. A adaptação TLS existente cobre as leituras de TPIDR_EL0. A exposição dos arquivos não concede acesso a dispositivos, rede ou drivers de mídia.

**Alternativas e revisão.** Retornar uma lista fixa de codecs esconderia a descoberta real. Em f9074f4b o nativeloader carregou a biblioteca, media.player não respondeu e a implementação local consultou OMX e Codec2 sem provedores admitidos. O Android prosseguiu até reset de IVold. Rever o custo da espera na AET-125 e o perfil ao admitir um serviço de mídia ou mudar a imagem. [Reprodução](../../tests/differential/README.md#consulta-de-codecs-do-storagemanagerservice)

O [VolumeManager](https://android.googlesource.com/platform/system/vold/+/android-15.0.0_r1/VolumeManager.cpp) preserva CE durante reset, limpa o inventário e recebe de volta usuários e estado do bloqueio. Aplicar esses efeitos em memória ao único usuário sem compartilhamento. O recorte não tem discos, FUSE, volumes externos ou usuários com volumes emulados iniciados. Rever antes de aceitar onUserStarted, que requer a criação do volume e eventos do listener. [Prova](../../tasks/126-vold-rust.md#inventário-do-usuário)

## ADR 064 — Índices de volume da sessão sem saída de áudio

**Decisão sob o ADR 038.** O [AudioService](https://android.googlesource.com/platform/frameworks/base/+/android-15.0.0_r1/services/core/java/com/android/server/audio/AudioService.java) configura índices mesmo sem saída ativa. Preservar por grupo e descrição de saída os valores de [setVolumeCurveIndex](https://android.googlesource.com/platform/frameworks/av/+/android-15.0.0_r1/services/audiopolicy/managerdefault/AudioPolicyManager.cpp). Validar os pares de tipo e conexão de [getAudioDevicePairs](https://android.googlesource.com/platform/frameworks/av/+/android-15.0.0_r1/media/audioaidlconversion/AidlConversionCppNdk.cpp). Misturar o índice de alto-falante com o de um headset perderia estado. Nenhuma alteração de volume do Mac ou concessão de reprodução.

Na consulta dos limites, reconhecer também os valores de conteúdo usados por [setInternalLegacyStreamType](https://android.googlesource.com/platform/frameworks/base/+/android-15.0.0_r1/media/java/android/media/AudioAttributes.java) nas cinco verificações de inicialização. Preservar as 24 leituras anteriores e verificar os cinco pares após initStreamVolume. Rever a seleção antes de admitir outras estratégias, rotas ou curvas. [Evidência](../../tasks/evidencias/030-binder-system-server.tsv)

O método getDevicesForAttributes com forVolume usa os atributos das estratégias registradas. Sem política dinâmica, cliente ativo ou dispositivo admitido, o conjunto de saída é vazio. O alias de SPEAKER_SAFE não acrescenta um dispositivo. Manter separada a consulta de comunicação sem forVolume. A seleção de um único dispositivo sobre conjunto vazio devolve DEVICE_NONE. Recusar esse argumento no índice de saída, como exige setVolumeCurveIndex. [binderStatusFromStatusT](https://android.googlesource.com/platform/frameworks/av/+/android-15.0.0_r1/media/audioaidlconversion/include/media/AidlConversionUtil-impl.h) traduz BAD_VALUE em EX_ILLEGAL_ARGUMENT. O oráculo continua registrando cada recusa.

## ADR 065 — Pedido do aplicativo como unidade de execução

**Atualização de 15 dez. 2026.** O ADR 066 define a janela nativa como requisito anterior ao M06 e a rota direta sem HOME como alvo. A AET-125 permanece após M06.

**Decisão técnica de 15 dez. 2026 no escopo dos ADRs 008, 031 e 038.**

A prova M05 acopla a abertura ao bootstrap global e mistura manutenção de DEX com o encerramento. Preservamos como oráculo o APK assinado, o Android de referência, os sete eventos e os controles de identidade e revogação. A HOME é uma dependência observada do caminho hospedado. O contrato público é executar a Activity solicitada.

Antes do M06 podemos separar consumidores no supervisor, abrir recursos na primeira solicitação autorizada, observar transições reais e liberar em ordem inversa com prazo e diferencial. Mantemos a alternativa de controle com manutenção. Rejeitamos simular desbloqueio, sinalizar desenho fictício ou remover serviços por ausência de chamadas numa única captura. Reescrever o SystemServer inteiro ampliaria o risco sem ser necessário para fechar o M05.

Após o M06 e antes do M07, medir em AET-043 e aplicar o ciclo estrutural em AET-125. Rever a dependência da HOME quando uma alternativa tiver o mesmo resultado de resolução, CE, autorização, ciclo e limpeza, inclusive sob falha e com janela no M06. Janelas seguem a AET-119 e as demais substituições seguem a AET-129 e as exceções já decididas. [Provas e lacunas](../../tasks/evidencias/030-qgk.md)

## ADR 066 — HOME e autoridade de janelas

> A sequência foi revista pelo [ADR 072](#adr-072--m06-com-autoridade-composta). Os contratos e diferenciais continuam obrigatórios.

**Decisão aprovada pelo mantenedor em 15 dez. 2026.** A autoridade de janelas do Aether será nativa, em Rust, com posse por ambiente e ciclo por consumidor. Esta revisão substitui a escolha experimental anterior. WMS Java permanece como controle funcional, diferencial e opção de reversão por sessão. A arquitetura definitiva deve executar o recorte sem depender dele. O APK, as interfaces Android e a identidade dos participantes permanecem originais.

**Motivo e alternativas.** O [mapa de contratos](../research/home-window-manager.md) mostra que WMS e ATMS compartilham objetos e lock. Manter WMS Java com backends nativos conserva essa dependência. Substituir toda a plataforma antes do M06 ampliaria o risco além das necessidades da primeira janela. Escolhemos transferir a autoridade por capacidade, com adaptadores temporários e um único escritor para cada decisão. A direção independe de ganho de desempenho. Medições determinam custos e prioridades posteriores.

**Ordem original, substituída pelo ADR 072.** Fechar M05 com o caminho de referência e os sete eventos. Imediatamente depois, concluir a revisão das chamadas internas, implementar e validar a [AET-119](../../tasks/119-substituicao-seletiva-componentes.md) antes de abrir o M06. O primeiro recorte cobre uma janela lógica no display privado, sua sessão, transações, foco, entrada, composição e revogação. Testá-lo em modo headless sem exigir a apresentação ou interação do M06. AET-032, 033, 039 e a execução hospedada da 069 usam essa base. Depois do M06, AET-043 mede, AET-125 otimiza o ciclo estrutural e AET-129 avalia outras substituições antes do M07.

**Autoridade.** AMS mantém usuário, processo e identidade. ATMS mantém tarefa e ciclo da Activity. Adaptadores traduzem tokens, transições e notificações sem delegar ao WMS original a decisão transferida. Rust valida sessão, proprietário, geração e display, decide vinculação, geometria, visibilidade, ordem e foco lógico e coordena entrada e cena. DMS fornece configuração, IMS entrega e confirma eventos, o compositor aplica camadas e buffers. AppKit cuida da janela física no M06. Não duplicar o gerenciador de janelas do macOS. Nenhuma espera síncrona pelo host enquanto o lock compartilhado estiver retido.

**HOME.** Não haverá HOME ou launcher Android visível. A rota normal alvo inicia o app sem HOME e sem android:ui. Investigar idle, política de tela, desbloqueio e visibilidade antes de eliminar o bootstrap original. Só admitir componente transitório se uma exigência demonstrada do framework impedir a rota direta. Exigir identidade própria, autorização, ciclo legítimo, ausência de janela visível, laço ou residente dedicado e retirada verificável. A [prova NoDisplay](../../tasks/evidencias/119-home.md) ocorreu com usuário já desbloqueado e processo em cache. Não satisfaz esse critério. Proibido fabricar desenho, foco, boot, desbloqueio ou prontidão.

**Aceitação e reversão.** Escolher a implementação na composição da sessão, mantendo concessões, Binder e validações iguais. Comparar com Android e o controle hospedado, inclusive negativas, falha parcial, timeout e morte. Em divergência, revogar a sessão e voltar ao controle em nova execução. Nunca repetir automaticamente um pedido com efeitos ou trocar autoridade em uso. Registrar lacunas como bloqueadoras da capacidade afetada. Rever a fronteira se uma dependência local exigir nova responsabilidade. O escopo exclui paridade integral de WMS, múltiplas telas e políticas de desktop antes do M06.

**Evidência de implementação em 15 dez.** A [comparação hospedada](../../tasks/evidencias/119-ab.md) mantém a janela mínima como candidata de teste no produto sem coletor de mídia. NoDisplay e ausência de HOME mantiveram o usuário bloqueado. A candidata preservou o diferencial do APK em nove tentativas, mas conservou um produtor próprio, alocador, timeout de display e erros de cena. Continuam vigentes a decisão, a sequência e a rota de reversão acima. Reavaliar a necessidade da ponte transitória quando a prontidão sem HOME puder ser demonstrada com as mesmas garantias.

## ADR 067 — Identidade do ambiente e projeção Android

**Direção do mantenedor em 15 dez. 2026.** O usuário pertence ao hospedeiro. Cada ambiente tem identidade persistente e cada sessão tem geração revogável. Projetar os identificadores, eventos e restrições Android exigidos por cada contrato. Não manter uma conta de dispositivo, launcher ou tela de login Android como requisito arquitetural. Preservar autenticação adicional e recusar operações sem comprovação equivalente.

**Justificativa.** A [análise das 49 sessões](../research/identidade-ambiente.md) separa custódia, autorização, preparo de armazenamento, estado do usuário e elegibilidade do pacote. Vincular tudo ao boot herda a dependência gráfica. Mapear diretamente a conta do Mac para um UID ou declarar CE disponível rompe isolamento e Direct Boot. Reusar as autoridades nativas e conservar adaptadores onde houver contrato observável.

**Limites e revisão.** AET-030, 031 e 128 mantêm o caminho original como controle e reversão por nova sessão. Somente substituir a barreira do UserController após demonstrar estabilidade do volume, autorização DE e CE separada, reconciliação, notificações, revogação e sete eventos sem HOME. Não falsificar SID, token, estado de usuário nem fase de boot. Preservar ADRs 031, 032, 043, 055, 065 e 066. Esta decisão não declara o caminho alternativo validado.

## ADR 068 — Consolidação operacional antes do M06

**Decisão do mantenedor em 15 dez. 2026, posterior aos ADRs 065 a 067.** A [AET-130](../../tasks/130-consolidacao-qgk.md) bloqueia o M06. A ordem anterior adiava o trabalho estrutural para depois do M06. Antecipar a auditoria, medição e correção do recorte existente do Core ao M05, inclusive runner, ART e serviços, enquanto a referência permanece executável. Só as provas que realmente exigem funcionalidades futuras continuam condicionadas a elas. Mantêm-se o escopo de autoridade e a reversão da AET-119, os contratos de identidade e a delegação do ADR 038.

**Critério.** Reaproveitar seleção estática, índices e mecanismos de posse onde cumpram o contrato. Medir o custo de resolução e a execução direta. Nenhum roteamento geral ou alteração de APK. Manter a organização física. Validar cada substituição com controle, falha, reversão, diferencial e custo. A ambição de latência não autoriza antecipar prontidão, enfraquecer isolamento, W^X ou persistência. Só rever o bloqueio após os critérios da AET-130.

**Extensão de 15 dez.** Unificar a revisão semântica da AET-125 com a implementação da AET-130. Os [contratos por demanda e geração](../architecture/qgk.md#operações-por-demanda-e-por-geração) são abertos a extensões demonstradas pelo código. A desistência de um leitor, a morte de um cliente e a saída do último assinante têm efeitos diferentes sobre um recurso compartilhado. Preservar o mecanismo local que expressa cada efeito. Uma interface universal adicionaria custo e estados sem sentido em componentes síncronos. Reavaliar uma abstração comum somente se houver repetição verificável de contrato, falha e custo. Não promover uma extensão proposta a capacidade comprovada sem teste concorrente, falha e medição.

### Perfil de decoração do M05 sob o ADR 068

Em 15 dez. 2026, o perfil headless não inclui o provedor ImageWallpaper. O produto que ainda declara esse serviço obriga DisplayContent a esperar uma janela que não será apresentada. Para esse recorte compor os recursos Android com config_enableWallpaperService desativado na ligação e assinatura do produto. [Prova e reversão](../../tasks/evidencias/130-wallpaper.md). Manter o controle original. Não reduzir BOOT_TIMEOUT, substituir callbacks, desligar config_checkWallpaperAtBoot, simular desenho ou modificar o estado do usuário.

O dono da configuração é o produto. A política do WMS continua avaliando as janelas efetivas e a condição da animação. A ausência do serviço limita a compatibilidade com funcionalidades de papel de parede. Reavaliar ao admitir um consumidor dessa capacidade ou ao transferir a política de decoração para a autoridade nativa do ADR 066. O ADR 067 continua regendo o acesso aos dados do ambiente.

### Preparação de áudio e restauração de usuário no M05

Sob os ADRs 063 e 068, experimentar a [preparação concorrente da política lógica](../../tasks/130-consolidacao-qgk.md#política-de-áudio-e-reposição-de-armazenamento) no perfil com demanda comprovada. Esperar a primeira consulta ausente força um ciclo de espera do AudioSystem. Manter publicação tardia como controle. Rever antes de integrar ao Core, medindo o custo da posse antecipada e a saída parcial. A restauração de volumes continua fora do perfil de diretório. Registrar a recusa mesmo que o APK termine. Não atrasar o desbloqueio para ocultar a corrida.

### Posse da cena de entrada e custo do cliente no M05

Aplicar os ADRs 066 e 068 por consumidor. A [autoridade local](../../src/subsystems/android/display/window_authority.rs) possui a cena de entrada, o foco e as referências de canal do display. Uma troca validada conserva referências iguais. Uma publicação substituída invalida confirmações antigas mesmo ao voltar ao conteúdo anterior. Isso evita repetir aquisições Binder sem criar outro serviço ou delegar a decisão de autorização ao cliente. A política de tarefas e o posicionamento seguem no ATMS e WMS de controle. Exigir identidade por geração de sessão, janela e display e diferencial com reversão antes de transferir essas decisões.

Separar o classpath do cliente de abertura do de instalação. Só publicar os artefatos com consumidor identificado, preservando as verificações dos arquivos usados. Rever se a resolução de classes mudar. A [campanha](../../tasks/evidencias/130-lab/README.md) distingue a reabertura exercitada da instalação ainda pendente de repetição hospedada. A alternativa de antecipar a disponibilidade do usuário para dispensar a HOME viola os requisitos do ADR 067. A independência depende de prontidão comprovada por recurso.

### Abertura direta e serviços de dispositivo

No recorte hospedado da AET-130, adotar a abertura explícita sem Activity HOME como caminho de prova em volume já provisionado. Preservar os perfis de referência. O framework ainda depende de uma oportunidade de avaliar o fim do boot. Onde não há primeira Activity o adaptador de teste encaminha a ociosidade real da fila principal ao método do supervisor de tarefas na fase 600, sob a trava do ATMS e após a fila de armazenamento. Não atribuir campos de prontidão. Recusar uma fase, classe, tarefa ou estado de volume inesperado. A solução está vinculada ao Android 15 estudado. Substituir o adaptador ao transferir a prontidão para o ambiente.

O host controla a hora e o perfil não possui partições de atualização A/B. O produto direto seleciona as opções upstream que dispensam a consulta periódica de hora de rede e a migração OTA de DEX. Preservar o detector de hora, a verificação de artefatos e os controles de propriedade. Revisar caso o produto passe a administrar o relógio ou atualizações Android. A resolução local de codecs fica restrita ao experimento sem media.player e ao inventário verificado. Voltar ao JNI original quando houver player ou mudança do conjunto de codecs.

A dependência de WMS e do boot global continua aberta sob os ADRs 066 e 068. A [evidência](../../tasks/evidencias/130-lab/README.md) cobre uma Activity sem janela no diferencial.

## ADR 069 — Fechamento funcional e segunda campanha

> A sequência foi revista pelo [ADR 072](#adr-072--m06-com-autoridade-composta). Os contratos e diferenciais continuam obrigatórios.

**Decisão do mantenedor em 15 dez. 2026.** Substitui a ordem do ADR 068. Encerrar a primeira campanha com a [série sem HOME](../../tasks/evidencias/130-lab/README.md#comparação-final-sem-home). A medição com o Probe sustenta preservar a composição atual. Antecipar toda a otimização gráfica exigiria decidir sem observar aplicações com interface.

1. Fechar AET-030, 031 e a custódia exigida pela 128. Exigir autorização, identidade, DE e CE, Direct Boot, isolamento, persistência, restauração segura, sete eventos, falhas parciais, timeout, retirada de concessões e M00. Conservar a abertura sem HOME e repetir a baseline após mudanças no caminho medido.
2. Validar o recorte da AET-119 do ADR 066. Manter controle e reversão pelo WMS. No M06 aplicar Host Native First, Upstream First e Existing Solutions First. Adquirir apresentação, superfícies, composição e entrada conforme cada janela precisar. Verificar foco, resize, isolamento e saída independente com dois apps. Preservar chamadas diretas, RAII e revogação por geração.
3. Após M06 e antes de M07, concluir a [AET-130](../../tasks/130-consolidacao-qgk.md) com Core, M05 e M06 juntos. AET-043 mede, AET-116 coordena, AET-125 orienta a aquisição e AET-044 avalia retenção. Comparar com a série preservada e com aplicações gráficas. Incluir falhas e custo de repouso.

Reabrir imediatamente o trabalho que afetar correção, segurança ou contratos. Reverter a variante responsável se o diferencial regredir. Metas de tempo orientam experimentos e não autorizam atalhos de prontidão.

## ADR 070 — Limites das provas do M05 e do M06

> A sequência foi revista pelo [ADR 072](#adr-072--m06-com-autoridade-composta). Os contratos e diferenciais continuam obrigatórios.

**Decisão do mantenedor em 15 dez. 2026.** A abertura pela CLI deve ser verificável com um perfil de desenvolvimento restrito à fixture assinada. O Core escolhe a composição, mantém a referência do ambiente e decide a admissão da geração. Reutilizar o backend diferencial durante a migração. Preservar controles negativos e separar instalação, inicialização do usuário e abertura. Só aprovar a integração após os controles funcionais de armazenamento, custódia e isolamento. O ADR 069 mantém a otimização profunda após o M06.

A [preparação Java da AET-069](../../tasks/069-fixture-visual-probe.md#preparação) pode avançar independentemente. Sua validação hospedada consome AET-032 e 033. Exigir toda a 069 antes de 032 faria a prova depender de si. Validar o recorte da AET-119 após M05 conforme ADR 066. Cada operação transferida tem um único decisor Rust. AppKit entrega eventos e apresenta a saída original. Medir separadamente aceitação de transação, conclusão do frame e apresentação.

Promover EGL/GLES ou Vulkan somente diante de uso real. Se buffers cruzarem processos, exigir AET-036 antes da aprovação do caminho. Testar isolamento entre ambientes e entre consumidores do mesmo ambiente. Encerrar um consumidor retira sua concessão. Só a última saída autoriza a liberação comum. Falha no diferencial exige reversão em nova sessão sem reproduzir efeitos.

## ADR 071 — Áudio físico do host e política Android por consumidor

Em 15 dez. 2026, a [revisão da AET-056](../../tasks/056-audio-dispositivos.md) mantém os ADRs 037 e 064 no plano lógico. O recorte Rust traduz o protocolo Android, controla autorização e conserva estado observável. Delegar dispositivos e processamento físico às APIs públicas do hospedeiro. Uma segunda HAL física, um mixer geral e uma réplica dos dispositivos Android duplicariam o trabalho do host. Remover o endpoint agora bloquearia o AudioService upstream. Reavaliar sua ativação com o diferencial da AET-125.

Consultar política, simular atenuação de curva ou alterar um índice lógico jamais concede reprodução, foco, gravação ou acesso ao dispositivo. Cada aquisição tem consumidor, identidade e geração comprovados. Uma revogação cancela callbacks e impede novas operações antes da drenagem e liberação. Falha de autorização ou formato retorna erro compatível. Não trocar a saída padrão nem escrever no volume global do host. Reverter ao perfil sem dispositivos em nova sessão caso o backend falhe no diferencial. O M05 exige somente o controle lógico utilizado pelo framework. A integração física depende de fixture e autorização próprias.

## ADR 072 — M06 com autoridade composta

Decisão do mantenedor em 15 dez. 2026. O M05 aprovado libera o M06. Substitui a ordem dos ADRs 066, 069 e 070. Adiar toda a apresentação até retirar o WMS impediria observar produtores e consumidores reais. Adiar a segurança até a retirada do WMS também foi descartado. Manter um único decisor por operação e escolher a composição antes da sessão.

| Responsável no M06 | Contrato exigido antes de usar a capacidade |
| --- | --- |
| AMS, ATMS, WMS e DMS upstream | Processo e usuário admitidos, token de Activity, tarefa, placement, configuração, visibilidade e acesso ao display. Preservar erros, morte e locks. |
| AET-032 e 036 | Vincular o produtor autenticado à geração de sessão, janela, display e superfície. Conferir formato, limites, stride, crop, número e fences. O Rust reutiliza WindowAuthority e a cena privada. AppKit apresenta somente a saída autorizada. Separar aceite, conclusão e apresentação. |
| AET-033 | Validar canal e foco na cena Rust, escala, resize, entrega, cancelamento e ACK. Não bloquear ATMS esperando AppKit. |
| AET-039 e 069 | Comparar pixels e comportamento Android. Recusar tokens cruzados e obsoletos, inclusive após reabertura. Revogar antes de drenar callbacks e liberar por consumidor. Comprovar encerramento independente e última saída. |

Gate IN e Await só sob demanda, Couple por concessão, Execute direto, OUT e Free separados, com RAII e falha fechada. Nenhuma HOME. Regressão exige revogar, recolher e reverter em nova sessão sem repetir efeitos. Se o upstream impedir um contrato acima, implementar e testar apenas a operação necessária na tarefa consumidora.

Após M06 e antes de M07, concluir AET-119 junto com AET-125 e AET-130. Permanecem obrigatórios o candidato independente de decisão Java no recorte, a migração de política e adaptadores internos, o diferencial com WMS, reversão e a medição de custo. A validação gráfica com WMS não aprova essa substituição. Não se exige replicar todo o WMS.

## ADR 073 — Execução por aplicativo

**Decisão permanente, 15 dez. 2026.** A unidade de execução do Aether é o aplicativo admitido pelo host. O Aether controla identidade por ambiente, autorização por consumidor, capacidades, supervisão e encerramento. Cada caminho deve identificar cinco responsabilidades e uma prova de que a retirada de um acoplamento preserva comportamento e segurança. Aplicar em conjunto com os ADRs 001, 066 e 072.

| Responsabilidade | Caminho concreto do Hello | Limite de autoridade |
| --- | --- | --- |
| Contrato Android | MAIN e LAUNCHER resolvem a Activity, tarefa, ciclo de vida, janela, Surface, Canvas e entrada | O APK assinado permanece intacto. Preservar erros, ordenação, identidade Binder e permissões. |
| Implementação upstream | PackageManager, ART, ActivityThread, AMS, ATMS, WMS e ViewRootImpl | Reutilizar a implementação que melhor mantém o contrato. A classe que o atende pode mudar. |
| Autoridade Aether | Core admite o ambiente e o binário, confere o volume e supervisiona o worker. Rust vincula produtor, camada e concessões | A resolução do pacote ou a posse de um descritor isolado nunca concede acesso. Revogar e drenar por geração antes de reutilizar. |
| Recurso do host | Processos, memória compartilhada, AppKit e Core Animation | O host apresenta os pixels do aplicativo. A visibilidade de NSWindow não comprova foco Android nem conclusão de uma fence. |
| Acoplamento transitório | SystemServer amplo, sequência de usuário 0, publicação antecipada de serviços e política Java de janelas | Manter somente enquanto houver dependência demonstrada. Registrar dono, motivo, alternativa, medição e condição de retirada. |

**Grafo de aquisição.** Pedido → admissão do ambiente → identidade e autorização do pacote → capacidades exigidas → execução. Preparar em paralelo somente dependências independentes. Separar instalação e primeira preparação da reabertura. Exigir DE ou CE conforme a operação, credenciais e desbloqueio legítimo quando exigidos. UID, usuário e estados Android projetam contratos de compatibilidade. O login do Mac sozinho jamais concede CE. Sem HOME ou espera global como novo requisito. Enquanto o framework exigir uma barreira, documentar a dependência e falhar fechado se ela faltar.

- [AET-119](../../tasks/119-substituicao-seletiva-componentes.md) transfere decisões remanescentes do WMS por recorte, com comparação upstream e reversão. Durante M06, implementar apenas os vínculos de janela, foco, display e composição necessários.
- [AET-125](../../tasks/125-qgk-servicos-sob-demanda.md) substitui barreiras globais por prontidão verificável por capacidade. Correlacionar preparação, primeira utilização e dependências internas. Provar Direct Boot, negação, revogação, cancelamento independente e último consumidor.
- [AET-130](../../tasks/130-consolidacao-qgk.md) mede em apps gráficos reais o trabalho removido, processos, threads, descritores, memória, CPU e latência. Comparar frio, quente, dormência e retomada sob a mesma política.

**Alternativas e risco.** Tornar permanente a inicialização de dispositivo perpetua custos e amplia autoridade. Substituir indiscriminadamente o AOSP perde paridade e atrasa o M06. A composição mantém temporariamente dois limites de decisão. Para evitar concessões conflitantes, exigir um único dono por decisão, negativas cruzadas, morte, reabertura e comparação com a [matriz](../compatibility/matriz.md). Regressão exige revogação, encerramento e reversão em sessão nova. Rever o recorte com evidência, inclusive em duas aplicações. A consolidação conjunta ocorre após M06 e antes de M07.

**Aplicação após M06.** O [plano de consolidação](../research/consolidacao-pos-m06.md) fixa o encadeamento AET-118 inicial, AET-043, AET-116, AET-119 e 125, experiências condicionais 044 e 129, integração 130 e aceite final 118. O [QGK](../architecture/qgk.md#aquisição-por-aplicativo-na-segunda-campanha) distingue definição, preparo, posse e uso. Reavaliar qualquer retenção que apenas antecipe ou esconda custo. A autorização para preparar não concede uso.

## ADR 074 — Redimensionamento da janela e cota gráfica por concessão

**Decisão no recorte do ADR 072.** A janela AppKit pode mudar de proporção. O tamanho do conteúdo define a proporção solicitada à Window Android dentro do display admitido. Preservar a identidade da Activity e a resolução autorizada do ambiente. A primeira mudança inicia o relayout. Enquanto há uma apresentação pendente, conservar apenas o último pedido. Confirmar a troca por quadro do mesmo produtor e recibo do Metal. A entrada usa a área apresentada e continua sujeita à concessão de foco. O adaptador de laboratório usa a [Window do framework](https://developer.android.com/reference/android/view/Window#setLayout(int,%20int)) na thread principal da Activity. O APK permanece intacto.

**Motivo.** Fixar o aspecto impedia janelas quadradas e horizontais. Esticar o drawable não recalcula a hierarquia Android. Esperar o término do gesto impede a atualização contínua. Alterar o display global afetaria outros consumidores. A emissão cumulativa do ADR 053 esgotou a cota ao voltar ao retrato mesmo após o descarte de imagens pelo produtor.

**Escopo da revisão do ADR 053.** Preservar o orçamento cumulativo da HOME e a recusa de alocações acima de 16 MiB. Para o produtor visual autorizado, manter 64 MiB simultâneos com contabilidade de páginas de 16 KiB. Cada alocação transfere uma referência privada pelo transporte do runtime. A tabela de descritores do Android não recebe esse direito. Descritores, mapeamentos, fila, cache e última apresentação conservam a referência. Somente EOF no lado do alocador devolve crédito em uma aquisição posterior. Sem thread adicional. Um pedido de descarte do cliente exige token Binder e produtor da camada admitida. Ele remove apenas a referência do cache. Não comprova liberação física.

**Revisão.** O [ADR 100](#adr-100--tamanho-da-janela-na-configuração-da-activity) entrega o tamanho novo como configuração da Activity e pode recriá-la. [Prova e limites](../../tasks/evidencias/118/resize.md). Reavaliar quando houver displays dinâmicos, múltiplas Activities por processo, importação por GPU ou configuração de recursos por tarefa. Não estender a autorização a APKs externos pelo UID.

## ADR 075 — Implementação integral e validação por lote

**Decisão permanente do mantenedor em 16 dez. 2026.** Vale para todo o roadmap. Quando o escopo delegado é um marco, como o M06, a unidade de preparação é o marco completo. Uma tarefa ou um commit intermediário não libera a bateria.

1. Auditar todas as tarefas, contratos, critérios, riscos, decisões e dependências. Distinguir trabalho entregue, parcial, ausente e condicional.
2. Implementar o escopo funcional inteiro por dependência e preparar em paralelo a matriz de testes. Permitir compilação rápida, formatação, análise estática e somente experimentos indispensáveis para resolver incerteza técnica explícita.
3. Conferir a cobertura de cada critério e a prontidão da implementação antes da primeira bateria. Registrar pré-requisitos, oráculos, isolamento, ferramentas e custos. Preparar um caso não o aprova.
4. Executar o lote no executor e Dashboard. Preservar resultados, logs e JSONL. Paralelizar casos independentes quando seguro, bloquear dependentes indisponíveis e esperar todos os casos possíveis antes de corrigir.
5. Agrupar causas primárias e consequências, corrigir em conjunto e repetir somente o conjunto afetado, dependentes e desbloqueados. Reutilizar evidência íntegra e invalidar artefatos pelas dependências.
6. Após aprovação específica, validar integralmente o marco, preservar marcos anteriores e terminar com M00. Encerrar com evidências, limitações, documentação e commits. Ignorados, bloqueados e ausentes continuam pendentes.

**Motivo e alternativa.** Cada ciclo por método reiniciava Android e repetia a M00 mesmo com falhas independentes por coletar. A execução em lote preserva tempo, causalidade e isolamento. O custo é detectar algumas falhas mais tarde. Mitigar com análise estática e casos locais preparados junto da implementação. Rever se houver evidência de dependência que só possa ser esclarecida por uma prova limitada. Conservar os critérios e os controles negativos em qualquer revisão.

**Aplicação ao M06.** O [executor](../../tests/differential/README.md) separa a seleção de falhas da execução integral. Usar o último diário concluído do marco para descobrir o conjunto afetado, jamais para dispensar uma nova autorização ou reaproveitar um processo convidado. A seleção vazia termina sem abrir aplicativos. O [pytest](https://docs.pytest.org/en/stable/how-to/cache.html) documenta a seleção das últimas falhas. O [Bazel](https://bazel.build/reference/test-encyclopedia) explicita as dependências necessárias para uma prova reproduzível. O controle de entrada automatizada reserva uma faixa de aviso no host e continua exigindo foco efetivo.

**Ordem após M06.** Na aplicação das ADRs 072 e 073, a etapa inicial da AET-118 usa os quatro APKs próprios existentes. A campanha intensiva de otimização e a integração AET-130 precedem a expansão do corpus. Manter as referências de compatibilidade e reverter ganhos que alterem os contratos. [Plano](../research/consolidacao-pos-m06.md)

## ADR 076 — Consolidação obrigatória entre M06 e a expansão de aplicativos

**Decisão do mantenedor em 16 dez. 2026.** A aprovação de M06 fixa o controle funcional. As ADRs 066, 069, 072, 073 e 075 continuam vigentes. A campanha começa nos quatro APKs assinados. Ampliação da AET-118 e M07 permanecem bloqueados. O primeiro exige também admissão conforme AET-062 e o segundo exige estabilização de aplicativos nativos.

A arquitetura final entrega capacidades por aplicativo. QuickCore compõe concessões distintas. Eliminar a exigência de um SystemServer central e transferir a política necessária de janelas a autoridades Rust por sessão e display. Conservar as implementações upstream como controle, adaptador seletivo e rota de reversão em sessão nova. O perfil atual ainda depende de SystemServer, AMS, ATMS e WMS. Um servidor Rust equivalente conservaria a ativação global. Um ambiente sempre quente ocultaria custo e ampliaria retenção.

**Aceite.** Demonstrar abertura, persistência, interação, redimensionamento e retirada dos mesmos fluxos sem boot global obrigatório, HOME ou desbloqueio artificial. Exercitar posse, negações, morte, revogação e reaquisição com dois consumidores. Contabilizar preparação, espera, uso e retenção por dono. Comparar os mesmos estados com e sem coleta, publicar dispersão, falhas e custo em repouso. Repetir M06, M05 e M00. As metas de latência orientam experimentos. Somente evidência reproduzível fecha os critérios das tarefas. Reavaliar a implementação se faltar paridade ou isolamento e reverter o recorte afetado.

[Plano, responsabilidades e lacunas](../research/consolidacao-pos-m06.md) · [Base gráfica](../../tasks/evidencias/118/lote-m06.md) · [Medições](../../tasks/evidencias/043/README.md)

## ADR 077 — Autoridade do QuickCore por operação

**Decisão de 16 dez. 2026.** O QuickCore resolve o pedido e define o produto permitido antes dos workers. Compor pelo QGK dentro dos donos existentes. Uma capacidade possui uma única autoridade de decisão por geração. Um adaptador pode rejeitar uma operação inválida. Receber uma notificação de fase, observar uma publicação Binder ou obter um PID nunca concede posse.

**Hoje.** A seleção gráfica e a autorização final do worker passam pelo Core. O perfil direto dispensa HOME. O servidor Java ainda constrói serviços em bloco, PM interpreta pacotes, ATMS e WMS controlam tarefas e colocação. O caminho de armazenamento e desbloqueio ainda atravessa o boot. A seleção antecipada não autoriza acesso a CE.

**Transição.** Selecionar os ramos do produto por contrato antes da construção. Onde houver dependência interna, localizar o produtor do efeito, a fila, o consumidor e a evidência de entrega. Migrar a decisão inteira de uma operação por vez. A implementação anterior roda em sessão de referência separada. Se o contrato falhar, revogar, drenar, liberar e voltar ao perfil anterior numa nova sessão. Preservar recusas e falhas na comparação.

**Destino.** Uma solicitação adquire apenas seus pré-requisitos reais. Serviços upstream podem permanecer implementações isoladas. Cada consumidor recebe uma concessão vinculada a identidade, geração e escopo. Cancelar um pedido não retira recursos de outro. Perda de autorização bloqueia novas operações antes da drenagem. Liberar na última saída salvo retenção medida e limitada. Sem servidor residente obrigatório, display implícito ou evento sintético.

Uma alteração de ordem mantém o trabalho total. Trocar o monólito por um coordenador genérico Rust também manteria decisões globais. Antes de otimizar, justificar existência e necessidade no caminho, conferir o host, reúso verificável, preparo concorrente e demanda. Medir custo exclusivo, espera e resíduo. Exigir paridade funcional e de segurança antes de substituir cada controle. [Mapa e limites](../../tasks/evidencias/125/README.md) · ADRs 066, 073, 075 e 076.

**Aplicação na [AET-133](../../tasks/133-correlacao-counter.md)**. O attach da Activity autoriza preparar a janela do consumidor oculto. O pacote do produtor, a geometria e o mapeamento devem ser validados antes de pedir foco. A disponibilidade do drawable continua dependente da confirmação de apresentação. A opção tardia continua como controle. Reavaliar em exposição prematura, mudança de foco, retenção após retirada ou perda de sincronização. [Experimento e limites](../research/auditoria-entrada.md).

### Aplicação do ADR 077 ao Pós-M06

Em 16/12/2026, a [saída do Pós-M06](../research/consolidacao-pos-m06.md#saída-do-pós-m06) exige as frentes 134 a 147, consolidadas pelas AET-119, 125, 132 e 130. O M07 permanece bloqueado. O caminho público de Canvas delega o primeiro pedido EGL ao provedor isolado por canal. Um perfil com capacidades conhecidas pode dispensar um serviço por configuração upstream após revisão do consumidor. Não extrapolar para APKs externos, outros usuários ou outras gerações. A ausência de despacho em uma captura não autoriza remover serviços. Reverter o recorte em nova sessão se surgir um consumidor, uma recusa indevida ou perda de isolamento.

## ADR 078 — Versão e número de build do Aether

**Critério de entrega em 02/01/2027.** Antes de numerar cada candidata, confrontar as mudanças acumuladas desde o último MINOR com a experiência da CLI, das interfaces e da instalação. Registrar no diário a capacidade nova, como reproduzi-la e a evidência de aceite, ou identificar o marco consolidado. Se houver qualquer um dos dois, incrementar MINOR uma vez e zerar PATCH. A revisão ocorre a cada entrega, mesmo com o marco em andamento. A quantidade de correções, o tempo decorrido e o tamanho de uma refatoração não promovem a versão por si sós.

Por exemplo, restaurar um arquivo ausente para o mesmo layout é PATCH. Permitir que a instalação local conserve os insumos e auxiliares do QuickCore fora da árvore de compilação do checkout é uma capacidade operacional verificável e abre a série 0.24. A prova deve identificar os recursos, os executáveis e os limites da instalação. Essa transição não declara concluídos o marco ou a AET-241.

**Decisão aprovada em 17/12/2026.** A CLI e o dashboard exibiam 0.1.0 desde as primeiras provas. Identificar a entrega no campo package.version do Cargo.toml da raiz, em MAJOR.MINOR.PATCH+N. Iniciar em `0.6.0+1` pelo M06 concluído. O 1 inaugura a contagem explícita. Nenhum número foi atribuído retroativamente. O pacote do dashboard acompanha a raiz, com verificação automatizada de igualdade.

Incrementar N uma vez por entrega executável distinta que se disponibiliza para uso ou validação compartilhada, inclusive uma nova candidata da mesma versão. Nunca reiniciar N. Incrementar PATCH ao entregar correções compatíveis, MINOR ao entregar uma capacidade pública nova ou consolidar um marco, zerando PATCH. Reservar 1.0 para o primeiro contrato público estável. Após a estabilização, incompatibilidades públicas incrementam MAJOR. Documentação, testes isolados e recompilações da mesma entrega não alteram o identificador.

**Alternativas e consequências.** Data, contagem de commits e contador em build.rs variam com relógio, clone e máquina. O valor versionado torna a recompilação reproduzível, exige revisar os dois manifestos e lockfiles e não substitui o hash Git ou o diário de validação. A CLI informa sua versão ao dashboard. Execução direta usa a versão compilada. Na divergência, identificar também o dashboard. Rever ao implantar um pipeline de distribuição que reserve números de maneira atômica.

## ADR 079 — Confinamento do worker hospedado antes de APKs de terceiros

**Decisão do mantenedor em 17/12/2026.** Antes de executar o primeiro APK de terceiros, confinar no host o worker hospedado que executa o código do aplicativo. A solução é genérica para aplicativos Android, não para um APK. Reaproveita AET-037, 038 e 039. Preserva QuickCore e QGK, com concessão sob demanda, isolamento por aplicativo e revogação. Segue em builds incrementais com as matrizes de regressão e a medição do custo. Não troca segurança por desempenho e não introduz camadas nem processos residentes desnecessários. A calculadora Fossify entra depois da prova de isolamento efetivo. A ampliação da AET-118 continua dependente da AET-062, como no ADR 076.

**Proposta, dependente de prova.** O Core compõe um perfil SBPL que nega por padrão, a partir das concessões da sessão, e o worker o aplica com `sandbox_init` antes de carregar o linker. Falha fechada. Recursos chegam como descritores ou subcaminhos de leitura verificados. Escrita somente nos dados privados do app. Rede, `fork`, `exec`, Mach e IOKit negados salvo concessão nomeada e medida. Em 17/12, uma fixture avulsa no macOS 27 confirmou leitura concedida, EPERM para arquivo externo, symlink, rede e `fork`, descritor anterior utilizável e custo de 13,6 a 32,9 ms com o host carregado.

**Alternativas.** App Sandbox por entitlements exige bundle e assinatura por worker, deixa contêiner residual, conflita com Hardened Runtime no ELF copiado e exigia clonar recursos a cada abertura. Broker residente ou máquina virtual contrariam este ADR e o ADR 076.

**Primeira prova, build 36.** O worker visual criado pelo Core roda confinado em produção, com falha fechada e eficácia conferida por um connect de loopback que precisa receber EPERM. Matriz 41/42 com uma falha só de formatação, custo de 11,8 a 14,8 ms por abertura e abertura dentro da dispersão do build 35. [Resultado](../../tasks/149-confinamento-hospedado.md#resultado-do-build-36).

**Consequências e revisão.** `sandbox_init` é API pública deprecada e o SBPL não tem contrato estável, então os controles positivos e negativos entram na matriz de cada build. Rever se o macOS retirar a API, se um controle negativo passar, se o custo de abertura exceder a dispersão sem perfil ou se o perfil exigir concessão ampla. [Levantamento](../research/isolamento-hospedado.md) · [AET-149](../../tasks/149-confinamento-hospedado.md)

### Complemento de 21/12 — recuperação do cache de uma instalação existente

**Decisão de implementação do recorte AET-125/149, apoiada pela prova histórica própria** em [recuperação PM](../../tasks/evidencias/149/recuperacao-pm.md). O PackageManager original recuperou uma transação interrompida com `package-restrictions.xml` main e reserva ausentes, backup único autenticado modo660, enquanto `packages.xml` manteve o par íntegro. A leitura do backup, os pares finais, o comportamento do aplicativo e a retirada foram observados. A falha antiga do Counter tem a mesma combinação no manifesto preservado.

Na abertura de instalação existente em SystemServer/Hybrid, o Core pode decidir cache frio para esse estado estrito, após a autenticação integral dos registros e o lock do volume, a leitura ABX do estado do aplicativo admitido e a correspondência do codePath ao código já fixado. O dono original continua responsável pela recuperação, e a retirada exige pares estáveis. A decisão descarta a reutilização do cache e não concede escopo de acesso ou autorização de lançamento. Os demais estados incompletos continuam recusados por essa rota. Instalação/preparação e QuickCore exigem pares completos conforme o contrato atual. Alternativas: regravar o backup pelo Core antes do boot (recusada, duplicaria a recuperação original e exigiria outra prova de autoridade); reaproveitar cache com recuperação pendente (recusada, não há contrato de consistência). Consequência: uma abertura de recuperação reprocessa o cache, sem custo adicional de autenticação no caminho comum. Reverter desabilitando a seleção de cache frio, sem alteração do formato ou dos dados persistidos pelo Core. Rever quando o QuickCore assumir a recuperação como dono e houver provas para outros estados; integração visual e baseline ainda dependem do lote.

## ADR 080 — Uma implementação canônica de JNI do framework por processo

**Decisão do mantenedor em 18/12/2026.** Nenhum processo hospedado mantém duas implementações de Binder, Parcel ou de outro JNI do framework, nem inicializando as duas, nem redirecionando símbolos entre elas. O `libandroid_runtime` original fixado é a implementação canônica e o único dono do estado JNI do processo, com a identidade e a ABI que o Android espera. As bibliotecas do Aether ficam só com a integração: associar a única VM (ADR 039), chamar os registros originais e iniciar o pool de threads do `libbinder`. O caminho até a UAPI Binder mediada continua único.

**Motivo.** As cópias compiladas de `android_util_Binder.cpp`, `android_os_Parcel.cpp`, `android_os_MessageQueue.cpp`, `android_util_AssetManager.cpp` e de outras fontes existiam porque o `AndroidRuntime::mJavaVM` ficava nulo fora de `startVm`. O ADR 039 resolveu isso. Com as duas cópias carregadas, cada biblioteca original liga às próprias funções, e as do Aether às delas. Em 18/12 o `libmedia_jni` usou os offsets nulos do `Parcel` original e derrubou o SystemServer ([AET-153](../../tasks/153-mediaplayer-system-server.md)).

**Alternativas descartadas.** Exportar a cópia do Aether como global ou visível ao namespace `system` mantém um fork do upstream e deixa o JNI interno do `libandroid_runtime` ligado à cópia original. Inicializar também os offsets originais cria dois donos do estado de `BinderProxy` e `JavaBBinder`. As duas escondem a origem.

**Execução.** Incremental, pela [AET-156](../../tasks/156-binder-jni-canonico.md). Cada incremento traz um verificador de dono único, diferenciais, matriz e medidas de inicialização, memória e desempenho. Remover ou mudar uma prova da M03 ou da baseline M00 exige ADR próprio. Substitutos de bibliotecas que não são carregadas (`libandroid_servers`, `libalarm_jni`) entram depois dos duplicados reais, e suas adaptações de comportamento passam a ser contrato da camada Linux.

**Revisão.** Rever se um registro original exigir um recurso que o perfil não concede, se o custo de carga do `libandroid_runtime` nas provas superar a dispersão medida ou se o binário fixado mudar.

## ADR 081 — Regras permanentes de consolidação e de dono único

**Decisão do mantenedor em 18/12/2026.** Estas regras são permanentes e valem para todo código de produção do Aether, em Rust, C, C++, Swift ou Python. Elas complementam os oito critérios do [QGK](../architecture/qgk.md#18-critérios-para-introduzir-abstrações) (ADR 008). Mudá-las exige um novo registro.

1. Cada contrato tem um único dono efetivo por escopo.
2. Cada contrato tem uma única implementação canônica dentro do processo, sem estados concorrentes desnecessários.
3. O estado mutável é privado por processo. Recursos imutáveis são compartilhados quando for seguro.
4. A composição é explícita. A posse é representada por tipos e RAII quando aplicável.
5. Primeiro se resolve, depois se invoca diretamente, sem intermediário genérico no caminho quente.
6. Disponibilidade, preparação, prontidão, concessão, execução e liberação são conceitos distintos.
7. O Gate OUT de um consumidor não invalida os demais.
8. Free respeita referências, dependências, operações em voo e políticas de permanência.
9. Nenhuma abstração nova sem responsabilidade, invariante ou benefício demonstrável.
10. Reaproveitar o AOSP quando ele já satisfaz o contrato.
11. Host Native First, sem violar a ABI, a semântica Android ou o isolamento.
12. A infraestrutura operacional fica separada do laboratório.
13. Nenhuma exceção específica de aplicativo.

**Motivo.** Na AET-156, a investigação encontrou seis variantes compiladas do mesmo JNI do framework e a composição de produção dentro de um arquivo de laboratório (`tests/differential/m03.rs`, incluído por `src/hosted.rs` sob `allow(dead_code)`). O ADR 080 resolve o caso do JNI. Estas regras impedem que o padrão volte em outros contratos.

**Alternativas.**

- Tratar cada caso por ADR isolado: mantém o critério implícito e permite que soluções históricas sobrevivam à sua finalidade.
- Um mecanismo central de registro ou de ciclo de vida: contraria os ADRs 002 e 008.

**Aplicação.**

- Toda remoção verifica antes os consumidores diretos e indiretos, FFI, JNI, `dlsym`, features, diferenciais e contratos Android.
- Código inativo não é tratado como código morto. Controles negativos, provas de marcos anteriores e caminhos de recuperação são preservados.
- `allow(dead_code)` não serve para esconder organização ou código obsoleto.
- Não há metas de redução de linhas ou de arquivos. O critério é complexidade, redundância e custo operacional medidos.
- [AET-156](../../tasks/156-binder-jni-canonico.md)

**Revisão.** Quando uma regra impedir um contrato Android demonstrado ou uma medida mostrar custo maior do que a alternativa.

## ADR 082 — Qualidade idiomática de custo zero sobre o QGK

**Decisão do mantenedor em 18/12/2026, subordinada ao [ADR 083](#adr-083--precedência-e-integração-operacional-do-qgk).** O código do Aether deve ser difícil de usar errado, fácil de expandir e simples de manter, sem custo desnecessário em execução. O QGK continua sendo a arquitetura. Os padrões de projeto servem à implementação dele e não o substituem.

**Princípios permanentes.**

1. **Tipos que expressam invariantes.** Newtypes e value objects para identidades, digests, caminhos, descritores e unidades. `enum` para estados e resultados fechados. Typestate onde a ordem de um ciclo de vida é um contrato. Um estado inválido não deve ser representável.
2. **Custo zero primeiro.** Preferir:
   - resolução em compilação;
   - generics com trait bounds;
   - `match` estático;
   - `#[repr(transparent)]`;
   - referências diretas.

   Heap, `dyn`, locks, wrappers e cópias só entram com necessidade medida.
3. **Traits só para contratos comportamentais reais**, conforme os critérios do QGK §18. Extension traits para operações coesas sobre tipos externos. Não criar uma trait por struct.
4. **Padrões como ferramentas idiomáticas.** Factory é um construtor que valida. Strategy é um generic ou um `enum`. Adapter fica na fronteira de plataforma ou ABI. Facade é o `mod.rs`. State é typestate ou `enum`. Builder só quando a construção tem complexidade real. Não importar mecanicamente Dart, Java ou Clean Architecture.
5. **Uma regra, um lugar.** Validações, conversões, regras de identidade e autorização e sequências de domínio repetidas viram uma operação do dono. Sem registro, gerenciador ou roteador global (ADR 008).
6. **Erros tipados por dono.** Preservam causa e classificação. RAII e posse para todo recurso.
7. **Fronteiras explícitas.** Dependências acíclicas pela taxonomia do RULES. FFI e ABI documentadas.

**Aplicação.**

- Cada mudança registra o problema, o invariante, o dono, o custo de execução e memória e os testes.
- Mudanças no caminho quente exigem comparação do release antes e depois.
- [AET-157](../../tasks/157-qualidade-arquitetural.md)

**Revisão.** Quando uma medida mostrar custo da abstração no caminho quente, ou quando um princípio entrar em conflito com um contrato Android ou de ABI demonstrado.

## ADR 083 — Precedência e integração operacional do QGK

**Decisão do mantenedor em 18/12/2026.** O QGK é a arquitetura fundamental do Aether. Padrões de projeto, DRY, SOLID, value objects, traits e gerenciamento de estado ficam subordinados a ele (ADR 082). Os recursos idiomáticos do Rust servem para tornar o QGK mais explícito, verificável e difícil de violar. Ele não deve virar só documentação enquanto o código migra para uma arquitetura convencional.

**Regras permanentes.**

1. O QGK tem precedência sobre padrões arquiteturais genéricos quando houver conflito.
2. Nenhuma refatoração elimina garantias operacionais do QGK só para reduzir código.
3. Gate IN, Await, Couple, Execute, Gate OUT e Free mantêm suas distinções semânticas quando aplicáveis.
4. Gate OUT não é destruição física do recurso.
5. Disponibilidade, prontidão, inicialização, autorização e residência em memória são conceitos distintos.
6. Uma capacidade sob demanda não vira serviço permanentemente inicializado só para facilitar reúso.
7. Autoridades locais não são centralizadas só para satisfazer DRY.
8. Nenhum intermediário obrigatório entra nos caminhos frequentes.
9. Escopos, políticas de permanência, gerações e ciclos de vida independentes não são eliminados.
10. Capacidade inativa não é código morto.
11. O QGK não é substituído por Clean Architecture, Service Locator, contêiner de injeção de dependência ou outro modelo convencional.
12. Value objects, traits, typestate, ownership, lifetimes, RAII e os demais recursos expressam e protegem as invariantes do QGK.
13. Uma capacidade relevante só está arquiteturalmente concluída depois de demonstrar sua integração operacional ao QGK. A integração cobre identidade, dono e autoridade, escopo, geração, demanda, dependências, disponibilidade, prontidão, acoplamento, execução direta, permanência, retirada de consumidores, liberação física e inspeção. Funções auxiliares, value objects e operações puramente computacionais não precisam ser Gates.
14. A integração reutiliza os mecanismos concretos do QGK que já existem no Aether. Quando faltar um mecanismo, a lacuna é registrada e a implementação vai para o dono correto.
    - A ausência de um mecanismo central não é ausência de QGK.
    - A descentralização não justifica deixar os conceitos só na documentação.
    - Não se criam estruturas artificiais só para materializar a nomenclatura.
15. A observação (QGK Inspector, Aether Studio) lê o estado real do dono. Ela não cria uma segunda fonte de verdade nem custo no caminho frequente quando ninguém observa.

**Mudanças de semântica.** Uma proposta que altere a semântica fundamental do QGK é apresentada separadamente e depende de aprovação explícita do mantenedor.

**Verificação.** Antes e depois de cada refatoração relevante, testes arquiteturais e comportamentais demonstram que a aderência ao QGK foi preservada ou melhorada. [AET-157](../../tasks/157-qualidade-arquitetural.md)

**Revisão.** Só por decisão do mantenedor.

## ADR 084 — Falha fatal nos logs reprova o caso positivo

**Decisão do mantenedor em 18/12/2026.** Um caso positivo não é aprovado apenas pelo resultado funcional ou pelo código de saída esperado quando seus logs ou evidências mostram SIGABRT, falha fatal de JNI, corrupção de estado ou encerramento inesperado de uma capacidade.

**Motivo.** A bateria de estabilidade do build 52 encontrou `reset-restored` aprovado enquanto o SystemServer abortava em todas as execuções. O abort vinha de `Debug.getGpuTotalUsageKb`, que constrói um `BpfMapRO` sem o mapa BPF. O caso só passava quando o SIGTERM do supervisor chegava antes da syscall pendente. Nos 63 lotes retidos, as únicas assinaturas fatais em casos aprovados eram esse abort mascarado. [AET-156](../../tasks/156-binder-jni-canonico.md#i2b--implementação-do-build-52-1812)

**Regras.**

1. O [executor de lotes](../../tests/support/batch.py) varre os logs de erro de todas as sessões do caso aprovado (`*.stderr` e `stderr.log`, inclusive as sessões que o stdout nomeia). Uma assinatura de `FATAL` muda o resultado para FAILED com o motivo `falha fatal mascarada: <categoria>`. O log do caso recebe só o arquivo, a linha e a categoria, nunca o conteúdo.
2. As categorias iniciais são:
   - `SIGABRT` do convidado;
   - syscall pendente;
   - operação fora do perfil;
   - JNI fatal;
   - log Android de nível F;
   - exceção fatal Java;
   - sinal fatal;
   - exceção não capturada (`Exception in thread "…"`, a thread morre). Entrou no build 54, junto com a leitura das sessões LAB pelo nome relativo ([AET-168](../../tasks/168-auditoria-servicos-system-server.md)).

   Uma categoria nova entra no executor, nunca num caso isolado.
3. Um controle negativo que provoca uma dessas condições de propósito declara a categoria em `Case.expects`. Uma categoria desconhecida impede o plano de começar. Um controle negativo continua obrigado a demonstrar a recusa esperada.
4. A corrupção de estado continua verificada pelas asserções do próprio caso, como inventários, hashes e metadados. Um marcador textual só entra no executor quando tiver origem conhecida e nenhum falso positivo nos lotes retidos.
5. A estabilidade não está demonstrada enquanto houver falha fatal mascarada pelo encerramento do supervisor. Uma falha que só não aparece porque o SIGTERM chegou antes conta como falha.

**Alternativas.**

- Verificar por caso: rejeitada, porque repetiria a regra e deixaria casos sem ela.
- Só ler a saída do processo: rejeitada, porque foi exatamente o que mascarou o abort.

**Consequências.** Casos que antes passavam por corrida podem falhar até a correção da causa. A relação entre encerramento, operações assíncronas e o Gate OUT e o Free da sessão está na [AET-157](../../tasks/157-qualidade-arquitetural.md#encerramento-da-sessão-operações-assíncronas-e-gate-out-e-free-1812).

**Revisão.** Só por decisão do mantenedor.

## ADR 085 — QuickCore como autoridade fundamental do ambiente hospedado

**Decisão do mantenedor em 19/12/2026.** O QuickCore é o núcleo operacional do Aether. Ele não é uma infraestrutura auxiliar subordinada ao SystemServer do Android. O objetivo não é reimplementar o SystemServer em Rust. É identificar, preservar e implementar os contratos Android de que os aplicativos precisam, numa arquitetura própria, orientada pelo QGK e pelas capacidades do hospedeiro. O Aether não administra um aparelho Android completo. O que o hospedeiro já faz continua sob a autoridade dele, e o Aether entrega aos aplicativos as informações e operações correspondentes.

**Regras.**

1. Cada responsabilidade do SystemServer é avaliada individualmente e recebe um destino:
   - **do Aether**: o QuickCore assume a autoridade, ou uma autoridade própria de um subsistema assume;
   - **do hospedeiro**: usa os recursos nativos do macOS;
   - **sob demanda**: integra-se operacionalmente ao QGK (Gate IN no primeiro consumidor, Free sem consumidores);
   - **sem relevância no ambiente hospedado**: é omitida por um contrato de compatibilidade correto, ou seja, a resposta que um aparelho Android sem aquela capacidade daria.
2. **Um único dono por estado.** Durante a migração, cada estado tem uma só autoridade. A troca de dono de um estado acontece por operação inteira, com Gate OUT do dono anterior antes do Gate IN do novo, nunca com escrita concorrente.
3. **Referência diferencial.** O SystemServer original continua disponível como referência, em sessão separada, para comparação comportamental e investigação de compatibilidade. A coexistência é controlada: as duas implementações podem rodar de forma independente, mas nunca como autoridades do mesmo estado na mesma sessão.
4. **Destino de produção.** A arquitetura final executa os aplicativos sem depender do SystemServer original, que pode continuar no laboratório.
5. **Concebido para o Aether.** O QuickCore não reproduz a arquitetura interna do Android: a compatibilidade é externa (contratos Binder, AIDL, intents e comportamento observável pelo app), não estrutural.

**Relação com os ADRs anteriores.**

- Amplia o papel do QuickCore descrito no [QGK](../architecture/qgk.md#3-quickcore) e no ADR 017. O QuickCore deixa de ser só composição e supervisão e passa a ser a autoridade do ambiente hospedado. As capacidades especializadas continuam nas autoridades dos subsistemas, como Gates. Assim a regra "o núcleo só cresce com responsabilidade genuinamente fundamental" continua valendo para o código do `core`.
- Revisa o **destino** do ADR 077. "Serviços upstream podem permanecer implementações isoladas" passa a valer só como etapa de transição e no laboratório. A **transição** do ADR 077 continua como método: uma operação inteira por vez, referência em sessão separada, reversão em nova sessão.
- Mantém o ADR 077 contra o "coordenador genérico Rust", que só trocaria o monólito por decisões globais. Mantém o ADR 083 inteiro: precedência do QGK, autoridades locais e nenhum intermediário obrigatório no caminho frequente.

**Alternativas.**

- Manter o SystemServer como autoridade e só podar serviços: rejeitada. O Aether continuaria administrando um aparelho Android inteiro, com custo permanente medido na AET-168 (fila do `statsd`, sondagens) e decisões fora do QGK.
- Reimplementar o SystemServer em Rust com a mesma estrutura: rejeitada. Reproduz a arquitetura interna do Android e as responsabilidades do hospedeiro.
- Manter as duas implementações como autoridades paralelas: rejeitada. Duplica autoridade e estado.

**Consequências.**

- A migração é longa e incremental. A unidade de migração é a operação inteira, com prova diferencial contra a referência.
- O inventário e a medição da [AET-168](../../tasks/168-auditoria-servicos-system-server.md) e o mapa de destinos da [AET-116/125](../../tasks/evidencias/125/closure.tsv) passam a ser insumos da [AET-169](../../tasks/169-quickcore-autoridade.md).
- A [AET-119](../../tasks/119-substituicao-seletiva-componentes.md) (autoridade nativa de janelas em Rust) é o primeiro caso concreto deste destino.
- A suíte diferencial ganha o papel de comparar a produção sem SystemServer com a referência original.

**Complemento do mantenedor (19/12/2026).**

- **QuickCore mínimo.** O QuickCore coordena as autoridades distribuídas pelos subsistemas e não absorve as responsabilidades numa estrutura monolítica. Não há correspondência obrigatória de um serviço Android para um serviço Rust. Uma autoridade coerente pode atender aos contratos de vários serviços, e as responsabilidades de um serviço podem se distribuir entre autoridades que já existem. Um serviço Android desnecessário não vira um serviço Rust igualmente desnecessário.
- **Ordem de preferência para cada responsabilidade.** Ela não prevalece sobre compatibilidade, segurança ou integridade:
  1. reutilizar uma autoridade existente do Aether;
  2. usar uma capacidade nativa do hospedeiro;
  3. implementar diretamente em Rust;
  4. reutilizar código upstream isolado, como biblioteca, quando houver vantagem demonstrada de custo transitivo, licença, footprint, complexidade e desempenho. Isso responde à primeira questão aberta. Dependências extensas do SystemServer não voltam para reaproveitar uma funcionalidade pequena.
- **Três regimes reproduzíveis, selecionados de forma explícita e isolada,** com os mesmos aplicativos, fixtures, dados iniciais, configurações e otimizações compartilhadas:
  - **Híbrido:** QuickCore e SystemServer coexistem, com dono único por estado. É a arquitetura de transição e o instrumento para achar contratos ausentes e diferenças.
  - **SystemServer:** o original exerce as responsabilidades dos serviços, com a infraestrutura fundamental do Aether. É a referência funcional e de desempenho.
  - **QuickCore:** o SystemServer não é iniciado. Nenhum contrato pode recorrer em silêncio ao original. É o destino de produção.
  
  A arquitetura atual fica preservada como baseline histórica, separada dos três regimes.
- **Metodologia de execução em lote.** Complementa o ADR 077 e o ADR 075. A operação inteira continua sendo a unidade arquitetural de transferência de autoridade, mas deixa de ser a unidade de execução de baterias. Etapas:
  - A, investigação integral;
  - B, projeto completo;
  - C, implementação integral em lote, incluindo os três regimes e os instrumentos. Nela valem só `cargo check`, tipos, análise estática e testes unitários locais;
  - D, primeira validação integrada, que coleta todas as falhas sem parar a cada uma, salvo risco à segurança, à integridade ou à validade das evidências;
  - E, correções em lote por causa compartilhada;
  - F, revalidação seletiva e depois matrizes completas, com o ADR 084;
  - G, comparação de desempenho dos regimes depois da equivalência funcional.
- **Preservação.** Antes de qualquer mudança estrutural: uma baseline reproduzível e imutável do build atual (binários, bibliotecas, manifests, configurações, fixtures e evidências de desempenho) e uma auditoria das otimizações já feitas. A auditoria as classifica como reutilizável integralmente, reutilizável com adaptação, específica do SystemServer original, dispensável na arquitetura definitiva ou dependente de investigação. Nenhuma duplicação eliminada volta. A infraestrutura compartilhada não sai só porque hoje o SystemServer a usa.
- **Organização.** A implementação estrutural acontece num branch dedicado. A `main` e os builds históricos ficam preservados. A arquitetura não é publicada como estável nem integrada à `main` antes das validações. Commits coerentes por conjunto de responsabilidades não disparam matrizes completas.
- **Coordenação.** O trabalho exclusivo do SystemServer deixa de receber otimização, exceto o necessário para mantê-lo como referência funcional e para manter os testes diferenciais válidos. A multimídia (AET-153) evolui sobre a autoridade nativa definitiva.

**Questão aberta, decidida na etapa B da AET-169 (19/12/2026).**

- Como apresentar aos aplicativos os serviços cuja implementação muda de processo, preservando nomes, descritores e semântica Binder.

**Decisão.** O mantenedor aprovou a direção da [arquitetura do QuickCore](../architecture/quickcore.md) (B1, B3 e B4) depois de uma revisão externa. As correções da revisão entraram no documento.

- O serviço mantém nome, descritor AIDL e códigos r1, e é registrado no Service Manager original como `host_service` do domínio Binder da sessão.
- O Service Manager só resolve a referência. As transações vão direto ao nó da autoridade, e nem ele nem o QuickCore ficam no caminho frequente.
- UID e SID são autoritativos. Uma transação oneway não traz PID.
- Ordem oneway, reentrada, concorrência, morte e referências são critérios a provar na implementação, e não garantias presumidas do `host_service` atual.
- **Alternativas.** Uma fachada Java num processo ART enxuto é aceita **por interface**, mediante evidência de custo. Alterar os managers do app é rejeitado. Encaminhar ao SystemServer é proibido no regime QuickCore.
- **Fronteira.** O QuickCore compõe, supervisiona e conduz o ciclo de vida. A semântica de atividades, pacotes, permissões, usuários e configurações fica nas autoridades dos subsistemas (QGK §3).
- **Critério 6 do QGK.** A duplicação de PackageManager e ActivityManager se justifica por três registros:
  - o custo medido (PMS com 43% do boot por classe);
  - a autoridade duplicada de sete estados (A7);
  - o objetivo deste ADR.
- **Condição de revisão.** Um contrato cujo codificador Rust não alcance a igualdade byte a byte com custo proporcional passa à fachada Java por interface. A troca é registrada na tarefa.

**Revisão.** Só por decisão do mantenedor.

## ADR 090 — Modelo administrativo compartilhado

**Decisão de 17/12/2026.** A TUI interpretava diários, quadro e evidências dentro do próprio crate. Um segundo cliente duplicaria formatos e regras de estado. Extrair esse código para `interfaces/admin` e usá-lo na TUI e no Aether Studio. As interfaces consomem arquivos que o runtime e o executor já publicam, libproc para os PIDs publicados na sessão e comandos da CLI. Nenhuma delas recebe autoridade do QuickCore, e o runtime não depende delas.

A coleta segue o QGK. A página aberta é o consumidor, adquire suas fontes e as libera ao sair. Alterações chegam por kqueue. Um timer só existe com sessão viva, lote em andamento ou página que mede o próprio processo.

**Alternativas.** Um daemon administrativo exigiria protocolo, autenticação e ciclo de vida antes de existir consumidor que precise deles. Ler formatos em cada interface repetiria regras. Colocar o modelo na biblioteca do runtime ligaria ciclos de entrega distintos.

**Consequências.** Mudanças no formato do diário passam por um leitor só. Estados de gate são derivados de eventos e aparecem como não observados quando o provedor não publica. Encerrar sessão, desinstalar, redefinir e liberar um gate dependem de contratos novos (AET-163 a AET-166) e ficam visíveis e inativos até lá. Os números 079 a 089 permanecem livres para a campanha Pós-M06, que corre em paralelo.

**Revisão.** Reavaliar quando o runtime publicar sessões por contrato próprio (AET-164) ou houver cliente fora do checkout.

## ADR 091 — Aether Studio em Rust com GPUI

**Decisão de 17/12/2026.** O Aether Studio.app é um aplicativo macOS separado, em Rust, com GPUI 0.3.0. O design fornecido pelo mantenedor é a referência visual. GPUI desenha em Metal, aceita o layout do design sem tema próprio, redesenha por notificação e permite testar cliques e teclas sem tela. Publicado sob Apache-2.0.

**Alternativas.**

| Opção | Motivo da recusa |
| --- | --- |
| Slint | Licença livre com condições de atribuição ou GPL, e estilo próprio a contornar. |
| Iced | Tipografia, menus e integração com o macOS exigiriam mais código próprio para alcançar o design. |
| Tauri | Introduz WebView e JavaScript num aplicativo que fica aberto ao lado do runtime medido. |
| SwiftUI | Boa integração, mas o modelo em Rust precisaria de FFI e a interface não seria portável. |
| gpui-component | Traz identidade visual e dependências que o design não usa. |

**Consequências.** O crate tem Cargo.lock próprio, e suas dependências não entram no runtime. A versão exibida vem do manifesto da raiz (ADR 078). O bundle local recebe assinatura ad hoc. Developer ID, notarização e instalador ficam na AET-167. GPUI ainda muda entre versões, por isso a versão está fixada no lock. A suavização de fontes do macOS é desligada só no domínio de preferências do Studio, para respeitar o peso tipográfico do design, e um valor definido pela pessoa prevalece.

**Revisão.** Reavaliar se GPUI deixar de ser mantido, se o consumo em repouso regredir em relação à [medição da AET-161](../../tasks/161-aether-studio.md#consumo) ou ao portar para Windows.

## ADR 092 — Compatibilidade e otimização por coorte

**Decisão do mantenedor em 21/12/2026.** A partir de M06 aprovado, o [roadmap](../roadmap/roadmap.md) combina os fluxos de aplicativos, a otimização dos recursos que consomem e a publicação dos resultados. Substitui a fila única de expansão dos ADRs 072 e 076 e a precedência global de todas as otimizações. Os critérios de segurança, autorização, eficiência e preservação continuam obrigatórios. O mantenedor esclareceu em 21/12 que o Pós-M06 deixa de existir como marco. Suas 22 tarefas pertencem a [M07–M16](../roadmap/decomposicao-169.md#distribuição-da-infraestrutura). Cada tarefa tem um único marco de aceite. Descartou-se a alternativa de uma fila de infraestrutura paralela porque ela separava os custos e as provas dos aplicativos que os motivam. As medições e os critérios permanecem vinculados às tarefas. Rever o destino de uma tarefa se o consumidor ou a dependência mudar. A passagem pela main publica trabalho em desenvolvimento e não declara suporte.

**Complemento do mantenedor em 21/12/2026.** O M07 exige também [18 aplicativos distintos com Perfect no QuickCore](../roadmap/coortes-pos-m06.md#m07--instalação-e-navegação-local). A coorte orienta a seleção inicial. O aceite adicional mede a execução funcional e pode incluir pacotes de outros marcos sem antecipar o aceite dos respectivos contratos.

**Complemento do mantenedor em 22/12/2026.** A exigência passa de 18 para 14 aplicativos. Currencies fica no M11, com a rede, e Fossify Music Player no M08, com o áudio. A infraestrutura elegível do M07 vem antes da campanha dos aplicativos. Tarefas cujo aceite depende da campanha ficam abertas até ela terminar.

**Complemento do mantenedor em 22/12/2026.** O M07 passa a exigir 16 aplicativos, não 18. Currencies depende de rede para obter taxas (M11) e Fossify Music Player de sessão de mídia e áudio (M08). Cobrá-los agora prenderia o M07 a marcos posteriores. A alternativa de manter 18 com outros dois aplicativos foi descartada. Os dois continuam obrigatórios, cada um no marco que entrega a capacidade. Rever se outro aplicativo da lista depender de capacidade de marco posterior.

A alternativa anterior adiava a descoberta de operações até o fim da campanha. Cada um dos dez marcos incorpora dez [candidatos](../roadmap/coortes-pos-m06.md). Uma linha de catálogo, a presença no F-Droid ou uma instalação não demonstram compatibilidade. Usar cenários reproduzíveis, separar bloqueios de reprovações e comparar custo antes e depois nas mesmas condições. Reavaliar a distribuição quando um candidato se tornar indisponível ou uma dependência exigir outra ordem. Registrar substituições sem apagar os resultados anteriores.

A [AET-169](../../tasks/169-quickcore-autoridade.md) conserva a integração, o diferencial e o aceite dos três regimes. As [AET-172 a 181](../roadmap/decomposicao-169.md) repartem o trabalho por consumidor. Manter as fases dos ADRs 075, 084 e 085. Repetir seletivamente a falha e seus dependentes, executar a matriz acumulada no fechamento de cada lote e reservar M00 à consolidação autorizada. Nenhum marco dispensa as provas de isolamento do host. O histórico M00–M06 permanece inalterado.

## ADR 093 — Instalação local em pasta e launcher no macOS

**Decisão do mantenedor em 21/12/2026.** Instalação explícita pela CLI cria por padrão uma pasta .aet privada com o APK original e um launcher .app por pacote em ~/Applications. Complementa ADR 009 e altera o caráter opcional do launcher. O Dock acompanha a sessão, sem modificar a lista de aplicativos fixados. A autorização de execução permanece separada conforme ADR 079.

O custo de armazenar um pacote não exige iniciar Android, entregar chaves, provisionar serviços ou admitir o APK no registro. Um APK autenticado pelo SDK para API 35 apenas com v1 pode ser armazenado sem obter identidade de signatário para execução. O diagnóstico, a admissão e a validação criptográfica v2/v3 existentes permanecem estritos. Recusar integridade inválida, nomes reservados e colisões. O Mac usa um diretório de usuário e um launcher assinado localmente. A sessão ainda usa o volume privado anterior até concluir a AET-076. Rever ao integrar índice, atualização, remoção, ícones e distribuição fora do checkout.

**Complemento do mantenedor, build 101.** Após persistir a instalação, antecipar a preparação nativa elegível sem iniciar o convidado. Manter os artefatos comuns do perfil no núcleo e o estado privado novo em `.aet/runtime`. Publicar por renomeação exclusiva após autenticação. Falha recuperável mantém o pacote e permite nova tentativa na abertura. Preservar volumes legados sem migração automática, sem apagar dados em caso de inconsistência. Reavaliar custos com medições separadas de instalação, primeira abertura e reabertura. O launcher usa o ícone disponível e sinaliza carregamento até o primeiro quadro ou término, respeitando as preferências do macOS.

## ADR 094 — Tentativa de abertura por identidade da sessão

Em 21/12/2026 o mantenedor pediu tentativa de execução independente do catálogo. Complementa o ADR 093. O QuickCore pode derivar a identidade do APK instalado verificado para uma sessão. Cada consumidor que recebe o descritor confere o código. Continuam obrigatórios assinatura, perfil, isolamento e autorização por operação. Sem privilégio de fixture, inclusão permanente no catálogo ou fallback. Aceita-se o custo da conferência na abertura. Rever ao admitir rotação, splits ou múltiplos pacotes no mesmo processo. A reversão desativa a seleção externa e preserva a pasta instalada.

## ADR 095 — Configurações dos apps Android e registro de escolhas

**Decisão do mantenedor em 21/12/2026.** O Aether tem um app de configurações próprio para os apps Android, em Rust e com aparência de app do Mac, porque o Ajustes do Sistema não conhece permissões Android por app. O detalhamento abaixo é da [AET-182](../../tasks/182-configuracoes-android.md) e aguarda revisão do mantenedor.

A interface usa AppKit por `objc2`, para herdar controles, acessibilidade e temas do sistema. GPUI, egui, iced, Slint e WebView desenham controles próprios. O Studio continua em GPUI ([ADR 091](#adr-091--aether-studio-em-rust-com-gpui)).

As escolhas ficam em um registro por app, dentro do `.aet`, com um único dono em `subsystems/android/permissions`. Um arquivo central foi descartado porque deixaria concessões órfãs para uma reinstalação do mesmo nome. O app e a automação gravam pela CLI, que confere se o APK pede a permissão. A sessão QuickCore lê o registro ao abrir e concede somente o que o APK pede e o usuário permitiu. Uma sessão aberta recebe o que o usuário permitir, no aviso do app ou no Settings, e mantém até reabrir o que for negado. O registro distingue a primeira negativa (`deny-once`) da definitiva (`deny`), como o Android 15. Um registro ilegível nega tudo ao abrir. A interface diz quando a escolha vale e o que o Aether ainda não oferece.

Consequências: uma futura exportação do container precisa excluir o registro ou pedir confirmação na importação, e a atualização do APK preserva as escolhas somente com continuidade de signatário. Rever o local se o ambiente passar a ter mais de um usuário Android.

## ADR 096 — EGL e GLES do aplicativo sobre ANGLE

**Estado: aprovada pelo mantenedor em 21/12/2026.** Amplia o [ADR 058](#adr-058--consulta-do-display-egl-pelo-pré-carregamento-da-activity), que só admite consulta, para o aplicativo que cria contexto e superfície GLES. Origem na [AET-183](../../tasks/183-apps-flutter.md).

**Necessidade.** Os dois apps Flutter da coorte M07 desenham com o Impeller. Sem Vulkan ele usa GLES em um `SurfaceView`. No engine 3.50.0 o modo por software não é permitido em release. Os apps que desenham por Canvas não chamam EGL e continuam como estão.

**Decisão proposta.** Manter a `libEGL` e a `libGLESv2` originais do Android no processo do app. O driver do convidado implementa as funções EGL e GLES 2.0 e 3.0 e envia os comandos em lotes pelo canal privado que já existe. O provedor, em processo próprio e confinado, executa os comandos na ANGLE com Metal que o ADR 058 já fixou por digest. Nenhum ponteiro cruza a fronteira. Identificadores, tamanhos e contagens são validados no provedor. Cada contexto do app tem um contexto no provedor. O provedor só inicia quando o app chama EGL. No `eglSwapBuffers` o provedor devolve os pixels, o driver os grava no buffer da superfície do app e a apresentação segue o compositor atual.

**Alternativas**

| Caminho | Motivo |
| --- | --- |
| Ligar o modo por software do Flutter | Proibido em release no 3.50.0. Exigiria opções próprias do Flutter no Intent, uma regra por framework |
| gfxstream do vendor com o provedor do emulador | Reaproveita mais código, mas pede o transporte goldfish e buffers do alocador dele, que o Aether não usa. ABI interna sem versão estável |
| ANGLE dentro do processo do app | Menos cópias. Mistura bibliotecas do Mac com código convidado e amplia o perfil de confinamento do app |
| SwiftShader | Sem GPU e com JIT, a validar com W^X |
| MoltenVK para o caminho Vulkan do Impeller | Exige loader, HAL e memória externa. Fica para a [AET-035](../../tasks/035-graficos-vulkan.md) |

**Custos.** Nenhum download e nenhuma dependência nova. A ANGLE vem do emulador no SDK do usuário, licença BSD, 15 MB, e continua exigindo os mesmos digests. A cópia de um quadro de 1080 × 2400 tem 10 MB. Medir antes de otimizar com memória compartilhada.

**Riscos.** Latência da ida e volta nas consultas síncronas. Divergência de extensões, por isso só se anuncia o que está implementado. Atualização do SDK muda o digest e retira o GLES até nova revisão. Falha do provedor vira perda de contexto EGL, sem encerrar a sessão.

**Controles negativos.** Comando desconhecido, tamanho excedido, contexto alheio, objeto sem superfície e canal encerrado. App por Canvas sem processo ANGLE. Provedor morto durante um quadro. Pixels comparados ponta a ponta com uma cena conhecida.

**Critérios.** Primeiro quadro correto, fechamento sem processo restante, p50, p95 e p99 do toque ao quadro e do `eglSwapBuffers`, memória do provedor.

**Complemento de 22/12/2026.** Ligar os programas do Impeller leva de 7 a 20 s, por isso o binário de cada programa ligado fica guardado por instalação em `<store>/graphics-programs`. Um arquivo danificado é ignorado e o programa é ligado de novo. A reabertura leva de 22 a 28 ms. A ANGLE no Metal troca o armazenamento de uma textura quando os níveis de mipmap mudam, e o provedor reanexa a textura aos framebuffers. O contexto GLES 2 continua GLES 2, inclusive na leitura do quadro.

**Complemento de 22/12/2026, build 117.** O driver oferece também GLES 1.1, com contexto ES 1.1 da ANGLE, e configurações sem alfa (RGBX 8888 e RGB 565), que a ANGLE no Metal não tem. As três desenham em RGBA 8888. Sem alfa, o quadro chega opaco à janela, e a 565 tem 8 bits por cor. A escolha de configuração passou do provedor para o driver.

**Revisão.** Rever quando houver memória gráfica compartilhada entre provedor e compositor, Vulkan, vários processos GLES por app ou distribuição da ANGLE pelo Aether.

## ADR 097 — Armazenamento compartilhado em pasta do Aether

**Estado: proposta em 22/12/2026, aguarda revisão do mantenedor.** Origem na [AET-188](../../tasks/188-armazenamento-compartilhado.md).

**Necessidade.** Markor, Gallery e File Manager trabalham em `/storage/emulated/0`. O Android dá esse espaço a todos os apps do usuário, e o Aether guarda cada app em um `.aet` separado.

**Decisão proposta.** Uma pasta só do Aether, `~/Library/Application Support/Aether/Storage/0`, é o armazenamento compartilhado de todos os apps. Cada app alcança as próprias pastas em `Android/`. O resto exige "Todos os arquivos", concedido no Aether Settings. O sandbox do Mac aplica a mesma regra ao processo do app.

| Alternativa | Motivo |
| --- | --- |
| `media/0` dentro de cada `.aet` | Isola os apps entre si. Um arquivo salvo por um não aparece no outro |
| Documentos, Imagens e Downloads do Mac | Um app Android com o acesso leria os arquivos pessoais do usuário. Pode voltar como escolha por pasta |
| Só o seletor de arquivos do Mac | Já existe e continua. Não atende apps que percorrem pastas por caminho |

**Consequências.** Os arquivos sobrevivem à desinstalação do app, como no Android. A concessão vale com o app aberto, pelo [ADR 102](#adr-102--acesso-a-todos-os-arquivos-com-o-app-aberto). O usuário leva arquivos à pasta pelo Finder.

**Revisão.** Rever com vários usuários Android, provedor de mídia ou pastas do Mac escolhidas pelo usuário. Esta última foi pedida pelo mantenedor em 23/12/2026 e está na [AET-198](../../tasks/198-pastas-do-mac.md).

## ADR 098 — Consultas de apps no SQLite do macOS

**Estado: proposta em 23/12/2026, aguarda revisão do mantenedor.** Origem na [AET-193](../../tasks/193-provedor-de-midia.md).

**Necessidade.** No `MediaStore`, o app escreve a condição e a ordem em SQL. O Android entrega esse texto ao SQLite.

**Decisão proposta.** O Aether monta uma tabela em memória com os arquivos que o app pode ver e executa a consulta na `libsqlite3` do macOS. Um autorizador só deixa passar leitura dessa tabela e funções. `ATTACH`, escrita e extensões são recusados, e há limite de passos e de tamanho da resposta. Linhas que o app não pode ver nunca entram na tabela.

| Alternativa | Motivo |
| --- | --- |
| Interpretar o SQL em Rust | Uma parte do SQLite reescrita, com diferenças difíceis de ver |
| Rodar o `MediaProvider` do Android | Mais um processo ART, com módulo Mainline, FUSE e banco próprio |
| Reconhecer só as consultas dos apps testados | Solução por app, proibida no projeto |

**Consequências.** Texto vindo do app chega a um analisador C no processo da autoridade. O autorizador e os limites reduzem o risco, mas não isolam uma falha de memória do SQLite.

**Revisão.** Rever se surgir falha explorável no SQLite do sistema, se outro provedor precisar de escrita, ou se a consulta puder ir para um processo confinado.

## ADR 099 — Renderizador original em vez do Canvas por software

**Estado: proposta em 23/12/2026, aguarda revisão do mantenedor.** Origem na [AET-194](../../tasks/194-renderizador-original.md). Amplia o [ADR 096](#adr-096--egl-e-gles-do-aplicativo-sobre-angle) para todos os apps.

**Necessidade.** `TextureView`, `PixelCopy` da janela e sombras só existem com o renderizador acelerado. O Aether o desligava porque não havia GLES. Desde o ADR 096 há.

**Decisão proposta.** Deixar o HWUI original desenhar as janelas, pela ANGLE com Metal que os apps Flutter já usam. O manifesto do app decide a aceleração, como no Android.

| Alternativa | Motivo |
| --- | --- |
| Manter o software e aceitar os limites | GIF, lupa e sombras continuariam diferentes do Android, em qualquer app |
| Ligar só para os apps que precisam | Lista por app, proibida no projeto |
| HWUI sobre Vulkan e MoltenVK | Fica para a [AET-035](../../tasks/035-graficos-vulkan.md) |

**Consequências.** O toque chega à tela mais cedo. A abertura fica de 150 a 260 ms mais lenta e o repouso ganha cerca de 25 MiB. Todo app visual passa a ter um processo ANGLE, e a falha dele vira perda de contexto EGL.

**Revisão.** Rever se a regressão dos apps aprovados mostrar perda, ou quando houver buffer compartilhado entre a ANGLE e o compositor, que dispensa a cópia de cada quadro.

## ADR 100 — Tamanho da janela na configuração da Activity

**Estado: proposta em 23/12/2026, aguarda revisão do mantenedor.** Origem na [AET-172](../../tasks/172-navegacao-local.md). Revisa o [ADR 074](#adr-074--redimensionamento-da-janela-e-cota-gráfica-por-concessão), que preservava a Activity em todo redimensionamento.

**Necessidade.** O app só recebia o novo layout. Quem escolhe recursos ou carrega imagens em `onConfigurationChanged` ou `onCreate` continuava com o tamanho antigo. No Fossify Gallery, a foto saía do lugar com a janela baixa ou em tela cheia. No Android de referência, a mesma tela é recriada quando o tamanho muda.

**Decisão proposta.** Tratar a janela do Mac como uma tarefa flutuante do Android 15 r1:

- Quando o quadro com o novo tamanho está na tela e fica 200 ms sem mudar, o compositor avisa o dono da Activity.
- A Activity recebe a configuração daquele tamanho. O processo e o display continuam com a do display inteiro.
- As mudanças passam pelos limites que a própria Activity informa em `reportSizeConfigurations`, como em `SizeConfigurationBuckets.filterDiff`.
- Se o que sobra está em `configChanges`, a Activity recebe `onConfigurationChanged`. Se não, é recriada com o estado salvo.
- A Activity que volta ao topo recebe o tamanho atual antes de continuar.

| Alternativa | Motivo |
| --- | --- |
| Mudar o display inteiro | Afetaria processo, diálogos e outras janelas, e não é o que uma janela flutuante faz |
| Nunca recriar, só avisar | Recursos por tamanho continuariam errados em quem não declara a mudança |
| Avisar a cada passo do arrasto | Recriaria a tela várias vezes por gesto |

**Consequências.** Redimensionar pode recriar a tela, e o app precisa salvar o estado, como no Android. A espera soma 200 ms depois do último tamanho.

**Revisão.** Rever com mais de um display, com várias tarefas visíveis ou se a espera atrapalhar o uso.

## ADR 101 — Abrir um arquivo do convidado num programa do Mac

**Estado: proposta em 23/12/2026, aguarda revisão do mantenedor.** Origem na [AET-172](../../tasks/172-navegacao-local.md#abrir-um-arquivo-num-programa-do-mac--23122026).

**Necessidade.** No Android, tocar numa foto ou num PDF abre outro app. Aqui os apps ainda não enxergam uns aos outros, e o toque não fazia nada.

**Decisão proposta.** O pedido vai para o Mac, com estes limites:

- Só `ACTION_VIEW` de um arquivo que o próprio app pode ler, logo depois de um clique ou tecla do usuário.
- Só conteúdo que se mostra: imagem, áudio, vídeo, PDF e texto simples. HTML, SVG, scripts e executáveis são recusados. A sessão confere o tipo, e a janela confere a extensão.
- O programa do Mac recebe uma cópia somente leitura numa pasta da sessão, nunca o caminho do volume.
- "Open with" mostra os programas do Mac que abrem aquele tipo.

| Alternativa | Motivo |
| --- | --- |
| Continuar sem abrir | Metade das ações de um gerenciador de arquivos ficaria sem efeito |
| Entregar o arquivo original | Um programa do Mac poderia alterar os dados do convidado |
| Aceitar qualquer tipo | Um app poderia fazer o Mac executar código |

**Consequências.** Editar a cópia no Mac não altera o arquivo do app.

**Revisão.** Rever quando um app do Aether puder abrir outro, que passa a vir primeiro.

## ADR 102 — Acesso a todos os arquivos com o app aberto

**Estado: proposta em 23/12/2026, aguarda revisão do mantenedor.** Origem na [AET-188](../../tasks/188-armazenamento-compartilhado.md). Muda uma consequência do [ADR 097](#adr-097--armazenamento-compartilhado-em-pasta-do-aether).

**Necessidade.** No Android, o acesso concedido vale para o app que já está aberto. No Aether o sandbox do Mac era fixado na partida, e o app voltava dos ajustes sem acesso.

**Decisão proposta.** O perfil do app que pede o acesso prevê a pasta compartilhada com uma extensão de sandbox de classe própria. A regra sozinha não abre nada. Quando a escolha gravada muda para permitir, a autoridade emite o token do macOS para essa pasta e o entrega ao processo por um canal privado, antes de responder ao app. Retirar o acesso continua valendo na próxima abertura.

| Alternativa | Motivo |
| --- | --- |
| Reabrir o app | O usuário perde o que estava fazendo |
| Abrir a pasta no perfil e negar só no convidado | Deixa de haver a segunda barreira no Mac |
| Passar cada arquivo por descritor | Um pedido ao Core por abertura, listagem e troca de nome |

**Consequências.** `sandbox_extension_issue_file` e `sandbox_extension_consume` não são API pública. O mesmo vale para a linguagem do perfil ([ADR 079](#adr-079--confinamento-do-worker-hospedado-antes-de-apks-de-terceiros)). As pastas privadas de outros apps são negadas depois da regra e continuam fechadas. Testado: sem token, token alterado, token de outra pasta e tentativa de emissão pelo próprio app.

**Revisão.** Rever se uma versão do macOS recusar a extensão. Nesse caso o acesso volta a valer na abertura seguinte, sem enganar o app.

## ADR 103 — Base de execução embutida no instalador

**Estado: proposta em 23/12/2026, aguarda revisão do mantenedor.** Origem na [AET-184](../../tasks/184-instalador-publico.md).

**Necessidade.** O runtime usa artefatos Android e ferramentas do SDK que só existem na máquina de desenvolvimento. O pacote precisa abrir apps sem eles.

**Decisão proposta.** O build de distribuição (`bundled-runtime`) lê a base em `Contents/Resources/Runtime`, ao lado da CLI, e guarda as sessões na pasta do usuário. A base é um arquivo fixado por digest, restaurado pelo empacotador. O caminho não pode ser trocado por variável de ambiente. O build de desenvolvimento não muda.

| Alternativa | Motivo |
| --- | --- |
| Baixar a base na primeira abertura | Exige rede, hospedagem e outra verificação no Mac do usuário |
| Pedir o Android SDK | O usuário instalaria gigabytes para abrir um app |

**Consequências.** O DMG tem cerca de 528 MB. Um arquivo novo lido pelo runtime precisa entrar na base, e a falta só aparece ao abrir um app pelo pacote. A distribuição pública depende da conferência de licença por insumo.

**Revisão.** Rever se algum insumo não puder ser redistribuído ou se a atualização completa pesar demais.

## ADR 104 — Provedor dos serviços Google

**Estado: aprovada pelo mantenedor em 23/12/2026.** Origem na [AET-187](../../tasks/187-ecossistema-google.md), com fontes no [levantamento](../research/ecossistema-google.md).

**Escolha do mantenedor.** O provedor é o microG, na versão mais recente, integrado ao pacote completo do Aether. A Play Store só acompanha o pacote se a distribuição for permitida. Sem autorização do Google, vai só o microG, que é livre. O modelo do GrapheneOS, com os componentes originais sem privilégio, fica para o futuro.

**Exceção de assinatura.** Muitos apps só aceitam o microG se o sistema informar a assinatura do Google no lugar da dele. O pedido da campanha proibia falsificar assinatura. O mantenedor abriu uma exceção, com estes limites:

- É uma opção do Aether Settings, com equivalente na CLI, desligada por padrão.
- Antes de ligar, um aviso grande explica o que muda, os riscos e por que não recomendamos.
- Vale só para o microG oficial, conferido pela assinatura verdadeira dele. Nenhum outro app pode pedir.
- Muda apenas a assinatura que os apps leem. A instalação, a atualização e as permissões por assinatura usam sempre a verdadeira.
- Não altera certificação do aparelho nem veredito do Play Integrity. App que os exige pode continuar recusando.

O texto do aviso precisa dizer que um app passa a confiar no microG como se fosse o Google, que dados e contas entregues a ele não passam pelo Google Play Services original, que alguns serviços podem recusar ou limitar a conta e que a opção pode ser desligada a qualquer momento.

**Necessidade.** Apps que usam o Google Play Services falam com um app separado e conferem a assinatura dele.

**Proposta anterior, não adotada.** Aceitar os componentes originais do Google como provedor opcional, trazidos pelo usuário, verificados e executados como apps comuns, sem privilégio. Implementar em Rust apenas contratos do próprio Android. O Aether não distribui componentes do Google e não altera assinatura, identidade nem veredito de integridade.

| Alternativa | Motivo |
| --- | --- |
| microG, escolhido | Livre e distribuível. Exige informar aos apps a assinatura do Google, com a exceção acima |
| Reescrever o Play Services em Rust | Teria o mesmo problema de assinatura e a maior manutenção |
| Não oferecer provedor | Continua sendo o padrão. Apps que exigem o Google seguem incompatíveis |

**Consequências.** Depende de serviços entre apps ([AET-200](../../tasks/200-servicos-entre-apps.md)). A memória no Mac de 8 GB precisa ser medida. Apps que exigem aparelho certificado continuam incompatíveis.

**Revisão.** Rever se os termos do Google impedirem esse uso, se a memória inviabilizar ou se o mantenedor mudar o limite sobre assinatura.

**Emenda aprovada pelo mantenedor em 24/12/2026.** A exceção de assinatura e a admissão de instalação do ADR 104 passam a incluir exclusivamente o **microG Companion oficial** (`com.android.vending`, signatário oficial `9bd06727e62796c0130eb6dab39b73157451582cbd138e86c468acc395d14165`, `scheme=v2`), preservando integralmente: desligado por padrão, consentimento explícito com aviso obrigatório, recusa de qualquer outro `com.android.*` ou signatário divergente, uso exclusivo da assinatura real em instalação/atualização/`CHECK_SIGNATURES`/permissões por assinatura, e não alteração de certificação ou Play Integrity. O `GsfProxy.apk` (`v0.1.0`, `targetSdk=23`, somente v1) permanece recusado para preservar a exigência v2/v3.

**Emenda aprovada pelo mantenedor em 27/12/2026: Play Store original no laboratório.** A build de laboratório (`counter-audit`) admite o `com.android.vending` assinado pelo certificado verdadeiro do Google (`f0fd6c5b…60db83`). A build dos usuários continua recusando, com teste nas duas. A loja não recebe privilégio, permissão especial nem assinatura informada diferente da real. Assinatura com rotação, outro signatário e outro nome `com.android.*` continuam recusados. Nada muda em certificação ou Play Integrity: se a loja exigir, o resultado é incompatível. Revisar depois da prova, ou antes de levar a loja a uma build de usuário.

**Emenda decidida pelo mantenedor em 28/12/2026: Play Store original na build pública.** O que funciona no laboratório tem de funcionar fora dele. A build pública admite o `com.android.vending` do Google com a mesma regra do laboratório: só pelo certificado verdadeiro, sem privilégio e sem assinatura informada diferente da real. O Aether **não distribui** nenhum componente do Google. Quem quiser traz o próprio arquivo e instala pelo Aether Installer. DMG, repositório e releases continuam sem esses arquivos. Nada muda em certificação ou Play Integrity.

**Visibilidade do provedor, decidida na implementação em 27/12/2026.** No Android 15 r1, um app do sistema com `android:forceQueryable` é visto por todos (`AppsFilterImpl`). O microG se declara assim, mas aqui é um app instalado, e o Google Drive respondia que os serviços do Google faltavam. Com a opção deste ADR ligada, o microG oficial, conferido pela assinatura verdadeira, vale como o do sistema nessa regra. Desligada, com outro signatário ou em outro app, a declaração não vale nada. Consequência: qualquer app instalado passa a saber que o microG existe e pode chamar o que ele oferece. Alternativa descartada: exigir `<queries>`, que os apps não trazem porque no Android não precisam.

## ADR 105 — Serviço entre apps por ponte entre sessões

**Estado: aprovada pelo mantenedor em 23/12/2026.** Origem na [AET-200](../../tasks/200-servicos-entre-apps.md).

**Necessidade.** Cada app aberto é um processo do Aether com o próprio domínio Binder, volume e confinamento. Um serviço usado por dois apps precisa atravessar sessões. Todos os apps têm hoje o UID 10009 (`FixturePrincipal::VisualProbe`), o que no Android significa ser o mesmo app.

**Decisão proposta.** O provedor roda numa sessão própria, sem janela, com seu volume e confinamento. Uma ponte em Rust liga as duas sessões e traduz os objetos Binder de cada mensagem. Cada lado vê o outro com um UID de apresentação próprio, estável e diferente do seu. Nenhum app recebe o canal, o caminho ou o volume do outro.

| Alternativa | Motivo |
| --- | --- |
| Os dois apps no mesmo domínio Binder | Dois consumidores são dois processos do Aether, e o provedor não pode pertencer a um deles |
| Um daemon com todos os apps | Processo permanente, e a falha dele derruba todos |
| Trocar o UID dos apps instalados | Exige migrar os volumes existentes e não resolve a travessia |

**Consequências.** A ponte precisa cobrir referências, morte, arquivos e chamadas aninhadas, com limite por consumidor. O UID de apresentação aparece em `getCallingUid` e nas consultas de pacote. Um app que troque o próprio UID por mensagem continua mandando 10009, e o caso precisa de prova.

**Revisão.** Rever se um provedor real depender do UID enviado na mensagem ou se o custo da ponte passar do orçamento de latência.

## ADR 106 — Rede dos apps por conexões entregues pelo supervisor

**Estado: antecipação ao M07.5 aprovada pelo mantenedor em 24/12/2026. Desenho em prova.** Origem na [AET-204](../../tasks/204-rede-dos-apps.md).

**Necessidade.** Todo processo de app nega a rede no perfil do macOS ([ADR 079](#adr-079--confinamento-do-worker-hospedado-antes-de-apks-de-terceiros)). Sem conexão, a maior parte dos apps do M07.5 não chega a Perfect.

**Decisão.** O processo do app continua sem rede. Ao conectar, ele pede ao supervisor por um canal privado. O supervisor confere o destino, abre o soquete no macOS e entrega o descritor daquela conexão. O canal só existe para app com `INTERNET`. A resolução de nomes também fica no supervisor, com o protocolo do `dnsproxyd`.

**Prova da premissa, 24/12/2026, macOS 27.** Um processo com `(deny default)` envia e recebe pelo soquete recebido já conectado. Conectar de novo, enviar a outro destino, abrir outro soquete e associar porta devolvem `EPERM`.

| Alternativa | Motivo |
| --- | --- |
| Liberar `network-outbound` no perfil do app | O código nativo do app alcançaria os serviços locais do Mac sem passar pelo Aether |
| Copiar os dados pelo supervisor | Custo por byte, sem ganho de isolamento sobre o soquete conectado |
| Pilha TCP/IP própria | Exige privilégio ou tradução completa de rede |

**Consequências.** Endereços do próprio Mac são recusados como porta fechada, porque a sessão não tem serviços neles. A rede local continua alcançável, como num aparelho no mesmo Wi-Fi. As raízes de confiança são as do macOS, em `/etc/ssl/cert.pem`, porque a lista do AOSP só pode ser redistribuída com exceção. As duas listas não são idênticas. Uma raiz que o usuário acrescentou ao Mac não entra. Escutar conexões fica fora deste recorte.

**Revisão.** Rever se o macOS deixar de aceitar o soquete recebido, se um controle negativo passar ou quando um app precisar escutar.

## ADR 107 — Instalação de aplicativos por terceiros com consentimento no Aether Installer

**Estado: aprovada em 24/12/2026.** Origem na [AET-205](../../tasks/205-instalacao-por-terceiros.md).

**Necessidade.** Lojas e gerenciadores de arquivos Android (Uptodown, F-Droid e similares) precisam instalar e atualizar APKs pelos contratos oficiais do Android (`REQUEST_INSTALL_PACKAGES`, `canRequestPackageInstalls`, `ACTION_MANAGE_UNKNOWN_APP_SOURCES`, `PackageInstaller`, `ACTION_INSTALL_PACKAGE` / `ACTION_VIEW`). Hoje `canRequestPackageInstalls()` devolve sempre falso, o op `66` sempre devolve `MODE_DEFAULT`, e não existe ponte do `PackageInstaller` para o instalador oficial do Aether.

**Decisão.** Toda instalação originada de um app Android passa pelo **pipeline oficial do Aether** (`core/app/activity`) e pela interface nativa **Aether Installer**, produzindo um container `.aet` completo com `.app`, ícone, integração com Finder/Spotlight/Dock e gerenciamento no Aether Settings.

- `REQUEST_INSTALL_PACKAGES` é modelado como acesso especial por aplicativo (**"Instalar apps desconhecidos"** / **"Permitir desta fonte"** no Aether Settings e equivalente na CLI), desligado por padrão. Nunca é concedido em `checkPermission` e nunca autoriza instalações silenciosas irrestritas.
- **Primeira instalação** sempre exige consentimento explícito do usuário no Aether Installer (`STATUS_PENDING_USER_ACTION`). Desde a `0.23.66+224` o aviso leva a `Intent` da pergunta, como no r1, e o app a abre. Sem clique recente a janela confirma antes de abrir o Aether Installer.
- **Atualização automática** (`UPDATE_PACKAGES_WITHOUT_USER_ACTION` + `USER_ACTION_NOT_REQUIRED`) só é elegível conforme as regras do Android 15: fonte autorizada pelo usuário, pacote já instalado com o mesmo instalador / `updateOwnerPackageName`, mesma assinatura e integridade verificada.
- A procedência (`initiating`, `installing`, `originating`, `updateOwner`, `packageSource`) é persistida na instalação e exposta via `getInstallerPackageName` / `getInstallSourceInfo`.
- O processo do app nunca escreve diretamente em `Applications/` nem cria `.app` por conta própria; o supervisor valida o APK/split APKs e os `content://` grants antes de encaminhar ao instalador.

| Alternativa | Motivo |
| --- | --- |
| Permitir que o app instale sem consentimento após liberar a fonte | Viola a semântica do Android e enfraquece a segurança do host |
| Criar fluxo separado ou específico para o Uptodown | Duplica lógica de instalação e contraria compatibilidade por contrato |
| Manter `canRequestPackageInstalls` sempre falso | Impede o funcionamento de lojas de terceiros e gerenciadores |

**Consequências.** A implementação é incremental em três fases na AET-205: (1) acesso especial, AppOps 66, `canRequestPackageInstalls`, `ACTION_MANAGE_UNKNOWN_APP_SOURCES` e UI no Settings; (2) `PackageInstaller` / `Session` / `SessionParams`, `ACTION_INSTALL_PACKAGE`/`ACTION_VIEW`, `FileProvider`/URIs e split APKs; (3) procedência persistida, atualizações elegíveis e integração completa com `.app`.

**Revisão.** Rever se alguma regra do Android 15/16 sobre `updateOwnerPackageName` ou `USER_ACTION_NOT_REQUIRED` exigir ajuste após teste diferencial com o dispositivo de referência.

## ADR 108 — Janela interativa com escala fixa

24/12/2026 · [AET-197](../../tasks/197-janela-que-cresce.md) · Em prova no M07.5.

O Core consulta as telas ativas uma vez antes do vínculo interativo. O maior comprimento em pontos de cada eixo informa a escala inicial. O compositor reserva coordenadas até 4096×4096, sem alocar essa superfície na abertura. O tamanho de abertura continua em 300×667 pontos quando há espaço. Sem telas detectáveis usar a referência 1920×1280. Não persistir dimensões no Settings. O apresentador observa as trocas de tela e de configuração, inclusive a conexão posterior. Em sessões iniciadas a 2×, ao migrar para uma tela lógica maior que 2048 pontos por eixo o pedido passa a 1×. O bit 15 da largura, reservado no canal privado, informa a mudança ao compositor. O quadro confirmado determina a configuração da Activity e a volta desfaz a redução. Sessões iniciadas a 1× mantêm a amostragem.

O ajuste por proporção ampliava o conteúdo e o teto fixo de 800 pontos deixava margens. Preservar a razão entre dp e pontos em toda a sessão. Até 2048 pontos por eixo usar 2 px/pt a 240 dpi. Acima, usar 1 px/pt a 120 dpi para manter o quadro dentro do transporte GL (4096 pixels por eixo, 64 MiB por transferência). O segundo perfil sacrifica resolução em Retina. O zoom global de 100, 125, 150 ou 200 por cento multiplica a densidade antes do vínculo. CLI e Settings usam a mesma preferência privada. A escolha vale a partir da próxima abertura. O arraste ancora o quadro no alto à esquerda e preenche a área em espera com uma cor da borda. O conteúdo novo ainda depende do próximo quadro. Os painéis mantêm 16 MiB. A concessão gráfica, o Binder e a recepção ashmem seguem o mesmo limite do alocador. Sem alterações na autorização, nos descritores, na contagem de créditos ou no perfil headless. Rever a escala após medir uso real, nitidez e suporte do transporte a superfícies maiores.

## ADR 109 — Separação entre admissão de APK e compatibilidade de ELF 4 KiB sob W^X

**Estado: aprovada em 24/12/2026.** Origem na [AET-061](../../tasks/061-compatibilidade-4k.md) (antecipada oficialmente para o M07.5) e [AET-187](../../tasks/187-ecossistema-google.md).

**Necessidade.** Aplicativos Android reais (como microG GmsCore v0.3.19.252432 e ES File Explorer 4.4.2.2.1) empacotam bibliotecas `.so` `arm64-v8a` compiladas com alinhamento de 4 KiB (`p_align = 0x1000`). Hoje o Aether acopla a inspeção estática de ELF à admissão inteira do APK (`admission_check.rs` e `inspection.rs::native_code_images`): uma única `.so` opcional de 4 KiB impede a instalação e abertura do aplicativo mesmo quando o fluxo executado nunca chama `dlopen` nela. Além disso, a investigação do Bionic upstream (`bionic/linker/linker_phdr.cpp`, modo de compatibilidade de 16 KiB do Android 15/16) e a inspeção dos cabeçalhos `PT_LOAD` e `PT_GNU_RELRO` mostraram que 5/5 `.so` 4 KiB do microG e 2/2 `.so` 4 KiB do ES File Explorer possuem layout compatível com W^X em páginas de 16 KiB (`PT_GNU_RELRO` separa completamente o fim de `R-X` do início da região gravável mutável pós-RELRO).

**Decisão.**
1. **Separar admissão de APK da compatibilidade de carregamento de `.so`.** `aether doctor`, `aether probe` e `aether call` (baseline M00) preservam integralmente a recusa estrita a ELFs de 4 KiB (`libaether_fixture_4k.so` permanece saída `3`). Na admissão de APKs (`admission_check.rs`), uma `.so` de 4 KiB gera aviso de compatibilidade em vez de bloqueio automático da abertura; em `native_code_images`, bibliotecas com desalinhamento de 4 KiB são omitidas do catálogo executável de 16 KiB em vez de abortar a sessão, mantendo recusa estrita para ELF corrompido, `RWX` ou `ShadowCallStack`.
2. **Adotar classificação estrutural e carga compatível de ELF 4 KiB sob W^X estrito (sem `RWX`).** Um ELF64 AArch64 `ET_DYN` de 4 KiB (`p_align == 0x1000`, `p_offset % 4096 == p_vaddr % 4096`, sem `PT_LOAD` `RWX`, sem `ShadowCallStack`, segmentos ordenados e disjuntos em páginas de 4 KiB) é classificado como executável sob W^X em host de 16 KiB **se e somente se** nenhuma página física de 16 KiB contiver simultaneamente bytes executáveis (`PF_X`) e bytes graváveis mutáveis pós-relocação (`PF_W` fora de `PT_GNU_RELRO`).
3. **Ordem de mapeamento W^X em 3 fases no loader de compatibilidade (`parse_compat_4k`):** (i) reserva contígua alinhada a 16 KiB (múltiplo de 4 KiB, preservando exatidão de `ADRP` ARM64) mapeada `RW-` e preenchida nos `vaddr` exatos de 4 KiB; (ii) aplicação de todas as relocações `RELA` (`RELATIVE`/`ABS64`); (iii) transição unidirecional por página de 16 KiB para `R-X` (páginas que tocam `PF_X`, incluindo eventual prefixo `RELRO` já relocado), `R--` (somente leitura/`RELRO` puro) e `RW-` (exclusivamente páginas pós-`RELRO`). ELFs de 4 KiB em que `PF_X` e `PF_W` mutável compartilham a mesma página de 16 KiB continuam estritamente recusados.

| Alternativa | Motivo |
| --- | --- |
| Mapear páginas mistas como `RWX` | Viola W^X e o modelo de segurança do Aether e do Apple Silicon |
| Bloquear o APK inteiro por qualquer `.so` 4 KiB | Impede abrir apps Java/Kotlin cujas `.so` 4 KiB são opcionais e nunca carregadas |
| Tratar apenas microG por nome de pacote | Viola compatibilidade por contrato e não resolve ES File Explorer nem demais apps |
| Encerrar AET-061 só adiando o erro até `dlopen` | Insuficiente para apps que realmente precisem executar `.so` 4 KiB compatíveis |

**Consequências.** A baseline M00 permanece intacta. APKs com `.so` 4 KiB opcionais abrem imediatamente sob W^X, o `aether doctor` distingue layouts 4 KiB compatíveis via `RELRO` de conflitos reais W^X, e o loader Rust prova em fixture própria (NDK r28c, `-z max-page-size=4096 -z relro -z now`) a execução efetiva de ELF 4 KiB com verificação `mach_vm_region` sem `RWX`.

**Integração, 27/12/2026.** O `linker64` convidado carrega essas bibliotecas por uma cópia realinhada na projeção da sessão, e a página que junta código e `RELRO` só executa depois de selada e conferida. [AET-236](../../tasks/evidencias/236/README.md). A comparação com o Android de referência ainda falta.

**Revisão.** Rever quando a integração do modo compatível 16 KiB com o `linker64` convidado e a reescrita de instruções de thread/SVC for validada diferencialmente.

## ADR 110 — Processos globais declarados vinculados ao manifesto assinado e ao UID da sessão

**Estado: aprovada em 24/12/2026.** Origem na [AET-187](../../tasks/187-ecossistema-google.md) e [AET-200](../../tasks/200-servicos-entre-apps.md).

**Necessidade.** Aplicativos Android reais (como o microG GmsCore com `com.google.android.gms.unstable`) declaram `android:process` sem prefixo `:` (nome global qualificado). Hoje o Aether recusa qualquer processo sem `:` em `catalog.rs`, `admission_check.rs` e `domain.rs` (`font_binding`).

**Decisão.** Admitir processos globais declarados conforme os contratos do Android 15 (`FrameworkParsingPackageUtils.validateName` e `ComponentParseUtils.buildProcessName`), preservando estritamente identidade, UID, permissões e isolamento:
- `android:sharedUserId` continua estritamente recusado; dois aplicativos distintos nunca compartilham UID, sessão ou processo.
- Nomes de processos globais devem ser identificadores qualificados válidos (com `.`) e nunca podem usar namespaces reservados da plataforma (`system`, `android`, `android.*`, `com.android`, `com.android.*`, `dev.aether`, `dev.aether.*`, exceto quando iguais ao próprio pacote admitido).
- **Critério de confiança:** o conjunto exato de processos permitidos de um app é extraído do `AndroidManifest.xml` assinado no momento do vínculo criptográfico da sessão (`AdmittedApp::bind_session` / `PackageAuthority`) e conferido tanto em `companions.rs::ensure_process` quanto em `domain.rs::font_binding`. Nunca se usa apenas o prefixo do nome do pacote como autorização.
- Todo processo secundário (privado ou global) nasce com o mesmo UID, permissões, volume de dados e domínio isolado da sessão do aplicativo declarante.

| Alternativa | Motivo |
| --- | --- |
| Aceitar qualquer nome com prefixo `<package>.` | Usa prefixo de string como critério de confiança e aceita processos não declarados |
| Liberar `sharedUserId` junto com processos globais | Rompe o isolamento de UID/sessão por aplicativo sem contrato validado |
| Manter recusa total a processos globais | Bloqueia apps reais como microG GmsCore mesmo sem qualquer compartilhamento entre apps |

**Consequências.** Processos globais declarados no manifesto assinado funcionam com isolamento idêntico aos processos privados `:nome`, enquanto nomes não declarados (mesmo com prefixo do pacote), nomes reservados de plataforma e `sharedUserId` permanecem bloqueados e cobertos por controles negativos.

**Revisão.** Rever somente se uma futura capacidade exigir `sharedUserId` ou processos compartilhados entre pacotes distintos com mesma assinatura.

## ADR 111 — QGK para dados, buffers, streaming ZIP e metadados verificados

**Estado: aprovada em 25/12/2026.** Origem na [AET-206](../../tasks/206-recuperacao-desempenho.md) sobre `0.22.16+155` → `0.22.18+157`.

**Necessidade.** O perfilamento dinâmico com `alloc-profile` em `0.22.17+156` (`run-20261225-002332.HoMtzWeC`) mostrou que, mesmo após a eliminação de JVMs repetidas (`apksig-v1`) e da retenção em `system_profile`, a CLI ainda alocava de `73 MiB` (Counter) a **`2358,7 MiB`** (microG) por lançamento devido a:
- Descompressão integral de DEX e bibliotecas não-ARM64 em `Vec<u8>` com dobramento (`finish_grow`) em `ZipArchive::read`.
- Leitura, inspeção (`doctor` / `package::inspect`) e SHA-256 repetidos até `3–4×` sobre o mesmo APK (`Environment::implied`, `selection`, `verify_admitted`, `resolve_locked`, `signing_info`).
- Releitura integral de `framework-res.apk` (`34,1 MiB`) e dos 13 APKs da imagem (`110,3 MiB`) apenas para extrair `AndroidManifest.xml` e nomes de `<library>`.
- Crescimento exponencial em `settings_provider` (`8 MiB`, 11×).

**Decisão.** Estender os princípios do QGK (Gate In, uso sob demanda, passe único autorizado, retenção mínima e falha fechada) aos dados, buffers e caches da CLI:
- **Streaming em buffer fixo de 64 KiB** (`Crc32`/`Adler32` incrementais, `sha256_stream_hex`, `ZipArchive::read_stream`, `DexStream`) para verificações de hash, CRC, Adler-32, DEX e bibliotecas nativas que não são mapeadas (`abi != "arm64-v8a"`).
- **Leitura parcial delimitada** (`ZipArchive::peek` e `ZipArchive::apk_sig_block_from_file`, limite 1 MiB) para `AndroidManifest.xml`, `resources.arsc` e `APK Sig Block 42`.
- **Pré-alocação exata** em `ZipArchive::read`, `platform_apk` e `settings_provider`, eliminando dobramentos em `Malloc Large`.
- **Passe único com propagação verificada** (`has_selection` sem leitura em `Environment::implied`, `selection_with_data` → `resolve_locked_with_preverified` com verificação em streaming de `runtime/<stem>.apk`, reuso do `Inventory` e `signing_info_with_digest`).
- **Caches estritamente vinculados à identidade**: `apksig-v1` privado (`0700/0600`, `O_NOFOLLOW`, chave `APKSIG` + SHA-256 + `KIND=verified|storage-v1`, fora do sandbox do app, nunca promove `storage-v1`); `OnceLock` de processo apenas para metadados compactos (`platform_manifest`, nomes de bibliotecas `< 1 KiB`), descartando bytes brutos imediatamente.

| Alternativa | Motivo |
| --- | --- |
| Cachear APKs brutos ou `Inventory` inteiro em disco sem verificação | Aumenta retenção física e superfície de adulteração; não elimina o custo da 1ª leitura fria |
| Desligar re-verificação de `runtime/<stem>.apk` assumindo que `container/package/base.apk` é idêntico | Quebra a fronteira de verificação sobre o arquivo efetivamente executado (pode ter sido substituído) |
| Aceitar `2,36 GiB` de alocações transitórias por abertura | Aumenta pressão de memória, `swap` e latência de `prep` no Mac M3 de 8 GB |

**Consequências.** Medições reais `0.22.17+156` → `0.22.18+157` (`run-20261225-005031.I7X5FYH9`, 7/7 apps `rc=0/0`, `drop=0/0`, `Warning`): total de alocações Rust da CLI caiu de **-54,2% a -89,9%** (`microG`: `2358,7 → 238,4 MiB`; `VLC`: `1277,5 → 229,5 MiB`; `Uptodown`: `817,5 → 308,2 MiB`; `Files`: `487,5 → 113,3 MiB`; `Notes`: `152,1 → 44,5 MiB`; `Math`: `100,4 → 41,3 MiB`; `Counter`: `73,2 → 33,6 MiB`). `T0→T8` caiu em todos os 7 apps (`microG`: `13192 → 10934 ms`, `VLC`: `6223 → 5232 ms`, `Uptodown`: `4126 → 3680 ms`, `Notes`: `3048 → 2241 ms`, `Math`: `3069 → 2303 ms`, `Counter`: `2295 → 2081 ms`). Processos residentes permanecem 8 em apps visuais (9 no microG) e seguem documentados na AET-206 para futura avaliação de Gate OUT (`check-policy`, `vold`) e redução de `angle_display`.

**Revisão.** Rever se novos formatos (split APKs ou ZIP64) exigirem streaming de leitura para `lib/arm64-v8a/*.so` ou mapeamento `mmap` somente leitura com validação de página.

## ADR 112 — Aether Natural CLI determinística sobre a CLI tradicional e o Core compartilhado

**Estado: aprovada em 25/12/2026.** Origem na [AET-207](../../tasks/207-natural-cli.md) (`0.23.0+158`).

**Necessidade.** A CLI tradicional baseada em flags oferece precisão para scripts e automação, mas tem descoberta e legibilidade difíceis para novos usuários, além de comandos úteis (`microg`, `accounts`) ocultos do `--help` e ausência de integração direta do novo profiler (`tools/profile/`) e de autocomplete contextual.

**Decisão.** Adicionar uma gramática determinística em inglês sob `src/interfaces/cli/natural/`, coexistindo 100% com a sintaxe tradicional:
- **Zero IA, zero LLM, zero NLP externo, zero `eval`/shell e zero acesso à rede.** O parser traduz cláusulas naturais diretamente para o `argv` canônico da CLI tradicional, garantindo por construção a mesma validação, contratos do Core e códigos de saída sem duplicar regra de negócio.
- **Pass-through intacto:** comandos tradicionais não passam pelo tradutor natural (`is_natural` retorna `false`), preservando compatibilidade integral de flags, saídas e scripts.
- **Fonte única de vocabulário (`vocabulary.rs`):** alimenta parser, validação, ajuda contextual (`help <tópico>`), sugestões por distância Damerau-Levenshtein (nunca auto-executadas), `aether explain` (livre de efeitos colaterais) e o autocomplete contextual (`completion zsh|bash|fish`, `install|uninstall|status`, `__complete`).
- **Segurança preservada:** nenhuma cláusula natural implica `--yes` em operações destrutivas (`install`, `uninstall`, `reset`, `env reset`); termos ambíguos de permissão (`storage`, `storage access`) são recusados com alternativas explícitas; o aviso do ADR 104 permanece obrigatório (`with accepted warning` / `--accept-warning`).
- **Benchmark e Profiler separados:** `--bench` permanece sem instrumentação pesada; `--profile` / `aether profile` acionam `tools/profile/collect.py` e `build_report.py` com rótulos explícitos `EXACT`, `SAMPLED`, `ESTIMATED` e `STATIC`.

| Alternativa | Motivo |
| --- | --- |
| Usar LLM/NLP probabilístico para interpretar comandos | Imprevisível, lento, pesado em RAM no M3 de 8 GB e incompatível com automação determinística |
| Duplicar handlers do Core para a sintaxe natural | Cria divergência de validação, segurança e códigos de saída |
| Auto-instalar completion durante build ou execução comum | Altera arquivos pessoais do usuário sem consentimento explícito |

**Consequências.** Novos usuários e scripts legíveis operam toda a CLI (`run`, `open`, `stop`, `benchmark`, `profile`, `show`, `allow`, `deny`, `reset`, `set`, `install`, `check`, `verify`, `uninstall`, `inspect`, `diagnose`, `resolve`, `remove`, `test`, `call`, `probe`, `activity`, `microg`, `accounts`, `dashboard`) com autocomplete contextual e `explain` sem efeitos colaterais. Versão elevada para `0.23.0+158` (MINOR conforme ADR 078).

**Revisão.** Rever se novos comandos exigirem cláusulas adicionais ou se o profiler passar a suportar alvos arbitrários fora de `tools/profile/collect.py::APP_MAP`.

## ADR 113 — Zephyr: subsistema gráfico dinâmico em migração incremental

**Estado: aprovada pelo mantenedor em 26/12/2026, com o Zephyr como motor gráfico próprio.** Proposta em 25/12/2026. Origem na [AET-208](../../tasks/208-zephyr-auditoria-baseline.md) (`Z00`) até a [AET-219](../../tasks/219-zephyr-benchmarks.md) (`Z11`). Complementa [ADR 081](#adr-081--precedência-do-qgk-em-relação-à-infraestrutura-do-aether), [ADR 096](#adr-096--egl-e-gles-do-aplicativo-sobre-angle), [ADR 099](#adr-099--renderizador-original-em-vez-do-canvas-por-software), [ADR 108](#adr-108--janela-interativa-com-escala-fixa) e [ADR 111](#adr-111--qgk-para-dados-buffers-streaming-zip-e-metadados-verificados).

**Necessidade.** Após as reduções de heap da CLI na `AET-206` (`0.23.24+182`), o processo `aether (CLI)` no Uptodown caiu para **`11,03 MiB`** de `phys_footprint` em repouso (`11,09 MiB` pico), enquanto a pilha gráfica passou a concentrar **`130,86 MiB`** em repouso (`38,1%` dos `343,13 MiB` totais) e **`256,66 MiB`** de pico (`angle_display`: `87,31 MiB` repouso / `178,72 MiB` pico; `aether-window`: `41,64 MiB` repouso / `76,03 MiB` pico; `graphics-allocator`: `1,91 MiB`). Além disso, a auditoria estática da `Z00` confirmou readback síncrono GPU→CPU em `OP_SWAP` (`glReadPixels` + flip por 3× `memcpy`/linha + socket `REPLY_LIMIT` de `64 MiB + 4 B`), `EGL_KHR_fence_sync` síncrono (`glFinish`), evicção tudo-ou-nada do cache de programas (`32 MiB`, limpa tudo em `> 24 MiB`), varredura/composição em CPU no `SurfaceFlinger`, `framebufferOnly = false` no `CAMetalLayer`, shader compute `present_rgbx` sobre `MTLBuffer` e cadência lógica fixa de `60 Hz` (`16_666_667 ns`).

**Revisão aprovada em 26/12/2026.** O Zephyr passa a ser um **motor gráfico próprio**, escrito principalmente em Rust, direto sobre Metal e integrado ao QGK. Ele substitui aos poucos, na parte da GPU, o HWUI, o Skia, a ANGLE e os demais intermediários sob controle do Aether. Eles viram referência de estudo e de comparação. [Plano completo](../architecture/zephyr-motor-proprio.md).

- **Motivo.** A ordem anterior acelerava peças que o motor próprio vai substituir.
- **Regra.** Nenhuma otimização por dentro de HWUI, Skia ou ANGLE sem mostrar que o motor próprio a aproveita. Vale o [método gráfico](../engineering/metodo-grafico.md).
- **Integração por tecnologia (orientação do mantenedor em 26/12/2026).** O Zephyr procura o ponto mais alto de integração em cada tecnologia, com o APK intacto e adaptadores sobre o mesmo núcleo. Cada limite precisa ser demonstrado. GLES e Vulkan são o caminho de compatibilidade. [Estudo](../research/zephyr-por-tecnologia.md), [AET-223](../../tasks/223-zephyr-flutter.md) e [AET-224](../../tasks/224-zephyr-integracao-por-tecnologia.md).
- **Sistema mínimo.** macOS 26. Metal 4 e KosmicKrisp entram na comparação desde o início.
- **Limites declarados.** Nenhum código de APK é alterado, em disco ou na memória. A formatação de texto do Android e os tipos do Skia usados pelo Java continuam.
- **Andamento junto com o M07.5 (decisão do mantenedor em 26/12/2026).** O Zephyr não paralisa mais o marco. As duas frentes avançam juntas, e o Zephyr sai em versões pequenas, a começar pelo 0.1 ([AET-225](../../tasks/225-zephyr-0-1.md)). A ordem das etapas abaixo não muda.
- **Alternativas recusadas.** HWUI e Skia sobre Metal, por aprofundar a dependência. MoltenVK como base, porque a Khronos deixou de mantê-lo.

**Decisão.** Evoluir o subsistema gráfico **Zephyr** como trilha arquitetural própria e paralela ao `M07.5`, por migração incremental, mensurável e reversível — **nunca** por reescrita completa de uma só vez.

1. **Fronteiras de responsabilidade alinhadas ao `RULES.md`.**
   - `src/core/contracts/graphics/` (a partir da `Z01`): contratos mínimos que separam produtores e consumidores (`GraphicsCapabilities`, `GraphicsSession`, `PresentationTarget`, `ResourceBudget`, etc.), evitando `Box<dyn Trait>`, locks e alocações no caminho quente de renderização (preferindo despacho estático, enums ou tabelas pré-resolvidas).
   - `src/core/app/graphics/` (a partir da `Z01`): supervisão de sessão gráfica, política global de memória e pressão (Core/QGK), decisões de início/suspensão/retomada e seleção A/B de apresentador/backend.
   - `src/subsystems/zephyr/` (a partir da `Z01`): módulos criados **apenas** quando houver código real (sem arquivos vazios ou abstrações especulativas): memória/buffers/texturas, cache/compilação de shaders, compositor, frame scheduler, despacho dinâmico e frontends futuros (GLES/Vulkan).
   - `src/subsystems/android/display/`: contratos Android (`SurfaceFlinger`, `WindowManager`, `DisplayManager`, `VSync`, `WindowSession`).
   - `src/platforms/macos/`: primitivas nativas do macOS (AppKit, Metal, `IOSurface`, `CAMetalLayer`, `CADisplayLink`).
2. **Ordem de execução aprovada em 26/12/2026.** Substitui a ordem de 25/12/2026. `Z00`, `Z01` e `Z02` estão concluídas, e o que já foi entregue na `Z04` e na `Z06` continua valendo.

   | Etapa | Entrega | Tarefa |
   | --- | --- | --- |
   | 0 | Medir: laboratório no Aether, bancada e Metal puro | [AET-219](../../tasks/219-zephyr-benchmarks.md), [AET-220](../../tasks/220-graphics-lab.md) |
   | 1 | Núcleo Metal em Rust | [AET-221](../../tasks/221-zephyr-nucleo-metal.md) |
   | 2 | Compositor na GPU e áreas alteradas | [AET-213](../../tasks/213-zephyr-compositor.md) |
   | 3 | Janela em Rust, lado a lado com a Swift | [AET-211](../../tasks/211-zephyr-apresentador-rust.md) |
   | 4 | Ritmo e sincronização | [AET-214](../../tasks/214-zephyr-frame-scheduler.md), [AET-212](../../tasks/212-zephyr-memoria-zero-copy.md) |
   | 5 | Motor 2D | [AET-222](../../tasks/222-zephyr-motor-2d.md) |
   | 6 | GLES próprio, no lugar da ANGLE | [AET-216](../../tasks/216-zephyr-frontend-gles.md) |
   | 7 | Interface do Android no motor próprio | [AET-215](../../tasks/215-zephyr-hwui-shaders.md) |
   | 8 | Vulkan | [AET-217](../../tasks/217-zephyr-vulkan.md) |
   | 9 | Remoção de Swift, ANGLE e Skia da GPU, um por vez | ADR própria e aprovação do mantenedor |

3. **Ciclo de vida QGK.** Cada componente gráfico (dispositivo Metal, contextos, ANGLE, EGL/GLES, Vulkan, compilador de shaders, compositor, decodificação de vídeo, diagnóstico, texturas e apresentação) adota os estados `Dormant`, `Initializing`, `Active`, `Idle`, `Suspended` e `Released`, integrados à pressão de memória (`Warning`/`Critical`) sem destruir recursos ainda em uso pela GPU.
4. **Coexistência A/B e critérios de remoção.**
   - O apresentador Swift (`src/platforms/macos/android_window.swift`) e o apresentador Rust (`Z03`) coexistem selecionáveis por flag/configuração até comprovar paridade funcional completa (janela, Dock, teclado/mouse/gestos, clipboard, resize, fullscreen, troca de monitor, HiDPI, escala, permissões, Aether Settings, encerramento e estabilidade).
   - A `ANGLE` (`essentials/graphics/angle_display`) só pode ser removida após `Z08` comprovar equivalência visual, estabilidade e vantagem mensurável de latência e memória nos aplicativos de referência, sem regressão em `M00` nem nos apps já classificados como `Perfect`.
5. **Regras inegociáveis.** Proibido tratamento específico por nome de pacote, enfraquecimento de sandbox/`W^X`/isolamento, remoção de verificações de integridade ou substituição de testes gráficos reais por testes unitários isolados.

| Alternativa | Motivo |
| --- | --- |
| Reescrever apresentador Swift e ANGLE de uma só vez | Alto risco de regressão nos 15 apps `Perfect`, sem isolamento de causas em benchmarks |
| Manter `glReadPixels` + socket `64 MiB` + `angle_display` pbuffer permanentemente | Mantém stall síncrono GPU→CPU e `87–179 MiB` de footprint por app visual |
| Rodar ANGLE ou código gráfico do host dentro do processo convidado | Mistura bibliotecas do host com código convidado e viola o confinamento do `ADR 096` |
| Criar toda a árvore `src/subsystems/zephyr/` vazia desde a `Z00` | Gera abstrações especulativas e viola `RULES.md` e `AGENTS.md` |

**Consequências.** A `Z00` produz linha de base comparável e verificável sem alterar o runtime. Cada estágio `Z01–Z10` exige medição antes/depois pela `Z11` (`AET-219`), plano de reversão independente e registro explícito de ganhos em `phys_footprint`, `T0→T8`, `frame_time p50/p95/p99` e cópias eliminadas.

**Revisão.** Rever ao fim da etapa 0, se as medidas mudarem a ordem, se a `libhwui` não puder ser compilada, ao atingir paridade do apresentador Rust (`Z03`) e antes de decidir pela remoção de `Swift` ou `ANGLE`.

## ADR 114 — WebView sobre o WebKit do macOS

- **Estado.** Aprovada a construção pelo mantenedor em 27/12/2026, no laboratório. Tarefa: [AET-226](../../tasks/226-webview-nativa.md).
- **Contexto.** Apps criam uma `WebView` sem alternativa, e hoje o processo termina. O login do microG é um deles. O Android separa a classe `WebView` do motor: `WebViewFactory` carrega um pacote provedor, e o motor pode ser outro.

**Decisão.** O Aether oferece um provedor próprio, e a página roda no WebKit do macOS.

1. O provedor é um pacote instalado como os outros, conferido por SHA-256 fixado no código. Sem ele, a sessão não anuncia `android.software.webview` e nada muda.
2. As classes do provedor não têm motor. Traduzem os contratos do Android 15 r1 em mensagens para a sessão, que confere tipo, tamanho e a permissão `INTERNET`.
3. O `WKWebView` vive na janela do app. O WebKit fica numa biblioteca à parte, `aether-web.dylib`, que a janela só abre no primeiro uso. O conteúdo roda nos processos isolados do próprio WebKit. O app não recebe porta, descritor nem memória deles.
4. O teclado vai do macOS à página: o que se digita nela não passa pelo app nem pela sessão. Clique e rolagem passam antes pelo app, desde 28/12/2026. A página só os recebe depois que a `WebView` os aceita, como no Android.
5. Os dados são descartáveis nesta versão.
6. A página não alcança o próprio Mac: `localhost`, `127.0.0.0/8`, `0.0.0.0/8` e `::1`, em qualquer escrita, são recusados. No Android esses endereços são do aparelho, e aqui dariam ao app os serviços locais do usuário. A regra de conteúdo do WebKit não basta, porque na navegação ele conecta antes de consultá-la. Por isso o endereço é conferido também antes. Um nome público que resolve para o Mac ainda depende só do WebKit.
7. Método não atendido responde com erro claro. Nenhum tratamento por nome de pacote.

| Alternativa | Motivo |
| --- | --- |
| Abrir no navegador padrão | O cookie do login fica no navegador, e a ponte com o app não existe |
| WebView do Android em Chromium | 208 MB, distribuição do Google e renderizadores em serviços isolados que a sessão ainda não oferece. Fica como reserva |
| Processo separado só para a página | Sobreposição de janelas de processos diferentes, com foco e movimento frágeis. O WebKit já isola o conteúdo |
| Copiar imagens da página para o app desenhar | Latência e memória por quadro, e o texto digitado passaria pelo app |

**Consequências.** Desde 28/12/2026 a página fica **atrás** da imagem do app, que é transparente só na área da `WebView`, como uma `SurfaceView`. Barra, menu, painel e diálogo do app aparecem por cima, com transparência. Antes ela ficava na frente, e qualquer desenho do app sobre a página sumia. O alfa da imagem só vale depois que a janela abre a biblioteca web. Nos outros apps ela segue opaca. O motor não é o Chromium: detalhes de CSS, cookies de terceiros e agente podem diferir. A janela em Rust da [AET-211](../../tasks/211-zephyr-apresentador-rust.md) precisará da mesma parte.

**Revisão.** Rever se um app exigir desenho da página em `Canvas`, se o login for recusado pelo motor, ou ao guardar dados por app.

## ADR 115 — Importação de distribuições GApps

- **Estado.** Aprovada pelo mantenedor em 27/12/2026, com os ajustes dele já no texto. Origem: [levantamento](../research/distribuicoes-gapps.md). Tarefas: AET-227 a AET-236.
- **Contexto.** O usuário precisa trazer os componentes do Google sem celular, ADB ou extração manual. O Open GApps remonta parte dos APKs e apaga a assinatura v2/v3. No Android isso passa porque a partição de sistema já é verificada. O Aether não tem essa partição.

**Decisão.**

1. O Aether importa o ZIP trazido pelo usuário, pela CLI e pelo Settings, sobre o mesmo Core. Não distribui, embute nem espelha componentes do Google.
2. O ZIP é dado. Nenhum script ou binário dele é executado.
3. A exigência de assinatura v2/v3 não muda. A v1 de um APK remontado só identifica qual original procurar.
4. O original pode ser baixado com consentimento, mostrando origem e tamanho. Entra só se pacote, versão, SHA-256 e signatário coincidirem e a assinatura moderna passar.
5. Componente de sistema não ganha privilégio. Listas de permissões privilegiadas, permissões iniciais e APIs ocultas são ignoradas e relatadas.
6. O usuário escolhe os componentes. O Aether soma as dependências de cada um e mostra o resultado. A seleção entra inteira ou não entra, e não exige o resto do ZIP. Reverter restaura código e dados juntos.
7. O provedor é um por ambiente: microG ou Play Services original. O microG é o padrão **provisório**. O definitivo depende da [matriz entre Vanilla, microG e original](../research/comparativo-provedores-google.md).
8. `sharedUserId` e rotação de assinatura seguem as regras do Android 15 r1, de forma genérica: grupo por nome e certificado, capacidades da linhagem conferidas e nenhuma exceção por nome de pacote. Vêm com decisão de isolamento própria antes do código ([AET-235](../../tasks/235-identidade-compartilhada.md)).
9. Certificação, Play Integrity e identidade do aparelho nunca são falsificadas.
10. O GrapheneOS é referência de comportamento e arquitetura. A camada dele não é portada. Um mecanismo equivalente pode entrar sobre os contratos do Aether, se a medição mostrar que não piora os outros apps.
11. Permissão recusada continua recusada. Não há resposta neutra geral: cada operação devolve o que o contrato prevê para quem não tem acesso.
12. O provedor roda em ARM64 nativo, inicia só quando pedido, por evento, e não fica residente. App que não usa o Google não pode piorar por ele estar instalado.
13. Instalar, atualizar, remover, diagnosticar e gerenciar contas fica completo no Aether Settings e na CLI, sobre o mesmo Core.
14. Componentes proprietários ficam fora do DMG, do GitHub e das releases, com verificação automática que reprova a publicação.
15. O MindTheGapps para Android 15 é a primeira distribuição prática. O Open GApps fica como prova do caso de APK remontado.

**Mudanças no [ADR 104](#adr-104--provedor-dos-serviços-google).** Instalar componente do Google com rotação de assinatura válida, começando pelo laboratório. A Play Store original em build de usuário foi decidida em 28/12/2026, na emenda do ADR 104. O caminho para o usuário é importar o próprio ZIP no Aether Installer.

| Alternativa | Motivo |
| --- | --- |
| Aceitar os APKs remontados como parte do sistema | Sem partição verificada, qualquer ZIP adulterado passaria |
| Aceitar só a v1 | Perde a proteção do arquivo inteiro e contraria o que o próprio APK declara |
| Assinar de novo com chave do Aether | Falsifica a origem e quebra atualização e contas |
| Extrair da imagem do SDK | Drive e Gmail têm chave de teste. Termos limitam o uso ao desenvolvimento |
| Portar a camada do GrapheneOS | Parte dela só existe porque ele roda sobre um Android completo. Traria listas por app e método |
| Aceitar só APKs avulsos | Já existe. Não atende ao pedido |

**Consequências.** Parte de um ZIP remontado será excluída, com motivo por peça. O download de originais depende de um servidor de terceiros parado desde 2022. Os termos do Google continuam em aberto e pedem leitura jurídica antes de oferecer ao público.

**Revisão.** Os três originais passaram na verificação em 27/12/2026. Rever se o Play Services não funcionar sem privilégio, se a memória inviabilizar ou se os termos impedirem o uso.

## ADR 116 — Exame do conteúdo do APK uma vez por arquivo e por regra

- **Estado.** Decidida em 27/12/2026, dentro do pedido do mantenedor de eliminar as reinspeções com artefatos imutáveis verificados. Complementa os ADRs [094](#adr-094--tentativa-de-abertura-por-identidade-da-sessão) e 111. Tarefa: [AET-234](../../tasks/234-provedor-sob-demanda.md).
- **Contexto.** Abrir um app descompactava todos os DEX e bibliotecas do APK no núcleo, no `installd` e em cada processo. No microG eram quatro vezes, 5,4 s de CPU em 11,4 s. O exame completo só decide se o app pode ser instalado.

**Decisão.**

1. O exame completo acontece na instalação, ou na primeira abertura depois que as regras mudam.
2. Fica guardado só o veredito, por SHA-256 do APK e identidade das regras, no diretório privado das assinaturas. Nenhum metadado do app é guardado ou reaproveitado.
3. A identidade das regras é calculada na compilação sobre o código que examina. Outra versão do Aether com regras diferentes examina de novo.
4. Toda abertura continua a calcular o SHA-256, conferir a assinatura, ler o manifesto e aplicar as regras de manifesto e de assinatura.
5. Cada consumidor que recebe o descritor continua a ler, conferir o SHA-256 e tirar a identidade sozinho. Lê o manifesto e o índice, sem descompactar o código.
6. O código que roda continua conferido no uso, por `admit_package_code` e pelo ART.

| Alternativa | Motivo |
| --- | --- |
| Guardar o inventário em disco | Já recusada no ADR 111: metadado alterado mudaria a decisão |
| Passar o inventário do núcleo aos processos | O consumidor passaria a confiar em quem o iniciou |
| Manter um processo aquecido | Esconde o custo e ocupa memória |

**Consequências.** Quem puder escrever no diretório privado do usuário pode forjar o veredito e pular o exame de conteúdo na abertura. Essa pessoa já pode trocar o próprio Aether. Assinatura, manifesto e mapeamento do código continuam conferidos.

**Revisão.** Rever se o exame passar a decidir algo que a abertura não confere.

## ADR 117 — Papel de loja dado pelo usuário

- **Estado.** Aprovada pelo mantenedor em 28/12/2026 para o laboratório e, no mesmo dia, estendida à build pública. Complementa os ADRs [104](#adr-104--provedor-dos-serviços-google) e [107](#adr-107--instalação-de-aplicativos-por-terceiros-com-consentimento-no-aether-installer). Tarefa: [AET-238](../../tasks/238-papel-de-loja.md).
- **Contexto.** Uma loja feita para vir de fábrica declara `INSTALL_PACKAGES`, que o Android só dá a app do sistema. No Aether todo app é comum, e por isso ela não consegue nem pedir uma instalação. A emenda de 27/12/2026 ao ADR 104 dizia que a Play Store não recebe permissão especial. Esta decisão muda só esse ponto, e só quando o usuário escolhe.

**Decisão.**

1. O papel é um acesso especial por app, desligado por padrão. Só pode ser dado a quem declara `INSTALL_PACKAGES`. O usuário dá e retira pela CLI. Não há regra por nome de pacote.
2. O papel permite pedir instalação pela mesma sessão do ADR 107, e consultar pacotes com `MATCH_ANY_USER`, dentro do único usuário que existe e do que o app já podia ver.
3. A primeira instalação sempre passa pela confirmação no Aether Installer. Não existe instalação silenciosa pelo papel.
4. `checkPermission` continua a negar `INSTALL_PACKAGES`, `INTERACT_ACROSS_USERS` e as outras permissões de sistema. O papel não finge que a permissão foi concedida.
5. Não dá acesso a configurações do sistema, a contas não liberadas, a dados de outros apps nem a permissões iniciais dos apps instalados.
6. O papel existe também na build pública, desde a decisão do mantenedor de 28/12/2026. Fica no Aether Settings, em "App Stores", e na CLI. Continua desligado até o usuário escolher.
7. Um ajuste global ou seguro com nome que o Android não conhece fica guardado só para a loja, até o fim da sessão. Os nomes do Android continuam recusados.
8. A loja vê o tamanho do código dos outros apps, e não o dos dados deles.
9. Ela não recebe "aguardando o usuário", só o resultado, como quem tem `INSTALL_PACKAGES` no Android.

| Alternativa | Motivo |
| --- | --- |
| Tratar a loja como app do sistema | Daria dezenas de poderes de uma vez, com acesso a todas as contas |
| Exceção por nome de pacote | Contraria a regra do projeto e não atende outras lojas |
| Responder que a permissão foi concedida | O app contaria com poderes que não tem, e a falha apareceria longe da causa |

**Consequências.** Uma loja que confira a permissão antes de agir pode continuar sem instalar. Nesse caso o limite fica registrado.

**Revisão.** Rever se a loja exigir a permissão concedida.

## ADR 118 — Trabalhos agendados rodam com o app aberto

- **Estado.** Decidida em 28/12/2026, dentro do contrato do Android e da autorização de instalar apps pela loja no laboratório. Tarefa: [AET-239](../../tasks/239-trabalhos-agendados.md).
- **Contexto.** O `JobScheduler` recusava todo trabalho, para nenhum app contar com algo que não aconteceria. Só que o WorkManager e as lojas baixam por ele, e o download não começava nem com o app na tela.

**Decisão.**

1. O trabalho agendado roda enquanto a janela do app está aberta, quando prazo, rede e carga permitem, como no Android 15 r1.
2. Ele termina com a sessão. É o que o Android faz no "Forçar parada", e o WorkManager agenda de novo na abertura seguinte.
3. Nada acorda o Mac nem abre app fechado. Sessão de fundo, sem janela, continua a recusar.
4. O que não dá para cumprir recebe `RESULT_FAILURE`: gatilho por conteúdo, trabalho pedido pelo usuário, fila de `JobWorkItem` e dado com arquivo ou objeto.
5. Não há processo residente nem consulta periódica. A sessão acorda no próximo prazo ou quando a rede muda.

**Consequências.** Um app aberto pode gastar CPU e rede com trabalhos que antes eram recusados. Medir abertura e consumo dos apps já Perfect.

**Revisão.** Rever quando existir execução com o app fechado.

## ADR 119 — App entregue em vários APKs

- **Estado.** Decidida em 28/12/2026, dentro do contrato do Android 15 r1 e da autorização de instalar apps pela loja no laboratório. Tarefa: [AET-205](../../tasks/205-instalacao-por-terceiros.md).
- **Contexto.** A Play Store entrega a maioria dos apps como um APK base e outros com o código nativo, os recursos de densidade e os idiomas. O Aether conferia o conjunto e recusava a instalação.

**Decisão.**

1. O conjunto inteiro é a identidade do app. Cada APK precisa ter o mesmo pacote, a mesma versão e o mesmo signatário do base, e um nome de split próprio e válido.
2. O recibo da pasta `.aet` guarda nome e SHA-256 de cada APK (schema 1.4). Cada abertura confere hash, assinatura e manifesto de todos, como já faz com o base.
3. Os APKs ficam intactos em `split_<nome>.apk`, ao lado de `base.apk`, como no Android. O Aether não junta nem reassina arquivos.
4. O código nativo de qualquer APK do conjunto segue as regras do base: só roda o que foi lido do ELF admitido.
5. O app recebe `splitNames`, `splitSourceDirs` e `splitRevisionCodes` do conjunto conferido.
6. Um base que exige splits só instala com os tipos que ele pede (`INSTALL_FAILED_MISSING_SPLIT` no r1).
7. O instalador e a CLI recebem a pasta que contém os APKs. A confirmação vale para o conjunto mostrado.

**Recusado por enquanto, com motivo.** Split que declara componentes, `isolatedSplits` e módulo entregue depois da instalação.

**Alternativas recusadas.**

| Alternativa | Motivo |
| --- | --- |
| Juntar tudo em um APK | Perde a assinatura original, e o app deixaria de ser o que a loja entregou |
| Guardar só o base e extrair as bibliotecas | Recursos e idiomas sumiriam, e a origem do código não seria conferida na abertura |

**Consequências.** Um app com vários APKs lê e confere mais arquivos ao abrir. App de um APK só não faz trabalho a mais.

**Revisão.** Rever quando um app escolhido exigir um dos casos recusados.

## ADR 120 — Atualização troca o código e mantém os dados

- **Estado.** Decidida em 28/12/2026, dentro do contrato do Android 15 r1. Tarefa: [AET-205](../../tasks/205-instalacao-por-terceiros.md).
- **Contexto.** `aether install --update` trocava o APK do container e avançava a geração. O volume de dados continuava com o código e o registro da versão anterior, e o app atualizado não abria mais ("os dados guardados não pertencem a este APK").

**Decisão.** A primeira preparação depois da atualização segue a ordem do Android:

1. O código novo é escrito em um diretório próprio de `/data/app`, ao lado do antigo.
2. `packages.xml` passa a nomear o código novo em uma única troca verificada. UID, domínio, data da primeira instalação e estado parado continuam. Mudam versão, SDK alvo, caminho e data da atualização.
3. O código antigo e o conteúdo de `code_cache` são apagados.

O volume só aceita a troca com assinatura compatível, conferida de novo no APK antigo guardado, e com versão igual ou maior. Se algo parar no meio, o registro diz qual diretório vale, e a abertura seguinte apaga o outro. Sem um diretório que o registro nomeie, nada é apagado.

**Alternativas recusadas.** Recriar o volume perde os dados do usuário. Trocar só o arquivo do APK no mesmo caminho deixa um intervalo em que registro e código não combinam.

**Consequências.** A atualização custa uma leitura do APK antigo e duas conferências de assinatura, uma única vez. Aberturas comuns leem mais um registro curto. `MY_PACKAGE_REPLACED` ainda não é entregue.

**Revisão.** Rever ao entregar esse aviso ou ao aceitar atualização com o app aberto.

## ADR 121 — Cópia fiel de código já admitido pode executar

- **Estado.** Decidida em 28/12/2026, dentro da regra de W^X. Tarefa: [AET-190](../../tasks/190-servicos-pedidos-por-apps.md#pedidos-do-saber-02369227).
- **Contexto.** O Aether nega `PROT_EXEC` em memória anônima. O Android de referência aceita. A máquina virtual do Dart copia uma página do próprio código para criar pontos de entrada de callbacks nativos e pede para executá-la. Com a recusa, o app aborta. Versões novas do Dart remapeiam o arquivo quando há recusa, as antigas não.

**Decisão.** `mprotect(PROT_READ | PROT_EXEC)` sobre memória anônima do convidado só passa quando, ao mesmo tempo:

1. O conteúdo repete, byte a byte e desde o início da página, código que está executando neste processo e veio de um arquivo admitido.
2. O arquivo admitido tem os mesmos bytes. Trechos que o carregador adaptou ficam de fora, porque só funcionam no lugar original.
3. O resto da faixa é zero.

A página nova substitui a antiga de uma vez, como na [ADR 109](#adr-109--separação-entre-admissão-de-apk-e-compatibilidade-de-elf-4-kib-sob-wx). Ela nunca é gravável e executável, e não volta a ser gravável. Qualquer outro caso continua em `EACCES`.

**Por que não enfraquece.** Todo byte executável continua vindo de um arquivo verificado. Só o endereço muda.

**Alternativas recusadas.** Aceitar qualquer código anônimo abriria o processo a código não conferido. Tratar o Dart pelo nome fere a regra de compatibilidade por contrato.

**Consequências.** App com compilador próprio (JIT) continua sem suporte. Uma recusa percorre as páginas de código do processo, com custo não medido.

**Revisão.** Rever ao decidir o suporte a JIT.

## ADR 122 — Autoridade por operação e serviços concretos do Core

**Aprovada para implementação em 28/12/2026.** [AET-241](../../tasks/241-reconstrucao-core.md), [grafo proposto](../research/reconstrucao/plano.md) e [plano do Core](../research/reconstrucao/plano_core.md). As decisões de seleção e retirada estão distribuídas entre composição, domínio e adaptadores. Um segundo uso do mesmo caminho pode observar outra geração.

Extrair configuração limitada, supervisão com posse de filho e coleta sob demanda com consumidores explícitos. Manter composição em app, classificação e critérios puros no domínio, estado mutável no seu proprietário e erros junto à operação. Vincular a seleção à geração e à reserva. Reutilizar os fatos estáveis dentro do mesmo domínio de confiança, revalidando posse e revogação no efeito.

Alternativas avaliadas incluem um registro global com despacho e a manutenção de preparações repetidas por consumidor. A primeira cobra custo e acopla autoridades sem necessidade de descoberta. A segunda permite divergência. A proposta exige migrar juntos os leitores e retirar a origem redundante. Rever se surgir descoberta dinâmica comprovada, nova fronteira de confiança ou piora mensurável no caminho de abertura. Aplicar QGK §18.

## ADR 123 — ABI convidada compartilhada entre Linux e Android

**Aprovada para implementação em 28/12/2026.** O [grafo observado](../research/reconstrucao/dependencias.md) contém retorno por página, erro, endereço e disponibilidade de rede. Extrair uma folha em subsystems/guest_abi consumida pelos dois subsistemas. Conservar os reexports necessários. Preservar disponibilidade direta separada da concessão mediada, proteções de memória e errno.

Duplicar constantes permitiria deriva. Deslocar o contrato para shared ou para a plataforma confundiria semântica do convidado e do host. O custo da proposta é verificar a resolução de nomes, ABI e consumidores condicionais e desfazer eventuais dependências ocultas. Rever se aparecer nova direção circular, divergência no diferencial ou custo adicional no caminho de syscall. [Contraprovas de ABI](../research/reconstrucao/plano_host.md).

## ADR 124 — Perfil opcional com contabilização de perda

**Aprovada para implementação em 28/12/2026.** Estender a coleta já existente com contrato único de ativação no Core e produtores limitados. Separar logs funcionais e medidas, usar campos permitidos e contabilizar perda. Registrar a relação entre eventos síncronos e concorrentes sem somar intervalos sobrepostos. CLI, launcher, Settings e Studio compartilham a mesma decisão e evidência.

Uma segunda base de relógios fragmentaria a comparação. Coleta detalhada contínua ou escrita por evento perturbaria o produto e aumentaria exposição de dados. O serviço implica novo esquema versionado, limites de memória, seleção e avaliação de sobrecarga. Rever na presença de perda sem diagnóstico, incompatibilidade, custo acima do teto ou cobertura insuficiente. [Critérios e alternativas](../research/reconstrucao/plano_perfil.md).

## ADR 125 — TDD pontual, governança de dependências e regressão independente

**Aprovada para implementação em 28/12/2026.** A instrução específica da AET-241 requer demonstrar falha e sucesso por contrato sem usar a suíte antiga para orientar a reconstrução. Congelar o legado. Autorizar na implementação apenas casos novos específicos de Red, Green e Refactor e compilação rápida. Controlar por alvo, ID e perfil. Exigir inventário de dependências, cópias, complexidade e APIs por perfil.

Executar todo o legado por commit eliminaria a independência da prova. Adiar todos os testes eliminaria a evidência de Red. A consequência é manter manifestos distintos e identificar arquivos, expectativas e filtros preservados. Aplicar ADRs 075 e 084 ao lote posterior. Aprovação da suíte nova precede legado. Regressão integral e M00 dependem das autorizações próprias. Rever ao concluir a campanha ou se um executor misturar populações. [Matriz e reversão](../research/reconstrucao/matriz.md).
