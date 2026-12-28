# P244-JSON · alocações do relatório detalhado

Em `1ea33c51`, o [exportador](../../../src/core/services/telemetry/export.rs) criava seis Strings temporárias por evento detalhado. Em 64 eventos raiz, o piloto observou 385 alocações novas antes e uma após escrever os opcionais diretamente no buffer do lote. A contagem cobre chamadas ao alocador Rust deste processo de prova. A duração de uma abertura, a memória de pico e o custo de redimensionar o buffer permanecem por medir.

A revisão segue [AET-244](../../../tasks/244-perfil-hierarquico.md), [AET-245](../../../tasks/245-perfil-controles.md) e [plano de perfil](plano_perfil.md). O recorte se limita ao processo de exportação em memória, na thread de drenagem. Não altera o esquema JSON v2, o produtor, a política de seleção, o destino ou a ativação. Nenhuma capacidade configurável nova para CLI ou Settings.

## Análise por chamada

Linhas anteriores ao recorte em `src/core/services/telemetry/`. `activation.rs` foi lido com as edições locais existentes e permaneceu intacto. Os custos a seguir são inspeção de código, salvo a medição de P244-JSON.

| Caminho | Trabalho observado e decisão |
|---|---|
| `session.rs:59–137` · Owner, start, producer, owned_producer, finish | A criação verifica limites, abre canal e inicia um consumidor por sessão. O vínculo estático clona o Arc uma vez por produtor. O emprestado evita a referência forte. Ao sair, um produtor retido causa revogação e relatório parcial. A espera de 250 ms inclui montagem e serialização. Esse é um motivo para reduzir o trabalho do consumidor. |
| `producer.rs:60–69,125–141,215–275` · link, stamp, timed, timed_result, measure, enter | Desligado executa a operação sem relógio nem criação de evento. Ativo verifica profundidade antes da entrada. Cada instante confere revogação e, se aplicável, expiração e janela monotônica. O resultado distingue retorno, erro e unwind. As verificações no início e fim atravessam o código medido, que pode ultrapassar o prazo. Não cabe reutilizar o primeiro instante. |
| `producer.rs:165–175,191–200,278–305` · event, emit, mark, Drop, send | O evento obtém um ID atômico por sessão. Marca tem um instante. O escopo restaura a pilha mesmo se a saída ficar fora da janela. Em sucesso há uma tentativa de envio. Intervalo invertido, saturação e desconexão têm contadores próprios. A tentativa evita aguardar espaço na fila. Ainda existe custo de sincronização entre produtores. |
| `producer.rs:308–347`, `session.rs:139–198` · pending, wait, drain, collect | O lote manual usa capacidade e marca fragmentação após retirada anterior. A captura real recebe em laço com espera máxima de 25 ms por consulta de ociosidade, registra progresso e conta descartes acima da retenção. No corte parcial faz uma passagem limitada. A contagem de descartes impede tratar um relatório truncado como árvore completa. |
| `aggregate.rs:17–27,45–87` · accumulate, coverage, exclusive_ns | Agregado mantém totais por site em BTreeMap, sem reter cada evento. Detalhado completo indexa filhos uma vez e ordena cada grupo. O cálculo próprio subtrai a união local, excluindo outras threads e traces. Com perda, fragmentação ou sessão aberta não há base para tempo próprio. O índice é dispensado nesses casos. |
| `export.rs:11–26,30–139` · number, metadata, write_json, encode | Cada evento detalhado formatava pai, inclusivo, próprio, CPU, espera e alocações via `format!` ou conversão de null em String. O consumidor podia criar 49.152 textos temporários para 8.192 eventos no limite padrão. É uma extrapolação do código. O agregado escreve os totais diretamente. A validação de metadados, os limites por registro e a verificação final antes do destino permanecem em ambos. |
| `activation.rs:75–163` · require_session, encode, decode, valid | A representação fixa de 90 bytes é reconstituída para comparar o vínculo autorizado. Há um Vec adicional nessa comparação. A validação lê boot e relógios contínuo e civil. A operação ocorre por consulta da reserva, fora da emissão de cada span. A reconstrução evita duplicar comparações de identidade campo a campo. |
| `activation.rs:169–270` · acquire, read, clear, arm, pending, consume, cancel | A criação exclusiva do lock tem tentativa de abertura adicional quando ele já existe. Os metadados pertencem a objetos diferentes. A autorização ocorre sob lock. Consultar pode retirar uma reserva vencida. Consumir requer alvo e sessão, remove e sincroniza. A releitura em falha de publicação compara os bytes antes da retirada. Esses custos protegem o ponto de decisão e a recuperação. O piloto não exercita concorrência de ativação. |

A implementação substitui `number` pelo formatador privado `OptionalU64`. A mesma chamada a `write!` produz decimal entre aspas para Some e o literal null para None. O buffer de preparo continua necessário para recusar o lote antes da primeira escrita externa em erro de limite ou de metadados. O caminho de grupos permanece igual. Reversão local consiste em restaurar a formatação anterior em `export.rs`, sem migração de relatório ou reserva.

## Prova isolada

[Fixture](../../../tests/reconstrucao/custo_perfil.py) em macOS 27.0 arm64, Python 3.11.6, rustc 1.100.1, edição 2024. O piloto de `selecao.py` compila o contrato, aggregate e export no diretório temporário, com somente a variante Detailed na fronteira de seleção. O contador encaminha as chamadas ao System sem instrumentar o produto. Mede as alocações novas em `Batch::write_json` com destino já reservado. Não conta realloc, o custo de preparar os eventos, a sessão, outras threads ou o índice de filhos. A expectativa de uma alocação corresponde ao Vec privado nesta ferramenta e neste perfil de compilação.

O teste usa 64 eventos raiz, CPU zero, espera ausente, contador máximo u64, um nanossegundo de tempo inclusivo e próprio. Confere também pai numérico em árvore separada, orçamento exato com igualdade byte a byte na repetição e recusa com um byte a menos sem prefixo. Não houve comparação integral de dois artefatos de revisões distintas.

```sh
~/.local/share/aether-context-tools/bin/evidence-run /bin/sh -c 'umask 022; exec "$@"' focal python3 -B -m unittest tests.reconstrucao.custo_perfil.Cost.test_detail_numbers_in_place
```

| Fase | Evidência | Alocações novas | Bytes | Resultado |
|---|---|---:|---:|---|
| Red | `run-20261228-171948.20p6Tops` | 385 | 17025 | 1, piloto 101 na asserção de custo |
| Green | `run-20261228-171956.my9OtOnA` | 1 | 17025 | 0, um teste |
| Refactor | `run-20261228-172009.xGp081DU` | 1 | 17025 | 0, um teste após remover a função intermediária |

Sem Cargo de produto, bateria, benchmark temporal ou validação integrada nesta prova. O [plano de perfil](plano_perfil.md) ainda requer custo da drenagem, ativação e impacto em cargas representativas.
