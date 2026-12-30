# AET-241 · Zephyr, display 656–676

## Plano

Partir de 51d083ba e da fila original `wave2/display.queue.tsv` (SHA-256
`6a951bbab6a46c00d7dc4da3aaa0687138ef2e30c6c99ce0e587d25cbe6fabc0`).
Confrontar [levantamento anterior](zephyr.md), [origens](requisitos.md) e
o grafo 2f965ade com os consumidores. Exercitar em teste local a projeção
de capacidades por backend e orçamento, inclusive cache ímpar, limite zero
e teto acima do suportado. Unificar a construção e reaplicação em Zephyr,
manter API da fachada e testar a sessão, o encerramento e a pressão.
Reverter a projeção local se mudar qualquer descritor ou transição.

## Decisões por método

Linhas da fila imutável, antes da edição. Frequências são deduzidas dos
chamadores, sem amostra de produção. S designa a sessão gráfica, T sua
tabela e L o estado local. A última coluna avalia log e relógio juntos.
Nenhum ponto ganhou instrumentação em produção.

| Fila | Método | Consumidor e frequência | Custo e decisão | Log e tempo |
|---|---|---|---|---|
| 656 | SessionLifecycle::default | Default explícito, sem chamada direta observada | delegar a new | sem evento próprio |
| 657 | SessionLifecycle::new | S e expressão repetida de T, por criação | um Dormant, replicado em T | inicialização trivial |
| 658 | ComponentTable::default | Default explícito sem chamada direta observada | manter delegação const via new | repetiria criação |
| 659 | ComponentTable::new | uma T por S | oito estados contíguos, sem heap | sem espera |
| 660 | InitGate::default | Default do portão, sem chamada direta observada | manter delegação | sem disputa aqui |
| 661 | InitGate::new | prova do portão por instância | AtomicU8 inicial, preservar CAS posterior | medir construção não revela contenção |
| 662 | map_pressure | current_pressure por consulta válida, teste Core | três casos exaustivos | sem E/S própria |
| 663 | current_pressure | Core na demanda e mixer ao escolher composição | consulta ao host, conservar fallback Normal | isolar custo da consulta em prova futura, evitar emissão por composição |
| 664 | retention_cli_arg | zephyr_angle_arg por comando Zephyr | uma String de cinco campos, manter protocolo | custo de lançamento domina como hipótese |
| 665 | effective_budget | apply_pressure por mudança ou reaplicação | cálculo constante a partir da base | resultado observável no descritor |
| 666 | angle_metal_capabilities | new com ANGLE | incorporar cache do orçamento na projeção comum | valor testável sem traço |
| 667 | software_capabilities | new com software | incorporar zero na mesma projeção | valor testável sem traço |
| 668 | GraphicsSession::new | session_for_pressure por sessão solicitada | descritor, base, L e T locais | evitar duplicar evento de demanda |
| 669 | descriptor | direct/angle na seleção do cache e testes | retorna 64 B por valor, manter API | leitura sem espera |
| 670 | state | transition_component por tentativa | consulta L, manter receptor Copy | sem evento distinto |
| 671 | component_state | release até oito vezes e testes | índice de T, manter receptor Copy | evitar traço por componente |
| 672 | begin_init | direct/angle uma tentativa na preparação | valida salto de L | erro já propagado |
| 673 | activate | direct/angle após lançamento bem-sucedido | valida salto de L | medir lançamento fora do salto |
| 674 | release | dono ANGLE no encerramento | L primeiro, até oito posições, ignorar inativos e já liberados | erro já propagado, sem espera de processo aqui |
| 675 | transition_component | direct/angle por componente ao iniciar e ativar | recusar sessão terminal antes de alterar T | erro contém salto |
| 676 | apply_pressure | Core na criação e reaplicações explícitas | recalcular orçamento e projeção, zero ou oito posições de T | observar ação retornada em prova |

## Indicadores independentes

- Métodos. 21 entradas examinadas, dois construtores privados ao módulo
  substituídos por uma função const privada. Sem alteração da fachada.
- Custo. Sessão 112 B e descritor 64 B neste alvo. O tamanho não mede
  cópias executadas. Recalcular a projeção pode repetir comparação do teto
  e escritas de campos constantes. Não há evidência de ganho de CPU.
- Duplicação. Cinco campos iguais e escolha de cache repetida no ajuste de
  pressão passam a ter uma definição em `runtime.rs`.
- Core. Zero migrações. `core/contracts/graphics.rs` define estados,
  capacidades e orçamento. `core/app/graphics.rs` escolhe e compõe.
  Zephyr aplica os limites específicos e mantém a política de suspensão.
- QGK e paralelismo. Nenhum serviço novo. Transições ordenadas sob
  empréstimo exclusivo, sem dividir oito posições entre threads. O portão
  atômico permanece independente. Não se introduz cache global de pressão.
- Consumidores. GitNexus Cypher e impacto upstream até três saltos no
  grafo anterior indicaram um direto e cinco atingidos por construtor,
  dois e sete para effective_budget, dois e seis para apply_pressure.
  Conferência na fonte inclui o callback map_pressure e
  `mixer/composition.rs:43`. A hipótese de liberação dupla em
  [Zephyr](zephyr.md) já encontra a guarda Dormant ou Released em 51d083ba.
- Instrumentação. Zero pontos novos de log e tempo, sem medição de
  overhead de instrumentação. A consulta ao host merece prova isolada
  antes de alterar a frequência de amostragem.

## Validação focal

macOS 27.0, rustc 1.100.1, edição 2024. Recibos locais de
`evidence-run` em `~/.local/share/aether-context-tools/logs/`, com
máscara original restaurada no subprocesso.

1. `run-20261230-142733.Vxfu8zXk` falhou como esperado com E0425 para
   capabilities. `run-20261230-142906.JEBrM5GA` passou os nove testes
   de lifecycle e runtime e uma leitura de tamanhos. Piloto rustc --test
   com COMMON de zephyr_session, contrato graphics e os dois módulos
   por path. Nos 24 cenários do novo teste, software manteve cache zero,
   ANGLE passou por 8, 0 e 17, e o buffer respeitou ambos os limites.
2. `python3 -B -m unittest tests.reconstrucao.zephyr_session tests.reconstrucao.zephyr_pressure`
   em `run-20261230-142910.NrEMAqxp` encontrou um piloto com BUDGET
   local em vez de MIXER_TEXTURE_BYTES. A inclusão de units.rs falhou em
   `run-20261230-143305.6HG1pJQZ`. Corrigida a fachada para units/mod.rs
   e consumida a constante real de android/memory.rs, sem mudar asserções.
   `run-20261230-143317.k6UxXPsi` passou R250-ZS1–6 e R250-PRESS1.

Context Mode recuperou continuidade, quadro, requisitos, runtime e fila,
agregou fontes e diagnósticos. Busca por diretório sem fonte foi refeita
por arquivo. GitNexus ainda anterior à edição e RTK via daily para status
e estatística. A consulta --help do coletor foi tratada como comando
(127), sem contar como teste. Permanecem com a coordenação a atualização
do grafo, relatório incremental, revisão independente e validação em lote.
