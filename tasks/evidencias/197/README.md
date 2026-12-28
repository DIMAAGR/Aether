# AET-197 · janela 16:9 e tamanho guardado

27/12/2026, `counter-audit` sobre `0.23.53+211` com a mudança, QuickCore, macOS 27.0, M3 de 8 GB, tela principal de 2048×1332 pontos, sem jogo aberto e com o Mac em uso.

| Caso | Esperado | Observado |
| --- | --- | --- |
| Calculator e Notes, preferência 16:9 | 1280×720 pontos | 2560×1440 pixels, sem faixas |
| Notes, preferência 9:16 | 450×800 pontos | 900×1600 pixels |
| `aether display window 4:3` | recusado | rc=2 |
| Registro 700×500 | abre nele | 1400×1000 pixels |
| Registro corrompido (`700x5`) | avisa e abre no inicial | 2560×1440 pixels, aviso no log |
| Mudar para 410×305 pontos, fechar e reabrir | volta em 410×305 | 820×610 pixels |
| O mesmo com a preferência em 9:16 | o guardado tem prioridade | 820×610 pixels |
| `reset` e reabrir | volta ao inicial | 2560×1440 pixels |
| Pacote não instalado | recusado | rc=1 |

O primeiro teste de reabertura falhou: a janela recebia o arquivo com um descritor e o Core informava o número de outro. Corrigido antes da entrega.

## Custo frente à janela de telefone

ABBA, mesma build, 300×667 contra 1280×720 pontos ([amostras](abertura-memoria.tsv)). Medianas.

| App | N antes/depois | Abertura (ms) | Memória (MB) |
| --- | --- | --- | --- |
| Calculator | 4/5 | 2770 → 2644 | 388,3 → 390,1 |
| Notes | 5/4 | 2527 → 2452 | 396,3 → 394,9 |

As faixas se sobrepõem, então não há diferença demonstrada. Sete de 24 amostras foram descartadas pela própria medição, por interação com a janela durante o repouso, nos dois tamanhos. A memória é a que o `--bench` soma e não foi conferido se inclui todas as superfícies compartilhadas. O custo no maior tamanho continua aberto.
