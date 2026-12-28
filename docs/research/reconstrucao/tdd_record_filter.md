# R165-FILTER · registros filtrados sem cópia do diário

Base `96e3a26f`. A [revisão de Traces](revisao_traces.md) apontou que uma mudança de filtro duplicava cada Record selecionado, incluindo os campos de texto e caminho. A lista do coletor já é imutável enquanto compartilhada. A solução mantém a referência ao diário que originou o resultado e, com filtros ativos, somente as posições aprovadas, em ordem. Não muda a linguagem de busca, a autoridade do Gate, a coleta, a saída de texto ou a configuração do runtime.

## Fluxo observado e decisão por método

- [Admin](../../../interfaces/admin/src/records.rs) · `collect` e `merge` montam até 6000 registros na fila combinada. `Record::matches` procura o texto normalizado em mensagem, escopo, tag e aplicação. `Severity::rank` define o limiar, inclusive Info e Pass no mesmo nível. `Record::gate` fornece a origem validada. `Record::line` continua sendo o único formato de cópia e exportação. Esses métodos permanecem intactos.
- [Coletor](../../../interfaces/studio/src/collect.rs) · `logs` instala nova Arc com os registros do escopo. `Data::release` 396 descarta o feed ao sair da página. A referência da lista filtrada anterior ainda podia conservar o diário após o descarte do feed.
- [Studio](../../../interfaces/studio/src/studio.rs) · `LogsCache` 143 mantém base, chave e posições na mesma estrutura. Os callbacks compartilham uma Arc desse objeto. `Studio::acquire` 399 solta o cache quando a página deixa de ser Logs. `go` 421 limpa a pausa ao trocar de página. `logs_of` 870 mantém o comportamento anterior de despausar e reiniciar o coletor na mudança de escopo dentro da mesma página. A tela de pausa e os testes anteriores continuam usando o diário completo de `view.paused`.
- [Página Logs](../../../interfaces/studio/src/pages/logs.rs) · `lines` 63 escolhe a base pausada ou a corrente. Só reutiliza o resultado se a identidade da Arc e os três filtros forem iguais. Nem tamanho igual nem mesma chave de registro substituem essa verificação. Uma busca com caixa diferente e mesmo texto normalizado mantém a chave. Sem filtro, não há varredura de conteúdo nem vetor de posições. Com filtro, fonte e severidade precedem a busca textual. O índice de saída é sempre relativo à base retida.
- `LogsCache::len`, `is_empty`, `get`, `iter` e `position` 36–59 separam a posição visível do índice do diário. `key` 26 ainda toma posse do caminho de uma escolha persistente. `selected` 31 compara linha, tempo e caminho por referência. `move_record` 92 usa a posição visível, preserva a seleção se não há linhas e limita o movimento aos extremos. A chamada de teclado em `pages/mod.rs` 317 permanece intacta.
- `logs` 106 usa a mesma vista para o acompanhamento automático do fim da lista, o arquivo selecionado, a ação de exportar 242, as linhas visíveis de uniform_list e o detalhe 360. O fechamento da página retira a referência do cache. Uma ação de exportação que já detém uma vista pode terminá-la usando a base original. `record` 389 usa o mesmo iterador para localizar registros próximos e conserva os critérios de correlação e navegação para o Inspector.

## TDD focal

[Fixture](../../../tests/reconstrucao/record_filter.py) em macOS 27.0 arm64, Python 3.11.6, rustc 1.100.1 e edição 2024. O piloto compila o código real do cache, `lines`, `move_record`, `key`, `selected`, parte inicial de `acquire`, `matches`, `line`, `rank` e nome da severidade. Dublês fornecem contexto, entrada, coleta e rolagem. Um campo de observação conta cada clone do registro sintético. O [contador de alocações](../../../tests/reconstrucao/allocations.py) não conta realloc. O piloto não executa GPUI, o coletor real nem grava um arquivo de exportação.

```sh
~/.local/share/aether-context-tools/bin/evidence-run /bin/sh -c 'umask 022; exec "$@"' focal python3 -B -m unittest "tests.reconstrucao.record_filter.Filter.$metodo"
```

| ID e método | Red | Green | Refactor |
|---|---|---|---|
| R165-FILTER1 test_filtered_indices | 190702.VBgHFn8B | 190736.eV6JH2ZF | 190835.h6yIsfuP |
| R165-FILTER2 test_paused_selection | 190706.wLtvetEU | 190747.4orn5CdZ | 190837.optLymaV |

Prefixo de evidência `run-20261228-`. Cada Red retornou 1 com 101 no piloto. Cada Green registrado na tabela e cada Refactor retornou 0 com um caso executado. O aviso de contexto gráfico não utilizado pelo prefixo isolado de acquire foi eliminado na fixture.

1. FILTER1 usa 6000 registros e confere limites, ordem, fonte, severidade, busca Unicode, tag, ausência de resultados, reuso da mesma Arc e identidade do registro devolvido. Na seleção neutra o piloto passou de 36002 alocações novas e 6000 cópias para uma alocação da vista e zero cópias. Na sequência de filtros houve 9001 cópias antes e zero depois. Os custos de busca textual em `to_lowercase`, dos campos visíveis do GPUI e de montar o texto de exportação não foram removidos por essa mudança.
2. FILTER2 distingue registros pela chave inteira e testa navegação, atualização do diário durante a pausa, filtro sobre a vista congelada, retomada, lista vazia, exportação retida e descarte ao sair. No Red uma referência do cache conservava a última base. O primeiro Green em `190738.kcqVsqen` também registrou uma referência. O próprio piloto segurava a vista local live após o fim da renderização. Essa variável passou a ser liberada antes da saída da página. A vista de exportação pausada permanece acessível e a asserção de liberação da base corrente foi preservada. Na repetição final, outra troca manteve tamanho e chave iguais com conteúdo diferente. A lista antiga e a nova conservaram seus respectivos valores. O contador de referências à última base após sair foi zero.

Os testes existentes do Inspector que extraem `go`, `logs_of` e a seleção por referência foram inspecionados sem execução nesta unidade. Nenhum critério legado foi editado. O custo observado é do piloto sintético, sem inferência de ganho em milissegundos. A reversão deve restaurar em conjunto o tipo do cache, a lista materializada e os acessos de navegação, detalhe e renderização.
