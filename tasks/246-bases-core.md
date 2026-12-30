# AET-246 · Contratos, configuração e recursos do Core

Em andamento desde 28/12/2026 na [AET-241](241-reconstrucao-core.md). Integra o [plano aprovado para implementação](../docs/research/reconstrucao/plano.md). Responsável técnico — Core, domínio e fundação. Dependências — AET-243, AET-244.

## Fronteira e execução

activity.rs decide web_asset, window_asset, counter_asset e script_asset. Limites e fallback se espalham pelos adaptadores. [Análise do recorte](../docs/research/reconstrucao/plano_core.md) e [migração por origem e consumidor](../docs/research/reconstrucao/indices/migracao.tsv). Consultar também os [destinos sem origem anterior](../docs/research/reconstrucao/indices/novos.tsv).

Unificar E29 e E55 com carregamento por chave. Extrair validação de configuração sem I/O e erros tipados com causa local. Manter constantes por contrato.

## Contraprova e recuperação

R246 · Duas primeiras leituras simultâneas, recurso ausente e outro válido, preferência truncada, versão futura e valor no limite.

Um cache geral confundiria versões. Desligar o novo leitor, recompor adaptadores e descartar só estado efêmero próprio.

## Critérios de aceite

- Uma inicialização por chave e geração estável. Falha não contamina outra chave. Preservar precedência, saída, erro e possibilidade de recuperação sem lock global de leitura.
- Antes de implementar, registrar o Red de cada comportamento. Usar só o caso novo exato em Red, Green e Refactor e verificação rápida de compilação. Registrar fixture, ambiente, revisão, esperado, observado, custo e logs em cada passagem.
- Aplicar a [matriz de validação](../docs/research/reconstrucao/matriz.md) e documentar bloqueios, repetições, reversão, impacto na CLI e Settings e diferença frente à abertura. Atualizar a tarefa, o quadro e o diário. Não alterar expectativas legadas.

## Evidência

### Constantes compartilhadas · 30/12/2026

#### Décima segunda rodada

O inventário chegou a 573 constantes. O alocador e o compositor controlam separadamente as concessões e a retenção de texturas. Os dois tetos continuam em 512 MiB, com limite de 64 MiB por buffer e 512 concessões simultâneas. O runtime e os leitores administrativos compilam o mesmo vocabulário de política, recurso e identificador dos eventos qgk.snapshot. O formato dos registros permanece o mesmo.

- Gráficos e Binder passaram em 331 testes Rust (`130440.5IvyWBp4`) e 18 provas de reconstrução (`130414.OFxDGmVv`). Compilação e formatação focais aprovadas em `130413.kwnMfWjr` e `130440.vPvi4qGi`.
- Eventos passaram em 23 testes Rust (`130707.JhHIT3Li`) e 81 testes administrativos (`130643.VgMXZTGE`). Compilação e formatação focais aprovadas em `130645.x9xKacwI` e `130706.0zUqJR5s`.
- Em `130821.YfGTiXPh`, 19 de 20 provas passaram. O seletor de R165-ADM1 recusa o registro R248-VOL1 na linha 921 de cases.tsv. Persistem 17 registros fora do padrão aceito. Nenhuma regra de seleção foi flexibilizada.
- A análise `130750.QfEzEPvG` mantém zero menções a core/constants entre 1.820 diagnósticos. A M00 ainda para em cargo fmt --check (`130709.vuFehR1t`). Os arquivos desta rodada passam na formatação focal. GitNexus voltou a responder após a atualização do índice. O Context Mode conferiu os recibos e o RTK confirmou o escopo Git.

#### Décima primeira rodada

As 564 constantes incluem o tamanho do cabeçalho do recibo do installd. O emissor e o verificador reservam os mesmos 28 bytes antes do nome do pacote. A prova monta os bytes de referência de forma independente. O leitor de ícones importa os atributos de manifesto diretamente e os comentários de seis limites voltaram a acompanhar suas declarações.

