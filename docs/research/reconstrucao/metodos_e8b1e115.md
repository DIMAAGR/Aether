# AET-241 · Atividades, apresentação, fachadas e WebView sobre e8b1e115

29/12/2026, fase 3. macOS 27 ARM64, rustc 1.100.1, Python 3.11.6, JDK 25 e ferramentas Android 36.1.0. Prefixo dos recibos run-20261229-. Inscrição de 52 controles em 1.203 seletores distintos, com uma vaga de compilação.

## Decisões de responsabilidade

- [Presenter e Angle](tdd_presenter_routes.md) seguem a declaração física da rota direta. O inventário exige as duas migrações, preserva o teste da raiz pelo nome e continua a validar o conteúdo congelado. Nenhum destino novo concede uma permissão implícita ao legado.
- [Activity](tdd_activity_owners.md) separa quinze origens. A previsão de decode.rs foi substituída pela permanência do leitor cfg(test) em transaction/mod.rs. Os 8.014 bytes de oráculo permanecem juntos, na mesma profundidade, e AOW4 exige seu hash. A auditoria anterior à decisão, 051335.olzMVeSy, identificou corretamente a divergência. A autoridade do instalador com alterações locais permanece fora do corte.
- [Binder e fachadas](tdd_facade_owners.md) separam oito origens. Uma única leitura do diretório dentro da atualização do vault mantém a verificação do stamp e o replay. A distribuição preserva os observadores de cancelamento e os efeitos da fonte de eventos. A prova de consultas e as decisões da sessão de mídia permanecem locais.
- [Fetch](tdd_web_fetch.md) e [Page](tdd_web_page.md) preservam o formato das mensagens e o ponto de entrada do provedor. Recompilar o APK de laboratório para o novo DEX. Não há nova política de Settings. A barreira de desenho exige validação diferencial. Testes com simuladores de callbacks não demonstram a temporização do WebKit ou o resultado visual de um app.

## Resultados

O primeiro build 051333.s6ORxv0V encontrou cinco símbolos mal posicionados, incluindo o nome cursor sombreado pela folha de mídia. AOW4, AOW6, AOW16 e HFA3 passaram a cobrir esses consumidores. `cargo test --offline --locked --features keystore --lib --no-run -j1 --message-format=json` com CARGO_INCREMENTAL e CARGO_PROFILE_TEST_DEBUG zerados passou em 051447.sPMOyplW. SHA em 051533.EZAWhkHF, listas 051534.exS8pDdI e 051535.50qOB2xq. A comparação 051540.j6Sx12yJ com 045800.JnqXSG33 e 045801.EZfZFdfY confirma os mesmos 1.521 nomes, 22 ignorados, incluindo 40 e 2 em Binder. Não houve execução legada.

`cargo check --offline --locked -j1 --lib --tests --features counter-audit,telemetry,rust-window,alloc-profile` passou com avisos em 051535.gMr1aixc. R248-PUB a R251-PUB verdes em 051624.12ODOzE6, 051638.5cxYHkvA, 051638.EuwwJ9IU e 051639.VFk8YLe7.

## Inventário e retomada

Em Rust, 27 origens considerando as duas revisões no local, 95 destinos. Dos 803 métodos originais, 741 preservam os tokens do método descontando visibilidade. Foram conferidos os deltas dos demais, incluindo caminhos de módulo e mudanças de corpo. Entraram borrowed e read_in. Contagem limpa conforme 051520.NX4eXvcI e 051604.82qAs69Q, 6.824 métodos de src, 1.249 alterados, 76.254 pontos de chamada e 4.635 grupos de repetição. Com Admin, Studio e Settings são 7.765 revisões e 1.454 alterações acumuladas. Árvore com onze variantes locais em 051508.K11eyU2d e 051603.rclaEqno. Macros 051513.EH8ciFbu, hashes congelados 051518.GGXT0W3g. Migração 051508.91bAneyF retorna 1 com 114 origens completas, cinco parciais e onze ausentes, sem origens não mapeadas. Prosseguir por [seis origens limpas](fila_servicos_e8b1.md).

A primeira auditoria 050059.5BJYK2vo coincidiu com escrita em uma fonte. Após nova sincronização, 050146.I1lH5K7S verificou 4.749 fontes. A busca por Binder localizou o relatório anterior. Consultas agrupadas e processamento local dos inventários em ctx_execute precederam conferências diretas de assinaturas, trechos alterados e logs. RTK global estimou 45,4% de economia em 4.384 comandos. O servidor MCP da sessão informou 604 chamadas e zero bytes líquidos poupados. O volume indexado é independente desses indicadores.
