# AET-244 · independência e atribuição do Gate

## Plano anterior ao piloto

Conforme a [revisão da composição](revisao_telemetria_gate.md), a captura direta e o destino de diagnóstico de Gate têm decisões independentes. Testar essa fronteira sem iniciar aplicativo, dispositivo ou laboratório. Sem alteração de produto. Não há defeito de implementação confirmado. A sensibilidade deve ser provada por controles negativos privados que falhariam se o ensaio aceitasse autorização cruzada ou atribuísse tempo de pai ao escritor.

1. R244-GATE1 passa o modo real de `launch_profiled` ao adaptador de teste em lugar do lançamento. Avaliar as decisões reais de concessão de Health e broker para sessão x comando, inclusive comando com flag mas sem autorização. Oferecer um controle positivo explícito e contar tentativas de abrir e conceder saídas. Recusar Trace sem lançamento e geração incorreta antes de instrumentar. A função de trabalho precisa executar uma vez. Sem nomes de aplicativo, dados de controle, campos de posse ou caminho privado no perfil.
2. R244-GATE2 usa relógio virtual por operação, captura real e escritor de Health em memória. Contrastar tempo de pai, ponto de duração zero e escopo agregado de envio definido exclusivamente no piloto. Verificar independência dos relógios e ausência de dedução de CPU, espera, alocação, êxito de negócio ou vínculo automático por PID. Exercitar esgotamento da retenção e a operação sem destino TLS. Uma linha escrita não equivale a toda a operação de serviço.

A execução autorizada será serial, via rustc em diretório temporário privado e um seletor unittest por recibo. Não há medição de produtividade ou latência nesse desenho.

## Chamadas fora de Ticket

[profile.rs](../../../src/core/app/profile.rs) 15–53 constrói `reservations`, fornece `stamp` e delega `begin` ao consumo autenticado de `activation::Store`. [activation.rs](../../../src/core/services/telemetry/activation.rs) 225–282 limita arm, consulta e consumo ao vínculo sob lock. A busca por `profile::begin`, `reservations` e criação de Store não localizou um consumidor de produção dessa reserva no lançamento analisado. O caminho direto usa `Target::Session` e não arma um próximo lançamento. A existência de `profile.once` ou a compilação da feature não são autorização de journal.

Em [child_sample.rs](../../../src/core/app/activity/child_sample.rs) `record` (5) mede o início, consulta uso do processo e marca o fim da amostra. A duração inclui consulta e formatação até a segunda leitura de relógio. Não inclui append final nem isola a função atendida pelo worker. `activity` (79) e `mark` (93) são registros pontuais. `append` (100) abre o arquivo já existente sem seguir link final e valida tipo e escrita única a cada chamada. Os Gates conservam descritor concedido na inicialização. Não equiparar esses custos pelo fato de compartilhar `activation.jsonl`.

|Emissor em core/app/activity|Decisão mantida e efeito no denominador|
|---|---|
|`binder_services.rs:171–177,196–208`|Retém pedido de amostra final conforme decisão do worker, toma uma vez antes da retirada e ainda solicita retirada se a amostra falhar. Não é uma leitura por callback.|
|`artd.rs:180–183`, `managed.rs:387–454`, `installer.rs:81–121,365–366`|Guardas de trace em inicialização, preflight, dispatch e drenagem. Não atribuir a um Gate só pelo nome do processo.|
|`app_worker.rs:1010–1034`, `regime.rs:468–503`, `direct_domain.rs:65–70,305–324`|No QuickCore há destino condicional para spawn e reaped. A medição de startup pode existir sem trace. A junção do broker precede o encerramento da sessão.|
|`activity.rs:817–825`, `gate_trace.rs:9–83`, `session_broker.rs:13–57`, `broker_trace.rs:24–90`|Após as junções a coleta de falha com logs completos pode acrescentar marcador terminal. O timestamp do snapshot pertence ao produtor e precede a formatação final. O evento terminal não fecha um intervalo de CPU nem substitui uma sequência perdida.|