- Compilação aprovada em `130059.QIeeoJ4k`. Os 126 testes Rust de `130119.DoC56PBc` e as 49 provas de reconstrução de `130058.R5G2naQn` passaram. A análise estrutural `130213.qMWkJoPq` manteve zero referências a core/constants entre os 1.820 diagnósticos globais.
- A M00 da árvore ativa parou em cargo fmt --check em `130133.Yy5l5rvW`. Entre os 175 caminhos em src, 174 já apareciam em `124924.pu6aHSal`. O restante foi editado na AET-248.
- Para isolar a etapa seguinte, cópias privadas formatadas executaram tests/verify.sh. A revisão de controle anterior a b6c45dad está em `125808.tHdNuzB3`. A revisão 086013a8 em `125718.T2BWyfpV` apresentou 31 erros no alvo de testes da biblioteca. Com os ajustes desta rodada, `130111.ys3PaGQk` apresentou 24 nesse alvo. Todos os pares de mensagem e arquivo restantes com localização ocorreram no controle. A geração de fixtures passou nas cópias. O Clippy interrompeu a execução, sem aprovação da M00.

#### Décima rodada

O inventário soma 563 constantes em `src/core/constants`. A rodada reuniu os rótulos de APK, as raízes de confiança, as máscaras de gravidade e os valores de Binder. Linux e os serviços convertem limites pelo contrato de bytes. As representações de identidade, arquivos e telemetria respeitam as fronteiras entre módulos. Valores exclusivos de ABI, fixtures e implementações do host permanecem com seus donos.

- Compilação com testes, counter-audit e telemetria aprovada em `124828.fwIGdMze`. A análise estrutural `125028.4CsT5udQ` passou de 57 dependências proibidas de constantes para zero, sem alterar a política. Ainda há 1.820 diagnósticos globais, incluindo 15 dependências proibidas em outras camadas.
- Em `125016.oKluRpVs`, 494 testes Rust passaram, seis foram ignorados e um falhou. O teste de transações espera nomes curtos e recebe nomes completos. A mesma divergência ocorre em `125049.7Ort5FyI`, na revisão anterior a b6c45dad.
- Em `125312.AC7JxUeQ`, 162 de 163 provas de reconstrução passaram. A divergência de hash de descriptor_owners é idêntica à da revisão de controle em `124825.Q3IfzTPU`. O teste reconstrói o literal original da chave de ativação e mantém o hash esperado.
- A M00 autorizada parou na formatação em `124827.Ru2TW60t`. Após formatar os 100 caminhos adicionais, `125013.yOkQfpvp` parou na mesma etapa. Todos os caminhos de src restantes já constavam em `124924.pu6aHSal`, antes da refatoração. As fases seguintes não executaram. A regressão permanece aberta.
- Context Mode processou o inventário e a comparação de formatação. Após demora prolongada do MCP, a conferência final usou recortes exatos dos recibos e RTK para os pontos de edição. O índice local passou na verificação e o GitNexus identificou 22 fluxos afetados.

#### Nona rodada

As 556 constantes incluem o teto de 64 MiB do arquivo de telemetria, compartilhado pelo exportador e pelo leitor do Traces. A capacidade de filas e a retenção continuam calculadas pelo tamanho de Event no contrato. O relatório padrão e a fila têm orçamentos independentes. O executável acessa quatro chaves de lançamento pela fachada da biblioteca. O Linux consome a chave de observação pelo contrato, preservando as verificações de presença e de valor em cada ponto.

Recibos do evidence-run de 30/12/2026 em `run-20261230-*`

- Compilação da biblioteca padrão em `123047.i1VVCdCB`, testes com telemetry e counter-audit em `122930.VNXDDS1o` e rustfmt das constantes em `123055.3SXZNBAB`.
- 43 testes Rust em `123035.pflDZGT5`, 81 administrativos em `123116.7BhO7WBa` e 72 provas de reconstrução em `123048.rzeBRYk9` passaram. O leitor verifica explicitamente o teto numérico. A seleção focal exclui o caso de catálogo bloqueado.

#### Oitava rodada

O Core reúne 550 constantes. O runtime e o modelo administrativo compilam o mesmo arquivo de unidades binárias em `units/bytes.rs`. As interfaces não dependem da implementação do runtime. O teste de formatação verifica os dois lados de cada transição entre B, KB, MB e GB. As seis leituras dos XML de configurações usam o mesmo teto. Os limites de linha dos diagnósticos, leitura de logs e extração de ícones conservam seus valores próprios.

