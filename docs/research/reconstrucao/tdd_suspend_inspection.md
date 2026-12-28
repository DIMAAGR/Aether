# AET-165 · Inspeção local da posse de SuspendBlockers

Base ed262133. [Mapa e limites do broker](revisao_broker_suspend.md) e [prova física anterior](tdd_suspend_owner.md). Este recorte trata apenas do dono local. O callback entrega valores tipados, sem trilha de arquivo, chaves ou identificador nativo. Não altera wire, autorização, política de energia, integração de Settings ou transporte.

## Plano escrito antes do corte

Compor a observação com um conjunto exclusivo inicialmente vazio. Não acrescentar contador, relógio ou despacho no caminho sem observação. Delegar todo pedido a `SuspendBlockers::change` uma vez. Depois de sucesso ler cardinalidade e presença real do recurso, em tempo constante, sem nova busca por chave. Publicar apenas mudanças confirmadas e distinguir encerramento explícito após o descarte de uma saída ordinária. Não observar implicitamente durante panic. O callback deve receber um valor imutável, sem acesso ao dono. A sequência por endpoint, a identidade e o tempo serão responsabilidade da integração.

| Caso | Controle focal novo |
| --- | --- |
| R165-INS1 | Dormência e leitura repetida, duas chaves, duplicata, liberação parcial e última, reativação e encerramento. Comparar cada evento com o saldo físico simulado no instante de emissão. |
| R165-INS2 | Rejeição de nome, falhas de aquisição e liberação, repetição, chave reservada, limite e excedente. O erro preserva código, posse e última publicação. |
| R165-INS3 | Dois donos simultâneos com nome igual. Encerramento ativo publica somente depois de Drop e preserva o outro dono. Saída sem confirmação não publica fechamento. |

Usar processos curtos independentes. Piloto rustc inclui o dono real e substitui exclusivamente a dependência de IOKit por um contador determinístico com falhas. A primeira versão do adaptador apenas delega sem observar para que o Red seja comportamental.

## Implementação e API do broker

A integração deve continuar usando `SuspendBlockers::default()` sem coleta. O tipo original e `SuspendBlockers::change` permaneceram intactos. Para um endpoint elegível observado, construir exclusivamente `ObservedBlockers::new(observe)`, com `observe: FnMut(Observation)`. O sink precisa conter as próprias falhas e não pode modificar o resultado operacional. `Observation` leva `generation: u64`, `consumers: usize`, `resources: usize` e `closed: bool`. Preserva-se a distinção entre devolução ordinária e fechamento de uma instância de canal. O contrato de Health não representa este último e permanece inalterado. Não há enumeração adicional de estados, dependência do Core ou contador global.

- `new` constrói um conjunto vazio e publica uma vez. Não abre IOKit.
- `change` chama o dono original uma vez e propaga erros antes da leitura. Após sucesso lê o tamanho em tempo constante. A cardinalidade só permanece igual se não mudou a posse, porque o dono altera no máximo uma chave por chamada e mantém a assertion em caso de erro na saída. Duplicatas e habilitação idempotente de autosuspend dispensam nova publicação. A borda zero para positivo incrementa a geração. A soma verificada desliga os eventos em estouro, sem trocar o resultado da operação. Este limite extremo foi revisado por leitura.
- `publish` lê a presença efetiva da assertion e chama o sink com uma cópia, sem nomes ou referências ao conjunto. Não há leitura nativa, busca adicional por chave, classificação de política ou relógio neste módulo.
- `Drop::drop` substitui o conjunto por um vazio e destrói o original primeiro. A saída normal ou antecipada por erro produz um único encerramento após esse retorno, mesmo se a última chave já saiu. Não há chamada manual de close que possa duplicar a notificação. Durante desenrolamento por panic não publica. O abort nativo em falha final não retorna e não autoriza simular uma liberação. O sink recebe `closed=true` com contadores zerados e a última geração. A ordem relativa entre cleanup de Binder e descarte ainda depende do escopo escolhido na integração.

## Execuções focais

macOS arm64, mesmo ambiente dos pilotos de posse, rustc edição 2024 e Python unittest. Arquivo `tests/reconstrucao/suspend_inspection.py`, classe `SuspendInspection`. Prefixo das evidências locais `run-20261228-`. Cada comando selecionou um método. Não houve Cargo nem execução de casos preexistentes.

| Caso e método | Red, saída 1 | Green, saída 0 | Refactor, saída 0 |
| --- | --- | --- | --- |
| R165-INS1 · test_lifecycle | 202721.OOlieikO | 202746.WV8ufJ2d | 202817.wtsWrOvS |
| R165-INS2 · test_failures | 202724.766xSnYV | 202751.H6VVUa9e | 202827.y8t5XkzH |
| R165-INS3 · test_endpoint_drop | 202724.TKpxqjPh | 202755.r1xEjXpk | 202838.BEdy3Hy1 |

```sh
~/.local/share/aether-context-tools/bin/evidence-run /bin/sh -c 'umask "$1"; shift; exec "$@"' sh "$(umask)" python3 -B -m unittest -v tests.reconstrucao.suspend_inspection.SuspendInspection.test_lifecycle
```

Os três Red compilaram e observaram lista vazia na primeira comparação. Green adicionou publicação inicial, mudanças e descarte ordenado. Refactor centralizou a publicação, retirou do estado retido o recurso e o sinal terminal, passou a ler a assertion no instante de comunicar e tratou estouro de geração. Os seis resultados posteriores confirmam os seguintes controles.

1. Cem leituras do histórico dormente não provocaram operação no host sintético. Consumidores em 0,1,2,1,0,1,0 antes do fechamento. Duas ativações, quatro chamadas ao host, saldo final zero e fechamento separado. Trata-se de leitura de cópias no sink local.
2. Criação recusada e soltura interrompida preservaram a história. O segundo erro manteve uma assertion viva para retry. Limite de 64 incluindo teste de duplicata com conjunto cheio, excedente recusado, seis chamadas físicas simuladas contando falhas e descarte.
3. Dois canais locais com a mesma chave chegaram a duas assertions. A saída antecipada por erro do segundo observou uma restante no callback terminal. O primeiro observou zero no próprio fechamento. **Controle negativo intencional** em seguida, o destrutor sintético falha com Interrupted. A linha de panic no stderr é esperada somente nessa injeção, capturada e exigida por `catch_unwind`. Conferiram-se ausência do evento terminal e saldo sintético ainda igual a um antes de limpar o contador da fixture. Não houve liberação física nesse cenário nem teste de abort real.

A prova física anterior diz respeito ao dono original. Falta conectar e validar a passagem em processo real, sem deixar o observador sem consumidor na entrega conjunta. Reversão local por retirada do wrapper após desativar seu uso, sem mudar o conjunto ou a regra de autorização.
