# TDD da observação de alterações de árvore

Plano em 58a3a4a5 segundo [o grafo revisado](revisao_host_events.md). Pilotos independentes de `tests.reconstrucao.host_events.HostEvents` usando rustc em diretório privado via selecao.pilot. O módulo em cópia conserva a tabela, chamadas, callback, new, take e Drop reais. Dublês de dyld, FSEvents, CoreFoundation e pipe permitem observar contagens e sequência sem biblioteca, pasta pessoal, observador ou rede reais.

- R241-HE1 `test_loading_lifetime`. Exigir ausência de abertura antes da demanda. Tratar falha de abertura sem fechamento, seis falhas parciais com liberação e reativação, erros de criação e partida sem reter o dono. Dois usuários vivos compartilham seis resoluções, mas preservam streams separados. Último usuário encerra na ordem stop, invalidate, sincronização, release, liberação de fila e só então dlclose. Forçar duas primeiras aquisições concorrentes e comprovar uma referência retida após a disputa e nenhuma após o fim.
- R241-HE2 `test_coalesced_markers`. Leitura em blocos com sentinelas para ausência de dados, lote de 513, interrupção, EOF e erro final. Um callback com EINTR deve conseguir escrever a marca, sem insistir diante de WouldBlock. Resposta de take booleana e nova drenagem vazia.

Reversão independente. HE1 pode voltar a resolver por cliente mantendo a liberação pareada. HE2 pode reduzir o bloco para um byte preservando a repetição em EINTR. Não estimar queda de tempo por contagem. Não há nova configuração de usuário.

## Registro focal de 29/12/2026

macOS 27.0 arm64, Python 3.11.6 e rustc 1.100.1 edição 2024. SELETOR é o nome qualificado do método em HostEvents, um por execução.

```sh
~/.local/share/aether-context-tools/bin/evidence-run /bin/sh -c 'umask "$1"; shift; exec "$@"' sh "$(umask)" env CARGO_BUILD_JOBS=1 CARGO_NET_OFFLINE=true nice -n 15 python3 -B -m unittest "$SELETOR"
```

- Red HE1 em run-20261229-002708.1mjry429, saída 1. Sem chamada de dlclose após recusa de símbolo na primeira resolução.
- Red HE2 em run-20261229-002714.nI3Su2m8, saída 1. Para 256 marcas houve 257 leituras quando duas bastavam, incluindo o retorno sem dados.

A matriz força a primeira carga simultânea em duas threads com uma barreira na resolução simulada. Conta aberturas de biblioteca, pesquisas, criação de streams e fechamentos separadamente. Duas cargas em paralelo quando ambas começaram sem tabela publicada devem convergir num único dono compartilhado. Havendo dono publicado antes da aquisição, esta deve evitar a nova carga. Cada interessado continua a iniciar seu próprio FSEventStream e a arcar com sua própria fila. O dublê não mede o tempo das chamadas, o custo de page-in nem a liberação física de implementações no cache do sistema.

## Green e Refactor

A primeira tentativa de Green falhou na compilação dos dois pilotos, run-20261229-003249.6xWYg1gD e run-20261229-003251.JBZGW9R9, saídas 1. O recorte do dublê de dispatch também retirava o novo dono Library. Limitar a substituição à declaração extern de dispatch preservou todas as asserções. Não há resultado funcional nesses dois registros.

| Caso | Green, saída 0 | Refactor, saída 0 |
|---|---|---|
| HE1 | run-20261229-003256.uBCzJK35 | run-20261229-003310.zsmeZtWw |
| HE2 | run-20261229-003258.DmwO2UXC | run-20261229-003315.Olbw0iPb |

HE1 alterou Calls::load e acrescentou Calls::open e Library::drop. TreeChanges retém um Arc em vez da cópia da tabela. O mutex protege só a publicação fraca. Não existe retenção da referência dinâmica depois da última saída. O bloco de controle fraco pode permanecer até ser substituído. O handle opaco de dyld não é desreferenciado nem usado para executar código depois da liberação. Send e Sync são restritos ao identificador da biblioteca. O drop próprio de TreeChanges segue encerrando o stream e a fila antes da queda do campo. A refatoração explicitou a soltura do mutex antes de liberar o perdedor. O piloto confirmou duas criações de stream com uma carga e seis pesquisas na reutilização e uma referência forte ao recurso nativo após a corrida de duas aberturas, encerrada ao fim. Reativação após encerramento exige nova resolução. Falhas de dlclose em si não são simuladas e não há tentativa de repetição destrutiva.

HE2 alterou changed e take, preservando o canal e a prioridade dos erros definitivos. Com marcas disponíveis em bloco, 256 demandam duas leituras e 513 demandam quatro, contando o retorno terminal. Interrupção na escrita e na leitura continua a operação. O teste de EOF impede repetição em leitura vazia. Não se atribui limite de iterações a um fluxo alimentado continuamente.

O SHA-256 da seção congelada de tree_changes.rs permaneceu 4a2cd3cea2cf6760fc6eb870e9a985ab8b475512ac6902d4633750c3e0c2307c. Consulta e leitura de evidências com Context Mode, revisão Git com daily. Nenhum teste legado, uma compilação isolada de cada vez. A integração nativa não foi executada.
