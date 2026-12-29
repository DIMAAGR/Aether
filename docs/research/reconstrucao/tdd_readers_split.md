# AET-245 · extração do leitor de alocações

Plano anterior ao Red, 6c97e75c. [Migração](indices/migracao.tsv) 3629, [contrato Darwin](tdd_alloc_split.md) e [lacunas](revisao_perfil_darwin.md). Somente o leitor do JSONL de alocações e sua série histórica passam a tools/profile/readers.py. Preservar assinatura pública de collect.parse_alloc_jsonl, execução por arquivo e por pacote, consumo local em profile_app e importadores. collect.py continua responsável por processos e classificação. Injetar os serviços de resolve_atos, demangle_batch e classify_subsystem. Nenhuma importação inversa, abertura de processo por readers ou nova coleta por importação.

## Fluxo atual e decisões por função em collect.py

* main (967) prepara setup_lab quando solicitado, registra host_snapshot e cmd_out e chama profile_app (791). O valor alloc_path pertence ao diretório da tentativa. A leitura em 928 ocorre após communicate e a espera pelos amostradores. O resultado vai para alloc (943) mesmo se o par for inválido. Não alterar o cálculo de overhead, a seleção, HOME ou arquivos brutos.
* get_descendants, label_process, run_sample, start_sample, snap_one, sample e parse_sample_file lidam com papéis e amostras CPU. parse_vmmap_summary, parse_heap_summary e parse_footprint leem outros formatos. parse_size_to_bytes é compartilhado em memória. Manter o vínculo da sessão e a interpretação de ausências de cada uma. parse_bench e bench_record continuam separando saída terminal, falha, sinal fatal e valores opcionais. zephyr_z00 consome o coletor e load_alloc_profiles lê bundles anteriores, inclusive fallback de contadores por baldes.
* evidence_path, _source, _read_source, _journal, _binder, _unique, _activation, _offers e parse_binder_and_qgk têm limite de bytes, identidade e filtros particulares aos extratos. Não aplicar a um total de heap a regra de prefixo de uma amostra. Não deslocar as constantes importadas por build_report nem modificar os painéis.
* parse_alloc_jsonl (438–581) mantém por ID todas as alocações em events_alloc sem nenhuma leitura. Também armazena cada survivor, recalcula totais e calcula dois extremos nunca consumidos. Consolidar uma vez por sid. Não derivar sobreviventes de live_bytes ou da ausência de um free. Manter os totais de saída, inclusive perdas, e ausência de exit como objeto vazio. t0_bench_phase_ns nunca recuperou o conjunto vivo em T8.
* resolve_atos (418) usa grupos de 200. Demangle_batch (309) compartilha a ferramenta com a CPU. O coletor resolve todas as definições, mas apenas 120 pilhas participam do resultado. Ordenar primeiro por bytes com desempate estável pela inserção em stack_stats, usar a última definição por sid e resolver apenas endereços distintos selecionados. Conservar todos os quadros necessários à classificação, inclusive após o 16º, só então limitar a exibição. classify_subsystem (66) usa até quatro quadros Aether fora do alocador. Conservar fallback e nome quando faltam símbolos.

## Plano focal

1. R245-LAB15 ReadersSplit.test_legacy. Fixar saída completa sintética, ausência de arquivo, JSON interrompido, resumo com perdas, campo opcional, séries de tempo e entrada por script e pacote. Red estrutural após conferir o oráculo funcional.
2. R245-LAB16 ReadersSplit.test_retention. Usar IDs marcados somente na cópia lida e observar quantos continuam referenciados durante leitura. Red pelo crescimento por registro. Provar totais por pilha inclusive fora do top, liberações repetidas e ausência de exit.
3. R245-LAB17 ReadersSplit.test_resolution. Provar prioridade, empate na fronteira, quadro desconhecido, compartilhado, tardio e redefinição de pilha. Red por passar ao resolvedor endereços sem consumidor. Verificar nomes e contagem de trabalho no mesmo piloto.
4. Reversão em conjunto da fachada e leitor. Nenhuma alteração prevista em comprovantes anteriores. Apenas Python serial em diretório temporário privado, sem lançar app, ferramentas do host ou laboratório. A meta desta divisão não inclui mudar o limite histórico de pontos, esquema, política de acesso ou formato do produtor.

## Resultado da divisão

Em [collect.py](../../../tools/profile/collect.py) 27–32 e 429–433 permanece a fachada de módulo e de script, inclusive o parâmetro histórico de fase e a exposição de BUCKET_LABELS. Os serviços do host são passados no momento da chamada. Em [readers.py](../../../tools/profile/readers.py), read_allocations (60) lê o JSONL original sem versão declarada. Mantém os campos exigidos de alocação, contabiliza os registros válidos por sid e agrega bytes e contagem de sobreviventes inclusive de pilhas sem evento de alocação. O arquivo ausente retorna objeto vazio. A última descrição de uma pilha substitui a anterior, sem apagar contadores nem eventos. O registro de saída permanece separado do total observado por pilha. _symbols (44) compartilha os metadados por endereço selecionado dentro da leitura. _series (29) evita construir recortes de um elemento quando a divisão inteira seria 0 ou 1. Mantém o primeiro pico local em empate e a última observação se distinta.

