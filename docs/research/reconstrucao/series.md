# Séries históricas e limites para o profiler

Fase 1 da [AET-241](../../../tasks/241-reconstrucao-core.md), revisão 1ccb58cc. [Inventário dos 647 JSONL](series.tsv). Leitura estruturada integral dos dados, distinta da revisão manual de código. As medições pertencem aos estudos de origem. Nenhuma sessão foi reexecutada ou reclassificada.

## Método e qualidade

* Conferir caminhos e hashes contra base.tsv. Ler todos os objetos, percorrer recursivamente os valores, detectar chaves duplicadas, números não finitos e discrepâncias de ordem onde há os dois extremos. São 6.212.955 bytes, 23.362 objetos e 350.682 valores escalares, incluindo nulos. Nenhum erro de sintaxe, chave repetida no mesmo objeto ou número não finito. Há 127 conjuntos distintos de chaves no nível superior e 491 nomes de campo naquele nível. Em 114 arquivos há mais de uma forma de registro. Uma forma descreve chaves, sem assegurar equivalência de tipos, semântica ou unidades.
* Cada arquivo tem hash próprio. Ordenando as chaves de cada objeto com json.dumps(sort_keys=True) e comparando SHA-256, há 23.238 conteúdos distintos. Em 64 grupos aparecem objetos iguais em arquivos diferentes, abrangendo 188 ocorrências. Podem ser fatos comuns, listas de posições de fonte ou estados repetidos. Manter a proveniência de cada arquivo. Não deduplicar um evento pelo conteúdo, nem considerar cada impressão uma observação independente.
* No TSV, dono e consumidor indicam a tarefa associada pela pasta ou prefixo numérico. Dependências mostram até cinco campos dominantes. Coesão informa volume e número de formas. Acoplamento mostra os valores escalares. Duplicação informa as ocorrências locais com par em outro arquivo. O campo de reutilização propõe o controle do recorte. P1 assinala resultados que exigem exame, inclusive controles negativos. P2 não significa aprovação. O último campo contém contagens ou intervalos, inclusive nomes de campos sem unidade assegurada. O agrupamento abaixo conserva os dois recortes da AET-130.

| Tarefa | Escopo | Arquivos | Objetos | Ocorrências também em outro arquivo |
|---|---|---:|---:|---:|
| [023](../../../tasks/023-dex-interpretado.md) | ART interpretado e GC | 1 | 90 | 0 |
| [030](../../../tasks/030-inicializacao-sessao.md) | ativação e coleta | 29 | 4477 | 0 |
| [043](../../../tasks/043-bench-sessao.md) | custos de sessão | 14 | 197 | 12 |
| [070](../../../tasks/070-compatibilidade-apps-reais.md) | comparação de aplicativos | 1 | 40 | 0 |
| [118](../../../tasks/118-android-native-stabilization.md) | estabilização nativa | 20 | 156 | 0 |
| [125](../../../tasks/125-qgk-servicos-sob-demanda.md) | consumidores do boot | 29 | 4389 | 15 |
| [130](../../../tasks/130-consolidacao-qgk.md) | QuickCore e perfis | 38 | 431 | 0 |
| [134](../../../tasks/134-prontidao.md) | prontidão | 9 | 59 | 20 |
| [135](../../../tasks/135-cliente.md) | cliente de lançamento | 15 | 83 | 1 |
| [138](../../../tasks/138-wal.md) | WAL e integridade | 5 | 56 | 0 |
| [139](../../../tasks/139-chaves.md) | custódia e recuperação | 4 | 21 | 2 |
| [140](../../../tasks/140-servicos.md) | serviços e preparação | 3 | 16 | 0 |
| [141](../../../tasks/141-reuso.md) | reuso e leituras | 254 | 6269 | 20 |
| [142](../../../tasks/142-janelas.md) | janelas | 11 | 227 | 45 |
| [143](../../../tasks/143-quadros.md) | cadeia de quadros | 1 | 9 | 0 |
| [144](../../../tasks/144-compartilhamento.md) | compartilhamento | 1 | 368 | 0 |
| [145](../../../tasks/145-transporte.md) | transporte e apresentação | 3 | 24 | 0 |
| [146](../../../tasks/146-escala.md) | escala | 2 | 103 | 3 |
| [148](../../../tasks/148-sessao-rust.md) | sessão em Rust | 174 | 5575 | 50 |
| [150](../../../tasks/150-camada-linux.md) | camada Linux | 1 | 38 | 0 |
| [151](../../../tasks/151-leitura-antecipada-classpath.md) | leitura antecipada | 2 | 40 | 0 |
| [156](../../../tasks/156-binder-jni-canonico.md) | proprietário JNI | 5 | 114 | 20 |
| [161](../../../tasks/161-aether-studio.md) | Studio | 2 | 74 | 0 |
| [168](../../../tasks/168-auditoria-servicos-system-server.md) | threads do SystemServer | 1 | 5 | 0 |
| [212](../../../tasks/212-zephyr-memoria-zero-copy.md) | memória gráfica | 5 | 112 | 0 |
| [213](../../../tasks/213-zephyr-compositor.md) | composição Zephyr | 1 | 12 | 0 |
| [214](../../../tasks/214-zephyr-frame-scheduler.md) | ritmo e atraso | 13 | 140 | 0 |
| [220](../../../tasks/220-graphics-lab.md) | laboratório gráfico | 3 | 237 | 0 |

