# R165-ADM · Notificações de energia no Inspector

AET-165, abertura e0801c84. Em `interfaces/admin/src/sessions.rs`, o leitor de `activation.jsonl` preserva o relógio inteiro do evento, junto do tempo relativo da interface. Só linhas terminadas por newline podem fornecer snapshots. O leitor legado permanece disponível para outros eventos. O limite de 4096 linhas e um fim parcial impedem confirmar o estado atual a partir de um prefixo. O último relato válido continua acessível.

`gates/owner.rs` valida o objeto plano de esquema 1. Exige os doze campos, PID positivo representável, inteiros sem sinal, vocabulário fechado e combinação coerente de estado, motivo, geração e contadores. Como nenhuma string permitida contém dois-pontos, contar os separadores da linha, além dos campos decodificados, rejeita chaves duplicadas que serde_json::Value sobreporia. Rever essa regra se a versão ou o vocabulário mudar.

`gates.rs` expõe `power.health.notifications` abaixo de `power.health`. Inspector consome `Gate.snapshot` e `explain`. Traces pode usar `Event.snapshot` para o relato original validado. A leitura não solicita assinatura, Trim ou acesso ao volume. A definição pai continua seguindo eventos de worker. Nenhuma nova preferência de runtime ou Settings.

| Relato | Leitura no Inspector |
|---|---|
| Ausente ou sem registro aceito | NotObserved |
| dormant, geração 0, 0 consumidores, 0 recursos | Dormant |
| active, geração positiva, consumidores positivos, 1 recurso | Acquired |
| released, geração positiva, 0 consumidores, 0 recursos | Released |
| Prefixo cortado com relato anterior ou último active sem confirmação ao encerrar | Unknown |

O redutor conserva o último snapshot do proprietário e conta gerações vistas ativas, sem inventar etapas, custo de preparação ou duração. A janela de um worker não prova posse. O início seguinte separa inclusive PIDs reutilizados. Após retirada, um relato antecipado de outro PID só substitui a época anterior quando o início confirma o PID. Um relatório de tempo não crescente, geração inferior ou reativação da mesma geração liberada não substitui o vigente. Sem evento de início, o PID do primeiro relato fixa o proprietário naquele diário. Não se pode demonstrar reuso silencioso de PID sem uma fronteira adicional do produtor. A redução é linear no número de eventos com duas épocas de tamanho constante. O modelo acrescenta campos a Event e Gate. Não houve medição de custo do produtor neste recorte.

## TDD

macOS 27.0 arm64, rustc e cargo 1.100.1. Fixture própria em `interfaces/admin/tests/reconstrucao_gates.rs`, com JSONL sintético em memória. Cada comando abaixo recebe um só nome exato, sem execução de legado. Os IDs têm prefixo `run-20261228-`.

```sh
export CARGO_TARGET_DIR="$PWD/target"
~/.local/share/aether-context-tools/bin/evidence-run /bin/sh -ec 'umask 022; exec cargo test --offline --locked --manifest-path interfaces/admin/Cargo.toml --test reconstrucao_gates NOME -- --exact'
```

| NOME | Red | Green | Refactor |
|---|---|---|---|
| owner_reports_dormancy_use_release_and_reacquisition | 184018.nPu1k6df | 184120.Es3BZZYp | 184243.gDCxlJPw |
| owner_rejects_invalid_schema_counts_and_partial_records | 184026.0WsKAvKX | 184129.Dusjl6tH | 184250.cAWJNN5v |
| owner_isolates_processes_generations_and_monotonic_time | 184027.pgq1uZoi | 184130.YcT6aMDt | 184250.87l28f2P |
| worker_events_never_lease_or_free_notifications | 184027.wKoVPLZ1 | 184130.Z3oXGmlO | 184251.9TsK9wci |

Os quatro Red iniciais saíram 101 pela ausência do filho na árvore. Green confirmou aquisição, atualização de contagem, liberação e nova aquisição, recusas de esquema e fim parcial, independência entre processos e ausência de liberação por coleta do worker. Controle adicional no terceiro caso para nova publicação antes do started após uma retirada. Red 184159.pjV0MI9e saiu 101 com NotObserved em vez de Dormant para o novo PID. Green 184216.IsjfYBsk passou. Refactor reuniu a validação temporal e de geração em Epoch, incluindo o relato pendente de confirmação. Cada Green e Refactor saiu 0, um aprovado e três filtrados. O primeiro Refactor aguardou a trava compartilhada de build. Sem inferir latência a partir dessa execução.

Índice da árvore d96463b6f8f59c6b consultado por fontes administrativas e AET-165, originais conferidos para edição e RTK em resumos Git. Logs integrais via evidence-run. Sincronização e registros centrais com a coordenação. Ficam fora desta prova a emissão real, custo com e sem observador, decisões de Trim, renderização no Studio e bateria integrada.

### Correção de apresentação

Um prefixo cortado também pode terminar em Dormant ou Released. O rótulo anterior «No release» contradizia esse último fato. `State::Unknown.name()` agora apresenta «Unknown». O estado nominal do último snapshot continua disponível separadamente. O legado afirma a variante do enum. Não foi alterado. Os dois controles foram executados em série no mesmo target, com espera de trava registrada pelo Cargo.

| Caso acima | Red com rótulo anterior, 101 | Green, 0 | Refactor da tabela de últimos estados, 0 |
|---|---|---|---|
| owner_rejects_invalid_schema_counts_and_partial_records | 184338.mjnKsIl5 | 184623.RdLeolwt | 184658.e4OwPJ6s |
| worker_events_never_lease_or_free_notifications | 184602.hTwYJfmn | 184650.PPqiXKPR | 184659.MACzSMfd |
