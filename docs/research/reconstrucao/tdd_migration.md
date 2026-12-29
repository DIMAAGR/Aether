# AET-253 · Reconciliação física do plano

Em 1100ef62 a leitura de [migracao.tsv](indices/migracao.tsv) e [novos.tsv](indices/novos.tsv) dava um mapa proposto, sem comparar sistematicamente cada origem, o conteúdo versionado e os alvos ausentes. Uma lista de arquivos existentes pode esconder uma origem duplicada ou uma fachada prevista mas sem os demais destinos. O verificador histórico protege o legado e tem outro contrato. Não alterar sua referência.

## Plano antes do Red

Três testes novos e exatos em `tools.architecture.test_migration.MigrationTests`, em memória. A ferramenta recebe as três tabelas e os caminhos do índice em uma leitura Git. A saída mostra contagens por decisão, lacunas por coordenador e adições sem correspondência. Registrar motivos e provas de cada redistribuição em revisão separada, como exige o [plano](plano.md). Não materializar fachadas só para satisfazer a lista.

- R253-M1, `test_origins`. Uma linha por origem congelada, sem duplicata, ausência ou adição indevida. Recusar proprietário, controle ou responsabilidade vazios e lista com destino repetido. Duas origens distintas podem compartilhar destino.
- R253-M2, `test_coverage`. Distinguir atendimento físico, destino parcial, ausente, origem e destino coexistindo quando a proposta não conservou a origem. Adição proposta é separada das origens. Registrar o restante do índice sem inferir aceite nem exclusão por caminho.
- R253-M3, `test_paths`. Rejeitar travessia, alias lexical, item vazio, conflito de adição com destino mapeado, entrada não regular no índice e caminhos não resolvidos de merge. Não abrir arquivos indicados pelas tabelas. Um link no lugar de destino não comprova presença.

Sem novo runtime ou opção de Settings. Reversão isolada da ferramenta. A conferência preserva os relatórios físicos anteriores e exige nova execução após mover consumidores.
R253-M4 acrescenta saída auditável com código 1 se algum item exigir decisão e 2 para entrada inválida. R253-M5 separa os documentos e os testes incluídos durante a campanha segundo [escopo do plano](plano.md). Uma extensão de produto, mesmo colocada junto dos documentos, não é uma justificativa. Para novos arquivos de implementação exigir linha nominal com tarefa e responsabilidade. O suplemento não pode renomear, tomar para si ou esconder uma origem, uma adição prevista ou a ausência de seu próprio destino.
## Provas focais e reconciliação em 29/12/2026

macOS 27.0, Python 3.11.6, rustc 1.100.1. Recibos `run-20261229-`. Exemplo `python3 -B -m unittest tools.architecture.test_migration.MigrationTests.test_origins`. O Red dos três primeiros casos confirmou a ausência do módulo. Os casos 4 e 5 apontaram a ausência de report e do quarto argumento do plano. A primeira tentativa de registrar os IDs procurou o arquivo em tests/reconstrucao e não escreveu alteração. O registro foi conferido por AST no caminho real.

| ID | Red | Green | Refactor inicial | Refactor com suplemento |
|---|---|---|---|---|
| M1 | 024019.pjiSa1u9 | 024044.c22H89TS | 024150.VXTPmXjk | 024337.u63w8YoK |
| M2 | 024019.bzuXHlDB | 024044.TTspSUGb | 024150.VlqJ7WsM | 024338.b6eF4gP3 |
| M3 | 024019.UstEPYhg | 024044.2lxyIWuv | 024150.ggQ9p4aj | 024338.JVjvGzbb |
| M4 | 024057.xnBaIoRh | 024111.ZMW9hnl1 | 024150.FRGIVHKs | 024338.WL28oyia |
| M5 | 024307.9RxduqJM | 024327.Dm660wIW | — | 024338.7yaXlF9q |

`python3 -B tools/architecture/migration.py`. O primeiro recibo 024150.srLX7Om3 identificou 909 adições ao escopo projetado. Com [suplemento](indices/suplemento.tsv), 024450.gRMqIJOK saiu com **1, migração incompleta**. Resultado da conferência no índice antes de acrescentar estes resultados. As 3642 origens constam uma vez. Não houve arquivo adicional sem classificação. Foram conferidas 49 adições nominais, inclusive os dois módulos da ferramenta, e separadas 621 peças documentais, 235 de testes e 16 tarefas de campanha pelo escopo previamente definido. O filtro só atua após conferir os caminhos declarados. Os testes novos ainda precisam ser auditados por ID.

| Decisão | Todos os destinos | Algum destino ausente | Nenhum destino |
|---|---:|---:|---:|
| Preservar | 2276 | 0 | 0 |
| Legado | 1086 | 0 | 0 |
| Revisar no local | 150 | 0 | 0 |
| Redistribuir | 12 | 22 | 96 |
| Novos sem origem | 14 | 0 | 19 |

Os 4007 destinos distintos do plano original continuam identificáveis. Entre as 19 ausências novas estão 15 caminhos propostos para testes, o workflow, limited_file, diagnostic_event e protection_display. Os pilotos reais têm organização própria. O endereço proposto só pode ser substituído por justificativa de contrato e consumidor, com prova. A presença de arquivos não demonstra ligação, alcance dos testes, vida de recursos ou equivalência. Ver também [Android](prontidao_android.md) e [perfil](prontidao_perfil.md).

## Revisão do índice após os cortes nesta onda

[Atualização](tdd_update_identity.md), [controle de sessão](tdd_session_close.md) e [roteamento desligado](tdd_stages_off.md). 6775 decisões em src (1146 alteradas, 5629 preservadas) mais as 792 das [interfaces](metodos_50dad60e.md), sem alteração das interfaces desde aquela coleta. Total 7567 no índice, com 11 exclusivas do checkout no complemento. Código de saída zero para --calls 024450.bmg5dMUK e 024502.qlWcPZQT, revisões 024526.POkbiOr8 e 024527.15CanYAc, argumentos de macro 024455.0MBmW9kG e integridade da referência 024459.hc4XGbzK. Compilações offline -j1 com keystore,telemetry,rust-window,alloc-profile 024426.XaOfjz7m, sem padrão 024430.Z1NJIVP8 e --lib --tests 024432.BUASRNdR passaram com avisos. Fase 3 aberta.
