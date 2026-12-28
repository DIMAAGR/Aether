# AET-252 · Dados de permissões e comandos da CLI

Em b5363e63, a varredura de argumentos de macros apontou duas chamadas a quoted(name) em [permissions](../../../src/interfaces/cli/permissions.rs). Os nomes identificam pacote e permissão. Compartilhar o resultado produziria uma resposta falsa. A leitura do laço revelou o custo real.

- json emitia uma String por byte em hexadecimal e mais uma cópia intermediária do ícone. Usa a fachada append_hex da biblioteca, oculta na documentação e condicionada a keystore, que delega ao codificador já utilizado pelos digests. A conversão de volta a String valida UTF-8. Para o caso com ícone a reserva inclui uma estimativa pelo tamanho dos nomes e pelos delimitadores. Essa passagem só observa comprimentos. Evita dobrar um buffer grande para acrescentar uma linha curta. Escapes extensos ou o ramo de erro ainda podem exigir crescimento.
- A coleção temporária de linhas e join deram lugar à escrita na mesma saída. optional mantém null, o escape comum e a diferença entre permissão sem decisão e negativa. A interface Aether Settings consome o mesmo JSON. Não houve mudança no modelo de decisões ou nova capacidade.
- [run](../../../src/interfaces/cli/mod.rs) consultava o primeiro argumento em seis locais antes da tradução e também por índice ao escolher profile. Um empréstimo atende todos. A primeira palavra depois de natural::translate pode ser outra. Mantida nova consulta nesse ponto. [is_natural](../../../src/interfaces/cli/natural/grammar.rs) observa o assunto de list uma vez e procura o primeiro argumento apps ou as preposições no restante conforme o assunto. Essa redução é sintática. Sem prova de efeito no código otimizado.

## Provas focais

macOS 27 arm64, Rust 1.100.1, Python 3.11.6. Usar evidence-run python3 -B -m unittest NOME com os nomes de [cases.tsv](../../../tests/reconstrucao/cases.tsv). Prefixo run-20261228-. Os Reds saíram com 1 e os demais com 0.

| ID | Red | Green | Repetição após ajuste |
|---|---|---|---|
| R252-PERM1 | 182024.xxHUR1ML | 182050.g26bQgiE | 182415.sWJOib9Z |
| R252-PERM2 | 182027.gqW5z6sh | 182053.2PHYHJ3W | 182417.uwy0dHmL |
| R252-PERM3 | 182121.nB79jnkT | 182150.dyCJ6QaN | 182420.AOs6OS6V |
| R252-VERB1 | 182220.IiK7oYxK | 182245.2dWrPmoS | 182421.k0pnKgJE |
| R252-VERB2 | 182222.lYaWnsYc | 182248.nrWRSELY | 182421.EGENHpdr |

[PERM](../../../tests/reconstrucao/permissions_json.py) compara bytes, controles, campos ausentes, negativas, erros externos e internos e ordem. Adaptador de dados sintético. Alocações novas na linha sem permissões e com 0, 1, 256 ou 65.536 bytes de ícone passaram de 8, 9, 264 e 65.544 para 5 em cada caso. Sem ícone e com 64 permissões, 201 para 133. Realloc excluído. PERM3 mede separadamente realloc de blocos a partir de 131.072 bytes. Um após o primeiro ajuste e zero com a reserva da cauda, linha final de 133.415 bytes. Não mede cópia física, RSS ou latência.

[VERB](../../../tests/reconstrucao/cli_dispatch.py) usa os ramos reais com destinos controlados, verifica precedência com keystore simulado, tradução posterior por inspeção de origem e 112 combinações de list e reset mais entradas curtas. Cargo check offline locked do binário com keystore e telemetry 182421.CUE9rDvV e sem padrões 182425.btDqDDn6 passou com 40 e 110 avisos da biblioteca. Inventário legado sem execução 182427.OnbdQ9ZE aprovado. Reverter o uso na CLI antes de remover a fachada. Integração no Settings e apps reais pendentes.
