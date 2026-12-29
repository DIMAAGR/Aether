# AET-253 · Instrumentos manuais de evidência sobre d2642f2a

## Plano

Esta etapa prepara as entradas de [comparação PIF5](../../../tests/reconstrucao/differential/parcel_info/README.md) e de [custo](plano_perfil.md). As duas são executáveis avulsos sob tests/reconstrucao, sem inscrição automática na suíte do Cargo, boot, aquisição de autoridade ou configuração no Settings. Não modificar o histórico em tests/differential ou benchmarks anteriores. Os testes dirigidos usam só entradas criadas em diretórios temporários. Nenhum número sintético mede o produto.

- R253-DIF1. compare.py verifica tipo de arquivo, marca, erro fatal, sucesso, APK e ID por lado. Falta provar que os registros vêm de instâncias distintas. Negar mesmo identificador e mesmo inode de log nos dois lados, inclusive hard link cruzado de stdout para stderr. Manter igualdade de conteúdo válida quando os arquivos são independentes. Nenhuma inspeção de arquivos pessoais.
- R253-DIF2. Manifesto fechado no executável differential.rs. Uma comparação nova explicitamente nomeada, recusar ID estranho ou argumentos sobrando. Chamar o verificador existente com o interpretador isolado e manter stdout, stderr e status. O carregamento precisa funcionar a partir de outro diretório. Nenhuma opção de instalar ou lançar um aplicativo. Guardar capturas antes de comparar.
- R253-BEN1–6. O instrumento bench.rs reduz uma série de uma única população. Cada linha representa uma observação independente ou um lote explicitamente identificado, com contagens por operação. Conservar unidade, modo, volume, tempo de CPU, pico de memória, alocações e perdas. Rejeitar mistura, censura para decisão, ausência de métrica, sobreposição de identidade e resolução inadequada. Mediana convencional, quantis por [posto superior](https://numpy.org/doc/stable/reference/generated/numpy.quantile.html), desvio amostral e vazão bruta. Exigir ao menos 20 observações esperadas na cauda. Um lote não estabelece a cauda individual. Separar limites temporais estritos do teto inclusivo de memória. O resumo descritivo de interfaces/admin/src/bench.rs:298–337 admite p99 com 100 itens e filtra não finitos. Não aplicar suas regras de apresentação a um critério de aprovação.
- Para sobrecarga, quatro leituras RXXR ou XRRX por bloco independente, mesma carga e fixture. Uma razão por bloco com [reamostragem pareada](https://docs.scipy.org/doc/scipy/reference/generated/scipy.stats.bootstrap.html). Separar menos de trinta blocos, perda, ruído incompatível com margem e modo T informativo. Sem execução de benchmark agora. Publicar a incerteza sem converter piloto em decisão final. Os controles P255-01 e P255-02 são preparatórios. P255-03 e P255-04 permanecem reservados à bateria.
- Reversão por instrumento e sua montagem em conjunto. Nenhuma leitura de fonte é execução de referência. Manter os resultados brutos associados à revisão, sistema, entrada, comando e saída completa.
### Instrumentos e dependências

- bench.rs produz o plano por semente, com ID do bloco e posição das quatro execuções definidos antes da coleta. O coletor de cada operação conserva os arquivos originais e preenche os campos medidos. O redutor offline bench_report.py exige o plano e a correspondência integral para comparar pares. Separar o cálculo permite validar a aritmética e os dados sem medir o host durante a fase 3.
- BEN1 verifica a distribuição, conversões, desvio e empates. BEN2 verifica as caudas e o intervalo de confiança individual. BEN3 verifica janela de memória, unidades de lote e piso de relógio. BEN4 valida simetria do custo pareado e ruído, BEN5 invalida mistura, perda e ausência de observações. BEN6 inspeciona o agendamento e integra uma tabela sintética ao redutor. O número de blocos é configurável, não um argumento de poder estatístico. Nenhuma rotina aprova o marco.
### Segunda verificação da independência dos blocos

O ordinal não detecta duas leituras do mesmo intervalo. BEN7 injeta sobreposição de 1 ns, repetição dentro do mesmo bloco, ordem invertida e estouro da marca final. Adicionar início no mesmo relógio monotônico a todas as observações, inclusive às montagens sintéticas existentes. Comparar intervalos semiabertos antes de resumir. Isso prova ausência de sobreposição declarada, sem inferir independência estatística por proximidade ou separação. BEN8 exige CPU, memória e alocações de cada braço mesmo em sobrecarga de tempo nula. Agregar em uma passagem pelos blocos e impedir que duas execuções correlacionadas sejam contadas como blocos independentes.
## Reprodução dirigida e leitura dos recibos

Em macOS 27 ARM64 com rustc 1.100.1 e Python 3.11.6, compile cada entrada explicitamente em diretório temporário privado. Use caminhos absolutos para resolver o comparador ao lado do fonte. Na campanha, preserve a saída de cada comando original com evidence-run.

```sh
rustc --edition=2024 "$PWD/tests/reconstrucao/differential.rs" -o "$CASO/differential"
"$CASO/differential" --list
"$CASO/differential" PIF5 "$CASO/captures"
rustc --edition=2024 "$PWD/tests/reconstrucao/bench.rs" -o "$CASO/bench"
"$CASO/bench" --plan 30 D 42
python3 -IB tests/reconstrucao/bench_report.py samples.tsv --plan plan.tsv
```

Conservar o stdout do plano em plan.tsv antes da coleta. O TSV de medições usa cabeçalho literal, em ordem, separado por tabulações.

```text
operation	population	block	mode	iterations	elapsed	clock	cpu	peak	allocations	lost	started
```

A população identifica ambiente, revisão, operação, artefato, regime e geração no recibo. Horários e durações em ns, início e duração no mesmo relógio monotônico, pico em bytes. Guardar CPU, alocações e perdas mesmo quando o tempo não varia. Um lote dividido pelo número de iterações estima custo médio. Somente observações unitárias têm caudas. Uma série isolada aceita `--limit-ns` estrito e `--memory-limit` inclusivo, sem `--plan`. P90, P95 e P99 exigem 200, 400 e 2.000 unidades respectivamente. O intervalo individual de P95 usa estatísticas de ordem por inversão binomial, ver [referência de estatística](https://sites.rutgers.edu/kemal-gursoy/wp-content/uploads/sites/294/2020/06/GursoyStatBookUpdate.pdf#page=166). Em 400 unidades os postos são 371 e 389.

Cada bloco soma dois tempos por braço e produz uma razão relativa à referência. Reamostrar 2.000 vezes os blocos inteiros preserva o pareamento. Menos de 30 blocos ou intervalo mais largo que o orçamento impede concluir sobre a sobrecarga. T só informa o valor. Este programa planeja e reduz dados. A coleta por operação e a execução real de P255 continuam pendentes. Dados sintéticos não validam um orçamento nem a independência estatística do coletor.

### Ciclos de 29/12, prefixo run-20261229-

- DIF1 aceitou a mesma instância em 044544.MjKcg2Ty. Corrigido em 044558.hc1amHMw, com PIF6 em 044559.23aQfwH9. DIF2 detectou ausência do executável em 044908.cZiAEAT1. Em 044930.0Q1LYFrh um encerramento inesperado de capacidade após o marcador de sucesso ainda passava. O comparador preserva os sinais fatais da suíte e aplica também os do executor focal. DIF2, DIF1 e PIF6 passaram em 045014.KCheYY1M, 045016.085kjx1B e 045016.RsgwpaFe. Sem emulador ou alegação de comparação Android.
- BEN1–5 falharam pela ausência inicial do módulo em 044723.QHJ4dl13, 044723.D1I3AjRH, 044723.NxUMwZh4, 044723.xJOAaegH e 044723.G5qP0cKP. Primeiros verdes em 044826.nAN6HnH5, 044826.2gg1QgAo, 044826.Uno4KVRM, 044826.W3YwW3Hr e 044826.zYLcjztY. BEN6 passou de 044908.jla3p4wH para 044947.96zkpAVV.
- BEN7–8 inicialmente divergiram do esquema em 045136.7FdSdhAb e 045137.jPqkRBn7. Após incluir o início, as falhas válidas foram 045141.GKkmmFaH e 045141.9OQIKR0Z. Passaram em 045159.koLoQn7G e 045159.JkZQ3VQF. BEN1–6 após a alteração em 045159.MmsAiA1R, 045200.LXZBxLiQ, 045200.tyLdisA4, 045200.lIhJgga8, 045200.sY7dr4It e 045200.p804I7yj.
