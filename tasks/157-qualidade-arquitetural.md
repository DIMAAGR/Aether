# AET-157 — Qualidade arquitetural idiomática em Rust sobre o QGK

**Estado:** fase 1 (investigação) iniciada em 18/12/2026. Pós-M06, frente estrutural, em paralelo com a [AET-156](156-binder-jni-canonico.md) sem interrompê-la. Precedência do QGK: [ADR 083](../docs/decisions/decisoes.md#adr-083--precedência-e-integração-operacional-do-qgk). Princípios subordinados: [ADR 082](../docs/decisions/decisoes.md#adr-082--qualidade-idiomática-de-custo-zero-sobre-o-qgk) e [ADR 081](../docs/decisions/decisoes.md#adr-081--regras-permanentes-de-consolidação-e-de-dono-único).

## Pedido do mantenedor (18/12/2026)

- Elevar a qualidade de engenharia de todo o Aether com o rigor de uma aplicação bem estruturada, usando os recursos idiomáticos do Rust.
- Respeitar o QGK, as fronteiras de ABI e o desempenho.
- Buscar o máximo de DRY, coesão, segurança de tipos, encapsulamento, reúso e clareza arquitetural.
- Ferramentas candidatas: value objects e newtypes, structs com invariantes, traits para contratos reais, extension traits, generics, enums de estado e de resultado, typestate, RAII, os padrões Factory, Strategy, Adapter, Facade, State e Composition, builders com complexidade real, erros tipados e abstrações de custo zero.
- Procurar:
  - obsessão por primitivos;
  - validações e conversões repetidas;
  - booleanos combinados como estado;
  - strings e números mágicos;
  - parâmetros relacionados soltos;
  - estruturas e módulos pouco coesos e acoplamento;
  - regras de autorização e identidade repetidas;
  - implementações parecidas sem contrato comum;
  - recursos manuais sem RAII;
  - estados inválidos representáveis;
  - código procedural repetido;
  - violações de fronteira.
- Não importar mecanicamente Dart, Java ou Clean Architecture.
- Não criar trait para toda struct, gerenciador global, heap, `dyn`, lock, wrapper ou cópia só para cumprir um padrão.
- O QGK continua sendo a arquitetura. Os padrões só melhoram a implementação dele.

## Complemento do mantenedor (18/12): o QGK em primeiro lugar

- O objetivo principal é uma implementação mais madura do QGK. Rust idiomático e menos duplicação são meios.
- Cada refatoração relevante demonstra, antes e depois, que a aderência ao QGK foi preservada ou melhorada.
- Mudança de semântica do QGK fica numa proposta separada, que depende de aprovação explícita.
- Duas auditorias são exigidas:
  1. aderência operacional por subsistema;
  2. matriz de integração operacional.
- Também são exigidos testes arquiteturais e comportamentais que detectem regressões.

### Auditoria de aderência por subsistema (fase 1)

Campos por capacidade:

- identidade, dono e autoridade, escopo, geração;
- resolução, preparação e prontidão (Await);
- aquisição e retirada pelo consumidor (Couple e Gate OUT);
- execução direta;
- política de permanência;
- liberação física (Free);
- invariantes garantidas por tipos e invariantes ainda verificadas em execução;
- partes do QGK que ainda só existem na documentação.

A ordem de leitura acompanha o método abaixo.

### Matriz inicial de integração operacional (leitura de código e evidências já registradas; a fase 1 completa)

| Capacidade e dono | Estado | Mecanismos QGK existentes | Falta | Prova |
|---|---|---|---|---|
| Processo filho · `core/app/supervisor.rs` e `platforms/macos/process.rs` | Integrada | Gate IN no spawn com posse exclusiva de `Child`. Await por `NOTE_EXIT` em kqueue privado com prazo. OUT e Free na coleta, com RAII da fila. | Inspeção sem evento | AET-130, checkpoint 1 |
| Fila Binder do cliente · `binder/parcel.rs` (`Endpoint`) e `node_refs.rs` (`NodeHold`) | Integrada | Espera por evento fora da trava. Drenagem separa a saída do titular das confirmações `BR_*`. Largar uma cópia cancela só a espera local. | Medir FDs retidos quando todos desistem | AET-130, checkpoint 2, e testes de `parcel.rs` |
| Observador de energia · `android/health` | Integrada (submódulo) | O primeiro assinante prepara. Aquisição e aviso de morte vêm antes da publicação. A saída retira um assinante. A última saída libera. | Reativação medida | AET-130, checkpoint 3 |
| Conexão VSync · `display/vsync.rs` | Integrada (recurso) | Vagas limitadas, pedido único, devolução em `Drop`. | Geração de janela (AET-119) | AET-125, auditoria por nível |
| Domínio Binder · `binder/domain.rs` (`install_context`, `revoke`) | Parcial | Exclusividade com um vencedor. A revogação retira a prontidão. | Posse do ambiente por geração, consumidores concorrentes, retirada sem reúso de credencial | AET-125 |
| artd · `core/app/activity/artd.rs` | Parcial | Ativação por demanda com geração, coleta e reativação | Cancelamento individual, prazo por solicitante | AET-125 e AET-148, build 7 |
| Janelas e foco · `display/window_authority.rs` e `surface_flinger.rs` | Parcial | Autoridade por display, trincas com RAII, foco consumido uma vez | Gerações de sessão, janela e display, transferência do WMS | AET-119 |
| Volume e diretório privado · `linux/descriptors/{volume, private_directory}.rs` | Parcial | Trava exclusiva por ambiente, duplicata herdada, identidade por inode | Concessão por app como valor com geração (Q6) | AET-148, build 31 |
| Seleção do produto e admissão · `core/app/activity/{catalog, visual_request}.rs` | Parcial | Autoridade do Core antes dos workers (ADR 077), recibo por geração | Concessão tipada consumida por referência | ADR 077 e AET-130 |
| JNI do framework · `android::runtime` | Em integração | Gate IN no Core (papel resolvido uma vez). Couple em `JNI_OnLoad` com dono único. Execução direta. OUT e Free no fim do processo. | Inventário de natives em execução (I0) | AET-156 |
| Política de áudio · `android/audio` | Parcial | Fila única por sessão. A retirada libera callbacks e verifica a revogação. | Gatilho de demanda no Core, sem ler logs | AET-130 |
| Serviços Java do SystemServer | Não integrada | Upstream em bloco | Prontidão por operação e aquisição por consumidor | AET-125, item 9 |

**Mecanismos reutilizáveis:**

- RAII com `release(self)`: `Reservation`, `LoadedImage`, `Attachment`, vaga de VSync.
- Espera Darwin por evento: kqueue de saída e de escrita em `platforms/macos`.
- Exclusividade com um vencedor: `install_context`.
- Drenagem: `NodeHold`.
- Sinal compartilhado com cancelamento local: `Endpoint`.
- Eventos de ativação (`activation.jsonl`, `child_sample.rs`), que são a fonte atual do QGK Inspector.

**Ainda não materializados no código:**

- concessão por consumidor como valor com geração (Q6);
- `Try` com retorno imediato garantido;
- `Retain` com orçamento;
- contrato de inspeção publicado pelo dono, sem custo sem observador. Este último se coordena com a AET-165 do branch do Studio, sem editar aquele worktree.

### Coordenação com a AET-165 e DRY no próprio QGK (pedido de 18/12)

**Divisão de papéis.**

- A AET-157 fortalece a implementação operacional dentro de cada dono.
- A [AET-165](../../aether-studio/tasks/165-contrato-gates.md) (branch `interfaces/studio`, preservada e sem edições daqui) observa essa implementação real. Ela não simula estados nem cria uma segunda fonte de verdade.
- O ponto de contato é um contrato de inspeção **publicado pelo dono**, com os campos que a AET-165 pede: estado, consumidores, política, recurso, geração e motivo de retenção. Hoje o Inspector deriva estados de `activation.jsonl`, e um gate sem evento aparece como não observado.
- Coordenação: o formato do valor inspecionado é definido aqui, no dono, e versionado. A AET-165 consome. Mudanças nos dois lados passam pelo mantenedor.

**Linha de base da duplicação no QGK:**

- a geração aparece em 20 arquivos de `src`, como `u64` (8), `u32`, `i32` e `AtomicUsize`, sem tipo comum;
- os clientes são coleções locais (`Vec<Client>` no lmkd, `BTreeMap` no áudio e em `window_authority`);
- os estados são `enum`s locais (`Phase`, `State`, `BootStatus`, `DeathState`).

**Tipos comuns candidatos.** Ficam em `core/foundation`, que pelo RULES é o lugar de "identidades, estados e invariantes de propriedade". São vocabulário compartilhado, sem autoridade.

| Tipo | Invariante | Quem continua dono |
|---|---|---|
| `Generation` (newtype, monotônico, só comparável e avançável pelo dono) | Uma concessão antiga não vale numa geração nova. Não há aritmética livre nem mistura com PID ou UID. | Cada capacidade mantém o próprio contador |
| `Scope` (`enum`: global, processo, sessão, execução, sob demanda, conforme QGK §13) | O escopo é declarado e não deduzido | O dono declara o seu |
| `Participation<'o, O>` (guarda RAII genérico; o dono implementa um método de retirada) | Cada Couple tem exatamente um Gate OUT, também em erro e em pânico. OUT não é Free. | O dono decide Free e retenção após o OUT |
| `Readiness` e `Permanence` (`enum`s de estado da geração e de política, conforme QGK §5) | Pronto não é autorizado. Retido tem orçamento. | O dono transita |
| `Inspection` (valor puro, montado sob pedido) | Leitura não concede posse nem ativa a capacidade. Custo zero sem observador. | O dono preenche. A AET-165 consome. |

Não entram: registro, gerenciador, `dyn` ou lock compartilhado. Os tipos são genéricos e monomorfizados. Cada dono continua com sua trava e sua decisão.

**Adoção.** Um dono por vez, a partir das linhas integradas da matriz (supervisor, fila Binder, observador de energia, VSync). Para cada adoção:

- testes de dois consumidores, último OUT e geração antiga recusada;
- inspeção dormente sem ativação;
- release do caminho quente comparado antes e depois.

### Testes arquiteturais e comportamentais

| Teste | Garante | Estado |
|---|---|---|
| `single_owner.py` | Um único dono por símbolo exportado em cada papel (ADR 080) | Existe (AET-156) |
| `android::runtime` (unitários) | Cada integração tem digest, caminho e linha RX/RELRO admitida | Existe (AET-156) |
| Produção sem `tests/` | Nenhum `include_str!`, `#[path]` ou caminho de `tests/` em `src`, com lista de exceções que só diminui | A criar (Q3, AET-148) |
| Direção das dependências | Sem import proibido entre pilares (RULES) | A criar |
| Dois consumidores e último OUT | Por capacidade integrada: a saída de um preserva o outro e Free só ocorre depois do último | Parcial (vários donos), completar por linha da matriz |

## Método

Para cada pilar (`core`, `subsystems`, `interfaces`, `platforms`, `shared`) e para o laboratório que ainda carrega produção (`tests/differential/m03.rs`, AET-148):

1. **Medir antes:** repetição de literais, de validações e de sequências; tamanho e coesão dos módulos; arestas proibidas.
2. **Registrar cada oportunidade com os dez campos:** problema, arquivos, duplicação, recurso Rust, invariante, dono, impacto na manutenção, custo de execução e memória, testes, prioridade e dependências.
3. **Medir o custo de cada mudança.**
   - No caminho quente (syscalls, Binder, JNI, memória, sinais): comparar o release antes e depois e inspecionar o código gerado quando a mudança tocar layout ou chamada. A mudança só entra sem custo adicional mensurável.
   - Fora dele, basta mostrar que não há alocação nem despacho novos.
4. **Executar** em incrementos dentro das tarefas donas: AET-156 para o runtime, AET-148 para a sessão, e esta tarefa para o restante. Seguir o ADR 075, com testes junto do dono.

## Linha de base (18/12, HEAD daf2098f)

| Medida | Valor |
|---|---:|
| Literais de SHA-256 em hexadecimal em `m03.rs` / `src` | 129 / 96 |
| `publish_readonly_file` / `publish_filesystem` / `publish_file_relro` em `m03.rs` | 52 / 33 / 17 |
| Abertura `Artifact::Library` com digest literal em `m03.rs` | 17 |
| Variáveis de ambiente `AETHER_TEST_*` distintas em `m03.rs` / `src` | 55 / 49 |
| `#[allow(dead_code)]` em `src` | 2 |
| Maiores módulos (linhas) | `descriptors/private_directory.rs` 2.358 · `descriptors/mod.rs` 1.764 · `descriptors/volume.rs` 1.729 · `binder/parcel.rs` 1.642 · `binder/context_transport.rs` 1.634 |

## Oportunidades iniciais

### Q1 · Digest como valor tipado

- **Problema.** Os digests circulam como `&str` hexadecimal. A validação (64 dígitos minúsculos) e a conversão são repetidas na abertura (`Artifact::open`), nos locks e na busca de RELRO (`art_file_relro(digest)`). Um erro de digitação só aparece em execução.
- **Arquivos.** `core/app/worker/artifact.rs`, `linux/arch/aarch64_darwin/library.rs` e `art-images.tsv`, `m03.rs` e os leitores de lock em `core/app/activity`.
- **Duplicação.** 225 literais, conversões hexadecimais em vários leitores e comparações de texto.
- **Recurso.** Newtype `Sha256([u8; 32])` com construtor `const fn` que decodifica o literal em compilação e um parser de lock que devolve `Result`.
- **Invariante.** Todo digest tem 32 bytes válidos, e a comparação é de bytes.
- **Dono.** `shared/algorithms` para o tipo, consumidores sem mudança de contrato.
- **Impacto.** Erros de digitação viram erro de compilação, e as conversões desaparecem.
- **Custo.** Nenhum em execução: 32 bytes por valor, sem heap.
- **Testes.** Literal inválido rejeitado em compilação (`compile_fail` em doc test), parser de lock com linha truncada, igualdade com o `sha2`.
- **Prioridade.** Alta. Depende de nada e destrava Q2.

### Q2 · Publicação de biblioteca convidada como operação de domínio

- **Problema.** A sequência "abrir verificado → publicar somente leitura → publicar filesystem → publicar RELRO" é repetida à mão. Os intervalos de RELRO às vezes vêm de literais (`0x8000..0xc000`) e às vezes do catálogo. Duas fontes para o mesmo fato.
- **Arquivos.** `m03.rs` (17 sequências), `subsystems/linux/mod.rs` e `art-images.tsv`.
- **Recurso.** Uma função de domínio `publish_library(guest, host, Sha256, fs)` que consulta o RELRO do catálogo pelo digest e falha se a linha não existir. Uma única fonte de RELRO.
- **Invariante.** Nenhuma biblioteca é publicada sem digest verificado e sem linha de RELRO e RX admitida. A ordem das publicações é fixa.
- **Dono.** `subsystems/linux` publica, `core/app/worker` compõe.
- **Custo.** Igual ao atual, porque são as mesmas chamadas.
- **Testes.** Digest sem linha no catálogo, arquivo trocado, ordem de publicação.
- **Prioridade.** Alta, junto do I1 da AET-156.

### Q3 · Papel do processo em vez de combinações de booleanos

- **Problema.** O worker deduz o papel a partir de cerca de 30 booleanos (`queue_probe`, `server_bootstrap_probe`, `activity_thread_probe`, `probe_app`…) combinados com `||` e `&&`, mais 55 variáveis `AETHER_TEST_*`. Combinações inválidas são representáveis. O SystemServer público é um modo de prova.
- **Arquivos.** `m03.rs:1454–1831`, `core/app/activity/{managed, installer, app_worker}.rs`.
- **Recurso.** Um `enum` fechado de papel (SystemServer, instalador, app visual, app), com dados por variante, resolvido uma vez. A lista de integrações JNI fica estática por papel (`android::runtime::profile`). Os modos do LAB ficam num `enum` próprio do driver diferencial.
- **Invariante.** Um processo tem exatamente um papel. As capacidades de cada papel são fixas em compilação, e o caminho público não depende de variável de teste.
- **Dono.** `subsystems/android/runtime` para o perfil, `core/app` para a composição.
- **Custo.** Zero: `match` estático.
- **Testes.** Cada papel publica exatamente sua lista, o LAB continua igual, e um papel desconhecido é recusado.
- **Prioridade.** Alta. É a AET-156 (B2 e B3) junto com a AET-148.

### Q4 · Caminho convidado e descritor como newtypes

- **Problema.** Os caminhos convidados são `&[u8]` ou `&str` livres (`publish_readonly_file(path: &[u8], …)`). O fd convidado, o fd do host, o PID e o UID circulam como `i32` ou `u32` em vários limites. A proposta de arquitetura já registrava `GuestFd` e `GuestTid` como candidatos.
- **Arquivos.** `subsystems/linux/{mod.rs, descriptors/*}` e `subsystems/android/binder/*`.
- **Recurso.** Newtypes `#[repr(transparent)]` (`GuestPath<'a>`, `GuestFd`, `GuestPid`, `AndroidUid`), validados no limite da syscall ou da concessão.
- **Invariante.** Um número do convidado não é usado como recurso do host, e um caminho publicado é absoluto e normalizado.
- **Custo.** Zero, pelo layout transparente. Conferir no release do caminho de syscall.
- **Testes.** Caminho relativo ou com `..`, fd reutilizado, UID trocado.
- **Prioridade.** Média. Seguir por módulo, começando pela publicação (Q2).

### Q5 · Módulos de descritores com baixa coesão

- **Problema.** `descriptors/private_directory.rs` (2.358 linhas), `mod.rs` (1.764) e `volume.rs` (1.729) concentram tabela, ProcFS, volume, diretório privado e concessões.
- **Recurso.** Divisão por responsabilidade com a mesma fachada (`mod.rs`). Typestate para a concessão de diretório (aberto → concedido → revogado) onde a ordem é hoje verificada em execução.
- **Invariante.** Uma concessão revogada não pode ser usada, e o fechamento acontece uma única vez.
- **Custo.** Zero, porque o typestate usa marcadores de tamanho zero.
- **Testes.** Os existentes, mais o caso de uso após revogação rejeitado em compilação.
- **Prioridade.** Média. Depende da leitura completa na fase 1.

### Q6 · Regras de identidade e autorização repetidas

- **A investigar.** Verificação de UID, PID, geração e assinatura no domínio Binder, no volume, na prontidão visual (`visual_request.rs`), no catálogo e nos serviços.
- **Recurso candidato.** Valor `Grant` com geração, emitido por um único dono e consumido por referência. Sem registro global.
- **Prioridade.** A definir na fase 1.

## Plano

| Fase | Conteúdo |
|---|---|
| 1 | Leitura por pilar: `core` e `interfaces`, depois `subsystems/linux`, `subsystems/android`, `platforms` e `shared`. Completar a tabela de oportunidades com os dez campos. Cruzar com a [auditoria de origem](../docs/research/architecture-audit.md) e com a [proposta](../docs/research/architecture-proposal.md) para não repetir decisões já tomadas. |
| 2 | Ordenar por prioridade e dependência e distribuir entre as tarefas donas. Atualizar RULES e ADRs com os princípios aprovados. |
| 3–5 | Incrementos com testes junto do dono, medida de custo no caminho quente e matriz por lote (ADR 075). |

## Critérios de conclusão

- [ ] Tabela de oportunidades completa nos cinco pilares, com os dez campos.
- [ ] Q1 a Q3 implementados com testes e sem custo adicional medido.
- [ ] Nenhum literal de digest fora de lock ou de `const` tipada. Nenhuma variável de teste no caminho público.
- [ ] Princípios no RULES e no ADR 082, e decisões novas registradas.
- [ ] Baseline M00 verificada no encerramento.

## Subtarefas

- [x] Tarefa, linha de base e oportunidades iniciais Q1–Q6 (18/12).
- [x] Princípios do mantenedor no ADR 082 e no RULES (18/12).
- [x] Precedência e integração do QGK no ADR 083 e no RULES. Matriz inicial de integração (18/12).
- [ ] Auditoria de aderência por subsistema com os campos acima.
- [x] Coordenação com a AET-165 e tipos comuns do QGK propostos (18/12).
- [ ] Contrato de inspeção versionado com a AET-165 e primeira adoção de `Generation` e `Participation` num dono integrado.
- [ ] Testes arquiteturais "produção sem `tests/`" e "direção das dependências".
- [ ] Fase 1 por pilar.
- [ ] Q1, Q2 e Q3 junto do lote B da AET-156.
