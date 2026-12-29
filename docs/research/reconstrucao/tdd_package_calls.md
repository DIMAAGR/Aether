# AET-247 · Projeções e entradas do catálogo

Revisão fce20bf4. Executar individualmente `~/.local/share/aether-context-tools/bin/evidence-run /bin/sh -c 'umask "$1"; shift; exec "$@"' sh "$(umask)" nice -n 15 python3 -B -m unittest tests.reconstrucao.package_calls.PackageCalls.test_properties` variando o método. O piloto compila trechos reais em diretório privado, com montagem sintética e sem Cargo.

| ID | Método | Plano Red |
| --- | --- | --- |
| R247-PCX1 | test_properties | Validar 65 entradas sem alocações. Preservar última ocorrência, prioridade de recurso, erro tardio, usuário, filtro de UID e ausência de escrita parcial. |
| R247-PCX2 | test_metadata | Seis consultas a atributos em três entradas com recurso válido. Manter prioridade, ausência de nome, fallback, duplicação, 512 e 513 nomes. |
| R247-PCX3 | test_states | Evitar clonar 128 chaves por alteração, teto de quatro alocações novas. Preservar ordem, falha de persistência, limite e não publicação em erro. |
| R247-PCX4 | test_colors | Treze linhas sintéticas decodificadas uma vez cada. Comparação byte a byte com layout independente. |
| R247-PCX5 | test_distribution | Quatro Strings de saída, nenhuma para SDK ou tipo temporário. Chaves duplicadas, UTF-8, limites e valor inválido. |
| R247-PCX6 | test_dex | Uma atualização de checksum ao cruzar cabeçalho e conteúdo. Arquivo sintético com Adler-32 de zlib, cortes nas fronteiras e corrupções. |
| R247-PCX7 | test_filters | Uma consulta para MIME textual. Preservar esquema, categoria, wildcard, ID desconhecido, atributo sem mapa, host e valor inválido. |
| R247-PCX8 | test_search | Uma consulta de classe em autorreferência. Exigir alvo distinto real, duplicata, alias inválido, ausência e lista incompleta. |

## Evidência focal de 29/12/2026

macOS 27.0, Python 3.11.6 e rustc 1.100.1 em edição 2024. Prefixo das evidências locais `run-20261229-`. Uma invocação por caso, com umask restaurada e nice 15. Os oito Red chegaram ao oráculo do custo depois das verificações funcionais. Green e Refactor tiveram a mesma contagem em cada linha.

| ID | Red, saída 1 | Green, saída 0 | Refactor, saída 0 | Medida Red → Refactor |
| --- | --- | --- | --- | --- |
| PCX1 | 021654.C6QIdq7a | 021755.TwMHa04i | 021821.FjB5W3BQ | 131 → 0 alocações na validação |
| PCX2 | 021654.FB8LVq6b | 021755.Vm5KJJmZ | 021821.EJbfeBYf | 9 → 6 consultas aos atributos |
| PCX3 | 021655.WuOrYtKX | 021756.yHeLEaH8 | 021822.G0k0N3UY | 279 → 2 alocações ao alterar estado |
| PCX4 | 021655.FaqjXefL | 021756.Zrx1R0rf | 021822.XN32XyYu | 39 → 13 decodificações de linha |
| PCX5 | 021656.uitldYie | 021757.OfXJouZV | 021823.HDPGIUOp | 6 → 4 alocações no parser |
| PCX6 | 021656.YOXe7IsH | 021757.IKW74E2e | 021823.ZOA8FH3M | 2 → 1 chamada a Adler32::update |
| PCX7 | 021656.yxhU12bT | 021757.oHtjjLO2 | 021824.Q1TfOoOa | 2 → 1 consulta via find |
| PCX8 | 021657.AGjEti62 | 021758.iiA7gsNd | 021824.tbLk418Y | 2 → 1 pesquisa por activity_index |

* As alocações são novas requisições observadas por FRESH_COUNTER, sem contar realocações nem custo temporal. A redução de PCX1 mede check sobre propriedades válidas, sem incluir respostas. O dublê do Writer conserva a ordem dos campos e os tipos escalares como texto. Não valida bytes Binder. PCX2 usa o find real, entrada sintética de 512 chaves e uma repetição antes da 513ª. A referência não nula ainda prevalece sobre VALUE de tipo desconhecido, mas não sobre nome ausente.
* PCX3 cobre troca, remoção, inserção, erro de persistência, restauração duplicada e cota sem chamar save. Não injeta falha física de disco. PCX4 usa 13 pares artificiais e constrói o esperado com struct.pack, incluindo alinhamento e as duas seções. O contador mede o corpo que decodifica hexadecimal. Continua existindo uma contagem prévia de linhas. PCX5 exercita parse diretamente, sem criar ZIP.
* PCX6 usa 11.309 bytes com dados sintéticos e checksum produzido por zlib, inclusive partições em 0, 11, 12, 13, 111, 112, 113, 5.552, 11.104 e fim. O método update é o de shared/algorithms/checksum.rs com um contador local. Um acerto do teste não certifica um DEX executável. PCX7 e PCX8 isolam resolução de dados e busca em inventário sintético. Não publicam pacote, componente ou autorização.
* Comparação contra fce20bf4 confirmou blocos de testes inalterados, inclusive o parser de controle em dex.rs. Nenhuma bateria, integração Android ou execução de teste legado. [Análise por método](revisao_package_calls.md).
