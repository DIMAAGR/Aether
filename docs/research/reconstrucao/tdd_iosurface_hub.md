# AET-241 — custos locais do hub de IOSurface

## Plano anterior ao corte

Partir da [revisão do hub](revisao_iosurface_hub.md). R241-IOS1 mede operações no mapa por consulta e por avaliação do predicado. Capturar o acerto dentro do predicado elimina a segunda busca. A incompatibilidade de dimensões termina a espera sem clone. Manter uma única chamada a wait_timeout_while com o prazo original. A fila pode acordar por geração vizinha ou sem progresso. Simular a chegada sob a mesma guarda entre avaliações, controlar tamanho incorreto e ausência até expiração. O dublê não mede concorrência real nem disputa pelo mutex.

R241-IOS2 conta aquisições explícitas de state pelo relay e consultas ao relógio do ciclo de retirada. A thread nasce com fila vazia. Só ela insere em produção. Usar indicador local de trabalho pendente, atualizado sob a guarda ao aceitar retirada e após expiração. Nenhuma varredura sem pendência. Preservar timeout de recepção apenas com pendência, expiração antes do despacho mesmo em erro, limite de retenção, descarte fora do mutex e não reiniciar idade de uma retirada duplicada. Exercitar chegada de registro no mesmo nome exatamente quando o anterior expira, janela, direitos recusados, acordar sem mensagem, parada e erro de canal.

Os pilotos em [iosurface_hub.py](../../../tests/reconstrucao/iosurface_hub.py) usam selecao.pilot em diretório privado e a implementação extraída. Dublês de fronteira não avaliam custo gráfico, latência de agendamento, vida real de portas Mach, pressão da fila, reuso do nome após evicção tardia ou supervisão do processo. Não mudar formatos, canais, testes congelados ou recursos de sessão. Reversão por método independente.

| Caso | Seletor após python3 -m unittest |
|---|---|
| R241-IOS1 | tests.reconstrucao.iosurface_hub.IosurfaceHub.test_registration_probe |
| R241-IOS2 | tests.reconstrucao.iosurface_hub.IosurfaceHub.test_retirement_work |

## Execução focal em da17dcaa

macOS 27.0 arm64, rustc 1.100.1 edição 2024, Python 3.11.6. Com o seletor completo da tabela em SELETOR, uma invocação por caso, sem Cargo, aplicação, janela ou benchmark.

```sh
~/.local/share/aether-context-tools/bin/evidence-run /bin/sh -c 'umask "$1"; shift; exec "$@"' sh "$(umask)" env CARGO_BUILD_JOBS=1 CARGO_NET_OFFLINE=true nice -n 12 python3 -B -m unittest "$SELETOR"
```

| Caso | Red, saída 1 | Green, saída 0 | Refactor, saída 0 |
|---|---|---|---|
| R241-IOS1 | run-20261228-225131.bX4MYWb1 | run-20261228-225153.cxY8yrDu | run-20261228-225202.nIng0s7L |
| R241-IOS2 | run-20261228-225140.LoTnFEH2 | run-20261228-225155.Pd2xp5gY | run-20261228-225203.n9CzAEvu |

O primeiro preparo de IOS2 falhou na compilação do piloto por usar o nome reservado gen em Rust 2024 (run-20261228-225134.pTAILYyn, saída 1). Troquei o nome local por generation antes do Red válido, sem mudar os oráculos. Os dois Reds válidos ocorreram em asserções de contagem com o produto intacto. Cada Green e Refactor concluiu exatamente um caso, sem falha fatal.

* registered L625 passou de [2,2,5,5,5] para [1,1,4,4,4] consultas em acerto, tamanho errado, chegada correta, chegada incompatível e ausência. Os últimos três roteiros usam quatro avaliações do predicado incluindo wake espúrio e outra geração. O resultado é o mesmo Arc apenas se a identidade e as duas dimensões coincidirem. O código continua delegando o prazo à Condvar. O Refactor nomeou a guarda da tupla e explicitou o critério de saída.
* relay_loop L683 passou de oito locks de state e quatro leituras de tempo para zero de ambos nos quatro recebimentos sem retirada (janela, registro inválido, registro aceito, STOP). O custo interno de register e welcome fica fora do denominador. No roteiro misto de oito eventos, até oito locks e seis leituras do ciclo de retirada, duas liberações fora da guarda, expiração anterior à reinserção e outra antes da saída por erro. Dezessete retiradas preservam dezesseis e removem a mais antiga ao processar STOP. O indicador local volta a falso se falhar a aquisição de state. O Refactor documentou fonte exclusiva e ordem de descarte. Uma futura segunda fonte precisa também acordar o receptor, pois o recv sem pendência não tem prazo.

Apenas esses métodos mudaram em [iosurface_hub.rs](../../../src/platforms/macos/iosurface_hub.rs). A partir de IosurfaceHub::drop o deslocamento é +10 linhas até o início do relay e +21 depois dele. O SHA-256 do bloco final desde cfg(test) de tests até o fim foi adf42ab7da573209fab7f605c20e78cb54994df8e484923715a328cc28ccd9ff antes e depois. Nenhum legado executado. O resultado prova contagens sob entradas controladas. A validação do transporte real, da concorrência entre processos e de latência permanece no lote.
