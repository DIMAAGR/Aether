# AET-250 · fachadas de evento, cadência, serviço e cena

Plano em 400d877a antes dos Reds. Seguir [a revisão por método](proxima_display_400d.md) para 590, 605, 585 e 592. Deixar 593, a autoridade de foco do compositor, os dois arquivos locais de apresentação e as melhorias de custo de Scene fora da primeira redistribuição. O Red de cada caso exige primeiro o controle comportamental na origem, depois falha se a responsabilidade ainda não estiver no destino. Não é alegação de regressão no contrato anterior.

| ID | Método de display_split.DisplaySplit | Controle em piloto inerte |
|---|---|---|
| R250-DVIEW1 | test_message | Protocolo real, offsets e padding de Motion, limites e sobrescrita de eixos, resposta truncada e ordenação temporal |
| R250-DVIEW2 | test_pulse | serve, cadência e retirada do emissor com relógio e fila dirigidos, prioridade da revogação, outra sessão, EINTR e pulso vencido |
| R250-DVIEW3 | test_callbacks | Service real, Writer e Reader reais, App falso mede watch/forget/send, troca da máscara, morte, falha, cache por consulta e drenagem |
| R250-DVIEW4 | test_cycle | Scene real e montagem DS, janela latched, update anterior válido, ciclo físico e relativo, não publicação de camada ou canais |

Pilotos avulsos com selecao.pilot em diretório temporário privado. Nenhum worker real, aplicação, GPU ou Binder. Não tomar o estado latched como prova de foco de SurfaceFlinger. Os testes congelados permanecem fora da execução. Ajustar somente montagens novas DS, DT2 e geometria de sessão após autorização. Não reescrever histórico nem alterar expectativas. Reverter por origem com a montagem correspondente.

## Execução focal

macOS 27.0, rustc 1.100.1 (20ddd0171 2026-11-25), edição 2024, um processo por vez, com ausência de Cargo, disco acima de 2 GiB e memória livre acima de 25% antes de cada chamada. Comando por seletor qualificado, guardando stdout, stderr e status em logs privados run-20261229-<ID>.

```sh
~/.local/share/aether-context-tools/bin/evidence-run /bin/sh -c 'umask "$1"; shift; exec "$@"' sh "$(umask)" env CARGO_BUILD_JOBS=1 CARGO_NET_OFFLINE=true nice -n 15 python3 -B -m unittest "tests.reconstrucao.$seletor"
```

| R250 | Red, status 1 | Controle confirmado antes do Red estrutural |
|---|---|---|
| DVIEW1 | 040216.HiC3F4zj | Todas as posições em 1 e 16 ponteiros, rejeições de 0 e 17, respostas Finished e Timeline |
| DVIEW2 | 040218.yQbEoKr6 | Fila sintética com EINTR, dois pedidos, zero emissões com revogação simultânea, outra saída com um registro de 216 bytes no pulso 3 e fechamento observado pelo alias |
| DVIEW3 | 040219.DfqpNaH2 | Um cálculo de Hz até mudança efetiva, segundo após mudança, callbacks [3,7] e depois [7], drenagem completa apesar do primeiro erro |
| DVIEW4 | 040220.BEaaghmv | Rejeição de ambos os ciclos com mesmo Arc de janelas e mesmo latch, sem mutação parcial, ocultação válida posterior observada |

A primeira falha dos quatro foi a existência de cada monólito. DVIEW2 extrai a lógica de espera e de desligamento com dois estados independentes em memória e não prova comportamento de descritores nativos, fila do kernel, concorrência entre workers ou cotas reais. DVIEW3 usa dublê para a aplicação e transporte com bytes Binder reais. O contador de Hz é um indicador local de chamada a write_display_info. Não mede tempo por quadro.

## Resultado da redistribuição

Produção em 08e473cb, sem diferenças nessas origens desde o Red. Os quatro sufixos a partir de cfg(test) mod tests, o get condicionado de Coords e a prova avulsa de acquired_limit foram comparados literalmente com HEAD em ctx_execute. Nenhum arquivo tests.rs movido ou editado. A fachada de DisplayManager mantém malformed, unanswered e finish com Refusal para evitar uma dependência de volta de callbacks para projection. Em Scene, drawn ficou visível dentro de scene para os testes antigos. Em input_message, field é importado apenas sob teste na fachada. A cadência e os canais preservam o mesmo ancestral de visibilidade de antes.

| ID | Green | Refactor | Mudança de montagem |
|---|---|---|---|
| DVIEW1 | 040359.1CaqjUF8 | 040454.JUjFD9KY | Fachada inteira por path |
| DVIEW2 | 040415.rsfFIvMV | 040455.23nvRHfT | Corrigido E0433 em 040402.YAbznbjz, retirada da visibilidade relativa de event apenas ao extrair no crate raiz |
| DVIEW3 | 040403.RmIDbxnC | 040456.uBlqorKq | Fachada inteira por path |
| DVIEW4 | 040403.uXJ3L5eb | 040457.aJt64G40 | Filhos de cena copiados para o temporário DS, contador de submissões em producer |

Todos os Green e Refactor acima retornaram 0. Repetições individuais afetadas, status 0, mesmo comando com os seletores a seguir.

