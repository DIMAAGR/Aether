# AET-131 — Dashboard de engenharia em Rust

**Estado** — Em andamento. Ferramenta de desenvolvimento independente do M06.

## Critérios de aceite

- Seis abas adaptativas com dados verificáveis, histórico, filtros e comandos explícitos.
- Journal incremental, logs limitados, restauração em terminal, reconexão sem controlar a sessão observada.
- Sem enfraquecer admissão, supervisão, dependências ou isolamento.
- Medir impacto em repouso e no benchmark. Validar integração, Clippy e M00.

## Subtarefas

Checklist derivado em 19/12/2026 dos critérios desta tarefa e dos resultados já registrados abaixo. Marcado só o que tem evidência no próprio arquivo. O texto original foi preservado. 6/8 concluídas.

- [x] S1. Seis abas adaptativas com dados verificáveis, histórico, filtros e comandos (16/12, Rust 4/4, Clippy).
- [x] S2. Journal incremental, logs limitados, restauração em terminal e reconexão sem controlar a sessão (PTY de 16/12).
- [x] S3. Visibilidade por critério na aba Tasks (16/12).
- [x] S4. Versão e build pelo ADR 078.
- [x] S5. Atualização ao vivo dos testes (0.6.1+3) e lista de testes internos em Detalhes (0.6.2+5, build 8).
- [x] S6. Integração, Clippy e M00 do recorte de 16/12 (4eae237a12, 397 testes Rust).
- [ ] S7. Ensaio prolongado em repouso e repetição contrabalanceada do impacto no benchmark.
- [ ] S8. Integração, Clippy e M00 repetidos no encerramento, sem enfraquecer admissão, supervisão ou isolamento.

## Uso no checkout

```sh
cargo build --release --locked --features keystore
cargo build --release --locked --manifest-path tests/support/dashboard/Cargo.toml --target-dir target
./target/release/aether dashboard
./target/release/aether dashboard --inline --tab Tests
./target/release/aether dashboard --compact --run 26a0e14aab --tab Apps
./target/release/aether task start AET-131 --agent local
./target/release/aether task progress AET-131 --agent local --stage validation --message "PTY"
./target/release/aether task finish AET-131 --agent local
```

O crate separado usa Rust 1.89+, Ratatui 0.29 e Crossterm 0.28. Nenhuma dependência da TUI entra no APK ou no runtime. A CLI localiza o executável release no checkout. Sem TTY a saída é textual e termina após uma leitura. No terminal do VS Code, usar 1–6 para Overview, Tests, Apps, Performance, Tasks e Logs. Tab alterna painéis. Abaixo de 100 colunas ou em modo compacto há um painel por vez. Abaixo de 42 colunas usar números para mudar de aba. O modo inline preserva o histórico do terminal e usa teclado. O modo normal suporta clique e roda. Ctrl+P abre os atalhos e ? a ajuda. Esc volta e q sai.

- O painel acompanha novos lotes pela criação do diário e preserva a aba. A conclusão tardia de uma execução antiga mantém o lote novo em tela. h busca lotes e Enter fixa o escolhido, assim como --run. Use a para retomar o acompanhamento automático. A troca aguarda o fim da edição ou do diálogo aberto. [Retenção e seleção](../tests/differential/README.md). Use / para pesquisar e f para alternar estados ou níveis. Espaço alterna grupo ou acompanhamento de log. + e - controlam todos os grupos.
- Em Tests use b para detalhes e série local, l para índice, [ e ] para stderr e stdout do caso. L mostra o feed. o abre arquivo, c tenta localizar o script, y copia texto e p copia caminho. Em Apps use d para o mapa de pixels diferentes entre first e close de uma sessão com geometria compatível. A diferença por região é contagem absoluta e não indica falha sozinha.
- r e R enviam caso ou falhas após confirmação. O adaptador Python valida a seleção no plano, preserva a cadeia de dependências e separa a sessão do terminal. Repetições visuais usam somente volumes das quatro fixtures reconhecidas pelo executor. AET-062 continua bloqueando terceiros. Não repetir cenários que ainda usam os mesmos volumes. Não há coordenação global entre execuções iniciadas separadamente, pausa, sinalização de PID ou cancelamento externo. O supervisor continua responsável pelo encerramento.
- O journal local target/dashboard/tasks.jsonl registra UTC Unix, agente, etapa e mensagem. A última publicação expira após 300 s para fins de presença. finish encerra a publicação do agente. O quadro continua sendo a fonte de aceite. O painel lê MARCOS.md e tasks/README.md ao abrir.
- Até 96 lotes no seletor, 32 para séries, 16 resultados por caso, 512 mensagens por log e 256 eventos no feed. Janela inicial de log de 256 KiB. Histórico e arquivos brutos permanecem no disco. Eventos parciais aguardam nova linha. A ausência de exit fica explícita. Os limites podem ocultar registros antigos. O painel usa consulta de metadados a cada 350 ms no lote aberto ou 1 s no encerrado, telemetria a cada 5 ou 15 s e desenho incremental.
- Performance usa [guarded](evidencias/130-lab/m05-guarded.jsonl) em ordem de registro e summary.json por volume. A base é a primeira amostra da série local. Não inferir causalidade, mesma revisão ou regressão comprovada de uma variação. O tempo de caso inclui o executor. Primeiro quadro observado não mede input ou VSync. Sem série confiável, GPU, pressão, FPS, latência de entrada, warm, IPC, ART, syscalls e I/O ficam ausentes. A visão de Logs exibe texto e permite navegar stack traces, sem correlação automática por trace ID. O painel não possui ainda todas as visualizações especializadas dos modelos.

