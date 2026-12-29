# AET-245 · Recusas de Activity e saída de diagnóstico

Leitura em fe76cecc, sem mudança nas origens estudadas até b3f0ac01. [AET-245](../../../tasks/245-perfil-controles.md) exige ausência de dados vedados em erros e traces. Os seis pontos de emissão com reason nestas cinco folhas formatam a mesma String usada na resposta Binder. A representação Debug escapa caracteres, mas ainda reproduz conteúdo. Manter a exceção e o payload enviados ao chamador. Restringir os dados na emissão do diagnóstico, antes de qualquer gravação.

## Encaminhamento observado

O lançamento em src/core/app/activity/quickcore/mod.rs:72–116 prepara o volume e passa pelo presenter. processes/mod.rs:148–177 confere o filho e invoca Start::serve_visual. Em src/subsystems/android/activity/authority/opening.rs:218–278 o thread do endpoint registra o serviço e cria ActivityAuthority. transport.rs:266–332 decide session_client e devolve diretamente as respostas específicas. A proteção só no fallback de dispatch em transport.rs:482–488 não alcança essas folhas. A revisão do fallback é da unidade central.

Os eprintln! consultados escrevem no stderr corrente sem perguntar por perfil, LaunchLogs ou assinatura do Inspector. A escolha de authority.stderr no broker em binder_domain/participants.rs:85–86 e direct/participants.rs:98–100 não estabelece redirecionamento desse thread. Se o stderr for encaminhado a arquivo de sessão, interfaces/admin/src/sessions/mod.rs:977–1008 lê stdout e stderr por worker e records.rs::session inclui as linhas em Traces. Um filtro posterior não consegue impedir a primeira emissão. Não se constatou por leitura que todo diagnóstico alcance um arquivo ou o JSON de perfil.

## Origens e decisões por rota

Diretório de referência src/subsystems/android/activity/authority. requests.rs:27–45 reduz erro de decodificação a literal em malformed e finish. unanswered preserva qualquer String. Refusal::Exception em mod.rs:438 não codifica procedência.

| Saída | Origem do texto e precedência | Decisão proposta |
| --- | --- | --- |
| package_installer/installer.rs:28–35 | package_installer_call atende o nó e a sessão. answer_installer inclui modo numérico e erro de criação do staging. answer_session em package_installer.rs:562–574 propaga validate_split_name de staging.rs:5–20 com nome inválido ou nome ausente, além de Display de I/O. | Emitir componente fixo, operação e exceção. Não incluir node, sessão, nome, caminho nem Display. Manter Writer novo na recusa, sem devolver offsets, arquivos ou bridges parciais. |
| grants/prompt.rs:119–124,133–138 | permission_manager escolhe permission_info para GET_PERMISSION_INFO ou own_permission. Interface, fim do corpo, objetos, pacote, flags, usuário e dispositivo produzem literais fechados. Ambos os caminhos usam hoje o mesmo log. | Uniformizar os dois erros sem introduzir nomes de pacote, permissão ou dispositivo. Não alterar refresh_for ou a precedência dos checks. O helper deve ser chamado somente na recusa. |
| media/cursor.rs:175–183 | serve lê method de CALL, target usa o volume em query.rs:76 e select reproduz coluna inválida em :209. Em :221–226 Failure::Statement passa a mensagem de sqlite3_errmsg de src/platforms/macos/table_query.rs:181–182. inventory.rs:163 inclui modo inválido. UPDATE em :239–252 reduz os campos a MUTABLE, mas expõe a escolha do chamador. | Manter respostas de banco, cursor e transferência de arquivo. Nenhuma reprodução de método, URI, coluna, SQL ou modo no log. Preservar a restauração de cursors em transport.rs. |
| documents/protocol.rs:110–120 | serve com OPEN_FILE ou OPEN_ASSET_FILE passa a string do modo a permissions.rs:131–134. A recusa de modo incorpora texto arbitrário antes de granted. O comentário sobre nomes de arquivo é insuficiente. Em OPEN_TYPED_ASSET_FILE o tipo incompatível resulta em literal em provider.rs:128–139. | Remover o comentário incorreto e usar o mesmo diagnóstico fechado. Não mover granted, mudar precedência de tipo ou suprimir a mensagem da resposta. |
| documents/permissions.rs:241–249 | grants lê URI, modos, pacote e usuário e pode incluir bits rejeitados em hexadecimal ou operação numérica. O erro de gravação aparece também num log separado em :192. | Remover o log interno e emitir uma única recusa no retorno externo, após restauração. |

