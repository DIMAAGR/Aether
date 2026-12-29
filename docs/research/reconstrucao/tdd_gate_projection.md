# AET-165 · Projeção de endpoints conforme o consumidor

## Plano prévio em 0289235d

[Revisão anterior](revisao_suspensao_leitura.md), [árvore](../../../interfaces/admin/src/gates.rs), [séries](../../../interfaces/admin/src/gates/suspend.rs) e [instrumento](../../../tests/reconstrucao/gate_projection.py).

1. R165-PROJ1. Usar a mesma sessão sintética no caminho de lista, no detalhe de Studio, em suspend isolado e em explain. Contar alocações com o tamanho exato de uma lista de 4.096 endpoints, mantendo em ordem as instâncias e idêntico o estado dos Gates. A lista e o texto não devem exigir o vetor de detalhe. As árvores de agregação continuam necessárias para validar sequências e lançamentos. Não medir tempo nem declarar ausência de todas as alocações.
2. R165-PROJ2. Contrastar uma série completa com duas incompletas, um conjunto integralmente rejeitado, um encerramento confirmado, ausência e corte de journal. Distinguir a população retida do denominador válido. Exigir contagem só de completas, texto de indisponibilidade quando não há denominador e zero real após liberação comprovada. Manter a semântica pública de SuspendSummary e da árvore detalhada.
3. Compartilhar a caminhada de eventos e a validação de cada prefixo. Não materializar endpoints em consultas que só exibem contadores. Não aplicar essa simplificação ao Inspector, onde o próprio vetor evita uma nova leitura do journal. Sem tocar em Health, no parser, no layout de Session, no Studio ou nos testes anteriores.


## Decisões por método

Em gates.rs, tree (426) chama o novo project (439) sem saída de endpoints. tree_with_suspend (431) oferece o vetor local vazio por empréstimo exclusivo e recupera os totais que correspondem à mesma leitura. O auxiliar add (443) permaneceu com a mesma construção em profundidade, agora dentro de project. explain (501) delega ao texto do domínio de suspensão antes de buscar dados de outro provedor. O chamador da API isolada ainda precisa percorrer a sessão. Na apresentação de Studio, suspend_detail já recebe a projeção pronta e não invoca explain para esse gate.

Sem alteração de Step::name (29) e State::name (49), gate (74), Gate::at (332), preparation (336), retention (340), held (343), depth (346), Definition::has (358), Gate::mark (364), observe (373) e finish (400). As classificações e marcas de worker não estabelecem posse do broker. A ordem do catálogo, o primeiro collected, o tratamento de preview e a atribuição da época de Health seguem independentes dos dados de suspensão. Em particular, o segundo percurso de Health continua presente. Não há prova neste piloto para mudar o algoritmo de marcas. O trecho após `#[cfg(test)]` foi comparado com 0289235d sem mudança, SHA-256 f2fca9673fe820e058d78a7c01109ab9ba20b284b1c9a009a8186c48f5251a2a.

Em gates/suspend.rs, mantidos SuspendEndpoint::parse (31), trace_text (79), wire_state (95), follows (107) e Series::observe (186). A verificação de sequência, estado, identidade, relógio, geração e marca de fechamento permanece a cargo do proprietário da projeção. Novos Totals::partial (153) e summary (157) mantêm o significado de partial. O conjunto é parcial quando o número de séries completas difere do número retido. Um conjunto vazio continua sem observação. O tipo restrito a gates inclui o denominador completo e fechamentos válidos. Nenhuma extensão pública de Gate ou SuspendSummary.

Series::read (178) compartilha a extração isolada, enquanto a árvore continua alimentando observe na travessia que já fazia. Series::finish (208) consome os mapas em ordem, preserva a condição de corte e calcula totais e número de fechamentos completos na mesma passagem. Somente a presença do destino requer reserva e push dos últimos relatos. suspend (267) conserva a projeção isolada integral. O novo explain (273) lê a série diretamente para os totais. A ausência de relato válido, a indisponibilidade de somas e a confirmação de consumo zero têm textos distintos. A soma de consumers, resources e activations continua considerando só as séries completas, inclusive com estado global Unknown. A decisão do que é uma série completa não mudou.

## Evidência

[admin_tree.py](../../../tests/reconstrucao/admin_tree.py) fornece o piloto dos métodos de produção sobre Event já tipado. Em PROJ1 um patch local de teste injeta o contador de allocations.py no programa temporário para contar apenas requisições novas com o tamanho de 4.096 SuspendEndpoint. A captura é reiniciada entre chamadas, sem contar a criação da sessão. As chamadas detalhadas são controles positivos da sensibilidade. Esse contador identifica requisições com o tamanho-alvo, não a pilha de alocação ou o número total de bytes. A igualdade de estado, a ordenação de 1 a 4.096 após entrada inversa e a lista isolada conferem que não se eliminou a própria observação.

macOS 27.0 arm64, Python 3.11.6, rustc 1.100.1, edição 2024. Comando por nome isolado na raiz, prefixo local run-20261228-. Red com saída 1. Green e Refactor com saída 0.

```sh
~/.local/share/aether-context-tools/bin/evidence-run nice -n 12 python3 -B -m unittest tests.reconstrucao.gate_projection.GateProjection.test_endpoint_storage
~/.local/share/aether-context-tools/bin/evidence-run nice -n 12 python3 -B -m unittest tests.reconstrucao.gate_projection.GateProjection.test_valid_denominator
```

| ID | Red | Green | Refactor |
|---|---|---|---|
| R165-PROJ1 | 205732.FGkmqWDI | 205833.fSgjHu8Z | 205901.CtsFbF3a |
| R165-PROJ2 | 205736.DGrSPYye | 205836.Axj2ovaI | 205903.YTJRS3B2 |

No Red da lista, detalhe, suspend e explain o contador apresentou 1/1/1/1. Green e Refactor deram 0/1/1/0. Em PROJ2 o texto dizia três endpoints, sem informar que só um contribuía para os totais. O resultado final diz uma de três séries completas, zero fechadas, um consumidor e um recurso. Em sessão sem série confiável o texto anuncia totais indisponíveis. Em encerramento confirmado indica zero consumidores e recursos. Refactor centralizou a condição partial e ajustou o singular. As closures usadas só por PROJ2 foram deslocadas para esse caso, eliminando dois avisos de variável não usada em PROJ1.

R165-TREE1 e TREE2 repetidos com o mesmo lançador, módulo tests.reconstrucao.admin_tree.AdminTree, métodos test_journal e test_owner, respectivamente 205904.P4Hy1G4T e 205905.noUk9lvh. Ambos passaram. Em 4.096 eventos comuns mantiveram-se dois percursos e 8.192 consultas worker_step. Em PROJ1 a chamada de preparação de 4.096 eventos tipados registrou dois percursos e 4.096 consultas. Não houve mudança de parser, flags, Settings ou fluxo de execução. Não executei Cargo, BR4, legado ou medição de tempo. A validação de sessões reais e da aplicação permanece na matriz da campanha. Reversão conjunta dos dois arquivos do Admin, mantendo os oráculos e a API atual.
