# AET-165 · Trim privado e saída final do Health

[Revisão e plano](revisao_trim.md) · [Gate e critérios](gates.md) · [Provas anteriores](tdd_health.md). Árvore 0289235d com mudanças locais da campanha. macOS 27.0 arm64, rustc 1.100.1. Fase 3, libtest real, três seletores individuais `lib` com `keystore,telemetry`. Sem bateria, encerramento de marco ou alegação de desempenho temporal.

## Hipótese e instrumento

Depois do último callback, a inscrição e a amostra desapareciam, mas o vetor de handles permanecia com capacidade proporcional ao pico da sessão. Não há orçamento para manter esse armazenamento na ociosidade. A decisão aprovada foi devolver toda a reserva ao alocador na última saída e aceitar a próxima alocação quando o serviço voltar a ter clientes.

Fixture nova em `src/subsystems/android/health/reconstrucao_trim.rs`, declarada sob cfg(test) antes do Red. A implementação funcional ficou intacta até os três Red. Clients substitui os peers Binder e registra forget. service fornece leitura de energia determinística. callback monta o parcel IHealth e exige sucesso de answer. Exercita despacho, watch_power, notificação do host e saída reais. check_idle exige zero clientes, changes e known ausentes e capacidade exatamente zero. A medição de capacity em elementos u32 descreve armazenamento do vetor. Não mede RSS, capacidade de todo o processo, autorização, êxito do cancelamento externo ou latência.

| Caso e seletor em subsystems::android::health::reconstrucao_trim | Controle e leitura esperada |
|---|---|
| R165-TRIM1 last_unregister_reclaims_capacity | 17 registros, 16 retiradas mantendo a reserva, recusa com o remanescente, retirada final com 17 forget e zero capacidade antes de outro Trim. |
| R165-TRIM2 last_death_reclaims_capacity | Duas mortes com cookies repetidos. Recusar enquanto um continua. Exatamente dois forget no total, um por morte, capacidade zero no final. |
| R165-TRIM3 trim_preserves_reactivated_consumers | Após um ciclo, injetar apenas na fixture uma reserva no vetor ocioso para isolar o Trim deliberado. Repetir, reativar e recusar preservando handle, capacidade, amostra e inscrição, sem consultar energia. Conferir as cinco transições exatas de consumidores, recursos e geração. |

## Reprodução

Da raiz, substituir o último ID por cada um dos três, em série.

```sh
~/.local/share/aether-context-tools/bin/evidence-run /bin/sh -c 'umask "$1"; shift; exec "$@"' sh "$(umask)" env CARGO_BUILD_JOBS=1 CARGO_NET_OFFLINE=true nice -n 12 python3 -B tools/architecture/focused.py R165-TRIM1
```

Cada sufixo identifica `~/.local/share/aether-context-tools/logs/run-20261228-<sufixo>`, com stdout, stderr e status originais.

| Seletor | Red, saída 101 | Capacidade obtida para zero esperado | Green, saída 0 | Refactor, saída 0 |
|---|---|---|---|---|
| TRIM1 | 210747.4zqjqf6h | 32 elementos, 128 bytes | 210900.KS11wUSo | 210939.AOUwPAa8 |
| TRIM2 | 210854.ItFqtFEk | 4 elementos, 16 bytes | 210929.iRJSoeoZ | 210953.RyjfDpHH |
| TRIM3 | 210854.cWckW2Nw | 32 elementos, 128 bytes injetados | 210929.W48PhVdU | 210954.CjXhmPHS |

Cada invocação rodou um teste com 1.544 filtrados. As três falhas vieram de check_idle na asserção de capacidade. Os seis resultados seguintes confirmaram zero. O último build reportou 11 avisos fora de Health em display, descriptors e package. Havia 3,3 GiB disponíveis após a primeira compilação e antes do Green, 3,2 GiB ao término. A árvore compartilhada passou a 8e9f9066 durante a unidade. O índice local foi conferido com stats e verify, 3.982 de 3.986 fontes na consulta final, com sincronização a cargo da coordenação. Buscas por caminho via Context Mode, conferência direta dos trechos de edição, processamento dos nove recibos por ctx_execute e resumos Git via daily. A cobertura do índice não estima economia de leituras.

## Decisões por método

* Green altera somente Health::trim em `src/subsystems/android/health/mod.rs:186`. A guarda continua recusando em uso antes de qualquer alteração. Após descartar a inscrição e a amostra, substitui o vetor vazio por Vec::new(), soltando a alocação anterior sem alocar ou realocar para encolher. Trim ocioso repetido continua verdadeiro, inclusive sem reserva. A atribuição não percorre handles vivos.
* Health::release mantém swap_remove, trim e forget nessa ordem. dispatch e died chegam à mesma guarda. A remoção parcial preserva a reserva. O custo adicional de liberar e voltar a alocar incide na fronteira entre ciclos não vazios. Refactor registra esse motivo na guarda e formata a comparação da sequência de observações, sem mudar o oráculo. Nenhum teste anterior alterado ou executado.
* Observed::update, snapshot e event_source, transporte, broker e Studio permanecem iguais. A reserva não acrescenta consumidor, recurso ou geração. O pedido administrativo autorizado, a medição do custo de reativação em R165-09 e a validação integral continuam abertos. Não há novo ajuste configurável no Settings.

### Refino central da fixture

A revisão da montagem identificou dois clientes e duas codificações do mesmo pedido AIDL. A fixture de reconstrução Health agora expõe Clients, released e call somente ao módulo pai em cfg(test). watch registra os handles, forget registra a causa e changed conta entregas. O piloto Trim usa as mesmas respostas e preserva seus próprios oráculos. service injeta leitura estável, callback exige resposta zero e check_idle inspeciona também a capacidade. Em reconstrucao_health, observed e state preservam a construção das observações, descriptor e empty distinguem posse física de contagem lógica, exercise_notifications cobre dois ciclos e open_slots fornece a verificação de vazamento por processo. O legado continua intocado.

Após a remoção da montagem duplicada, TRIM1–3 211459.XmMnPOFT, 211545.WNjHyLK2, 211545.QpyDInZr e HEALTH5, 7 e 8 211545.2MZq4gGw, 211545.Gn9f8TNw e 211545.zOaKTQZR passaram individualmente. Os controles de liberação não medem o consumo do alocador de sistema nem o custo de retomada.
