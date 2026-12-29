# AET-245 · Preservar argumentos na abertura comum

[Revisão prévia](revisao_perfil_operacao.md). Fase 3, base 493f1283. Escopo da mudança em `src/interfaces/cli/mod.rs`. Nenhuma carga de benchmark, coleta, lançamento de aplicativo ou execução do binário de produto.

## Plano antes do Red

Em visual 381–407, o perfil já retornou antes da chamada a strip_bench_export 449. O filtro duplica a fatia e as Strings inclusive sem --bench ou sem opção de exportação. O caminho de saída também é clonado. parse_launch 526 consome uma fatia e devolve alvo e ambiente emprestados. bench.rs repeat 411 copia para Command somente os argumentos que serão enviados, single 68 e single_json 29 usam alvo e caminho sem prolongar o empréstimo. Manter os consumidores síncronos, a precedência de validação, os erros e o código de seleção de comandos. Emprestar a fatia inteira quando o filtro não altera nada e o valor de --out diretamente da entrada. Materializar uma única sequência contígua quando exigir retirada, sem editar a origem.

O piloto vai extrair strip_bench_export e parse_launch reais e a estrutura Launch. Dublês só dos tipos administrativos e do regime padrão. Conferir a sequência integral, os flags, o resultado de parse_launch e a identidade da fatia e dos buffers de strings não vazias enquanto os argumentos de entrada permanecem vivos. Contar cópias retidas por diferença de endereços na saída, sem instrumentar alocador ou inferir custo temporal. Não usar endereços de strings vazias como prova. R245-ARGV1 deve detectar a cópia em chamadas sem filtro efetivo. R245-ARGV2 deve detectar o caminho de exportação clonado e preservar a semântica atual de duplicatas, valores ausentes, posição das flags, Unicode e conflitos. Reversão local pelo retorno do vetor possuído.

## Evidência focal

macOS 27.0 arm64, rustc 1.100.1, edição 2024. [Piloto](../../../tests/reconstrucao/bench_argv.py) com selecao.pilot. Logs sob `~/.local/share/aether-context-tools/logs/run-20261228-<sufixo>`, stdout, stderr e status por invocação.

| ID e método em tests.reconstrucao.bench_argv.BenchArgv | Red, saída 1 | Green, saída 0 | Refactor, saída 0 |
|---|---|---|---|
| R245-ARGV1 test_borrow_when_unchanged | 212854.PzuvGJtg | 212919.ZZNvEs5i | 212949.2JsrBRkt |
| R245-ARGV2 test_filter_and_errors | 212859.1fyFBHqE | 212925.IhkiV3cv | 212955.ER2zR94W |

Reprodução na raiz, uma invocação por seletor.

```sh
~/.local/share/aether-context-tools/bin/evidence-run /bin/sh -c 'umask "$1"; shift; exec "$@"' sh "$(umask)" nice -n 12 python3 -B -m unittest tests.reconstrucao.bench_argv.BenchArgv.test_borrow_when_unchanged
~/.local/share/aether-context-tools/bin/evidence-run /bin/sh -c 'umask "$1"; shift; exec "$@"' sh "$(umask)" nice -n 12 python3 -B -m unittest tests.reconstrucao.bench_argv.BenchArgv.test_filter_and_errors
```

**Red.** O primeiro caso encontrou quatro buffers copiados para quatro argumentos sem benchmark. O segundo encontrou um caminho clonado para --out, além de duas Strings retidas na sequência filtrada. O conteúdo e a seleção já coincidiam antes de reprovar a identidade.

**Green.** strip_bench_export retorna `Cow<'_, [String]>` e `Option<&str>`. O primeiro empréstimo dura até o consumo síncrono do launch. O segundo sempre aponta à entrada, mesmo quando há vetor novo. O único ajuste em visual passa esse valor diretamente a single_json. Nenhuma troca de precedência. Na primeira versão, uma remoção já alocava o vetor de saída. Os oito roteiros sem remoção preservaram a fatia inteira, inclusive falta de valor final e ausência de benchmark.

**Refactor.** O filtro conserva trechos por intervalo. Só ao encontrar o segundo intervalo não vazio aloca um vetor com espaço para no máximo n−1 argumentos, pois ao menos uma retirada separa os trechos. A reserva cobre também o terceiro intervalo possível. Cada String mantida nessa via descontínua ganha uma cópia. A sonda exige agora também zero cópias de conteúdo se os índices restantes são consecutivos. Das dez entradas de ARGV2, quatro mantiveram um trecho contínuo sem copiar, seis juntaram trechos. O destino não foi duplicado. Nenhum buffer é mutado ou usado após a vida de args.

Preservou-se inclusive a semântica antiga de --out seguido por valor que começa com hífen, de --json e --out repetidos e da ausência de --bench após uma retirada. Não é validação nova dessas combinações. No teste de repetição com JSON, parse_launch reconhece a repetição e visual mantém a rejeição posterior. O teste focal não executa visual, o processo de benchmark nem a escrita do arquivo. O teste integrado da CLI permanece para o lote autorizado.
