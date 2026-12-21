# AET-116 — Coordenar otimizações medidas nas trilhas existentes

**Marco de aceite** · [M16](../docs/roadmap/roadmap.md#provas-incrementais)

[Critérios de consolidação](../docs/research/consolidacao-pos-m06.md#saída-do-pós-m06) · Acompanhar o grafo das AET-134 a 147. Cada redução requer validação própria antes da integração.

Cruzar [ofertas e callbacks](evidencias/125/README.md) por geração. Separar a eliminação de trabalho da variação de carga e observar dependências internas antes de retirar outros serviços.

[Medições de referência](evidencias/043/README.md) · Atribuir a espera observada ao supervisor e separar o custo inclusivo da criação do PackageManager.

**Dependências** — AET-043 gráfica e casos iniciais da AET-118. AET-071 e AET-095 a 102 conforme causa.

**[Consolidação pós-M06](../docs/research/consolidacao-pos-m06.md)** — Evitar que runner, ART, PackageManager e serviços contabilizem o mesmo ganho. Classificar por custo exclusivo, impacto na abertura e risco. Comparar eliminar, adiar, paralelizar, reutilizar ou manter cada operação.

**Aceite e reversão** — Entregar por hipótese o dono, stack, consumidor, custo evitável e ganho medido. Conferir W^X, identidade de artefatos e invalidação. Isolar a reversão por alteração, preservando a referência de cada trilha. Aplicar os controles comuns de segurança, lote e evidência do plano.

**Prioridade vigente pelo [ADR 069](../docs/decisions/decisoes.md#adr-069--fechamento-funcional-e-segunda-campanha).** Preservar a baseline e corrigir regressões agora. Executar a segunda campanha da [AET-130](130-consolidacao-qgk.md) após M06 e antes de M07.


**Estado** — Coordenação gráfica em andamento após M06.


## Sequência de trabalho

Antes do M06 só se preservam as evidências da execução e as regressões. Após o M06 e antes do M07, cruzar o caminho crítico da AET-043 com a AET-125. Manter AET-095 concluída. Retomar pendências de AET-096 e AET-097 e selecionar AET-071 ou AET-098 a AET-102 somente com custo atribuído ao runner, ART ou análise do APK. A coordenação não bloqueia o M05.

## Entrega do lote 13

Cada hipótese entra na tarefa existente abaixo. Usar o release do lote estrutural como candidato apenas se a mudança realmente atingiu o custo medido.

## Critérios de conclusão e validação

Executar o conjunto A e os conjuntos da operação. Registrar controle, dispersão, trabalho equivalente, RSS/footprint e critério de parada. Reverter a alteração de desempenho independentemente da organização de arquivos.

Executar e registrar os conjuntos aplicáveis do [plano A–F](../docs/research/architecture-migration.md#validações-reproduzíveis) e a [baseline M00](../docs/engineering/baseline-m00.md). O [mapa de responsabilidades](../docs/research/architecture-proposal.md#árvore-proposta-e-destinos) fixa as fronteiras.

## Subtarefas

Checklist derivado em 19/12/2026 dos critérios desta tarefa e dos resultados já registrados abaixo. Marcado só o que tem evidência no próprio arquivo. O texto original foi preservado. 2/8 concluídas.

- [x] S1. Mapa transitivo das 146 classes e 223 relações do DEX ([closure.tsv](evidencias/125/closure.tsv)).
- [x] S2. Ordem da campanha do Counter fixada a partir da AET-133.
- [ ] S3. Cruzar ofertas e callbacks por geração, separando eliminação de trabalho de variação de carga.
- [ ] S4. Atribuir a espera ao supervisor e separar o custo inclusivo da criação do PackageManager.
- [ ] S5. Classificar cada operação (eliminar, adiar, paralelizar, reutilizar, manter) por custo exclusivo, impacto e risco. Coordenado agora pela [AET-169](169-quickcore-autoridade.md) A1/A8.
- [ ] S6. Impedir que runner, ART, PackageManager e serviços contabilizem o mesmo ganho ([AET-169](169-quickcore-autoridade.md) etapa G).
- [ ] S7. Executar o conjunto A e os conjuntos da operação com controle, dispersão, RSS/footprint e critério de parada.
- [ ] S8. Reversão isolada por alteração, conferindo W^X, identidade de artefatos e invalidação.

## Unidade de rollback

Reverter a otimização na tarefa que a implementou, preservando a organização.

Matriz estática da ADR 077. Fixar services.jar pelo mesmo SHA da prova de framework, distinguir classes aninhadas, chamadas diretas, métodos de registro, filas e módulos ausentes. Não contar referências como chamadas executadas. Confirmar referências cruzadas de AMS, ATMS, WMS, PackageManager e armazenamento. Falhar em DEX incompleto ou divergente. Preservar inventários históricos com a classificação proposta na data da coleta.

### Fronteira transitiva por operação

O [mapa de candidatos](evidencias/125/closure.tsv) classifica 146 classes sobre 223 relações do DEX. Reproduzir com `python3 tests/differential/service_closure.py tasks/evidencias/125/services-r1.jsonl`. O teste local de inventário passou em 180124.FrNje9nb, inclusive o ciclo de janelas e a recusa de nomes ambíguos.

Entre as classes inventariadas, os pontos de entrada declarados alcançam 11 na instalação, 9 na resolução, 18 na execução, 21 na apresentação e 17 no encerramento, com 24 na união. O fecho é mínimo apenas para essas raízes e arestas. Invocações condicionais podem superestimar a necessidade. JNI, reflexão, Binder e callbacks podem introduzir outras dependências. Cruzar com os consumidores reais e retirar uma responsabilidade por vez sob diferencial antes de eliminar qualquer provedor.

Destinos propostos para este perfil, com 97 upstream por precaução, 18 adaptações ao host, 14 interfaces Rust, 15 eliminações candidatas e 2 fronteiras de processo. Installer e LockSettingsService sinalizam a separação de installd e das credenciais protegidas, respectivamente. As classes Java não precisam de um processo novo cada. Preservar os contratos Android na adaptação e manter o caminho de referência.

### Ordem da campanha do Counter

A revisão das AET-001 a 132 mantém os donos de cada contrato. A [AET-133](133-correlacao-counter.md) separa a correlação da janela física com gestos e artefatos navegáveis. As setas indicam pré-requisito → dependente. Os ramos de investigação não exigem fechar as demais tarefas inteiras.

```mermaid
flowchart LR
  adm[030/031 · admissão e ciclo] --> req[132 · pedido público]
  req --> trace[043/095 · origem e intervalos]
  trace --> visual[133 · quadro e gesto]
  trace --> proc[096/097/101 · relógios, ART e memória]
  trace --> consumers[125 · produtores e efeitos]
  consumers --> identity[125/128 · identidade e CE]
  consumers --> binder[130 · subgates Binder]
  consumers --> audio[056 · política de áudio]
  visual --> display[119 · posse e apresentação]
  identity --> boot[125 · despacho independente de boot]
  display --> boot
  binder --> boot
  boot --> gate[116/130 · consolidação]
  proc --> gate
  audio --> gate
```

**Ordem executável**. Reproduzir os três inventários sobre 08fe22a14a e o gesto sobre 35ab. Leitores offline podem trabalhar juntos. Reutilizar o mesmo release e a mesma instalação verificada em medições consecutivas. Serializar AppKit, controle do foco, testes com o mesmo volume e profiling. Reservar o par de sessões apenas aos controles de isolamento. Um caso bloqueado não cancela ramos independentes.

| Recorte e tipo | Evidência e hipótese | Implementação, risco e decisão |
|---|---|---|
| 125/128 · remoção da barreira global, alta complexidade | [Pilha real](../docs/research/auditoria-servicos.md) de WMS até UserController. Observação aos 8.065,779 ms, sem atribuir esse total ao desbloqueio | Verificar WAL e autorização primeiro. Comparar DE e CE, cancelamento, reinício e revogação com o caminho upstream. Sem concessão CE válida, negar despacho. Conservar upstream se houver divergência |
| 125/132 · eliminar o cliente ART intermediário, alta | [Três instâncias](../docs/research/auditoria-workers.md). O custo total do cliente shell ainda não está coberto | Provar Binder mínimo do chamador, assinatura antes e depois da mudança de usuário e invalidação em alteração de pacote. Comparar erros e efeitos com InstallActivityProbe. Bloquear promoção se algum principal mudar |
| 130/056 · ativação por consumidor, alta | 158 ofertas sem despacho observado e 30 primeiras chaves de áudio do servidor | Confirmar efeitos locais e autorizações antes de retirar qualquer oferta. Testar corrida de dois consumidores, cancelamento de um, queda e nova geração. Reverter individualmente se mudar callback ou erro |
| 119/133 · sobreposição AppKit, média | [ABBA](evidencias/043/133/window.jsonl). Preparação bloqueante mediana 292,598 → 24,313 ms | Janela invisível após attach. Somente ordenar após validar buffer. Testar foco, resize, perda de produtor e retirada antes da promoção. Voltar à criação tardia em regressão |
| 095/096/097/101 · memória e CPU, alta | Dez pares de amostras para 17 filhos. [58 projeções comuns](../docs/research/auditoria-workers.md) não provam 58 cópias físicas | Amostrar regiões e stacks sem misturar clocks. Só então microbenchmark isolado e cache imutável por geração. Descartar se W^X, identidade ou isolamento divergirem |

**Checkpoint**. Reproduções, métricas e comandos em [AET-133](133-correlacao-counter.md). Os pontos de maior impacto potencial antecedem o spawn do APK. O experimento gráfico independe das lacunas de identidade. M07 e expansão para terceiros permanecem fora deste lote.

**Retomada após 6e0f4f0**. AET-133 aprovada. Resultados individuais e controles de retirada em [aceite](133-correlacao-counter.md#aceite-delimitado-em-16122026). AET-125 pode repetir `cargo test --locked --features keystore --lib private_wal_index_needs_a_distinct_mapping_grant` sem abrir Android. AET-095/097 pode trabalhar em paralelo com o inventário af42 para resolver símbolos das pilhas. Não remover serviços pela ausência de despacho. Uma alteração no DEX, no produto, na política ou no APK requer invalidar a comparação integrada correspondente. Os resultados de 08fe22a14a e 35ab são históricos. Não os relabelar com o digest 064fa05b.
