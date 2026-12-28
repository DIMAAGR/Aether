# AET-165 · Do proprietário ao Inspector pelo Aether Traces

Árvore 19d73da1, macOS 27 arm64, Rust 1.100.1 e Python 3.11.6. Prefixo local `run-20261228-`. [Decisão e critérios](gates.md), [dono](tdd_health.md), [leitor](tdd_gate_admin.md) e [apresentação](tdd_inspector.md).

## Fronteira implementada

`binder_grants::Session::configure` consulta o modo de evidência já selecionado na composição. Somente Health com `AETHER_TEST_ACTIVATION_TRACE=1` pede `gate_trace::destination`. Sem isso permanece o despacho de um argumento, sem abrir arquivo, montar observador, consultar relógio ou emitir snapshot. O nível de diagnóstico existente continua sendo optativo. Nenhuma opção administrativa nova.

`destination` abre relativamente à pasta da sessão, sem criar ou truncar, exige arquivo regular, um vínculo, mesmo UID do diretório e nenhuma escrita de grupo ou outros. `grant` usa `inherit_private_fd` já compartilhado. `hosted::run` mantém o caminho anterior e delega o par canal e saída a `traced_health`. Valida distinção, acesso de append somente para escrita e tipo antes de servir. O produtor não recebe um caminho a partir de uma chamada Binder. Em falha de abertura a supervisão registra a perda e mantém o caminho sem trace. Falha de escrita desliga o destino uma vez e conserva os callbacks. Evitar tentativas parciais após uma escrita curta que poderiam intercalar registros de outros escritores. O arquivo da sessão fica aberto somente durante a observação desse worker.

`activity::traced_health` obtém o PID uma vez. A entrega síncrona do dono chama o relógio de uptime somente na publicação inicial ou mudança confirmada. `emit` recusa uma combinação impossível de geração, recursos e consumidores antes da escrita. A geração é local ao proprietário e não identifica uma instalação. `qgk.snapshot` é um evento estruturado do diário de ativação. Não é um span do perfil da thread de lançamento nem uma justificativa para inferir consumo de CPU ou posse. A leitura de registros antigos permanece possível.

## Provas focais

Usar o seletor [focused.py](../../../tools/architecture/focused.py) para os IDs Rust de [cases.tsv](../../../tests/reconstrucao/cases.tsv) e `python3 -B -m unittest` com o método completo para Python. Todos sob evidence-run. O alvo `test:admin` limita a seleção ao binário novo de integração do leitor.

| Controle | Red | Green e revisão |
| --- | --- | --- |
| R165-SEL | 184558.k7BEmEVJ | 184637.r5RHkPmX. Não aceita nome de suíte legada ou feature do runtime. |
| R165-WORKER | 184558.LcOYDrrU | 184741.bpSU68iN. Controle estrutural da concessão restrita a Health observado e do caminho anterior. |
| R165-TRACE1 | 184602.pR3yGaMr, repetido em 184657.Tk2L4HDi com o dono já funcional e zero de sete linhas | 184742.MBZYd3iC com recibo capturado, 185003.OFqaV9lk e 185728.l6oCErXN com igualdade integral à [fixture](../../../tests/reconstrucao/fixtures/health.jsonl). |
| R165-TRACE2 | 184313.zMLJ0kBV | 185003.v4C5oFnG, 185728.2y0pgB25. Ausência sem criação, hardlink, link simbólico, modo permissivo e append à mesma identidade após renomear. |
| R165-TRACE3 | 184601.acbak9WD | 185003.QO79DkLe, 185728.1FzVIIZW. Uma escrita curta retorna erro sem repetição. Estado impossível produz zero escritas. |
| R165-MEM | 185501.C8wx3B9e | 185520.5mFatJWM. Campos inteiros máximos, mesma linha de 306 bytes, alocações novas de 1 para 0 no codificador. Buffer local de 384 bytes. |
| R165-ADM5 | Complementa os Red anteriores | 185003.smv9OZHW. Leitor real sobre cada prefixo do recibo do produtor, incluindo a segunda geração. |
| R165-NAV | 185708.blYNgI6E | 185723.EydzKBOo e repetição de UI em 185723.Mj1gvgTf. Link do log seleciona a sessão e limpa escolha e filtro anteriores. Sentido inverso pesquisa o ID do Gate observado. |