Recibos locais de 30/12/2026 em `run-20261230-*` do evidence-run

- Teste das transições antes da mudança em `121657.8NEJZP66`. Depois, 81 testes administrativos em `121758.fOL0Nzsj`, incluindo a leitura de Traces.
- Compilação offline com counter-audit em `122019.WD45Mu4e`, 46 testes Rust em `122114.U4zGCsUH`, 37 provas de reconstrução em `122353.ZE2spF2W` e dois testes avulsos de cabeçalhos ELF em `122221.xXbrYLIR` e `122221.26OuDEVf`. Todos passaram. A prova de perfil usa a abertura relativa da sessão e verifica também as três funções de teste de sobreposição da imagem.
- Rustfmt das constantes passou em `122306.rXbQ3Kvl`. As 33 linhas removidas ou acrescentadas pelo verificador de formato administrativo em `122328.47nkwlFf` coincidem com as de `41aceefd` em `122306.ZSB2HlO6`. Há também diferenças de formatação em consumidores Rust do runtime. Pendem a validação de encerramento e a regularização do catálogo das outras tarefas.

#### Sétima rodada

O Core reúne 541 constantes. O serviço de propriedades e o cliente de inicialização compartilham o comando SETPROP2 e as respostas de erro. Os consumidores de Activity usam os mesmos bits de lançamento, incluindo o bit compartilhado por NEW_DOCUMENT e CLEAR_WHEN_TASK_RESET. A seleção e a verificação de APK importam o teto de inspeção. O nome do atributo estendido de inode tem uma definição em `android/storage.rs`. O Linux o acessa pela fachada Android de inode, preservando a direção das dependências.

Recibos locais de 30/12/2026 em `run-20261230-*` do evidence-run

- Compilação offline dos testes com counter-audit em `114711.4qBbtnc3` e rustfmt das constantes em `115013.wqF6zjAR`.
- As 40 provas de reconstrução em `114940.6fVFlKxm` passaram com os imports de produção nos trechos isolados. A fixture de limite reduzido de APK usa o ajuste paralelo de `cae88e5f`.
- Os 84 testes Rust de `114951.K7XK2vPQ` passaram sem casos ignorados. O seletor de inspeção, a regressão integral e a M00 permanecem fora desta seleção.

#### Sexta rodada

O Core reúne 523 constantes, incluindo seis geradas pelos três pares de domínio e contexto Binder em `android/selinux.rs`. Os 19 domínios extraídos e os UIDs de `FixturePrincipal` reproduzem a tabela anterior após substituição dos nomes pelos valores. A faixa de apps pares continua de 10.011 a 19.999. Áudio reutiliza a faixa de aplicativos e a identidade do Shell. Contas, permissões, arquivos e janelas reutilizam a identidade da plataforma. O provedor de conteúdo usa o MIME de APK compartilhado.

O novo teste `binder_contexts_match_process_domains_with_one_final_nul` verifica UIDs, textos e o terminador NUL de Shell, System Server e System UI contra referências independentes. A prova de visibilidade importa o nome da plataforma no trecho isolado.

Recibos locais de 30/12/2026 em `run-20261230-*` do evidence-run

- Compilação offline da biblioteca em `113413.rJi3DEuB` e dos testes com counter-audit em `113427.pI4Gl0bL`. Rustfmt das constantes em `113554.wBO380kk`.
- 187 testes Rust aprovados em `113513.Q70Vx4Zs` e 79 provas de reconstrução aprovadas em `113533.R8RbsQuQ`. A seleção não inclui o seletor de inspeção bloqueado na rodada anterior. Regressão integral e M00 seguem pendentes.

#### Quinta rodada

O Core passou de 314 para 498 constantes. O catálogo `android/manifest.rs` reúne 175 atributos com nomes e IDs distintos. A comparação com `a2786056` confirmou os 173 pares reais anteriores e os IDs de prioridade e ordem usados nos filtros. Os dois atributos desconhecidos de teste continuam nas fixtures. Os leitores conservam as regras de interpretação, validação e projeção. Os módulos de Binder, atividade, intenções, janelas e status compartilham os códigos de um mesmo contrato. Limites de formatos privados e orçamentos independentes ficam com seus donos.

