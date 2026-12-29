# AET-245 · Performance no Studio · linha 265

Plano prévio em 3d393b00. A página já adia a resolução de sessão no resumo e lê Frames apenas em Graphics. Preservar essa decisão, o seletor, a origem histórica de gates::tree, a regra de regime e o valor observado inclusive zero. A fachada continua dona do despacho, resumo e recursos. timeline.rs passa a apresentar a abertura e preparar a exportação. comparison.rs passa a comparar históricos.

- R245-PVIEW1, test_export. Instrumentar a construção real de CSV e a invocação da macro JSON por dublê. Antes, startup:364–400 produz ambos mesmo sem solicitação. Esperar zero antes do clique, apenas o formato escolhido, mesmo resultado ao repetir e após troca de seleção. Manter os estágios mostrados em um Rc local aos dois callbacks GPUI e copiar só identificadores necessários. Evitar duas cópias da série. Há custo de retenção até o descarte dos listeners.
- R245-PVIEW2, test_borrow. Executar o trecho real de compare:614–628 com Clone contado. Referência explícita, ausente, regime preferido mesmo se posterior, alternativa da mesma aplicação e ausência. session_choices, dropdown e session_picker recebem &self. Preservar a política de IDs e emprestar enquanto se monta a página.
- R245-PVIEW3, test_routes. Exigir separação, uma projeção da abertura, nenhum acesso a Frames nos dois filhos, histórico de retenção intacto e callbacks distintos. Repetir os seletores novos FT2, FT3, FS4 e STX3 com só a montagem adaptada. Sem GUI, Cargo ou bateria. Reversão conjunta das fontes e das montagens.

## Implementação e evidência

Em performance/mod.rs, bars:22, frames_of:55, performance:62, session_picker:113, summary:133 e resource:198 ficaram literais (checagem dos dois intervalos da fonte por Context Mode). O seletor continua por sessão exata, incluindo caminho de Frames, e a transição de Graphics mantém a chamada a acquire. Essa chamada atualiza a coleta da interface. A comparação usa os históricos de Admin, sem comando de ativação de Gate. Nenhuma mudança em autorização, Settings, Inspector ou Traces.

Em timeline.rs:9, startup calcula uma vez os estágios e o total, empresta a série por toda a montagem, usa o mesmo vetor de estágios para as duas opções de exportação e conserva os metadados exibidos. Antes eram duas cópias profundas quando havia série e duas projeções de saída por desenho. Agora há dois clones de identificadores, uma alocação Rc com uma referência adicional por desenho e retenção do vetor até descarte dos listeners. A serialização escolhida ocorre antes do diálogo de destino e é repetida se o usuário clicar outra vez. O CSV escreve na String final sem alocar uma String temporária por linha. O JSON preserva a lista e os campos da macro anterior. Em comparison.rs:6, compare empresta a segunda sessão respeitando o ID explícito e as duas prioridades do fallback. Continuam a junção pela primeira ocorrência de nome, os dois totais opcionais e uma projeção histórica de retenção por lado. Sem cache entre sessões ou alteração do filtro textual do menu.

Recebimentos locais run-20261229- na ordem Red, Green e Refactor. Comando por seletor a partir da raiz em macOS 27.0 arm64, Python 3.11.6 e rustc 1.100.1.

```sh
~/.local/share/aether-context-tools/bin/evidence-run /bin/sh -c 'umask "$1"; shift; exec "$@"' sh "$(umask)" env CARGO_BUILD_JOBS=1 CARGO_NET_OFFLINE=true nice -n 15 python3 -B -m unittest "tests.reconstrucao.performance_split.PerformanceSplit.$metodo"
```

| Caso | Red (1) | Green (0) | Refactor (0) |
| --- | --- | --- | --- |
| PVIEW1 test_export | 032739.qDUBuUEh | 032802.3jZM2BDl | 032816.bwckDyGO |
| PVIEW2 test_borrow | 032733.J30a3nrK | 032804.cowEen2O | 032818.T1Izthy0 |
| PVIEW3 test_routes | 032735.8MFUjeNd | 032805.M5ZwlfKe | 032818.9GweW1ZZ |

Primeira montagem 032732.S95apbpf recusada por FnOnce no adaptador do dublê. Corrigido antes da produção. Red efetivo de PVIEW1 observou (1,1) antes de clicar. Final mostrou (0,0), (0,1) e (2,1) com a seleção original, CSV exato e total observado zero. O dublê JSON inspeciona identidade, etapas e chamadas, sem validar bytes de serde_json. No Refactor a macro passou a consumir os campos de etapa, removendo aviso do dublê, e o CSV passou a writeln!. PVIEW2 passou de três clones para zero, PVIEW3 detectou a monolítica inicial e a roteirização final.

Na repetição individual com apenas a montagem ajustada passaram FT2 032819.MqKkMV11, FT3 032820.xLCcOEeZ, FS4 032820.lWIHa7sk e STX3 032826.LpNjhAz4. Mínimos observados nas pré-checagens de espaço e memória acima de 2 GiB e 20%. Sem tempos de referência, compilação GPUI integrada ou execução de app. Busca local por caminhos e métodos, resumo Git via daily, conferência de trechos de edição e recibos via Context Mode. Índices e controle de integração coordenados centralmente.
