# AET-241 · Índices locais para reserva e observação

Planejamento anterior à edição na base 3cd33622. [Grafo, decisões e premissas](revisao_thread_pins.md). Novos pilotos em tests/reconstrucao/thread_pins.py por método, com números e memória sintéticos. Sem chamadas de proteção real, execução de guest ou alteração de ABI.

- R241-PIN1 mapping_lookup. Medir candidatos em 4096 mappings, preservar recusa no fim exclusivo, em lacuna, arquivo, desalinhamento, excesso e erro de página. Comparar com varredura linear. Não fundir validações de TID mesmo quando apontam à mesma palavra.
- R241-PIN2 thread_reservations. Inserir fora de ordem, consultar por oráculo linear, inclusive vizinhos, vazio e ampla interseção, recusar duplicação depois das validações, remover somente par exato e permitir readmissão. Medir candidatos em consulta de ausência. O teste usa os mesmos métodos de soltura que os caminhos de falha e de encerramento.
- R241-PIN3 named_views. Comparar linhas com oráculo independente de particionamento linear, inclusive troca de nome com fragmentos, nomes adjacentes, regiões com e sem nome, identidade, proteção, offset de arquivo e erro host. Quantificar alocações sem nomes e com um nome e inspeções de nomes em conjunto grande. Não aceitar índice permanente global ou mudança na visibilidade da memória.

Reverter o corte correspondente se divergir uma consulta, prioridade de erro, região ou nome. Não há configuração de produto ou mudança de Settings. A medição de trabalho por piloto não substitui integração ou benchmark.

## Resultado por caso

Cada seletor executado separadamente sob evidence-run em macOS 27.0 arm64, Python 3.11.6 e rustc 1.100.1, edição 2024, com saída transitória privada de selecao.pilot. Substituir NOME por um nome da tabela.

```sh
~/.local/share/aether-context-tools/bin/evidence-run /bin/sh -c 'umask "$1"; shift; exec "$@"' sh "$(umask)" env CARGO_BUILD_JOBS=1 CARGO_NET_OFFLINE=true nice -n 15 python3 -B -m unittest tests.reconstrucao.thread_pins.ThreadPins.test_NOME
```

Identificadores locais com prefixo `run-20261229-`. Saída 1 no Red por divergência da asserção mensurada, saída 0 e exatamente um caso OK em Green e Refactor.

| ID | NOME | Red | Green | Refactor |
|---|---|---|---|---|
| PIN1 | mapping_lookup | 012529.FQqHVzKo | 012553.ARqPIFlZ | 012643.YMJXG6pG |
| PIN2 | thread_reservations | 012531.J0hIAqcp | 012554.WW1DQzRz | 012646.qSRJFlNt |
| PIN3 | named_views | 012532.xA1unl3a, 012539.hIZvd5Zd | 012614.t4KMl0E3 | 012653.VbThQSm9 |

1. PIN1 compilou os métodos reais de reserva e mapping_at. No intervalo final de 4096 mappings o predicado do índice examinou 13 candidatos em lugar de 4096. O piloto substitui accessible e atomic_word por controles de sequência, alinhamento e erro. As quatro validações foram chamadas, inclusive para TIDs coincidentes. Nenhuma conclusão sobre permissões Mach reais.
2. PIN2 inseriu 256 reservas permutadas e comparou consultas sobre fronteiras, lacunas, interseções e intervalos vazios com o predicado anterior, antes e após remoções e readmissão. Na ausência à direita o predicado passou de 256 para 9 chamadas. A remoção por par inexato não soltou a reserva. Nova função thread_position em memory/pins.rs:99 atende a pin_thread_mapping (50) e check_thread_backing (109). unpin_thread_mapping (87) procura o mesmo início e exige igualdade do par antes de remover. Não se mediu o custo de mover o sufixo nas mutações.
3. PIN3 compilou views, describe_range, Map e clear_names. Dublê de proteções com duas regiões por consulta. Em duas regiões anônimas sem nomes ou com um só nome fora delas, 5 → 3 alocações por chamada ao alocador do piloto. O limite de nomes é verificado separadamente do custo de gerar linhas. Em 128 mappings e 257 nomes após fragmentação, o oráculo antigo por pontos conferiu faixas, nome, proteção, offset, dev, inode e compartilhamento. O Red imprimiu 182147 visitas de busca e seleção na repetição instrumentada. O Green contou 2560 consultas ao predicado de partição. Antes do Refactor acrescentei controle de um único nome sobre duas proteções e contagem de construção do índice, avaliação de chave de ordenação e visita ao emitir. O primeiro contador combinado `012624.4fJAl5Lh` excedeu 3000 ao agregar operações distintas. Mantive o limite de 3000 para o predicado e passei a medir, adicionalmente, o total com limite de 16384. Em `012647.t9LEOOof` o total de 12485 ainda incluía o preparo da consulta negativa posterior. Fixada a leitura antes da consulta negativa, o total final foi 7843, das quais 2560 no predicado. A varredura linear do oráculo fica fora de ambos os contadores. O total depende da ordenação da toolchain e da ordem da fixture.

O Refactor registrou as invariantes e preservou a omissão de regiões vazias na saída. views (69) empresta zero ou uma referência diretamente, com vetor transitório ordenado de referências apenas para múltiplos nomes e com mapeamentos a observar. describe_range (143) elimina o vetor de cortes por região, procura o primeiro nome aplicável e só visita o trecho relevante e o candidato de parada. O custo inclui ordenar os nomes no snapshot, O(N log N), consultar R regiões em O(R log N) e emitir os trechos. A ordenação final do mapa permanece. Nenhum índice persistente ou cópia de label para criar o índice.

A edição ficou nos dois arquivos de memória. Threads, sinais, syscalls e testes anteriores permanecem intactos. Consultas de índice e processamento de símbolos, mutações, stderr e verificações das diferenças usaram Context Mode. Conferências de exatidão das fontes seguiram as consultas e os resumos Git passaram por daily. Nenhum Cargo ou execução de regressão.
