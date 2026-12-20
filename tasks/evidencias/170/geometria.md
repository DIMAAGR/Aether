# AET-170 · Geometria no laboratório, 19/12/2026

Etapa C sobre `dba0317a`, macOS 27.0 (26A428) ARM64, Swift 6.4, Python 3.11.6, Rust 1.100.1. Sem boot Android, coleta de tela ou entrega de binário. Os resultados abaixo são locais.

## Fluxos e controles

- `activity preview` chama `activity::preview` com `hold=None`. A sessão do laboratório seleciona `live.swift` e `surface.swift`. O SF envia um fd somente leitura e o PID. O broker autoriza o segmento, copia apenas os bytes RGBX com stride alinhado a quatro pixels e fecha stdin após a cópia. O leitor exige a quantidade exata. O log precisa confirmar as dimensões e a revogação. Não há canal de eventos, recibo do Metal nem passagem por `frame_reader.h`. Preservado o protocolo do SF.
- O teste do broker confirmou as 14 geometrias distintas em segmentos de 16 KiB, incluindo 1080×2400, 1200×2667 e 1271×2824 com stride 1272. Tamanhos inválidos, arquivo comum e PID incorreto permanecem recusados.
- `activity run` usa o canal interativo. Os unitários confirmaram que as janelas de 300×480, 480×480, 720×450 e 252×560 pontos pedem alturas 1730, 1080, 680 e 2400 na largura 1080 e 1920, 1200, 750 e 2667 na largura 1200. O controle fora da tela preserva as 30 transições históricas, inclusive a detecção de margens vazias. O roteiro Layout avança pelo recibo. A pose do painel já chega em pixels do Canvas.
- A comparação por região exige uma única geometria de janela e o PNG correspondente. A grade de 1080×2400, os limites de tinta, os erros RGB e os limites de posição permanecem. A máscara secundária de OCR do Input conserva o requisito de retângulo cheio. O Counter usa as faixas do leitor offline, 1080×129 em y=1066 ou 1200×144 em y=1184, e recusa troca no meio da sequência.

## Reprodução e saídas

Os IDs abaixo identificam diretórios locais em `~/.local/share/aether-context-tools/logs/run-20261219-<id>`, com argv, stdout, stderr e exit. O subprocesso de `evidence-run` restaurou a umask 022 do chamador. Os comandos Swift usam `xcrun swiftc -warnings-as-errors`, as fixtures de `tests/fixtures/graphics-buffer` e o backend de `src/platforms/macos`.

| Verificação | Resultado | ID |
| --- | --- | --- |
| Tipos de surface + live e android_window + drawable_evidence com AETHER_DRAWABLE_EVIDENCE e frame_reader.h | exit 0 | 215226.fiBjKsvK, 215228.VEt2CmQV |
| Compilação AETHER_WINDOW_CHECKS conforme v6-metal-build, execução simples e com `--resize` | exit 0 | 215229.jF1OKR6T, 215231.4yEslgW0, 215526.mxo9ym1R |
| Tipos de compare_regions, counter_clicks offline e read_drawable | exit 0 | 215413.3tOIrFx0, 215415.4yU2vByi, 215525.3XnUzZMm |
| `python3 tests/differential/<nome>_test.py` para visual_identity, visual_layout, visual_ownership, visual_replay e counter_clicks | 15 + 4 + 4 + 2 + 7 aprovados | 215521.b1oV5cuT, 215525.hbmTbXzO, 215525.4P3izdsM, 215525.XAWovJu2, 215416.pUZ0SQFD |
| `CARGO_INCREMENTAL=0 cargo test --release --features keystore --lib` | 567 aprovados, 5 ignorados | 215253.Yp8zvF1P |
| `CARGO_INCREMENTAL=0 cargo clippy --release --all-targets` com `-- -D warnings`, padrão, keystore e counter-audit | exit 0 nas três configurações | 215239.RbQlMF4a, 215240.iZGe6SoK, 215416.uOj9rimG |
| `cargo fmt --check` | exit 1, desvios preexistentes em nove arquivos Rust, nenhum alterado neste recorte | 215237.pINeSA6K |

