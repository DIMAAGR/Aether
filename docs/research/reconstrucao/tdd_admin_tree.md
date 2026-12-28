# R165-TREE · Passagens do Admin pelo diário

Complemento da [investigação do Inspector](revisao_inspection_cost.md) na base 22f91173, 28/12/2026. Em `interfaces/admin/src/gates.rs` 346–443, `tree::add` chama `derive` por entrada. Dezessete Gates históricos fazem cada um uma passagem completa e duas buscas pelo primeiro evento com nome exato. `sessions::worker_step` 162 é chamado até para entradas sem worker. `gates/owner.rs::derive` 98 trata a inscrição real de Health na sua própria passagem.

## Decisão antes da mudança

Construir o mesmo catálogo em ordem pai antes dos filhos, acumular fatos históricos de todos em uma passagem física pelo diário e finalizar depois da última linha. Identificar o worker uma vez por evento histórico. Guardar a primeira ocorrência de session.core.collected na ordem do arquivo, ainda que venha antes de In ou tenha relógio posterior a outra ocorrência. Conservar a presença de visual.preview.closed, sem tomar seu instante pelo último. A explicação continua consultando o primeiro horário somente quando solicitada. Preservar a ordenação estável total por ms, marcas explícitas, filtros de PID das amostras, contagem de ativações e precedência dos estados. Manter o derivador do dono independente e sem invocar serviço, observação ativa ou Trim.

Evitar outro índice, alocações proporcionais ao comprimento do diário e cache por sessão ou PID. A meta desta unidade é até duas passagens sequenciais e até 2N chamadas de worker_step por árvore. Continuam a existir comparações com as etapas declaradas e iterações sobre Gates, portanto a contagem não prevê latência. Medição temporal e integração permanecem no lote. Se o resultado mudar, restaurar o acúmulo individual preservando os pilotos.

## Provas e resultados

[Piloto](../../../tests/reconstrucao/admin_tree.py) com Python 3.11.6, rustc 1.100.1 edição 2024 e macOS 27.0 arm64. Na raiz, selecionar separadamente `metodo=test_journal` ou `metodo=test_owner` e executar uma vez para cada caso.

```sh
~/.local/share/aether-context-tools/bin/evidence-run /bin/sh -c 'umask 022; exec "$@"' focal python3 -B -m unittest "tests.reconstrucao.admin_tree.AdminTree.$metodo"
```

A fixture começa em eventos já interpretados. `selecao.pilot` inclui o catálogo, o cálculo real da árvore, a época de Health e a explicação, retirando o parser serde e o módulo de testes originais da unidade temporária. O diário conta entradas em iter e IntoIterator, inclusive buscas que param no primeiro elemento. O contador de worker_step precede o corpo real. A amostra numérica distingue PIDs e a sessão mínima preserva a primeira ocorrência nas consultas. Contadores capturados ao sair de tree excluem o pedido posterior de explicação. Não houve Cargo, execução de testes antigos nem controle administrativo.

| Piloto | Red | Green | Refactor |
| --- | --- | --- | --- |
| R165-TREE1 test_journal | 191910.IwrU8YRb | 192001.zF6RADLV | 192026.DRQuOzd5 |
| R165-TREE2 test_owner | 191912.2RjfHeoJ | 192003.sCrfAnP4 | 192027.EiNsXPBz |

IDs com prefixo `run-20261228-`. Cada Red chegou à asserção final de custo com a semântica conferida, saída Rust 101 e unittest 1. Cada Green e Refactor terminou com um caso e saída 0. Todas as árvores passaram de 52 inícios de percurso para 2. Não interpretar 52 como leituras completas quando há encerramento antecipado.

- TREE1 conferiu os 18 IDs na ordem hierárquica, diário vazio e 4.096 linhas irrelevantes. Nesse máximo, worker_step caiu de 73.728 para 8.192 chamadas. Na sequência de 12 eventos caiu de 216 para 24. Collected a 19 ms antes de outro a 11 ms prevalece para a GPU. A primeira saída da janela a 8 ms antes da de 4 ms produz explicação de 11 ms. O reap explícito de áudio prevalece, started e before_cleanup não duplicam In e Out, amostra de outro PID não substitui a da GPU e armazenamento sem In permanece sem observação. Em sessão viva, a saída da janela sem Free mantém Retained.
- TREE2 distingue início isolado do worker de dormência publicada, corte do diário de liberação confirmada e reap do pai de posse da inscrição. Em cinco eventos com dois relatórios da mesma geração, 88 chamadas passaram a 8. O pai fica Released, a inscrição fica Unknown e conserva o último relato Acquired, uma ativação, sem marcos ou amostra. O dono não recebe pedido de Trim por esse caminho. O piloto não valida transporte ou autorização de Trim.

## Implementação revista

No [Admin](../../../interfaces/admin/src/gates.rs), o antigo derive histórico foi repartido entre `Definition::has` 347, que protege etapas explícitas, `Gate::mark` 353, que copia apenas o nome marcado e conta In, `observe` 362, que recebe o worker já separado e conserva a associação da amostra ao PID, e `finish` 389. Este só supre Free após ver os marcos explícitos. Consulta existência antes de ordenar porque a presença independe do horário. A ordenação estável por total_cmp continua antecedendo a devolução.

`tree` 415 e `add` 416 reservam exatamente o catálogo, na ordem anterior. Compartilham collected, fechamento e vigência. O lugar da inscrição sem worker nem etapas históricas é preenchido pelo resultado integral de owner::derive. Não houve alteração do algoritmo de época. No Refactor, a contagem de ativações migrou para mark, a verificação duplicada de In e Free foi eliminada, a busca de fechamento passou a parar após o primeiro e is_live passou a ser lido uma vez.

`explain` 460, nomes 27/47, construtor 72 e consultas 321–335 conservam o contrato anterior. SHA-256 do bloco desde cfg(test) igual antes e depois, `8150d6f308978e6706946914430f2e444c90a774256819c4b67c375f2c876499`. A revisão da árvore avançou a 6cf2f2a7 em paralelo. O recorte não alterou os arquivos de outros agentes.

### Verificação do leitor integrado

Controles R165-ADM1 a ADM5 reexecutados separadamente com CARGO_TARGET_DIR apontando para target da raiz, cargo test --offline --locked -j 1 --manifest-path interfaces/admin/Cargo.toml --test reconstrucao_gates NOME -- --exact. IDs 192117.vWujBBv8, 192124.yGTCe0Ii, 192124.M3mFDGoN, 192124.mPSiQfqw e 192124.BKsmFH0D após run-20261228-. Cada um confirmou um caso, sete filtrados, nenhuma falha. O recibo de sete eventos fornecido pelo dono conserva consumidores 0, 1, 2, 1, 0, 1, 0 e duas gerações. Check do Studio em 192124.hJJJd8Na aprovado, sem abrir a interface. Scanner Admin 192128.bJdRsiHi e revisão 192241.N0pMwxRM com 26 de 354 corpos. Não confundir o número de percursos com latência medida.
