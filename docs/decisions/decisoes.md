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