Na etapa D, conferir a leitura completa e a revogação do preview, a sequência de Layout, os pixels externos ao painel de Input, o OCR e os cliques do Counter com e sem override. O leitor interativo continua limitado a 1200×2667. O reconhecimento de 14 tamanhos no broker não demonstra apresentação interativa em 14 escalas. Não houve prova diferencial nem aceite.

## Parametrização do display

A revisão de `b9f4fc45` restaurou os parâmetros `width` e `height` de `snapshot_geometry`, com o perfil padrão de 1080×2400. O teste usa também 720×1280 nas escalas 1 e 0,5 e recusa a ambiguidade de 20×30 em um único segmento. `visual_identity_test.py` passou 16/16 (220155.t4ShDQHI). As duas faixas calibradas do Counter pertencem exclusivamente à fixture de auditoria e ao leitor offline. Esse teste não amplia o perfil interativo.

## Perfil lógico comum

20/12/2026 · [G12.4s](../169/vinculo-g12.md). O padrão de largura, altura e densidade lógica está em [display.profile](../../../src/core/app/display.profile). O broker usa o valor compilado e o adaptador do checkout lê o mesmo arquivo ao usar entrada interativa ou a geometria padrão de preview. Recompilar ao mudar o produto. O oráculo de visual_frames e as referências Swift continuam independentes. Sem ampliação do limite de resize. visual_identity_test.py 17/17 em 051553.o2w6t2eI. A verificação com os dois caminhos reais continua em D.

## Counter · G12.4ac

20/12/2026 · macOS ARM64, Android 15 r1. Inspeção offline sobre fc861363. O controle de geometria de visual_regions.py cruza uma alocação RGBX compatível, tamanho do buffer, stride, escala de backing e primeiro recibo válido de app. Não correlaciona o identificador individual do buffer nem decide conteúdo ou ciclo de vida. Em evidence-run 115238.5H3zZ65p passaram cinco unitários de visual_layout_test.py, inclusive descarte, tamanho inconsistente e revogação ausente. Em 115238.rEOEVSqG, python3 -B tests/differential/visual_regions.py --geometry-only nos diretórios de sessão abaixo saiu zero.

| Sessão | Dimensões e stride | Bytes RGBX | Revogação |
| --- | --- | ---: | --- |
| 20261219-160644-capture-g9 / capture-00 / activity-cb8f031a33e8025a86e27e4b711b3e92 | 1200×2667, 1200 | 12801600 | sim |
| 20261219-215927-discover-g10 / counter-00 / activity-a1f2241884fc1237025dc6375a1ab099 | 1080×2400, 1080 | 10368000 | sim |
| QuickCore activity-09ef4f6806e0b5f2cb639e080c1d937c | 1080×2400, 1080 | 10368000 | não |
| QuickCore activity-40a4a27fbd99da22c98784b4b0d3c571 | 1080×2400, 1080 | 10368000 | não |

Nos quatro registros, backing 1, primeiro recibo do quadro 1, zero pedidos e recibos de resize. A diferença de resolução coincide com a mudança de compatibilidade entre G9 e G10. A referência posterior e os casos QuickCore têm a mesma geometria. Nos registros do SystemServer, managed.stderr mostra font_fallback.xml e fonts.xml, o worker mostra fonts.xml. Em QuickCore o worker lê ambos, coerente com o mapa nulo de [G12.4ab](../169/vinculo-g12.md). Isso não demonstra diferença na rasterização. Não alterar escala, antialiasing ou fallback por essa hipótese. Os dois QuickCore têm a exceção do ponteiro de [G10.3o](../169/operacoes-g10.md).

Em D comparar drawable inicial, regiões de texto e botão, escala de backing e área efetiva da janela sobre o mesmo monitor. Executar controles independentes de resize sem toque e toque sem resize, seguidos do controle combinado. Conferir o contador, foco, cancelamento, pedido ao produtor, novo recibo e retirada. Preservar as referências de 0,9 e 1,0 no laboratório.