### Persistência

quickcore/binding.rs:281 chama app_documents::prepare. Em app_documents.rs:11–42 o Core identifica o titular pelo pacote, recebe o registro privado quickcore-documents e injeta SaveGrants. A closure revalida binding e proprietário, aplica limite total de 256 KiB com cabeçalho e publica pelos descritores privados. A tabela serializada por Documents::persist em permissions.rs:40–57 contém ID, modos, timestamp e caminho do host. Não há impressão direta dessa tabela no ramo analisado. A abstração permite erro de I/O com mensagem variável.

Em grants:150–202 o código valida o pedido antes de selecionar a entrada. Salva persisted e since, atualiza a concessão em memória e tenta publicar. Em erro há hoje eprintln! do erro antes da restauração. Uma falha de escrita em stderr pode interromper esse caminho. Proposta local, testar self.persist().is_err(), restaurar os dois valores no mesmo índice e devolver EX_ILLEGAL_STATE com a mesma mensagem. Só então answer_grants emite uma linha fechada. Não repetir save, não tentar apagar arquivo, não atribuir atomicidade física à restauração da memória. Distinguir persist da operação grant que entrega uma concessão transitória.

## Reuso e assinatura proposta

O [plano de perfil](plano_perfil.md) separa os níveis e campos permitidos dos dados do perfil. src/core/contracts/diagnostic_event.rs contém ChildEvent, fechado para marcos de snapshots de filhos. contracts/telemetry.rs descreve sites, resultado e métricas. Nenhum dos dois é um emissor de exceções Binder. Importar Core no subsistema inverteria a dependência. Não criar coletor, arquivo, cache, sequência ou ativação nova aqui. Usar o canal stderr já existente com uma única função interna na unidade de transport, compartilhada com service_reply e o fallback.

Assinatura mínima sugerida em authority/transport.rs, **pub(super) fn report_refusal(service: &'static str, code: u32, exception: i32)**. Os únicos chamadores passam literais estáticos do domínio, inclusive locale e uimode já usados por service_reply. Alternativa mais restrita se o dono central já dispuser de enum de componentes, usar esse tipo no primeiro argumento. Não passar Call completo, Refusal, texto, UID, node, objeto genérico Display ou conteúdo da operação. Uma escrita com writeln! e retorno de I/O descartado preserva a decisão do Binder se stderr falhar. Não formatar previamente em String. Se também for objetivo central eliminar a duplicação de serialização, uma função **write_refusal(reply: &mut Writer, service: &'static str, code: u32, exception: i32, reason: &str)** pode reusar report_refusal e escrever i32, String16 e zero. O preparo ou descarte de uma resposta parcial deve continuar com quem detém a resposta. A assinatura mínima é preferível para que nenhum texto alcance o emissor.

A presença de código numérico de transação só é aceitável se autorizada pela política central. Se o domínio exigir vocabulário totalmente fechado, descartar o número de operação desconhecida ou usar uma categoria fixa. Não inferir severidade pelo sinal de exception, porque códigos de banco e AIDL diferem. Essa contenção não pretende concluir a infraestrutura de diagnóstico estruturado da AET-245.

## Montagens e prova proposta

