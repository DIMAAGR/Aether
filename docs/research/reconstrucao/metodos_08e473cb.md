# AET-241 · Sessão Android, Activity, Package e Display sobre 08e473cb

29/12/2026, macOS 27.0 arm64, Python 3.11.6 e rustc 1.100.1. Recibos locais com prefixo run-20261229-. Há 1.064 IDs e combinações de alvo, método e features distintos. A seleção é individual nesta etapa. As novas unidades de responsabilidade têm montagens independentes.

## Decisões da revisão

* [Activity](tdd_activity_identity.md). O caminho de módulo é o mesmo sob a fachada. A autorização de movimento no inventário verifica a rota inteira, inclusive a árvore do Binder. Nenhuma declaração alternativa pode conviver com a aceita. A pilha de serviços permanece explícita. Comparação dos catálogos de keystore em 041210.OQGMQ455, mesmos 1.521 nomes, 22 ignorados. Somente listagem. A extração de collection e adapter continua pendente.
* [Sessão Android](tdd_android_session.md). Uma transferência de endpoint cobre áudio, netd e Health mantendo a validação de cada serviço em process. Nos três controles a ponta do pai também fechou em falha. A segunda leitura de signed.lock desapareceu na entrada. Conservar a releitura explícita e a exigência de exatamente um pin por par. A nova montagem mínima precisa incluir admitted-apps.lock. Não equivale a validar o instalador assinado.
* [Package](tdd_package_records.md). Assinatura, conversão de estado e persistência conservam proprietários específicos. Conferidos os corpos e a resolução de VerifyApk.java. Preservada a reexportação interna de verify_for_storage_with_digest por compatibilidade com o endereço anterior, embora o único chamador atual esteja dentro de verifier. O compilador avisa sobre a importação. Persistem sugestões de rustfmt em material congelado.
* [Display](tdd_display_split.md). Manter as verificações de titular e janela no ponto de acesso. A reutilização de uma referência reduz o máximo observado de duas comparações a uma em anchor e window_producer. A inserção inicial de filho não exige nova consulta após a escrita. Sem inferir tempo de quadro. Os cortes não acrescentam controles ao Settings.

## Evidência independente

Em série, `cargo check --offline --locked -j1` passou, com avisos, para `--lib --tests --features keystore` (041324.HAvpS11B), `--bin aether --features keystore,telemetry,rust-window,alloc-profile` (041643.rIov1scS), `--bin aether --no-default-features` (041741.UUX6qTrM) e `--lib --tests` (041750.OPp0Inpe). Incremental desligado. Sem execução do legado.

Revisão de src na árvore ativa em 041510.vhdViAPw e 041630.e5f1Wtp9, com onze variantes locais. Cópia do índice em 041537.TQEhcQj2 e 041631.GdDKY0gj, 6.812 métodos, 1.218 alterados, 76.229 pontos de chamada e 4.647 grupos de repetição. Nenhum pendente. Nos nove arquivos de origem Rust, 218 métodos chegaram a um endereço atual. 197 conservaram os tokens comparados, 13 ajustaram vírgula, qualificadores relativos ou include e oito mudaram a busca ou a construção de camada. Três novos auxiliares de Scene. Somando [Admin, Studio e Settings](metodos_400d877a.md), 7.753 decisões e 1.423 alteradas acumuladas. Macros em 041519.0qh99Say e integridade das provas protegidas em 041531.dGV5e2bh.

A migração detectou o controle de identidade fora do mapa em 041509.zReesxpL. Incorporado ao suplemento. Em 041609.dPi7d0zy não há órfão. Saída 1 enquanto persistirem lacunas. Dos 130 planos, 57 têm todos os destinos presentes, 11 são parciais e 62 aguardam. Faltam 15 caminhos de testes propostos, a reconciliar com provas e responsabilidades verificáveis. A presença física mede só uma etapa do trabalho.

Próximas frentes [Activity](activity_fila_08e4.md), [Display](display_fila_08e4.md) e [Package](package_fila_08e4.md). A matriz integrada e a M00 permanecem reservadas às respectivas fases.