As provas isoladas importam os valores de produção. Em especial, os padrões de Health precisam de `PING` e `INTERFACE` em escopo para que o compilador reconheça constantes. Os controles negativos e os oráculos independentes foram preservados.

Recibos locais de 30/12/2026 em `run-20261230-*` do evidence-run

- `112229.RhatZf4S` para compilação dos testes com counter-audit e `112152.zxufNbk1` para rustfmt das constantes.
- `112108.FyT5uucj` com 346 testes Rust aprovados e 4 ignorados. `112511.jB9QBH63` com 135 provas de reconstrução aprovadas.
- A repetição avulsa `112529.F3o4SKlB` confirmou o bloqueio da quarta rodada em R247-IPT3. A regressão integral e a M00 aguardam a autorização de encerramento.

#### Quarta rodada

O Core passou de 140 para 314 constantes. Perfil, sessão e logs têm módulos próprios. Android separa permissões, propriedades, conteúdo, memória, Probe, ações do Settings e diagnósticos. Os consumidores reutilizam unidades e valores de contrato. Limites independentes mantêm nomes distintos mesmo quando coincidem. Fixtures preservam referências literais para detectar desvios.

Conferência de 136 consumidores por substituição inversa sem divergência. O caminho estático do Binder preserva os bytes e a quebra de linha. Os dois resultados de `vold.needsCheckpoint` respeitam o teto de uma alocação. O teste de geometria cobre as bordas de 1 a 16.384 e rejeita valores externos.

Recibos locais de 30/12/2026 em `run-20261230-*` do evidence-run

- Compilação offline da biblioteca e dos testes com counter-audit em `105016.BFRrXANi` e `105022.RZZ63q12`. Formatação das constantes em `105259.0GxN44GH`.
- Rust focal em `105037.y6oRiqVD` com 248 aprovados e 10 ignorados. Reconstrução em `105300.tI66yLFB` com 131 aprovados de 132. Os três pânicos pertencem aos controles negativos declarados.
- O seletor de `gate_trace.Trace.test_isolated_inspector_target` rejeita a entrada R247-IPT3 de `cases.tsv` na linha 1592. Reprodução isolada em `a4c758de` com o mesmo erro em `105313.LebMAPEC`. Catálogo e seletor preservados. Pendentes a correção no contrato responsável, a repetição do caso e a regressão de encerramento com M00.

#### Terceira rodada

O Core reúne 140 constantes. [Ambiente](../src/core/constants/environment/mod.rs) define 22 nomes compartilhados por produtores e consumidores. A sessão e a instrumentação opcional seguem as respectivas features. [APK](../src/core/constants/android/apk.rs) define a ABI ARM64 e os nomes do APK base, do manifesto, da tabela de recursos e do APK de recursos da plataforma. Comparação por arquivo e valor contra o Git confirmou as 102 substituições em 50 consumidores Rust. Os testes que compilam fragmentos recebem os módulos reais. Os valores esperados continuam independentes.

Checagens offline padrão, com keystore e com counter-audit aprovadas com avisos (101518.ZNW6iyxV, 101523.0spMpiSN e 101534.I5dstKAM). Formatação de core/constants aprovada (101630.9dySvanh). Após corrigir a invocação do pacote Python e prover os imports de 11 provas isoladas, passaram os 19 casos de managed_drain, binder_completion, cli_inspection, session_transfer, trace_decision e capture_route (101512.av63HV76). Seleção Rust com keystore em série sobre os leitores de APK, instalação, perfil, processos e Binder (101552.TR2hRuOZ) com 87 aprovações, zero falhas e dez ignorados por isolamento ou insumos externos. Comando exato em argv.nul de cada evidência. As falhas da rodada anterior permanecem abertas. Sem regressão integral ou M00.

#### Segunda rodada

Segunda rodada sobre `e4b0de10`. [Contratos Android](../src/core/constants/android/mod.rs) passam a compartilhar descritores AIDL, códigos Binder e Parcel, máscaras de tela, pacotes, identificadores e contextos SELinux com NUL. O Core reúne 113 constantes, 26 a mais. Comparação local de 36 declarações anteriores e 22 linhas de verificação de identidade. O teste `data_request_checks_uid_boundaries_and_target_sdk` cobre os UIDs reservados, ambos os limites da faixa, vizinhos externos e SDK inválido. Passou. As checagens offline da biblioteca padrão e com keystore passaram com avisos. A sincronização local voltou a funcionar após recuperação de espaço.