* R252-COPY2, common_adapters.py:79–149, extrai somente service_reply, intercepta eprintln! e exige que o stderr inclua explicitamente a razão Unicode do dublê. É conflito de contrato com a nova negativa. Exige decisão do responsável pela campanha antes de trocar essa expectativa. Preservar as asserções de bytes Unicode, contagem de alocações, retenção limitada e chamadas, manter a evidência original e acrescentar caso focal que confirme a ausência da sentinela no canal diagnóstico. Não simular texto antigo na montagem.
* R249-DGR1,2,3,6 em document_grants.py:15–30 extraem grants e answer_grants. A montagem precisa incluir o helper real no mesmo namespace. DGR4 e os controles de escolha não extraem esses métodos. activity_media.py:17–30 usa row e select, não a saída de answer. activity_owners.py e variant_owners.py verificam funções e bytes legados. Não deslocar esses métodos. jobs_broadcasts.py e service_owners.py recortam outros pontos de transport.
* Provas inéditas separadas para erro de split, modo de documento, método ou coluna de mídia, recusa nos dois ramos de PermissionManager e persistência recusada. Para cada uma, guardar sentinelas sintéticas com Unicode e quebra de linha somente dentro da fixture. Conferir por comparação local a resposta integral com a sentinela quando o serviço a devolvia, zero cópia da sentinela no diagnóstico, uma linha no erro e silêncio no sucesso. Medir sem imprimir os valores. Incluir sink fechado e confirmar que não interrompe a resposta, a restauração de persisted e since, a ausência de novas gravações e a liberação de recursos.
* Não atribuir o controle dessas folhas a outras saídas. package_installer.rs:728,1016,1096,1116,1181 inclui diagnósticos próprios e um caminho de staging no modo counter-audit. A origem tem variante local preservada. Verificar dependências de auditoria antes de alterar. media/mod.rs:169 e inventory.rs:115,228 também registram I/O diretamente. documents/picker.rs e providers.rs têm outros fluxos independentes. Nenhum deles está automaticamente coberto pela contenção da exceção final.

Nenhuma alteração de implementação, prova ou expectativa neste levantamento.

## Plano aprovado para o corte

A unidade central assume transport::write_refusal com a assinatura acima, transport::report_refusal e a decisão de COPY2. As folhas só enviam o motivo ao serializador. Cinco rótulos estáticos distinguem installer, permissionmgr, media, documents e document-grant. O emissor recebe apenas service, code e exception. Uma linha level=WARN event=activity.refused por negativa, sem identificar nó nem participante. Nas folhas, manter os dois caminhos da permissão, o descarte do buffer parcial no instalador e a restauração dos dois valores antes da resposta de URI. A montagem isolada de DGR incorpora os dois métodos, preservando todos os oráculos.

Controles novos em tests.reconstrucao.refusal_clients.RefusalClients, um seletor por processo.

| Caso | Método | Critério |
| --- | --- | --- |
| R245-RCL1 | test_boundaries | Os seis ramos das cinco folhas usam write_refusal com rótulo fixo. Nenhum log direto ali nem no rollback. |
| R245-RCL2 | test_restore | Usar o handler real de concessões, forçar duas recusas de persistência. Primeiro rodar com FD 2 aberto somente para leitura, depois com captura privada. Resposta integral e lista iguais às esperadas, dois saves tentados, dois erros saneados na captura gravável. |
| R245-RCL3 | test_payload | Extrair os métodos de resposta reais com dependências de negócio sintéticas que retornam uma recusa com Unicode e quebra de linha. Exercitar sete erros, incluindo ambos os nós do instalador e os dois ramos de permissão, e um sucesso. Comparar resposta por bytes, ausência de arquivos e offsets indevidos e vocabulário do stderr, sem imprimir a sentinela. |

Red estrutural em 062639.fKWwb693 registrou seis falhas, uma por domínio e a de persistência. As duas provas comportamentais são independentes da verificação de forma.

RCL2 em 062718.Bg2Ukgna e RCL3 em 062720.2hdEcZBv falharam nas asserções sobre o texto de stderr. Nessa versão, o processo com FD 2 aberto apenas para leitura terminou em 0. Não foi reproduzida interrupção do rollback nesse controle. A prova confirmou duas tentativas e resultados corretos antes de comparar as mensagens. A alegação de risco por falha de E/S continua distinta da duplicação de logs efetivamente observada. O piloto usa subprocesso isolado e comparação em memória. A evidência persistida não precisa copiar a linha que contém o valor da fixture.

