# AET-137 — Localizar a latência do Counter

**Em andamento** · Pós-M06 · Entrada e apresentação · depende de AET-133.

## Implementação

Cruzar clique imediato e espaçado, com e sem observador de texto. Vincular DOWN e UP ao destinatário, autorização, injeção, mutação dentro do listener, desenho, fila Rust, submissão e recibo Metal. Medir OCR e leitura da faixa fora da resposta. Repetir com interação física sem captura e referência Android.

## Matriz e aceite

Exigir 0 → 1 → 2 confirmado, mesma janela e PID, zero perda ou reordenação. Medir p50 e p95 de cada trecho e reduzir o p95 até o drawable alterado em cada regime. Distinguir duração total do listener da mutação e não subtrair relógios sem calibração.

Aplicar o [protocolo comum e reversão](../docs/research/consolidacao-pos-m06.md#saída-do-pós-m06). Registrar falhas, condições e métricas por tentativa antes de decidir.

## Primeiro cruzamento em 16/12/2026

Mac ARM64, Android 15, APK instalado inalterado. Repetir o [protocolo da AET-133](133-correlacao-counter.md) com AETHER_COUNTER_PREPARE=1. O primeiro dígito ativa AETHER_COUNTER_SETTLE=1 (agendar cada clique 1 s depois da confirmação anterior). O segundo ativa AETHER_COUNTER_TEXT=1 (TextWatcher e OnDrawListener na fixture, exigir --require-text no replay). Cada linha é uma sessão. Tempos em ms.

| Ordem | UP → apresentação de 1 / 2 | OCR de 0 / 1 / 2 | Mutação de 1 / 2 | Fim da mutação → onDraw |
|---|---|---|---|---|
| [00](evidencias/137/00.json) | 262,7 / 187,0 | 222,9 / 9,6 / 10,9 | sem coleta | sem coleta |
| [10](evidencias/137/10.json) | 113,6 / 89,0 | 136,2 / 7,7 / 10,3 | sem coleta | sem coleta |
| [11](evidencias/137/11.json) | 144,2 / 124,1 | 138,6 / 6,9 / 15,7 | 24,233 / 1,584 | 0,819 / 5,202 |
| [01](evidencias/137/01.json) | 185,4 / 191,6 | 138,4 / 5,8 / 10,2 | 20,386 / 0,828 | 0,968 / 1,049 |

Os quatro replays confirmaram os gestos e 16/16 filhos recolhidos. Cada sessão registrou um drawable inicial descartado e reapresentou o quadro 1. Nos cliques imediatos os efeitos chegaram nos quadros 7 e 13. A duração da injeção UP caiu de 43,1/32,0 em 00 para 0,55/0,66 em 10. A fila, as animações e a captura na thread principal ainda se confundem. O OCR do novo valor ocorre após o recibo. A leitura anterior pode ter produzido atraso acumulado. O intervalo de 1 s está fora da medida. O observador pode mudar o custo de edição de TextView. Não somar relógios nem atribuir a diferença a uma otimização do produto. Medir toque físico, quadro sem OCR, duração integral do listener e fim do Canvas antes de fechar.

## Onde estão os 190 ms

![Segundo clique de 00 e 10](../docs/research/figuras/counter-latencia.svg)

[Oito gestos correlacionados](evidencias/145/clicks.jsonl). Reprocessar os quatro JSON desta tarefa por sessão e por ID do gesto. Usar up.received_ns como origem. Associar counts.value ao ID, obter o frame confirmado em counts.frame e buscar os timestamps do mesmo ID em frames. Enumerar apresentações estritamente entre UP e o valor comprovado. Não subtrair diretamente os timestamps de dispatch, que usam outro relógio.

| Controle e gesto | Recibos intermediários | UP → chegada do quadro correto (ms) | Chegada → submissão (ms) | Submissão → apresentação (ms) | Total (ms) |
|---|---:|---:|---:|---:|---:|
| 00 · 2 | 5 | 154,804 | 0,159 | 32,048 | 187,010 |
| 01 · 2 | 5 | 158,977 | 0,107 | 32,561 | 191,645 |
| 10 · 2 | 1 | 56,768 | 0,270 | 31,922 | 88,959 |
| 11 · 2 | 1 | 75,187 | 0,255 | 48,652 | 124,094 |

Os dois gestos de cada sessão têm a mesma contagem intermediária. As parcelas foram arredondadas separadamente. O OCR do quadro correto vem depois da apresentação. A leitura da faixa e o OCR anteriores ainda podem ocupar a thread principal e alterar o momento do próximo evento. As cinco apresentações não provam cinco buffers simultaneamente enfileirados. Medir a idade do conteúdo na origem, não descartar frames indiscriminadamente.

Próximo lote, correlacionar por sessão, PID, TID, display, geração de janela, gesto, ação, buffer e frame. Medir recepção local, processamento no apresentador, serialização, transporte, leitura Rust, autorização de foco, envio ao Android, construção do MotionEvent, injeção, despacho, listener, estado, invalidação, layout, desenho, produção, disponibilidade, recepção, submissão e apresentação. Separar CPU, bloqueios, sincronização, espera do próximo pulso, automação, OCR e custo de coleta. A fixture CounterClicks usa eventos locais e uma faixa RGB no drawable. Não mede o tempo físico do mouse ou do painel.
