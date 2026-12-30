# Reconstrução do Core · diagnóstico

29/12/2026 · AET-241, fase 3 · [QuickCore e reconciliação da onda 2](quickcore_auxiliares.md). Notes exibiu 25 frames com os auxiliares do mesmo build. Seguem abertas a revisão das alterações locais e a consolidação de Pacotes.

[AET-241 e condições de aceite](../../../tasks/241-reconstrucao-core.md) · 28/12/2026 · marco/m07.5 · base 977a6640df28f8a3775657f622c7ab6615773265. A evolução funcional do M07.5 está suspensa. Plano aprovado para a fase 3. A regressão final exige autorização específica.

[Plano em implementação](plano.md) · [Matriz de validação e reversão](matriz.md) · [Migração por arquivo](indices/migracao.tsv) · [Tarefas 241–256](../../../tasks/README.md#migração-do-core-e-revisão-do-qgk)

## Cobertura acumulada sobre a árvore de abertura

| Unidade | Resultado | Limite |
|---|---:|---|
| Arquivos versionados inventariados | 3.642 | Conteúdo local inicial, incluindo 18 modificados |
| Arquivos lidos integralmente | 3.642 | 647 séries JSONL com análise estruturada e 2995 outros arquivos, incluindo tabelas lidas por registro |
| Arquivos analisados individualmente | 3.642 | Doze campos por caminho e revisão transversal |
| Análises integrais pendentes | 0 | Cobertura documental e estática da base, sem novo aceite funcional |
| Arquivos refatorados na fase 1 | 0 | Implementação iniciada na fase 3 |
| Entradas locais fora do Git principal | 28 | 27 arquivos e a raiz do repositório independente website, preservados separadamente |

[base.tsv](base.tsv) fixa a árvore inicial por caminho, estado, bytes, linhas e SHA-256. Um traço em linhas indica presença de byte nulo. O hash descreve os bytes da abertura, inclusive para os documentos atualizados depois. O estado local de 18 arquivos não pode ser reproduzido apenas com checkout. Cópia privada e patch em ~/.local/share/aether-context-tools/logs/reconstrucao.vFMtdNjh, conferidos contra a árvore. Não anexar esse arquivo de trabalho ao Git. A captura inclui conteúdo de website, que tem governança própria. Não foram varridos caches ignorados, artefatos pessoais ou checkouts externos como se pertencessem à revisão. Conferir separadamente os insumos de essentials, dependências upstream e o escopo de material auxiliar.

Os TSV de análise usam a chave caminho. As doze colunas são caminho, responsabilidade observada, dono, dependências, consumidores, coesão, acoplamento, duplicação, reutilização, destino candidato, prioridade e justificativa. Ausência de linha significa pendência. O destino só pode ser decidido depois de verificar consumidores e alternativas. Não somar referências parciais como leitura. Conferir o hash antes de reutilizar uma análise.

| Frente | Leituras | Evidência de investigação |
|---|---:|---|
| [Core](core.tsv) | 10 | [QGK, sessão, controle e lançamento](core.md) |
| [Catálogo](catalogo.tsv) | 3 | [Precedência, permissões, recibos e digest](catalogo.md) |
| [Android](android.tsv) | 3 | [Admissão, manifesto, Binder e integridade](android.md) |
| [Linux](linux.tsv) | 3 | [Projeção de arquivos, descritores, FFI e recuperação](linux.md) |
| [Fronteiras](fronteiras.tsv) | 8 | [Dependências, JSON, preferências e recursos](fronteiras.md) |
| [Perfil](performance.tsv) | 6 | [timed, CLI, launcher e Settings](performance.md) |
| [Governança](governanca.tsv) | 9 | [Testes, CI e casos fora do índice convencional](governanca.md) |
| [abertura](abertura.tsv) | 4 | [Regimes, ambiente, containers e vizinhos](abertura.md) |
| [preparo](preparo.tsv) | 6 | [Cache de pacote, atualização e splits](preparo.md) |
| [manifesto](manifesto.tsv) | 7 | [AXML, recursos, Activity e entrega](manifesto.md) |
| [instalacao](instalacao.tsv) | 8 | [Instalação, visibilidade e persistência](instalacao.md) |
| [apresentacao](apresentacao.tsv) | 9 | [SurfaceFlinger, eventos e camadas](apresentacao.md) |
| [diretorios](diretorios.tsv) | 4 | [Projeção privada, recuperação e referências](diretorios.md) |
| [elf](elf.tsv) | 24 | [ABI, admissão, snapshots e W^X](elf.md) |
| [worker](worker.tsv) | 9 | [Workers, processos e prontidão da sessão](worker.md) |
| [binder](binder.tsv) | 8 | [Filas, autoridade, entrega e arena](binder.md) |
| [sockets](sockets.tsv) | 15 | [Aliases, espera, fechamento e netlink](sockets.md) |
| [insumos](insumos.tsv) | 43 | [Compilação, projeções e chaves de Settings](insumos.md) |
| [armazenamento](armazenamento.tsv) | 16 | [Volumes, arquivos e persistência](armazenamento.md) |
| [encerramento](encerramento.tsv) | 10 | [Drenagem, verificação e recuperação](encerramento.md) |
| [autorizacoes](autorizacoes.tsv) | 17 | [Permissões, AppOps e Settings](autorizacoes.md) |
| [confianca](confianca.tsv) | 10 | [Assinaturas e atualização silenciosa](confianca.md) |
| [adaptador](adaptador.tsv) | 2 | [Entrada hospedada e diferencial](adaptador.md) |
| [imagens](imagens.tsv) | 27 | [Catálogos, bytes e procedência](imagens.md) |
| [concorrencia](concorrencia.tsv) | 16 | [Threads, mutexes, sinais e relógios](concorrencia.md) |
| [governo](governo.tsv) | 10 | [Dez perguntas sobre a governança pelo QGK](governo.md) |
| [autoridade](autoridade.tsv) | 14 | [Identidade, serviços e escopo de autorização](autoridade.md) |
| [execucao](execucao.tsv) | 33 | [Entrada, TLS, memória e publicação](execucao.md) |
| [consumidores](consumidores.tsv) | 3 | [Oferta, efeito e consumidor Binder](consumidores.md) |
| [series](series.tsv) | 647 | [Leitura estruturada integral dos JSONL e custos históricos](series.md) |
| [comandos](comandos.tsv) | 24 | [Comandos e Settings](comandos.md) |
| [zephyr](zephyr.tsv) | 20 | [Compositor e apresentação](zephyr.md) |
| [atividades](atividades.tsv) | 35 | [Autoridade de atividades e permissões](atividades.md) |
| [tempos](tempos.tsv) | 11 | [Instrumentos e identidade da carga](tempos.md) |
| [janela](janela.tsv) | 20 | [Apresentação Swift e cenas](janela.md) |
| [cruzamento](cruzamento.tsv) | 34 | [Dependências, boot e integridade da AET-169](cruzamento.md) |
| [studio](studio.tsv) | 68 | [Administração, catálogo e Studio](studio.md) |
| [hospedeiro](hospedeiro.tsv) | 24 | [Darwin, instalação e pontes](hospedeiro.md) |
| [pacotes](pacotes.tsv) | 24 | [Pacotes e consultas Android](pacotes.md) |
| [restantes_core](restantes_core.tsv) | 33 | [Contratos e utilitários restantes de Core e shared](restantes_core.md) |
| [display](display.tsv) | 10 | [Tela lógica e entrada](display.md) |
| [coleta](coleta.tsv) | 3 | [Fidelidade dos perfis e dos gráficos de CPU](coleta.md) |
| [linux_restante](linux_restante.tsv) | 23 | [Contratos e estado Linux](linux_restante.md) |
| [servicos_android](servicos_android.tsv) | 14 | [Propriedades, serviços e Settings](servicos_android.md) |
| [execucao_restante](execucao_restante.tsv) | 12 | [Execução e inspeção AET](execucao_restante.md) |
| [web_android](web_android.tsv) | 23 | [WebView e adaptadores](web_android.md) |
| [diferenciais](diferenciais.tsv) | 34 | [Comparação e publicação](diferenciais.md) |
| [medicoes](medicoes.tsv) | 55 | [Latência, consumo e validade dos registros](medicoes.md) |
| [fachadas](fachadas.tsv) | 24 | [Fachadas Android](fachadas.md) |
| [estado_android](estado_android.tsv) | 37 | [Estado, Binder e runtime](estado_android.md) |
| [daemons_android](daemons_android.tsv) | 15 | [Serviços de sessão](daemons_android.md) |
| [fixture_servidor](fixture_servidor.tsv) | 70 | [Provas do SystemServer](fixture_servidor.md) |
| [fixture_visual](fixture_visual.tsv) | 35 | [Fixtures gráficas e visuais](fixture_visual.md) |
| [fixture_quickcore](fixture_quickcore.tsv) | 47 | [Referências do QuickCore](fixture_quickcore.md) |
| [fixture_recursos](fixture_recursos.tsv) | 58 | [Recursos de memória, framework e mídia](fixture_recursos.md) |
| [laboratorio](laboratorio.tsv) | 104 | [AET-130 e elegibilidade de medições](laboratorio.md) |
| [fixture_dex](fixture_dex.tsv) | 50 | [DEX, ART e heap alto](fixture_dex.md) |
| [fixture_aosp](fixture_aosp.tsv) | 56 | [Perfil e transformação do AOSP](fixture_aosp.md) |
| [fixture_nativa](fixture_nativa.tsv) | 69 | [ABI, namespaces e Binder](fixture_nativa.md) |
| [fixture_identidade](fixture_identidade.tsv) | 73 | [Contas, armazenamento e identidade](fixture_identidade.md) |
| [fixture_grafica](fixture_grafica.tsv) | 67 | [Flutter, EGL e composição de janelas](fixture_grafica.md) |
| [roteiros](roteiros.tsv) | 97 | [Roteiros, gestos e aprovação visual](roteiros.md) |
| [suporte](suporte.tsv) | 51 | [Evidência, supervisão e painel](suporte.md) |
| [studio_recursos](studio_recursos.tsv) | 53 | [Fontes, ícones e dependências do Studio](studio_recursos.md) |
| [distribuicao](distribuicao.tsv) | 42 | [Identidades, distribuição e recursos](distribuicao.md) |
| [fixture_restante](fixture_restante.tsv) | 95 | [Controles e instrumentos complementares](fixture_restante.md) |
| [historico](historico.tsv) | 77 | [Populações, unidades e desfechos](historico.md) |
| [ativacao_servicos](ativacao_servicos.tsv) | 4 | [Fecho por operação e executor de boot](ativacao_servicos.md) |
| [diferenciais_sub](diferenciais_sub.tsv) | 51 | [Provedores, ART, ARM64 e runner](diferenciais_sub.md) |
| [diferenciais_af](diferenciais_af.tsv) | 78 | [Controles de Activity, ART e Framework](diferenciais_af.md) |
| [diferenciais_gz](diferenciais_gz.tsv) | 97 | [Gráficos, contratos e reprodução](diferenciais_gz.md) |
| [instrumentos_a](instrumentos_a.tsv) | 72 | [Coletores de laboratório até a AET-149](instrumentos_a.md) |
| [capturas](capturas.tsv) | 66 | [Identidade de imagens e estados observados](capturas.md) |
| [registro](registro.tsv) | 32 | [Logs, tempo civil e identidade de processo](registro.md) |
| [instrumentos_b](instrumentos_b.tsv) | 98 | [Instrumentos de captura e análise](instrumentos_b.md) |
| [operacao](operacao.tsv) | 27 | [Operação local e manutenção](operacao.md) |
| [evidencia_a](evidencia_a.tsv) | 37 | [Documentos experimentais iniciais](evidencia_a.md) |
| [evidencia_b](evidencia_b.tsv) | 67 | [Serviços e validações posteriores](evidencia_b.md) |
| [pares](pares.tsv) | 28 | [Comparação dos eventos por chave e ordem](pares.md) |
| [apresentacoes](apresentacoes.tsv) | 5 | [GPU e apresentação por ID](apresentacoes.md) |
| [perfis](perfis.tsv) | 47 | [Conservação das amostras por thread](perfis.md) |
| [tarefas_a](tarefas_a.tsv) | 99 | [Inicialização, execução e critérios de 001 a 099](tarefas_a.md) |
| [tarefas_b](tarefas_b.tsv) | 49 | [Gates e divergências de 100 a 149](tarefas_b.md) |
| [tarefas_c](tarefas_c.tsv) | 48 | [Autoridades e coortes de 150 a 199](tarefas_c.md) |
| [tarefas_d](tarefas_d.tsv) | 42 | [Marco atual, quadro e gerador](tarefas_d.md) |
| [integracao](integracao.tsv) | 13 | [Contratos da integração legada](integracao.md) |
| [artefatos](artefatos.tsv) | 12 | [Assinaturas, relatórios e patches](artefatos.md) |
| [auxiliares](auxiliares.tsv) | 13 | [Insumos, mapas e interfaces](auxiliares.md) |
| [raiz](raiz.tsv) | 6 | [Vitrine, marcos e proveniência](raiz.md) |
| [pesquisas](pesquisas.tsv) | 42 | [Pesquisas históricas e continuidade](pesquisas.md) |
| [engenharia](engenharia.tsv) | 17 | [Engenharia e diário](engenharia.md) |
| [normas](normas.tsv) | 21 | [Arquitetura, ADRs, contratos e roadmap](normas.md) |

## Análise transversal

[Diagnóstico e baseline](diagnostico.md) · [Dependências e arquivos extensos](dependencias.md) · [Fluxos do Core e QGK](fluxos_core.md) · [Fluxos Android](fluxos_android.md) · [Invariantes de segurança](invariantes.md) · [Custos e orçamentos](custos.md). As notas por onda abaixo preservam a situação no momento da leitura. O diagnóstico consolida pendências e revisões posteriores.

[Duplicações, literais e controles de equivalência](duplicacoes.md). São 533 atribuições P0, 1.763 P1, 1.315 P2 e 31 P3. A prioridade de um arquivo pode decorrer de um contrato crítico preservado e não representa contagem de defeitos.

## Como interpretar os levantamentos

Nos 655 arquivos Rust da base, 282.691 linhas, a leitura sintática com syn 2.0.119 sem expansão de macros identificou 10.015 definições com corpo em 619 arquivos. [functions.tsv](functions.tsv) informa arquivo, primeira linha pelo identificador, última linha pelo bloco, nome, estimativa de decisões mais um, profundidade máxima de blocos, bytes da representação normalizada, impressão do corpo em tokens, impressão estrutural e presença de atributo terminado em test. A métrica de decisões soma if, while, for, loop, ?, operadores lógicos e braços de match após o primeiro. Não equivale ao grafo de controle compilado. Um bloco externo inclui os blocos aninhados. Uma primeira passagem contou 52 visitas repetidas a funções aninhadas e foi descartada. A conferência da chave arquivo, início, fim e nome passou no resultado corrigido.

A impressão usa DefaultHasher apenas para agrupar candidatos no mesmo levantamento. A normalização conserva delimitadores, operadores e palavras de controle principais, abstrai identificadores e literais. Em src com pelo menos 150 bytes normalizados e sem atributo direto de teste, cinco grupos de tokens iguais abrangem 11 definições. Dezessete grupos estruturais abrangem 35, incluindo grupos textuais. Há auxiliares de testes nesse filtro. Não somar os conjuntos, nem tomar o hash por equivalência. [referencias.tsv](referencias.tsv) permite buscar nos dois sentidos pelos caminhos escritos, com as limitações de [fronteiras](fronteiras.md).

[legado.tsv](legado.tsv) contém 2.329 declarações e entradas em 438 arquivos. São 1.826 definições Rust com atributo, 424 funções Python com prefixo test_ e 79 registros de cases.tsv sem comentários. Preservar também [roteiros e verificadores](governanca.md). Não equivalem a testes executados. Faltam expansões, parametrizações, features, casos ignorados, integração nativa, scripts e classificação por contrato. Novas provas devem ter IDs e histórico Red–Green–Refactor distintos.

* [Diário, build 0.23.71+229](../../progress/engineering-log.md#performance-and-build-results) registra 1.573 testes, 18 de Settings. Não extrapolar para a árvore modificada.
* [Última M00 registrada, encerramento do M07](../../engineering/baseline-m00.md) em 23/12, run-20261223-134458.KcGEk6Db. Houve 1.001/1.001 convencionais e 78/78 classificações esperadas, com 67 equivalências, dez diferenças conhecidas e uma divergência registrada. Não confundir as 14 classificações Perfect de M07 com revalidação atual.
* O resultado diferencial avulso disponível na abertura identificava 4a6b3578 alterado e um caso. A inspeção inicial de processos não mostrou executor Cargo ou Aether ativo. Nenhuma bateria retomada.

## Evidência local e continuação

28/12/2026 · Planejamento sobre c60647e5. Em run-20261228-160121.bCkWwy7I foram conferidos hashes de abertura das origens preservadas, links locais, árvores, destinos, colisões de módulos, IDs, quadro e grafo. Catálogo local com 254 entradas. AET-207 já existia no resumo e no arquivo de tarefa, agora também na tabela com as pendências anteriores. Títulos técnicos em inglês completados sem publicação de Issues. A comparação privada em run-20261228-160052.Ixsi7bRd retornou diferença em duas das 356 entradas, ambas metadados .DS_Store de website e seu .git. Não restaurar por cima do estado local. As 18 alterações rastreadas de abertura preservam os hashes.

**Armazenamento e GUI.** A remoção pedida de target/release/build também retirou duas dependências de execução do binário local sem bundle. [activity.rs](../../../src/core/app/activity.rs#L459) seleciona OUT_DIR e [presenter.rs](../../../src/core/app/activity/presenter.rs#L85) compara o conteúdo antes de usar janela Swift e biblioteca de páginas web. A execução com bundle procura host/ em outra raiz. Em run-20261228-160220.WduF6M8l foram conferidas cópias temporárias extraídas do próprio executável e suas assinaturas, 841.504 bytes de aether-window e 351.184 de aether-web.dylib. A raiz de builds foi mantida ausente a pedido. A GUI local que depende dessas saídas requer reposição ou recompilação correspondente antes da abertura. Nenhum app foi executado. AET-246 deve classificar itens de OUT_DIR consultados em execução como recursos necessários mesmo sem descritor aberto.

**Ferramentas na fase 2.** Context Mode local com buscas exatas por fonte, consultas de retomada e processamento de tabelas, inventários e símbolos via ctx_execute. Conferência direta de linhas, origens e artefatos para editar ou suprir lacunas. Corrigido o filtro de tamanho que tratou um binário sem linhas como inteiro. Corrigida a projeção inicial de nove destinos Linux em diretório antes de gravar o plano definitivo. No recorte das 16h, 3.699 fontes elegíveis sincronizadas. O contador nativo ctx_stats registrou 335 chamadas da sessão, sem economia positiva atribuída. O resumo global do RTK indicou 40,7% estimados em 1.939 comandos, incluindo outras sessões. Usados daily e RTK explícitos em resumos, dados exatos e verificações brutas fora deles. Cobertura do índice, uso e redução são métricas diferentes. Sem denominador de leituras diretas para estimar a fração total pelo MCP.

Sobre 9d4aa120, conferências 154247.PALWLEne e 154448.WSOKB8pf, estado 154248.EInxOLkc com duas diferenças de metadados do Finder, sync e stats com 3.671 fontes, verify 154249.izB101BA e busca de ciclo em dependencias.md. Uso agrupado por fonte, ctx_execute para fechamento transitivo, totais e auditoria de referências, inspeção direta de chamadas e assinaturas para precisão. RTK em Git e listagens, estimativa global de 40,7%. ctx_stats com 330 chamadas e 0 B poupado na sessão. O diff 154333.B4kIPArJ detectou espaços finais no novo mapa Android. Correção verificada em 154347.2nA6hSdM.

Sobre aa6dfe92. Recontagem 153758.vXnbGkkT dos 3.642 caminhos e 153759.UqZJAdIv dos índices. Os 18 arquivos modificados de origem foram mantidos. Diferenças externas restritas aos dois metadados do Finder em 153759.EqONxqgR. Sync e stats com 3.664 fontes elegíveis, verify 153803.hlZ5YmMs e busca por memória no catálogo. Buscas por fonte, ctx_execute para tabelas e confronto entre parsers, originais para exatidão e completude incluindo as versões de abertura dos documentos. O ctx_stats registrou 329 chamadas e 0 B poupado na sessão. RTK para Git e inventários, redução global estimada em 40,8%. Não há denominador para estimar a fração de leituras via MCP.

Sobre 999f4fa7, 276 análises novas. Recontagem 152816.yk8N6iQx recusou duplicação de operacoes-g10.sha256, já presente em cruzamento. Corrigido em 152833.gYDDAphA. Originais 152817.fSKkLk0H com a mesma diferença de dois metadados do Finder. Context Mode com buscas por fonte, processamento de inventários e estruturas, leitura integral de precisão para testes, scripts, tabelas e binários. Sync reconciliou alteração concorrente de documentos, stats com 3.646 fontes e verify 152826.WjA1shoZ. Busca de bootstrap em artefatos confirmada. ctx_stats indicou 323 chamadas e 0 B poupado na sessão. RTK em consultas e listagens com estimativa global de 40,1%. Sem economia imputada ao lote.

Sobre 725c09e3, 309 análises novas. Inventário 151940.roKkkqEM. Estado 151941.RBDKsHKg com duas diferenças restritas aos metadados do Finder já identificados. Sync e stats, seguidos de nova sincronização com 3.632 fontes elegíveis e verify 151950.b9Ym17p8. Busca por introspecção em pares.md confirmada. Pesquisas agrupadas por fonte e ctx_execute para inventário e recálculos. Leituras diretas para completude, precisão e arquivo comprimido. O ctx_stats da sessão indicou 318 chamadas e 0 B poupado. RTK em Git e inventários, ganho global estimado de 37,9%. Sem atribuição da economia global a este lote. Limpeza autorizada em 151045.V1EVMRmw, 151128.02vC5unL e 151212.0WyBTAzF, incluindo conclusão após reaparecer um .DS_Store. O uso de target passou de 25.879.812 KiB para 16.449.140 KiB, aferições 151021.uO0uumVu e 151213.LKa57XJy. Mantidos os experimentos e as evidências.

Atualização de armazenamento sobre ded6edd7. Medições 151021.uO0uumVu e 151213.LKa57XJy. Após autorização para excluir target/release/build e material dispensável, removidos caches de compilação sem arquivos abertos. Duas árvores de experimentos com IR preservadas. A primeira tentativa 151045.V1EVMRmw encontrou .DS_Store recriado durante a remoção. Restante em 151128.02vC5unL e 151212.0WyBTAzF. Target passou de 25.879.812 para 16.449.140 KiB em du, e o volume de cerca de 300 MiB livres a 8,8 GiB. Sync 151143.EUzWL84h e verify 151147.JiztJGpX concluídos. A busca exata filestream_logger encontrou registro.md.

Sobre ded6edd7, 396 análises adicionais e recontagem 150656.Y75xBZxb. A tentativa de verificação 150657.hac0ggQc parou na primeira diferença. A comparação completa 150709.dAWAA2NZ registrou 354 de 356 itens iniciais inalterados. As diferenças estão em website/.DS_Store e website/.git/.DS_Store, fora da árvore versionada do Aether. Preservadas as duas versões sem restauração. Falta de espaço em 145815.OQ19FsT6, retomada com coleta de menor memória em capturas.md. Sync 150710.qK8Sul2I bloqueado pela guarda de 1 GiB, verify 150710.GBsLq7VA com desatualização. Status e stats tinham 3.606 de 3.618 fontes elegíveis, quatro antigas e oito pendentes naquele momento. Consultas nativas lentas, incluindo rótulo de pasta sem resultado. Buscas exatas no índice local somente em fontes com assinatura conferida, ctx_execute local em inventários e cruzamentos, leitura direta para completude, exatidão e formatos excluídos. Busca de prepareAppData confirmada no MCP anterior. Sem afirmar indexação dos documentos novos. ctx_stats local com 97,5% históricos e 0% de economia na sessão. RTK global 37,0% em comandos compatíveis. Sem estimativa de fração de leitura.

Sobre 98329ff1, 322 análises adicionais. Recontagem 145614.LlCdtRMO e originais 145615.spqflHlJ. Stats e sync com 3.608 fontes elegíveis, verify 145622.m5Uj5MwH e busca de prepareAppData confirmada. Após lentidão, encerramos buscas seriais próprias redundantes e agrupamos os termos por IDs exatos na mesma FTS local do Context Mode em leitura, conferindo assinaturas. Busca em 179 tabelas, ctx_execute para inventário, esquemas e tempos, leitura direta para precisão, fontes completas, dados não indexados e binários. Logs de recomposição e correções em historico.md. ctx_stats com 288 chamadas e 0 B poupados na sessão, 97,4% históricos. RTK em Git e listagens, ganho global 36,9%. Nenhuma estimativa por lote ou proporção de leitura baseada apenas na indexação.

Sobre e4ef3cea, 412 análises adicionais. Integridade do inventário 144521.0qBKMs4X e dos originais 144525.dZkAxTGK. Consultas por rótulo e termos no índice local, ctx_execute para seleção e consumidores e conferência direta de arquivos inteiros, linhas e versões. Sync e stats com 3.594 fontes elegíveis, verify 144539.JRi5Tk4x. A consulta exata pelo prefixo parcial do digest não produziu resultado. Usar palavras completas. ctx_stats com 256 chamadas e 0 B poupados na sessão, 97,5% históricos. RTK em Git e consultas operacionais, ganho global 36,9%. Sem atribuir economia a esta onda ou inferir fração de leitura pela cobertura do índice.

Sobre 9d540e8a, 390 análises adicionais. Recontagem 143445.Oof0u8bL e integridade dos 356 itens originais 143446.XTobf8sL. Sync de 3.582 fontes elegíveis e verify 143413.BHobfbmC. A pesquisa de 9b3c1363 retornou a seção de laboratorio.md. O prefixo de diretório não funcionou como rótulo. Para as séries lentas usamos exact_search do bridge local em série com assinatura e revisão conferidas. ctx_execute para seleção e inventário, leitura original para análise integral, arquivos binários e precisão. Na soma de linhas a primeira tentativa tratou o marcador binário como inteiro. Recontado separadamente. ctx_stats com 207 chamadas e 0 B poupados na sessão, 97,5% históricos. RTK em Git e consultas operacionais, ganho global 36,8%. Sem percentual de cobertura de leitura ou economia específica da onda.

Sobre 142f3363, 161 análises adicionais. Recontagem 142052.ki79Fde2, preservação dos 356 itens originais 142053.QRNKogpo e correção de SHA ausente em 141940.kua69FJq. Consultas por arquivo em série, inventários com ctx_execute, inspeção direta para contratos, arquivos sem fonte e auditoria numérica em memória sobre o original. Consultas sem fonte explícita foram recusadas e repetidas por caminho. Uma atualização paralela deixou duas fontes pendentes em verify 142103.1LJEo80R. Sync de 3.570 elegíveis, verify 142119.IstKJqNL e busca de inversões em medicoes.md confirmados. ctx_stats indicou 181 chamadas, 0 B de economia de sessão e 97,5% históricos. RTK para Git e listagens, ganho global 36,8%. Sem atribuição de economia por lote ou proporção de leituras.

Sobre b1282601, 46 novas análises. Recontagem 140349.1Yxqu8N2 e integridade dos 356 itens originais 140355.cwMMEZAz. O limite de 1 GiB recusou a sincronização em 135548.gQsP7Skg. Reduzida a concorrência, as pesquisas nativas em originais vigentes e o processamento de inventários via ctx_execute continuaram. O espaço voltou acima do limite sem exclusão de arquivos. Sync de 3.554 fontes, verify 140248.umDiv001 e busca específica por folhas em coleta.md. Os perfis brutos contêm dados locais e foram analisados separadamente em memória sem indexação. Leituras diretas para análise integral e precisão. ctx_stats registrou 158 chamadas, 0 B poupados na sessão e 97,5% de redução histórica de projeto. RTK em Git e consultas operacionais com ganho global de 36,6%. Não atribuir esses percentuais ao lote.

Sobre 42d77137, 150 análises adicionais. Integridade das 356 entradas iniciais em 135306.WnIby90X e 1.244 caminhos sem duplicação em 135316.W7nsu8IH após corrigir delimitadores em dez linhas novas. O sync parcial cobriu 3.547 fontes. As buscas com prefixo de diretório falharam no stdio, repetidas por arquivo exato. O log privado recusado por estar fora da sessão permaneceu no lugar. ctx_execute processou inventário e tabelas a partir da base do projeto e reconferiu as 34 linhas de cruzamento. Leituras diretas de trechos de evidência e fontes para completude. Não há contagem confiável da fração de leituras. Em ctx_stats, 130 chamadas e 0 B poupados na sessão, 97,5% de redução histórica do projeto. RTK via daily e consultas operacionais, 35,7% de ganho global. Sem inferir economia deste lote.

Sobre e1c024e5, 110 análises adicionais. Recontagem run-20261228-134151.XSAK0RsG e preservação de 356 entradas locais em 134046.tfXM9EQ1. A busca exata ocorreu por caminho antes das leituras para edição, confirmação e análise integral. ctx_execute agrupou pendências por formato e diretório. O sync cobriu 3.542 fontes. A primeira verificação em 134124.VgfL9tlF detectou dois arquivos alterados durante a atualização do quadro e do índice, exigindo nova sincronização. ctx_stats registrava 111 chamadas, 0 B poupados na sessão e 97,5% de redução histórica do projeto. RTK via daily e listagens, 33,9% de economia global. Não há denominador para a fração de leituras nem ganho isolado desta etapa.

Sobre 1ccb58cc, 60 leituras de código e 647 análises estruturadas de dados. Recontagem dos 984 caminhos em run-20261228-132743.QiFXlAzU e preservação local em run-20261228-132800.WxbnWDwP. O inventário de séries foi reconferido por ctx_execute em 647 registros de 12 campos e 350.682 valores nas fontes. O filtro limit não é aceito na ponte local. Consultas recuperadas com scope worktree e source exata para as 28 tarefas. Processamento local de logs brutos e publicação só de contagens selecionadas. Leituras diretas para fonte, edição e comparação. Índice em 3.531/3.531 após sync, pesquisa P95 em series.md e verificação run-20261228-132815.69Yr64xS. ctx_stats indicava 94 chamadas e 0 B de economia na sessão. RTK usado em Git e descoberta, ganho acumulado global de 34,2%. Redução de projeto de 97,5% no Context Mode. Sem denominador para atribuir ganho desta etapa.

Sobre c5d52599, 98 novas análises, revisão dos predicados de seleção do JNI e conferência das 277 análises em run-20261228-132020.6Q5ZKn6b. Cópia inicial verificada em run-20261228-132021.oLdp7Buh. Índice 3.518/3.518 em run-20261228-132026.7Vu3k82t, com busca de RELRO em imagens.md. Consultas por caminho em ctx_search, catálogos estruturados por ctx_execute e leituras diretas de exatidão. Metadata bruto ficou local, sem transmissão de URLs. O primeiro filtro de EventHub ignorava APEX e foi corrigido. ctx_stats mostrou 80 chamadas e 0 B de economia na sessão. RTK em Git e consultas operacionais, ganho global de 35,2%. A redução de projeto do Context Mode foi 97,5%. Não há medida de economia isolada desta onda.

Sobre 6ba92a7b, a conferência de hashes, caminhos únicos, 12 campos e links em run-20261228-125344.EaJX18tF incluiu as 179 análises. A comparação privada de 356 entradas com o arquivo de abertura passou em run-20261228-125232.S8LbnlZH. Índice conferido em run-20261228-125355.HqcE6NYM com 3.510 de 3.510 elegíveis, inclusive relatórios em elaboração. A busca por JavacTask recuperou o relatório. Houve buscas por caminho, processamento por ctx_batch e ctx_execute e leitura direta para exatidão após consulta. O primeiro filtro de TSV incluiu formatos alheios, corrigido restringindo a Settings e AppOps. ctx_stats informou 65 chamadas na sessão observada e economia de 0 B. RTK via daily em resumos Git e em listagens. O ganho global de RTK de 36,1% e a redução de projeto de 97,5% em Context Mode não estimam economia deste lote.

Logs brutos de evidence-run em 28/12, com a máscara do chamador restaurada no subprocesso. Conferência do arquivo privado em run-20261228-113531.P7b6NpIM após tratar diretórios e metadados AppleDouble. Análise de funções em run-20261228-113752.X21WUwGJ, inventário em run-20261228-113811.A1matW78 e referências em run-20261228-113923.nFQAK9KS. Validação de chaves, hashes, linhas e links em run-20261228-114202.jy90Py9H. As ferramentas de levantamento são temporárias e locais, não constituem governança implementada. Para reprocessar na máquina de origem, usar list, survey.rs, src/main.rs, census.py e verify.py do diretório privado. Manter os originais. O levantamento só vale para a árvore de abertura.

Context Mode sincronizou 17 fontes desatualizadas inicialmente, chegando a 3.462 elegíveis. Uma busca ampla expirou em 300 s. Buscas por arquivo com aether-context --source e --exact e processamento por ctx_execute via servidor stdio local funcionaram. O servidor recusou leitura do log externo. Foram usadas projeções locais permitidas dos resultados, com leitura explícita no executor Python. RTK ficou nas consultas operacionais e resumos Git. Leituras diretas serviram à conferência de código e edição. Não há denominador confiável de todas as leituras nem economia atribuível exclusivamente à campanha.