Em package_installer/installer.rs::package_installer_call, grants/prompt.rs::permission_manager (dois ramos), media/cursor.rs::answer, documents/protocol.rs::answer e documents/permissions.rs::answer_grants, delegação ao único write_refusal de transport. Em documents/permissions.rs::grants, o erro de persistência restaura o par antes de retornar. O fluxo de sucesso não mudou. A checagem estrutural RCL1 passou em 062742.5bJGBIRI, ainda sem prova integrada de compilação.

## Green e Refactor

Na integração com transport, o sanitizador aplica lista fechada de rótulos. A montagem de document_grants.py extrai os dois métodos reais e ajusta somente o caminho relativo no crate sintético. No Refactor, refusal_clients.py passou a reusar essa extração única. RCL2 usa o mesmo executável em três processos privados. O primeiro herda FD 2 somente para leitura, o segundo recebe um pipe sem leitor (BrokenPipe), o terceiro verifica o conteúdo capturado. O controle de pipe foi adicionado no Green, portanto não se atribui a ele um Red anterior. As sete recusas de RCL3 preservaram o payload Binder, incluindo Unicode, e produziram somente as sete linhas esperadas. O sucesso produziu apenas a resposta.

Cada execução utilizou evidence-run e um seletor exato de python3 -B -m unittest. Os focais Rust usaram nice -n 15 e rustc --edition 2024 em diretório temporário, sem Cargo. Recibos locais de 29/12/2026, todos com saída 0 nas colunas abaixo.

| Seletor | Green | Refactor |
| --- | --- | --- |
| R245-RCL1 | 062742.5bJGBIRI | 062853.n0ONK5nY |
| R245-RCL2 | 062849.ZA3vqlok | 062853.Nql6Upg3 |
| R245-RCL3 | 062850.VZSyDpzc | 062854.4CjHxn05 |

Os controles R249-DGR1, DGR2, DGR3 e DGR6 passaram individualmente em 062854.L6ESaxIn, 062855.nWTdxIIE, 062856.jbgQPlJy e 062856.fnSwLDnI. Na conferência dos sete recibos finais não houve aviso do compilador ou panic. Os textos de negócio sintetizados nos ramos de RCL3 não exercitam a decodificação completa do instalador ou do provedor. A verificação integrada e as saídas independentes citadas acima permanecem separadas.

## R245-RCL4 · Escrita única na permissão

Revisão posterior identificou duas chamadas iguais ao serializador dentro de permission_manager. O piloto novo test_permission_writer detectou em 062951.bPEKqRLo duas ocorrências de write_refusal, duas de tratamento da exceção e duas construções de Parcel. Antes do corte, RCL3 ampliado para conferir também PermissionInfo presente e ausente passou em 062955.Lgl6zbKD. Foram mantidas as recusas dos dois ramos e a decisão escalar.

Agora os dois métodos de negócio continuam mutuamente exclusivos. Cada resultado válido escreve seu payload no Writer, por map. Se falhar, o escritor ainda vazio recebe uma única exceção pela rota comum. Há uma única construção de Parcel. O comentário descreve os formatos, sem referência à seleção da lista. O Refactor escreve a presença do PermissionInfo uma única vez como inteiro e só serializa um corpo presente. O custo diminuído é de duplicação no fonte. Cada operação já passava por apenas um dos ramos em execução.

RCL1 passou a exigir um destino único também para permissionmgr e verifica os dois chamadores. RCL4 exige exatamente uma ocorrência de cada método e do fechamento comum. Green de RCL1, RCL3 e RCL4 em 063008.QB70JXoH, 063008.QLoXAnV4 e 063011.YrX3L37v. Refactor em 063015.JyyUcJwq, 063015.QYCy0FrQ e 063016.Hopahcae. Todos com saída 0. RCL2 não depende de PermissionManager.
