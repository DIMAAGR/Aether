# AET-241 · Integração sobre 6c97e75c

M07.5 suspenso, implementação da reconstrução. macOS 27.0 Apple Silicon, Rust 1.100.1 e Python 3.11. Os identificadores abaixo são sufixos de run-20261229-. Comandos originais por evidence-run, arquivos e códigos locais. Os controles são focais novos da fase 3.

## Dependências e decisões

* [Reserva administrativa](controle_perfil.md) → [presença](tdd_profile_presence.md) → [catálogo, abertura e atualização](tdd_profile_next.md) → [CLI](tdd_profile_next_cli.md) → [Settings](settings_perfil.md). O contrato de nomes fica disponível ao atualizador sem habilitar o coletor. A consulta é explícita no Settings. [Launcher](launcher_perfil.md) utiliza o mesmo open. Ainda não demonstra ACK da reserva, operação por sessão ou disponibilidade no pacote de distribuição. O critério de desligamento é zero coletores, registros e locks adicionais de perfil em ausência, com uma sonda nos builds habilitados. Medir custo no lote.
* [Settings](revisao_settings.md), [escopo do inventário](tdd_settings_scope.md) e [custo](tdd_settings_cost.md). 4.162 entradas de concessões copiadas para alvos passaram a zero na fixture. Classificações passaram de 399 a 19. Identidade compartilhada contém só tipo e nome. As concessões permanecem no modelo. Os seletores são R241-SET1 e SET2, pois SC1 e SC2 já identificavam cache de sessão.
* [Telemetria](migracao_telemetria.md) e [amostras de filhos](tdd_diagnostic_event.md). Uma lista fechada atende os cinco pontos de encerramento, sem formatação temporária de nome. O contrato é funcional mesmo sem telemetry. [Alocador](tdd_alloc_split.md) separado em estado, registros e relatório. Nos máximos, a construção decimal passou de 20 chamadas de push_bytes a uma e a hexadecimal de 18 a três. Não inferir tempo de execução.
* [Protocolo da sessão](migracao_sessao.md) e [Binder](migracao_binder.md), com [provas de submissão](tdd_binder_submission.md). A validação de autorização e o uso de descritores continuam com os seus donos. Os novos módulos dão visibilidade parcial aos destinos do plano. A separação restante das fachadas exige manter os testes inline intactos e adequar as montagens de prova.

## Inventário e compilação

| Escopo | Métodos | Alterados | Mantidos | Evidência |
|---|---:|---:|---:|---|
| src preparado pelo Git | 6.802 | 1.192 | 5.610 | 030734.xylZ3KXg e 030815.OupfLsJs |
| Admin | 411 | 117 | 294 | [sem mudança](indices/revisoes_admin.tsv) |
| Studio | 381 | 63 | 318 | [sem mudança](indices/revisoes_studio.tsv) |
| Settings | 146 | 17 | 129 | 030720.dVTlyzoi e 030739.23sA32py |
| Total | 7.740 | 1.389 | 6.351 | Quatro escopos, sem duplicar callbacks |

No src incluído no commit são 76.230 locais de chamada e 4.659 grupos. A árvore ativa é distinta, 030721.ES83csFs e 030815.5ncNGpqM com 11 corpos adicionais em [variantes locais](indices/variantes_locais.tsv). Argumentos das macros 030726.azCVwrLa. A origem de cada alteração é a tabela de decisões, sem extrapolar a cobertura para chamadas FFI ou mensagens dinâmicas. `inventory.py check tools/architecture/legacy.json` retornou 0 em 030730.GH1MAYbH. A contagem de caminhos de `migration.py` continua com saída 1 em 030720.ICGU53fF. De 130 redistribuições, 13 têm todos os caminhos, 23 são parciais e 94 ausentes. Das 33 adições previstas faltam 18. Dos 52 destinos suplementares nenhum ficou sem origem. Presença não significa aceite.

Compilações curtas usando `cargo check --offline --locked -j1`. Primeira passagem com --bin aether --features keystore,telemetry,rust-window,alloc-profile 025514.dBW4zZxo, --bin aether --no-default-features 025523.QSjX1phs, --lib --tests 025526.cGaCEKaO e --manifest-path interfaces/settings/Cargo.toml 025528.ICPcfu1u. A checagem inicial curta do Settings coincidiu com o fim da checagem de testes. A rodada seguinte, após composição, foi sequencial com 030601.VKQlSstD, 030611.9IPcIu4F, 030614.3JGJRvgo e 030619.Kt7kGQE3, todas com saída 0. Permanecem avisos de código sem consumidores e imports. As sondas rustc isoladas usam diretórios privados. Os dois Reds de DCE foram iniciados antes da chegada do aviso de espera, durante a janela de outros pilotos. Não há medição de latência nesse período. Limpeza de objetos obsoletos com Cargo parado em 025901.x1Bqh0hH e 030739.E9IfYBV9, 335.338.344 e 190.891.888 bytes lógicos, preservados 512 objetos ativos nos dois levantamentos.

Foram cadastrados 945 seletores novos distintos. A validação da suíte nova completa aguarda o restante da implementação. Não houve bateria legada, diferencial, M00 ou aceite de marco.
