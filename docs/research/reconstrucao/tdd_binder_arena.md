# AET-241 · Receptor e política Binder

[Análise](revisao_binder_arena.md) em 630ab7bb. Pilotos Rust 2024 em diretórios privados, sem boot. A decisão da política é simulada pelo outro lado de um par Unix, não executar ações de domínio. Cada pedido continua chegando ao avaliador. Sem tocar no material dos usuários.

| Caso | Controle antes da edição |
| --- | --- |
| BA1 | Medir alocação do emissor. Conferir bytes e quantidade para consultas consecutivas, incluindo decisões opostas, papel recusado antes do transporte, curto-circuito, vetor de 24 bytes, limite 1023, rejeição de 1024 e fechamento após resposta inválida. |
| BA2 | Instrumentar iterações dos dois mapas do receptor ao reservar e publicar. Exigir trabalho linear no número de reservas e entregas em curso. Conservar ordem de vagas, reservas alheias, mapeamento, erro por fragmentação e por página ausente. |
| BA3 | Arquivo real. Conferir cópia, zeros, liberação exata, erro sem perda de posse, truncamento e vizinho intacto. Eliminar alocação temporária de cópia em página completa e na limpeza de lacuna de uma página. |
| BA4 | Observar visitas aos loopers. Um percurso no pedido elegível, sem pedido duplicado. Entrada, espera, cancelamento, limite de registrados, saída e encerramento da thread. |

Reverter o método afetado se falhar a ordem de decisão ou mudarem bytes, contagens de autorização e condições de recusa. Não converter contagens de operações em latência ou extrapolar resultados locais para Binder no Android.
## Resultado focal de 29/12/2026

macOS 27 arm64, rustc 1.100.1. Usar `python3 -B -m unittest tests.reconstrucao.binder_arena.BinderArena.test_frames` com um método por vez. Prefixo run-20261229-. Red saiu com 1, demais com zero.

| Caso | Método | Red | Green | Refactor |
| --- | --- | --- | --- | --- |
| BA1 | test_frames | 004259.h5O2ekur | 004351.YGiLK84j | 004431.VOHPoUAw |
| BA2 | test_ranges | 004302.mWwqBmTK | 004353.GLstSLH2 | 004432.79UNhvom |
| BA3 | test_pages | 004302.hYG671rC | 004353.ZuUbtOOR | 004433.1wf92kYr |
| BA4 | test_loopers | 004303.tGzeTgNS | 004354.MSQsaR2S | 004433.TwxqIGIk |

- BA1. 13 → 0 alocações iniciais no trecho de sete consultas efetivas. Formatar em área local do tamanho do protocolo, escrever só o prefixo preenchido. O mesmo pedido Binder recebeu respostas opostas na ordem esperada. O controle do broker observado COST4 004434.A600yiqM passou. Não há cache de decisão.
- BA2. 16 ativos e oito reservas. Visitas de iterador sobre mapas para reserva 324 → 24 e publicação 400 → 25. A instrumentação não conta buscas pontuais por slot. Preservados fragmentação, nova tentativa, erro de mapeamento, primeira sequência livre e reserva anterior.
- BA3. Uma alocação temporária para publicar página completa e uma para limpar a lacuna caíram a zero. A fixture aquece os mapas antes de medir. O controle de falha usa descritor somente leitura e exige repetição bem-sucedida no original, com dados do vizinho intactos. A cauda parcial continua sendo zerada e a cópia apagada.
- BA4. 40 → 20 visitas em vinte threads sintéticas. Sem custo de criação de thread medido. A ordem de recusa por espera ou por limite não muda a decisão booleana.

004421.JrIask4p encontrou diferenças de formatação. 004431.ENvHWxC0 formatou apenas os dois arquivos sem reordenar módulos. Sem Android ou libsepol reais. As garantias desta prova limitam-se ao protocolo, alocações e operações descritas.
