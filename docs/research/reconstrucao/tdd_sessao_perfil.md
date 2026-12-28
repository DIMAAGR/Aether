# AET-244 · Ciclo de captura e drenagem

28/12/2026, `65211e2d` com edições concorrentes preservadas. macOS 27.0 26A428 arm64, SDK 27.0, rustc 1.100.1 20ddd0171. [Produtor](tdd_perfil.md), [reserva](tdd_ativacao_perfil.md) e [sessão](../../../src/core/services/telemetry/session.rs). O chamador cria Capture somente após consumir uma autorização. Não existe instalação automática, variável global ou controle por log. Nenhum Cargo, teste legado, bateria ou medição de desempenho foi executado neste recorte.

## Contrato para o consumidor

- `Capture::start(context, mode, clock, limits)` recebe o contexto autenticado, modo efetivo, função monotônica em ns e Limits. Para o corte temporal que inclui suspensão, usar a mesma base contínua do host em todos os emissores. O relógio não pode bloquear, chamar o profiler ou entrar em pânico. A composição mantém o dono da coleta enquanto cada thread obtém o próprio `producer(thread, trace)`. `collected()` expõe o número de eventos aceitos pelo dreno até aquele instante.
- Os defaults são fila de 1.024 entradas, até 8.192 eventos aceitos pelo consumidor, relatório de 4 MiB e janela de 600 s. A fila admite no máximo o equivalente a 4 MiB em Event, a retenção detalhada equivale a até 2 MiB em Event e o destino tem teto absoluto de 64 MiB. Ambos os limites de eventos são em entradas inteiras. Não representam o pico residente, que inclui estruturas de canal, grupos, pilha, índice e buffers de serialização.
- O produtor usa envio sem espera pelo consumidor. Na thread profile-drain, recv_timeout acorda na chegada de evento ou após no máximo 25 ms de espera solicitada. A inatividade não exige emissão para encerrar a janela. O primeiro vencimento observado pelo relógio injetado ou prazo local desliga a coleta, inclusive para os produtores existentes. Uma passagem final varre até a capacidade da fila para recuperar eventos já admitidos. Uma sessão expirada é parcial, inclusive se um produtor estava em trânsito durante o corte.
- `finish(self)` fecha o envio e aguarda até 250 ms pelo resultado, fora da thread crítica. O limite é da espera pelo canal e não garante escalonamento da thread do host. Se o consumidor falhar ou exceder o prazo, a abertura deve tratar o erro do perfil separadamente do resultado funcional. Nenhum escritor de arquivo entra na thread de drenagem. Sem finish ou após timeout, o resultado tardio é descartado em memória. A publicação privada dos bytes requer o dono autenticado.
- `Report` inclui json, events, discarded, loss e expired. Distinguir perda na fila de descarte por limite do consumidor e expiração. A forma detalhada reúne os intervalos antes de descontar filhos locais. O próprio permanece ausente caso a árvore esteja incompleta. O agregado atualiza chamadas, erros, bytes, tempo inclusivo acumulado e máximo por nome, módulo, arquivo e linha sem conservar a lista de eventos individuais no dreno. Trace mantém o modo declarado e os eventos detalhados disponíveis, sem fabricar vínculos entre processos. Uma saída maior que o limite devolve FileTooLarge sem publicação parcial.
- A própria coleta, relógio, sinalização de progresso, serialização, agrupamento e testes ficam fora da instrumentação para evitar recursão. O contador agregado é do dreno e a fila ainda recebe um evento por operação. Medir a sobrecarga e decidir se cabe migração ao armazenamento local antes do aceite das metas de performance.

## TDD e evidências

Controle inicial com Session, sem dreno concorrente, exportando um lote detalhado apenas no encerramento. P244-11 foi acrescentado depois do Green inicial ao identificar o corte do consumidor antes de esvaziar a fila. O Refactor concentrou a admissão normal e final na mesma função e passou a agregar cada observação quando recebida.

Os sufixos da tabela completam `~/.local/share/aether-context-tools/logs/run-20261228-`. Os arquivos stdout.log, stderr.log e exit.txt são originais. Um nome exato e zero ignorados em cada chamada. Red 101 e Green/Refactor 0. P244-07 levou 2,00 s no Red pela proteção contra impasse. As demais invocações de libtest indicaram 0,00 s na resolução exibida.

