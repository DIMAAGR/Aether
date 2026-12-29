# AET-249 · Documentos, concessões e retornos do host

Plano em 78652be7 antes da intervenção. [Revisão e referências](revisao_document_grants.md). Novos seletores em `tests.reconstrucao.document_grants.DocumentGrants`, um por vez sob janela. Comando-base `evidence-run /bin/sh -c 'umask "$1"; shift; exec "$@"' sh "$(umask)" python3 -B -m unittest tests.reconstrucao.document_grants.DocumentGrants.test_NOME`. A montagem compila somente os trechos selecionados com rustc edition 2024 e ajusta visibilidade pub(super) para pub(crate) na raiz temporária. Todos os dados são sintéticos.

| ID e seletor | Instrumentação e aceite |
| --- | --- |
| R249-DGR1 test_persist | save compara os bytes exatos de 128 registros incluindo caminho Unicode e, separadamente, a exclusão de uma concessão transitória. Contar alocações de System somente dentro de persist, no máximo uma alocação inicial para a String. Realocações não integram esse teto. |
| R249-DGR2 test_rollback | TAKE em concessão previamente persistida, erro de save, igualdade integral do registro e de GET_PERMISSIONS antes e depois. Falha de RELEASE mantém o mesmo estado. Sucesso posterior atualiza horário e modos. |
| R249-DGR3 test_modes | Somente diagnóstico. Pedido conjunto READ e WRITE com apenas READ restaurado. Observar código e modos, preservar recusa de WRITE isolado e bit inválido. Não alterar a semântica sem decisão de compatibilidade. |
| R249-DGR4 test_refresh | Contar consultas por método e UID no dublê. Quatro APIs, três estados anteriores, duas respostas possíveis após atualização. Exigir uma consulta quando não ocorre atualização, duas quando o estado pode mudar. Conferir resultado, número de atualizações e ausência de redução da autoridade. |
| R249-DGR5 test_callbacks | Somente diagnóstico. document_chosen e settings_left com topo, coberta e token ausente. Contar chamadas simuladas de hand_over e resultados enfileirados. Preservar atualização de escolhas, retorno da fonte, destino coberto e rejeição de callback repetido. Não abre painel nem cria arquivos. |
| R249-DGR6 test_entropy | No diretório temporário privado do piloto criar um arquivo próprio. Tabela de 128 persistidos nega antes de entropy. Com dois transitórios, falha injetada preserva o vetor inteiro e ordem. Sucesso posterior substitui o primeiro transitório. Nova escolha do mesmo arquivo une modos e evita nova aquisição. |

DGR1, 2, 3 e 6 usam os métodos reais de Documents, Reader, Writer e leitura de URI, respostas locais e entropy sintética. DGR4 extrai os próprios consumidores e substitui os métodos do provedor por contadores. DGR5 usa a lógica real de entrega e callbacks, com seleção e efeitos externos simulados. Não mede custo de disco ou desempenho do aplicativo, não valida o gerador do host e não equivale ao Android diferencial.

Reversão por recorte se mudarem formatos, cota, precedência de erros ou possibilidade de atualizar concessões vigentes. Não tocar nos testes congelados ou nos critérios centrais. Acesso persistente e retornos tardios dependem de decisão antes de alterar o comportamento visível.

## Resultado de 28/12/2026

macOS 27.0, rustc 1.100.1 (20ddd0171). Execução com `nice -n 15` antes de python3 no comando acima. Diretórios privados com prefixo `run-20261228-`. Cada Red saiu com 1 pela asserção correspondente. Green e Refactor retornaram 0, um teste por execução.

| Caso | Red | Green | Refactor | Observação |
| --- | --- | --- | --- | --- |
| DGR1 | 232117.C6kXRo6a | 232146.ZnpogghH | 232205.dk2RrqEH | 129 alocações para 128 linhas antes, depois somente a inicial do destino. Igualdade de bytes com Unicode e omissão de linha transitória. Não mede realocações. |
| DGR2 | 232124.szDTTzXr | 232146.81RY4quo | 232208.h60oZOp8 | Horário originalmente 7 passou ao horário da tentativa falha. Agora o registro e os bytes de GET_PERMISSIONS permanecem intactos após falha de TAKE. RELEASE falível e gravação posterior bem-sucedida preservados. |
| DGR4 | 232124.HbOI4U22 | 232147.9CUbM7ju | 232208.6UZqRNlJ | Dez leituras excedentes em 24 situações passaram a zero. Todas as atualizações exigidas e a consulta após mudança foram preservadas. |
| DGR6 | 232125.Ipc9Xx75 | 232148.itGjAe8M | 232209.TGGneX4C | A falha de entropy removia a primeira concessão transitória. Após o corte, igualdade completa do vetor e nenhum pedido de ID em cota totalmente persistida. Substituição após sucesso e reuso por caminho conferidos. |

