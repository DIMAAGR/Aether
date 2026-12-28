# Populações, unidades e desfecho das medições

[Inventário de 77 tabelas](historico.tsv). Restante dos TSV de tasks/evidencias após [AET-130](laboratorio.md) e [AET-169](medicoes.md). São 50 formatos de primeira linha, 13.314 linhas físicas e 88.882 campos separados por tabulação, incluindo cabeçalhos, comentários e blocos de outros formatos. A inspeção por registro e as recontagens abaixo não reexecutam os casos. Não há novo benchmark ou validação de APK.

## Sessão e resultado integral

O vínculo entre 030-identidade e os três conjuntos 119-ab usa o identificador curto, único nos 49 registros de cada lado. Modos, gates e códigos coincidem. Os 49 ensaios terminaram com 1. Nos 23 com sete callbacks o gate é normal. Além deles há 11 bloqueados, dez transitórios e cinco sem prova. O [relatório original](../../../tasks/evidencias/119-ab.md) já explicitava a reprovação global das 40 sessões principais. A série utilizava processos frios sobre perfil persistente em M3, macOS 27.0, 16 KiB, com diferenças de coleta entre variantes. O tempo de primeira chamada incluía preparação externa. A instrumentação futura precisa distinguir esse intervalo do tempo interno do Core.

| Série | Execuções | Com sete eventos | Com contadores por processo | Linhas estatísticas | Campos recalculados |
|---|---:|---:|---:|---:|---:|
| Principal | 40 | 17 | 23 | 168 | 840 |
| Perfil pesado | 4 | 4 | 4 | 64 | 320 |
| Repetição | 5 | 2 | 1 | 37 | 185 |

Para cada grupo por modo, opt e trace, desconsiderar gate failed, excluir clock_gap e retirar valores ausentes de cada métrica. Contar, calcular mediana, mediana dos desvios absolutos em torno dela, mínimo e máximo. A entrada 0d58506a continua válida como observação de bloqueio e fica fora das medições de tempo. Na principal, 806 campos exatos e 34 a 0,005 da referência, diferença compatível com arredondamento a duas casas. Nos outros conjuntos todos os 505 valores coincidem. Sem as exclusões, 130 campos da série principal diferem em mais de um milionésimo. Excluir apenas failed ainda deixa 63. Exigir êxito integral deixa a população vazia.

Em 28 sessões há 219 linhas de processo. Somar por sessão CPU, threads, wakeups ociosos, wakeups de interrupção e footprint recompõe os 140 totais com tolerância de 0,011 para CPU em ms. Isso não desconta páginas compartilhadas. Há 30 sessões com trace ligado. A flag sozinha não assegura que os contadores tenham sido publicados.

Em outro recorte, 19 tabelas de verificações com status em coluna registram 3.075 vínculos com 3.058 identificadores locais distintos, sem conflito de código por identificador. As contagens por código são 2.982 para zero, 57 para 1, 18 para 3, três para 5, 13 para 101 e duas para 134. A interpretação depende do controle esperado e dos logs do caso. Nem a linha de controle negativo nem uma repetição de evidência é um sucesso adicional. Os 31 APPROVED de 030-lote e as seis recusas CLI de 030-veredito pertencem a outros recortes.

## Microbenchmarks recuperáveis

- Em 012-tls-bootstrap, excluir rodada 0 nas duas vias. As dez amostras por estratégia dão medianas de execução de 4.998.229 ns em TLV e 5.043.729,5 ns na ponte. O mapa LLDB de debug tem 663 posições de leitura e uma de escrita por via, com 48 leituras distintas usadas. Não atribuir a diferença de tempo a uma contagem de debug. Em 090-tls-amostras as seis distribuições nos comentários têm 11 medições por acesso. Medianas e extremos coincidem, em unidade distinta do lote tabular.
- Em 024-arena-macos, agrupar as 1.413 linhas sample por base, bytes, workers, modo e estratégia. Nove amostras em cada uma das 157 chaves de 024-arena-timings. Os elementos 3, 5 e 7 ordenados recompõem 471 quartis a menos de 0,000501 ns. Preservar separadamente reserva, páginas escritas, residência e pico.
- As cinco tabelas de desempenho 109, 110, 111, 113 e 114 somam 264 distribuições. Em 260, n=8 e p95 pelo vizinho superior é o máximo. Nas duas linhas de getpid da AET-110, retirar amostra zero de cada lote dá 96 durações por revisão. Os 216 produtos PID × 500.000 conferem com o checksum. Dividir por chamadas recompõe p50 de 13,0545 e 13,14 ns e p95 de 14,922582 e 14,814834 ns. O resultado depende do tamanho e do custo fixo do lote.
- Em 111-retorno-sinal, dividir os tempos por repetições, alinhar o par pela revisão de controle e, na calibração contra si, pela ordem. Nas 12 linhas conferem os quatro percentis e a mediana e extremos dos deltas. O limiar segue o maior módulo dos extremos de calibração por perfil e janela. Preservar o par antes de resumir.