| Caso | Desvio comprovado | Red | Green | Refactor |
|---|---|---|---|---|
| P244-07 drains_and_reassembles | Com fila de um elemento, zero filhos retirados antes da conclusão do pai. Depois um retirado, ambos reunidos e cinco unidades próprias no pai | 164514.PXDGtlwi | 164628.DHzpXmHz | 164750.IbNThjX2 |
| P244-08 deadline_disables_open_producers | Vencimento ignorado na igualdade. Marca tardia e recuo do relógio não podem reativar | 164519.fI1BFfPS | 164631.OZT1bV6e | 164752.lVrKgdeZ |
| P244-09 limits_are_enforced | Três retidos e nenhum descarte com teto de um. Verifica ainda duração máxima, tamanho de relatório e configuração inválida | 164521.7adsQcAO | 164634.ncTS3VaL | 164754.xF6lJDjp |
| P244-10 aggregate_hides_individual_spans | Saída individual no agregado. Exigir três chamadas, um erro, 21 bytes, total seis e máximo três sem spans | 164524.cD9pzSx7 | 164636.EwXo92jl | 164757.ebaEeRiY |
| P244-11 expiry_keeps_admitted_events | Dois eventos na fila antes do corte sumiam sem contagem. Reter um e contabilizar outro | 164702.o4cjFghF | 164709.KP5cOvIv | 164747.lRYczRF3 |

Compilações de harness com status 0 em 164510.IUEMDcAh, 164625.UTelWBDx, 164701.t1FZ3Lry, 164709.jl6AeXPT e 164743.BvzHsMba. Cinco avisos finais de imports e funções não utilizados nos excertos macOS do harness. Os controles do formato e da fragmentação, P244-05 e P244-06, foram repetidos individualmente após a refatoração com status 0 em 164809.hBxBKzeP e 164812.SLYmnPkb. O número de testes filtrados variou de 13 a 15 com os novos casos e a evolução em paralelo da ativação. Não houve falha fatal.

## Reprodução isolada

Harness privado em `target/p244session.Sxg2MWfh`. Usar a [receita de montagem](tdd_ativacao_perfil.md#reprodução-isolada) com os mesmos trechos de platforms e substituir unicamente o bloco mod core por este, expandindo os dois caminhos absolutos da árvore como na receita. A compilação também usa o mesmo rlib local de libc.

```rust
mod core {
    pub(crate) mod contracts {
        #[path = "<raiz>/src/core/contracts/telemetry.rs"]
        pub(crate) mod telemetry;
    }
    pub(crate) mod services {
        #[path = "<raiz>/src/core/services/telemetry/mod.rs"]
        pub(crate) mod telemetry;
    }
}
```

Exemplo de uma prova selecionada, com d definido pela montagem.

```sh
~/.local/share/aether-context-tools/bin/evidence-run /bin/sh -c 'umask 022; exec "$@"' focal rustc --extern libc=target/debug/build/libc/355b5906a35eb1fc/out/liblibc-355b5906a35eb1fc.rlib --remap-path-prefix="$PWD/"= --edition 2024 --test --cfg 'feature="telemetry"' "$d/harness.rs" -o "$d/harness"
~/.local/share/aether-context-tools/bin/evidence-run /bin/sh -c 'umask 022; exec "$@"' focal "$d/harness" core::services::telemetry::session::reconstrucao_capture::drains_and_reassembles --exact --nocapture
```

Em reversão, deixar de construir Capture no dono da abertura, cancelar a reserva pendente e preservar relatórios existentes. A integração de comandos, Settings, launcher, sinais entre processos, filtros, CPU, memória e custos continua com os responsáveis pelos respectivos contratos.

P244-07 a P244-11 conferidos na biblioteca com keystore e telemetry compilada em 164900.w0aNrKJG, binário 9dc9e1095c7c44fd, cada nome do cases.tsv com --exact e --nocapture. Um aprovado por seleção, 1.508 filtrados. Evidências 165030.mEg5oR0o, 165030.ibK2Kf87, 165030.wgqqWoV4, 165030.orhHafc6 e 165030.bkEjosad, respectivamente.
