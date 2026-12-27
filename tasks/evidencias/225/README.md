# Evidências da AET-225 · Zephyr 0.1

## Primeira passada, em 26/12/2026

Laboratório, build com `zephyr-core` e `counter-audit` sobre a `0.23.39+197` ainda sem número. Roteiro: abrir, esperar 4 s, encolher para 600×1000, crescer para 600×1200, fotografar e fechar. As duas fotos de cada app são comparadas entre Legacy e Zephyr. Nenhuma falha fatal nos logs das 18 sessões.

| App | Fotos | Tamanho | Legacy | Zephyr |
| --- | --- | --- | --- | --- |
| Calculadora | iguais | ok | `run-20261226-213425.kyXheqlY` | `-213436.Oq64Ls5i` |
| Notes | iguais | ok | `-213447.ifHTiiA6` | `-213459.pBUIAWhU` |
| Clock | só a hora muda | ok | `-213512.i4DjIcqu` | `-213529.iGeUrt5K` |
| VLC, boas-vindas | iguais | ok | `-213801.ucwYmqOo` | `-213815.IPBt52Qe` |
| Flutter McSweepy | iguais | ok | `-213828.9A2CsET0` | `-213839.iNNvqnRn` |
| Render Probe | iguais | ok | `-213852.YtlESNFo` | `-213903.EeDUFkT1` |
| Gallery, com diálogo | iguais | não testado | `-213540.5eIfU1qS` | `-213610.u4PvjuQP` |
| Material Files, com diálogo | iguais | não testado | `-213638.W2jfNVX0` | `-213707.9E2OGYpP` |
| Uptodown, até os termos | iguais | ok, na tela de abertura | `-214527.q9ZF8BvA` | `-214556.yfkX1cfu` |

- Com um diálogo aberto o Core não troca o tamanho, de propósito. Falta repetir depois de responder ao diálogo.
- O Uptodown só passa da abertura com o acesso a todos os arquivos, liberado no laboratório pela CLI. Sem ele fica no fundo azul nos dois motores e também na versão anterior (`-214421.3Uc4vpKs`). Os termos não foram aceitos, então as telas seguintes não foram vistas.
- O Render Probe passou pela memória da CPU também no Zephyr (8 quadros). Falta explicar.

## Não verificado

Toque, digitação, rolagem, menus, tela cheia, segunda abertura, consumo em pares e os outros apps do M07.