## Janela, monitor e composição

O [relato de abertura e memória](../../../tasks/evidencias/197/README.md) menciona sete descartes em 24. O TSV tem seis saídas 3 com duas ausências cada e 18 saídas zero, confirmadas pelos tamanhos da própria tabela. A ordem old, new, new, old se repete seis vezes. A exclusão quebra o equilíbrio dentro de blocos. As oito medianas publicadas estão coerentes com ns convertidos em ms e bytes em MB decimais.

| Aplicativo | N antes / depois | Mediana em ms | Mediana em MB |
|---|---|---|---|
| Calculator | 4 / 5 | 2770,18 → 2643,82 | 388,32 → 390,06 |
| Notes | 5 / 4 | 2527,08 → 2452,48 | 396,32 → 394,87 |

Não há efeito causal demonstrado. A série 214 tem 149 rodadas distintas e 35.477 quadros. As duas colunas chamadas coerencia pertencem a sinais diferentes. A leitura posicional dá medianas de 0,92 para recibo e 0,53 para aplicativo. Um dicionário indexado pelo nome poderia perder a primeira. O salto de fase de 1,0 a 13,2 ms entre 22h35 e 23h54 inclui uma lacuna de observação. Fase módulo período exige análise circular. A mediana de 33,0 ms entre os p50 das rodadas não é o p50 dos quadros.

Nos relatórios 168 os identificadores counter-00 e counter-01 reaparecem em janelas de coleta distintas. Não parear por esse nome. No primeiro, 31 das 40 linhas de thread Java abrangem três capturas. No segundo, 34 de 40 abrangem duas. O bloco de host tem milissegundos e o de Java tem ticks.

## Alcance e identidade

- [AET-125 e fontes AOSP](ativacao_servicos.md) separam classe alcançável, operação efetiva e duração de tarefa. Os 61 nomes da AET-141 agregam 70 entradas, 13 comuns aos dois fechos, sete exclusivas do manager e duas do provider. O [método da AET-141](../../../tasks/141-reuso.md) reconhece a superestimação por homônimos. Em outra sessão, 152/b48/i3 registra 266 intervalos não sobrepostos em 266 caminhos, mas 261 nomes finais. Há mais de uma libc++.so, liblzma.so, libunwindstack.so, libbase.so e libexpat.so. Nome final não serve de identidade para reuso de imagem.
- O catálogo histórico 154 preserva os primeiros 100 números, nomes, pacotes e versões da base em 151 linhas. Preflight OK em 69 de 100 e 35 de 51 reservas. As 67 expressões são compiláveis. Elas não demonstram que uma chamada ocorreu. O levantamento 187 dá 49 respostas HTTP 200 e três 404. A resposta à página não garante o pacote.
- Na AET-227 há 106 caminhos de APK para 84 pacotes, 105 hashes de conteúdo e 4.183.751.253 bytes. Há 101 outros caminhos, 81 hashes e 47.612.802 bytes. A tabela distingue 67 APKs sem consulta, 38 com assinatura moderna registrada como íntegra e um somente v1. Reconciliação de registros, sem validar assinaturas ou atribuir suporte.

Evidência local de 28/12/2026. Seleção 144327.w9JhQEJh, primeira recomposição 144823.78nCu88N. A primeira extração de 197 falhou ao tentar converter ausência em inteiro, preservada em 144930.bA8wVrH3. Recontagem 144945.SegPoaZc e 145143.Q3cViFDj com separação de códigos. A primeira montagem do inventário avaliou a coluna de eventos em tabela de nove colunas e falhou em 145501.dNUxLKdx. A classificação por formato em 145514.LQQt4sDG preserva a entrada original.
