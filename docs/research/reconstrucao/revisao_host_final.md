# AET-241 · Fronteiras finais de integração macOS

Recibo local `023218.FQboRuW1`, revisão conferida `50dad60e`. O recibo contém 6.781 linhas de método e 144 pendências gerais. Outros cinco métodos têm o nome pending e decisão de preservação. A interseção dos oito caminhos solicitados com o estado pending produziu **18 origens**, conferidas por arquivo, linha, coluna e nome na fonte ativa. São 188 sítios sintáticos, sete grupos de repetição com 27 ocorrências, 12 macros, 26 sítios em laços e três marcados como espera. Os grupos não representam 27 efeitos duplicados. Todas as decisões abaixo são de preservação. Não houve execução de código nativo, benchmark, aplicativo, comando de rasterização ou teste.

## Fluxos de produto

Os caminhos são relativos a `src/`. A coluna de origem conserva inclusive os homônimos sob cfg. As observações descrevem a implementação e as hipóteses a verificar, sem certificar comportamento do kernel ou de um bundle instalado.

| Origem | Método | Contrato, custo e decisão |
|---|---|---|
| platforms/macos/app_launcher/icon.rs 10:15 | write | `app_launcher.rs` 69–96 cria Resources somente na construção privada com imagem. Escrita exclusiva da origem, processo selado com ambiente limpo, estado e limite de 8 MiB, leitura do PNG, assinatura e dimensões 1024 × 1024 antes da emissão de icns/ic10. As duas recusas InvalidData, em 28 e 34, pertencem a estágios diferentes com retorno imediato. Os dois grupos detectados são a conversão e o Err envolvente. Preservar ambos. |
| platforms/macos/fd_events.rs 442:8 | ReadQueue::as_fd | Empréstimo do OwnedFd de 268 pelo tempo de self. Sem dup, close ou espera no adaptador. `process.rs` 77, 151 e 294, `session_control.rs` 255 e `subsystems/linux/timerfd.rs` 46 usam esse acesso em contextos próprios. Preservar a posse durante observação e a separação entre emprestar e armar timer em 448. Não confundir com as_fd 549 já revisado. |
| platforms/macos/runtime.rs 6:8 | root sem bundled-runtime | Referência ao caminho registrado na compilação. Sem consulta recorrente ao processo. Manter separado do modo instalado. |
| platforms/macos/runtime.rs 11:8 | root com bundled-runtime | OnceLock inicializa a partir do executável canônico, dois ancestrais e Resources/Runtime. As duas chamadas parent representam níveis diferentes. A primeira inicialização pode falhar e os demais consumidores compartilham a mesma raiz. `core/app/activity.rs` 5 reexporta runtime_root para a entrada do processo e 215 deriva essentials. Preservar inicialização antes da contenção e não buscar código em HOME ou cwd como alternativa. |
| subsystems/environment/manifest.rs 198:12 | Manifest::splits | Fatia emprestada dos pares em ordem ou vazia em registros antigos. `core/app/activity/visual/container.rs` 389–405 compara digest da base, cardinalidade e sequência. A cópia de 407–410 atende à publicação, não à consulta. Preservar o empréstimo e não confundir com o parser splits 390. |
| subsystems/environment/manifest.rs 309:12 | Details::take::list | Exige array e limita a 32 antes de validar cada elemento. Move strings aceitas, recusa ao primeiro item inválido. Lineage e signers têm conteúdo hexadecimal, ABIs têm gramática diferente. A relação de capacidades com a linhagem em 350–361 depende de ordem e cardinalidade. Não reaproveitar validação entre listas nem confundir com list 225 do escritor. |

### Limites da preparação de ícone

A consulta de comprimento e a leitura do raster são operações distintas por caminho. O limite anterior à leitura depende de a pasta continuar privada e de o arquivo permanecer estável. A checagem de assinatura e bytes de dimensão não é uma validação integral do PNG. O erro de escrita inicial em 17 ocorre antes da limpeza local e uma falha de remoção em 45–48 pode tomar precedência sobre o erro da conversão. O chamador tenta remover a árvore de recursos antes de seguir com o ícone padrão. Se essa remoção falha, propaga o erro. Apenas o sucesso insere a referência no plist. Assinatura e verificação do launcher são operações posteriores distintas.

Uma prova futura deve usar fluxo de bytes e resultado sintético do conversor, simular crescimento durante a leitura, recusa de criação exclusiva, escrita interrompida e erro na limpeza. Medir quantos bytes entram antes da recusa e verificar que não há referência a ícone incompleto. Não aplicar uma troca de leitor ou de precedência sem testar os diagnósticos. Nenhum launcher pessoal é necessário.

## Publicação de memória

`platforms/macos/memory/mod.rs` 24–25 seleciona jit por feature. `Reservation::load` em `memory/reservation.rs` 84–125 valida intervalo, posição relativa, tamanho e sobreposição. Só envia a publicação executável pelo ramo habilitado. O registro em loaded vem depois do sucesso. A reserva possui o destino, enquanto Source possui uma área temporária diferente. Reavaliar limites na fronteira unsafe não é trabalho dispensável.

