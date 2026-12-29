# AET-249 · Coerência de vínculos e custo de chamadas em sessões vizinhas

Plano anterior ao corte. [Revisão nominal](revisao_neighbor_authority.md). Executar somente os pilotos novos em temporários privados, em série, com `~/.local/share/aether-context-tools/bin/evidence-run /bin/sh -c 'umask "$1"; shift; exec "$@"' sh "$(umask)" nice -n 15 python3 -B -m unittest tests.reconstrucao.neighbor_authority.NeighborAuthority.test_pressure` substituindo o seletor.

| ID | Método | Hipótese e controles |
| --- | --- | --- |
| R249-NBR1 | test_pressure | Adiar leitura externa de pressão até ociosa, sem mudar início, fallback, ocupação, prazo ou fim por pressão. |
| R249-NBR2 | test_changes | Nenhuma leitura sem destino, uma serialização por lote com destinatários, deduplicar UID, não retornar ao emissor, respeitar teto e falha parcial. |
| R249-NBR3 | test_refs | Dois contadores saturados não liberam a posse. Remover só com ambos em zero e sem fila. |
| R249-NBR4 | test_grants | Um caminho por URI avaliada, nenhuma cópia para revogar. Recusa, limites de segmento, UID, modos e ordem de consultas externas preservados. |
| R249-NBR5 | test_screen | Componente de intenção emprestado antes de recusa, autorização e posição dos efeitos intactas. Conferir retorno tardio e filtro de UID. |
| R249-NBR6 | test_mime | Catálogo inteiro, maiúsculas, UTF-8 inválido, nome longo e desconhecido sem alocação temporária. |
| R249-NBR7 | test_orphan | Diagnóstico de retenção de lease após falha de comunicação e liquidação negativa, sem mudança de política. |

Registrar falhas do piloto separadas de Red de comportamento. Manter controle e reverter método se mudar autorização ou a identidade do destinatário. Os dublês não implementam transporte entre processos, política do kernel ou uma sessão Android real.

## Execução isolada

Base `3cd33622`, sem diferença nas cinco fontes e em wire.rs até `1ad2897c`. Pilotos Rust isolados, processo único por seletor. As chaves abaixo completam o prefixo `run-20261229-` de evidence-run. Dados locais sintéticos, sem operação de host real, Binder externo ou boot.

| Caso | Red | Green inicial | Evidência |
| --- | --- | --- | --- |
| NBR1 | 012958.4qaaINEq | 013320.X4EwVBGK | Sete leituras sem efeito passaram a zero. Só a sessão atendida, ociosa e elegível consulta pressão. |
| NBR2 | 012912.o4JBrQEK | 013322.6nRuR3y2 | Sem destino, uma leitura passou a zero. Para três destinatários distintos, três construções passaram a uma. Cada envio mantém a posse dos bytes e a falha parcial permite os demais. |
| NBR3 | 012914.SYeBRWJr | 013323.15J7t1Od | Overflow efetivo da soma em debug, agora teste independente para cada contador saturado. A fila impede retirada mesmo com contadores zerados. |
| NBR4 | 012959.rwJjwahG | 013323.LH4E6olA | extrações do caminho no aceite e na recusa passaram de 3 e 4 para 1 e 1, alocações na revogação de 1 para 0. A avaliação preguiçosa mantém o ponto de primeira utilização após a consulta externa. |
| NBR6 | 012959.7RjYPIow | 013324.YwLxaqmm | 90 alocações temporárias do catálogo passaram a zero. O maior sufixo reconhecido é markdown. |

NBR5 iniciou com `013241.UtAeJ6CD` (3 alocações na recusa e 3 comparações de id). Após o primeiro corte `013323.CyQ9wb0M` ainda contou 1 alocação em stderr e 1 comparação. Aquecimento explícito antes da medição separa a inicialização de stderr. Red do seletor ampliado em `013350.czMoZXs7`, mesmo piloto com a entrada screens.rs fornecida por `/usr/bin/git show 3cd33622:src/subsystems/android/activity/authority/neighbors/screens.rs`. Contou 2 alocações de componente, 3 comparações de id e 5 buscas no histórico de 3 decisões de referrer. A busca em met é local e obrigatória para a inserção, a consulta a Others continua condicionada à visibilidade prévia.

Ajustes do instrumento anteriores aos Red válidos foram visibilidade local em `012910.umHoGdqU`, escopo de Wanted e assinatura de unanswered em `013035.BEYO1Uey` e MIME esperado de BMP em `013036.6VPFpBsR` (`image/x-ms-bmp` segundo o catálogo). Não contam como regressões.

NBR7 em `012914.2ArMLgfp` saiu 0 e reproduziu duas entradas de lease após um envio positivo com falha e outro entregue. A resposta negativa falha sem a mesma retenção. Diagnóstico separado. Alterar a posse em settle_provider exige estabelecer se a falha implica não entrega e verificar liberação tardia ou morte do outro lado.

Quatro arquivos legados em neighbors/tests.rs e neighbors/tests/ conferidos byte a byte contra a base. SHA-256 agregado por ordem lexicográfica do subdiretório seguido por tests.rs igual a `d5d2a8d968d0a97cb05610f8c6cb5d1209df1ea4a921f8516471b00c3186ad7b`. Nenhuma opção configurável nova.

## Refatoração e resultados

macOS 27.0, rustc 1.100.1 (20ddd0171), Python 3.11.6. NBR5 Green em `013439.oEV5XKzp`. Após o Green, tell_change preserva apenas UIDs já escolhidos e um destinatário em espera. O próximo distinto determina quando copiar o vetor. O último recebe o original. Mantidas a ordem de envio e a recusa por tamanho antes de qualquer entrega.

Repetidos isoladamente após refatoração, todos com saída 0. NBR1 `013453.XBYK8ODS`, NBR2 `013454.dxT39iLe`, NBR3 `013454.V11uCM7f`, NBR4 `013455.wqFiOxAm`, NBR5 `013455.fzYebaGk`, NBR6 `013455.JFpLiSr4`. NBR5 mediu zero alocações de componente invisível, uma comparação de id e três buscas em met, com a mesma única consulta de visibilidade ao vizinho. Os demais contadores reproduziram o Green inicial. Verificação de espaços em branco das cinco fontes sem diagnóstico. Custos referem-se aos pilotos, sem estimativa de latência de produto.