## Próximo recorte proposto

Sem transportar autorização entre processos ou habilitar rotina nova no M07.5. Exercitar o escopo **somente em instrumento privado** após a decisão de concessão real. Para o mesmo conjunto de alterações do dono comparar sem observador, observador com destino de contagem e observador com escrita local preautorizada. Separar custo de configuração por worker, amostragem por operação candidata, formatação e publicação por tentativa, fechamento por endpoint e perdas por destino. Os controles COST e WIRE cobrem parte das contagens. O próximo passo é conferir que nenhum relógio adicional seja lido antes da dupla autorização e que desligar o diagnóstico não mude os resultados do serviço. Se futuramente houver autorização explícita de perfil **no próprio worker**, reutilizar o sink local naquele escopo. Sem sink, sem nova marca. Um pedido Full, um perfil do pai ou um PID isolados não autorizam a outra via. Não lançar subprocessos a partir do inspetor. Não registrar payload, nome do bloqueador ou callback. Não alterar os schemas de snapshot para acomodar custo.

## Execução focal

macOS 27.0, Python 3.11.6, rustc 1.100.1, edição 2024 e feature telemetry, sem Cargo. A partir da raiz, substituir MÉTODO por um único nome em cada execução.

```sh
~/.local/share/aether-context-tools/bin/evidence-run /bin/sh -c 'umask "$1"; shift; exec "$@"' sh "$(umask)" env CARGO_BUILD_JOBS=1 CARGO_NET_OFFLINE=true nice -n 12 python3 -B -m unittest tests.reconstrucao.profile_gate.ProfileGate.MÉTODO
```

|ID|Método|Recibo local|Resultado|
|---|---|---|---|
|R244-GATE1|test_separate_channels|run-20261228-222500.fH0Rs4Dk|1 OK, saída 0|
|R244-GATE2|test_attribution|run-20261228-222505.WnfyDNpr|1 OK, saída 0|

[profile_gate.py](../../../tests/reconstrucao/profile_gate.py) compila e executa um processo privado por seletor. O programa envia dados fictícios por stdout ao unittest, que valida o JSON em memória. O primeiro resultado foi verde nos dois seletores. Não houve Red de produto, mutação de código ou benchmark.

- `compile_and_run` inclui módulos reais de telemetria, contratos, roteamento e o recorte de `profile::start` a `observe`. O arquivo fonte do piloto é relativo para respeitar a validação de metadados. O relógio avança somente sob comando da fixture. Uma consulta ao relógio v1 reprovaria o caso.
- `grant_probe` usa o `launch_profiled` e o `Ticket::capture` reais, substitui o lançamento e os efeitos de arquivo e transferência por contadores. Exercita o braço Health de configure e o grant do broker. Conta duas aberturas e duas concessões com dupla habilitação e nenhuma nas outras três combinações. O perfil direto com flag explícita no comando não concedeu destinos. Trace e vínculo inválido não entraram no trabalho. Quatro consultas ao relógio no caminho autorizado. O escopo pai e o ponto aparecem sem alvo privado. A prova não cobre passagem de descritores do Darwin nem autentica volume real.
- `attribution_probe` mantém o mesmo snapshot produzido por `gate_trace::emit/append` nas quatro execuções internas. Fora do TLS, zero consultas ao relógio do perfil. Com o filho artificial medido, das 15 unidades do pai restaram 8 exclusivas e 7 do filho. O controle com apenas uma marca deixou 15 exclusivas no pai e zero no ponto. Mesma escrita, mesmo PID, nenhum campo automático de Gate no JSON do perfil. Na retenção unitária, um descarte e exclusivo ausente. As unidades são sintéticas e incluem apenas o que o piloto fez avançar. Nenhuma inferência sobre custo real de E/S ou carga do serviço.
