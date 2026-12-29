# AET-245 · Studio, coleta e estado da janela · 250 e 276

## Plano anterior à edição

Base 3d393b00, sequência da [revisão nominal](migracao_studio.md). Separar a seleção de fontes (collect/feeds.rs) da seleção por sessão e de suas projeções (collect/session.rs), preservando a propriedade do coletor, respostas, leitura e observação em collect/mod.rs. Separar navegação (studio/navigation.rs) da substituição da aquisição e entrega assíncrona (studio/updates.rs). O dono do estado, Render, autorizações, diálogos e pedidos externos ficam em studio/mod.rs. Reexportar as entradas públicas, restringir novos acessos a pub(super). Migrar literalmente os testes internos de collect para a fachada. Reverter a unidade junto das montagens dos pilotos desta campanha. Sem novo serviço, capacidade, política de Settings ou fonte de afirmações sobre o runtime.

1. R245-SCOL1 test_history. Em Feed::Apps (collect:678) comparar a identidade do histórico atual com uma nova alocação Arc::default descarta a segunda alocação em toda entrada após o teste de frescor. Contar construções de History::default no predicado e exigir carregamento quando vazio, ausente ou alterado e preservação no mesmo nome.
2. R245-SCOL2 test_feeds. Em pump (studio:1261) Want::feeds depende somente de page e github. Reutilizar no turno a lista ordenada de despacho, alterando apenas o filtro beats a cada espera. Medir chamadas durante três passagens, com fixação de sessão no meio, retorno a passagem cheia, sem reter entre turnos. watched e period continuam consultando fontes dinâmicas.
3. R245-SCOL3 test_turn. Injetar conclusão antiga e atual no corpo dos dois callbacks após o laço. A entrega dos feeds já compara turn, mas announce e watched confiam no descarte da tarefa. Exigir nenhum efeito atrasado também nesses dois pontos. A injeção verifica a defesa local e não demonstra uma corrida reproduzida em GPUI.
4. R245-SCOL4 test_routes. Verificar destinos, namespace, integridade literal do legado, IDs e caminhos exatos de Inspector e Traces, ausência de ação do runtime, preservação da fila e recuperação do observador. Adaptar apenas leitura e visibilidade nos extratores novos. Não executar legado, GUI nem Cargo nesta janela.

Os quatro seletores usam tests.reconstrucao.studio_collect.StudioCollect. Ferramentas e dados de teste permanecem separados das contas e sessões pessoais.

## Resultado da revisão por método

Inventário comparado por corpo com 3d393b00, descontando a passagem dos auxiliares privados chamados pelo pai para pub(super). Só step e pump tiveram alterações internas. A tabela usa as linhas de destino antes de eventuais diferenças de formatação. Os blocos originais de teste foram conferidos separadamente.

