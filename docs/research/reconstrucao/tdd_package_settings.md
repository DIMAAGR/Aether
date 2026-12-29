# AET-247 · Controles locais de package/settings

Plano anterior ao corte. [Revisão por método](revisao_package_settings.md). Cada piloto é um executável de processo único construído em um diretório privado, sem Cargo ou boot. Repetir separadamente com `~/.local/share/aether-context-tools/bin/evidence-run /bin/sh -c 'umask "$1"; shift; exec "$@"' sh "$(umask)" nice -n 15 python3 -B -m unittest tests.reconstrucao.package_settings.PackageSettings.test_abi` substituindo apenas o nome do método.

| Caso | Método | Contrato e medida |
| --- | --- | --- |
| R247-PKS1 | test_abi | Sem bibliotecas, ABI estrangeira e ARM somente no split. Nenhuma enumeração alocada em Inventory e nenhuma String só para selecionar a ABI. |
| R247-PKS2 | test_libraries | Base e dois splits, armazenado, compactado, alinhamento, último inválido e nenhuma cópia. Somente a alocação do resultado de três itens. |
| R247-PKS3 | test_roster | Texto exato de android, sandbox e aplicativo de sistema DE, ambas as identidades, conflito e espaços. No máximo duas alocações iniciais por linha além do acumulador pré-reservado. |
| R247-PKS4 | test_records | Executar cauda de files, decodificação ABX, restrições e lista. Duas leituras named_records no mesmo packages. Versão, SDK, UID e diretório adulterados continuam recusados. |
| R247-PKS5 | test_domains | Um hash por nome, desempate Aa/BB e recusa de duplicatas antes da mutação. Verificar ordens independentes e IDs. |
| R247-PKS6 | test_stamps | Horários distintos de instalação e update, preservação de ut anterior, ordem de domínio e colisões. Não repetir busca de APK por nome no vetor já indexado. |

Os medidores contam chamadas ou alocações em regiões delimitadas. O tempo de execução integrado e o custo de disco não são inferidos. Em caso de regressão, reverter o recorte correspondente e manter as provas para investigar.

## Evidências de 29/12/2026

macOS 27.0, rustc 1.100.1, edição 2024. A base 9d74936e avançou para edec7810 sem diferenças nas fontes do recorte. Logs em `run-20261229-` mais o identificador. Red tem saída 1 na asserção de custo. Green e Refactor têm saída 0, um seletor por vez.

| Caso | Red | Green | Refactor | Medida antes → depois |
| --- | --- | --- | --- | --- |
| PKS1 | 010529.Z0lneKiM | 010836.6g07fsPE | 010931.MXQ4yZIV | 2 alocações e 1 crescimento → 0 e 0 na seleção. Duas chamadas a Inventory::abis incluindo a validação seguinte → 0. |
| PKS2 | 010530.05iyHg8A | 010837.G2qMtIrp | 010932.TSFzv1lu | 6 alocações e 1 crescimento → 1 e 0. |
| PKS3 | 010540.57pxcfe9 | 010837.OWhS4DpO | 010932.t9kHx5L0 | 15 → 6 alocações iniciais no conjunto de três linhas. |
| PKS4 | 010726.YQsH5D1G | 010838.qUqafif4 | 010933.IwzTtycG | 4 → 2 chamadas a named_records sem contar a leitura distinta das restrições. |
| PKS5 | 010541.CDYwQ61n | 010839.pBMIajYi | 010933.GvUgx4FS | 20 → 6 hashes de nomes para seis entradas. |
| PKS6 | 010718.0WJc4Ww1 | 010839.kIzoqz2z | 010934.JTPMF7v3 | 12 → 6 chamadas a ImageApk::name na criação e 12 → 6 na atualização. |

Três falhas de montagem anteriores ao Red correspondente. 010530.mOEABBno referenciou temporários de inteiros, 010531.aOqvdbAH isolou label fora da visibilidade original e 010716.6bty5V7S deixou named_records sob condição de feature no piloto. Corrigidas as durações, a visibilidade e a inclusão no executável independente, sem alteração das asserções. No Refactor o piloto compilou também os adaptadores dos recortes anteriores e conferiu a injeção de tempos de referência. O controle extra de callback foi incluído após Green. Ele comprova preservação e não tem Red de custo próprio.

## Corte e limites das provas

* Em `initial.rs`, `Application::abi` e `guest_abi` emprestam o rótulo estático de ARM. `Scan::document` converte em String só no estado próprio do app. `Application::extracted_libraries` usa `select_libraries` com acumulador único local. A função passada não deve publicar nem extrair enquanto houver entradas por validar. O dublê de inventário reproduz a enumeração por vetor e conta chamadas. Os metadados dos arquivos e o resultado da inspeção do manifesto são sintéticos. `app_abi` e `copied_libraries` mantêm o formato de chamada dos testes congelados sob cfg(test).
* Em `settings.rs`, `system_row` formata a identidade no destino e usa diretório e folha emprestados. Permanecem a alocação de seinfo e a da linha. O piloto não mede a construção da lista inteira nem o custo do digest. `PackageRecords::read/from_rows/state/list` separa as duas projeções da mesma instalação. `package_state` continua abrindo um ABX por consulta avulsa. A entrada avulsa de `package_list` só tem consumidores congelados em system_profile e fica em cfg(test), conservando a ordem de leitura das linhas e da conversão de alvo. `Product::files` mantém o mapa até construir a lista. Isso prolonga a retenção do primeiro mapa durante a projeção de ApplicationInfo, sem cache global ou retenção após a operação. O piloto usa o leitor real e a cauda de files com um único app, lista sem sistema e digest simulado que exige roster vazio. Não verifica o resumo da imagem real.
* Em `domains.rs`, `state_hash` recebe o hash de nome de `Domains::add`. `Domains::write` consome o conjunto ordenado por (hash, nome), com mais um inteiro por chave e sem o vetor de ordenação final. A sonda captura eventos de Document, verifica a ordem, os UUIDs e a imutabilidade na recusa. A quantidade de hashes anterior depende do algoritmo de ordenação da biblioteca Rust.
* Em `initial.rs`, `scan` reserva entradas segundo a cardinalidade da imagem. `Product::files`, `updated`, `Scan::fresh_document` e `document` passam a usar `InstallTimes::stamp` com a referência da mesma linha já selecionada. `PackageTimes` separa a leitura dos tempos conhecidos da fonte de comparação histórica congelada, que recebe só o nome. Não há busca pela imagem depois do domínio. O acesso a ut antigo ainda acontece depois da atribuição do domínio, inclusive na falha por linha ausente. O piloto usa a parte de ordenação e escolha do escritor real com tabelas e domínios simulados, emite triplas pequenas para comparar horários e ordem e não cobre serialização de assinaturas.

Conferência por Context Mode contra edec7810 dos blocos de teste e da comparação histórica. Prefixos SHA-256 preservados em settings.rs 3501642782f3ee1f, initial.rs bf408bf9d3196e3d, 30c622f8f03411cb, 793879db95bce6b5 e 3b86b9056bcbf552, domains.rs 7841dcbcb7422c1b. Diff --check limpo. RTK para estado e resumos, consultas agrupadas MCP nos arquivos e consumidores, processamento de chamadas e comparação de blocos via ctx_execute, leitura direta para completude e edição. Os logs focais são curtos e foram conferidos diretamente. Sem indexação adicional, Cargo, testes congelados, diferencial, validação de imagem ou boot nesta unidade. Integração e sincronização pelo coordenador.
