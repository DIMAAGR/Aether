# AET-241 · Fronteiras sobre 6ffb8fe2

29/12/2026, macOS arm64, rustc 1.100.1, Python 3.11. Fase 3. Recibos locais run-20261229-. Os 27 novos seletores deste grupo elevam o cadastro a 972. Não é uma contagem de testes executados em lote.

## Operações

* [Binder Linux](tdd_ioctl_scope.md) separa a classificação das operações de submissão, recepção e cópia validada. O teste com trava contada encontrou uma aquisição dispensável ao entrar em write_read. [Dispositivo e arena](tdd_binder_buffers.md) distinguem ocupação total de reserva temporária. A prova de 16 entregas e oito reservas passou de 40 visitas e 34 buscas a 24 visitas e zero buscas contains_key.
* [LMKD](tdd_lmkd_split.md) e [rede](tdd_netd_split.md) mantêm a ABI do convidado. Os módulos de supervisão, pressão e clientes mantêm as fronteiras de dono, assim como o codec de rede, servidor e resolvedor. O check com testes revelou a falta de visibilidade de encode para o pai, corrigida e conferida sem alteração do legado.
* [Perfil do sistema](tdd_system_split.md) mantém compatibilidade, imagem, bibliotecas e preparação por responsabilidade. Store e ART compartilham a operação de clonar, reabrir e conferir o arquivo. [Código instalado](tdd_visual_code.md) protege identidade, versão e descritores antes da autorização por dispatch. O protocolo anterior permanece no filho próprio.
* [Leitor histórico](tdd_readers_split.md) preserva o relatório de alocação da CLI. Na prova sintética reduziu o pico de identificadores retidos de 256 a dois e as solicitações de símbolos de 125 a 120. Ainda há séries históricas com mais de 250 pontos. [Studio](migracao_studio.md) e [comparação de aberturas](tdd_launches_split.md) compartilham resumos e fases entre tabela e gráficos. Três grupos exigiram 30 resumos em vez de 60. Esses contadores não medem tempo de renderização.

## Conferência integrada

`cargo check --offline --locked -j1` sob evidence-run. CLI com --bin aether --features keystore,telemetry,rust-window,alloc-profile em 032013.OdilfdQh e --bin aether --no-default-features em 032022.JiJg5h1Y, ambas passaram. --lib --tests falhou na primeira passagem em 032029.629ar5ss e passou depois da correção em 032232.epsTpLEt. Permanecem avisos de imports e métodos sem uso. Studio com Admin e GPUI passou em 032039.AIIzXZ0N usando `CARGO_PROFILE_DEV_DEBUG=0 CARGO_INCREMENTAL=0 cargo check --offline --locked -j 1 --target-dir target/reconstrucao-studio-check --manifest-path interfaces/studio/Cargo.toml`. Os comandos Cargo foram sequenciais. Nenhum clique de GUI, boot, diferencial ou bateria legada.

| Origem | Métodos | Alterados | Mantidos | Recibos |
|---|---:|---:|---:|---|
| src do índice | 6.805 | 1.200 | 5.605 | 032149.1VM69Zk5 e 032303.yPHqpCwX |
| Admin | 411 | 117 | 294 | [sem alteração](indices/revisoes_admin.tsv) |
| Studio | 382 | 68 | 314 | 032053.xmRV6PmA e 032130.mlgYB13q |
| Settings | 146 | 17 | 129 | [sem alteração](indices/settings.tsv) |
| Total | 7.744 | 1.402 | 6.342 | Sem duplicar callbacks |

src tem 76.210 locais e 4.652 grupos. Na árvore ativa 032137.VzNIH2H3 e 032303.M6S3fGev há mais 11 corpos das [variantes locais](indices/variantes_locais.tsv). Macros 032142.rb1Mq3He. O inventário de hashes congelados passou em 032147.r8tc53rP. Antes da correção tinham sido levantados 032055.jpg9rkCa, 032059.H84vkOf6, 032104.wpVrGKFi e 032106.qf9droqN, substituídos pela conferência final. A contabilidade física de migration.py em 032054.PgfAKrDu ainda retorna 1. Agora 21 origens redistribuídas têm todos os caminhos, 18 parciais e 91 ausentes. Dezoito adições previstas ainda ausentes, 52 suplementos cobertos. Relacionar os planos de Binder do Core, pacote Android, Studio e governança às próximas decisões antes de executar mais cortes.