| Arquivo | Métodos e linhas | Decisão e trabalho restante |
| --- | --- | --- |
| collect/feeds.rs | Page::all 49, for_users 53, name 59, icon 80, shows_build 101, feeds 105 | Manter ordem de grupos, filtragem de modo, rótulos e intervalos de Build. A seleção por página é uma fatia estática. |
| | Feed::beats 167 e name 174, Scope::at 214, Want::feeds 241 | Manter grupos de atualização periódica, rótulos e vínculo com diretório de origem. Want insere Sessions e Run, filtra Issues por github, garante Build e adia Sizes e Issues por ordenação estável. Inspector pede Usage e Focus. Logs pede Agents, History e Logs. |
| collect/session.rs | default 6, SessionChoice::from_session 28, pin 34, id 51, inspector 60 | Preservar a seleção genérica que admite prefixo e prefere sessão viva. Inspector com alvo explícito só aceita id e caminho fixados. pin adia se não há sessões, prefere id completo único, recusa colisão e nunca converte indisponibilidade em seleção implícita. id permanece a tradução usada por Art e páginas genéricas. |
| | Collector::preview_change 72, clear_focus 112, focus 123 | Preservar a prévia de Graphics em Performance, a retirada de relatório, frames e serviços antigos e a revalidação de versão, origem e elegibilidade. A leitura com frames difere da leitura com liberações, mesmo quando os demais campos coincidem. Não reutilizar por tamanho ou PID. |
| | log_sources 185, focus_session 205 | Uma regra para observação e leitura. Scope::Any limita as duas origens recentes de cada classe. Scope::Exact requer ambos os campos. Evitar guardar referências entre atualizações da lista. O leitor específico do Inspector continua usando inspector. |
| collect/mod.rs | Batch::count 68, settled 71, Data::pending 129, live 135, session 138, release 142 | Manter contagens e conclusão independentes, leitura de pendências e resolução do id atual. A liberação revoga registros em mudança de escopo, remove fontes abandonadas e retém apenas as exceções de dados lentos. |
| | WatchPlan::add 231, session 239, children 246, workers 282 | Preservar limite de 96, deduplicação, controle de cobertura incompleta, diretórios de journals, filtragem de tipos de arquivo e nomes de trabalhadores. O atraso de redescoberta protege contra falha ou observação parcial. |
| | Collector::scan 298, first 302, due 306, step 318 | scan só em teste. Preservar entrega por turno, versão e tempo de atualização. step retém as consultas de sessão e as origens Apps atuais, inclusive CLI, versão do ambiente e prazo de 30 s. Em Apps substituir apenas a comparação de identidade impossível com Arc novo pelo primeiro item ausente ou diferente. Essa recusa de reuso também cobre histórico vazio com lista vazia. |
| | art 460, run 476, board 522, sample 548, own 558, logs 577 | Manter leitura incremental, escolha de execução, verificação de quadro e cadência, medições do processo e junção dos registros. A chave de Art por tamanho e id permanece preexistente, sem estendê-la ao Inspector. |
| | watched 597, measuring 669, period 678 | Manter rediscovery de fontes, recência de relatório de 300 s e decisão por atividade atual. Não misturar cadências de 1, 2 ou 5 segundos com espera apenas por arquivo. A releitura em measuring e as outras duas chamadas a want.feeds em watched e period continuam mensuráveis separadamente. SCOL2 cobre somente o despacho. |
| studio/mod.rs | now 35, focus_handle 192, find_workspace 198, new 221, prepare 312, restyle 350, save 363, set_developer 377, notify 385 | Preservar origem, ordem de preparação e apresentação, preferências, saída de página incompatível, notificações limitadas. Nenhum atalho para autorizar operação por resultado de sessão. |
| | follow 409, follow_then 417, plan_launch 477, measure 488, import_bench 505, open_app 541, show_window 546, run_group 558, rerun 562 | Preservar ações explícitas, processo externo e callback, erro, sequência de medições e atualização. Esses caminhos não viram parte da leitura de Gate. |
| | choose_apk 585, inspect 601, install 625, choose_repository 635, edit 683, copy 704, export 708, confirm 731, render 754 | Manter vínculo com inspeção atual, confirmação, mudança de workspace, prompts e despacho das ações e controles. Não mover alterações de ambiente ou arquivo para o observador. |
| studio/navigation.rs | go 5, back 18, pages 24, nth 29, logs_of 35, dismiss 49 | Preservar histórico, filtro de páginas por modo e mudança de escopo. Na troca de página go inicia a observação. Em Logs já montado a retomada é explícita. |
| | palette 55, index 66, find 103, sidebar 118, header 264 | Manter escolha de foco e atualização em segundo plano condicionada ao coletor de origem. Controles visuais e solicitações de preferência no fluxo anterior. |
| studio/updates.rs | want 5, feeds 32, acquire 38, refresh 71, announce 78 | A aquisição incrementa turn, revoga escopos, desfaz seleção pausada abandonada, retém só feeds ainda presentes e cancela a tarefa anterior. Sem janela visível ou raiz não há nova tarefa. refresh incrementa a época. announce só compara transições com o estado anterior. |
| | watch_timer 128, pump 136 | Atualizações continuam sob exclusão no executor. Sessions fixa a origem antes de Focus, o filtro de beats permanece dinâmico. Um Vec de despacho por turno, retido pela duração da aquisição. Após esperas, tanto anúncio quanto publicação da contagem de fontes conferem o turno. Canal de uma notificação e compensação após registro intactos. Isto não cancela uma leitura em andamento nem suprime I/O já disparado. |

