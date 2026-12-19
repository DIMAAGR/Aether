# AET-169 — QuickCore como autoridade fundamental do ambiente hospedado

**Estado:** fase 1 (investigação) aberta em 19/12/2026. Decisão: [ADR 085](../docs/decisions/decisoes.md#adr-085--quickcore-como-autoridade-fundamental-do-ambiente-hospedado). Subordinada ao [ADR 083](../docs/decisions/decisoes.md#adr-083--precedência-e-integração-operacional-do-qgk) e aplicada pelo método de transição do [ADR 077](../docs/decisions/decisoes.md#adr-077--autoridade-do-quickcore-por-operação). Frente estrutural de longo prazo do Pós-M06. Não amplia o escopo de builds já em andamento.

## Pedido do mantenedor (19/12/2026)

- O QuickCore é o núcleo operacional do Aether, não uma infraestrutura auxiliar subordinada ao SystemServer.
- Não reimplementar o SystemServer em Rust. Identificar, preservar e implementar os contratos Android que os aplicativos usam, numa arquitetura própria orientada pelo QGK e pelo hospedeiro.
- O Aether não administra um aparelho Android completo. O que o hospedeiro já faz continua sob a autoridade dele.
- Cada responsabilidade do SystemServer vai para um destino: Aether (QuickCore ou autoridade de subsistema), hospedeiro, sob demanda pelo QGK, ou omissão por contrato de compatibilidade correto.
- O SystemServer original fica como referência diferencial, com coexistência controlada e execução independente.
- Nenhuma duplicação de autoridade sobre o mesmo estado.
- A produção final executa os aplicativos sem o SystemServer original. Ele pode continuar no laboratório.
- O QuickCore é concebido para o Aether, não para reproduzir a arquitetura interna do Android.

## Insumos existentes (não refazer)

| Insumo | Conteúdo | Uso aqui |
|---|---|---|
| [closure.tsv](evidencias/125/closure.tsv) (AET-116/125) | 146 classes do SystemServer, alcance por operação (instalar, resolver, executar, apresentar, encerrar) e destinos propostos: 97 upstream por precaução, 18 hospedeiro, 14 Rust, 15 elimináveis, 2 fronteiras de processo | Ponto de partida do inventário. Os 97 "upstream" precisam de novo destino, porque o upstream só fica como transição |
| [AET-168](168-auditoria-servicos-system-server.md) | Custos medidos do SystemServer ocioso, threads mortas, reconectores e classificação inicial | Medição e classificação dos itens com custo ou falha |
| [AET-119](119-substituicao-seletiva-componentes.md) | Autoridade nativa de janelas em Rust, parcial | Primeiro caso concreto de transferência de autoridade |
| [AET-125](125-qgk-servicos-sob-demanda.md), [AET-130](130-consolidacao-qgk.md) | Catálogo local do QuickCore, seleção antes dos workers, concessões por geração | Mecanismos do QGK já existentes para Gate IN e retirada |
| [AET-156](156-binder-jni-canonico.md) | Um JNI canônico por processo | Base de compatibilidade do lado do app, que não muda |

## Complemento do mantenedor (19/12/2026)

[ADR 085, complemento](../docs/decisions/decisoes.md#adr-085--quickcore-como-autoridade-fundamental-do-ambiente-hospedado):

- **QuickCore mínimo** coordenando autoridades distribuídas, sem correspondência obrigatória de serviço Android para serviço Rust.
- **Ordem de preferência:** autoridade existente do Aether, hospedeiro, Rust direto e upstream isolado com vantagem demonstrada.
- **Três regimes:** Híbrido, SystemServer e QuickCore, com a baseline histórica à parte.
- **Execução em lote** nas etapas A–G.
- **Branch dedicado** para a implementação.

A unidade de investigação é a **responsabilidade**, não a classe nem o serviço. Esta é a tarefa coordenadora única do objetivo.

Classes de responsabilidade usadas na matriz:

- fundamental do QuickCore;
- já exercida por autoridade do Aether;
- do hospedeiro;
- sob demanda;
- contrato Android com fachada de compatibilidade;
- legitimamente indisponível;
- infraestrutura interna dispensável do SystemServer;
- exige investigação.

Tipos de dependência distinguidos em cada responsabilidade:

1. necessária aos aplicativos;
2. necessária aos contratos fundamentais do ambiente hospedado;
3. existe só porque usamos o SystemServer original;
4. desaparece quando outra responsabilidade passa ao QuickCore.

## Etapa A — investigação integral (sem alterar implementação)

- [ ] A0. **Baseline imutável** do build atual (55): binários, bibliotecas, manifests, configurações, fixtures e evidências de desempenho, com digests e um lote de medição fixado.
- [ ] A1. **Auditoria das otimizações existentes**, cada uma classificada como reutilizável integralmente, reutilizável com adaptação, específica do SystemServer, dispensável ou dependente de investigação. Itens: Binder e Parcel, JNI canônico, deduplicação de bibliotecas e autoridades, carregador ELF, TLS, memória, execução ARM64, renderização e Metal, latência, confinamento, armazenamento, threads, encerramento ordenado e integração ao QGK.
- [ ] A2. **Inventário das responsabilidades** (Q1), cobrindo as 146 classes, os serviços iniciados e os contratos fora do mapa estático. Para cada uma: responsabilidade real, contratos públicos e internos, consumidores diretos e indiretos, dependências (Java, JNI, Binder, ART, nativas, Linux), papel na inicialização, execução e encerramento, estado persistente e integridade, identidade e autorização, custos, autoridade equivalente no Aether, capacidade equivalente no macOS e necessidade real.
- [ ] A3. **Consistência da coluna `iniciado_b54`.** A primeira passagem só reconheceu os serviços iniciados por `SystemServiceManager: Starting`. Os construídos diretamente (por exemplo `PackageManagerService`, `ActivityManagerService` e `WindowManagerService`) aparecem como "não", e isso está errado. É preciso separar os serviços realmente não iniciados dos não identificados pelos marcadores.
- [ ] A4. **Dependências invisíveis ao fecho estático:** chamadas internas entre serviços, JNI, reflexão, callbacks, broadcasts, contratos Binder e AIDL, e trabalho assíncrono e agendado (jobs, alarmes, handlers). Nenhuma classe fica "sob demanda" ou "dispensável" só por não aparecer nas cinco operações.
- [ ] A5. **Revisão dirigida** das responsabilidades de permissões, integridade, concessões de URI, identidade, notificações, áudio, armazenamento e tarefas em segundo plano.
- [ ] A6. **Contratos usados por aplicativos fora do catálogo** (SDK público e AIDL), além dos que as fixtures exercitam.
- [ ] A7. **Mapa de estado e de donos** (Q2): leitores, escritores e persistência por estado, como base do dono único no regime Híbrido.
- [ ] A8. **Custos por responsabilidade:** CPU, memória, threads, wakeups e Binder, com os instrumentos da AET-168 e a contagem Binder sob demanda.
- [ ] A9. **Host Native First por domínio:** áudio e multimídia, câmera, energia, temperatura, armazenamento, janelas e displays, entrada, notificações, localização, rede, estatísticas, gerenciamento de aplicativos, processos e ciclo de vida de atividades.

## Etapa B — projeto completo

- [ ] B1. Arquitetura do QuickCore e fronteiras das autoridades dos subsistemas, com a composição pelo QGK (Gate IN, Await, Couple, Execute, Gate OUT, Free, Retain e Trim, identidade e geração, consumidores, prontidão, inspeção, revogação).
- [ ] B2. Matriz de responsabilidades: contratos preservados, responsabilidades eliminadas, autoridades reutilizadas e fachadas de compatibilidade.
- [ ] B3. Apresentação dos serviços aos apps (nome, descritor e semântica Binder), a questão aberta do ADR 085.
- [ ] B4. Seleção explícita e isolada dos três regimes, sem condicionais espalhadas, com os mesmos insumos.
- [ ] B5. Plano integral de implementação, ordem de dependência, commits por conjunto de responsabilidades, riscos e estratégia de reversão.
- [ ] B6. Reavaliação das tarefas coordenadas (AET-125, 146, 148, 149, 153, 154, 156, 157, 165, 168) diante da arquitetura definitiva.
- [ ] B7. Matriz de validação e de desempenho: as métricas do pedido nos três regimes, os controles negativos e o custo do primeiro uso.

## Etapa C — implementação integral em lote (branch dedicado)

- [ ] C1. Responsabilidades do escopo da migração, reutilizando as autoridades existentes e integradas ao QGK.
- [ ] C2. Os três regimes e a seleção explícita.
- [ ] C3. Instrumentos de comparação sob demanda.
- [ ] C4. Só verificações rápidas: `cargo check`, clippy e testes unitários locais.

## Etapas D a G — validação, correção, revalidação e desempenho

- [ ] D. Primeira bateria integrada, com todas as falhas coletadas e classificadas.
- [ ] E. Correções em lote por causa compartilhada, sem soluções específicas de fixture.
- [ ] F. Revalidação seletiva e depois matrizes completas (ADR 084, controles negativos e M00).
- [ ] G. Comparação intercalada dos três regimes, com medianas, percentis e dispersão, e com os ganhos separados por origem.

## Resultados da etapa A

### Q1 — primeira passagem (19/12)

Tabela: [responsabilidades-q1.tsv](evidencias/169/responsabilidades-q1.tsv). Ela traz as 146 classes do `closure.tsv` com:

- se o serviço foi iniciado no build 54 (127 dos 128 serviços iniciados estão no mapa);
- as operações que alcançam a classe;
- o custo de fases de boot medido;
- um destino preliminar pelo ADR 085.

| Destino preliminar | Classes | Origem |
|---|---|---|
| Aether (autoridade Rust) | 14 | Candidatos `rust` da AET-125 |
| Aether (fronteira de processo) | 2 | `Installer` (installd) e `LockSettingsService` (credenciais) |
| Hospedeiro | 18 | Candidatos `host` |
| Omissão por contrato | 15 | Candidatos `eliminavel` |
| Sob demanda (QGK) | 90 | `upstream` que nenhuma das cinco operações alcança |
| A decidir, no caminho de uma operação | 7 | `upstream` alcançados: `AlarmManagerService`, `DevicePolicyManagerService`, `InputMethodManagerService`, `PackageInstallerService`, `PermissionPolicyService`, `StagingManager` e a base `SystemService` |

**Ressalva de método.** O alcance vem do fecho estático das raízes declaradas, como registrado na AET-116. JNI, reflexão, Binder, callbacks e broadcasts podem criar dependências que ele não vê. "Sob demanda" é, portanto, um candidato, não uma decisão. Cada item precisa de um consumidor medido (ou da ausência medida dele) antes de mudar de destino. O próximo passo do Q1 cruza a tabela com os consumidores Binder reais por operação: a contagem Binder sob demanda da AET-168 é o instrumento.

## Critérios de saída

- Cada responsabilidade do SystemServer com destino registrado e justificado.
- Nenhum estado com duas autoridades em qualquer etapa da migração.
- Os aplicativos do catálogo executam em produção sem o SystemServer original, com a suíte diferencial comparando contra a referência no laboratório.
- A baseline M00 e as regressões dos marcos anteriores preservadas.

## Riscos

- Subestimar dependências implícitas (callbacks, broadcasts, reflexão, JNI) entre serviços. Mitigação: retirar uma operação por vez sob diferencial, como no ADR 077.
- Trocar o monólito por um coordenador Rust global. Mitigação: autoridades por subsistema e QGK, nunca um "SystemServer em Rust".
- Divergência comportamental invisível aos testes atuais. Mitigação: casos diferenciais por contrato antes de cada transferência.
