# Dashboard Pós-M06 — revisão e plano de implementação

20/12/2026 · levantamento offline sobre `c0b375dd`, ramo `quickcore/aet-169`. AET-147 S2–S4 e dependência da AET-146. A etapa C não autoriza execução de APK, D, benchmarks nem M00. A versão e os manifestos pertencem à integração central.

## Inventário e limites

| Evidência existente | Identidade | Campos e interpretação |
|---|---|---|
| `suites/<suite>/<lote>/events.jsonl`, `results.jsonl`, `<caso>/exit.txt`, `stdout.log` | lote/caso e estado final, dados compactos | Executor comum. `events` é a autoridade do estado em andamento; `results` preserva os casos terminais. Sem `done` e código final, lote incompleto. Um sucesso de caso dentro de lote falho continua distinguível. |
| `v6-public/public.json`, `v6-temporary/temporary.json` | 1 sessão instalada ou sequência de instalação/configuração/visual temporária; ordens devem concordar com stdout | `sample()` em `src/lib.rs` já valida esta associação e usa `timeline`, `receipt` e `workers::replay`. Não lê `managed.stderr` na consulta. |
| `v6-{counter,input,hello,layout}/summary.json`, `v6-metrics-*/metrics.json` | `session`, `name`, `exit`, `content` e stdout/marcador observado; métrica derivada referencia sessão do caso fonte | `visual_cohort.exercise`, `visual_metrics.summarize`, `m06_suite.measurements`. Primeira observação de quadro por polling, diferente de recibo Metal monotônico. `frame_history` tem frames, buffers, perdas, liberações e redimensionamentos; `ownership` tem alocações e conclusões GPU, que são contagens, sem tempo/utilização GPU. |
| `activation.jsonl` por sessão + `preview.stdout` | geração, PID, `start_ticks`, `timebase`, ordem monotônica | `workers.rs`: máximos individuais de footprint/residente/threads; deltas observados CPU, wakeups, leitura/escrita em pares. `visual_metrics.py` inicia contadores agregados em zero mesmo sem amostra; usar cobertura do replay para validar os campos. `session.stop.requested` → `session.readiness.withdrawn` delimita retirada. |
| `regime.json` na pasta da geração | `regime` explícito (`systemserver`, `hybrid`, `quickcore`); antigos não têm campo | Não inferir a partir do nome do caso, build atual ou presença de serviços. |
| `tasks/evidencias/043/*.jsonl` e `043/133/*.json`, `125/*.json`, `043/35ab/clicks.json` | lote/sessão fixados nos relatórios, gerações separadas | `graphics_profile` registra marcas host, spans do SystemServer, varredura PM e recursos; `counter_board.py` mantém 14 diagramas históricos com Binder (primeiras chaves observadas por oferta), ART e serviços (spans e pausas), cliques, repouso. Não atribuir esses valores ao lote corrente sem vínculo. |
| `tasks/evidencias/146/workers19.jsonl` | lote/caso/papel; seis sessões antigas | Replay histórico registrado. População amostrada mudou de dez para dezesseis processos no build 20. Não comparar os totais com populações incompatíveis. |
| CLI `run --bench` (`src/interfaces/cli/bench.rs`) | regime, versão/build, PID, pressão inicial e energia ao fim no texto; saída terminal de startup/shutdown e linhas de fases, máximos, memória | Preparação em C, dados comparativos D–G ainda pendentes. Memória física conjunta amostrada, instantânea em repouso, compartilhada estimada separada; `na` explícito. Nenhuma estimativa de comum/incremental a partir de máximos individuais. |
| `tasks/evidencias/130-lab/m05-guarded.jsonl` | modo, controle de reconstrução e relógio | Série histórica existente. `sources::performance` usa critério de modo, eventos e gaps, mas não possui identificação de pressão/população para declarar comparabilidade geral. |

Amostras locais: sete pastas M06 (última 48a4c3c7c3 com public/temporary, Counter/Input); sete M05; 47 AET-118; 33 AET-169 (incluindo lotes estáticos recentes); duas AET-170 com `regime.json` em subpasta de sessão e sem diário de executor. A rotação já retirou lotes 74e1313094 e 5bad193de5; os arquivos textuais em 147 e JSONL em 146 permanecem. As pastas avulsas sem journal não entram como lote aprovado.

## Contrato compartilhável com Memory

