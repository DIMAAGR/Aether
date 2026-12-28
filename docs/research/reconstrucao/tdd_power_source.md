# AET-249 · Leituras do host para Health

Revisão de partida `96e3a26f`. Continuação da [revisão de Health](tdd_health.md). O escopo é reduzir operações dentro de uma mesma fotografia das propriedades de energia. Não há mudança planejada de ABI, política de carga, frequência de notificação ou exposição no Settings.

## Fluxo e decisões

- `PowerSource::read` (54, kept) é guardado em `Health::new` (172). A chamada efetiva ocorre indiretamente em `Health::source` (279). Um pedido consulta IOKit, transfere o matching dictionary, obtém as propriedades e libera o objeto IOKit antes de testar o status. O dicionário CF é possuído até terminar a conversão. Não há cache entre chamadas.
- `PowerSource::mains` (80, kept) cobre ausência da entrada no registro. Não percorre propriedades. A ausência de bateria num dicionário existente continua um ramo diferente, que mantém alimentação e carregador observados.
- `PowerSource::from_properties` (87, alvo) visita primeiro alimentação externa e adaptador opcional. A falta da corrente do adaptador já impede buscar a tensão. O retorno cedo sem bateria já impede consultas à bateria. A capacidade máxima só pode participar de uma divisão se a atual existir. O tempo estimado só é aceito durante carga. No código inicial `Option::zip` recebe o segundo argumento já avaliado e o filtro da estimativa ocorre depois da consulta.
- Em `core_foundation.rs`, `Dictionary::integer` (133) pede o tipo e chama `Dictionary::get` (124). Cada consulta tenta criar uma chave com `Text::new`, acessa o dicionário se a chave foi criada e verifica o tipo de um valor presente antes de converter um número para i64 exato e depois i32. O acesso pode resultar em None por valor ausente, tipo, falha de criação ou intervalo. Evitar uma chamada a integer elimina essa tentativa inteira, sem diminuir o número de entradas IOKit lidas.
- `percent` (127 na base, kept) conserva a aritmética alargada, divisor zero, conversão para i32 e limites. Corrente de carga e capacidade atual são propriedades distintas. Uma capacidade atual igual a zero continua presente.
- `watch_power` (134 na base, kept) registra a notificação antes da primeira leitura elegível e permanece independente da decodificação. A entrega de eventos pode acionar `refresh` e nova fotografia. Uma leitura em outro instante não pode ser eliminada com base nas contagens locais.
- `live_mode` (139 na base, kept) executa pmset apenas no diagnóstico de `startup::power_mode`, fora da leitura de Health. O vetor de modos e a união das strings são um custo separado no relato de inicialização.
- Em `Health::dispatch`, os códigos 1, 3, 5, 7, 9 e 12 têm pontos de leitura mutuamente exclusivos. No código 7 a ausência de nível devolve exceção de operação sem suporte. Em `info::write_info` o mesmo None de nível vira zero no parcel. A ausência de estimativa vira -1 e minutos válidos viram segundos i64. `Health::tell` usa o mesmo escritor ao notificar. A fixture distingue ausência e zero no valor tipado antes de comparar bytes.

## Instrumentação isolada

`tests/reconstrucao/power_source.py` usa `selecao.pilot` para compilar em diretório temporário as estruturas de energia, o corpo de `from_properties` (visibilidade ampliada apenas na cópia), `percent`, o Writer Binder e o módulo de informação de bateria. O substituto de Dictionary registra chamadas por chave e fornece valores tipados. Não usa o estado de energia pessoal, não chama IOKit, pmset, libnotify ou Binder e não inicia o Android. A referência independente de 30 palavras de 32 bits inclui presença, tamanho de 116 bytes após a presença, string vazia alinhada e o i64 da duração. Os 120 bytes são do parcelable, sem cabeçalho de interface ou status de transação.

## Resultados

macOS 27.0 26A428 arm64, Python 3.11.6 e rustc 1.100.1. Uma execução por nome novo, em série. Cada ID identifica o diretório `run-20261228-` seguido do sufixo na tabela.

| Caso | Red (1) | Green (0) | Refactor (0) |
|---|---|---|---|
| R249-POWER1 · `test_capacity_requires_current` | 190801.3TZ1trPM | 190819.rQpfLcBA | 190841.cGLnnyLT |
| R249-POWER2 · `test_estimate_requires_charging` | 190806.nS9OIifV | 190828.fcMMfyDK | 190843.nZxWWFDh |

Os dois Red falharam apenas na contagem após conferir os valores tipados e o parcel completo. POWER1 mediu sete consultas a MaxCapacity para sete entradas e passou a seis. A única consulta eliminada ocorreu sem a capacidade atual. Permaneceram máximo ausente, divisor zero, nível intermediário, zero presente e limites inferior e superior. POWER2 mediu oito consultas a TimeRemaining para oito entradas e passou a seis. IsCharging ausente ou falso dispensou a busca. Em carga, ausência, valor negativo, zero, 65534, 65535 e 65536 preservaram a interpretação anterior.

Decisão final `from_properties` **changed**. Green condicionou o denominador com `and_then` e a estimativa com uma guarda. Refactor harmonizou a consulta condicional com a do adaptador usando `then` e `flatten`, documentando por que zero presente ainda exige o denominador. As 15 entradas verificaram o mesmo resultado tipado esperado e os mesmos 120 bytes de referência em cada etapa. Contamos chamadas, sem medir tempo, alocações CF, frequência no uso real ou desempenho de IOKit.

A comparação textual com a base confirmou igualdade até o início de `from_properties` e a partir de `percent`, incluindo os testes legados. Depois da mudança, `percent`, `watch_power` e `live_mode` começam nas linhas 129, 136 e 141. Nenhum teste legado ou build Cargo foi executado neste recorte.

```sh
~/.local/share/aether-context-tools/bin/evidence-run /bin/sh -c 'umask "$1"; shift;exec "$@"' sh "$(umask)" python3 -B -m unittest -v tests.reconstrucao.power_source.PowerSource.test_capacity_requires_current
~/.local/share/aether-context-tools/bin/evidence-run /bin/sh -c 'umask "$1"; shift;exec "$@"' sh "$(umask)" python3 -B -m unittest -v tests.reconstrucao.power_source.PowerSource.test_estimate_requires_charging
```
