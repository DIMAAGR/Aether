# AET-250 · Pilotos de entrada e composição

Escopo e grafo em [revisao_display_inputs.md](revisao_display_inputs.md). Em 3cd33622, 138 funções de produção nos cinco arquivos. Ensaios propostos com cópia dos métodos reais e dublês sintéticos em diretórios privados. Não exercitam GPU, latência de sessão ou software convidado.

| Caso | Seletor | Oráculo e custo esperado |
|---|---|---|
| DI1 | test_scaled | Amostra bilinear com bordas, stride e crop, duas leituras mesmo quando a posição coincide. Uma linha de saída e até duas de entrada alocadas por pintura, independentemente da altura |
| DI2 | test_direct | Preenchimento de cor e cópia exata opaca sem vetor intermediário. Controle de faixa e de alpha menor que um |
| DI3 | test_picture | Retângulo centrado com colunas externas acesas e padding. Ler apenas a largura do crop por linha, conservar o resultado para imagem escura e ausência |
| DI4 | test_text | Reader real com nulo, vazio, Unicode, NUL interno, tamanho inválido, terminador e UTF-8 inválidos. Rejeição sem alocação e consumo de bytes inalterado |
| DI5 | test_switch | Tabela de estados de oferta, preview, fila, transição, painel e diálogo. Mesmo resultado, no máximo uma busca da fila, consulta à cena apenas com transição elegível e possível retirada de modal |

A reversão é local a cada método. DI1 e DI2 compartilham paint, portanto os dois controles devem ser repetidos após qualquer alteração nessa rotina. A prova de DI5 não substitui validação posterior de credenciais e foco por WindowSessions.

## Exercício isolado de 29/12/2026

macOS 27.0 Apple Silicon, Python 3.11.6 e rustc 1.100.1, edição 2024. Rodar cada seletor uma vez em série, substituindo apenas o sufixo em `~/.local/share/aether-context-tools/bin/evidence-run /bin/sh -ec 'umask 022; exec nice -n 15 python3 -B -m unittest -v tests.reconstrucao.display_inputs.DisplayInputs.test_scaled'`. Os IDs completam o diretório local `~/.local/share/aether-context-tools/logs/run-20261229-`. Cada Red comportamental saiu 1, cada Green e Refactor passou um caso e saiu 0.

| ID | Red | Green | Refactor | Medida na fixture |
|---|---|---|---|---|
| DI1 | 012240.SnSrvDRQ | 012319.35YfqtyZ | 012340.6i4M4V8H | 17 → no máximo 3 alocações novas, 16 leituras preservadas em 8 linhas |
| DI2 | 012240.SxD3dli5 | 012321.3gZuUpYP | 012342.3ZeZWsKl | (1,1) → (0,0) alocações, quatro palavras lidas, cor parcial ainda mesclada |
| DI3 | 012241.mU7Coq2L e 012252.KhvcvAtA | 012321.gdbvAy2c | 012342.1BHoCrqt | 16 → 8 palavras, mesma área central, rejeição de recorte fora da imagem antes de alocar |
| DI4 | 012253.OUYMGM9Z | 012322.czoRDP0C | 012343.cIPVpsdT | Máximo 1 → 0 alocações na recusa, mesmos offsets |
| DI5 | 012242.V0beNhd4 | 012322.UwOZnM4p | 012343.LioT6cpu | 1.021 → 0 combinações acima do orçamento, decisões idênticas nas 2.048 |

Em DI3 a primeira execução chegou ao custo excessivo. Antecipar os controles de erro na prova revelou também panic em crop sintético negativo. O fluxo normal de Layer::item limita as coordenadas à imagem. A defesa local antes do mapeamento confirma os extremos e stride, preserva Elsewhere para área vazia e calcula o deslocamento em usize. No alvo de 64 bits o produto e a soma de coordenadas positivas de i32 cabem sem overflow. O piloto usa imagens sintéticas em memória e não fabrica um mapeamento real gigante. Em DI4, 012241.vt4seXzc falhou na montagem por TYPE_FD ausente. A constante sem uso nesse caminho foi suprida no dublê antes do Red válido.

Green manteve duas leituras por linha filtrada, transferiu a área de trabalho para a duração de paint e restringiu picture às colunas necessárias. O Refactor retirou do laço a decisão entre preencher e mesclar a cor, esclareceu a duração das leituras e explicitou o contrato de can_switch e do texto com NUL interno. O contador de alocação não mede crescimento via realloc. A tabela de DI5 usa predicados simulados e inclui estados inalcançáveis para separar as condições lógicas. Não há medição de tempo de quadro.

RTK para estado e recursos. Context Mode para busca por fonte e processamento das evidências. Comparação com 3cd33622 confirmou os sufixos de testes e os testes intercalados de SurfaceFlinger, além da identidade integral de display.rs e input_dispatcher.rs. Verificação de espaços sem erros. Sem Cargo ou execução de legado.
