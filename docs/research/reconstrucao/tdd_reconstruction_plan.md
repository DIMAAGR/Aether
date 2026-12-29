# AET-242 · Plano estático de dependências para a suíte nova

Etapa anterior à autorização da AET-254. Fixtures privadas inventadas, sem importar os métodos listados nem chamar compiladores. A partir do [item 1 de prontidão](prontidao_suite_ea1c.md#corte-mínimo-ainda-necessário-para-executar-por-id), separar a observação fornecida pelo coordenador da especificação revisada do plano.

* PLN1, catálogo. Vincular revisão, estado local autorizado, manifesto, diagnósticos e entradas únicas a todos os IDs. Conferir metadados PF e agrupar Rust por alvo e conjunto de features, sem atribuir aprovação nem equivalência a combinações distintas.
* PLN2, dependências. Rejeitar referências ausentes, repetição, laços diretos e indiretos. Ordenar predecessores antes dos consumidores. Demonstrar propagação separada de falhas e espera por pré-condição, sem bloquear ramos independentes.
* PLN3, insumos. Exigir lista explícita por caso, impedir desvio de raiz e substituição por link, conferir hashes de fixtures e scripts autorizados, detectar insumos órfãos. Evitar reler o mesmo arquivo por consumidor.
* PLN4, oráculos. Exigir grupo, ferramentas, limites de tempo e espaço, predicado verificável declarado e modo positivo ou negativo explícito. Reaproveitar o contrato literal de PYA sem permitir exceção Rust ainda sem adaptador. Nenhuma regex recebida, script de despacho ou aprovação por prefixo.

## Fronteiras e consumo

API Python do [planejador](../../../tools/architecture/reconstruction_plan.py), sem CLI ou controle de processos. O futuro coordenador fornece ao `prepare(root, specification, *, snapshot)` um Path de checkout estável, uma especificação previamente aprovada e um retrato independente da projeção de arquivos.

* snapshot contém exatamente revision, local e files. revision identifica o commit por 40 ou 64 dígitos hexadecimais minúsculos. files associa caminhos relativos canônicos a SHA-256 dos bytes ativos. local é a lista sem repetição dos arquivos existentes dessa projeção com delta autorizado. Uma remoção que tire um insumo obrigatório impede a preparação. A origem do commit e a reconciliação integral de deltas com Git pertencem ao coordenador. Nenhuma alteração local se torna autorizada por estar legível.
* specification contém exatamente snapshot_sha256 e cases. O valor vinculado é fingerprint(snapshot) em JSON canônico com chaves ordenadas, separadores compactos e escape ASCII. A comparação só tem valor se o digest autorizado for conservado em separado da observação. Recalculá-lo automaticamente para aceitar divergências perde a garantia. A responsabilidade de proteger também a especificação completa, incluindo oráculos, é do coordenador. Este módulo recebe objetos já interpretados. Um leitor externo deve rejeitar chaves repetidas antes de produzir dicionários.
* cases é uma lista com exatamente uma entrada por ID autorizado de cases.tsv. Cada entrada declara id, group, needs, tools, inputs, timeout_s, scratch_bytes, oracle, fatal e rust. Os três campos de lista needs, tools e inputs exigem declaração explícita, inclusive quando vazios. O prazo em segundos positivos e o espaço em bytes não negativos são inteiros. Não há despacho por grupo, interpretação de string como comando nem dedução de ferramentas. Os grupos Rust usam chaves em memória de alvo e tupla ordenada de features, mantendo a seleção original. O retorno preserva os campos, ordem topológica, grupos, fontes, posição, hashes e expected consumível por PythonCases.
* A posição rust é nula em Python, onde a localização vem de PF. Em Rust é o par em lista de caminho .rs e número físico de linha a partir de 1. A projeção precisa coincidir com os manifestos, fontes mapeadas, notas e módulos de diagnóstico e união dos inputs e fontes Rust. Sem insumos órfãos, links ou caminhos que saem da raiz. O planejador confere todos os bytes declarados em blocos de 64 KiB, uma varredura adicional por fonte além da leitura de catálogo e AST. Conta linhas Rust nos mesmos bytes, incluindo última sem LF. A posição declarada não comprova resolução do símbolo ou cfg. O vínculo com a listagem exata e não ignorada do artefato e a prova de identidade da CLI permanecem por construir.
* O oráculo single_pass exige fatal nulo. negative exige em Python uma lista de fluxo, literal UTF-8 e contagem positiva segundo [PYA](tdd_python_case.md). Isso só classifica a expectativa de diagnóstico do método autorizado. Não comprova mérito do corpo, logs internos ou incidência real de falha Android. Outros oráculos ou controles negativos de diagnóstico Rust ainda aguardam implementação própria.
* `readiness(plan, results, available)` recebe estados terminais já conferidos por ID e conjunto de ferramentas disponíveis. Um consumidor com ancestral pendente espera. Falha, omissão, timeout ou ferramenta ausente propagam bloqueio somente aos dependentes. É inconsistente atribuir resultado ao consumidor antes do sucesso dos predecessores. A disponibilidade atual não altera resultados históricos. ready reconhece apenas essas pré-condições estáticas. Continuam obrigatórias as verificações externas de autorização, ambiente, versões, artefatos, espaço, tempo e logs no instante de cada tentativa.

A prova é limitada à projeção e à estabilidade suposta ao longo da leitura. O coordenador deve definir a projeção completa, incluindo dependências transitivas e fixtures, e repetir a conferência em fronteiras de mutação. Não há detecção automática de helper omitido ou de troca e restauração concorrentes, varredura global de checkout, inferência de cobertura de matriz, medição real de espaço nem prova de que a futura suíte é executável. Nenhum catálogo de produção ou compilador foi acionado por este corte.

## TDD em 4dcc1f15

macOS 27.0 arm64, Python 3.11.6. O [piloto](../../../tests/reconstrucao/reconstruction_plan.py) cria diretório temporário privado, módulo que lançaria erro se fosse importado, três nomes Rust fictícios em duas configurações, arquivo binário compartilhado e manifestos mínimos. Todos os casos são novos. Cada execução abaixo usou um único SUFIXO e uma chamada isolada. Recibos em run-20261229-.

```sh
mask=$(umask)
~/.local/share/aether-context-tools/bin/evidence-run /bin/sh -c 'umask "$1"; shift; exec "$@"' focal "$mask" nice -n 15 python3 -B -m unittest "tests.reconstrucao.reconstruction_plan.StaticPlan.test_${SUFIXO}"
```

| ID | SUFIXO | Red | Green | Refactor |
|---|---|---|---|---|
| R242-PLN1 | catalog | 065725.gGefad9L | 065803.ezRitJa9 | 065816.rJJyZBk6 |
| R242-PLN2 | dependencies | 065726.Rrqai1k7 | 065803.8QAYOzlo | 065816.C0lF2l31 |
| R242-PLN3 | inputs | 065726.6MF7RC5y | 065804.7bIOenjJ | 065817.VDuOrAse |
| R242-PLN4 | oracles | 065727.CejLUD7F | 065804.zpRWt6vx | 065818.wcGCEL3T |

A API inicial vazia falhou com saída 1 nas quatro chaves ausentes cases, order, snapshot_sha256 e expected. Cada Green e Refactor retornou 0 com um método executado. A refatoração extraiu _verify_sources e removeu a consulta separada de tamanho do arquivo após a leitura. Context Mode local em três consultas de origem e processamento de fontes e recibos. Resumo Git por daily/RTK. Nenhum despacho da AET-254.
