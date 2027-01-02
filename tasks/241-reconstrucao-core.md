# AET-241 · Reconstrução do Core e revisão do QuickGate Kernel

**02/01/2027 · Pareceres em 6d561eb2.** O [inventário de Subsystems](../docs/research/reconstrucao/subsystems_arquitetura.md) incorporou 352 pareceres fora de Activity e 445 em Activity. A conferência dos quatro registros de escrita de broadcasts e jobs combinou o grafo com as chamadas indiretas na fonte. Em gZHrUFln, as 6.930 origens e 171 criações passaram no controle estrutural. A cobertura individual das perguntas continua aberta. A02a e A06a têm prova, 37 requisitos seguem sem prova integral e nenhum tem violação registrada.

| Dimensão | Evidência deste recorte |
| --- | --- |
| Revisão individual | 797 pareceres incorporados. O inventário não certifica cada resposta. |
| Otimização computacional | Sem medição nova. Aguarda estabilização global. |
| Duplicação | 5 destinos recebem múltiplas origens. A equivalência exige exame por contrato. |
| Reconstrução do Core | 20 dos 39 destinos declarados pertencem ao Core. Quatro origens vieram de fora dele. |
| QGK | Nenhuma autoridade adicional validada neste recorte. |
| Consumidores | 49 origens com move ou merge. Conferência de consumidores KDWj56G4 aprovada. |
| Instrumentação | Cobertura de Traces por regime ainda aberta. |
| Validação | Incremental com saída 1. Integração e M00 permanecem para o encerramento autorizado. |

### Quatro origens externas do Core em 6d561eb2

Cada linha descreve uma transferência de responsabilidade. O número de origens difere do número de leitores afetados. A comparação usa o pai do commit da transferência e a árvore 6d561eb2. O recorte focal bLgrMrvj passou em 12 casos de installd, atributos e controle de apresentação.

| Origem retirada | Contrato e consumidores atuais | Limites da prova e reversão |
| --- | --- | --- |
| a5babdc4 · installd, receipt | `core/contracts/install_receipt.rs:14` codifica tag, UID, SDK, CE e DE em ordem fixa, números little-endian e pacote no final. Em installd, create envia APP1 e event_source envia OPN1. Em core/app/activity/install_receipt.rs, open e consume chegam a verify, que produz o quadro esperado para expect. | GitNexus resolve create e verify. A fonte de endpoint.rs:32 acrescenta event_source. A comparação de bytes independente em tests/reconstrucao/installd.py evita usar o produtor como oráculo. A seleção do pacote e o consumo do canal seguem nos chamadores. Para reverter, restaurar em conjunto a montagem no produtor e o formato esperado pelo verificador, preservando os testes de recusa. |
| d762221c · app_info, attr | `core/constants/android/manifest.rs:10` reúne o construtor privado e as declarações de nome e ID. O leitor de aplicação utiliza 81 pares. | GitNexus atribui a chamada ao arquivo. Aos 15 imports do catálogo somam-se dois acessos qualificados em filters.rs e properties.rs. O teste manifest_attributes.py fixa contagem, unicidade, nomes e IDs. Repor apenas as declarações e imports desse leitor se houver divergência. |
| d762221c · authenticator, attr | O leitor de autenticador usa seis pares do mesmo catálogo. label e icon são comuns aos dois leitores, totalizando 85 pares distintos. A interpretação de cada campo permanece no leitor Android. | O construtor não aparece como unidade no incremental desta base. A evidência é de código e teste focal. É possível restituir o conjunto local de seis pares mantendo o catálogo dos demais leitores. |
| b501a114 · SurfaceFlinger, resize_packet | `core/contracts/presentation.rs:14` codifica em 13 bytes a ação, o produtor e as dimensões em big-endian. control.rs:21 envia Resize. coordinator.rs:102,489 envia Close, :463 Presented e :515 Resize. O array pertence ao chamador. | GitNexus omite as cinco chamadas. A fonte distingue event.packet de Control::packet. decode recusa produtor zero ou divergente. O compositor limita a extensão. presentation_control.py compara bytes e recusas. Para reverter, restituir a montagem nos emissores com o mesmo quadro, mantendo as verificações de identidade e tamanho. |

O Core define a representação comum. O ciclo de vida do canal de instalação e as decisões do compositor permanecem nos respectivos consumidores. Esta leitura não certifica o QGK nem quantifica ganho de execução.