`persist` usa writeln! na mesma String. `index_of` centraliza a resolução usada em find e grants. A gravação recebe empréstimo imutável da tabela, portanto o índice identifica a mesma entrada na reversão de persisted e since. O rollback é de memória da autoridade, sem inferência de atomicidade do provedor externo de save. `grant` mantém a posição candidata até a geração do ID e preparação da URI. Os quatro métodos especiais de grants.rs ainda consultam novamente a decisão depois de refresh_choices, inclusive em aprovação de fonte que pode ter sido revogada.

DGR3 e DGR5 permaneceram propostas de diagnóstico sem execução. Nenhuma mudança na semântica de modos mistos, callbacks, estado da Activity ou configuração do usuário. Sem Cargo ou testes de produto, integração, legado ou diferencial. RTK via daily para revisão, estado e tamanho da mudança. Context Mode para localizar os arquivos e consumidores, contar métodos e resumir trechos alterados. Leituras diretas para conferir os originais, adaptar a montagem e validar saídas breves. Sincronização central, sem estimativa de economia baseada no tamanho do índice.

## Plano adicional aprovado · DGR3 em 45693345

A decisão registrada na [revisão da tag android-15.0.0_r1](revisao_document_grants.md) substitui o diagnóstico inicial de modos mistos. Antes de modificar o produto ampliar test_modes. A prova deve exigir EX_SECURITY para TAKE conjunto sobre READ restaurado, WRITE restaurado ou falta de elegibilidade. Confirmar estado integral sem alteração, inclusive since, modes, persisted, resposta serializada e zero chamadas ao armazenamento. Preservar os sucessos READ, WRITE e ambos quando concedidos, incluindo combinações com um subconjunto salvo anteriormente. Modos zero, desconhecidos ou com bits extras conservam EX_ILLEGAL_ARGUMENT. Não alterar RELEASE nem os callbacks. Reverter a guarda se surgir aceitação indevida ou mudança dos sucessos. O comando individual usa nice -n 15 e a mesma montagem já descrita.

### Ciclo DGR3 e comparação pendente

Em macOS 27.0, rustc 1.100.1, saída de `run-20261228-232430.N05ooJOC` igual a 1. Para TAKE de ambos após READ restaurado o piloto viu sucesso, alteração do registro e da resposta GET e uma chamada a save. A guarda de inclusão de todos os bits produziu Green em `232437.hdJF5WCw`. O Refactor persiste a máscara verificada diretamente. `232442.OCMXrkhp` terminou com saída 0, assim como o Green, um teste por processo. Nenhum outro método de produção alterado neste complemento.

O [procedimento da fixture própria](../../../tests/fixtures/document-grants/README.md) e o [comparador](../../../tests/differential/document_grants.py) foram preparados em arquivos novos, sem execução. Permanecem pendentes compilação, assinatura, captura do Android de referência e do Aether, verificação de restauração por instância, comparação e revisão de logs do lote. Reinício frio restrito ao AVD descartável da futura fase autorizada. Nenhum dispositivo acessado, nenhuma bateria iniciada. O resultado local de DGR3 não antecipa a classificação diferencial. DGR5 e HOF5 continuam fora do recorte.
### Compilação focal e validação do comparador

Passagem posterior na mesma revisão de trabalho. O plano original de DGR3 e as restrições de assinatura e execução no dispositivo continuam valendo. JDK 25 (232830.vbhx3O0p), Android SDK 35 e Build Tools 36.1.0. Sintaxe shell 232830.03Kg6TKU e entrada do comparador 232830.cleqy8xv. Em 232837.UkqLPtaV, `sh tests/fixtures/document-grants/build.sh` recebeu o caminho absoluto de um APK temporário inexistente em laboratório privado, com Java limitado a 384 MiB e dois processadores. Compilação, `unzip -t` e `zipalign -c -P 16 4` passaram. SHA-256 do APK sem assinatura `6da44bf4291889aa72c5bf88cd7df0ef00bdbbc0d861a0a3e55f72318daccaf8`. Removido ao terminar. Este hash não identifica o futuro APK assinado.

DGR7 em `tests.reconstrucao.grant_captures.GrantCaptures.test_evidence`. As doze capturas sintéticas nominalmente válidas passaram. Uma fase por symlink também passava indevidamente no Red 232926.HZ19Uevq. Green 232939.t9fNlwRQ e Refactor 232954.lVLzaPb4 passaram exigindo reprovação da substituição e de status ruim, instância repetida, autorização incorreta, marcador duplicado, dois diagnósticos fatais, hash divergente e arquivo ausente. O comparador supõe diretórios já encerrados e imutáveis. Não fornece proteção contra corrida de escrita durante a análise nem substitui a verificação dos demais logs. Nenhum resultado diferencial real foi produzido.
