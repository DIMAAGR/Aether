# AET-241 · Binder, Display, host e instrumentos manuais sobre d2642f2a

29/12/2026, fase 3, macOS 27 ARM64, rustc 1.100.1, Python 3.11.6. Recibos com prefixo run-20261229-. Compilação serializada com uma vaga, sem incremental. 1.151 seletores registrados após 47 adições. Inscrição não significa execução de bateria.

## Decisões

- [Binder](tdd_binder_owners.md) preserva o proprietário da autorização e da identidade em seis cortes. As chamadas ao serviço do host atravessam o nível novo de autorização. O piloto de serviços que montava o hash de Bundle precisou localizar o novo produtor.
- [Display](tdd_display_owners.md) separa sete origens. Adiar a procura de slot livre enquanto há um slot reutilizável. Preparar o quadro uma vez no caminho de recuperação e conservar a recomposição pela CPU. O contador focal não mede FPS.
- [Volume, arquivos, limites e execução](tdd_host_owners.md) separam seis origens. Reutilizar a listagem sem compartilhar o cursor de aberturas independentes. Conferir o endereço da escrita e o erro antes de publicar a posição. A prova com arquivo real complementa o contador de consultas.
- [Instrumentos manuais](tdd_manual_evidence.md) recusam reuso de captura, falha fatal após sucesso e pares de medição incompletos ou sobrepostos. Não iniciam coleta nem habilitam configuração de runtime. A avaliação de Settings não identificou opção nova de usuário.
- Próximos caminhos preparados em [Activity](authority_fila_d264.md) e [rotas diretas e provedor web](presenter_fila_d264.md). Não confundir confirmação de JavaScript com disponibilidade de desenho.

## Controles integrados

Em 045550.swSszzqz o compilador apontou um endereço relativo curto em hosted_storage_call, quatro longos em submit e apply_transaction e um trecho duplicado em write_document. A montagem isolada de private_write escondia o último problema, motivo do teste HO13. Após corrigir as três causas, `cargo test --offline --locked --features keystore --lib --no-run -j1 --message-format=json` passou em 045712.ppZPGgJd com CARGO_INCREMENTAL e CARGO_PROFILE_TEST_DEBUG zerados. SHA em 045800.ezFPjVcf, listagens 045800.JnqXSG33 e 045801.EZfZFdfY. Comparação de multiconjuntos em 045812.yv84wWeH com 043312.Q1yIFAMx e 043312.ITcf7eer preservou 1.521 nomes e 22 ignorados, inclusive 40 e 2 no subconjunto Binder. Nenhuma execução legada.

`cargo check --offline --locked -j1 --lib --tests --features counter-audit,telemetry,rust-window,alloc-profile` passou em 045813.T4FeJPgG com avisos, inclusive reexportação de parse_tag sem consumidor de produção nessa montagem. Mantido o caminho para compatibilidade. R248-PUB a R251-PUB individualmente em 045842.cZiJIKRd, 045900.Nt0Wck1A, 045900.5UdsNZHO e 045900.dsO4rUYI.

## Inventário

Dezenove origens e 68 destinos. Dos 741 métodos transferidos, 689 mantêm os tokens do método, descontada a visibilidade. Nos demais foi conferida a diferença incluindo mudanças de nível, reserva, consulta e recuperação. Três entradas novas, enter, Listed::into_iter e AppLayers::render. Nenhum método anterior sem destino. Na cópia do índice, 045728.XDP3qQp1 e 045802.VVoQmM9F registram 6.822 métodos de src, 1.240 alterados acumulados, 76.258 pontos de chamada e 4.636 grupos de repetição. Um grupo pode incluir ramos exclusivos ou validações obrigatórias. Somados Admin, Studio e Settings, 7.763 revisões, 1.445 alteradas.

Árvore de trabalho em 045715.gLGQ6NlL e 045801.acgkSSjC com onze variantes locais separadas. Argumentos de macros em 045720.5hRlIgkB. Integridade do legado em 045725.xFogJWfy. A auditoria de migração 045715.Dwsscbpj ainda retorna 1. No levantamento 045609.223bHYhP havia 87 redistribuições completas, 7 parciais e 36 ausentes, sem destino novo ausente nem origem sem enquadramento. A etapa não encerra a reconstrução.

RTK global observou 4.360 comandos e estimou 45,6% de economia. O servidor MCP da sessão contou 598 chamadas e 0 bytes de economia líquida. O índice local chegou a 4.742 fontes sincronizadas antes das últimas alterações. Consultas por origem precederam a leitura exata dos trechos editados. Processamento local via ctx_execute dos inventários de migração, chamadas e decisões, sem saídas de RTK. A cobertura do índice não estima a proporção de leituras pelo MCP.
