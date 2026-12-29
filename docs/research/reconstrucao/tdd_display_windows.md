# AET-250 · janelas e canais em 2da69784

## Plano antes das provas

Seguir [a análise de dependências e métodos](display_fila_08e4.md). Redistribuição em 588, 611, 608, 593 e 613 nessa ordem lógica. Conferir a montagem em ambas as origens com os mesmos oráculos. Depois das provas funcionais na origem, a ausência dos filhos caracteriza Red estrutural, separado dos Reds de custo. Preservar blocos legados, regras, APIs públicas e nomes de módulo. As únicas adaptações nas provas anteriores serão para a montagem de campanha. Sem Binder real, GPU, exibição ou usuário. Se necessário, reverter uma origem com as montagens respectivas. Não inverter ajustes de outros autores.

| R250 | display_windows.DisplayWindows | Controle focal |
|---|---|---|
| DW1 | test_focus | Gesto ativo, perda de foco com ACK pendente, cancelamento antes do foco, resposta desconhecida e prazo |
| DW2 | test_layout | Extensão e estilos recusados, limites de IDs de desenho, truncamento e consumo do cursor |
| DW3 | test_offer | Oferta alheia, handle não traduzido, consumo único e credencial de quem publica |
| DW4 | test_wire | Transação de camada identificada e objeto residual em bytes, posição e necessidade de offset |
| DW5 | test_vacant | Reserva, falha de forget e limpeza ordenada das vagas por sessão |
| DW6 | test_response | Medir o comprimento real do destino de receive. Preservar recusa do registro truncado e entrega do seguinte |
| DW7 | test_strings | Contar novas alocações nas expressões de posse de título e pacote, com e sem LayoutParams persistente |

A injeção de falha de transporte no relayout e a negação do export real não são exercidas por uma prova de serialização. Manter na matriz de integração a morte efetiva de um listener, o anti-alias dos direitos, o rollback de anúncio e o canal de descritores. Não ampliar o contrato de Reader::is_empty. O ajuste de strings deve manter as duas posses no diálogo, não forçar retenção em bases comuns e não alterar o título usado por open_app_window. O ajuste de recepção requer que o transporte exponha o tamanho integral mesmo ao limitar a cópia, conforme PacketStream::receive_record. Não mudar a capacidade de saída ou a política de ANR.

## Decisões após a leitura e a divisão

Fontes em src/subsystems/android/display. A comparação via ctx_execute com a revisão base mostrou os mesmos nomes de funções nas cinco árvores e os blocos de teste literalmente preservados. Inclui waiting em input_dispatcher e os três blocos de scene_wire. Os tests.rs externos ficaram nos mesmos caminhos. Os nomes, dependências e custos por método estão na [fila](display_fila_08e4.md). Dos 157 registros das cinco origens, dois métodos sofreram mudança intencional de trabalho além da redistribuição.

- **Connection::receive**, input_dispatcher.rs 235 → input_dispatcher/delivery.rs 71. A área de recepção passa a usar input_message/mod.rs 55 MAX_RESPONSE, calculada a partir do cabeçalho e do maior corpo de resposta. MAX_MESSAGE permanece 2472 para saída. A comparação size e count precede Response::decode. Assim um registro longo com prefixo válido não se torna resposta válida. A resposta seguinte permanece consumível. Em packet_stream.rs 225–261 o transporte lê o registro inteiro e reporta os dois tamanhos. Não foi alterada a alocação interna de frame. O piloto usa transporte em memória, mede a capacidade do destino e verifica 0, 23, 24, 25, 31, 32, 33 e 2472 bytes. Não confundir a diferença de 2440 bytes de capacidade com uma medida de stack, heap ou latência.
- **WindowSessions::add**, window_session.rs 987 → window_session/creation.rs 5. O título usado para abrir a janela é emprestado nas linhas 259 e 273. Depois de todas as aquisições e da eventual restauração, o ramo sem diálogo toma título e pacote das opções (330–342), sem nova cópia. No diálogo, a janela continua dona de duas strings e guarda os parâmetros completos em Box (357). A gravação das flags e a ordem de rollback não mudam. O contador usa as expressões de posse extraídas no temporário com strings não vazias e título Unicode. Não mede formatação de nome, envio ou resto da sessão. Ausência de valores também exercitada.

