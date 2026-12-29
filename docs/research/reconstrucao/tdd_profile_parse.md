# AET-245 · Uma extração de extensões por argv original

Plano em f6f38697, antes de editar produto. Fase 3, [revisão de operação](revisao_perfil_operacao.md), [gramática e seleção](tdd_cli_perfil.md). Os perfis da CLI existem com keystore. O caminho sem essa feature mantém a tradução anterior. Nenhuma configuração do runtime muda.

## Origem e prova do custo

* `src/interfaces/cli/mod.rs` run 85 recebe a sequência original. No ramo 106–119, profile sempre decide pedido ou erro. Para run, parse_run_command 253 em profile/request.rs chama Extensions::split 125. Um pedido com extensão resolve ou termina em erro. Só retorna None se não encontrou extensão. Nesse caso a busca visitou cada token da cauda uma vez.
* natural/parser.rs translate 11 pode retornar None, outra sequência ou erro. Se None, cli/mod.rs 134 move o próprio vetor original. Se Some, entram tokens canônicos, inclusive para benchmark em parse_benchmark 612 e para run em parse_run_like 102. Em particular benchmark produz run sem ter passado pela extração inicial. Um valor opaco copiado pelo tradutor pode se parecer com uma flag. Não usar o verbo de saída como prova de triagem do vetor de entrada. Não assumir que o tradutor de amanhã preservará todas as flags de hoje.
* Atualmente o despacho visual 234 e 381 chama ProfileOptions::parse_run_args 18 que volta a canonical 236, Extensions::split e parse_base 22. O segundo split repete exatamente n comparações de is_extension no run original sem extensão. Continua necessário para sequências traduzidas e entradas canônicas avulsas. A busca de --profile em parse_base decide outra condição. Mantê-la, assim como precedência das mensagens, normalização de alias, duplicatas, valores parecidos com flags e a seleção sem fallback do Core.
* Corte proposto. Distinguir no destino de run o vetor original já examinado do vetor produzido por translate. Somente o primeiro pode seguir diretamente ao parse_base de Lab. Concentrar essa alternativa no mesmo helper usado por canonical após ausência de extensões. Não armazenar autorização, flags globais ou contexto além da chamada. Manter o caminho de entrada natural, os erros privados e a origem independente do verbo traduzido.

## Pilotos planejados

[Instrumento](../../../tests/reconstrucao/profile_parse.py) em programa Rust isolado gerado a partir dos trechos da CLI e módulos de gramática do checkout. Os casos instrumentam entradas de split e is_extension apenas na cópia. Capturam pedido tipado, ausência ou mensagem antes de iniciar um consumidor. Comparar a rota do produto à composição anterior de parsers sobre os mesmos tokens e confirmar oráculos explícitos por família. Contar só o caminho sob teste.

* R245-PARSE1 test_scan_budget. Run comum, benchmark tradicional, perfil básico, opções inválidas e entradas semelhantes a flags. Uma entrada em split e n comparações para a cauda original sem extensão mesmo quando parse_base recusa.
* R245-PARSE2 test_dispatch_equivalence. Perfil natural e canônico, aliases, extensão em posição de valor, erros privados, tradução de benchmark e revalidação independente da saída. Diferenciar n bruto e n traduzido. Uma entrada canônica independente com extensões deve conservar a classificação. Reverter a escolha de parser se mudar qualquer recibo. Não tocar OR de features, coleta, exposição ou executores existentes.

## Resultado e evidências

macOS 27.0 arm64, rustc 1.100.1, Rust 2024, selecao.pilot. Cada invocação executou somente o seletor indicado. Arquivos brutos de stdout, stderr e código em `~/.local/share/aether-context-tools/logs/run-20261228-<sufixo>`.

| Caso | Red, saída 1 | Green, saída 0 | Refactor, saída 0 |
|---|---|---|---|
| R245-PARSE1 test_scan_budget | 214534.RlMZ5PQH | 214556.maAdF5nf | 214612.TyFRnXwl |
| R245-PARSE2 test_dispatch_equivalence | 214542.7Wn0BLjQ | 214600.HSMI75mc | 214615.AIWXMFxp |