A unidade de leitura é uma observação com envelope `lote`, `caso`, `cenário` (instalado/temporário, fixture ou explicitamente informado), `geração`, `regime` opcional, `estado do lote`, `estado do caso`. Uma métrica tem nome estável, `valor: Option<u64/f64>` (nulo/ausente = indisponível; zero numérico = observado), unidade, origem, relógio/intervalo e população/amostras. Identidades de processo incluem PID e encarnação na origem; renderização pública usa papel validado. Guardar a referência relativa e constante do arquivo, nunca conteúdo arbitrário, argv, credenciais ou caminho pessoal. Um campo desconhecido fica ausente; registros inconsistentes perdem a atribuição; fonte histórica nunca substitui a corrente. Para futura comparação exigir ainda mesma fixture/build/coleta, regime (quando estratificando ou variável controlada), pressão, energia, definição, janela e população. Sem estrato comprovado, apresentar observações históricas separadas sem estimar ganho.

Para Memory, `footprint_bytes`, `resident_bytes`, `private_bytes`, `shared_bytes`, `virtual_bytes`, `compressed_bytes`, `graphics_bytes`, `threads`, `fds`, `faults`, `wakeups`, `cpu_ns`, `io_read_bytes`, `io_write_bytes` distinguem cobertura temporal e de processos. Picos por PID não são o pico simultâneo da árvore. Memória comum/incremental precisam das janelas pareadas de infraestrutura e consumidor. Memtrack e contabilidade dos donos (AET-146/157/165) terão geração própria. Zero exige coleta bem-sucedida; possível indisponibilidade de HAL/driver e ausência de coleta permanecem explícitas. Nenhuma API do runtime é chamada pelo leitor.

## Implementação delimitada

1. `tests/support/dashboard/src/lib.rs` / módulo novo `evidence` para reaproveitar leitores limitados e validação de geração; exposições por cenário selecionado. `workers.rs` conserva relatório antigo byte a byte. Métricas agregadas com evidência de cobertura, duração observada, fases e retirada, input/frames, GPU como recibos/conclusões, Binder/ART quando há marcas ou evidência vinculada; tempo exclusivo, utilização, memória por classe e custo incremental indisponíveis quando não registrados. Não varrer logs ART no painel. A fonte textual de bench permanece independente até haver envelope de lote e sessão verificável.
2. `counter.rs`, `sources.rs`, `state.rs`, `main.rs` e testes locais. Mostrar medidas por cenário em linhas próprias e detalhar origem/unidade/intervalo/população. Seleção reinicia dados correntes; histórico separado com indicação de comparabilidade não estabelecida (sem percentuais/ganhos de estratos mistos). Preservar formato de `sample()` e exemplos existentes. No modo textual, imprimir detalhe de desempenho; não renderizar caminhos pessoais. Preservar journal e CI originais.
3. S2, se autorizado no escopo específico: `tests/differential/counter_board.py`, template `tests/differential/counter_board.html` e o HTML gerado `docs/research/counter_execution_audit.html`. Acrescentar páginas de navegação dos fluxos atual/proposto com nós e referência por item; manter índices 1–14 e conteúdo de cada página inalterados. Distinguir leitura de código, medição, hipótese e decisão; ausência de PID/TID/relógio/revisão explícita. Preserve o gerador para não perder a extensão em regenerações. Sem execução do runtime.

## Matriz local após implementação integral

| Controle | Resultado esperado |
|---|---|
| Ausência de campo / zero real / campo negativo, textual ou inválido | traço / 0 / traço; sem conversão implícita |
| Apenas uma amostra ou par ausente | máximo individual válido apenas se medido; delta ausente |
| Mudança de geração, resumo de outro caso, PID reutilizado, stdout em ordem diferente | recusar associação, sem métrica atribuída |
| Lote aberto/interrompido, caso falho ou bloqueado, journal truncado | estado explícito, sem aprovação/medição confirmada |
| Versão histórica sem regime ou pressão, populações diferentes | histórico legível, sem ganho/comparação automaticamente calculados |
| Lote novo e troca de volta | seleção substitui observações, sem peso residual |
| Terminal compacto e textual | dados legíveis com origem, ausência e unidade; testes com backend de memória e saída capturada, sem GUI |
| Diagrama gerado, se autorizado | igualdade das 14 páginas anteriores, novos links e classificações |
| Replay antigo | JSONL dos exemplos preservado; saída original intacta |

