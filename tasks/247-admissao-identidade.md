# AET-247 · Seleção, admissão e publicação de pacotes

[Sequência de início](../docs/research/reconstrucao/core_onda2.md#sequência-de-início-da-activity) · Preservados vínculo de pacote, UID e prova de armazenamento na autorização.

[Aplicação admitida](../docs/research/reconstrucao/core_onda2.md#abertura-direta-e-supervisão) · Mantidas verificações de titular, vínculo e recibo antes do despacho.

[Abertura direta](../docs/research/reconstrucao/core_onda2.md#canais-privados-e-produtores) · O lançamento mantém a identidade e a ordem de reserva. Sem alteração na admissão.

[Pacotes Android](../docs/research/reconstrucao/core_onda2.md#espera-por-sinal-único) · Comparação de classes reutilizada em app_service e validação de nomes sem cópias.

[Permissões e visibilidade](../docs/research/reconstrucao/core_onda2.md#agrupamento-no-admin-e-declarações-android) · manter empréstimos até a seleção, reter apenas a primeira ocorrência válida. Sem mudança de concessões.

[Leitura de packages.list](../docs/research/reconstrucao/core_onda2.md#core-116-a-121-e-packages-list) · campos comparados por referência, numeração decimal canônica e casos de erro. Testes das bibliotecas Java e do parcel de resolução.

Plano sobre 0ff4ee7a · Core 116–121. Preservar controle de recuperação e fonte da réplica. No leitor de packages.list medir o custo dos campos esperados, exigir apenas a alocação de HashSet numa linha. Comparar caminhos por fatias e números pela representação decimal canônica, incluindo zero, extremos i64, limites u16, prefixo, sinal, espaços e overflow. Preservar erros e ordem em registros malformados e duplicados.

[Estado instalado](../docs/research/reconstrucao/core_onda2.md#core-106-a-115-e-estado-instalado) · Verificação e leitura de réplicas agora comuns aos três caminhos. Precedência dos erros preservada.

Plano 106–115 sobre a5babdc4 · Centralizar a leitura das duas réplicas de estado e usar só pacote, versão e SDK em installed_state. Não projetar UID ou digest para leitura. Exercitar chamadas extraídas com armazenamento sintético e comparar prioridade de falhas de verificação, pacotes, restrições e SDK. Conservar validação adicional do código em check_pending_state e as transições de escrita.

[ICE1, APP1 e OPN1](../docs/research/reconstrucao/core_onda2.md#recibos-de-instalação-em-contracts) · Codificação comum em contracts, autoridade e verificação permanecem independentes. Conferência de limites, fragmentação, encerramento e alocações.

Plano sobre 7e2cb2a6 · Consolidar a representação dos recibos ICE1, APP1 e OPN1 em core/contracts/install_receipt.rs. Confrontar os bytes com vetores independentes, incluindo valores assimétricos, SDK assinado, pacote e limites de campos. Preservar elegibilidade e dados locais independentes, ordem de verificação de identidade, prazos, fragmentação, encerramento e uso único. O installd oferece o quadro inicial em uma chamada write_all. Reverter produtores e leitores juntos em caso de divergência.

[Build 232](../docs/research/reconstrucao/core_onda2.md#release-de-desenvolvimento-02374-build-232) · Falha de escrita de diagnóstico em stderr não interrompe o protocolo. Teste fechado em rodada_android.

[Limpeza de diretórios de installd](../docs/research/reconstrucao/core_onda2.md#android-shared-e-platforms-em-paralelo) · Quatro formatações caem para uma na falha inicial com CE e DE. Mantidos ordem e erro.

[Pending::bind](../docs/research/reconstrucao/core_onda2.md#core-98-a-105-e-leitura-dos-pins) · Leitura limitada a cinco campos para validar aridade quatro. Sem alteração do arquivo de pins.

Plano sobre 7f4b1b22 · Core 98–105. Medir as alocações temporárias de Pending::bind para as quatro linhas de package_cache.lock. Exigir equivalência de campos, rejeição de coluna ausente ou excedente, preservação de espaços ASCII e ausência de alocações no recorte de parsing. Manter a ordem de validação e publicação e o fingerprint de todo o restante do método.

[Réplicas de pacotes](../docs/research/reconstrucao/core_onda2.md#core-85-a-97-e-réplicas-de-pacotes) · Core e descritores Linux usam os mesmos seis caminhos. MAX_APK_SIZE reexportado com e sem keystore.

Correção de build · oxzpRZW3 revelou E0433 no limite público de APK sem keystore. Reexportar o mesmo valor de constants/android/apk junto dos outros limites, mantendo o alias privado dos ícones sob a feature. Conferir biblioteca sem features, seleção com keystore e limites de package_split.

Plano sobre 31ba87f8 · Core 85–97. Testar em Rust isolado a correspondência dos dois trios de caminhos entre PACKAGE_REPLICAS e RECORDS do Linux, por papel e modo, com e sem keystore. Centralizar nomes em constants/android/storage, conservar seleção, controle de acesso, leitura e recuperação nos proprietários atuais. Recusar troca entre backup e reserva e divergência dos valores originais. Reverter a migração dos dois consumidores em conjunto.

[Digest no descritor](../docs/research/reconstrucao/core_onda2.md#core-69-a-84-e-digest-de-apk) · Diagnóstico, reserva e leitura do contêiner compartilham a operação limitada e a conferência final de versão.

Plano da revisita 69–84 · Tratar em conjunto a seleção da sessão, o digest do APK na reserva e a leitura de base. Compartilhar em core/app/apk_input a leitura limitada e a conferência da versão após o hash. Preservar admissão pelo proprietário, erros, limites, nome exato e ordem de autorização. TDD com limite inclusivo, arquivo trocado, link, alterações de metadados e alocações de nome. Reverter a extração e os três consumidores juntos em caso de divergência.

R247-ENV3 registra os controles do split em `tests::reconstrucao`. O primeiro ID colidiu em `Ez7geUWJ`, corrigido em `HofvAgl4`. A formatação automática de quatro trechos legados alterou a impressão digital de manifest.rs em `q18YCHiG`. Restaurada a grafia original dos testes antigos. `BM9ThFIZ` mantém os mesmos 16 caminhos pendentes de `hyhf8vLU`. Preservar as quebras de linha originais até revisão do inventário.

[Environment 606–625](../docs/research/reconstrucao/rodada_environment.md) · 624 transfere strings do objeto validado sem clonar ou ordenar as chaves. Sete casos de manifesto aprovados em `fco77YXP`.

Controles complementares de R247-IST1. `4MRNyXWa` detectou o novo namespace de seis testes. `Z3yp2D87` isolou a alteração de remove_stage após recompor o bloco de testes. `T2YA2b8A` aprovou os 11 casos após verificar literalmente o novo prefixo e a substituição do trecho revisado antes de comparar os hashes originais, sem trocar os valores de referência.

[Installd 52–66](../docs/research/reconstrucao/rodada_installd.md) · controle R247-IST1 registrado. `6ThBFEfi` aprovou a remoção limitada ao estágio nomeado. `mVZVGiGO` validou registro e piloto.

[Contrato de mensagens](../docs/research/reconstrucao/core_onda2.md#core-47-a-64--mensagens-de-lançamento) · identidade, cliente do instalador e registro de catálogo usam a mesma codificação de comprimento.

Plano Core 47–64 · Reunir o formato de mensagens de lançamento do catálogo, HeadlessServer e instalador em core/contracts/launch. Manter admissão, seleção de fase, limites de 255 e 512 bytes e erros nos pontos adequados. Comparar bytes, limites, rejeição antes de escrever e número de chamadas a Write. Reverter codificador e consumidores juntos em caso de desvio.

[Leitura de identidade](../docs/research/reconstrucao/core_onda2.md#core-39-a-46--bootstrap-e-broker) · texto hexadecimal de largura fixa em quatro pontos, sem mudança na autoridade de admissão.

Plano de revisita Core 39–46 · Consolidar decodificação textual de 32 bytes em shared/algorithms/digest, usada pelo lançamento e pela descoberta de vizinhos. Preservar verificação de identidade e recibos no Android. Exercitar caixa mista, comprimento, caracteres inválidos, dados não ASCII e controles do broker. Reverter leitores juntos se houver divergência.

[Diagnóstico e inspeção](../docs/research/reconstrucao/core_onda2.md#core-427-a-455). Classificação tipada usada por admissão e relatório. Quatro portas usam o mesmo orçamento de entrada.

Plano 431–455. Mover a classificação de diagnósticos para core/domain/diagnosis. Doctor deve identificar explicitamente os dois resultados de compatibilidade AET-061, preservando Check e State públicos. Relatório, splits e memorização devem consumir a mesma classificação sem interpretar a mensagem. Provar que a redação de evidência não altera o bloqueio e preservar as decisões sobre ABI, digest, assinatura, namespace e carregamento efetivo. Reversão conjunta de Doctor, domínio e admissão.

30/12/2026 · [R247-INPUT1/2/3](../docs/research/reconstrucao/core_onda2.md#volumes-e-entrada-única-do-apk). Fluxo não regular preserva o prefixo. Arquivo regular mantém o descritor selecionado mesmo após renomeação. Baterias focais aprovadas.

30/12/2026 · Plano Core 372–386. Consolidar leitura de APK de diagnóstico e Native Probe no Core app. Passar o descritor já aberto e o prefixo lido. Preservar mapeamento desde zero, limite global e conferência posterior do tamanho. Para fluxos não regulares, usar a leitura limitada do pacote sem segunda abertura. Testar arquivo renomeado, prefixo de fluxo e arquivo vazio. Manter chamada ELF e interpretação do conteúdo nos donos atuais. Não alterar admissão nem publicação do pacote.

30/12/2026 · [Partes e atualização](../docs/research/reconstrucao/core_onda2.md#partes-do-apk-e-recuperação-de-código). Pilotos 26/26, visual 40 aprovados e um ignorado, diretórios 3/3. Nenhum ganho de latência inferido.

30/12/2026 · Plano 352–355. Em leave_only, usar entries_matching ao selecionar diretórios de código de primeiro nível. Manter todos os nomes internos para não remover pastas mistas e preservar a revalidação de identidade antes da limpeza. Piloto com 64 diretórios estranhos e um arquivo com prefixo de diretório. Exigir zero cópias desses nomes e preservar os casos de troca de diretório e arquivo corrente.

30/12/2026 · Plano 346–351. Medir split_types nos pacotes opcionais e obrigatórios. Antecipar apenas o predicado needs_splits em complete, depois da autenticação. Manter a ordem de erros e a exigência de assinaturas iguais. Dimensionar listas de partes após os limites e testar pasta cheia, excesso, duplicação e assinatura divergente. Reversão local em visual/splits.rs.

30/12/2026 · [Recuperação e publicação](../docs/research/reconstrucao/core_onda2.md#recuperação-e-publicação-do-runtime). Admissão e pilotos 22/22. As cinco divergências históricas tiveram seus controles reconciliados com os contratos. Não encerra a validação do marco.

30/12/2026 · Plano de validação de constantes. Preservar os resumos anteriores de visual, app_data e package_cache. Conferir proprietário, importação exata, valor e número de usos por módulo antes de reconstruir os literais no teste. Rejeitar cópia local, mudança de valor, consumo removido ou corpo divergente. Manter separado o controle de installd até conferir a mudança de contrato e os testes adicionais.

30/12/2026 · [Provisionamento Core 333–338](../docs/research/reconstrucao/core_onda2.md#abertura-da-sessão-do-sistema). Mantidos controles de atualização, assinatura e instalação. Catálogo validado em `cdfba851`, quatro divergências em aberto.

30/12/2026 · [R247-PEND1 e candidata 230](../docs/research/reconstrucao/core_onda2.md#candidata-230-e-instalação-pendente). Sete testes focais passaram. Cinco controles históricos pendentes.

30/12 · [Core 319–328](../docs/research/reconstrucao/core_onda2.md#abertura-visual-e-presença-de-registros). Digest emprestado e consulta compartilhada de presença em 2b67a380. QuickCore exibiu o primeiro quadro de org.fossify.math na release local recompilada na árvore principal.

30/12 · [Core 314–318](../docs/research/reconstrucao/core_onda2.md#recibos-de-instalação-e-alocações). Recibos AETP1 e AETP2 com campos limitados e escrita direta. Piloto R247-CODEC1 e controles nativos em 8446c5cf.

30/12 · [Core 307–313](../docs/research/reconstrucao/core_onda2.md#origem-do-volume-de-settings). Reabertura e atualização compartilham a leitura da origem. Registro idêntico evita duas separações de prefixo. Seis casos focais aprovados.

30/12 · [Core 300–306](../docs/research/reconstrucao/core_onda2.md#forma-textual-da-identidade). Admissão, instalação e configuração usam uma regra de identidade textual em foundation. R247-IDT1 constatou três cópias antes da migração. Dezesseis testes focais passaram duas vezes.

30/12 · [Core 293–299](../docs/research/reconstrucao/core_onda2.md#leitura-de-apk-por-descritor). Leitura posicional e conferência de versão de APK consolidadas para worker e idiomas em 301d7255. Três testes Rust e nove Python aprovados.

30/12 · [R247-RCV1–3](../docs/research/reconstrucao/core_onda2.md#recuperação-de-diretórios-temporários). Seleção antes da cópia e uma aquisição por candidato. Oito threads de teste, duas execuções dos nove casos nativos aprovadas. Manteve-se a exigência de nota de reserva.

30/12 · [R247-ENV1 e ENV2](../docs/research/reconstrucao/core_onda2.md#raiz-de-ambientes). Mantida a conferência de Applications antes de Environments. Seleção na listagem não constrói erros.

30/12 · [R247-DIR3–4](../docs/research/reconstrucao/core_onda2.md#criação-na-recuperação-e-no-cache). Testadas as decisões de commit do runtime e o cache privado em HOME temporário. Controles APX9 e REC4 reconciliados.

30/12 · [R247-DIR1 e DIR2](../docs/research/reconstrucao/core_onda2.md#criação-de-diretórios-privados). Preparação concorrente e validação de tipos pelo host. Restam dois consumidores com divergências nos controles prévios.

30/12 · [R247-PW7](../docs/research/reconstrucao/core_onda2.md#memória-da-seleção-de-candidatos). Seleção ordenada sem árvore auxiliar. Mantidas precedência, observação e propagação de erros de leitura.

30/12 · [R247-PW5 e PW6](../docs/research/reconstrucao/core_onda2.md#inventário-de-containers). Precedência estável de .aet nas duas ordens. Um índice de relocação inválido não publica um app. Falha de permissão no caminho movido não vira estado incompleto.

30/12 · [R247-MAN3](../docs/research/reconstrucao/core_onda2.md#pico-na-releitura) mede o pico entre serialização e validação. A saída escrita e o resultado lido continuam idênticos nas fixtures.

30/12 · [R247-PUB1](../docs/research/reconstrucao/core_onda2.md#publicação-do-recibo). Primeiro registro e nova geração usam Apks::record. Preservadas a ordem dos APKs, a origem, a identidade e a recusa de lista desordenada.

30/12 · [R247-PID1](../docs/research/reconstrucao/core_onda2.md#identidade-da-prévia). Sem clone do objeto de assinatura na prévia. A divergência de digest continua bloqueando o perfil e a atualização continua exigindo sua própria decisão.

30/12 · Corrigidas duas leituras em container_owners. Mantidos os três hashes e verificados os dois novos donos em location. [Evidência](../docs/research/reconstrucao/core_onda2.md#leitores-da-fachada).

30/12 · [R247-CM1 e CM2](../docs/research/reconstrucao/core_onda2.md#fachada-e-leituras-do-container). Fachada visual/container/mod.rs e leituras em location. Preservadas as quatro chamadas, a confirmação por digest e a distinção entre dica de nome e autoridade. Nome emprestado do inventário durante a instalação. Dez testes focais.

30/12 · [R247-IPT8–11 e APX4](../docs/research/reconstrucao/tdd_installd_paths.md#migração-entre-ce-e-de). Origem, destino, pais e marcas conferidos após autorização. Continua aberta a exclusão entre processos e a recuperação após remoção.

30/12 · [R247-IPT4–7](../docs/research/reconstrucao/tdd_installd_paths.md#identidade-e-remoção) cobrem a identidade de CE/DE e a recuperação de troca durante remoção. A origem da migração segue em análise.

30/12 · [Inode de cache após renomeação](../docs/research/reconstrucao/tdd_installd_paths.md#troca-durante-a-preparação). O controle de substituição durante o preparo reprovou antes da correção. Conferência por nome sem seguir symlinks aprovada em Darwin. [Experiência APEX](../docs/research/reconstrucao/concorrencia_abertura.md#o-custo-da-projeção-apex) restrita ao laboratório.

30/12/2026 · [Pacotes e concorrência na abertura](../docs/research/reconstrucao/concorrencia_abertura.md). Cinco pilotos recuperados e 16 controles vizinhos aprovados. Reavaliar posse e mudanças de identidade durante preparo antes do aceite concorrente.

Em andamento desde 28/12/2026 na [AET-241](241-reconstrucao-core.md). Integra o [plano aprovado para implementação](../docs/research/reconstrucao/plano.md). Responsável técnico — Core e autoridade Android de pacotes. Dependências — AET-246.

## Fronteira e execução

stored_mapped_with_digest, stored_with_digest, inspection e own_session repetem etapas. A limpeza de staging requer prova de posse. [Análise do recorte](../docs/research/reconstrucao/instalacao.md) e [migração por origem e consumidor](../docs/research/reconstrucao/indices/migracao.tsv). Consultar também os [destinos sem origem anterior](../docs/research/reconstrucao/indices/novos.tsv).

Unificar E38, E39 e E46 por identidade, separar leitura de autorização e confirmar posse ao publicar ou desfazer. Preservar verificação de cada split.

## Contraprova e recuperação

R247 · Trocar recibo entre seleção e uso, alternar UID e revogar reserva. Preparar staging preexistente com sentinela e falhar antes da posse. Repetir com base e splits íntegros.

Cache por caminho perde identidade. Parar publicação, voltar ao último recibo confirmado e preservar material de recuperação sem remover diretório de origem incerta.

## Critérios de aceite

- Sentinela alheia intacta, publicação integral ou anterior, zero cache aceito após troca. Uma resolução por conjunto estável e tentativa dentro do mesmo domínio de confiança. Contar bytes e digest por fronteira.
- Antes de implementar, registrar o Red de cada comportamento. Usar só o caso novo exato em Red, Green e Refactor e verificação rápida de compilação. Registrar fixture, ambiente, revisão, esperado, observado, custo e logs em cada passagem.
- Aplicar a [matriz de validação](../docs/research/reconstrucao/matriz.md) e documentar bloqueios, repetições, reversão, impacto na CLI e Settings e diferença frente à abertura. Atualizar a tarefa, o quadro e o diário. Não alterar expectativas legadas.

## Evidência

Fase 3 autorizada em 28/12/2026. Validação integral e aceite pendentes.

28/12/2026 · [Evidências](../docs/research/reconstrucao/tdd_selecao.md). Quatro controles de seleção e quatro de [posse da reserva](../docs/research/reconstrucao/tdd_staging.md). A recuperação preserva órfãos sem nota. A comparação e o rename permanecem operações distintas. E46 e a validação integrada seguem pendentes.

28/12/2026 · [Evidências](../docs/research/reconstrucao/tdd_metadados.md). Uma fotografia por decisão de metadados. Recibo validado ao fim do hash. Custos e limites por método nos registros de cache, reservas, Binder e conversão.

28/12/2026 · [Evidências](../docs/research/reconstrucao/tdd_custo_imagem.md). Volumes sob bloqueio usam os próprios descritores. Uma preparação concorrente por perfil e conferência de versão após a leitura dos manifestos.

28/12/2026 · [Evidências](../docs/research/reconstrucao/tdd_volumes.md). Pré-verificação em blocos, identidade do catálogo e posse do volume nos dois layouts. Seis casos novos passaram, incluindo liberação após contenção no quinto lock. Integração pendente.

28/12/2026 · [Evidências](../docs/research/reconstrucao/tdd_apex_cost.md). Uma leitura de linha para os dois consumidores do lock, nomes emprestados e raiz preservada em entries. AP4 a AP6 aprovados com adaptadores controlados.

28/12/2026 · [Evidências](../docs/research/reconstrucao/tdd_icon_cost.md). ICO1 e ICO2 aprovados. Eliminadas a segunda resolução da camada e a consulta duplicada de cores, mantendo o orçamento das referências.

28/12/2026 · [Evidências](../docs/research/reconstrucao/tdd_permission_query.md). R247-QRY1 a QRY4 passaram. Filtro antes da abertura, hash reaproveitado nos bytes verificados, uma leitura de manifesto e apresentação sem desenho quando dispensável. A listagem ainda confere recibos.

28/12/2026 · [Evidências](../docs/research/reconstrucao/tdd_manifest_cost.md). R247-MAN1 e MAN2 passaram com igualdade de bytes e recusas preservadas.

28/12/2026 · [Evidências](../docs/research/reconstrucao/tdd_admission_cost.md). ADM1 a ADM3 verdes. Uma consulta ao catálogo por busca, mantendo o handle externo fora dos índices compilados.

28/12/2026 · [Evidências](../docs/research/reconstrucao/tdd_admitted_read.md). Uma leitura de manifesto por operação, rechecagem por identidade após a leitura e validação comum de proprietário. Os seis focais e os quatro controles afetados passaram.

28/12/2026 · [Evidências](../docs/research/reconstrucao/tdd_apk_set.md). Quatro pilotos de conjunto e dez controles passaram. A abertura mantém os mapas necessários, a verificação solta cada parte imediatamente.

28/12/2026 · [Evidências](../docs/research/reconstrucao/tdd_package_watch.md). Inscrição antes da leitura e retenção do catálogo anterior em falha. Restam notificações reais, entrega de broadcasts e identidade de vizinhos.

28/12/2026 · [Evidências](../docs/research/reconstrucao/tdd_installer_completion.md). Sinal preservado antes de cancelar, manifesto e assinatura no mesmo descritor e remoção da varredura de componentes sem consumidor. Ver também tdd_neighbor_identity.md.

28/12/2026 · [Evidências](../docs/research/reconstrucao/tdd_package_cache.md). PC1–3 verdes. Os dois acessos à raiz usam o descritor emprestado. Publicação reutiliza os bytes conferidos sem perder o vínculo com o arquivo.

28/12/2026 · [Evidências](../docs/research/reconstrucao/tdd_app_snapshot.md). AS1–3 verdes. Preservado descritor independente quando a raiz é devolvida e a reabertura por nome após a cópia.

28/12/2026 · [Evidências](../docs/research/reconstrucao/tdd_visual_request.md). VR1–2 e [BF1–2](../docs/research/reconstrucao/tdd_boot_files.md) passaram. A prova inclui falha intermediária e nova busca da base. A geometria continua verificada em cada ocorrência.

28/12/2026 · [Evidências](../docs/research/reconstrucao/tdd_visual_inputs.md). [AD1–3](../docs/research/reconstrucao/tdd_administration.md), VIN1–4 e [DC1–4](../docs/research/reconstrucao/tdd_display_catalog.md) passaram. Conferir diretórios e base regular antes da remoção de alternativas não prova validade do APK. A revisão de permission_equivalence complementa [a anterior](../docs/research/reconstrucao/tdd_custo_imagem.md).

29/12/2026 · [Evidências](../docs/research/reconstrucao/tdd_worker_domains.md). WD1–4 passaram. A limpeza do áudio ocorre antes de aguardar os serviços. Montagens conservam gramática estrita. Validar a identidade inicial não dispensa a reabertura do diretório ao final.

29/12/2026 · [Evidências](../docs/research/reconstrucao/tdd_proof_inputs.md). PI1–4 passaram, com controle separado do custo do lock. Gramática e prazos preservados.

29/12/2026 · [Evidências](../docs/research/reconstrucao/tdd_parcel_info.md). PIF1–5 passaram com dois marcadores de certificados distintos, preservando grupo e descrição. Diferencial pendente.

29/12/2026 · [Evidências](../docs/research/reconstrucao/tdd_parcel_info.md). PIF5 compilado e alinhado sem assinatura. PIF6 passou com capturas sintéticas. Comparação real pendente.

29/12/2026 · [Evidências](../docs/research/reconstrucao/tdd_catalog_calls.md). CATX1–6 passaram. A união de 256 itens passou de 770 para duas alocações novas. A classificação em uma passagem custou 96 bytes adicionais na fixture. [SNP1–5](../docs/research/reconstrucao/tdd_package_snapshots.md) caracterizaram duas árvores. Flags, identidade e divergências de recursos locais continuam sem aprovação de compatibilidade.

29/12/2026 · [Evidências](../docs/research/reconstrucao/tdd_admission_neighbors.md). ANX1–5 conferidos, preservada autorização definitiva mesmo sem pista leve. [PCX1–8](../docs/research/reconstrucao/tdd_package_calls.md) aprovados. Alteração de dex.rs muda a chave de inspeção após recompilação. Testes de identidade usam dados inertes.

29/12/2026 · [Evidências](../docs/research/reconstrucao/tdd_update_identity.md). UPI1–5 nas duas variantes e após integração. Uma construção de Received. Manter a guarda de identidade até a publicação.

29/12/2026 · [Evidências](../docs/research/reconstrucao/tdd_package_split.md). Separados diagnóstico de pacote, arquivo de GApps e retrato. PKD, PGA, TAR3–4 e NA1–2 passaram nos recortes documentados.

29/12/2026 · [Evidências](../docs/research/reconstrucao/tdd_icon_parcel.md). Ícone e Parcel distribuídos com pilotos focais. Oito arquivos locais preservados.

29/12/2026 · [Evidências](../docs/research/reconstrucao/metodos_400d877a.md). Separadas emissão, configuração e autoridade. Corrigido acesso a themed sem alterar testes históricos.

29/12/2026 · [Evidências](../docs/research/reconstrucao/tdd_package_records.md). Quatro origens de estado e assinatura redistribuídas. Permanecem avisos de formatação no legado.

29/12/2026 · [Evidências](../docs/research/reconstrucao/tdd_package_admission.md). Cinco redistribuições adicionais cobertas por APX1–10, controles dependentes e compilação integrada.

29/12/2026 · [Evidências](../docs/research/reconstrucao/tdd_container_owners.md). Container e pacotes com variantes preservadas. Ainda parciais launcher, microG e instalador.

29/12/2026 · [Evidências](../docs/research/reconstrucao/tdd_owner_access.md). Registro e posse separados. Sessão alheia e inexistente recusadas sem efeitos.

29/12/2026 · [Evidências](../docs/research/reconstrucao/metodos_33b766c6.md). IDP1–5 passaram. Projeção emprestada, seleção de classe sem repetição e protocolo de identidade com certificado real.

29/12/2026 · [Evidências](../docs/research/reconstrucao/tdd_zygote_dispatch.md). Predicado único de lançamento para o catálogo compilado. O supervisor continua conferindo a identidade do APK.

29/12/2026 · [Evidências](../docs/research/reconstrucao/metodos_be2f97b1.md). AXC, CPJ e OPR verdes. A abertura autentica o APK externo uma vez, e o fim da espera por reserva autentica de novo.