Demais métodos preservam a decisão do levantamento e a assinatura no ancestral original. Em 588, foco e gesto ficam em focus e o monitor com envio e recepção em delivery. Em 611, layout decodifica os campos e response escreve as saídas, lê callback e post_draw_transaction. Em 608, publication mantém offer, admissão e projeções, dispatch mantém flags, resposta e liberação. Em 593, values, window, layer, display e transaction preservam as entradas de drawing e app_layers. O Red funcional de DW4 exige o offset da camada e rejeita o objeto completo anexado depois da última palavra. Não atesta exaustão de uma tabela de objetos sem cauda. Em 613, window, protocol, creation, layout, drawing e removal separam os métodos da sessão. O filho switching existente ganhou os quatro métodos de modo de toque e canais sem reescrever as trocas. Não se adicionou cache por nó, índice de vaga ou estado de foco.

## Execução local

macOS 27.0, rustc 1.100.1, edição 2024, montagem temporária por selecao.pilot. IDs sob logs privados run-20261229-<ID>. Execuções individuais em série, sem Cargo, memória livre superior a 25% e disco acima de 2 GiB antes de cada comando. Mesmo comando por seletor, com prefixo display_windows.DisplayWindows nos sete pilotos.

```sh
~/.local/share/aether-context-tools/bin/evidence-run /bin/sh -c 'umask "$1"; shift; exec "$@"' sh "$(umask)" env CARGO_BUILD_JOBS=1 CARGO_NET_OFFLINE=true nice -n 15 python3 -B -m unittest "tests.reconstrucao.$seletor"
```

| ID | Método | Red, status 1 | Green, status 0 | Refactor, status 0 |
|---|---|---|---|---|
| DW1 | test_focus | 042546.MdRRRtCf | 042637.fzkFsLvL | 042714.lCPfAxt8 |
| DW2 | test_layout | 042528.DyQEbUNI | 042642.sR6Rr6XQ | 042717.5DqqPc3h |
| DW3 | test_offer | 042529.c2BhDsLA | 042643.JKzxkr4A | 042718.HV2bgE0x |
| DW4 | test_wire | 042529.BOBiCaK2 | 042643.oPXZyX62 | 042718.f2KxCDHL |
| DW5 | test_vacant | 042530.3iB7jRp8 | 042644.JLaKB54z | 042719.dhdJfQdP |
| DW6 | test_response | 042531.hqJtDdhD | 042646.XSTrpQIW | 042719.IAFljQ95 |
| DW7 | test_strings | 042547.WgTOHWxY | 042646.hfohzwDb | 042720.PgOmXfIh |

DW1 em 042526.HzN7InKp havia exercitado apenas o controle funcional por engano de montagem. A asserção do destino estava depois de DW7. Foi colocada em DW1 e ambos repetidos antes de alterar a produção. DW7 em 042531.45NoSfFB e na repetição acusou [3, 2] em vez de [3, 0], com aviso unused_mut na montagem anterior à transferência. DW1–5 falharam na existência do arquivo monolítico após passarem os controles funcionais originais. DW6 obteve 2472 em vez de 32. Os controles de recusa de parcela e erro de forget em DW4 e DW5 produzem diagnósticos esperados.

Refactor incluiu comentários dos limites de cópia e posse, formatação isolada sem filhos congelados e revisão das montagens. As execuções a seguir voltaram a passar com status 0. Nenhum oráculo anterior foi mudado.

