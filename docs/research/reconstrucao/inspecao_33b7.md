# AET-165 · Inspeção passiva e histórico dos donos

Leitura iniciada em 33b766c6 e retomada em fe76cecc. A matriz de [Gates](gates.md) e os critérios de [AET-165](../../../tasks/165-contrato-gates.md) exigem separar observação, intervenção e medição integrada.

## Plano focal para a fase 3

Em Admin, sessions/mod.rs:976–1008 limita a cauda por arquivo de worker. records.rs:129–214 acrescenta uma única cauda de activation.jsonl por sessão. O teste BR4 de broker_reader.py:142–164 fixa a ordem mista [3,4,5] para N=3 e apenas a linha 5 para N=1. A quota não cresce por PID, lançamento, endpoint ou tipo. No entanto, após N linhas do outro dono, o último relato ainda disponível ao Inspector pode desaparecer de Provider log. O filtro da página logs.rs:69–95 opera depois da coleta e da fusão. A cota global de records.rs:317–335 mantém os 6000 mais recentes de todas as fontes com desempate estável.

* R165-LMT1 GateLimits.test_mixed. Em ambas as direções, para N≥2 e dois tipos presentes, conservar pelo menos o relato mais recente de cada um, depois preencher com os mais novos, em ordem de diário e sem duplicação. Verificar N=0,1,2,3,400, timestamps iguais, eventos intercalados sem dono, IDs, PID, sessão, linha e filtros. Com um único tipo consumir a cota integral se houver linhas suficientes.
* R165-LMT2 GateLimits.test_budget. Confirmar limite de collect, inclusive sob 6001 registros e empates, e prevalência do limite global sobre a reserva local. Contar uma leitura por sessão e nenhuma formatação de excedentes. A alteração observável é a troca de no máximo uma linha por sessão. Ausência no filtro continua possível após descarte global.
* R165-LMT3 GateLimits.test_policy. Comprovar projeção da política e do identificador de recurso validados pelo parser schema 2 no painel do broker. Manter a descrição do catálogo, esconder metadados de execução na ausência de relatos e evitar leitura adicional, cópias ou ampliação de cada snapshot.

Pilotos inéditos e independentes em tests/reconstrucao/gate_limits.py. Compilar somente os recortes reais de Admin em diretório privado com dados sintéticos. Conferir a ligação do Inspector por fonte. Descartar o piloto em caso de falha de montagem antes de atribuir qualquer resultado ao contrato.

## Caminhos que precisam ser distinguidos

O perfil de build com telemetry, a solicitação de relatório e a autorização para gravar o diário têm origens diferentes. A CLI de perfil em src/interfaces/cli/profile/opening.rs:67–85 e o Core em src/core/app/activity/visual/profiling.rs:54–78 recusam Trace e usam LaunchLogs::Off na abertura direta. next_profile.rs também recusa armar Trace. Um relatório agregado ou detalhado, mesmo consumido pela próxima abertura, por si só não autoriza a gravação de estados de Gate.

Na abertura com logs completos (cli/launch.rs, opção -l), activity/session/mod.rs:119 e session/adapter.rs:180–185 ativam explicitamente os eventos de ativação. binder_domain/grants.rs:126–138, participants.rs e session_broker.rs:13–44 controlam a entrega do descritor ao broker elegível. gate_trace.rs publica o schema 1 a partir do serviço Health e broker_trace.rs o schema 2 com lançamento, PID, ordinal de endpoint e sequência. O filtro da interface só consulta observações já publicadas. Não pedir traço ao produtor para preencher uma sessão sem dados.

O Admin em sessions/decode.rs:49–152 marca perdas e limita o histórico a 4096 eventos. gates/owner.rs:76–167 acompanha gerações por vida de Health, sem sequência de entregas no schema 1. Geração monotônica não demonstra ausência de lacunas. gates/suspend.rs:107–123,185–266 valida sequência e transições por endpoint, computa totais apenas de séries completas e distingue fechamento de liberação. A linha histórica de Traces não certifica essa continuidade. Em records::session a conversão de Health publica o nome administrativo do estado, por exemplo Acquired, enquanto Suspend conserva o estado de fio active ou closed. Usar a identidade tipada e o número da linha para reconciliar, sem mudar o formato exportado. A ordenação em segundos de merge não permite inferir causalidade entre processos.

O Studio seleciona sessões em collect/session.rs, monta a projeção por records::collect em collect/mod.rs e navega de qgk.rs::gate_side para Provider log pelo ID e sessão. A volta em logs.rs usa Record::gate e caminho da sessão. Uma pesquisa textual também pode encontrar linhas semelhantes de workers. Essa coincidência não injeta owner_gate. A ausência de campos ou truncamento deve manter indicação de desconhecido ou parcial no Inspector mesmo quando restam relatos em Traces.

## Matriz de ciclo e limites

Referências de seletores R165 já registrados. Não foram reexecutados nesta investigação.