## Casos que uma métrica agregada perderia

* Na [AET-030](../../../tasks/evidencias/030-primeiro-processo.md), os dois valores -11 são o mesmo processo em e55ddd43 antes da limpeza e depois da coleta. Há registro de falha EGL e sinal 11. Os quatro valores 3 abrangem dois pares de arquivo e PID. Para todos os códigos de retorno, parear por geração e evento, sem transformar o sucesso do supervisor em sucesso da aplicação. Uma tentativa pode conter vários processos.
* Em [rolagem da AET-214](../../../tasks/evidencias/214/rolagem-193.jsonl), há oito registros, quatro por motor. Sete têm rc 0. O Zephyr de run-20261226-080912.NkEgMmwo tem rc 3 e 53 intervalos. A [tabela da época](../../../tasks/evidencias/214/README.md) informa três rodadas de rolagem, uma seleção menor. Não deduzir pelos números quais pares foram aceitos nem a causa do erro. Preservar cada tentativa e exigir motivo da exclusão e pareamento explícito na análise futura.
* Na AET-220, os totais dos três resumos conferem com os estados por cena. São 216 pass, 16 fail e dois unsupported. O lote scale tem 132 pass. Smoke e cold têm, cada um, 42 pass, oito fail e um unsupported. Esses rótulos do laboratório não são taxas de compatibilidade. Nos demais formatos o campo status também comporta PENDING, RUNNING, códigos e resultados finais.
* A [recontagem de oferta e uso](consumidores.md) distingue 2.052 ofertas sem primeiro despacho de 299 com operação. No conjunto com relógio monotônico e fim de amostra, não há final menor que início. O mesmo vale para spawn_ns e reap_ns presentes no mesmo registro. Essas verificações não ordenam automaticamente relógios de Android e macOS.

## Trabalho recorrente na preparação

Nas 127 capturas da AET-141 e 105 da AET-148 que trazem o estágio apex em hashes, cada observação informa **172.830.936 bytes e 2.760 leituras**. Os IDs de sessão são distintos dentro de cada série. Os rótulos de estágio não demonstram que todos os bytes eram dispensáveis ou fisicamente lidos do disco nessa quantidade. Separar dados autenticados, memória mapeada, leituras lógicas, falhas de página e I/O do host. Confrontar com a [mudança histórica de projeção](../../../tasks/141-reuso.md) antes de aplicar as conclusões ao código atual.

| Tarefa | Fase | n | Mediana da etapa em ms | P95 em ms |
|---|---|---:|---:|---:|
| 141 | install | 9 | 228,148 | 569,154 |
| 141 | setup | 27 | 200,068 | 520,190 |
| 141 | launch | 91 | 236,024 | 571,408 |
| 148 | install | 15 | 217,897 | 254,451 |
| 148 | setup | 45 | 203,002 | 272,542 |
| 148 | launch | 45 | 216,457 | 266,296 |