Reversão pelos arquivos do leitor e de renderização; não modificar evidências originais, CI, manifestos ou runtime. Executar testes focados do pacote Dashboard/gerador em lote autorizado pelo agente principal, por `evidence-run`. Não competir com build principal (host 8 GB). Ainda não houve alteração em código, execução nem prova de aceitação.

## Resultado do recorte local

20/12, sobre Build 90 e árvore compartilhada após `d2f0e245` (alterações de outras frentes presentes). macOS ARM64; Rust do workspace. O módulo `evidence.rs` expõe `Observation`, `Metric` e `SCHEMA=1`; `value` é `Option<serde_json::Number>`. A associação exige lote fechado, caso aprovado, resumo da rota, nomes e ordem das sessões pelo stdout, PID da Activity quando declarado, e leitura limitada dos arquivos locais. Ações temporárias anteriores ficam no intervalo desde o primeiro preparo. Atribuição por worker retém o replay anterior para os relatórios e acrescenta observações opcionais de wired, pageins, faltas, chamadas Mach/Unix, mudanças de contexto e wakeups de interrupção. A aba Performance textual e TUI compartilham os mesmos registros. O histórico exibe observações com origem e sem cálculo de ganho entre populações. O recorte não muda versão/manifesto ou runtime.

| Prova | Resultado | Evidência local original (sob `~/.local/share/aether-context-tools/logs/`) |
|---|---|---|
| Testes do pacote, incluindo fixture em disco com mudanças de sessão/PID, campos ausentes e lote aberto, controles da UI | 16 biblioteca + 15 interface aprovados | `run-20261220-224118.VK65rYs5` |
| Build debug do dashboard | exit 0 | `run-20261220-224127.Ztj19uyy` |
| Gerador offline (proveniência, imagens e igualdade de geração) | 3/3 | `run-20261220-223934.0OjJdcua` |
| Igualdade dos objetos de páginas 1–14 com a versão anterior | 14/14; SHA-256 da representação JSON anterior 6f3d513d4355987ee346e22d758f6f527a9ae801d149c0a32e6e2df70f8cc28a | inspeção de conteúdo local, sem GUI |
| `target/debug/aether-dashboard --run 48a4c3c7c3 --tab Performance` | exit 0; quatro cenários vinculados (instalado, temporário, Counter fixture, Input fixture) | `run-20261220-224144.ZcA7Dyd5` |
| PTY 55×25, Performance compacta, saída e restauração de termios | exit 0 | `run-20261220-224206.e8uWIwde` |

A primeira tentativa de adicionar contadores adicionais falhou em tipo do iterador (E0271, `run-20261220-224057.JBABASXq`); corrigida e repetidos testes/build. O primeiro controle PTY bloqueou por não drenar a saída antes do wait (`run-20261220-224144.mWFiXOV7`); repetido drenando a saída, sem modificar a aplicação. Os relatórios originais permanecem intactos.

### Replay 48a4c3c7c3

| Cenário | Preparo → Metal (ms) | CPU observada (ms) | Retirada (ms) | Conclusões GPU |
|---|---:|---:|---:|---:|
| Counter instalado | 13686,028 | 14366,340 | 104,039 | indisponível |
| Counter temporário | 74939,681 | 12351,699 | 100,199 | indisponível |
| Counter fixture | 13474,095 | 14119,115 | 219,637 | 157 |
| Input fixture | 12666,844 | 13703,857 | 218,164 | 41 |

Regime, pressão e build do produtor não identificados pelos resumos arquivados; nenhum percentual comparativo. Memória compartilhada, tempo ART exclusivo, transações Binder, ocupação GPU e entrada por trecho permanecem indisponíveis no lote. Os diagramas históricos mantêm evidência de Binder e entrada por trecho nas sessões originais. O gerador acrescenta três páginas de fluxo atual e proposto, referências por nó e estados Leitura, Medição, Hipótese, Decisão e Proposta.

Pendências do aceite integral S3: fontes de escalabilidade/memória por classe da AET-146 e séries de regimes D–G; associação do `run --bench` ao executor quando houver envelope verificável; leitura de lotes fora dos seis cenários M06 suportados. S4: cobertos os controles locais acima; sem integração M00/D. Este recorte não implica encerramento da AET-147. A tarefa/quadro, diário de engenharia e versionamento ficam com a integração central conforme coordenação.