- display_timing.DisplayTiming.test_callbacks em 040458.NfcnQyY2 lê callbacks.
- display_scene.DisplayScene.test_dialog, test_windows, test_merged e test_null em 040458.C51HW23A, 040459.NJ451UGS, 040459.rnV5Px1L e 040500.jyzFHE5O.
- window_session.WindowSession.test_overlay, test_gravity e test_dialog em 040501.3tY7xHJk, 040501.OnDAeudY e 040502.NVTiK4Lp usam as funções reais de geometria extraídas com a visibilidade relativa ajustada.

## Plano separado de redução de consultas de cena

Aplicar apenas após o corte físico e novos Reds, sem cache entre operações. Usar o mesmo instrumento COMPS da montagem DS, que substitui Ord de LayerId por comparação do inteiro com um contador. Em árvore com uma entrada, consultar uma chave presente custa uma comparação. Inserir o primeiro item em mapa vazio não precisa comparar chaves. Usar consultas de controle para demonstrar sensibilidade. O total de comparações não representa tempo, nem conta o acesso direto ao metadado. A ausência de releitura do metadado requer conferir o caminho de código e consultar os valores novamente após cada mutação.

- R250-DVIEW5, test_anchor. Comparar com oráculo anterior para ausente, morto, proprietário, autoridade de janela, submissão independente e retirada. Medir também o fallback negativo. Objetivo uma comparação no lugar de duas no caminho não privilegiado. Nunca devolver uma referência de propriedade por ser apenas âncora.
- R250-DVIEW6, test_producer. Rever window_producer e producer_layer no mesmo empréstimo. Um get no lugar de dois e uma leitura de PID a partir de bytes exatos. Provar equivalência ao predicado de identidade anterior e ao direito adicional de enviar. Alterar metadados, vida, retirada, canal histórico, tipo e proprietário no mesmo ID. Recusar PID zero e comprimentos inválidos. Não fundir autorização de configure_blast com submissão.
- R250-DVIEW7, test_child. Passar UID opcional ao construir. Zero comparações por inserção em árvore vazia. Confirmar campo attached_to_display de raiz privilegiada, filho solto e filho com pai. Manter regras de pai dono ou janela autorizada e prioridade das recusas de existência, propriedade, flags e capacidade. Não tocar caches nem inserir antes do aceite.

## Resultado de custo e autoridade

Mesma preparação e comando por seletor, com display_split.DisplaySplit como prefixo. Red status 1 após controles funcionais e Green e Refactor status 0.

| R250 | Red | Green | Refactor | Comparações de chave na fixture |
|---|---|---|---|---|
| DVIEW5 | 040827.Sj13QIXt | 040859.Vjkc6U9r | 040915.1UmcE6BL | máximo 2 → 1 em 48 combinações de âncora |
| DVIEW6 | 040830.ZstIjRcS | 040902.aN2TDCbj | 040920.CndK64F7 | máximo 2 → 1 em 256 consultas ao produtor da janela |
| DVIEW7 | 040830.1gnHpzyh | 040903.mvCqf7oZ | 040923.SYyyQbzU | primeira inserção 1 → 0, controle positivo de duas consultas após a inserção |

- scene/layers.rs 15–43. live devolve a referência viva ou Missing. owned ainda exige o proprietário exato. anchor aceita o próprio dono ou verifica a exceção de janela sem delegar outra operação e sem segunda busca.
- scene/layers.rs 58 e scene/producer.rs 7–20, 67–80. window_producer usa a referência local para verificar autoridade, ler identidade com producer_pid e aplicar accepts_submission. O mesmo par é usado por producer_layer e may_submit no fluxo de envio. O PID deve ter quatro bytes little endian e ser diferente de zero. Mudanças no mesmo ID entre chamadas ficam visíveis. producer mantém o teste de identidade sem exigir que o produtor ainda possa enviar. A chamada anterior para PID zero continua sem ler metadados. Não há nova retenção ou nova regra na via de configuração.
- scene/layers.rs 183, 206 e 226. create_child passa Some(uid) e create passa None a insert. A colocação inicial só anexa à tela raiz sem pai e sem UID de aplicação. A condição de pai conserva autorização de envio seguida de fallback de posse, inclusive em erro. O caso medido é o lookup após a inclusão. Não há medição que justifique alterar aqui o caminho do pai ou manter índice de contagem por dono.

Após Refactor, novamente status 0 em DVIEW4 040924.hY9KzWfy e DS1–4 respectivamente 040924.EAjPdjYz, 040925.8lAIaHaq, 040925.7yTTnK9W e 040926.zPB0Tp9w. As 27 execuções positivas das duas partes foram conferidas por ctx_execute, uma prova em cada log, sem ocorrência de panic, fatal, SIGABRT ou warning. A execução com stderr esperado do dublê de callback é um controle de recusa. O custo aqui é número de comparações, sem inferir economia de tempo, memória ou energia.

Consulta por escopo da árvore e inspeção das linhas exatas de edição. RTK/daily nas conferências Git e evidence-run sem filtragem. A leitura de stats após mudanças mostrou 4604 de 4608 elegíveis. A sincronização e a verificação geral pertencem à coordenação. Cobertura de índice não demonstra proporção de leituras nem compressão deste recorte.
