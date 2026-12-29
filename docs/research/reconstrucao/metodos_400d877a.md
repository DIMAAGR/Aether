# AET-241 · CLI, Settings, sessão e Package sobre 400d877a

29/12/2026, macOS 27.0 arm64, Python 3.11.6 e rustc 1.100.1. Prefixo local run-20261229-. O cadastro passou de 1.010 para 1.037 IDs e combinações de alvo, método e features distintos. A seleção continua individual.

## Decisões revistas

* [Composição da sessão](tdd_core_session_split.md). O tipo de regime sem I/O pertence ao domínio. O worker possui a reserva e os processos. Grupos logicamente distintos de permissões e caminhos permanecem separados. Na prova de 127 splits, a montagem passou de 129 alocações novas para uma, excluindo realocações. A preparação do binding empresta os idiomas e consulta o caminho do estado já selecionado. A segunda via de validação de admissão continua ativa.
* [CLI](tdd_cli_split.md). Previsão de perfil explícito usa a gramática tipada e omite os valores na resposta. profile-next recusa previsão. Lab sem extensões preserva a explicação histórica, inclusive argumentos. Não há proteção contra leitura externa do argv. A gramática reaproveita os valores já possuídos para compor detalhes.
* [Settings](tdd_settings_split.md). Um nome de pacote compartilhado por desenho, sem compartilhamento com o worker. [Autoridade e GApps](tdd_package_fronts.md). O comando escolhe como emitir a projeção, o pacote continua dono do inventário. [Apresentação ELF e Mach](tdd_protection_display.md) mantém a distinção entre pedido e observação. Nenhuma capacidade configurável nova.

## Compilação e correções

Sob evidence-run e Cargo offline, locked, -j1. CLI com keystore,telemetry,rust-window,alloc-profile em 035710.9GjI7Bf5, sem defaults em 035720.9r0sb4Ix e Settings em 035740.l0MQGx4m passaram. O check --lib --tests com keystore, CARGO_INCREMENTAL=0 e CARGO_PROFILE_DEV_DEBUG=0 encontrou E0616 em 035658.4WOskLLW. Sem features adicionais o check --lib --tests encontrou E0425 em 035728.TlwUvSUC. Após terminar os controles independentes, restringi bench e repeat de Launch a cli e disponibilizei themed à fachada de authority, com import apenas em teste. O check sem features adicionais passou em 035843.iYzv8DgI. O perfil keystore revelou então em 035820.Y5vA34x1 que a prova de passagem do recibo requer acesso do dono app_worker. Limitei receipt àquela subárvore, mantendo a reserva visível à composição. Conferência final com keystore em 035916.ajQNRob8 passou. Avisos de itens sem uso e drop de referência nas provas anteriores permanecem. Não foram editados os corpos de testes legados.

Após integração passaram CS4 e CS5 em 040118.RLEIFo9S e 040119.EWSFzQKC. Cada seletor Python abaixo reportou um teste e saída zero.

* R241-NA1 035857.Hyx6UleB · R241-NA2 035901.UTwEJmmW · R247-FRT5 035905.W0LN8Gg3
* R247-FRT6 035905.FqvDTOdO · R249-PV5 035905.8ttUXHGW · R249-PV6 035905.oLqDN0Xs
* R245-ARGV1 035906.QF8bILul · R245-ARGV2 035906.osYS0X5D · R245-SETX1 035907.rUDRAM01
* R245-SETX2 035907.HVl1ERRj · R245-SETX3 035907.mPQDAYIY · R245-SETX4 035908.k99OFYSa
* R245-PS1 035908.nYeV3tQK · R245-PS2 035908.BStB6wci · R245-PS3 035909.UnwQCFJ5
* R245-PS4 035909.VHz2oSY5 · R241-SET1 035909.DaJ31MUx · R241-SET2 035910.MKNEZzOf
## Cobertura estática

A revisão do índice ficou em 6.809 métodos em src, 413 em Admin, 382 no Studio e 146 no Settings. Total de 7.750 decisões, das quais 1.412 registram alterações acumuladas. Em src, 76.230 pontos e 4.647 grupos de repetição. No Settings, 1.693 pontos e 53 grupos. Admin e Studio mantêm os [recibos anteriores](metodos_d2043649.md). Os quatro novos registros são a emissão de GApps, a explicação de comandos, a preparação do binding e a tabela de permissões. Chamadas e revisão de Settings em 035842.HaPZjTGG e 040055.85XoKeUl. Em src do índice, 035935.b5jJyGT0 e 040110.Udu0AWoK. Na árvore ativa 035921.mNFjKE3H e 040110.CyCVECFN ainda distinguem onze casos locais. A primeira revisão não tinha atribuído o novo const fn text ao registro (040055.NCVwMDOe e 040055.Tgq0DQFY). Macros em 035926.WUd18CVd, hashes congelados em 035932.KdYRA8vZ. As listagens de fonte não executam testes.

Em 035842.4SrbmBTM a migração saiu com 1. Dos 130 planos de redistribuição, 48 têm todos os destinos, 12 são parciais e 70 aguardam. Restam 15 endereços de testes propostos, com pilotos implementados em outra organização. A equivalência precisa de conferência. Sem arquivo sem classificação. Próxima [fila de display](proxima_display_400d.md). Regressão integrada e M00 aguardam a fase e as autorizações próprias.