## Evidência de 16/12/2026

Mac M3, 8 GB, macOS 27.0. Release, Counter assinado, lote 26a0e14aab. Evidence-run local 083430.H8w8fPZY. [Ensaio PTY](../tests/support/dashboard/terminal_test.py) com 146×36, três modos, q e SIGTERM. Footprint inicial de 5376 KiB em vmmap. CPU acumulada de 0,07 para 0,11 s em cerca de 16 s, aproximadamente 0,25% de um núcleo. Primeira saída em 879,5 / 346,6 / 133,9 ms e 152,3 ms na repetição normal. Medianas do comando inspect 14,07 ms com painel fechado (5 antes e 5 depois) e 15,27 ms aberto (10), diferença de +1,20 ms. Dispersão de 10,74–21,21 e 13,37–55,08 ms. Não extrapolar para inicialização gráfica. Faltam ensaio prolongado e repetição contrabalanceada.

Rust 4/4 incluindo seis abas em sete dimensões, Clippy e formatação. Controles Python 3/3. Lote 4a314a81b2 executou somente panel e runner, 2/2, com IDs 12 e 13. A validação por pseudoterminal não cobre todos os emuladores de terminal nem atalhos físicos do VS Code.

Regressão integrada 4eae237a12, local e baseline 20/20. M00 com 397 testes Rust aprovados. AET-131 permanece aberta para as lacunas registradas.

### Visibilidade por critério · 16/12/2026

Em Tasks, filtrar com / e o ID, confirmar com Enter e abrir os detalhes com Tab. A lista da tarefa selecionada usa as caixas Markdown do arquivo canônico. ✓ identifica uma evidência registrada, ○ um item pendente. O estado de encerramento vem do quadro e exige as regressões. O painel observa o quadro e o arquivo selecionado enquanto a aba está ativa. O diário mostra a etapa e a mensagem mais recentes. Ao navegar no histórico de testes, a retoma o acompanhamento automático.

Validação em terminal local com AET-036, leitura de 2/2 e saída por q em 123854.sNkIzznK. O primeiro controle de saída não drenava o PTY. Corrigida a leitura no controle. Sete testes Rust de Dashboard em 123812.5F1s9Ozf e Clippy com avisos fatais em 123819.gpOAmhXG. A leitura do journal também confirmou troca para 9a45c93418 em um painel que já estava aberto.

Ao digitar um ID completo na aba Tasks, a busca seleciona a própria tarefa. Corrigido o caso em que AET-032 aparecia antes de AET-036 por mencionar essa dependência. Busca por texto continua disponível. Verificação final em 130110.zS4jNoRq com AET-036 concluída, 2/2. Oito testes unitários em 130054.IGoSqG1F e Clippy em 130103.WDpJXAkT passaram.

## Versão e build · ADR 078