Cálculo descritivo sobre wall_ns, P95 pelo elemento de ordem teto de 0,95 × n. Com 9 e 15 valores é o máximo. A AET-141 inclui 343 amostras com build_cpu_pct positivo entre 5.007 e a AET-148 inclui 1.501 entre 4.072. Essas amostras de carga não equivalem a sessões. Não há comparação causal entre versões ou calibração de meta. Em 138 combinações de tarefa, sessão, grupo e total de bytes, papéis distintos declaram o mesmo total. Para provar duplicação de trabalho, medir por identidade de objeto e versão, consumidor, política e operação. Não tratar tamanho igual como identidade.

## Correspondência com o mecanismo atual

Em src/platforms/macos/stages.rs:33–96 o registro v1 escreve pid, id, parent, stage, start_ns, wall_ns, cpu_ns e bytes. Nenhum dos 23.362 registros históricos analisados aqui contém parent, trace_id, span_id, tid ou exclusive_ns no nível superior. Há 16 campos tid aninhados. Não atribuir essa ausência ao formato v1. São acervos diferentes. Os eventos em JSONL históricos não permitem reconstruir, sem outras fontes, a árvore completa de chamadas.

| Questão para a reconstrução | Evidência que o contrato precisa distinguir |
|---|---|
| O pai é local ou uma dependência em outro processo? | Na mesma thread, identificar sessão, geração do processo, thread e escopo. Usar relações causais explícitas para Binder, fila e tarefas concorrentes. [Perfetto Track Events](https://perfetto.dev/docs/instrumentation/track-events) separa trilhas paralelas. [OpenTelemetry](https://opentelemetry.io/docs/specs/otel/trace/api/) distingue pai e vínculos |
| Quanto tempo pertence à função? | Em uma trilha síncrona completa, subtrair a união dos intervalos dos filhos diretos contidos no pai. Um pai de 10 ms com filhos de 2 a 6 e de 5 a 8 teria 4 ms descobertos. A sobreposição de irmãos de pilha é uma inconsistência a sinalizar. Trabalho paralelo em outra thread não deve ser subtraído dessa pilha. Medir espera separadamente. Marcar tempo próprio inconclusivo se faltam eventos |
| Os relógios podem ser comparados? | Guardar unidade, domínio e origem. [Clock synchronization](https://perfetto.dev/docs/concepts/clock-sync) documenta o uso de amostras comuns. Uma gravação Android de referência não compartilha por definição a origem do Mac |
| O que ocorreu após saturação? | O limite de 4.096 registros e o descarte de erro de escrita em stages.rs não deixam um contador de perdas no registro. Com filhos emitidos antes do pai, é possível conservar o filho sem pai. Observar recusas, sequência, lacunas, último flush, encerramento anormal e contagem por produtor. Considerar picos por thread ao dimensionar [buffers](https://perfetto.dev/docs/concepts/buffers) |

São critérios candidatos. Não há decisão de adotar um SDK externo. Preservar nomes estáticos, não exportar payloads de aplicativos e medir a coleta desligada sem iniciar escritor ou coletor. Ver [análise anterior de timed e CLI](performance.md).

## Reprodução da leitura

Diretório privado identificado no [inventário](README.md), comandos executados da raiz com Python 3 e evidence-run. records.py e schemas.py em run-20261228-132142.RUdusJsa e run-20261228-132200.ZAd4Z2zx. aggregate.py em run-20261228-132312.Sf1HSvra. quality.py em run-20261228-132416.JGKRAhn2. phase.py em run-20261228-132556.qaTnnfz6. jsonl_summary.py usa o resumo de quality.py e reprocessa os eventos em run-20261228-132527.bzz387Fe. Os scripts de inspeção não alteram o produtor nem executam o verificador legado. Dados brutos, incluindo identificadores, ficaram nas fontes originais. O índice novo traz contagens e campos selecionados.