O Refactor substitui a ordenação completa de S pilhas pela seleção estável de até 120 com nlargest. O custo de seleção é O(S log 120) acima do corte e o conjunto de endereços resolvidos é limitado aos quadros das selecionadas. Os mapas de alocações individuais e a lista de dicionários de sobreviventes saíram. Persistem os custos das definições de pilha, estatísticas por sid, linhas recebidas e série completa de amostras antes da compactação. As ferramentas externas continuam responsáveis por resolver endereços. Um lote parcial do atos pode afetar um grupo diferente após a seleção. Os pilotos usam resolução sintética e não provam precisão do simbolizador real.

### Recibos

macOS 27.0 arm64, Python 3.11.6, [piloto final](../../../tests/reconstrucao/readers_split.py) SHA-256 `d88d73917d62c886122caedd5ed0cfb601001c483db0a32c9eebebcf13419317`. Repetir cada nome individualmente. Exemplo para o primeiro dos métodos de tests.reconstrucao.readers_split.ReadersSplit.

```sh
~/.local/share/aether-context-tools/bin/evidence-run /bin/sh -c 'umask "$1"; shift; exec "$@"' sh "$(umask)" env CARGO_BUILD_JOBS=1 CARGO_NET_OFFLINE=true nice -n 15 python3 -B -m unittest tests.reconstrucao.readers_split.ReadersSplit.test_legacy
```

Prefixo local run-20261229-. Red com saída 1 e demais com saída 0. Cada invocação executou um caso.

| ID | Método | Red | Green | Refactor |
| --- | --- | --- | --- | --- |
| R245-LAB15 | test_legacy | 030859.yBDnCMvW | 030928.1i0loK58 | 030959.RRclUoRy |
| R245-LAB16 | test_retention | 030900.3xMqIxey | 030929.grdBxhVU | 030959.cils3oIl |
| R245-LAB17 | test_resolution | 030900.yCyuZf5U | 030929.cGsr0G0z | 031000.Bsdjo3k5 |

* LAB15 confirmou o contrato anterior antes de falhar pela ausência do leitor independente. O resultado inclui campos, perda no resumo, símbolo, local, série, baldes, sobreviventes e entradas pelo script e módulo. Em 502 pontos obteve 252, incluindo a última amostra distinta. No Refactor há controle explícito também de 499 → 499. O alvo de 250 nunca funcionou como teto estrito. Alterá-lo exige um novo contrato de amostragem e confronto com os painéis.
* LAB16 encontrou 256 IDs marcados ainda referenciados na base. Após a divisão o pico foi 2, referente à transição entre duas linhas em CPython. A prova inclui 128 alocações com liberações repetidas, 128 sobreviventes de outra pilha e resumo ausente. É uma contagem de referências da fixture, sem extrapolação para memória física ou tempo.
* LAB17 falhou pela presença de endereços de pilhas excluídas e de definição substituída. A base solicitava os 123 nomes numéricos mais shared e late. A versão final solicitou 120 endereços, mantendo todas as 120 pilhas esperadas na ordem, a pilha desconhecida, o primeiro nome válido além do quadro 16 e a soma de sobreviventes fora da seleção.
* Repetidos individualmente R245-LAB3 tests.reconstrucao.lab_evidence.LabEvidence.test_provenance em 031000.3DKBS37H e R245-LAB6 test_roles em 031001.AzEJTglQ. Ambos passaram, sem alterar montagens ou oráculos. Git diff --check da fonte rastreada sem diagnóstico. Conferência de funções e registros via Context Mode e estado Git via daily/RTK.

### Limites para a fila

Esta é a metade histórica da adaptação da linha 3629. O JSON v2 de Capture contém intervalos e perdas de outra natureza. Não interpretá-lo como o JSONL local. Ainda faltam negociação explícita de versão, limites de entrada e integridade antes de atribuir exatidão à leitura. O comportamento de ignorar JSON inválido, conservar meta e endereços e não preencher métricas finais ausentes continua. O uso permanece local, em arquivos da própria tentativa, sem abrir uma interface de importação arbitrária. Revisar em conjunto o consumidor de build_report.py:450,508–551 e os fallbacks de zephyr_z00.py:354–378 antes de mudar critérios de exatidão ou exportação. Não houve teste de host, compilação, benchmark, execução de usuário ou alteração da CLI do runtime e do Settings.
