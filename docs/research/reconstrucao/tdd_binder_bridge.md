# AET-241 · Transporte da ponte

[Fluxos](revisao_binder_bridge.md). Mac arm64, Rust 2024, processos privados. Testes isolados antes de editar os métodos, sem executar legado. Reverter o recorte se houver diferença de enquadramento, posse, ordem do marcador, descarte ou parada.

| Caso | Oráculo |
| --- | --- |
| BB1 | Escrita vetorial sem alocação de montagem. Bytes independentes, limites, fechamento, interrupção, zero, quadro vazio e marcador posterior. |
| BB2 | Até três pedidos de leitura se tudo estiver disponível, sem avançar sobre o próximo quadro. Truncamentos, marcador inválido e limites antes de reservar. |
| BB3 | Não clonar dados e tabela comuns. Preservar limpeza da origem sensível, recusa de recursos, referências e tradução. |
| BB4 | Simular falha de criação após uma thread, falha de diagnóstico e de par de parada. Acordar canais, parar uma vez e desconectar após retorno. |

Instrumentar apenas no piloto. O marcador simulado não mede SCM_RIGHTS. Os pares e o fechamento de canais usam UnixStream local. Não atribuir tempos, compatibilidade Android ou cobertura de sessão integrada às contagens.
BB5 cobre saída de diagnóstico quebrada nas recusas de pedido, resposta e entrega one-way. Esperado liberar o slot correto e enviar o status ou TAKEN apropriado. O complemento de BB4 usa uma thread real com espera limitada e erro injetado no segundo spawn. Não atribuir o resultado da simulação ao broker real.
## Resultados locais de 29/12/2026

macOS 27 arm64, rustc 1.100.1. Prefixo run-20261229-. Executar `python3 -B -m unittest tests.reconstrucao.binder_bridge.BinderBridge.test_write` e substituir o método por vez. Red saiu 1, Green e Refactor saíram 0.

| Caso | Método | Red | Green | Refactor |
| --- | --- | --- | --- | --- |
| BB1 | test_write | 005225.amxIu6jG | 005409.1pQBSCj3 | 005551.4oELn7Dc |
| BB2 | test_read | 005225.rGy7qd26 | 005411.8PjF1y0E | 005553.6zN2Q7Ww |
| BB3 | test_outgoing | 005333.ciCdJnkp | 005411.N3BHqwxq | 005554.R3wlwnma |
| BB4 | test_shutdown | 005327.INK1UBsC | 005412.OuZkYCKt | 005555.2kAP0LrG |
| BB5 | test_refusals | 005458.C0KBecVE | 005506.nYleJsgS | 005556.LuIhJD6K |

Quatro envios passaram de quatro alocações iniciais de montagem a zero, sem contar realocações. Para corpo de 1536 bytes, 64 deslocamentos e transporte pronto, 66 chamadas de Read caíram para 3. A contagem não é de syscalls em presença de interrupções. No corpo comum de 1024 bytes, uma alocação caiu para zero. Em 005325.teMEytB8 o primeiro mutex frio também alocou. O segundo Red aqueceu o mutex de ambos os lados. Em 005533.MxWqYunJ, um comentário de documentação ficou solto no piloto BB3. Correção só na extração e repetição dos cinco casos.

A criação parcial deixou de entrar em pânico e a saída quebrada deixou de abortar as recusas. BB4 complementar sincronizou a primeira thread real com a recusa da segunda e conferiu EOF antes de desconectar. A barreira prova que a thread já entrou em start. O instante da entrada no kernel é indeterminado. Sinalização de parada e erro de criação simulados no laboratório. O diagnóstico pode perder texto se o destino estiver fechado. Preservados contagem e destino do status.
