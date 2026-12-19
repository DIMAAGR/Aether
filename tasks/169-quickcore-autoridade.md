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

## Fase 1 — investigação (sem alterar implementação)

- [ ] Q1. **Mapa de responsabilidades.** Para cada classe do `closure.tsv` e cada serviço iniciado no perfil atual (128 no build 54), registrar:
  - os contratos que os apps veem (serviço Binder, AIDL, intents, broadcasts, propriedades, arquivos);
  - o estado que o serviço possui;
  - os consumidores reais nas cinco operações e no catálogo da AET-154.
- [ ] Q2. **Mapa de estado e autoridade.** Para cada estado, como pacotes, permissões, AppOps, tarefas, janelas, configurações, contas e usuários, registrar:
  - o dono atual;
  - os leitores e escritores;
  - os arquivos persistentes.
  
  Esse mapa é a base da regra de dono único durante a coexistência.
- [ ] Q3. **Destino por responsabilidade**, nas quatro classes do ADR 085, com motivo, alternativa e prova necessária. Mapear as seis classes da AET-168 para as quatro do ADR 085:
  - "compatibilidade fundamental" → Aether;
  - "Rust" → Aether;
  - "macOS" → hospedeiro;
  - "sob demanda" → QGK;
  - "indisponível" → omissão por contrato;
  - "transitória" → depende do caso.
- [ ] Q4. **Fronteira de apresentação aos apps.** Como um serviço que deixa de ser Java no SystemServer continua visível com o mesmo nome, descritor e semântica Binder. Opções a comparar: endpoint Binder servido em Rust pelo broker, processo próprio e adaptador Java fino. Questão aberta do ADR 085.
- [ ] Q5. **Reúso de código upstream como biblioteca** dentro de uma autoridade do Aether (por exemplo, o parser de pacotes ou a política de permissões), com licença, dependências e tamanho. Questão aberta do ADR 085.
- [ ] Q6. **Ordem de migração** por operação, do menor fecho ao maior, com o custo medido (AET-168) e o risco de cada uma. A unidade é a operação inteira (ADR 077).
- [ ] Q7. **Referência diferencial:** como rodar a mesma operação contra a produção sem SystemServer e contra o original em sessões separadas, e quais casos da suíte diferencial comparam as duas.

## Fase 2 — plano integral (depois da fase 1)

Tarefas filhas por operação, cada uma com:

- comportamento atual e esperado;
- dono e estado transferidos;
- Gate IN e Gate OUT da troca;
- controles negativos;
- casos diferenciais contra a referência;
- critério de reversão.

Roadmap, grafo e matriz de compatibilidade atualizados.

## Critérios de saída

- Cada responsabilidade do SystemServer com destino registrado e justificado.
- Nenhum estado com duas autoridades em qualquer etapa da migração.
- Os aplicativos do catálogo executam em produção sem o SystemServer original, com a suíte diferencial comparando contra a referência no laboratório.
- A baseline M00 e as regressões dos marcos anteriores preservadas.

## Riscos

- Subestimar dependências implícitas (callbacks, broadcasts, reflexão, JNI) entre serviços. Mitigação: retirar uma operação por vez sob diferencial, como no ADR 077.
- Trocar o monólito por um coordenador Rust global. Mitigação: autoridades por subsistema e QGK, nunca um "SystemServer em Rust".
- Divergência comportamental invisível aos testes atuais. Mitigação: casos diferenciais por contrato antes de cada transferência.