Primeira identificação pós-M06, 0.6.0+1. Conferir CLI e dashboard tanto em execução direta quanto via CLI, com e sem terminal. Testar divergência entre os binários, campos inválidos e manifestos desalinhados. Preservar seleção de abas, navegação, versão do aplicativo convidado e referência Git.

17/12/2026 · Aether 0.6.0 (build 1) inaugura a numeração explícita da entrega após M06. [ADR 078](../docs/decisions/decisoes.md#adr-078--versão-e-número-de-build-do-aether). O dashboard compacto mostra #1 quando falta espaço. Se o painel e a CLI divergirem, a identificação completa inclui as duas versões. A sessão interativa monitora POLLHUP no macOS para encerrar quando o terminal desaparece. O processo do painel não possui a bateria.

Validação sobre 5be65da com alterações locais. A primeira asserção de divergência omitiu um parêntese na expectativa. Corrigida para comparar a linha inteira. Dashboard 11/11 em 104717.YWKCXc3v, Clippy 104721.hCsPwQg5 e CLI 1/1 em 104110.FVTdgWaX. Teste com PTY, abas, compacto, inline, SIGTERM e perda de terminal em 104808.CrNa4ET9. A execução inicial com PTY já saía com 1, sem reproduzir o consumo observado nos processos antigos. O teste de desconexão mede saída em até três segundos. CLI, painel direto e painel via CLI conferidos em 104840.LITLVvat, 104840.XxcFeDEv, 104840.mbeZqRxB, 104840.uvTlSqbH.

Reproduzir com `cargo test --locked --manifest-path tests/support/dashboard/Cargo.toml --target-dir target`, `cargo build --locked --release --manifest-path tests/support/dashboard/Cargo.toml --target-dir target`, `cargo build --locked --release --features keystore` e `python3 tests/support/dashboard/terminal_test.py d7dbdc0b51` no checkout com o lote preservado.

17/12 · 0.6.0+2 pela supervisão Binder. Painel 11/11 (110104.7BwwhnHq), PTY 110135.FyV49Jsh, CLI e painel nas duas rotas exibiram build 2.

### Atualização dos testes ao vivo

Observação em 17/12. Run::refresh lê events.jsonl ao receber linhas completas. O relógio parava no último evento até o próximo resultado e um teste RUNNING usava o tempo final ainda ausente. A aba Tests deve acompanhar um lote criado depois da abertura, mostrar avanço durante períodos sem eventos e congelar no resultado registrado. Preservar a escolha explícita de histórico e exibir como retomar. Validar em terminal isolado, sem escrever na campanha observada, com lote inicial, troca, caso em andamento e encerramento. Reverter somente a apresentação e a descoberta se houver divergência. Manter os registros originais.

**0.6.1+3 · 17/12/2026.** Correção compatível no painel. O seletor aberto agora redescobre lotes preservando a seleção pelo nome. Escolher o lote mais novo volta ao vivo. Escolher um antigo ou abrir com --run fixa a consulta e mostra o atalho `a` no rodapé. Tests acompanha a primeira linha em execução até navegação manual. O painel estima o tempo entre eventos a partir da modificação do diário e do relógio monotônico. Um diário abandonado sem exit pode continuar indicando tempo estimado e sem sinal. Somente o executor confirma tempos e resultados. A descoberta acompanha os lotes com events.jsonl. Um comando cargo test avulso não publica esse diário.

Sobre 5be65da, macOS 27.0 arm64, rustc 1.100.1. Clippy 110653.0nvEb2Vg, 13/13 Rust 110655.RKhj1KT7, binários release 110657.ST1tDXjp e 110703.iuN8txYx. No primeiro ensaio 110726.8gdiCqQj ratatui omitiu letras que já estavam na tela. Usar nomes de teste com todas as células diferentes. `python3 tests/support/dashboard/terminal_test.py cf36516bab` passou em 110753.x0TgkCrL com quatro lotes isolados, inclusive chegada durante o seletor, histórico fixado, volta ao vivo e nova troca. PTY real 110820.T5vlMceK com `target/release/aether dashboard --tab Tests` aberto em cf36516bab e `target/release/aether test local --only panel --only runner` em outro processo. O painel exibiu runner de d7bc26930e sem tecla, 2/2 aprovados. O estado anterior do terminal do usuário não foi capturado.

### Lista de testes internos em Detalhes

17/12, 5be65da. O usuário quer preservar os casos principais na primeira coluna. O lote 6bc88f927a tem 29 casos e 390 registros em unit/tests.jsonl ignorados pelo leitor do painel. O caso 45 de fc594ea453 contém cinco sessões com activation.jsonl, que são eventos, sem veredito individual. Na versão 0.6.2+5 ler incrementalmente os filhos do caso selecionado em Tests, rotular eventos e resultados separadamente, manter o total externo, o histórico e a rolagem independente. Negar diretórios fora da raiz, aguardar linhas completas e zerar na troca. Verificar contagens com lotes reais e testar caso em andamento em PTY, Home/End, troca, histórico, listas longas, estados ignorados e falhas.

0.6.2+5, macOS 27 arm64, Rust 1.100.1. 14/14 em 113536.Aav8Eq6U e Clippy em 113539.LURhseXb. PTY 146×36 em 113559.pGy4dBqr recebeu dois filhos sem evento do caso pai. Em 113633.fXEmCzGB o terminal real renderizou 390 testes no caso 28 de 6bc88f927a e 380 etapas de cinco sessões no 45 de fc594ea453. Enter ou Tab entra em Detalhes. Setas, PgUp/PgDn, Home e End percorrem a lista, i abre o histórico e Esc volta. Sem registros individuais preserva o texto original. Eventos de sessão só para v6-public e v6-temporary. A lista é limitada a 8192 testes ou 1638 eventos por sessão, com + em caso de corte.

No build 8 o cabeçalho de Tests conta os casos do lote sem os agrupadores. Regressão 14/14 em 114824.qxTGyUah, Clippy 114825.sVAE93XD e PTY 114826.i2GqPxdd.

### Sincronização com o build 55

19/12/2026 · Em `05d30f4e` a CLI era 55, o manifesto e lock do painel 52 e o executável local 51. O PTY já acompanhava eventos (221145.n7BDMCn4), mas `sources::dashboard_tracks_runtime` falhou em 221153.oA8Um0rI. Sincronizados os dois arquivos do painel com o build existente conforme ADR 078. Nenhuma versão nova do runtime.

macOS 27 ARM64, Rust 1.100.1, comandos com `--release --locked --manifest-path tests/support/dashboard/Cargo.toml --target-dir target`. `cargo test` 13 + 16 aprovados (221207.dpjWeJIH), Clippy com `--all-targets -- -D warnings` limpo (221213.JGN8lmp4), build (221214.SlPP9nJU). Direto e via CLI com `--version` mostram 0.6.4 build 55 (221217.mSbSbIRy e 221217.P7n3E5Ni). `python3 tests/support/dashboard/terminal_test.py d7801eed0a` passou em janela normal, compacta e inline, incluindo atualização ao vivo sintética e saída (221217.sato6WRd). Evidências em `~/.local/share/aether-context-tools/logs/run-20261219-<id>`, umask 022 restaurada.

O dashboard e o Studio descobrem lotes por `events.jsonl`. O último disponível era d7801eed0a. As verificações locais da etapa C da AET-169 não publicam esse arquivo. O horário antigo na aba de testes é esperado. O Studio foi conferido em código no worktree próprio, sem alteração ou validação da GUI.

### Perda do terminal no macOS · build 62

20/12 · Amostra local 074035.1GAdQXeu do painel anterior, já órfão e com os descritores 0–3 revogados. Nas 87 amostras a interface repetia read no crossterm e o observador permanecia em poll sem prazo. Preservar o leitor único e conferir o terminal do próprio painel ao fim de um prazo mesmo sem HUP. Testar saída normal, hangup de PTY, painel direto e via CLI. O observador não controla a suíte.

20/12 · Observador com prazo de um segundo e verificação do próprio descritor. PTY 074156.KwgCtJUb com d7801eed0a nos modos normal, compacto e inline, hangup e atualização ao vivo. Painel 29 aprovados 074220.12urDfSN e Clippy 074223.JMBuK0bo. Não reproduz a revogação sem evento do processo antigo.

20/12 · Encerramento do painel órfão anterior 075011.cpEtOnyD. Pai 1, sem terminal, sem filhos, descritores 0–3 revogados. Após SIGTERM continuou no laço. Identidade e condições reconferidas antes de SIGKILL exclusivo desse PID. Não é uma prova do novo observador.