| Origem em platforms/macos/memory/jit.rs | Método | Contrato, custo e decisão |
|---|---|---|
| 37:22 | publish | Comprimento positivo, página, alinhamento e soma verificada antes do mapeamento. A escrita precede a substituição por cópia. Código de proteção devolvido pelo remapeamento e consulta independente da região têm papéis diferentes. A consulta confere faixa, marca e proteção efetiva. O código aborta na quebra da invariante após a substituição. Só depois vem manutenção de cache. Não reutilizar observação anterior à substituição nem deduzir W^X apenas da representação textual da proteção. |
| 75:8 | Source::map | Alocação anônima privada temporária com marca do mecanismo. Falha transforma o erro em diagnóstico, sem alternativa permissiva. Preservar aquisição por publicação e posse única. |
| 106:8 | Source::drop | Libera a origem nos retornos normais e de erro com o dono já criado. A cópia de destino tem vida separada. Falha de desmontagem leva a aborto. Não declarar limpeza por destrutores em caminho de aborto. |
| 141:4 | write | O pedido empresta dados e destino somente no intervalo da chamada síncrona. Arma o estado local da thread antes do callback e limpa após o retorno inclusive em recusa. A segunda limpeza cobre o caso de retorno sem consumo. |
| 165:15 | copy_into_jit | O callback consome a autorização da thread antes de comparar o contexto. Sem pedido correspondente retorna EPERM. A escrita contratada exige origem e destino válidos sem sobreposição. Preservar ausência de pânico e de trabalho adicional nessa fronteira FFI. |

A representação textual da proteção em publish 57 pode ter custo dispensável. Seria preciso comprovar equivalência de todos os estados da proteção observada e efetiva com uma comparação tipada antes de propor mudança. Não retirar consulta, validação ou abortos. Para uma prova futura de fluxo usar somente estados abstratos de reserva, confirmação, erro e descarte, sem obter memória executável. Não contar esses estados como comprovação de W^X.

## Medição e auxiliares sob teste

`memory/mod.rs` 34–35 requer test e aet-103-benchmark. O caso de 231–265 é explicitamente ignorado e requer seleção própria. A matriz declarada distingue tamanhos, estratégia, modo e rodada, exige páginas de 16 KiB e omite modo individual acima de 256 KiB. A configuração admite selecionar só um tamanho acima desse teto com modo individual, situação em que o laço não gera amostra. O consumidor deve exigir presença das operações esperadas e não aprovar por status apenas.

| Origem em platforms/macos/memory/publication_benchmark.rs | Método | Contrato, custo e decisão |
|---|---|---|
| 22:4 | cpu_time | Mede usuário e sistema do processo em microssegundos, após conferir sucesso da coleta. São dois instantes diferentes e não tempo de uma thread. |
| 33:4 | code_image | Insumo sintético externo ao intervalo cronometrado, conferido por tamanho e alinhamento após leitura. Esses critérios isolados não atestam conteúdo nem procedência. A prova depende da fixture própria e de sua cadeia de geração. |
| 41:4 | call | Fronteira nativa condicionada à vida da reserva e ao conteúdo e ABI previstos pela fixture. O checksum posterior não substitui essas pré-condições. Não executar na revisão. |
| 59:4 | emit | A macro produz a linha com estratégia, parâmetros, duração, checksum e CPU. Zero sítios comuns no scanner não significa custo zero. Saída faz parte do contrato do consumidor. |
| 74:4 | benchmark | Cinco grupos com 23 ocorrências. Seis pontos de início, seis de elapsed, seis conversões em nanos, duas amostras de CPU e três acessos à base. Manter as fronteiras de medição e o escopo dos workers. Os 26 sítios em laço pertencem a este método. |

O total de publicação em 119–128 soma tempos de reserva e publicação. Seu checksum é calculado a partir do tamanho esperado, antes da confirmação de execução em 131–137. Não aceitar essa linha sozinha. A amostra concorrente engloba criação, barreira e joins, e a reserva permanece viva até os joins. A amostra de CPU abrange também emissões intermediárias e liberação. Não tratá-la como custo isolado de publicação e não comparar amostras de estratégia ou modo distintos sem identificá-los. Uma prova futura do leitor pode usar linhas sintéticas ausentes, truncadas, fora de ordem e com divergência de operação, sem rodar o produtor.

| Origem | Método | Contrato, custo e decisão |
|---|---|---|
| platforms/macos/iosurface_hub/reconstrucao_posix.rs 5:4 | owned | `iosurface_hub.rs` 1342–1343 inclui o auxiliar apenas em teste. O processo criado pelo próprio teste transfere a coleta a SpawnedProc pelo PID que acabou de obter. O drop de Child não equivale à coleta. O caso de 15–45 distingue status preservado, timeout, nova observação e ECHILD. Preservar a fonte de identidade e o único responsável. Não inferir coleta bem-sucedida de qualquer erro. |
| interfaces/cli/profile/reconstrucao_profile_cli.rs 5:4 | args | `profile/mod.rs` 21–22 inclui o auxiliar apenas em teste. Divide frases artificiais em palavras e materializa os argumentos das provas de erro sem eco, compatibilidade lab, gramática tipada e despacho Core sem fallback. Esse custo pertence à montagem da prova. Não representa parsing de quoting, argumento vazio ou bytes não UTF-8 pela CLI real. |

## Rastreabilidade

RTK por daily para revisão e estado dos oito arquivos. Context Mode local por escopo da árvore, processamento do recibo, conferência das posições com as fontes originais e inspeção dos grupos em call-inventory-local.tsv. Os dois módulos de prova sem retorno na pesquisa agrupada foram identificados pelo recibo, seus módulos pais e as fontes locais. Sem indexação concorrente ou estimativa de economia. Nenhuma alteração em produto, testes ou ledger, nenhum contrato novo de configuração ou integração com Settings.
