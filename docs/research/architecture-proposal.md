# Proposta de arquitetura do QuickCore

**Revisão 2 · planejamento sobre `main@577c10c`.** O mantenedor aprovou a estrutura física com cinco pilares. A auditoria dos 79 arquivos permanece a descrição da árvore de origem. O [ADR 017](../decisions/decisoes.md#adr-017--cinco-pilares-físicos-e-composição-estática-do-quickcore) aprova a árvore e as fronteiras como direção oficial. Os lotes 1 a 5 foram executados. Um único pacote Cargo permite mudar a organização com reexports e composição estática. [Auditoria de origem](architecture-audit.md#inventário-dos-79-arquivos) · [Sequência de migração e provas](architecture-migration.md)

## Estatuto das decisões

| Classe | Aplicação nesta revisão |
| --- | --- |
| 1. Estrutura arquitetural oficial | Os caminhos físicos são `core/`, `subsystems/`, `interfaces/`, `platforms/` e `shared/`, com `main.rs` e `lib.rs` na raiz de `src/`. A CLI ocupa `interfaces/cli/` e o backend atual ocupa `platforms/macos/`. |
| 2. Convenções de organização | Fachada `mod.rs`, itens privados por padrão, tipos e erros junto às invariantes, `Ext` em traits de extensão. Um diretório recebe uma implementação identificada na árvore de origem. |
| 3. Refatorações estruturais | Renomear os dois caminhos, atualizar imports, inclusões e consumidores físicos. Dividir implementações coesas mantendo dono, comportamento e API. |
| 4. Correções de fronteiras arquiteturais | Separar contexto Darwin do frame Linux, observação da memória da formatação ProcFS e composição do worker da preparação ELF. Explicitar o vínculo binário ARM64/Linux e a vida das páginas. |
| 5. Abstrações justificadas | Extrair um valor, contrato, método ou função quando tornar verificável uma invariante ou explicitar a posse. Candidatos concretos incluem a conversão de VAddr, o resultado da supervisão e o agregado que mantém as reservas vivas até a entrada. |
| 6. Mudanças comportamentais condicionais | Reúso do mesmo worker, reversão de publicação parcial, revogação dinâmica e mudanças de política de falha exigem decisão e provas próprias. |
| 7. Otimizações futuras | Leitura única do APK, trace configurável, especialização, cache e redução de cópias seguem as tarefas e as condições da trilha de desempenho. |

## Cinco pilares e regras de dependência

| Pilar físico | Dono e dependências |
| --- | --- |
| `core` · QuickCore | `app` compõe capacidades concretas, governa o ciclo da operação e supervisiona o filho. Os fundamentos e contratos consumidos pelas capacidades são independentes de `app`, Linux e Darwin. |
| `subsystems` | `execution` interpreta ELF e a ABI de chamada, Linux decide a semântica de syscalls e a autorização de páginas, Android interpreta o pacote. Usam os fundamentos necessários e capacidades concretas do host. |
| `interfaces` | A CLI do binário interpreta argumentos, aciona a API da biblioteca e traduz resultado em texto e status. O modo interno `__runner` conserva o mesmo executável e argumentos. |
| `platforms` | A fachada interna seleciona estaticamente as primitivas de VM, sinais, processos e estado nativo da thread no backend macOS. O Mach-O da ponte tem uma dependência inversa documentada abaixo. |
| `shared` | Aritmética de verificação, leitura binária e ZIP genérico. `shared/testing` conserva o auxiliar de reexecução específico de testes. As implementações são independentes dos outros quatro pilares. |

### Dentro do núcleo

| Grupo | Responsabilidade concreta, destino e limite |
| --- | --- |
| `app` | `probe` escolhe a operação ELF/APK, `doctor` compõe evidências estáticas e `supervisor` possui processo, pipes, deadline e recolhimento. Propor `worker.rs` para a sequência em `probe_impl` que reúne imagens e pilha vivas, recursos Linux, sinais e transferência de controle. Política de término no coordenador, primitiva de entrada na fronteira de ABI. |
| `constants` | Manter unidades `KIB`/`MIB`. A igualdade numérica entre a página ELF, o `AT_PAGESZ` Linux, o alinhamento de entrada APK e a página Darwin consultada pelo host não estabelece uma constante comum. |
| `contracts` | Propor `supervision.rs` para os valores concretos `Termination` e `Outcome` hoje criados em `app/supervisor.rs` e lidos pela CLI. Tornam explícito o que o pai entrega mesmo quando o filho cai. O contrato pode manter suas variantes, campos e caminhos públicos por reexport. A espera e a interpretação do status nativo continuam no supervisor e no backend. |
| `domain` | Um resultado do produto com significado próprio já existe em `doctor::{Check, State}` (avaliação de uma fase por evidência). Propor `domain/diagnosis.rs` para esses valores e seus invariantes, mantendo em `app/doctor` as regras que consultam o pacote e o ELF. Reexportar os nomes existentes. Identidade de sessão reutilizável ainda depende da definição de seu ciclo. |
| `foundation` | `FailureClass` classifica falhas sem conhecer formatos ou I/O. A política de transformar cada erro em classe pertence ao produtor e o código numérico à CLI. Uma faixa de bytes independente de ABI cabe aqui se sua construção impedir overflow e seus limites tiverem a mesma semântica nos pontos de uso. A primeira conversão comprovada (ELF → reserva) começa no loader. |
| `services` | O prazo de supervisão pertence ao dono do processo, o relógio consultado via syscall pertence ao Linux, e o trace configurável é política de perfil da AET-095. Um serviço só entra com operação transversal definida, estado ou recurso que possua, escopo, falhas e custo conhecidos. Nesta árvore esses três comportamentos já têm donos, por isso o grupo continua conceitual. |

Para decidir a localização, identificar quem pode construir e invalidar o valor, quem garante a invariante, quem pode observar a falha e em qual direção fica o import. Independência do host, coesão e redução de acesso a estado privado bastam para justificar uma fronteira com uma implementação. Para cada divisão, conservar o menor mecanismo que exprime o contrato. Um enum com um `pub use` resolve o caso da supervisão. [Posse e composição](../architecture/qgk.md) · [Supervisor atual](../../src/core/app/supervisor.rs) · [Diagnóstico atual](../../src/core/app/doctor.rs)

### Grafo atual

As setas indicam quem usa quem. Arestas tracejadas identificam dependências que uma busca por `use crate::` deixaria escapar.

```mermaid
flowchart TD
  CLI[main / cli] --> API[lib.rs]
  Harness[Driver diferencial] --> API
  API --> App[core/app]
  API --> Exec[execution]
  API --> Linux[linux]
  API --> Android[android/package]
  App --> Exec
  App --> Android
  App --> Host[platform/macos]
  Exec --> Linux
  Exec --> Host
  Linux --> Host
  Host -. slot.S / cinco símbolos C .-> Linux
  Linux -. ucontext_t e campos Mach .-> Darwin[Darwin / libc]
  Host --> Darwin
  Exec --> Base[core/foundation e constants]
  Android --> Base
  Exec --> Shared[shared]
  Host --> Shared
  Android --> Shared
  Harness -. caminho e identidade do inventário ART .-> Host
```

O ciclo é de dependência entre **capacidades e símbolos**, dentro de uma mesma imagem. Cargo não tem um ciclo entre crates. Em particular, a VM não depende de `linux::syscall` para reservar ou proteger páginas. A aresta inversa tem origem em `thread_pointer/slot.S`. [Composição do worker](../../src/subsystems/execution/process/mod.rs) · [Ponte](../../src/platforms/macos/thread_pointer/slot.S#L41)

### Grafo proposto

```mermaid
flowchart TD
  UI[CLI e harness] --> API[Fachada lib.rs]
  API --> App[core/app e composição do worker]
  API --> Compat[Entradas públicas existentes]
  Compat --> App
  App --> Contracts[core/contracts e core/domain]
  Compat --> Contracts
  App --> Exec[execution / imagem preparada]
  App --> Linux[linux / processo convidado]
  App --> Entry[Integração Linux AArch64 / Darwin]
  Entry -. cinco destinos C .-> Linux
  Linux --> Publisher[Publicação de arquivo RX admitido]
  Publisher --> Images[Identidades e sítios admitidos]
  Publisher --> Host
  Entry --> Host[platforms / VM e ABI Darwin]
  App --> Android[android/package]
  Exec --> Host
  Linux --> Host
  App --> Host
  Android --> Common[foundation / constants / shared]
  Exec --> Common
  Host --> Shared[shared]
```

Os cinco diretórios têm destino aprovado. As arestas de integração representam o destino proposto após as extrações. Na etapa de integração estática, a entrada Linux/Darwin pode ficar em `subsystems/linux/arch/aarch64_darwin`, compilada para esse alvo. Nesse desenho, a preparação recebe os endereços finais das pontes no acoplamento. A VM e o TLV de plataforma não precisam importar definições Linux. A promoção dessa integração a um crate dependeria de outro consumidor ou de distribuição independente. As fachadas de compatibilidade são reexports no nível de `lib.rs`, ou módulos públicos finos que apontam para implementações internas. Colocar um encaminhamento `execution → core/app` dentro da própria implementação criaria outra aresta de retorno. O mapa de arquivos executáveis chama o publicador durante a preparação de um novo mapping. O publicador consome os destinos estáticos das pontes para emitir stubs. A implementação das primitivas de VM permanece independente dos handlers. Na transferência da thread há também um retorno de controle obrigatório do assembly para as funções de frame Linux. Essa reciprocidade integra a ABI verificada do módulo misto. O diagrama omite retornos de controle e chamadas internas a esse módulo.

## Gates e composição

| Gate concreto | Admissão e acoplamento | Execução e saída |
| --- | --- | --- |
| Biblioteca ELF | `ElfImage::parse`, tabela de símbolos e GNU hash, `LoadedImage::load/bind`, provedor por identidade, relocações antes de RELRO | Chamada direta no endereço resolvido. `LoadedImage` mantém o provedor vivo até os finalizadores e a liberação. |
| Entrada de processo e Linux | Admissão de PIE/intérprete e recursos, preparação de pilha/auxv, autorização de páginas e seleção das pontes auditadas | O linker upstream assume dependências da imagem de processo. `syscall` interpreta o número em um `match`. O worker comunica a saída e o pai observa seu término. |
| TLS, x18 e registro por thread | Identidade da imagem, opcodes/intervalos e `Plan::resolve` antes de publicar RX | O sítio usa o stub preparado. O guard restaura a célula nos caminhos que retornam. Campos Linux e registradores Darwin conservam identidades distintas. |
| APK e diagnóstico | Parse ZIP completo, orçamento de extração, manifesto e identificação da entrada | O produtor pode entregar os bytes validados ao consumidor estático. Executar o probe continua sendo uma etapa posterior ao sucesso do inventário completo. |

Esses Gates podem ser funções ou tipos concretos. Um registro perene, um roteador em cada chamada ou um plugin adicionaria descoberta e estado a operações que já têm destino conhecido. Aplicar os oito critérios do QGK antes de introduzir lookup de capacidade, serviço ou cache. Uma sessão instalada, descartável ou de automação passa pela mesma admissão. [QGK §18](../architecture/qgk.md#18-critérios-para-introduzir-abstrações) · [ADRs 009/010](../decisions/decisoes.md#adr-009--container-de-aplicativo-aet-e-integração-com-o-host) · [Aplicativos](../architecture/aplicativos.md)

## Ligação estática da ponte

**Recomendação imediata.** Tratar as cinco definições como uma ABI interna de integração com dono Linux/ARM64. Documentar em um lugar assinaturas, estado preservado, semântica de retorno, precondições de stack/TLS e vínculo entre stub e continuação. O backend continua dono do acesso TLV, quadro Darwin e aritmética de instruções. Linux continua dono de `syscall`, clone, TIDs e teardown. Um módulo privado de entrada FFI pode hospedar as definições atuais desde que conserve os símbolos e chame os mesmos corpos. O QuickCore escolhe o perfil no início do worker. O caminho SVC continua direto para Linux. Os cinco nomes na ABI C são `aether_linux_svc`, `aether_linux_clone`, `aether_linux_set_thread_frame`, `aether_linux_exit_thread_frame` e `aether_linux_teardown_frame`. A grafia Mach-O recebe o prefixo `_`. O literal do stub já é resolvido na preparação e o trecho assembly usa `bl` direto para cada destino. O linker confere resolução e unicidade. Assinaturas, SP alinhado a 16, quadros, continuação de clone, x18 lógico e restauração de Q0–Q31/NZCV/FPCR/FPSR precisam dos oráculos de ABI.

| Alternativa | Custo e restrições | Quando escolher |
| --- | --- | --- |
| Tornar a ABI existente verificável, mantendo o código e os destinos | Nenhum custo por chamada. Inspeção de `nm` e de branches no executável que contém o worker, mais verificação dos efeitos em execução. | Primeira entrega. Permite detectar erro de assinatura por testes e incompatibilidade de nomes por link. |
| Reunir a porção Linux da ponte em um módulo de integração compilado estaticamente para AArch64/Darwin | Um único emissor dos símbolos. Separar o macro comum e instanciar cada ponte uma única vez. Se os bytes, relocations e chamadas forem equivalentes após normalizar endereços, a separação de arquivo não requer novo salto. | Próxima etapa somente com comparação do release e dos cinco destinos. Manter os acessores TLV e x18 do host onde estão. |
| Passar os **endereços das pontes já existentes** ao gerador na preparação, como parâmetros concretos | A seleção deixa o backend reutilizável. O stub já grava um endereço resolvido. Mantendo os mesmos literais normalizados e o mesmo `bl` da ponte ao handler, o custo adicional fica no preparo. Requer separar o emitente do código dos donos dos símbolos e manter vivo o texto ligado. | Quando a extração remover a dependência do gerador em números/sítios Linux. Comparar antes/depois para ASLR, alcance dos ramos e tamanho do pool. |
| Tabela de callbacks consultada em cada SVC, trait object de kernel, resolução por nome em runtime | Leitura e possível chamada indireta, custo de sincronização/vida da tabela e uma nova condição de falha no caminho quente. O nome C já é resolvido pelo linker e a política Linux já tem um dispatcher. | Descartada nesta base. Uma API de plugin ou backend Windows não constitui requisito do worker atual. |

A inspeção deve usar driver release com o caminho vivo em cada combinação relevante. Conferir ligação única, ausência de import indefinido dos cinco destinos, SP alinhado, restauração dos GPR/SIMD/flags, continuação de clone e retorno pela pilha hospedeira. Comparar as instruções do quadro e as relocações, normalizando apenas endereços variáveis. O custo do quadro TLS histórico não mede automaticamente SVC. A prova de performance usa pares com o mesmo bootstrap e, quando mudar o caminho SVC, um lote de syscalls de fixture medido separadamente. [Mapa completo de símbolos e evidência do binário](architecture-audit.md#a-ponte-estática-arm64--linux) · [AET-090](../../tasks/090-otimizacao-tls.md)

## Ciclo de vida das páginas

**Recomendação imediata.** Documentar na assinatura de composição o compromisso de um worker por processo convidado e preservar a distinção entre a reserva que possui bytes e a autorização que Linux publica. Manter `Reservation`, `LoadedImage`, `AddressSpace`, donos de stubs e protocolo da thread locais. Uma operação de preparo pode entregar ao coordenador um valor privado contendo imagens, pilha e SP válidos. O coordenador mantém esse valor vivo até transferir o controle. `release(self)` continua disponível para caminhos cooperativos. Uma interface global `MemoryService` misturaria a autorização Linux, as proteções reais do Darwin, a carga ELF e o heap do ART.

| Situação | Decisão e alternativa | Critério de evolução |
| --- | --- | --- |
| Worker descartável atual | Modelo válido. Tornar visível no ponto de composição que erro após publicação encerra o filho. Separar validação de SP, construção do plano de páginas e instalação das inscrições. O desenho mais simples conserva o contrato de saída e a política de falha fechada. | A refatoração estrutural preserva todos os caminhos de retorno e recusa. Tornar publicação atômica ou recuperável é uma mudança comportamental separada. |
| Processo hospedeiro persistente controlando várias sessões | Manter o supervisor persistente e criar um filho por sessão permite persistência da interface com o isolamento atual. Estado de pipes, timeout, reap e identificação pertence a `core/app`. | Testar duas sessões independentes e reap após falha. Serviços persistentes no pai precisam de consumidor real. |
| Reutilização **do mesmo worker** | Exigiria um dono por sessão e protocolo explícito de instalação/retirada. Pré-validar SP, páginas, capacidade de inscrições e recursos antes do commit. Se uma etapa puder falhar após o commit, manter rollback ordenado ou invalidar definitivamente o worker. Um token que só executa `Drop` não comprova que as threads terminaram. | Exigir que threads/callbacks não possam mais alcançar as faixas, retirar visões de sinais, limpar pinagens/descritores/TLS e verificar VM. Repetir falha seguida de nova sessão no mesmo processo. Segurança entre convidados ainda exige mecanismo do host. Adiar até haver demanda e prova. |
| Publicação dinâmica durante execução | A instalação física, a autorização Linux e a retirada de uma geração têm ciclos distintos. Uma futura troca de código exige que executores e handlers antigos tenham deixado a imagem, invalidação de I-cache quando aplicável e vida dos stubs até o último uso. | Avaliar primeiro um protocolo restrito no publicador da plataforma e no dono da imagem; a política de geração pertence ao consumidor. ART JIT é uma tarefa condicional própria. |

O laço de inscrição, o SP validado depois e a instalação RX anterior à última inscrição estão documentados na auditoria. Um contrato local `publish_initial_image` pode explicitar precondição e término do worker. Um contrato transversal do QuickCore só se justificaria quando o núcleo passar a governar a instalação, a revogação e a política de falha como uma única operação com garantias observáveis, mesmo num único fluxo. Uma sessão de diagnóstico estático e um processo ART ainda têm ciclos diferentes. [Análise de posse e falhas](architecture-audit.md#quem-possui-as-páginas-publicadas) · [ADR 012](../decisions/decisoes.md#adr-012--proteções-de-dados-e-relro-no-espaço-convidado) · [Publicação experimental](../../tasks/093-publicacao-jit-experimental.md)

## Árvore proposta e destinos

O primeiro movimento materializa os cinco pilares. A árvore abaixo mostra o destino após os lotes estruturais e de fronteira propostos, inclusive a variante em que a separação estática da ponte passa nas provas. Cada linha agrupada lista irmãos físicos. Os submódulos de um diretório Rust são declarados pela sua fachada `mod.rs`. As implementações privadas podem ficar em um único arquivo até o lote que efetivamente as extrair.

~~~text
Cargo.toml, Cargo.lock
src/
  main.rs                         binário → interfaces::cli
  lib.rs                          API pública e reexports de compatibilidade
  interfaces/
    mod.rs
    cli/
      mod.rs, args.rs, call.rs, doctor.rs, inspect.rs, exit.rs
  core/
    mod.rs
    app/
      mod.rs, doctor.rs, probe.rs, supervisor.rs, worker.rs
    constants/
      mod.rs, units.rs
    contracts/
      mod.rs, supervision.rs
    domain/
      mod.rs, diagnosis.rs
    foundation/
      mod.rs, failure.rs
  subsystems/
    mod.rs
    android/
      mod.rs
      package/
        mod.rs, inventory.rs, inspection.rs, manifest.rs, axml.rs, dex.rs
    execution/
      mod.rs, abi.rs, abi_mixed.S, tls.rs
      elf/
        mod.rs, headers.rs, dynamic.rs, symbols.rs, relocations.rs, error.rs
      loader/
        mod.rs, segments.rs, binding.rs
      runner/
        mod.rs, input.rs, report.rs
      process/
        mod.rs, initial_stack.rs, entry.rs
    linux/
      mod.rs, dispatch.rs, file_syscalls.rs, clock.rs, procfs.rs, sockets.rs, streams.rs
      memory/
        mod.rs, mapping.rs, image.rs, pins.rs, observation.rs, syscalls.rs
      threads/
        mod.rs, futex.rs, clone.rs
      signals/
        mod.rs, alt_stack.rs, actions.rs, frame.rs, code_ranges.rs
      runtime/
        mod.rs, identity.rs
      descriptors/
        mod.rs, exports.rs
      arch/
        mod.rs
        aarch64_darwin/
          mod.rs, gates.rs, images.rs, library.rs, linux_entry.S, art-images.tsv
  platforms/
    mod.rs
    macos/
      mod.rs, process.rs
      signals/
        mod.rs, context.rs
      memory/
        mod.rs, protection.rs, reservation.rs, regions.rs, residency.rs,
        anonymous.rs, file.rs, copy.rs, jit.rs, publication_benchmark.rs
      thread_pointer/
        mod.rs, encoding.rs, adaptation.rs, strategy.rs, window.rs, x18.rs,
        cell.S, slot.S, check.S, probe.S, variants.S, tests.rs, variants.rs
  shared/
    mod.rs, testing.rs
    algorithms/
      mod.rs, checksum.rs, digest.rs
    codecs/
      mod.rs
      binary/
        mod.rs, little_endian.rs
      zip/
        mod.rs, directory.rs, extraction.rs
tests/
  verify.sh, common/, abi.rs, cli.rs, comparator.rs, doctor.rs, imports.rs,
  inspect.rs, lifecycle.rs, probe.rs, relocations.rs, segments.rs
  differential/                   driver Rust, referência, host/, runner/, resultados/, scripts
  fixtures/                       receitas, fontes, manifests, verificadores e patches fixados
docs/
  architecture/, compatibility/, decisions/, engineering/, foundation/, research/, roadmap/
tasks/                            tarefas, quadro, marcos.sh e evidencias/
assets/                           marcas do projeto
AGENTS.md, RULES.md, README.md, MARCOS.md
~~~

Os caminhos nos links seguintes apontam para a árvore **auditada**. Os nomes da coluna de destino pertencem ao planejamento. A tabela de identidades ART tem uma única cópia canônica. No movimento para `platforms`, acompanha seu leitor atual. Na eventual extração de `images.rs`, migra junto com o leitor e a referência do harness da APEX. A separação final das responsabilidades de `slot.S` tem uma condição adicional de equivalência binária, descrita no plano.

### Entrada, composição e compatibilidade

| Origem e unidades | Destino e operação preservada |
| --- | --- |
| `main.rs` e `cli::{run, args, call, exit, inspect, doctor}` | `main.rs` declara `interfaces` no crate do binário. `interfaces/mod.rs` dá acesso à entrada de `cli` com a visibilidade necessária a `main`. `args` mantém a gramática, `call` a montagem do filho e o modo interno, `exit` os códigos, `inspect` e `doctor` a apresentação. Preservar help, argumentos, mensagens parciais, streams e status. [Entrada](../../src/main.rs) · [Comandos](../../src/interfaces/cli/mod.rs) |
| `lib.rs`, fachadas de `execution` e `core/app` | Preservar `aether::{doctor,probe,supervisor,runner,execution,android,linux}` e `aether::FailureClass`. Enquanto bastar, usar `pub use`. Após mover a composição, compor em `lib.rs` a fachada pública `execution::process` com reexports das entradas do coordenador e das funções técnicas, mantendo também `execution::{abi,runner,tls}`. Internamente, importar `crate::subsystems::execution`. Isso elimina uma aresta de volta de `execution` para `app`. `platform` atual é privado. A troca para `platforms` alcança os imports internos. [Fachada](../../src/lib.rs) · [Superfície de execução](../../src/subsystems/execution/mod.rs) |
| `supervisor::run/capture/wait`, `OUTPUT_LIMIT`, `POLL_INTERVAL`, `signal_name` | Manter criação, drenagem concorrente, kill/reap e limites em `app/supervisor`. Os dados públicos `Termination/Outcome` migram juntos para `contracts/supervision`, com reexport no módulo original. Preservar o reexport de `signal_name` do backend. O contrato admite `Signaled` com sinal e indicação de core dump, `TimedOut(Duration)` e `Exited(i32)`. [Supervisão](../../src/core/app/supervisor.rs) |
| `doctor::check` e `Check::new`, `probe/probe_apk`, `ProbeError::class` | `domain/diagnosis` recebe o estado e sua evidência de fase. Ajustar apenas a visibilidade interna do construtor para a composição. Conservar os campos e o acesso público atuais. `app/doctor` continua dono dos critérios do relatório, `app/probe` da escolha por magic, símbolos e caminhos da fixture. `FailureClass` continua a classificação comum. [Doctor](../../src/core/app/doctor.rs) · [Probe](../../src/core/app/probe.rs) |

### Execução, loader e ABI

| Origem e unidades | Destino proposto | Invariante e critério para dividir |
| --- | --- | --- |
| `loader::LoadedImage`, `load`, `initialize/finalize`, `call`, `release(self)`, `dependency`, `LoadError` | `loader/mod.rs` concentra o dono da `Reservation`, o provedor e os arrays de ciclo de vida. Manter métodos inerentes e erro junto ao tipo. | Preservar a ordem de init/fini entre dependente e provedor, o mapeamento vivo enquanto se usa o símbolo e a falha observável de liberação. Um objeto de finalização independente poderia sobreviver à imagem. [Loader](../../src/subsystems/execution/loader/mod.rs) |
| `map`, `map_segments[_with_code]`, `protection_for` | `loader/segments.rs` recebe o cálculo de geometria, conversão de flags e preenchimento a partir dos bytes admitidos. `bind`, `address_of`, `relative_value` e `relocated_value` formam `loader/binding.rs`, com o teste de primeira página não nula e addend assinado. | O encapsulamento pode usar blocos `impl LoadedImage` privados ao módulo. Primeiro mapear, escrever RELA em RW, selar RELRO e então permitir chamada. Separar as conversões verificadas da aritmética modular da relocação. A classificação dos sítios e das tabelas do ELF continua em `elf`. [Relocação](../../src/subsystems/execution/elf/relocations.rs) |
| `runner::{call,call_image,execute}` e `RunnerError::{class,fmt}` | `runner/mod.rs` conduz admissão, carga, verificações, invocação e liberação. `input.rs` agrupa `read_provider/read_limited/read_file` e política de abertura e limites. `report.rs` recebe a escrita de etapa, regiões e relocações com `MAX_LISTED_RELOCATIONS`. | Emitir cada linha no mesmo ponto em que a informação existe, inclusive antes de sinal/falha. A decisão de rejeitar W+X permanece na execução. Manter precedência de erros e a semântica de falha de escrita do relatório. Escrever no mesmo `impl Write` dispensa reter uma lista de eventos. [Runner](../../src/subsystems/execution/runner/mod.rs) |
| `process::Invocation`, `initial_stack`, `AT_AETHER_TEST_RETURN`, `aether_enter_fixture` e salto Bionic | `process/initial_stack.rs` constrói strings, argv/envp e auxv, entropia, alinhamento e guardas. `entry.rs` reúne a entrada cooperativa e o salto sem retorno sob precondições distintas. `process/mod.rs` prepara PIE, intérprete e pilha e pode devolver um agregado privado com reservas, entry e SP. | O marcador e o retorno por LR são exclusivos da fixture. No fluxo Bionic o intérprete assume relocação e dependências. Os pontos de observação `bionic_boundary/bionic_worker_boundary` devem continuar disponíveis à prova. [Entrada](../../src/subsystems/execution/process/mod.rs) |
| `probe_impl`, `Profile`, `bootstrap_worker`, `launch_worker` e projeção de segmentos em `ImagePage` | `core/app/worker.rs` seleciona perfil, resolvedor e ordem de preparação, coordena publicação Linux, sessão TLV e entrada. O preparador ELF fornece geometria dos segmentos. O adaptador no limite com `linux/memory/image.rs` traduz finalidade, backing, BSS e RELRO para autorização. | Preservar hash de admissão, ordem das mensagens, flush, configuração dos recursos e o término em caso de falha. A reserva continua de posse do agregado. `ImagePage` não carrega a autoridade de liberar VM. `probe`, `measure_original_prefix` e a API oculta `art_file_relro` mantêm seus caminhos públicos. [Composição de origem](../../src/subsystems/execution/process/mod.rs) |
| `tls::{Load,measure_load,measure_window,measure_window_threads}`, `Strategy` e variantes | Conservar `execution/tls.rs` como API de medição. `measure_load` possui a janela cronometrada de preparo e mapeamento, verifica W^X e libera depois da medição. As duas funções de janela delegam ao mecanismo de plataforma. `Load` e o reexport sob `tls-variants` permanecem na fachada. | O ponteiro no callback vale só enquanto a janela vive. Essa distinção justifica manter as funções juntas numa fachada pequena. Manter `execution/abi.rs` junto a `abi_mixed.S` para `Invocation`, `MixedIntegers`, `HostCallback` e `ProcessArguments`. O parser ELF mantém `headers/dynamic/symbols/relocations/error`, `ProcessImage` e `ElfImage` com suas regras próprias. [TLS](../../src/subsystems/execution/tls.rs) · [ABI](../../src/subsystems/execution/abi.rs) · [ELF](../../src/subsystems/execution/elf/mod.rs) |

### Linux, dados autorizados e recursos de processo

O estado que serializa operações é parte do contrato. Dividir os métodos privados de `AddressSpace` entre arquivos permite preservar um único `SPACE` e a mesma seção crítica. A autorização de uma página, a posse do backing e a residência observada são propriedades diferentes. [Estado e operações de memória](../../src/subsystems/linux/memory/mod.rs) · [Fachada e locks](../../src/subsystems/linux/mod.rs)

| Unidades de origem | Destino e responsabilidade | Limite de posse ou observação |
| --- | --- | --- |
| `AddressSpace`, `owned/image`, `outside`, `accessible`, `atomic_word`, `Outside` | `memory/mod.rs` é a autoridade que cruza as coleções, verifica limites e permite acesso sob a guarda. | Manter a distinção entre faixa do convidado, endereço sem mapeamento e memória exclusiva do host. Um endereço tipado não concede acesso. |
| `Mapping`, `Backing`, `FileView`, `FileMapping`, `insert/remove/clear_names` | `memory/mapping.rs` mantém divisão de intervalos, nomes, offset e backing, incluindo retenção de `Arc<File>` e da reserva auxiliar de stubs ao repartir um mapping. | O descritor pode fechar após o mapeamento. Preservar a última referência que mantém backing e stubs vivos, inclusive nos cortes de intervalo. |
| `ImagePage`, `ImagePurpose`, `publish_image`, `image_pages/protect_image`, `set_initial_sp` | `memory/image.rs` mantém as páginas emprestadas e o selo RELRO. A fachada Linux continua a compor publicação e instalação do SP. | Registrar as faixas de código para o handler é um efeito separado do mapeamento. A ordem e a reação a inscrição parcial continuam as do worker descartável. |
| `pin_stack/unpin_stack`, `pin_thread_mapping/unpin_thread_mapping`, `stack_conflicts`, `check_unpinned/check_thread_backing` | `memory/pins.rs` concentra a política de impedir remoção/remapeamento de pilha alternativa, TLS e recursos de thread. | A coleção de pins continua no espaço que autoriza `mmap/mremap/munmap`. O consumidor sinal/thread libera o pin no mesmo evento de restauração/saída. |
| `mmap/map`, `mprotect/madvise/msync_probe`, `munmap/mremap`, `name/call` e máscaras `PROT_*/MAP_*/MREMAP_*` | `memory/syscalls.rs` contém a validação de argumentos Linux e a sequência alteração na VM → atualização de estado. Helpers de aritmética e erros permanecem privados ao seu uso. | Conservar precedência de `-errno` e `Pending`, selamento, rejeição de anônimo executável e fonte antes do destino no remapeamento. `platforms` recebe uma faixa já validada para a operação física. |
| `views/describe_range`, `virtual_size/residency/initial_stack_size`, `observed_rss_peak` e `procfs::Map` | `memory/observation.rs` produz a descrição autorizada com faixa, permissões, offset, identidade e contadores. O produtor conserva o agrupamento e a ordenação das faixas. `procfs.rs` conserva `Node::{at,metadata,render}` e a formatação dos registros. Mover os dados necessários de `Map` para o produtor ou adaptá-los no consumidor. | A dependência passa de ProcFS para a observação. Preservar a atualização do pico de RSS, intervalo e custo da medição, ordem e bytes de `maps`, `stat`, `status` e `smaps_rollup`. Os testes de posse, pin, syscall e RELRO acompanham o comportamento exercitado. Manter os cenários cruzados no escopo de `memory` e o isolamento AET-094. [ProcFS](../../src/subsystems/linux/procfs.rs) |
| `Threads/Thread`, `THREADS/ATTACHED`, `Attachment::drop`, `attach/run/tid/set_tid_address/signal` | `threads/mod.rs` mantém registro de identidade, associação e encerramento. `clone.rs` reúne `clone_bionic`, `HOST_FRAME/TEARDOWN` e os três destinos C de frame. `futex.rs` agrupa `Waiter/WAITERS`, `wake/wake_in/requeue/futex`. | Preservar a ordem de locks, a limpeza de `clear_child_tid` seguida de wake, o acesso atômico autorizado e a volta à pilha hospedeira antes da retirada. A reorganização conserva locks, operações atômicas e algoritmo de espera. [Threads](../../src/subsystems/linux/threads/mod.rs) |
| `Installed`, `sigaltstack/restore/detach`, `Action/ActionSlot`, `sigaction/sigprocmask/sigtimedwait/tgkill` | `signals/alt_stack.rs` mantém a pilha anterior Darwin e pin convidado juntos. `actions.rs` reúne as ações e máscaras Linux com suas traduções explícitas no limite com o backend. A fachada conserva o escopo por worker/thread. | Restaurar a pilha anterior antes de retirar o pin e preservar o aborto se o host não puder restaurar. Conservar a disposição atômica do registro e a entrega direcionada a TID. [Sinais](../../src/subsystems/linux/signals/mod.rs) |
| `EXECUTABLE`, `add_code/remove_code/code_range`, `deliver`, `GuestContext/FpContext` | `signals/code_ranges.rs` mantém o conjunto consultável pelo handler. `signals/frame.rs` mantém layout do convidado, construção do frame e política de retomada. `platforms/macos/signals/context.rs` lê/escreve campos do contexto nativo e expõe somente os campos necessários. | Conservar GPR, FP/SIMD, flags, x18 lógico, limites de PC e tratamento de faixas recusadas. No handler, nenhum novo heap, lock, despacho dinâmico ou cópia integral adicional de contexto. [Contexto convidado](https://github.com/DIMAAGR/Aether/blob/de3b2a4a5e97e7b94d9a573b142330e766f0f126/src/subsystems/linux/signals.rs#L453) · [Host](../../src/platforms/macos/signals/mod.rs) |
| `runtime::{CWD,PROCESS_NAME}`, `NAME` por thread, `set_cwd/getcwd`, `set_name/thread_name/process_name`, `uname/getrlimit/write_result` | `runtime/identity.rs` possui nome de processo/thread, cwd de atribuição única e validação de entrada. `runtime/mod.rs` conserva os handlers, a serialização de uname/rlimit e a escrita checada na memória da sessão. | Conservar terminador NUL, limite de nome, identidade da thread inicial, errno e cópia sob `SPACE`. Cwd e nomes descrevem o convidado. [Runtime](../../src/subsystems/linux/runtime/mod.rs) |
| `Descriptors/Descriptor/Content`, `open/open_proc/resolve_io`, `fcntl/close/seek/read/materialize` | `descriptors/mod.rs` possui a tabela aberta, cursor, flags, fechamento e conteúdo ProcFS materializado. Métodos inerentes preservam a relação entre entrada, cursor e handle resolvido. | Um fd convidado reutilizado não invalida um handle já resolvido. A leitura preserva a ordem de locks e a posição. [Descritores](../../src/subsystems/linux/descriptors/mod.rs) |
| `exports/aliases/filesystems/relro`, `absolute`, `publish/alias/by_path/link`, `mapping_file` | `descriptors/exports.rs` reúne catálogo e regras de publicação por caminho convidado. `mapping_file` segue na tabela de descritores e combina entrada aberta com RELRO e nome canônico. `FileMapping` é definido pelo consumidor de memória. | Publicar somente recursos identificados. Manter resolução por alias/arquivo aberto e empréstimo de fd Darwin na fronteira de `mmap`. O catálogo cabe dentro de `Descriptors` sob o lock existente. |
| `linux::syscall`, `aether_linux_svc/aether_linux_clone` e handlers hoje em `mod.rs` | `dispatch.rs` apresenta o `match` e o contrato `Result<i64, Pending>`. `clock.rs` agrupa `clock_gettime/gettimeofday`. `file_syscalls.rs` reúne `with_path/openat`, leituras e encoders `write_stat[_bytes]`. A fachada conserva funções públicas, FFI, `SPACE/FILES` e acesso aos recursos. `sockets::create/get_option` e `streams::write` mantêm política própria. | A chamada direta e os números de syscall sobrevivem ao movimento. Mudanças de trace, relógios e especialização pertencem às AET-095, 096 e 098. [Despacho e estado](../../src/subsystems/linux/mod.rs) |

O candidato a conceito do QuickCore aqui é **o término da operação que instalou a imagem**. O ponto de composição sabe se uma saída é cooperativa ou exige recolher o processo. `Backing`, pins, máscaras e autorização de acesso têm semântica Linux, e `Reservation` exige VM do host. Promover esses tipos a um serviço global perderia a informação que permite liberar cada recurso com segurança.

A AET-111 demonstrou uma exceção física à distribuição das máscaras prevista acima. A fachada Linux possui a célula por thread e suas operações. A tabela de ações continua separada. O módulo de frame possui o layout C. A construção e a retomada ficam na fachada com o handler. Essa distribuição preservou a ligação direta da restauração de x18 nos dois releases. [Ensaio das cinco variantes](../../tasks/111-contexto-sinais-vm.md#extração-das-ações-preservando-o-acesso-a-x18)

### Darwin e integração ARM64

| Unidades de origem | Destino proposto e condição técnica |
| --- | --- |
| `memory::Reservation::{new,with_hint,load,write,protect,make_read_only,release,unmap}` e `Drop` | `memory/reservation.rs` mantém ponteiro, tamanho, intervalos carregados, estado `mapped` e fallback de liberação no mesmo dono. Levar os testes de falha de load/unmap e liberação única junto a este tipo. O teste opt-in `publication_benchmark.rs` continua exercitando a reserva real. [Reserva](../../src/platforms/macos/memory/mod.rs) |
| `Protection`, `ObservedProtection`, `Region::effective_protection`, `page_size/protection_at` | `protection.rs` separa pedido de permissão e observação (incluindo tag JIT), `regions.rs` conserva interrogação Mach e `memory/mod.rs` a fachada. `anonymous/file/copy/residency` continuam operações físicas específicas. `jit.rs` mantém a origem temporária, janela de escrita e callback sob a feature experimental. Preservar distinção entre permissão bruta e efetiva, invalidação de I-cache e provas negativas. [Regiões](../../src/platforms/macos/memory/regions.rs) · [MAP_JIT](../../src/platforms/macos/memory/jit.rs) |
| `cell/current_cell`, `Restore/in_session`, `Window::publish/entry` e `measure_window*` | `thread_pointer/mod.rs` possui a célula da thread e restauração TLV. `window.rs` possui a reserva da janela medida e limita a validade do ponteiro ao callback. `strategy.rs` mantém `Strategy/Plan/Site` e a decisão antes de RX. `encoding.rs` mantém `Code`, opcodes e checagens de alcance. `variants.rs/.S` e as fixtures `probe.S/check.S` acompanham as features de prova atuais. [TLS Darwin](../../src/platforms/macos/thread_pointer/mod.rs) |
| `Adapted/encode/stub`, `prepare_with/adapt`, `add_linux_gates/add_svc`, `library::art_image/executable_segment/x18_sites/publish_fixed_code` | `thread_pointer/adaptation.rs` emite bytes usando plano e faixas admitidas. `linux/arch/aarch64_darwin/images.rs` possui identidades, janelas, geometria e tabela ART originais. `gates.rs` decide sítios SVC/clone/teardown e valida continuidades. `library.rs` compõe admissão de arquivo e publicação fixa pelas primitivas Darwin. Separar células e operações nativas de x18 da escolha dos sítios no perfil. O plano passa endereços já resolvidos antes de RX, com textos e stubs vivos até o último uso. [Admissão](../../src/platforms/macos/thread_pointer/library.rs) · [Emissor](../../src/platforms/macos/thread_pointer/encoding.rs) |
| `slot.S`, `cell.S`, `enter_guest_thread` e primitivas nativas de processo/sinal | `cell.S` e a parte TLV/x18 de `slot.S` permanecem em `platforms`. A porção Linux pode formar `linux_entry.S` em `linux/arch/aarch64_darwin`. A montagem precisa compartilhar as definições do quadro em tempo de compilação e instanciar cada símbolo uma única vez. Os cinco destinos Rust continuam com Linux. `platforms/macos/process.rs` conserva primitivas de status/thread, `signals/mod.rs` conserva sigaction e altstack. Se a separação do assembly falhar no oráculo de equivalência, manter o arquivo misto com o contrato explícito. [Assembly atual](../../src/platforms/macos/thread_pointer/slot.S) · [Contrato de ligação](#ligação-estática-da-ponte) |

Há uma restrição de visibilidade na extração de `library.rs`. Hoje `Reservation::with_hint` é `pub(super)` no módulo de memória e o publicador é seu vizinho dentro de `macos`. No destino, manter a escolha e a reserva de uma área auxiliar próxima em uma operação interna de plataforma acessível à integração. Essa operação devolve uma reserva com dono, valida a geometria e conserva a confirmação de alcance do ramo no emissor. `linux/memory` fornece a autorização do destino fixo. O catálogo por SHA, a política SVC e os critérios de aceitação do arquivo pertencem à integração. Isso evita tornar pública toda a API de VM apenas para mover um arquivo. [Reserva com indicação de endereço](../../src/platforms/macos/memory/mod.rs#L180) · [Uso no publicador](../../src/platforms/macos/thread_pointer/library.rs#L47)

A AET-112 materializou a separação da janela, do emissor, do catálogo canônico e das pontes Linux. A admissão Rust e a publicação permaneceram agrupadas no módulo original após a comparação da retomada de x18. [Fronteira validada](../../tasks/112-integracao-estatica-arm64.md#retomada-e-fronteira-aceita)

### APK, ZIP e ferramentas independentes

| Unidades de origem | Destino proposto e fronteira de validação |
| --- | --- |
| `Inventory/DexFile/NativeLibrary`, `abis/page_aligned`, `KNOWN_ABIS/LIBRARY_ALIGNMENT` | `package/inventory.rs` contém os valores públicos e seus métodos inerentes. `package/mod.rs` conserva reexports, `ErrorKind/ApkError` e sua conversão de erro ZIP. `inspection.rs` possui `inspect[_with_native]`, `read_file/inspect_file`, `Budget::read`, `native_abi/dex_order`, limites por entrada/total e a operação `extract_native_library`. Manter a distinção entre inventário completo e extração individual pública. [Pacote](../../src/subsystems/android/package/mod.rs) |
| `axml::{Event,Attribute,Value,StringPool}`, `manifest::{Manifest,parse}`, `dex::{DexHeader,parse,is_dex_entry}` | Continuam três interpretações independentes. AXML valida chunks, índices, UTF-8/UTF-16 e produz eventos. O manifesto interpreta atributos Android e resolve a activity. DEX confere header, checksums e nomes multidex. Preservar os testes ao lado de cada parser. O codec ZIP desconhece esses contratos. [AXML](../../src/subsystems/android/package/axml.rs) · [Manifesto](../../src/subsystems/android/package/manifest.rs) · [DEX](../../src/subsystems/android/package/dex.rs) |
| `ZipArchive<'a>/Entry/Method/ZipError` e `parse/entries/find/read` | `zip/mod.rs` mantém a fachada e o vínculo aos bytes originais. `directory.rs` recebe `find_eocd/parse_central/validate_name/check_overlaps`, assinaturas e limites do diretório. `extraction.rs` implementa `read`, Stored/Deflate, limite de expansão, tamanho e CRC. O budget agregado pertence ao pacote Android. Testes de truncamento e sobreposição acompanham o diretório, testes de limite/CRC acompanham a extração, e o construtor de fixtures conserva a visibilidade usada pelos testes do pacote. [Codec ZIP](../../src/shared/codecs/zip/mod.rs) |
| `probe_apk` e visitante de `inspect_with_native` | A mudança de módulos mantém o número de leituras atual. AET-071 pode reter o `Cow` da entrada escolhida no passo que já calcula o SHA e liberá-lo para a execução após terminar toda a validação. O visitante atual recebe `&[u8]` temporário, portanto o conteúdo inflado precisa transferir posse ou permanecer no objeto que o possui. Medir leitura única também na detecção inicial do formato do arquivo. [Tarefa existente](../../tasks/071-reuso-analise-apk.md) |
| `u16_at/u32_at/u64_at`, digest, checksums e reexecução de teste | `shared/codecs/binary` lê little-endian com tamanho previamente verificado, `shared/algorithms` calcula hashes/somas e `shared/testing` mantém o seletor exato do libtest. As regras de formato, nomes de casos e classificação de falha ficam nos consumidores. [Binário](../../src/shared/codecs/binary/little_endian.rs) · [Reexecução](../../src/shared/testing.rs) |

## Tipos, erros e técnicas Rust

### Decisões de tipos e extensão

| Conceito e dono | Representação candidata e critério de aceite |
| --- | --- |
| Endereço, offset e tamanho no loader | `ElfVaddr(u64)` e `ImageOffset(usize)` evitam somar duas bases. Um offset de arquivo e um deslocamento na reserva podem ter o mesmo número e designar dados diferentes. Validar conversão para `usize`, soma e limite contra os bytes ou a reserva corretos. Manter tamanho em bytes como `usize` local onde a unidade é inequívoca. Usar um `PageCount` privado só na fronteira em que páginas da pilha viram bytes. Testar zero, fim exclusivo e overflow. |
| Intervalo convidado e permissões | Em `linux/memory`, uma faixa verificada pode encapsular `start..end`, alinhamento da página convidada e política para tamanho zero da operação. Construí-la no ponto que hoje valida cada syscall para preservar a ordem dos erros. Os bits de pedido Linux, `ImagePurpose` e a proteção efetiva observada no Darwin têm produtores e significados distintos. Usar os enums e conversores existentes e validar bits desconhecidos no mesmo ponto. |
| Identificadores e recursos | `GuestFd(i32)` é candidato dentro de `Descriptors` e `GuestTid` no registro de threads. Validar no limite específico da syscall incluindo os sentinelas aceitos. `BorrowedFd` vincula o empréstimo ao `File` do host. `Attachment` e `Reservation` já implementam RAII. Manter `release(self) -> Result` quando a confirmação de liberação integra o oráculo. `#[repr(transparent)]` só resolve layout de um campo. Assinaturas FFI, validação e vida continuam obrigações próprias. |
| Extensão de um tipo externo | `[u8]` é um receptor concreto para um possível `LittleEndianExt` privado em `shared/codecs/binary`. Os leitores ELF, AXML e ZIP já têm funções com a mesma operação. Adotar a extensão somente se tornar mais claro onde a fatia foi validada e mantiver as regras atuais de bounds e erros. Uma migração de acesso assumidamente validado para `Option` no parser exigiria rever truncamento e mensagens em cada formato. As funções atuais atendem enquanto esse ganho não aparecer. |
| Extensões existentes e métodos inerentes | `FileExt::read_at` no caminho de descritores e `OpenOptionsExt` no carregamento de provedor já exprimem capacidades do sistema. Evitar um trait privado que apenas as repita. `NativeLibrary::page_aligned`, `Region::effective_protection` e `AddressSpace::accessible` dependem das invariantes do próprio tipo e permanecem métodos inerentes. Uma seleção de estratégia como `Plan::resolve` ocorre no preparo e produz um valor concreto. |

Para aceitar um newtype no caminho quente, verificar layout onde houver contrato externo, comparar a conversão no release e executar o mesmo ensaio antes/depois. Opções e erros internos conservam a distinção entre ausência de símbolo, falha de admissão, falha de host e retorno Linux. [Loader](../../src/subsystems/execution/loader/mod.rs) · [Cópias e pins da sessão](../../src/subsystems/linux/memory/mod.rs) · [Leitura little-endian](../../src/shared/codecs/binary/little_endian.rs)

Exemplo de uma fronteira local de conversão no carregador. Os tipos representam **endereço virtual ELF** e **deslocamento na reserva**. A reserva entrega a base hospedeira e continua responsável por tamanho, validade e liberação. O exemplo ilustra a tradução do endereço de símbolo verificado. Para RELA, `relocated_value` precisa conservar a semântica módulo 2⁶⁴ do addend assinado.

```rust
#[repr(transparent)]
#[derive(Clone, Copy)]
struct ElfVaddr(u64);

#[repr(transparent)]
struct ImageOffset(usize);

impl ElfVaddr {
    fn offset_in(self, first: Self, length: usize) -> Option<ImageOffset> {
        let delta = self.0.checked_sub(first.0)?;
        let offset = usize::try_from(delta).ok()?;
        (offset < length).then_some(ImageOffset(offset))
    }
}
```

A API usa `Option` para ausência, `Result` para falha identificável, `?` e conversão explícita. A proveniência do símbolo continua ligada à imagem validada. Um `GuestAddr` pode valer a pena entre a entrada de syscall e a verificação de faixa; eventual conversão para ponteiro exige a guarda de `AddressSpace`, permissões e reserva viva. Um `HostAddr(usize)` global que permita construir ponteiros livremente acrescentaria pouca proteção. O `FileMapping` já conserva o arquivo por `Arc<File>`; `BorrowedFd` na chamada ao host impede confundir o número Linux com o descritor Darwin. Experimentar `GuestFd` somente nesse limite se remover conversões ambíguas. [Símbolo e relocações](../../src/subsystems/execution/loader/binding.rs) · [FD emprestado](../../src/platforms/macos/memory/file.rs#L8)

Exemplo de interface de baixo custo para uma decisão já tomada durante o preparo. O tipo carrega valores de dados conferidos, sem emitir um segundo mecanismo de despacho.

```rust
struct AuditedText {
    file_offset: usize,
    byte_len: usize,
}

impl AuditedText {
    fn bytes<'a>(&self, file: &'a [u8]) -> Option<&'a [u8]> {
        let end = self.file_offset.checked_add(self.byte_len)?;
        file.get(self.file_offset..end)
    }
}
```

O construtor real ficaria privado ao módulo que confere a identidade **dos mesmos bytes** e a faixa RX. A slice emprestada não autoriza execução nem substitui a checagem de opcodes, alcance de stubs, política de destino e proteção. A evolução pode usar `impl FnOnce` no preparo como o resolvedor já usado no processo. `Drop`, `From<ZipError>`, `transpose`, `try_fold`, `Cow` e enums fechados já atendem a casos concretos. Recomenda-se manter métodos inerentes para invariantes dos próprios tipos. Uma extensão genérica sobre inteiros perde a unidade do endereço. Uma trait que apenas espelhe os métodos de VM perde o vínculo com a reserva que os autoriza. [Resolvedor](../../src/subsystems/execution/process/mod.rs) · [Conversão ZIP](../../src/subsystems/android/package/mod.rs#L96) · [Liberação do provedor](../../src/subsystems/execution/loader/mod.rs)

**Autorização.** Os contratos de link e término do worker e os dois movimentos físicos integram os lotes iniciais. O mantenedor aceitou os lotes 3 a 5 em `de3b2a4` e autorizou os lotes 6 a 11 com os critérios do plano de migração. A retenção da entrada ZIP entra na AET-071. Reservar um ADR para mudanças de falha fechada, autorização de páginas, reúso de processo, publicação dinâmica ou política de acesso. Os critérios de reversão e prova estão no [plano de migração](architecture-migration.md).