## Recorte independente de 21/12 · Counter Q dirigido

O lote AET-169 fixado `20261221-033356-290d2b539d/counter-q` traz `events.jsonl` com aprovação do executor e `receipt-summary.json` produzido pelo oráculo de conteúdo, curva de atrasos, dono, PID e retirada (`counter_reference.py::verify`). O stdout aponta a geração de evidência, depois arquivada no caso. Seu journal QuickCore só tem spawn/reap e coleta Core; não existem amostras de workers nem marcas de preparo M06. O leitor atual rejeita essa geração por exigir `session.prepare`, e o painel só enumera M06.

Plano S3/S4: acrescentar exclusivamente a rota Counter Q aprovada pelo executor AET-169. Reusar associação canônica pelo stdout e nome da geração, estado final e leitura limitada. Exigir componente AET-169, caso counter-q, argv instalado QuickCore previsto, exit 0, regime explícito, resumo com 40 cliques e 41 contagens verificadas, PID positivo idêntico em spawn e reap, ordem monotônica até coleta Core, sem PID do CLI como app. Reusar os campos de métricas ausentes para exibir indisponibilidade da cobertura M06. Acrescentar contagens com origem receipt-summary e vida do Activity no relógio host, sem estimar custos por subtrecho nem pressionar UI de host. Apenas painel do lote selecionado, sem introduzir a série Q no histórico M06 ou inferir comparabilidade D–G. O leitor confia na aprovação do runner de conteúdo, sem repetir o OCR.

Matriz: fixture com fonte completa, contagens e duração observada; troca de geração, PID, AET, argv/regime/exit e lote interrompido recusados; sem amostra CPU/memória/frames, campos ausentes; painel distingue Q e M06. Replay do lote fixado opcional via teste ignorado e caminho explícito de ambiente. Testes do dashboard (manifesto próprio) e Clippy, sem iniciar processos Android. Reversão remove o caso do seletor e o leitor específico. AET-146 e S3/S4 integrais permanecem abertos.

**Resultado local:** 32 testes aprovados (17 biblioteca, 15 binário), 1 replay ignorado por padrão, `022215.Nw5PQHoM`. Replay explícito do lote fixado `022233.ayku53B1` 1/1. Clippy all-targets `022233.D2oxz2Z3` exit0. Fixture recusa as trocas previstas e arquivo ausente. Painel mantém o seletor por suite, sem concatenação de séries.

## Recorte 21/12 · Replay de transporte Q (AET-145)

O produtor `counter_q_transport.py` verifica a coleta Q original aprovada e cria lote offline distinto com summary.json+frames.tsv. [Evidência](../145/counter-q-transporte.md) tem 559 linhas, 558 ack broker, 1 host-only após revoke, 3 handles e 31.104.000 bytes lógicos de alocação, sem medida de cópia, contador GPU separado ou VRAM. No painel atual a coleta Q informa cliques e vida do app, não conhece esse replay. Plano: rota selecionável `counter-q-transport` somente sob suite AET-169/componente AET-145 concluído. Associar o lote fonte pela identidade canônica de irmão na suite, reutilizar a observação Counter Q e verificar mesma geração e app PID; conferir cobertura TSV e contagens (broker + host-only = frames, alloc=handles, logical bytes coerentes) e conservar null. Exibir lote fonte e lote replay na descrição, nenhuma série temporal cruzada ou inferência de GPU/footprint. Fixture local de sumário válido/inconsistente e replay explícito real, testes/Clippy do dashboard. Reversão remove rota e origem opcional. Não alterar a prova gráfica e S3/S4 permanecem abertos.

**Resultado:** 33 testes locais (18 biblioteca, 15 binário), 2 replays ignorados por padrão, `030358.ZMIsWcTa`. Replay real AET-145 1/1 `030401.jBjnbJf3` e Clippy all-targets `030401.rq9Vwu8t` exit0. A ligação do lote fonte recusa PID/geração alheios; TSV de identidade e contagens/ack final conferidos. A descrição expõe replay e origem, campos copy/GPU indisponíveis. Sem série M06 agregada.

### Recorte coordenado AET-146 · FDs na amostra (21/12)