O recibo tem sete linhas, 1.705 bytes, relógio e PID fixos. Foi extraído sem reserialização do stderr de TRACE1 e passou a ser exigido dos dois lados. Um teste isolado por vez. Os casos Rust do produto após a revisão tiveram um aprovado e 1.539 filtrados cada. `cargo check --offline --locked -j 1 --bin aether --features keystore,telemetry,rust-window` em 185405.dctwUvwG com 39 avisos e `--lib --no-default-features` em 185414.7oClrjxr com 110, ambos código zero. A primeira compilação isolada do Studio em 185041.vX10U6H2 passou antes do ajuste de navegação. Sem execução gráfica, boot Android, timing de fim a fim ou confirmação de Trim remoto. A consulta de latência com e sem observação permanece em R165-09.

## Custos indiretos de navegação

Em `Studio::logs_of`, o salto de outra página já chamava `acquire` dentro de `go`. O chamador reiniciava a coleta logo em seguida. O piloto R165-PUMP com os corpos de produção e uma contagem no ponto de aquisição registrou dois pedidos no primeiro salto, três acumulados após a segunda seleção e pausa antiga mantida ao mudar o escopo na mesma página em 190005.kS5ugnNh. Com o reinício explícito apenas se a página corrente já é Logs, 190031.PMzM71I3 registrou 1, 2 e pausa limpa. `go` mantém histórico e notificação. Abrir os logs do Inspector já limpava a pausa na troca de página. A correção de pausa afeta especificamente a mudança de escopo dentro dos logs.

`acquire` construía `want` duas vezes. A segunda leitura de `held` era necessária porque `Data::release` retira entradas. Reutilizar a primeira descrição e reter somente os feeds ainda carregados preserva essa condição. A coleta de threads é específica de Runtime e QGK. `move_record` e `logs` agora comparam a chave emprestada na busca de posição. `record` resolve o Gate uma vez e compara arquivo, número e segundo diretamente para achar linhas próximas. `key` ainda copia o caminho quando o registro será retido após a renderização. R165-KEY em 190007.MES5xsra e 190033.uVkwHRoN cobre a estrutura e R165-NAV em 190033.U9hCTiiS a navegação. O piloto não mede o custo da GPU.

[Relatos no fluxo de logs](revisao_traces.md). Os casos R165-ADM6 a ADM8 avaliam registros validados, texto sem origem confiável e relógio inicial aceito. Os modelos internos Event, Record e Gate do pacote não publicado aether-admin receberam campos. Construções por literal fora da árvore podem exigir adaptação. Não há consumidor externo por literal entre os arquivos inventariados. Reverter em conjunto o modelo e o leitor correspondente do Studio.

Após R165-NAV, PUMP, KEY e ADM6 a ADM8, o check do Studio em 190033.ojE7T8kV passou em 2 min 46 s com o Admin e GPUI. Comando `CARGO_PROFILE_DEV_DEBUG=0 CARGO_INCREMENTAL=0 cargo check --offline --locked -j 1 --target-dir target/reconstrucao-studio-check --manifest-path interfaces/studio/Cargo.toml`. O primeiro diretório temporário criado antes de Cargo não tinha CACHEDIR.TAG e o clean recusou a remoção em 185340.pr17srJf. Em 185402.PoYxN7cf a limpeza foi limitada àquela saída após conferir o conteúdo, árvore, Git e processos. No segundo check o próprio Cargo criou o diretório.