### Provas e reprodução

Em macOS 27.0 arm64, rustc 1.100.1, Python 3.11.6, memória livre acima de 25%, mais de 2 GiB disponíveis, sem outro Cargo. Nome individual após tests.reconstrucao.studio_collect.StudioCollect. O piloto compila separadamente dados fictícios sob diretório privado com a infraestrutura de selecao. Recibos locais com prefixo run-20261229-.

```sh
~/.local/share/aether-context-tools/bin/evidence-run /bin/sh -c 'umask "$1"; shift; exec "$@"' sh "$(umask)" env CARGO_BUILD_JOBS=1 CARGO_NET_OFFLINE=true nice -n 15 python3 -B -m unittest "tests.reconstrucao.studio_collect.StudioCollect.$metodo"
```

| Método | Red, 1 | Green, 0 | Refactor, 0 |
| --- | --- | --- | --- |
| test_history | 033656.hxwlJNks | 033730.iw6XFOCz | 033834.HrK4gu9p |
| test_feeds | 033659.o0mwHo3k | 033733.uo9OShbt | 033835.rNTuTsrH |
| test_turn | 033700.D8IFBlHF | 033733.1EeQNv68 | 033836.MGHmEYuj |
| test_routes | 033700.1zcLKH8L | 033734.lXgpfzDn | 033837.TIcZbtS7 |

Em SCOL1 as cinco construções descartadas passaram a zero, mantendo quatro carregamentos em cinco decisões. No Refactor um único first().is_none_or evita decompor a ausência em duas consultas. Em SCOL2 três chamadas passaram a uma por turno nos dois turnos, com sequência completa, periódica e completa. O comentário registra a dependência exclusiva da página e preferência de consulta. Em SCOL3 a injeção antiga alterava (anúncios, notificações, observados) para (1,1,777) e passou a conservar (0,0,12), com entrega posterior válida (1,1,23). SCOL4 exigiu a migração de ambos os módulos e confirmou o hash do bloco congelado. Sem medição de tempo ou consumo físico.

### Controles afetados

Mudanças restritas às montagens. studio_sources.py resolve os filhos reais do coletor por atributos de caminho no texto temporário de integração, preservando o namespace e o corte anterior ao bloco congelado. Os extratores por fragmentos usam os filhos correspondentes. O seletor avulso adapta apenas a visibilidade de id para o contexto de raiz da prova. Nomes dos controles conforme cases.tsv, um por execução com código zero.

- PUMP 033837.fuQctPud, KEY 033837.2PRmpjQP, FILTER1 033837.FJ9Zgmgn, FILTER2 033838.NywDPzhu, VIEW1 033839.xooEnXKj, VIEW2 033839.VTH9yljE.
- SEL1 033840.jtQ8zn2b, SEL2 033840.bLWmhLh5, SEL3 033841.fIMc1vLj, SEL4 033841.UbcP1XcO, W1 033842.VcYRT7QA.
- PATH1 033842.kngvU0wB, PATH6 033843.pt8OzfZ2, repetidos em 033849.JfuniOxu e 033850.2NVJsjyO com localização transitória de sessions/mod.rs ou sessions.rs coordenada com a migração do Admin. LOG1 033843.Ro9BsiPY, LOG3 033844.KNsCbiuy.
- STX2 033844.RyEwHflm, STX3 033845.q5iMkaec, STX4 033846.R61EhDhN, STX6 033846.lVJws8M9. STX1 e STX5 mantêm corpos de origem anteriores, em mod.rs e overlay.rs.

A conferência de Cargo, integração Admin com focus_version, frame_source, offer_report, binder_release, observação nativa PATH2–5, verificação final de inventário e sincronização cabem à coordenação. Nenhum desses resultados foi presumido. RTK daily para resumos, Context Mode para retomada, seleção por fonte, análise dos corpos e leitura dos resultados dos pilotos. Verificação direta posterior dos trechos que mudaram de arquivo e das montagens.
