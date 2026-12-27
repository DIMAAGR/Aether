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
| Uptodown | **inconclusivo** | ok | `-213736.KWM2eiwN` | `-213748.sAzoy70n` |

- Com um diálogo aberto o Core não troca o tamanho, de propósito. Falta repetir depois de responder ao diálogo.
- O Uptodown mostrava só o fundo da abertura depois de 8 s, nos dois motores. Repetir com mais tempo.
- O Render Probe passou pela memória da CPU também no Zephyr (8 quadros). Falta explicar.

## Não verificado

Toque, digitação, rolagem, menus, tela cheia, segunda abertura, consumo em pares e os outros apps do M07.