Seleção com `CARGO_INCREMENTAL=0 cargo test --offline --lib --features keystore -- android::installd:: android::netd:: android::health:: android::gatekeeper:: android::audio:: android::display::fullscreen:: android::binder::offers:: android::package::settings_provider:: android::package::settings::initial:: android::graphics_allocator:: android::storaged:: android::vold:: android::binder::wire:: android::permissions::`. Cada execução teve 157 aprovações, uma falha e um caso ignorado que exige dados de usuário. Em 100357.I2fUmNAv, 100449.BAy3T7Ky, 100501.dxglSZ1e e 100552.qtnLBoqA, `concurrent_writers_lose_no_choice` recebeu ENOENT em `permissions/decisions.rs:380`. Em 100542.DBHOnX60, com TMPDIR privado, esse teste passou e `visual_credit_waits_for_the_last_reference_and_home_stays_cumulative` falhou com (-8, 1) na linha 418 do alocador.

Contraprova com os dois nomes como filtros e `--test-threads=1`. A revisão anterior isolada (100628.QIc2Ix4K, 100704.zOSb3PJ5, 100705.IFdOCm1k) e a árvore alterada (100645.AcCEAbNt, 100704.791liW5j, 100705.c6SF4iSX) reproduziram ENOENT nas três tentativas de cada uma. Alocador aprovado nas seis. A causa da intermitência permanece aberta. Nenhum teste foi dispensado para aprovar a seleção.

#### Primeira rodada

O levantamento dos 870 arquivos Rust de `src` separou unidades, contratos Android compartilhados, constantes locais e referências independentes de teste. [Core](../src/core/constants/mod.rs) reúne 87 constantes, incluindo os limites de inspeção reexportados pelo pacote e os códigos de Binder e Parcel. A CLI converte o MiB público para ponto flutuante. Permanecem locais os valores específicos de implementação e das camadas sem dependência do Core. Os códigos de `CHECK_URI_PERMISSION` 28 e 53 pertencem a interfaces distintas.

Comparação dos 275 valores e tipos alterados contra o Git, incluindo 234 declarações locais removidas. Verificação offline da biblioteca e dos testes com `keystore` aprovada com avisos. Após corrigir imports e repetir sem cache incremental por falta de um objeto do Cargo, 39 testes focais passaram. Reprodução com `CARGO_INCREMENTAL=0 cargo test --offline --lib --features keystore -- android::binder::parcel:: android::binder::bundle:: android::package::tests:: android::activity::authority::storage_stats:: android::properties::tests:: android::package::gapps::archive::`. Evidências locais 095047.HYX5MSOO, 095054.ayNwxVqg e 095202.bIlZbdQJ. AET-246 permanece em andamento, sem bateria integral, diferencial ou M00.

Fase 3 autorizada em 28/12/2026. Validação integral e aceite pendentes.

28/12/2026 · [Evidências](../docs/research/reconstrucao/tdd_recursos.md). Sessão e apresentador escolhem o mesmo recurso sem antecipar a janela para Counter e Script. Cada uso ainda verifica o arquivo. A configuração e a validação por interfaces seguem pendentes.

28/12/2026 · [Evidências](../docs/research/reconstrucao/tdd_configuracao.md). Display compartilha a decodificação de três preferências. A política separa a leitura privada da decisão. Permanecem as verificações por interface e os testes de regressão autorizados apenas no fechamento.

28/12/2026 · [Evidências](../docs/research/reconstrucao/tdd_json_reader.md). JSON1–4, CFG1–5, ELF1–2 e RES1–4 passaram. Preservados escopos e duplicatas recusadas. Onze seleções avulsas vinculadas ao inventário, incluindo os dois perfis de recursos.

29/12/2026 · [Evidências](../docs/research/reconstrucao/tdd_system_split.md). Separados os cinco destinos previstos, sem modificar o bloco legado.