**02/01/2027 · Reconciliação em e6334a11.** [Mapa de responsabilidades e caminhos](../docs/research/reconstrucao/core_onda2.md#02012027--reconciliação-física-em-e6334a11). O relatório XyvCpi0i incorporou 380 pareceres ao inventário de 6.930 origens e 171 criações. Permanecem 797 pendências, dois requisitos comprovados e 37 sem comprovação integral. As seis referências de Shared foram conferidas novamente após a migração de SessionInfo. O fluxo de digest não mudou. O relatório aceitou 31 referências e rejeitou zero.

**02/01/2027 · Cobertura das origens.** O relatório `k1YDdzBH` usou o grafo 9d1142ba (2.044 arquivos, 3.861 pares dirigidos) com a atualização local dos registros de Subsystems. Encontrou 6.930 decisões para 6.930 origens e 171 criações contadas à parte. Restam 1.177 pendências de revisão e reconciliação, incluindo 726 de Activity e 451 de outros grupos. O inventário ainda não autoriza a fase seguinte. Dois requisitos comprovados e 37 sem prova completa. Das 31 referências reapresentadas, 25 passaram pelo verificador e seis de Shared exigem nova conferência.

Os dois auxiliares de texto removidos em 93622a4d e e6426d82 delegam ao Binder. Em 9d1142ba o grafo confirma cinco vínculos de SessionInfo com Writer. Em c739ac42 os dez marcadores foram conferidos por fonte e pelo teste R241-BOOL3 porque o grafo não resolveu as chamadas ao Reader. [Evidência focal](../docs/progress/engineering-log.md#performance-and-build-results). A cobertura do inventário não mede aprovação da revisão individual, custo computacional, migração de Core ou QGK, telemetria ou regressão integrada.

**02/01/2027 · 0.24.1+235.** A visita dos APKs usados para preparar o perfil e descobrir bibliotecas ainda montava `target/store` em duas etapas. Agora compartilha `profile_paths::STORE` com o preparo APEX. [Prova sem target](../docs/research/reconstrucao/core_onda2.md#02012027--apks-do-perfil-e-transações-android). Grafo ae677be0 com 2.044 arquivos e 3.857 pares dirigidos. O relatório nuD5WIc9 registrou 6.204 decisões, 171 criações e 726 origens sem decisão. Em d103bff2, Subsystems avançou para 4.267 decisões com 578 origens restantes. Atualizar o relatório antes de considerar os pareceres aceitos.

**Checkpoint 7e151757 · relatório 4rTSBWcF.** GitNexus registrou 2.044 arquivos e 3.856 pares dirigidos. O relatório incremental permanece aberto com 6.074 decisões para 6.930 origens, 171 criações registradas separadamente, 856 origens sem decisão e 1.588 pendências. Subsystems chegou a 3.989 registros. Revisar a duplicação de `Out::s16` e `Writer::nullable_string`. Dois dos 39 requisitos aparecem comprovados nesta execução, 37 ainda exigem evidência. Nenhum desses totais mede ganho computacional.

O manifesto histórico segue intacto. Para comparar seis consumidores com os bytes históricos, o inventário reverte em memória apenas os prefixos de entrada com as contagens exatas. O registro do consumidor `src/hosted.rs` armazena o hash bruto novo de `m03.rs`. Testes de alteração parcial e de bytes alheios ao caminho em `tools/architecture/test_runtime_paths.py`.

**02/01/2027 · Entrega local 0.24.0+234.** [Diário e provas](../docs/progress/engineering-log.md#performance-and-build-results). Em `e8fcf23f`, o contrato Binder constrói o prefixo comum a cinco chamadas e o pacote centraliza a qualificação das classes. Em `7e151757`, o QuickCore lê perfis e objetos de `essentials/android`. O caminho de saída de provas continua separado. O inventário de Subsystems publicado em `7fc43530` registrou 3.818 decisões e 1.027 origens pendentes. As decisões não equivalem a métodos encerrados. Sem nova medição de custo, otimização, migração QGK ou instrumentação nesta correção. Validação focal, sem fechamento da campanha.

**02/01/2027 · Entrega executável parcial.** [Build 233](../docs/research/reconstrucao/core_onda2.md#build-233) com o contrato de apresentação compartilhado. [Plano, builds e verificação dos auxiliares](../docs/progress/engineering-log.md). Os resultados de empacotamento não comprovam compatibilidade de aplicativo nem encerram a revisão individual.

**31/12 · b501a114.** [Contrato de apresentação](../docs/research/reconstrucao/core_onda2.md) no Core, enumeração e montagens locais eliminadas, cinco emissões do compositor e uma leitura migradas. [PRCT1 e 32 testes focais](../docs/progress/engineering-log.md). No corte 7ccd669f há 3.413 decisões de Subsystems incluindo criações. A revisão de origens permanece aberta. Sem atribuir ao contrato ganhos de custo computacional, avanços de QGK ou instrumentação. [Recibos e pendências](../docs/research/continuidade-pos-m06.md).

**31/12 · Corte 30722d0e e implementações até 2986ac6a.** A [continuidade](../docs/research/continuidade-pos-m06.md) registra 5.337 decisões de origem e 165 criações separadas. A deduplicação alcançou fila, tradução de nós, tabelas de offsets e a inscrição de morte no Binder. Os consumidores Bridge e HostService compartilham a inscrição, Bridge e Parcel compartilham offsets e SurfaceFlinger usa uma emissão de liberação para duas filas de controle. Essas mudanças não alteram a contagem de migrações ao Core, QGK ou instrumentação. Custo sem comparação de desempenho. [Validação focal](../docs/progress/engineering-log.md) com nova conferência incremental pendente.

**31/12/2026 · Até 0d878ce5.** [Mapa e decisões](../docs/research/reconstrucao/core_onda2.md) · [Recibos](../docs/progress/engineering-log.md) · [Continuidade e perda parcial de evidências avulsas](../docs/research/continuidade-pos-m06.md).

| Dimensão | Evidência parcial |
|---|---|
| Revisão individual | Core com 985 origens mapeadas. Subsystems com 3.142 decisões no corte 9b572bd3. Revisão independente ainda em curso. |
| Custo computacional | Sem comparação medida neste recorte. |
| Duplicação | Prefixos de interface e exceção, observação, CharSequence e discriminantes estritos reunidos. |
| Arquitetura do Core | Composição dos caminhos de imagem em profile_inputs, 0286f6c6. |
| QGK | Nenhuma migração creditada neste recorte. |
| Consumidores | Pending e Plan usam a resolução de imagem. Binder, notificações e Display compartilham contratos locais conforme o mapa. |
| Instrumentação | Uma regra comum de seleção dos descritores observáveis. Sem medição de cobertura global. |
| Validação | Pilotos e testes nativos focais. Baterias, diferencial e M00 pendentes. |

[Inspeção por corpo em f9e76f06](../docs/research/reconstrucao/core_onda2.md) · recálculo de aplicabilidade e revisão independente das evidências. Sem início da fase de otimização.

[686c4970](../docs/research/reconstrucao/core_onda2.md) · clock_millis em foundation, leitor produtivo de APK restaurado e revisão do grupo Core sem lacunas de mapeamento em W9wNHCd6. Aceite e segunda revisão integral permanecem abertos.

[Checkpoint até bc78d287](../docs/research/reconstrucao/core_onda2.md) · entradas do perfil, processo installd, registros opcionais e respostas Binder. Manter inventários e pareceres independentes. Ainda faltam decisões por origem, conciliação de destinos e provas de aceite.

**30/12 · fb718e96.** [Revisão de sessão e processos](../docs/research/reconstrucao/core_onda2.md) e [inventário](../docs/research/reconstrucao/indices/fase_core.tsv). A coleta 76d5b4c2-r2 é anterior aos últimos acréscimos. Conferir as cinco pendências de consumidores de Binder e confrontar as 429 origens restantes do grupo Core. Preservar as filas e os testes independentes.

**30/12 · 86f32533.** [Decisões e limites](../docs/research/reconstrucao/core_onda2.md) de Binder, diretórios, relógios e posições 41–100. Relatório cbbe24c5 com 3.217 originais sem decisão, 2.144 pendências e 3.286 destinos sem mapeamento. Conjuntos distintos. Seguir em Pending::bind e confrontar os destinos novos.

## Corte 9a784f71

[Segunda onda](../docs/research/reconstrucao/core_onda2.md). Conferidos os destinos de 431–455, corrigida a posição 217 e retomada a reconciliação documental em 2–40. [Dvm9HG2n](../docs/research/continuidade-pos-m06.md) registra 3.521 origens ainda sem decisão. A fase permanece aberta.

## Formato da área de propriedades

Posição 26. O produtor em boot_files e o leitor em Android precisam concordar sobre o tamanho da área, o espaço inicial do nó e da cópia de recuperação e as duas palavras de identificação. Colocar a representação em Android Properties e manter no Core a projeção dos arquivos e a lista de caminhos. R241-AREA1 deve conferir o cabeçalho literal, tamanho e zeros, preservar limites de alocação e recusa de tamanho incorreto. Manter o SHA de zero_area e os oráculos de leitura independentes. Reverter em conjunto se houver divergência. Não muda um comportamento Android ou configuração de usuário.

## Corte 698ed5b4

[Registro independente](../docs/research/reconstrucao/auditoria_shared.md) e [continuidade](../docs/research/continuidade-pos-m06.md). Reconciliados os registros até a posição 430 da fila local de Core. Abertura nativa comum em 14 consumidores, captura compartilhada com três fontes protegidas mantidas, nomes de transação preservados por contrato e leitura de property_info consolidada. A fase continua aberta segundo o relatório PV963eWV.

## Abertura de leitura por caminho

Core 397–398. R241-PATHOPEN1 enumera os dez consumidores de Core e quatro de Subsystems com as mesmas opções de abertura por caminho. Platforms fornece a operação nativa de leitura sem seguir o último link e sem bloquear a abertura. Preservar a resolução de componentes intermediários, o descritor, erros brutos e as validações particulares. Não substituir openat, escrita ou append. Verificar link final, arquivo ausente, modo do descritor, consumidores, pilotos que extraem código e impressões de origem. Reverter primitiva e consumidores juntos em caso de divergência. Sem novo ajuste de Settings ou mudança de contrato Android.

## Corte e13ff5cc

[Segunda onda até 355](../docs/research/reconstrucao/core_onda2.md). c8cb1933 centraliza a leitura limitada de APK, 7fbee14a conclui a migração dos seis consumidores de confirmação e agregação, b694217c remove a dependência do verificador na CLI e e13ff5cc remove o adaptador LMKD sem uso. [Resultados e limites](../docs/progress/engineering-log.md). Continuar reconciliação por origem e revisão independente.

**Contrato de conclusão.** A decisão anterior de consolidar a recepção única no Core permanece. Transferir a confirmação e o resultado dos monitores a core/contracts/completion.rs conforme RULES § contratos. Android consome essas garantias em conjunto com os serviços do Core. Manter LaunchSlot na Foundation, sem abrir novas dependências de camada. Verificar prioridade de pânico, erro da operação e primeiro erro dos monitores, retenção apenas do papel estático, encerramento após prazo e erros de desconexão escolhidos pelo protocolo. Migrar seis chamadas, conservar ordem dos joins e reverter a unidade inteira se houver divergência.

**Plano 346–355.** A inspeção, a verificação em arquivo e a leitura de código instalado consomem no máximo MAX_APK_SIZE + 1. Centralizar essa operação em Android Package. O último byte permite ao chamador detectar excesso. Manter a reserva de memória de cada caminho, a posição atual do descritor, os erros e a ordem das verificações de cache, tamanho, digest e versão. Cobrir entrada vazia, fronteira, excedente, leitura parcial e interrompida, falha depois de dados válidos e ordem dos consumidores. Reverter as três chamadas juntas se o contrato divergir.

[Posições 319–345](../docs/research/reconstrucao/core_onda2.md#abertura-e-provisionamento). Os quatro registros suplementares são independentes das origens. 1fa9db6e e d0f5bc91 reutilizam leitores em netd e Binder. 09d18492 consolidou a mediana interna do Admin. 1dcef85a concentrou RUSAGE_INFO_V4 em Platforms mantendo erro opcional e verificação de identidade nos consumidores. Nenhuma alteração nas políticas de confiança ou autorização.

**Raízes de confiança do sistema.** 03e08705 transfere a leitura fixa do macOS a Platforms. O Android mantém a interpretação e os nomes. O Core continua condicionando a entrega à rede. Falhas de leitura interrompem o caminho antes de abrir o destino. Sem nova fonte ou seleção. R241-ROOT1 e R241-HROOT1 passaram.

[Texto hexadecimal e consumidores](../docs/research/reconstrucao/core_onda2.md#texto-hexadecimal-e-consumidores). 22a80261 migrou Web e restringiu o atalho de Settings aos testes. 33be0a6c consolidou FIONREAD, 8910fc7e migrou leituras Binder e f272f208 manteve a gramática única em Shared. Testes focais registrados no diário.

[Identidade 300–318](../docs/research/reconstrucao/core_onda2.md#identidade-de-instalação). Conferidos consumidores de check_signature e check_installed. O alias de hex remonta a f4b92f86. Três casos de identidade passaram no binário de MEKb9Edu, recibo llMMuqNw.

**Carga média e descritores.** 677e7656 transfere getloadavg a Platforms. Linux mantém o layout de 112 bytes e Pending sem escrita parcial. HLOAD1 e SYSINFO1 exercitam amostras completas e incompletas com dublês. DPL1/2 verificam posição de descritores e volumes. Oito testes na execução nativa principal. Em external.rs, o piloto SNAP1 se aplica somente à leitura no worker. As outras seis decisões ainda aguardam prova direta.

[Buffers de pacotes Unix](../docs/research/reconstrucao/interfaces_continuo.md#capacidade-unix) · e64487e5. Linux define o padrão, a duplicação e os mínimos de envio e recepção. Platforms preserva a configuração do transporte físico sob trava e só publica a capacidade após sucesso. INET compartilha o padrão mantendo seu cálculo. R241-PKT1 e PBUF1 aprovados.

**LW3 e abertura do Core.** Shared e Subsystems conferiram 19 acessos adicionais a campos unsigned com limites já verificados, além dos três de LW2. Mantidos campos assinados, máscaras e erros. Dez pilotos de LW3 e quinze testes nativos selecionados passaram. [Reconciliação 293–299](../docs/research/reconstrucao/core_onda2.md#reconciliação-de-abertura) com provas parciais.

**Vetores Linux e Guest ABI.** Após revisão conjunta de Shared e Subsystems, entries usa u64_at nos deslocamentos 0 e 8 e poll usa u16_at em 4 nas linhas de tamanho já verificado. Preservados campos assinados e erros. R241-LW2 e onze pilotos relacionados passaram após corrigir a dependência do piloto LCX5.

[Resultado 278–292](../docs/research/reconstrucao/core_onda2.md#ambientes-e-raiz-de-suporte). 649fecb6 consolidou o prefixo em core/constants/paths.rs. R241-SUP1 e R241-SUP2 verdes, 37 casos nativos no total. Dezesseis divergências históricas do inventário permanecem inalteradas.

**Plano 278–292.** Consolidar o prefixo relativo de suporte em core/constants/paths.rs após consulta a Shared, Platforms e Subsystems. Consumidores em display, environment, container, accounts e microg mantêm resolução de HOME, folhas, criação, erros, propriedade e locks. Testar bytes e componentes contra o caminho anterior, abertura e troca de diretório, ausência e publicação. Manter fixtures independentes e abertura componente a componente. Reverter juntos o valor e seus usos se houver divergência. Sem mudança de contrato Android.

[Core 266–277](../docs/research/reconstrucao/core_onda2.md#reservas-e-recuperação). Mantido o protocolo de reserva no container. Linux conserva o enquadramento gzip e delega o CRC32 ao Shared. R241-GZ1 e seis testes nativos passaram. Revisão cruzada em andamento.

[Resultado 252–265](../docs/research/reconstrucao/core_onda2.md#publicação-e-armazenamento). Contrato do ambiente reutilizado em dez pontos. R241-LW1 consolidou leituras little endian de Linux em Shared mantendo índice de campo no Binder. BtVZoDIF vermelho, vFcvs053 revelou falta de UNIT_CONTRACT no piloto e 3dVBjUkV passou dez testes. O alias de sockets não duplica o algoritmo.

**Plano 252–265.** Reutilizar environment::container_package nas nove fronteiras que já combinam gramática e teto. Em install_rules preservar a precedência da gramática e a mensagem de comprimento por PACKAGE_LIMIT. Provar 230/231 bytes, gramática inválida e reserva de instalação com R247-IDT3. Preservar ordem de I/O e decisões de localização. Reversão conjunta de importações e chamadas.

[Posições 240–251](../docs/research/reconstrucao/core_onda2.md#prévia-e-inventário-de-containers). Preservadas as fronteiras entre prévia, decisão de instalação e observação. Nova contagem por método separada da fila histórica.

[Conversão no Binder](../docs/research/reconstrucao/fases.md#conversão-no-binder). Dois consumidores usam o codificador compartilhado. R241-DIST1 cobre ambos os padrões da CLI e substituição explícita.

[R241-GB01](../docs/research/reconstrucao/fases.md#marcador-de-graphicbuffer). Marcador consolidado no alocador Android com dois consumidores. Sem alteração de política.

[Inventário por responsável](../docs/research/reconstrucao/fases.md#inventário-arquitetural). G02–G06 adicionados aos requisitos anteriores e saída phases.json vinculada ao relatório incremental. Revisão semântica e suplementares em aberto.

[Ordem vigente e decisões entre áreas](../docs/research/reconstrucao/fases.md). Arquitetura antes das otimizações. ZIP6 com leitor APK migrado para Android e diretório genérico em Shared. Estabilização pendente.

[Resultado 231–239](../docs/research/reconstrucao/core_onda2.md#reset-e-vínculo-visual). R249-P1 com três projeções em vez de seis para listas iguais. XBM9WqCI com cinco testes nativos aprovados.

**Onda 2 · Core 231–239 · plano.** Preservar sequência de reset e conferir a coleta dos nomes no diagnóstico de vínculo. Medir a projeção de solicitações iguais emprestadas ou independentes e de listas distintas. Conferir proprietário, definição, negação, UID e erro em autoridades independentes antes e depois. Reversão restrita à coleta de nomes.

[Resultado 220–230](../docs/research/reconstrucao/core_onda2.md#medição-de-armazenamento). Cinco pilotos e três testes nativos passaram. Sem migração arquitetural neste recorte.

**Onda 2 · Core 220–230 · plano.** Isolar as alocações de composição dos caminhos em occupied. Cobrir volumes atual e antigo, dados CE/DE, cache compartilhado e ausência de diretório. Conservar ordem, raiz fixada e propagação de erros. Avaliar transferir a propriedade do digest em describe sem copiar. Reversão local em visual/administration.

[Resultado 215–219](../docs/research/reconstrucao/core_onda2.md#partição-da-store). R248-WCM4 ampliado e consumidores migrados. Permanecem separados presença, integridade e concessão de acesso.

**Onda 2 · Core 215–219 · plano.** Confrontar o mapa de fontes e a sondagem do perfil com a chave da Store. Testar a mesma partição de dois caracteres, raiz local e barra inicial da chave. Preservar validação de conteúdo, metadados, permissões, manifestação de bibliotecas e busca de marcadores. Reversão conjunta nos três caminhos.

[Resultado 196–214](../docs/research/reconstrucao/core_onda2.md#startup-e-identidade-decimal). Dois consumidores de matches_decimal. R241-CI2B confirma zero alocações no recibo válido. Governança anterior df2bef16 com dois requisitos comprovados e 32 sem prova. Campanha aberta.

**Onda 2 · Core 196–214 · plano.** Verificar observador, marcos e recibo de startup. Testar PID e quadro canônicos, grafias alternativas e alocações no caminho válido. Compartilhar a comparação de inteiros com packages.list em foundation/identity mantendo cada protocolo no consumidor. Preservar identidade do processo, limite de quadro, ordem, retirada e amostragem isolada. Reversão conjunta dos dois consumidores e auxiliar.

[Resultado 183–195](../docs/research/reconstrucao/core_onda2.md#adaptador-e-auxiliares-da-sessão) · 13 nativos aprovados, um ignorado, 11 pilotos aprovados. A instalação empacotada foi simulada em diretório temporário.

Plano 183–191 · Reproduzir a perda do apresentador da build 232 em fixture privada. Verificar ausência, imagem incompatível e restauração no mesmo processo. Preservar o erro original, a comparação integral e o uso headless. Centralizar nomes fixos do adaptador em constants/environment sem formatar cinco nomes por sessão. Testar os comandos e a remoção de variáveis herdadas. Reverter pelo diagnóstico e pelo laço anteriores.

[Medição e projeção APEX](../docs/research/reconstrucao/core_onda2.md#medição-e-projeção-apex) · 166–182. Dez pilotos e sete nativos passaram, sete casos ignorados. Sem alegação de ganho de tempo de inicialização.

Plano 166–182 · Medir a geração de TSV/XML e a projeção de linhas APEX num manifesto já alocado. Remover caminhos temporários e cópias por módulo sem mover a publicação para antes da conferência completa. Preservar ordem ART e módulos, digest, rejeição de entradas adicionais e links, prioridade das permissões e duração da medição local. Reversão pelo escritor original.

[Resultado 162–165](../docs/research/reconstrucao/core_onda2.md#manifesto-do-regime) · Uma alocação e zero realocações na fixture QuickCore sem ofertas. Sem medição de latência ou RAM do boot.

Plano 162–165 · Medir alocações do manifesto QuickCore, escrever listas no destino com o codec JSON compartilhado, eliminar a coleta intermediária das ofertas e testar ordem de campos, perfis com e sem classificador e escape dos nomes. Preservar matriz B2 e a distinção entre serviços ausentes e transferidos. Reversão pelo formatador anterior.

[Resultado 159–161](../docs/research/reconstrucao/core_onda2.md#diretório-de-configurações) · O teste histórico recebe o mesmo File. A implementação final mantém as duas consultas de metadados e evita introduzir estado adicional de identidade.

Plano 159–161 · Transferir o diretório de usuário e a leitura limitada de configurações de provision e grants para activity/user_settings. Guardar dispositivo e inode uma vez junto ao descritor retido. Após cada verificação de volume, reabrir por componentes e comparar antes de ler. Preservar mudanças legítimas da tabela, recusar troca de diretório, links e excesso de tamanho. Não repetir instalação ou alterar o limite de Prepare. Reversão pelos leitores originais.

[Resultado 155–158](../docs/research/reconstrucao/core_onda2.md#perfil-embutido-da-activity) · Oito consultas em cinco consumidores. 61 testes nativos e 22 pilotos passaram, três nativos ignorados.

Plano 155–158 · Extrair a leitura do perfil embutido para services/configuration. WorkerSpec, ART, instalador, adaptador gerenciado e serviços usam os mesmos três campos. Medir linhas percorridas em leituras repetidas, testar primeira ocorrência, espaços, CRLF, valor vazio, opção ausente e raízes distintas. Manter os argumentos brutos do adaptador e a validação de arquivos e permissões por abertura. Reversão pelo leitor anterior em binder_domain e seus cinco consumidores.

[Core 146–154 e recuperação da release](../docs/research/reconstrucao/core_onda2.md#build-232-e-supervisão) · O diagnóstico usa o limite aplicado ao filho. Auditoria incremental ainda aberta.

Plano 146–154 · Guardar em Worker o limite de memória usado por PreparedWorker::spawn_observed. Testar diagnóstico com limite posterior divergente, pico máximo, tolerância de 16 MB, ausência de limite, saída normal e SIGKILL. Conservar imposição pelo host e escopo por filho. Reverter removendo o campo e restaurando a leitura no diagnóstico.

[Core 138–145](../docs/research/reconstrucao/core_onda2.md#sequência-de-início-da-activity) · Validação única da sequência do processo e recusa de zero mesmo com valores coincidentes. Os prazos e erros ficam com os consumidores.

Plano 138–142 · Consolidar em core/contracts/activity.rs o domínio positivo de start_seq, comum ao despacho da abertura, ao worker, a Start::visual e ao reconhecimento de drenagem. Conservar erros locais e a precedência das verificações de identidade, sem guardar decisões de autorização. Ensaiar 0, 1, i64::MAX, sucessor e u64::MAX, PID divergente e sequência diferente. Verificar os pilotos que incluem os consumidores e a compilação sem features. Reversão pelos predicados e conversões originais.

[Core 133–137](../docs/research/reconstrucao/core_onda2.md#abertura-direta-e-supervisão) · Dependências de inicialização e encerramento preservadas. Revisão de Interfaces entregue para conferência independente.

[Core 125–132](../docs/research/reconstrucao/core_onda2.md#canais-privados-e-produtores) · grant_channel consolidado. Recepção, entrega e fechamento preservados.

Plano 125–132 · Verificar em DirectLaunch os acessores de apresentação, admissão e reserva. Em arrivals, testar as quatro combinações de produtores e contar clones do emissor. Mover o emissor único para o destino quando só houver um. Preservar detecção dos processos declarados, ausência de canal sem produtores, fechamento e entrega em ambos os destinos. Reversão no método.

Plano 123–124 · Centralizar em companions a sequência par privado, aceitação, herança e publicação. Validar em R248-CAR2 que falha fecha a ponta sem entregar FD, que dois canais preservam os bytes e chaves separados e que o serviço precede a herança. Reversão local pelas duas funções originais.

[Core 122–124](../docs/research/reconstrucao/core_onda2.md#espera-por-sinal-único) · Recepção única em foundation. A política de prazo e de erro continua com cada consumidor.

Plano 122–124 sobre fbf40be9 · Confirmar recebimento de uso único com prazo em companions, autorização visual, coleta de telemetria e confirmação de compositor. Consolidar no proprietário de sincronização do Core, com erro de desconexão explícito e sem novo executor. Testar valor na fila antes do fechamento, cancelamento por queda do emissor, expiração e recusa de envio tardio. Manter políticas, prazos, afinidade, instrumentação, supervisão e ordem de liberação nos consumidores.

[Grupos do admin e declarações Android](../docs/research/reconstrucao/core_onda2.md#agrupamento-no-admin-e-declarações-android) · controle de ordem e alocação selecionado individualmente. Cobertura do Core sem incremento.

[Core 116–121](../docs/research/reconstrucao/core_onda2.md#core-116-a-121-e-packages-list) · recuperação e conferência de packages.list. Contrato de recibos confirmado no grafo atualizado.

[Core 106–115](../docs/research/reconstrucao/core_onda2.md#core-106-a-115-e-estado-instalado) · Integração de leitores e atualização do mapa de contratos. Linux e Execution com reconciliação das filas, revisão independente pendente.

[Contrato de recibos](../docs/research/reconstrucao/core_onda2.md#recibos-de-instalação-em-contracts) · Nova implementação em core/contracts com migração de produtor e leitor. Sem incremento fictício da fila core.

[0.23.74+232](../docs/research/reconstrucao/core_onda2.md#release-de-desenvolvimento-02374-build-232) · CLI e dashboard locais. Nenhuma conclusão de marco ou regressão integral.

[Revisão contínua](../docs/research/reconstrucao/core_onda2.md#android-shared-e-platforms-em-paralelo) · Limpeza de recursos na criação de IOSurface, preparação de argumentos, reserva ZIP e caminhos de installd.

[Core 98–105](../docs/research/reconstrucao/core_onda2.md#core-98-a-105-e-leitura-dos-pins) · Prova de custo do parser. Revisão de publicação e das validações em ambos os lados da troca de manifesto.

[Core 85–97](../docs/research/reconstrucao/core_onda2.md#core-85-a-97-e-réplicas-de-pacotes) · Revisão de package_cache, platforms 16–29 de display e shared 65–67 de arquivos. Sem somar revisitas à cobertura única.

[Core 69–84](../docs/research/reconstrucao/core_onda2.md#core-69-a-84-e-digest-de-apk) · Revisão de 16 posições, incluindo duas configurações de workspace. Sem incremento de cobertura do QGK.

[QGK e frentes paralelas](../docs/research/reconstrucao/core_onda2.md#contrato-de-snapshots-do-qgk-e-revisão-paralela) · um contrato novo, quatro consumidores. Não contar revisitas de Core 44–46 e 65–68.

Rodada por pasta · [Linux 621–632](../docs/research/reconstrucao/rodada_linux.md), [guest_abi 616–620](../docs/research/reconstrucao/rodada_guest_abi.md) e [environment 606–625](../docs/research/reconstrucao/rodada_environment.md). `wvYfoIwj` 30 pilotos aprovados após corrigir as guardas de histórico e preservar hex_text. `fco77YXP` 21 testes nativos incluindo sete ashmem, sete manifest, três de rede/ABI, três de trace e um de installd. `8QHmtAac` mais dois controles. Formatação `gcMzSOtY`. `TKa3vWNj` incompleto em 3ace8547 com 34 requisitos identificados, dois declarados implementados, 17 parciais e 15 pendentes. Declarações não comprovam execução.

[Core 65–68](../docs/research/reconstrucao/core_onda2.md#core-65-a-68--observação-de-saúde) · quatro posições, sobreposição de regras do QGK registrada para prova com os leitores.

[Android 52–66](../docs/research/reconstrucao/rodada_installd.md) · 15 posições revistas. Caminho reutilizado, sem nova migração entre divisões.

[Frente interfaces](../docs/research/reconstrucao/rodada_traces.md) · três métodos Swift suplementares, sem crédito na fila CLI.

[Distribuição da segunda onda](../docs/research/reconstrucao/frentes_onda2.md) · 40 blocos, 5.471 métodos originais, 679 arquivos. Atribuição por arquivo, sem alteração de cobertura.

[Seletor de casos](../docs/research/reconstrucao/core_onda2.md#seletor-da-segunda-onda-após-1f1dd986) · namespace corrigido, preservados IDs e cobertura. Não somar como métodos revisados.

[Mapa após 2f965ade](../docs/research/reconstrucao/core_onda2.md#mapa-de-destinos-após-2f965ade) · 83 itens suplementares reconciliados e duas origens redirecionadas. Sem alteração na cobertura por método.

[Core 47–64](../docs/research/reconstrucao/core_onda2.md#core-47-a-64--mensagens-de-lançamento) · 18 entradas originais e contrato de lançamento compartilhado. Sem crédito por arquivos apenas mapeados.

[Segunda onda 39–46](../docs/research/reconstrucao/core_onda2.md#core-39-a-46--bootstrap-e-broker) · oito posições, leitor compartilhado fora do Core, controles de perda de trace mantidos.

[Segunda onda 25–38](../docs/research/reconstrucao/core_onda2.md#core-25-a-38--propriedades-de-sessão) · 14 entradas reconciliadas. Duas alocações no piloto de construção da lista em cada modo.

Plano Core 25–38 · Medir alocações da lista de propriedades nos modos de instalação e lançamento com I/O substituído. Preservar caminhos, ordem, área de status fora da lista, validação de tamanho e digests. Reverter construção da lista se houver divergência.

[Segunda onda 12–24](../docs/research/reconstrucao/core_onda2.md#core-12-a-24--espera-supervisionada) · 13 entradas conferidas, sem somar revisitas. O adaptador sai da política Binder.

[Core 2–11](../docs/research/reconstrucao/core_onda2.md#revisita-core-2-a-11). Cobertura inicial em reconciliação. Preservados os oito inventários.

[Core 427–455](../docs/research/reconstrucao/core_onda2.md#core-427-a-455). A chegada à última linha não prova revisão integral. Sem crédito duplicado nas revisitas de 431–439, 443, 446 e 453.

[418–426](../docs/research/reconstrucao/core_onda2.md#core-418-a-426). Observação não bloqueante unificada no serviço do Core.

[Segunda onda 410–417](../docs/research/reconstrucao/core_onda2.md#core-410-a-417). O supervisor transporta o evento tipado até a coleta.

[Revisão até 409](../docs/research/reconstrucao/core_onda2.md#core-401-a-409). Nova etapa core_defaults e coleta com escopo limitado. Sem promoção de release.

[394–400](../docs/research/reconstrucao/core_onda2.md#core-394-a-400). Sem alteração das regras de admissão ou da fila.

[Onda 2 até 393](../docs/research/reconstrucao/core_onda2.md#core-387-a-393). Três consumidores de texto. Sem nova migração de domínio.

30/12/2026 · [Core 367–386](../docs/research/reconstrucao/core_onda2.md#volumes-e-entrada-única-do-apk). Vinte métodos revistos. A governança sobre 56 arquivos identifica 240 métodos em escopo e 143 realocações, sem atribuí-los à cobertura de revisão.

30/12/2026 · [Core 356–366](../docs/research/reconstrucao/core_onda2.md#transferência-única-por-geração). Invariante de entrega única em core/foundation/synchronization.rs. Validação de raízes compartilhada em InstalledCode. Próximo 367.

30/12/2026 · [Core 346–355](../docs/research/reconstrucao/core_onda2.md#partes-do-apk-e-recuperação-de-código). Dez métodos revisados. Um consumidor adicional do filtro da plataforma. Próximo 356.

30/12/2026 · [Core 339–345](../docs/research/reconstrucao/core_onda2.md#recuperação-e-publicação-do-runtime). Publicação compartilhada em finish_runtime e uma resolução de raiz a menos no caminho temporário. Próximo 346.

30/12/2026 · Core 339/345. Para o diretório temporário, passar a raiz da sessão já resolvida a create_admitted. Para instalação permanente, manter a resolução dentro do preparo. Contar chamadas de workspace no piloto de ambos os regimes, inclusive recusas. Verificar a raiz recebida no provisionamento. Não compartilhar descritores nem armazenar caminhos entre aberturas.

30/12/2026 · Plano Core 339–345 em visual/recovery.rs. Unificar publicação de runtime novo e restaurado em finish_runtime, dono do rename sem substituição, limpeza pelo descritor e sync do pai. Manter a preparação do volume, a reserva, settle e revalidação em seus respectivos caminhos. Testar recusa, erro de preparação, rename, limpeza e sync após publicação. Preservar resumos anteriores por comparação dos segmentos históricos e testar a nova sequência diretamente. Reversão conjunta dos dois consumidores.

30/12/2026 · [R241-SESSION1](../docs/research/reconstrucao/core_onda2.md#abertura-da-sessão-do-sistema) passou. Concluída a revisão de 333–338. Abertura compartilhada pelo cache, boot, snapshot e perfil do sistema.

30/12/2026 · Plano Core 333–338. Na preparação do produto, consolidar cinco aberturas idênticas em `package_cache::session` (boot_files, snapshot e system_profile/staging). Manter o descritor pai e a abertura relativa sem seguir links. R241-SESSION1 exige seleção de session em vez de app-session, rejeição de links no pai e no filho e estabilidade do descritor após troca do nome. Preservar caminhos com pai já aberto, scratch e contratos distintos de provisionamento. Reverter as chamadas e a visibilidade juntas se houver divergência.

30/12/2026 · [Segunda onda, Core 329–332](../docs/research/reconstrucao/core_onda2.md#candidata-230-e-instalação-pendente). Quatro métodos revistos, seleção de diretórios e validação de nome compartilhadas. Próximo método `install_visual`.

30/12 · [Core 319–328](../docs/research/reconstrucao/core_onda2.md#abertura-visual-e-presença-de-registros). Digest emprestado e consulta compartilhada de presença em 2b67a380. QuickCore exibiu o primeiro quadro de org.fossify.math na release local recompilada na árvore principal.

30/12 · [Core 314–318](../docs/research/reconstrucao/core_onda2.md#recibos-de-instalação-e-alocações). Recibos AETP1 e AETP2 com campos limitados e escrita direta. Piloto R247-CODEC1 e controles nativos em 8446c5cf.

30/12 · [Core 307–313](../docs/research/reconstrucao/core_onda2.md#origem-do-volume-de-settings). Reabertura e atualização compartilham a leitura da origem. Registro idêntico evita duas separações de prefixo. Seis casos focais aprovados.

30/12 · [Core 300–306](../docs/research/reconstrucao/core_onda2.md#forma-textual-da-identidade). Admissão, instalação e configuração usam uma regra de identidade textual em foundation. R247-IDT1 constatou três cópias antes da migração. Dezesseis testes focais passaram duas vezes.

30/12 · [Core 293–299](../docs/research/reconstrucao/core_onda2.md#leitura-de-apk-por-descritor). Leitura posicional e conferência de versão de APK consolidadas para worker e idiomas em 301d7255. Três testes Rust e nove Python aprovados.

30/12 · [Governança incremental](../docs/research/reconstrucao/requisitos.md#piloto-de-governança). Catálogo de 34 requisitos. Duas provas determinísticas, 32 sem comprovação no piloto. Três permissões excedentes retiradas da política de arquitetura. As oito filas permanecem abertas.

30/12 · [Core 291 e 292, Arquivos 35, 36 e 38](../docs/research/reconstrucao/core_onda2.md#recuperação-de-diretórios-temporários). Cinco posições adicionais. Três consumidores de visit_staged e controle concorrente de isolamento das fixtures.

30/12 · [Raiz e listagem de ambientes](../docs/research/reconstrucao/core_onda2.md#raiz-de-ambientes). 12 posições adicionais. O proprietário da hierarquia confere UID e modo para os dois caminhos. Sem nova divisão.

30/12 · [Revisão de recuperação e cache](../docs/research/reconstrucao/core_onda2.md#criação-na-recuperação-e-no-cache). Duas posições novas. Dez consumidores na migração de diretórios, com as reservas exclusivas preservadas.

30/12 · [Core 262–277 e dependências](../docs/research/reconstrucao/core_onda2.md#criação-de-diretórios-privados). Separadas criação idempotente e reserva exclusiva. Revisadas 20 posições adicionais, sem encerrar filas.

30/12 · [Revisita de Core 250 e 251](../docs/research/reconstrucao/core_onda2.md#memória-da-seleção-de-candidatos). Medido o pico da estrutura temporária. Nenhum acréscimo à contagem de posições únicas.

30/12 · [Core 246–251](../docs/research/reconstrucao/core_onda2.md#inventário-de-containers). Unificadas a seleção e a classificação de erros da listagem e do observador. Seis revisões individuais além das 58 do recorte anterior.

30/12 · [Pacotes 620 e Core 260–261](../docs/research/reconstrucao/core_onda2.md#pico-na-releitura). Uma posição adicional. Releitura do recibo mantida, pico de bytes vivos medido no alocador do piloto.

30/12 · [Core 245 e 252–261](../docs/research/reconstrucao/core_onda2.md#publicação-do-recibo). Uma implementação da projeção de inventário em recibo. Onze revisões individuais adicionais. Não antecipar a publicação nem transferir locks para workers.

30/12 · [Core 240–244, 443, 446 e 453](../docs/research/reconstrucao/core_onda2.md#identidade-da-prévia). Separadas a inspeção emprestada e a posse da assinatura. A prévia continua informativa. Oito posições além das 38 do recorte anterior, sem fechar as filas.

30/12 · [Leitores da fachada](../docs/research/reconstrucao/core_onda2.md#leitores-da-fachada). O quarto leitor anterior calculava o caminho. A revisão de métodos permanece separada desta correção.

30/12 · [Revisão Core 431 a 439](../docs/research/reconstrucao/core_onda2.md#fachada-e-leituras-do-container). Transferidas as consultas de procedência e nome ao proprietário do descritor. Os 134 destinos físicos existem. Somente uma decisão por responsabilidade com consumidores e evidência conta como migração.

30/12 · [Activity 552 e reserva](../docs/research/reconstrucao/core_onda2.md#reserva-e-processo-de-lançamento). Reduzidas cópias no lançamento sem alterar a negociação com Display. Indicadores por dimensão no recorte.

30/12 · [Segunda onda, Core 122](../docs/research/reconstrucao/core_onda2.md#confirmação-do-processo-adicional). Transferência para o leitor antes de RUN_ACTIVITY e veredito de espera no trace.

30/12 · [Resultado de monitores](../docs/research/reconstrucao/core_onda2.md#resultado-compartilhado-entre-binder-e-core). Uma regra comum migrou de Binder e da coleta com escopo para foundation. As seis divisões foram preservadas.

30/12 · [Concorrência por operação](../docs/research/reconstrucao/core_onda2.md#coordenação-de-monitores-por-operação). Sem divisão adicional no Core. Preservados os oito inventários da onda 2.

30/12 · [Confronto com o plano e segunda onda](../docs/research/reconstrucao/core_onda2.md). 76 origens do Core, 134 destinos previstos e 11 endereços de método rastreados neste recorte. A guarda do adaptador passou ao Core. Indicadores independentes.

30/12 · [Onda 2](../docs/research/continuidade-pos-m06.md). 42 seletores recuperados. Fase 3, supervisão concreta do adaptador em AET-248 antes da integração.

30/12 · [AET-247, migração CE/DE](../docs/research/reconstrucao/tdd_installd_paths.md#migração-entre-ce-e-de). Quatro controles novos. Menos leituras no retorno imediato CE e mais verificações na transferência. Fase 3 em curso.

30/12 · [Pacotes e concorrência](../docs/research/reconstrucao/tdd_installd_paths.md#identidade-e-remoção). Intercalações de autorização reproduzidas e corrigidas em installd. Custo local adicional medido. A relação com T0→T8 permanece aberta.

30/12 · [Relatório Core v2](../docs/research/reconstrucao/concorrencia_abertura.md#instrumentação-e-reprodução) com eventos por thread, transferência, métricas opcionais e indicação de perdas. A verificação de APEX com um auxiliar foi medida em cópias temporárias. AET-247 corrigiu a troca de nome de cache CE reproduzida durante o preparo.

30/12/2026 · [Pacotes e concorrência na abertura](../docs/research/reconstrucao/concorrencia_abertura.md). A revisão de cada método inclui frequência observada, posse e espera, causalidade, paralelismo efetivo e custo no caminho crítico. O aceite exige timelines por processo, thread e núcleo, instrumentação sob demanda, correlação de IPC, locks, alocação, I/O e tempos de inicialização, regime e saída. Comparar com e sem instrumentação. A primeira coleta separa amostras da árvore e ocupação global. Atribuição por núcleo, contenção e causalidade completa seguem abertas.

29/12/2026 · [AET-241 e AET-249 · escolhas por transação](../docs/research/reconstrucao/tdd_package_choices.md). Sete controles focais aprovados nas duas árvores. Onda 2 em curso.

29/12/2026 · AET-241, fase 3 · [QuickCore e reconciliação da onda 2](../docs/research/reconstrucao/quickcore_auxiliares.md). Notes exibiu 25 frames com os auxiliares do mesmo build. Seguem abertas a revisão das alterações locais e a consolidação de Pacotes.

Em implementação desde 28/12/2026. A evolução funcional do M07.5 fica suspensa em marco/m07.5. [Inventário incremental, achados e continuidade](../docs/research/reconstrucao/README.md). Relacionar a [AET-130](130-consolidacao-qgk.md), [AET-206](206-recuperacao-desempenho.md), [AET-237](237-tempos-por-etapa.md), [Settings](182-configuracoes-android.md) e [operações da AET-169](../docs/roadmap/decomposicao-169.md). Os números de desempenho são objetivos do mantenedor, ainda sem calibração nesta revisão.

## Critérios de aceite e ordem

1. **Investigação integral registrada.** Preservar árvore, fixtures, expectativas e provas antigas. Completar inventário por arquivo, consumidores e dependências, inclusive experimentos, ferramentas, distribuição, código nativo e terceiros. Reconstruir processos, threads e chamadas por operação. Identificar trabalho obrigatório, opcional, redundante, compartilhável, adiável, substituível e eliminável. Distinguir texto, estrutura, semântica e execução. Verificar limites de confiança, recuperação, recursos, concorrência, custo e alternativas. Sem refatoração.
2. **Planejamento integral aprovado para implementação.** Entregar diagnóstico, árvores atual e proposta, responsabilidades, catálogo de duplicações com linhas, contagens, diferenças, custos, migrações e provas, mapa por arquivo, ADRs e tarefas por dependência. Incluir reversão, riscos, contratos, controles negativos, orçamento, baseline e matriz por operação. Confrontar QGK §18 e ADRs 008, 031, 038, 075 e 092. Apresentar o conjunto ao mantenedor para aprovação antes da primeira mudança de implementação.
3. **Reconstrução após aprovação.** Migrar consumidores e retirar duplicações demonstradas. Manter composição em app, domínio e mecanismos próprios reutilizáveis no Core, detalhes Android/Linux nos subsistemas, operações do host nas plataformas, apresentação nas interfaces e mecanismos genéricos em shared. Questionar a fronteira com evidência. Evitar centralizar autoridades independentes. Preservar CLI headless, autorização e contratos. Criar provas automatizadas de camadas, ciclos, duplicação, complexidade, nomes, APIs, código morto e evolução, com distinção de features e testes.
4. **Validação em lote.** Após reconstrução completa, executar suíte nova, arquitetura, contratos e concorrência, segurança e isolamento, benchmarks, correções e repetição seletiva. Só após aprovação da nova suíte, executar legado independente, diferenciais Android, aplicativos reais e Perfect, regressão integrada e M00 com autorizações específicas. Classificar falhas por regressão, contrato, acoplamento à implementação anterior, defeito existente, divergência de referência ou instrumento. Preservar os casos e examinar os logs conforme ADR 084.
5. **Consolidação.** Registrar antes e depois de cobertura, duplicações verificadas, consolidações, consumidores, autoridades ausentes, violações, ciclos, código morto, trabalho repetido, latência, memória, CPU, processos, I/O, estabilidade, testes e Perfect. Atualizar regras, ADRs, diagramas, matriz, riscos, README quando aplicável, quadro, diário e continuidade. Não encerrar por documentação ou contagem de arquivos.

## TDD e desempenho

Derivar cada prova do comportamento e de suas invariantes. Registrar separadamente identificador, fixture, contrato, comando restrito, falha esperada e observada (Red), mudança mínima e aprovação (Green), melhoria e repetição dos afetados (Refactor), revisão e logs. Durante implementação somente testes novos específicos e compilação rápida. Manter unitários junto ao código e separar contratos, arquitetura, integração, concorrência, segurança, desempenho, estresse, diferenciais e legado. Cobrir limites, entradas inválidas, recuperação, ownership, isolamento, cancelamento, limpeza e trabalho redundante. Avaliar propriedades e mutação.

* Integrar timed e a CLI existente ao profiler do Core. Mesma configuração por próxima execução ou sessão em CLI, launcher .app e Settings. Desligado por padrão. Avaliar geração automática por atributo, eventos estáticos, escopos com retorno antecipado, buffers limitados por thread, perdas observáveis, amostragem, escrita em lote e exportação assíncrona. Justificar exclusões por função, inclusive caminhos de alta frequência, FFI e Zephyr.
* Correlacionar sessão, trace, span, pai, PID e thread. Registrar módulo, função, origem, início e fim, tempo inclusivo e exclusivo, chamadas, bytes e resultado. Custos opcionais separados para CPU, espera e alocação. Tratar spans concorrentes sem somar sobreposições como tempo próprio negativo. Ordenar por acumulado, próprio, máximo individual, frequência, CPU, alocações, bytes, bloqueio e regressão. Detectar trabalho sem consumidor, repetição, contenção, inicialização desnecessária e violações de orçamento. Comparar builds. Avaliar JSON, Chrome Trace e Perfetto para Studio sem dependência de GUI, com árvore de chamadas, flame graph, linhas de tempo, IPC, Binder, startup e memória.
* Logs funcionais separados de medições, com ERROR, WARN, INFO, DEBUG e TRACE. Usar campos permitidos antes da gravação para decisões, transições, falhas, lentidão, recursos e recuperação. Excluir credenciais, tokens, e-mails, conteúdos privados, dados pessoais, segredos e payload livre de Binder.
* Comparar compilação sem coleta, disponível desligada (≤0,1%), agregada (≤1%), detalhada (≤5%) e trace integral declarado. Avaliar eliminação de relógio, formatação, alocação, escrita, locks, IPC, registros e threads quando desligada. Nenhuma promessa de custo zero sem medição.
* Alvos M3 por operação simples em memória abaixo de 100 ns para decisão, 200 ns para configuração carregada, 500 ns para índice e 1 µs para evento, estado ou capacidade. Mensagem IPC pequena e processamento Binder local abaixo de 100 µs, entrada abaixo de 1 ms, frame abaixo de 16,67/8,33 ms a 60/120 Hz, abertura fria abaixo de 1 s, quente abaixo de 300 ms, repouso até 100 MiB.
* Registrar hipótese, frequência, volume, complexidade, custo fixo e vazão por tamanho, tempo e memória, referência, limite e regra de regressão. Usar amostras suficientes, mínimo, máximo, média, mediana, P90/95/99, desvio, intervalo de confiança, CPU, memória e alocações. Agrupar operações abaixo da resolução. Justificar qualquer recalibração. Manter cargo test independente de host especial, emulador e benchmark demorado.

## Registro parcial

Em 28/12 foram inventariados 3.642 arquivos versionados, com 42 análises integrais únicas e 3.600 pendentes. Zero refatorações e zero execuções de testes nesta fase. [Detalhamento e limites](../docs/research/reconstrucao/README.md).

Ainda em 28/12, sobre 00cfe39e, mais 62 arquivos únicos, total de 104 analisados e 3.538 pendentes. As oito prioridades por nome foram lidas. [ELF e fontes AOSP](../docs/research/reconstrucao/elf.md) distinguem a inspeção de duas fixtures existentes da execução do loader. A classificação por texto, a transição de páginas, as decisões sobre splits, o fechamento após erro em dup e a identidade de vizinhos exigem controles independentes. Nenhuma alteração de contrato ou implementação aprovada.

Sobre 6ba92a7b, 75 análises adicionais, 179 únicas e 3.463 pendentes. [Workers](../docs/research/reconstrucao/worker.md), [Binder](../docs/research/reconstrucao/binder.md) e [sockets](../docs/research/reconstrucao/sockets.md) exigem provas de encerramento, pressão e recuperação. [Insumos](../docs/research/reconstrucao/insumos.md) separa 48 caminhos de compilação em tests e registra a comparação estrutural integral de três tabelas de chaves. Zero diferenças em 1.262 entradas, sem inferência de paridade do provedor em execução.

Sobre c5d52599, mais 98 análises integrais, 277 únicas e 3.365 pendentes. O [adaptador](../docs/research/reconstrucao/adaptador.md) e o [encerramento](../docs/research/reconstrucao/encerramento.md) distinguem papéis, marcadores e controles. [Imagens](../docs/research/reconstrucao/imagens.md) confronta os catálogos com bytes locais. [Concorrência](../docs/research/reconstrucao/concorrencia.md) reconstitui um ciclo entre SPACE e THREADS. [Autorizações](../docs/research/reconstrucao/autorizacoes.md), [identidade](../docs/research/reconstrucao/confianca.md) e [armazenamento](../docs/research/reconstrucao/armazenamento.md) registram decisões por operação. As hipóteses de corrida não foram reproduzidas.

Sobre 1ccb58cc, 984 caminhos analisados e 2.658 pendentes. [Séries](../docs/research/reconstrucao/series.md) distingue as 647 leituras estruturadas de JSONL da investigação de código. Mais 60 fontes abrangem [as dez perguntas do QGK](../docs/research/reconstrucao/governo.md), [responsabilidades de autorização](../docs/research/reconstrucao/autoridade.md), [entrada e memória](../docs/research/reconstrucao/execucao.md) e [observadores](../docs/research/reconstrucao/consumidores.md). Medições anteriores não são baseline desta árvore.

Sobre e1c024e5, 1.094 análises e 2.548 pendências. [CLI e Settings](../docs/research/reconstrucao/comandos.md), [autoridade de Activity](../docs/research/reconstrucao/atividades.md), [Zephyr](../docs/research/reconstrucao/zephyr.md), [janelas](../docs/research/reconstrucao/janela.md) e [tempos](../docs/research/reconstrucao/tempos.md). Investigar falhas de leitura antes de sobrescrever configurações, permissões parciais e recibos de quadros ultrapassados. A diferença de bytes em APEX fecha pela identidade da entrada. Sem prova de regressão de tempo.

Sobre 42d77137, 1.244 análises e 2.398 pendências. [Conferência da AET-169](../docs/research/reconstrucao/cruzamento.md) com integridade da cópia b55 e relação local de URI fora do levantamento original. [Studio](../docs/research/reconstrucao/studio.md), [macOS](../docs/research/reconstrucao/hospedeiro.md) e [pacotes](../docs/research/reconstrucao/pacotes.md) apontam verificações futuras de origem e descarte, equivalência de instalação, identidade dos dados exibidos e integridade de PermissionInfo.

Sobre b1282601, 1.290 análises e 2.352 pendências. [Saldo do Core e shared](../docs/research/reconstrucao/restantes_core.md), [entrada](../docs/research/reconstrucao/display.md) e [coletores](../docs/research/reconstrucao/coleta.md). A atribuição de CPU não conserva o peso de 106 capturas. Diagnóstico reproduzido e separado do trabalho de TDD futuro. As séries exibidas de frio e quente também requerem controle explícito de ausência.

Sobre 142f3363, 1.451 análises e 2.191 pendências. [Linux](../docs/research/reconstrucao/linux_restante.md), [serviços](../docs/research/reconstrucao/servicos_android.md), [Web](../docs/research/reconstrucao/web_android.md), [execução](../docs/research/reconstrucao/execucao_restante.md), [diferenciais](../docs/research/reconstrucao/diferenciais.md) e [perfil de entrada](../docs/research/reconstrucao/medicoes.md). Exigir identidade completa do binário, causa de recusa e unidades de tempo comparáveis. Dados históricos não atualizam suporte ou orçamento.

Sobre 9d540e8a, 1.841 análises e 1.801 pendências. Todos os 588 caminhos de src foram avaliados individualmente, 243.461 linhas de texto e um vetor binário. O cruzamento com os demais consumidores e as provas de operação permanecem abertos. [Medições M05](../docs/research/reconstrucao/laboratorio.md), [serviços](../docs/research/reconstrucao/daemons_android.md), [fachadas](../docs/research/reconstrucao/fachadas.md), [Binder](../docs/research/reconstrucao/estado_android.md) e quatro conjuntos de fixtures. Priorizar a distinção entre cobertura de codec, contrato atendido e revogação comprovada.

Sobre e4ef3cea, 2.253 análises e 1.389 pendências. [Roteiros](../docs/research/reconstrucao/roteiros.md), [DEX](../docs/research/reconstrucao/fixture_dex.md), [AOSP](../docs/research/reconstrucao/fixture_aosp.md), [ABI](../docs/research/reconstrucao/fixture_nativa.md), [identidade](../docs/research/reconstrucao/fixture_identidade.md) e [gráficos](../docs/research/reconstrucao/fixture_grafica.md). Separar sinal de fim, sucesso de captura, efeito observado, divergência declarada e aprovação diferencial. Avaliar limites do leitor de eventos com confirmação de display e a distribuição da política Binder sob fixtures. Preservar negativos e proteger dados pessoais.

Sobre 98329ff1, 2.575 análises e 1.067 pendências. [Grafo por operação](../docs/research/reconstrucao/ativacao_servicos.md), [séries](../docs/research/reconstrucao/historico.md), [infraestrutura de provas](../docs/research/reconstrucao/suporte.md), [controles](../docs/research/reconstrucao/fixture_restante.md), [Studio](../docs/research/reconstrucao/studio_recursos.md) e [distribuição](../docs/research/reconstrucao/distribuicao.md). Conservar a distinção entre disponibilidade de dado, falha integral, negativa esperada e resultado de uma medição. Separar identidade por caminho, conteúdo, versão e política antes de admitir reuso. Nenhuma restauração executada.

Sobre ded6edd7, 2.971 análises e 671 pendências. [Registros](../docs/research/reconstrucao/registro.md), [capturas](../docs/research/reconstrucao/capturas.md), [instrumentos](../docs/research/reconstrucao/instrumentos_a.md) e diferenciais [A–F](../docs/research/reconstrucao/diferenciais_af.md), [G–Z](../docs/research/reconstrucao/diferenciais_gz.md) e [subdiretórios](../docs/research/reconstrucao/diferenciais_sub.md). Leitura prevê conflito entre controle ES1 e provedor ANGLE, além de referência JNI canônica a dois caminhos distintos. Preservar a suíte como evidência independente e separar incompatibilidade do instrumento de falha observada do runtime.

Sobre 725c09e3, 3.280 análises e 362 pendências. [Perfis](../docs/research/reconstrucao/perfis.md) exigem uma pilha não vazia ao trocar de thread no futuro caso Red e igualdade entre soma das raízes e dos tempos próprios. [Pares](../docs/research/reconstrucao/pares.md) mostram 24 linhas de pacote já incluídas em serviços. [Apresentações](../docs/research/reconstrucao/apresentacoes.md) exigem documentar filtros antes de comparar duas distribuições. Preservar os originais sem reconduzir os resultados a aceite atual.

Sobre 999f4fa7, 3.556 análises e 86 pendências. Conferidos os registros [001–099](../docs/research/reconstrucao/tarefas_a.md), [100–149](../docs/research/reconstrucao/tarefas_b.md), [150–199](../docs/research/reconstrucao/tarefas_c.md) e [200–240 com o quadro](../docs/research/reconstrucao/tarefas_d.md). Preservar os oráculos independentes de [integração](../docs/research/reconstrucao/integracao.md), assegurar proveniência de versões e testar a relação de parentesco sob deslocamento de um milissegundo. Não agregar percentuais de conclusão a partir de etiquetas do quadro.

Sobre aa6dfe92, 3.642 análises únicas sobre 3.642 arquivos. Zero refatorações. [Catálogo e limites da análise sintática](../docs/research/reconstrucao/duplicacoes.md), [regras](../docs/research/reconstrucao/raiz.md), [normas e ADRs](../docs/research/reconstrucao/normas.md), [pesquisa](../docs/research/reconstrucao/pesquisas.md) e [engenharia](../docs/research/reconstrucao/engenharia.md). O censo por arquivo está fechado. A investigação transversal, o planejamento, a aprovação, a execução TDD e os aceites continuam distintos.

Sobre 9d4aa120, [diagnóstico consolidado](../docs/research/reconstrucao/diagnostico.md), [grafo](../docs/research/reconstrucao/dependencias.md) e [invariantes por autoridade](../docs/research/reconstrucao/invariantes.md). A fase 1 termina com limites explícitos de evidência. A M00 de 23/12 é uma referência histórica. Início da fase 2, ainda sem autorização para alterar o runtime.

## Plano submetido em 28/12/2026

[Arquitetura, árvore e ordem das AET-242 a 256](../docs/research/reconstrucao/plano.md) · [Matriz e reversão](../docs/research/reconstrucao/matriz.md). O mantenedor autorizou a fase 3 com TDD pontual em 28/12/2026. Documentar no código as decisões não óbvias, invariantes e consumidores úteis à manutenção. A suíte completa, o legado, a regressão integral, a M00 e a retomada funcional do marco permanecem distintos.

28/12/2026 · A [AET-165](165-contrato-gates.md) integra o aceite da reconstrução. [Contrato e provas](../docs/research/reconstrucao/gates.md).

28/12/2026 · [Evidências](../docs/research/reconstrucao/indices/revisoes.tsv). Após d83a14e6, 874 de 7358 métodos com decisão, 6484 pendentes. 248 seletores novos registrados. [Diário de continuidade](../docs/research/continuidade-pos-m06.md). Índice de revisão por método em TSV. As contagens não constituem aceite da bateria.

28/12/2026 · [Evidências](../docs/research/reconstrucao/tdd_native_poll.md). 957 de 7364 métodos com decisão. 269 seletores novos cadastrados. Compilação offline da CLI e biblioteca mínima e integridade do legado aprovadas. [Abertura](../docs/research/reconstrucao/revisao_reserva_abertura.md) segue para a revisão de identidade.

28/12/2026 · [Evidências](../docs/research/reconstrucao/tdd_broker_wire.md). 1.110 decisões em 7.398 métodos e 306 seletores. Integração de emissão, leitura e duas gerações em processo privado. Nenhuma bateria de marco, legado ou M00.

28/12/2026 · [Evidências](../docs/research/reconstrucao/tdd_session_selection.md). Identidade por caminho e ID na navegação, com prefixo inequívoco. Quatro provas de seleção e quatro de validade do cache passaram. Ver também tdd_session_cache.md. Pendentes a notificação de arquivos tardios e a atualização de metadados auxiliares.

28/12/2026 · [Evidências](../docs/research/reconstrucao/tdd_studio_watch.md). Monitor não anuncia cobertura parcial e aguarda recuperação em falha. A janela de leitura preserva a linha na fronteira e evita fragmentos. Pendentes os interesses do Collector e arquivos auxiliares tardios.

28/12/2026 · [Evidências](../docs/research/reconstrucao/tdd_collector_paths.md). Limite por fila e retorno à linha de base de descritores. A atualização completa deixou de repetir a coleta de agentes na mesma passagem.

28/12/2026 · [Evidências](../docs/research/reconstrucao/tdd_focus_version.md). Focus detecta renomeações, substituições de mesmo tamanho e mudanças isoladas em regime.json. Ainda relê o grupo após alteração confirmada. A atualização de Frames e dados derivados de sessões segue aberta.

28/12/2026 · [Evidências](../docs/research/reconstrucao/tdd_session_metadata.md). META1–6 e SC1–4 verdes. Anexos tardios e mudanças de precedência sem reconstruir o vetor histórico.

28/12/2026 · [Evidências](../docs/research/reconstrucao/tdd_studio_scope.md). LOG1–3 e FILTER1–2 verdes. Escopo, pausa e chave tarefa/agente. Studio compilado sem prova visual.

28/12/2026 · [Evidências](../docs/research/reconstrucao/tdd_service_lines.md). SVC1–5 verdes. Índice transitório e validação antes de alterar capacidade ou relógio.

28/12/2026 · [Evidências](../docs/research/reconstrucao/tdd_frame_timing.md). FT1–3 verdes. A duração a partir do recebimento deixou de estender artificialmente a abertura.

28/12/2026 · [Evidências](../docs/research/reconstrucao/tdd_frame_source.md). FS1–4 verdes, sem leitura no desenho. Recompilação do Studio após ajuste do consumidor indireto.

28/12/2026 · [Evidências](../docs/research/reconstrucao/tdd_scratch_privacy.md). SCRATCH1–3, SC3, META4, SC1 e SC4 verdes. Leitura direta de scratch recusada. Sessão inicial sem worker preservada conforme SC3.

28/12/2026 · [Evidências](../docs/research/reconstrucao/tdd_readiness.md). RDY1–3 verdes. Nenhuma tabela de busca para igualdade ou sufixo. Prontidão com quebra de linha e cancelamento preservados na prova local.

28/12/2026 · [Evidências](../docs/research/reconstrucao/tdd_iosurface_hub.md). IOS1–2 verdes. Uma busca por consulta imediata. Sem varredura de retirada ociosa. Transporte Mach controlado.

28/12/2026 · [Evidências](../docs/research/reconstrucao/tdd_startup_reader.md). SR1–3, [WA1–2](../docs/research/reconstrucao/tdd_window_actions.md) e [TAR1–4](../docs/research/reconstrucao/tdd_tar.md) passaram. Subagentes com arquivos exclusivos, inventário central reconciliado. 1961 decisões em 7488 métodos, 5527 pendentes. CLI com e sem recursos passou com avisos, sem bateria ou M00.

28/12/2026 · [Evidências](../docs/research/reconstrucao/tdd_fd_events.md). KQ1 e SIG1 passaram. CLI com e sem recursos aprovada com avisos, legado idêntico. 2105 métodos decididos de 7491 na árvore ativa, 5386 pendentes.

28/12/2026 · [Evidências](../docs/research/reconstrucao/tdd_natural.md). CLI1–4, PARSE1–2 e [PR1–2](../docs/research/reconstrucao/tdd_process_policy.md) passaram. 2298 decisões em 7493 métodos ativos e 5195 pendentes. Índice de 527 seletores novos. Sem bateria ou M00.

28/12/2026 · [Evidências](../docs/research/reconstrucao/tdd_memory_maps.md). [NET1](../docs/research/reconstrucao/tdd_inet_stream.md) e MAP1–2 passaram com adaptadores de teste. CLI offline -j1 com alloc-profile e sem defaults passou com avisos. Hashes dos legados preservados. Inventário de 2654 decisões entre 7501 métodos ativos. Sem bateria ou M00.

29/12/2026 · [Evidências](../docs/research/reconstrucao/tdd_host_queries.md). HQ1–2 passaram com falha de instalação simulada. CLI em série com recursos e sem defaults passou com avisos. Verificação de hashes congelados e conferência do inventário aprovadas, 2825 de 7507 métodos ativos. Sem bateria ou baseline.

29/12/2026 · [Evidências](../docs/research/reconstrucao/revisao_memory_details.md). MAP3–4 passaram em consultas simuladas. Sem vetor na consulta pontual. Recusa de estouro e falta de avanço.

29/12/2026 · [Evidências](../docs/research/reconstrucao/tdd_launcher_host.md). LH1–2 passaram com entradas próprias. Um digest por busca e buffer reaproveitado para ancestrais validados.

29/12/2026 · [Evidências](../docs/research/reconstrucao/tdd_cli_workflows.md). CW1–4 passaram. Busca ordenada nos recibos, validação UTF-8 única por saída e prompt falível.

29/12/2026 · [Evidências](../docs/research/reconstrucao/tdd_zip.md). ZIP1–4 passaram. Controle adicional ZIP5 confirmou zero visitas após mudança de tamanho. Uma busca por prévia, nomes emprestados apenas durante validação. CLI com e sem recursos passou com avisos.

29/12/2026 · [Evidências](../docs/research/reconstrucao/tdd_host_events.md). HE1–2 passaram em simulação. Uma referência compartilhada a FSEvents entre streams independentes, drenagem em blocos.

29/12/2026 · [Evidências](../docs/research/reconstrucao/tdd_cli_language.md). CL1–6 passaram. Preservar argumentos depois da duração e recusar perfil substituído antes da escrita. CLI com e sem recursos passou com avisos.

29/12/2026 · [Evidências](../docs/research/reconstrucao/tdd_thread_pointer.md). TP1–2 passaram. Catálogo pesquisado uma vez e consulta de página só após igualdade de identidade.

29/12/2026 · [Evidências](../docs/research/reconstrucao/tdd_host_context.md). HC1–2 passaram com dados inertes. Sem reserva de inventário opcional quando ausente a referência.

29/12/2026 · [Evidências](../docs/research/reconstrucao/tdd_core_inputs.md). CI1–5 passaram. Recusa de pipes em insumos, comparação em blocos e cópia da amostra idle apenas em novo pico.

29/12/2026 · [Evidências](../docs/research/reconstrucao/tdd_binder_arena.md). BA1–4 e COST4 passaram. Uma passagem por mapa do receptor, com revalidação da memória na publicação. Nenhuma autorização reutilizada. CLI com e sem recursos passou com avisos.

29/12/2026 · [Evidências](../docs/research/reconstrucao/tdd_binder_bridge.md). Ponte Binder, [Shell](../docs/research/reconstrucao/tdd_launch_wire.md), [ELF](../docs/research/reconstrucao/tdd_execution_elf.md), [lzip](../docs/research/reconstrucao/tdd_shared_codecs.md), [CLI](../docs/research/reconstrucao/tdd_cli_inspection.md), [memória](../docs/research/reconstrucao/tdd_linux_memory.md), [eventos](../docs/research/reconstrucao/tdd_linux_events.md), [mensagens](../docs/research/reconstrucao/tdd_linux_inet.md), [permissões e propriedades](../docs/research/reconstrucao/tdd_property_service.md) e [installd](../docs/research/reconstrucao/tdd_installd.md). Mais 533 decisões e 40 seletores. ILD7 e ILD8 reproduzem divergências internas, em investigação. Diferencial de MSG_TRUNC pendente. Sem execução do legado.

29/12/2026 · [Evidências](../docs/research/reconstrucao/tdd_installd_root.md). IR1–2 confirmam correção de ILD7. [LV1–6](../docs/research/reconstrucao/tdd_linux_volume.md), [PKS1–6](../docs/research/reconstrucao/tdd_package_settings.md), [DS1–4](../docs/research/reconstrucao/tdd_display_scene.md) e [WS1–5](../docs/research/reconstrucao/tdd_window_session.md) passaram. 403 decisões líquidas adicionais. Permanecem ILD8 e WS-D1 sem validação integrada. Compilação dos alvos de teste com avisos, sem execução do legado.

29/12/2026 · [Evidências](../docs/research/reconstrucao/tdd_linux_runtime.md). LR1–4, [PIN1–3](../docs/research/reconstrucao/tdd_thread_pins.md) e [LI5–7](../docs/research/reconstrucao/tdd_netlink_compare.md). Pilotos separados da prova em convidado. Inventário com 4938 decisões e 2600 pendências no índice Git, 2611 na árvore ativa.

29/12/2026 · [Evidências](../docs/research/reconstrucao/tdd_review_positions.md). CLI com recursos e sem defaults, incluindo DT em curso, passou com avisos. Sem execução de testes legados.

29/12/2026 · [Evidências](../docs/research/reconstrucao/tdd_audio_netd.md). AN1–4, [TS1–2](../docs/research/reconstrucao/tdd_thread_signals.md) e [SV1–4](../docs/research/reconstrucao/tdd_socket_views.md) com pilotos locais. Nenhum sinal real ou tráfego de rede.

29/12/2026 · [Evidências](../docs/research/reconstrucao/tdd_native_admission.md). NA1–2 e [LR5](../docs/research/reconstrucao/revisao_linux_entry.md) com arquivos locais. 5418 decisões e 2128 pendências no índice Git, 2139 na árvore ativa.

29/12/2026 · [Evidências](../docs/research/reconstrucao/tdd_native_admission.md). Compilação da CLI em dois perfis e dos alvos de teste com avisos. Os hashes do legado conferiram em 013843.wo1H2EIT.

29/12/2026 · [Evidências](../docs/research/reconstrucao/tdd_descriptor_grants.md). DG1–6 e [FE1–4](../docs/research/reconstrucao/tdd_file_entry.md). Revisão em duas versões sem incluir mudanças locais. open_inner segue pendente por divergência de flags.

29/12/2026 · [Evidências](../docs/research/reconstrucao/tdd_runner_entry.md). ER1–4 e [EL1–4](../docs/research/reconstrucao/tdd_elf_loader.md). Compilação sem executar legado. Fila de 5923 decisões com 1632 pendências no índice e 1643 na ativa.

29/12/2026 · [Evidências](../docs/research/reconstrucao/tdd_mapping_calls.md). MC1–4 aprovados com janelas, nomes, proteção e msync simulados. Em 4096 mapas, consulta final de 4096 visitas para 14 comparações e visitas. Preservados offsets e referências.

29/12/2026 · [Evidências](../docs/research/reconstrucao/tdd_installed_lists.md). Revisões 020807.NSgG7gED e 020808.VnXtZGEj. Em src, 6090 decisões sobre 6780 métodos locais e 6769 no índice. Com Admin e Studio, 6334 decisões e 1236 ou 1225 pendentes. Verificação estática nos dois perfis da CLI e alvos de teste com avisos. Nenhuma bateria iniciada.

29/12/2026 · [Evidências](../docs/research/reconstrucao/tdd_linux_calls.md). LCX1–6 e [CEX1–5](../docs/research/reconstrucao/tdd_core_edges.md) aprovados. Revisados 307 auxiliares congelados em 31 arquivos, sem execução nem alteração de expectativas. Permanecem lacunas de entregas truncadas, cleanup e verificação de objetos.

29/12/2026 · [Evidências](../docs/research/reconstrucao/tdd_delivery_frame.md). Revisão ativa 022258.1fQ9XlB1 e índice 022258.FrfbB392. Ambos com 6575 decisões em src. Com os últimos recibos de Admin e Studio, 6819 decisões e 751 pendências na árvore ativa, 740 no índice. Verificação offline da CLI e alvos de teste com avisos.

29/12/2026 · [Evidências](../docs/research/reconstrucao/metodos_50dad60e.md). Inventário do índice com 7562 decisões. Onze métodos exclusivos do checkout em complemento separado. As provas de instrumentação e a revisão das migrações seguem abertas.

29/12/2026 · [Evidências](../docs/research/reconstrucao/metodos_6c97e75c.md). Quatro raízes Rust com 7.740 decisões e 945 seletores cadastrados. CLI, Settings, ciclos e medições focais. Migração tem 94 origens sem destino presente e 23 parciais.

29/12/2026 · [Evidências](../docs/research/reconstrucao/metodos_6ffb8fe2.md). 7.744 decisões, 972 seletores, 21 redistribuições com destinos presentes, 18 parciais, 91 ausentes. Continuidade da fase 3.

29/12/2026 · [Evidências](../docs/research/reconstrucao/metodos_3d393b00.md). 7.744 decisões e 990 seletores cadastrados. 24 de 130 redistribuições têm todos os endereços. Fase 3 em andamento.

29/12/2026 · [Evidências](../docs/research/reconstrucao/metodos_d2043649.md). 7.746 decisões e 1.010 seletores registrados. 37 de 130 redistribuições têm todos os destinos e 16 estão parciais.

29/12/2026 · [Evidências](../docs/research/reconstrucao/metodos_400d877a.md). 7.750 decisões e 1.037 seletores registrados. 48 redistribuições completas por endereço, 12 parciais e 70 ausentes.

29/12/2026 · [Evidências](../docs/research/reconstrucao/metodos_08e473cb.md). 1.064 seletores, 7.753 revisões no índice e 11 variantes locais em separado. Migração em andamento.

29/12/2026 · [Evidências](../docs/research/reconstrucao/metodos_2da69784.md). 1.104 seletores e 68 de 130 redistribuições presentes. Restam oito parciais, 54 ausentes e dois novos destinos de teste.

29/12/2026 · [Evidências](../docs/research/reconstrucao/metodos_d2642f2a.md). Dezenove origens, 7.763 revisões, quatro provas públicas e catálogo preservado. Migração em 87 de 130.

29/12/2026 · [Evidências](../docs/research/reconstrucao/metodos_e8b1e115.md). 114 redistribuições, 7.765 métodos e 1.203 seletores. Sem execução do legado.

29/12/2026 · [Evidências](../docs/research/reconstrucao/metodos_08662da8.md). 7.766 métodos conferidos. Compilação limpa revelou import exclusivo de teste em caminho de produção. Correção conferida nas duas versões. Três redistribuições parciais.

29/12/2026 · [Evidências](../docs/research/reconstrucao/metodos_74d13878.md). 7.766 revisões, 1.256 seletores e 102 vínculos congelados. Compilação limpa com avisos. Fase 3 em curso.

29/12/2026 · [Evidências](../docs/research/reconstrucao/metodos_157a0b7f.md). 128 redistribuições presentes, launcher e microG parciais. Quatro pilotos públicos e sete controles de consumidores passaram.

29/12/2026 · [Evidências](../docs/research/reconstrucao/metodos_33b766c6.md). 130 redistribuições presentes no plano revisado. Duas folhas dispensadas com justificativa, preservando os controles.

29/12/2026 · [Evidências](../docs/research/reconstrucao/metodos_fe76cecc.md). 7.780 revisões registradas e 1.305 seletores. A cobertura de instrumentação tem fila independente. Core, Admin e Studio compilaram.

29/12/2026 · [Evidências](../docs/research/reconstrucao/metodos_b3f0ac01.md). Oito arquivos de Activity, 18 corpos novos ou modificados. Preservadas as variantes locais. A operação de liberação remota continua sob prova.

29/12/2026 · [Evidências](../docs/research/reconstrucao/metodos_ea1c5ca1.md). 7.790 revisões e 1.341 seletores. Preservação dos registros de usuário e dos testes congelados confirmada.

29/12/2026 · [Evidências](../docs/research/reconstrucao/metodos_4dcc1f15.md). Fase 3. Revisados 13 corpos alterados em sete arquivos de src, 7.793 métodos no índice. Controles focais e preparação de Health. Validação por lote pendente.

29/12/2026 · [Evidências](../docs/research/reconstrucao/metodos_f8e8c0ad.md). A seleção de nomes do instalador preserva destinos. Inventário atualizado nas duas variantes, 7.797 métodos e 1.388 seletores.

29/12/2026 · [Evidências](../docs/research/reconstrucao/metodos_edb8dc45.md). O inventário também registra as consultas indiretas e as lacunas de macro. Provas de autorização, sessão e observação permanecem focais.

29/12/2026 · [Evidências](../docs/research/reconstrucao/metodos_d914a80a.md). 20 novos focais verdes, 1.427 seletores e 7.801 corpos no índice. Dois checks com avisos. Limites de aceitação por subsistema e instrumentação registrados. Fase 3 em curso.

29/12/2026 · [Evidências](../docs/research/reconstrucao/metodos_4dd06fba.md). 13 seletores novos, 1.440 no cadastro e 7.800 corpos no índice. Quatro checks nas duas árvores. Segunda passada por método iniciada em oito frentes. Fase 3 em curso.

29/12/2026 · [Evidências](../docs/research/reconstrucao/metodos_be2f97b1.md). Onda de nove frentes integrada. 130 casos novos, 128 em Python e dois em Rust. [Encaminhamentos abertos](../docs/research/reconstrucao/indices/encaminhamentos.tsv) por arquivo e método. Fase 3 em curso.