Primeira tentativa de PARSE2, 214535.GIRcbTyG, saída 1. A expectativa da fixture para `run vlc with profiling --profile-source core --json` era Core, mas o tradutor existente recusou. A expectativa foi conferida ainda sem alteração de produto. O piloto conserva essa combinação como teste de erro e compara a forma natural aceita com `and export as json` à forma tradicional com `--json`. Essa descoberta não foi computada como Red de custo.

* Red. Em `run vlc --regime quickcore`, duas entradas em split e seis verificações para três termos. Em `run vlc --profile --focus mem`, duas e oito para quatro. Os pedidos tipados e erros foram confrontados antes de cobrar a contagem. Em PARSE2 a entrada de custo é a última, após os controles de equivalência e proveniência.
* Green. run marca se houve tradução no próprio match de natural::translate. visual 328 recebe a origem e, só no ramo run 392, escolhe parse_run_args para uma tradução e parse_without_extensions para o vetor original. Este helper em options.rs 22, visível até cli, reaproveita parse_base 28. canonical em request.rs 236 chama o mesmo helper quando seu próprio split não encontra extensão. Sem memória persistente entre comandos ou marca de autorização. A variante sem keystore não compila o marcador nem visual.
* Refactor. Comentário no ponto de seleção, delimitação do ramo de despacho e mapeamento da opção sem reconstruir erro. As duas entradas acima passaram a uma busca com três e quatro termos, respectivamente. Oito sequências em PARSE1 e dezesseis em PARSE2. O run natural com memory profiling mantém duas consultas, cada qual sobre um vetor diferente. O shorthand profile tem uma consulta. O alias `benchmark vlc 2 times` preservou uma busca de quatro termos no vetor traduzido. `benchmark --trace` conserva seu erro. Os dois pilotos finais não emitiram aviso de compilação. Nas primeiras versões o recorte não usava o parâmetro entry, tratado explicitamente no Refactor.

Não se mediu tempo. O piloto cobre o recorte com keystore, sem executar o coletor, o aplicativo ou chamadas de lançamento. A comparação com a composição anterior compartilha o parser base, portanto os oráculos explícitos de ramo, equivalência, privacidade e número de visitas complementam a comparação. Mantidos is_extension, split, resolve, parse_profile_command, parse_run_command, parse_run_args, parse_base e os módulos de tradução natural. Permanecem os recortes de extração de cli_dispatch e bench_argv. Esses testes anteriores não foram executados nesta janela.

## Efeito nas opções adjacentes

A tradução de benchmark entra em parse_run_like com o alvo original e as palavras with benchmark. Ela pode gerar --repeat, --json e --out. A rejeição de conflito de benchmark com perfil continua antes de strip_bench_export, e a restrição a JSON de execução individual fica no consumidor anterior. O controle de dois tipos de argv evita interpretar um alias como comando já verificado. O catálogo de lab e a seleção Core conservam a mesma ordem. Em f6f38697, os controles [LAB](tdd_lab_evidence.md) de validade da comparação e artefatos já complementam a revisão anterior. profile/report.rs run_lab ainda informa foco e profundidade no preâmbulo e fornece somente apps e out ao coletor. collect.py 657 e 685 distinguem o braço instrumentado também por -l. O custo de ativar logs, amostras externas e coleta de alocação continua separado do número de visitas no parser.

## Reprodução

```sh
~/.local/share/aether-context-tools/bin/evidence-run /bin/sh -c 'umask "$1"; shift; exec "$@"' sh "$(umask)" nice -n 12 python3 -B -m unittest tests.reconstrucao.profile_parse.ProfileParse.test_scan_budget
~/.local/share/aether-context-tools/bin/evidence-run /bin/sh -c 'umask "$1"; shift; exec "$@"' sh "$(umask)" nice -n 12 python3 -B -m unittest tests.reconstrucao.profile_parse.ProfileParse.test_dispatch_equivalence
```