| Seletor afetado | ID |
|---|---|
| display_split.DisplaySplit.test_message | 042721.SGQRUBKJ |
| display_inputs.DisplayInputs.test_text | 042722.GBLFxflx |
| display_authority.DisplayAuthority.test_size | 042722.1L6txe1i |
| display_authority.DisplayAuthority.test_focus | 042723.9kncBgCV |
| display_authority.DisplayAuthority.test_sweep | 042724.iYaefbpV |
| display_authority.DisplayAuthority.test_sessions | 042724.540KWH3c |
| display_scene.DisplayScene.test_merged | 042725.qxjniJHe |
| display_scene.DisplayScene.test_null | 042725.zed5kYQ5 |
| display_timing.DisplayTiming.test_sync | 042726.rHy2crzT |
| display_timing.DisplayTiming.test_end | 042727.I1dvPIBJ |
| window_session.WindowSession.test_overlay | 042727.909tIXVk |
| window_session.WindowSession.test_gravity | 042728.Fb0bjiF5 |
| window_session.WindowSession.test_surface | 042728.pZCVeYu0 |
| window_session.WindowSession.test_menu | 042728.HuXrfUz5 |
| window_session.WindowSession.test_dialog | 042729.m1TpqfqV |
| switch_cost.SwitchCost.test_return_stack | 042729.BHRiH7jK |
| switch_cost.SwitchCost.test_dialog_cover | 042730.zbTfiQYG |
| switch_cost.SwitchCost.test_floating_owner | 042731.IQRgnIAO |

As montagens de campanha usam filhos pelos caminhos novos, com recorte de assinatura quando o temporário não tem a profundidade do crate. DS recompõe scene_wire sem drawing e app_layers, como antes. DW1 usa relógio e entropia controlados para CANCEL e empréstimo de descritor inerte para o dublê de prontidão. DW3 exercita o método de oferta real com App e admissão substituídos, não a morte efetiva do processo. DW5 não envia relayout. Não atribuir aos resultados cobertura integrada dos códigos AND.

Prefixo de Context Mode aether-v1/d96463b6f8f59c6b/, 4619/4619 elegíveis em 2da69784 antes do corte. RTK/daily para estado e revisão, consultas de origem por caminho, processamento da distribuição, das declarações, dos blocos preservados e das saídas em ctx_execute. As 32 execuções positivas de Green, Refactor e dependentes registraram um teste por log sem panic, fatal, SIGABRT ou warning. Leituras exatas para edição e conferência. Índice atualizado, consolidação e compilação do produto ficam com a coordenação. Não estimar compressão pela cobertura.
## Correção integrada pelo coordenador · AND-593

A compilação de keystore em 043023.g9X0GeTk saiu 101. As dez referências relativas do módulo de testes de scene_wire ficaram um nível abaixo. A impressão do bloco permaneceu igual e o piloto isolado recortou só a produção. Nenhum dos dois verificava a resolução física de include_str!. Antes da correção, R250-DW8 exige exatamente as dez inclusões e o mesmo arquivo real de cada fixture. Registrar Red, devolver apenas a fachada e o bloco intacto para scene_wire.rs, conservar os cinco filhos em scene_wire/ e atualizar o destino nominal. Uma segunda fachada, cópias de fixtures e substituição de macros permitiriam divergência do oráculo. A mesma prova exige que os cinco métodos continuem fora da fachada.
DW8 recusou a primeira referência ausente, managed-animation.txt, em 043150.A8s5WcSB e passou em 043205.nPWgSXhb. DW4 com a mesma conferência e a prova funcional passou em 043205.gmLBqbrr. DS3 e DS4 passaram em 043209.fVsRDL1Q e 043210.t65aik4N. Compilação e catálogo após o ajuste em [sessão](tdd_session_transfer.md#catálogo-da-biblioteca).
Em 043551.DDxg0Vk6 o compilador avisou que MAX_MESSAGE só tinha leitores de teste após o ajuste. O limite cobre as duas direções. Verificar em compilação que ele comporta as respostas e todos os formatos de tamanho fixo deixa explícita a invariante que permite dimensionar os receptores gerais. DW6 e DVIEW1 passaram novamente em 043734.QGHMfqTZ e 043737.2u0jKY6P.