A [prova Darwin](../146/memoria-build90.md#recorte-c-independente-de-2112--semântica-de-descritores-darwin) distingue capacidade da tabela e entradas ocupadas. O recorte de coleta em C preserva as quatro linhas finais, adiciona `bench fds` opcional anterior (máximo entre amostras completas, no pico físico, repouso, amostras completas e total). Parser de regimes mantém o histórico como `null` e recusa valores sem cobertura ou inconsistentes. Gerações e lote seguem os vínculos existentes. Painel poderá consumir essas métricas do lote G verificado; não apresentar estimativa de máximo com amostra ausente sem a cobertura.

Parser de regimes e CLI bench verificados 7/7 e 5/5 (`032505.XGvZhfIt`, `032452.3axHJ1gi`), incluindo campos antigos ausentes, zero medido, cobertura parcial e rejeição de inconsistência/duplicata. Não houve lote G novo nem ingestão painel da série.

## Recorte 21/12 · Benchmark dirigido individual do build 92 (planejamento)

O lote fixado `20261221-022731-1429cf12cc` contém `priority-before` reprovado (build91, fatal) e `priority-after` aprovado (build92, PID18861). O lote todo encerrou exit1. `priority-after/stdout.log` possui quatro linhas de máquina completas, versão, pressão e energia, `argv.json`, `cli.pid`, `binary.sha256`, `version.stdout/exit` e sessão arquivada com geração, regime, journal e recibo Metal. O parser `tasks/evidencias/169/bench_regimes.py::parse` e `donos_g11.check_bench` já estabelecem a semântica. O painel não tem leitura específica de benchmark, e não pode usar o journal M06 para calcular tempos Q. O operador precisa ver amostra individual, estado de lote original, e ausência dos campos FD/compressor históricos.

Plano S3/S4: reproduzir somente o caso aprovado do par em novo lote de replay AET-147 sob o diretório de AET-169. Reutilizar parser e verificador originais Python, `batch.fatal` sobre a sessão arquivada, conferir origem canônica, eventos aprovados e encerramento exit1, case exit0, argv, PID/geração, versão/build/hash, `preview` com primeiro recibo, repouso, close e revoke. Exportar JSON com os valores do parser, condições e referência ao lote/caso/geração; preservar entrada original e código de saída do lote fonte. Fixar replay como insumo. Reader Rust ligado à origem, conferir evento final, caso, sessão, PID, metadata/condições e quatro registros de máquina por representação derivada do JSON; campos FD/host históricos necessariamente nulos. Sem aceitar resumo autônomo, sem reimplementar parser/bateria G. Renderizar n=1, namespaces de escopo (árvore ou host), pressão inicial e energia final, startup e fases, shutdown, pico/repouso, counts, shared estimada, FD/host indisponíveis. Nenhuma série comparativa ou inferência causal. Controles: replay fiel da fonte, alteração de sample/versão/PID/geração, origem reprovada/incompleta, métrica ausente versus zero, dados a mais, campo host fabricado, manter visual cases antigos. Testes locais dashboard e Clippy, saída textual do lote novo. Reversão remove a rota de replay sem modificar relatórios ou logs existentes.

**Resultado:** replay do oráculo Python 1/1 `042338.9fEL0tMX`, lote fixado `20261221-072339-078f47bb29`, origem `20261221-022731-1429cf12cc` exit1, case priority-after exit0 aprovado, geração activity-556cc878a764c64a364cc36366bf9ca5, app 18861/CLI18854. Revalidação de owner/attach e fatal aprovada. Dashboard check `042609.RrPiPnvq`, 20 biblioteca + 15 interface `042658.MKSW7uVr`, replay real 1/1 `042701.IuxI3al1`, Clippy `042701.Fl6zmh6R`, build debug `042702.sVeDfDl1`, todos exit0. CLI textual `042712.cLe50nTP` exibiu 43 métricas, build92, pressão inicial Normal e energia final lowpowermode=0, 2.387,091 ms startup, 50,302 ms shutdown, pico 303.585.208 B, estimativa compartilhada 44.646.400 B, FD/host como travessão. O lote fonte reprovado permanece explicitamente exit1 e a amostra individual não entra nas séries. Replays M06 `042726.CWYSdvhX`/`042726.xouzpx5H` têm corpo byte-idêntico; apenas cabeçalho difere por versões dos leitores (build90 vs 95). S3/S4 permanecem abertos para série G, dados reais FD/host e demais classes.