| Requisito | Mecanismo e controles focais | O que ainda precisa de prova integrada |
| --- | --- | --- |
| Dormência | health/inspection.rs:23–50 emite contagem zero antes do loop observado. HEALTH1, INS1 e WIRE5 distinguem zero declarado de ausente. | Abrir sem demanda e sem solicitação de traço, depois com traço, conferir no dono nenhuma aquisição nos dois casos. |
| Demanda elegível | health/mod.rs:216–242 instala watch antes da amostra para cobrir notificações concorrentes. HEALTH2/4 e INS2 exercitam primeira demanda e falha sem publicação ativa. | Exercitar consumidores reais e correlacionar instante da aquisição e publicação, inclusive recusa. |
| Compartilhamento | HEALTH3, INS1 e BRK1–3. Uma inscrição Health compartilhada. Uma assertion por endpoint do broker com chaves distintas, não uma global para todos os endpoints. | Dois consumidores distintos no mesmo proprietário, duplicata e segundo endpoint isolado. |
| Último consumidor | HEALTH5/7, TRIM1–3, ST1–3. Trim decide com a posse viva no dono. END1–6 examinam retirada Binder separadamente. A opção remota indisponível no Studio não consulta o serviço. | Morte de um consumidor mantendo o outro, saída do último, recusa de Trim enquanto ocupado. Comando remoto autenticado pertence aos controles posteriores. |
| Reativação | HEALTH6, INS1, COST3/6. Uma geração por transição de zero a positivo. Exaustão não pode fabricar nova geração. | Comparar antes e depois no mesmo lançamento e repetir com nova identidade. |
| Ausência de resíduos | HEALTH8 acompanha FDs em processo isolado. SUSP2/3 e INS3 tratam falha, ciclo nativo e Drop. Fechamento de FD isolado não confirma o sucesso interno de notify_cancel. | Inventariar no host inscrição, assertions, descritores e recursos retidos após liberação e após encerramento sem confundir SIGTERM com confirmação. |
| Inspeção passiva | HEALTH1/9, COST1–5, TRACE1–3, WIRE1–7, ADM1–8, BR1–4, BVIEW1–3 e PROJ1–2 separam dono, produção e projeção. event_source pode drenar eventos, não serve de getter. | Navegar entre as duas páginas e trocar filtros e sessão sem acordar produtores, modificar posse ou provocar novas linhas. |

Na fase 4 executar em laboratório privado a mesma carga autorizada em QuickCore, Hybrid e SystemServer, anotando gates elegíveis por regime. Separar builds com e sem instrumentação, observador desabilitado, observador ativo sem Studio e observador ativo com Studio. Conservar origem, linha, duração, CPU, esperas, alocações, memória residente, descritores, chamadas nativas e volume escrito. Comparar distribuição de latências e caudas sob a mesma carga. Ausência de serviço em um regime não comprova dormência. Uma série interrompida exige marcação de evidência incompleta. O painel não substitui a contagem independente do recurso. Integração real, medições, regressão e baseline seguem reservadas ao lote.

## Red focal

Em fe76cecc, um processo por seletor, evidence-run com umask restaurada, nice -n 15 python3 -B -m unittest tests.reconstrucao.gate_limits.GateLimits.<método>. LMT1 061348.zZWMwPlR falhou por retornar Suspend no lugar de Health. LMT2 061350.KtSItHXC passou no controle preexistente de orçamento e desempate. LMT3 061351.jyWAdkR6 falhou na ausência de policy no painel. Ajustada só a visibilidade do dublê Presence para coincidir com a função pública. Nenhuma medição de tempo inferida desses focais.

## Resultado local

Admin conserva as N−1 linhas tipadas mais recentes no diário da sessão. Quando há espaço para duas e só apareceu um tipo, a última posição prefere o relato mais recente do tipo ausente. Na ausência dele fica a candidata original. N=1 mantém a última linha e N=0 não toca nos workers. Há uma passagem reversa e dois indicadores locais. Se apenas um dono está presente, a busca pode visitar os 4096 eventos já decodificados em vez de parar no 400º. A formatação continua limitada a N, com uma só consulta a logs e sem nova leitura do arquivo. O ganho é a cobertura do dono silencioso sem crescer o orçamento. Nenhuma garantia por endpoint nem reserva após merge global.

SuspendEndpoint::policy e resource expõem os mesmos literais fechados de parse e trace_text. Em suspend_detail, a primeira linha disponível fundamenta os dois rótulos comuns ao schema, após as saídas de ausência de evidência. A política permanece informativa e o painel não adquire a posse nem constrói uma segunda projeção.

| Seletor | Green | Refactor |
| --- | --- | --- |
| LMT1 | 061512.UEw2aZgD | 061528.TjSxcbqH |
| LMT2 | 061514.TJt4HXtu | 061529.rUDgQUxm |
| LMT3 | 061515.4r77r6Zm | 061530.wVlSpzAC |

Cada recibo acima terminou em 0. Os controles incluem a inversão do excesso de Health e Suspend, diário de um tipo, linhas sem relatório, busca por ID e caminho da linha. O Refactor vinculou os indicadores ao ramo de formato realmente emitido. O teste conta formatações pela passagem por gate_id e trace_text. Não executa a GUI, a ingestão JSON ou acesso ao host. A compatibilidade da projeção real continua sujeita à compilação integrada e às provas de interface.
