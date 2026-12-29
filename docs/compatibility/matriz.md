# Matriz de compatibilidade

28/12/2026 · [AET-249 · documentos](../research/reconstrucao/tdd_document_grants.md). O contrato de TAKE exige cobertura integral dos modos pedidos. O piloto local recusa o pedido misto após restaurar só leitura e preserva modos, horário e persistência. [Fixture de comparação](../../tests/fixtures/document-grants/README.md) compilada sem assinatura. Android 15 r1 é referência de código. Comparação em execução pendente.

28/12/2026 · AET-243. O [controle sintético de mprotect](../research/reconstrucao/tdd_protecao.md) preserva o primeiro EACCES quando há código tardio no mesmo intervalo. [ELF](../research/reconstrucao/tdd_elf.md) e [sockets](../research/reconstrucao/tdd_sockets.md) têm controles de estrutura e de leitura. Nenhum desses casos constitui execução diferencial ou amplia a cobertura declarada de aplicativos.

24/12/2026 · [AET-187](../../tasks/187-ecossistema-google.md#emenda-ao-adr-104-binder-entre-apps-qgk-self-check-visual-e-auditoria-416-kib-02215154) · 0.22.15+154 · Emenda ao ADR 104 aprovada para `com.android.vending` oficial (desligada por padrão); Self-Check validado visualmente em lab (`selfcheck-top-0.22.15.png`, `selfcheck-bottom-0.22.15.png`: Spoofing, GmsCore, Companion e Battery optimizations marcados; `GsfProxy` v1-only e runtime perms desmarcados). IPC Binder real `com.uptodown` → `background-session com.google.android.gms` (`_ANH`/`_ANB`, `activity-6a60702551adaa8c4c853f4aa0f8a89d`), resolução `<uses-library>` para vizinhos, encerramento imediato sob `Warning` no QGK e `stderr` desacoplado em vizinho detached. Uptodown confirmado no `HOME` pessoal (`activity-f803e0f3a9059216a4f84743a3525369`, 73 quadros, zero prompts). Pendentes: `CrossProfileApps` (NPE capturada no Self-Check), `ResourcesManager: failed to add asset path` para `gms` remoto, `GsfProxy` v1-only, F-Droid e `REPLY_LIMIT` do ES File Explorer.

24/12/2026 · [AET-187](../../tasks/187-ecossistema-google.md#contratos-android-15-otimização-de-bateria-e-companion-02214153) · 0.22.14+153 · `permissionmgr code=3`, `IActivityManager 228/258`, `REQUEST_IGNORE_BATTERY_OPTIMIZATIONS` (CLI + Settings + `deviceidle 16/17`), admissão restrita do microG Companion oficial (`com.android.vending`). Lab `HOME` (`activity-2ad16cbe9f5012d92e2f32e4c6d44757`, `activity-2461759bffb5e34507f921850b38a5fb`) sem `unknown`/`unanswered`/`NameNotFoundException`. Clique visual em Self-Check, emenda ao ADR 104 para `com.android.vending` e visibilidade cruzada ao vivo pendentes.

24/12/2026 · [AET-187](../../tasks/187-ecossistema-google.md#navegação-no-processo-da-interface) · 151 caiu no clique em preferência. 152 validou processo privado em fixture. Self-Check real pendente.

24/12/2026 · [AET-187](../../tasks/187-ecossistema-google.md#exclusão-por-inode-do-wal) · QuickCore, 150 confirmou a recusa no escritor. 151 validou índices privados distintos simultâneos e exclusão no mesmo inode em fixture local. microG Settings abriu em sessão efêmera com 19 quadros e uma admissão WAL por processo. Self-Check e serviços pendentes.

24/12/2026 · [AET-187](../../tasks/187-ecossistema-google.md#sqlite-wal-entre-processos-do-mesmo-aplicativo) · QuickCore 149, microG 252432038. SQLite 5386 em exposure.db-shm. Build 150 reproduz EBADF em duas tabelas do mesmo UID com bancos distintos. Confirmação no APK pendente.

[AET-187](../../tasks/187-ecossistema-google.md#provedor-do-mesmo-apk-em-outro-processo) · 24/12/2026, QuickCore. Arena Binder com 62 páginas e 32 identificadores testada em Rust. Provedor do mesmo APK em processo auxiliar validado em fixture de autoridade. Execução da tela do microG no build 149 pendente.

[AET-172](../../tasks/172-navegacao-local.md) · 23/12/2026, QuickCore. O tamanho da janela do Mac chega à Activity como `Configuration`, com recriação ou `onConfigurationChanged` pelas regras do r1. Demonstrado no Fossify Gallery com entrada roteirizada. Limites: um display e uma Activity visível por vez.

[AET-045](../../tasks/045-expansao-apks-proprios.md) e [AET-188](../../tasks/188-armazenamento-compartilhado.md) · 23/12/2026, QuickCore. Armazenamento compartilhado pelo mesmo APK nos dois sistemas: 54 linhas iguais ao Android 15 e 5 diferentes com o acesso a todos os arquivos, 42 e 17 sem ele. Limites: provedor de mídia parcial ([AET-193](../../tasks/193-provedor-de-midia.md)), sem link simbólico nos dados do app e sem socket local.

[AET-201](../../tasks/201-contas-locais.md) · 27/12/2026, QuickCore, `0.23.45+203`. `AccountManager` com autenticador instalado: 105 de 105 respostas iguais ao Android 15 em dois APKs próprios. A pergunta de consentimento só foi vista em teste. A de escolher conta, em `0.23.46+204`, também espera prova com janela. Adicionar conta, em `0.23.47+205`, abre a tela de login de outro app e devolve a conta. Dez de 91 respostas dessa prova esperam a tela desbloqueada. [Evidências](../../tasks/evidencias/201/README.md)

[AET-172](../../tasks/172-navegacao-local.md) e [AET-185](../../tasks/185-notificacoes-macos.md) · 23/12/2026, QuickCore. `finishAndRemoveTask` conforme o r1, demonstrado no Markor. Notificação de serviço em primeiro plano, `canUseFullScreenIntent` e `publicVersion`, demonstrados no Fossify Clock e no Calendar com o launcher imitado pelo roteiro. O aviso na Central de Notificações do Mac desses apps ainda não foi visto. Sem suporte: som, impressão, WebView e contatos do sistema.

[AET-190](../../tasks/190-servicos-pedidos-por-apps.md), [AET-191](../../tasks/191-informacoes-do-proprio-pacote.md) e [AET-192](../../tasks/192-reabrir-telas-da-tarefa.md) · 22/12/2026, QuickCore. Comparados com o Android 15 pelo mesmo APK: 93 de 142 serviços e 88 de 113 chamadas de sistema iguais, e 22 de 24 consultas do app ao próprio pacote. `onNewIntent`, `CLEAR_TOP`, `SINGLE_TOP`, `CLEAR_TASK` e `PendingIntent` de Activity com callbacks iguais aos do Android em 17 casos com janela. Só em teste local: `singleInstance` na tarefa única e authority de provedor em recurso. Recusados: `REORDER_TO_FRONT` com a tela no meio da pilha, `MULTIPLE_TASK`, `NEW_DOCUMENT` e instalação com `android:autoVerify`.

[AET-172](../../tasks/172-navegacao-local.md#sétima-parte--build-118) · Build 118, QuickCore. Documento aberto só para escrita por `openOutputStream(uri)`, provado em Unitto, Calendar, Fossify Clock e Clock You. `resolveContentProvider` para provedores do próprio app, em teste contra o APK da Calculator. `enqueueNotification` com PendingIntent e ações aceita e entregue ao launcher, sem banner visto no Mac ([AET-185](../../tasks/185-notificacoes-macos.md)). GLES 1.1 visto no gráfico do Calculator++. Comparação com o Android de referência não executada. Sem promoção de compatibilidade.

[AET-172](../../tasks/172-navegacao-local.md#sexta-parte--build-117) · Build 117, QuickCore. GLES 1.1 e registros nativos das classes Java de EGL e GLES, com configurações sem alfa, provados no driver contra o provedor real e ainda não vistos em aplicativo. Converter NOW e McSweepy nos percursos da coorte. Notificação com PendingIntent ainda é recusada pelo Binder ([AET-185](../../tasks/185-notificacoes-macos.md)). Sem promoção de compatibilidade.

[AET-062](../../tasks/062-admissao-apks-terceiros.md) · Execução de APK de terceiros · QuickCore · por perfil. Exige APK único, assinatura v2 ou v3 com um signatário, `targetSdk` 28 ou maior, um só processo e, se houver código nativo, `arm64-v8a`, conferidos em cada abertura ([perfil completo](../../tasks/062-admissao-apks-terceiros.md#perfil-admitido)). Processo confinado pelo sandbox do macOS, sem acesso a arquivos do usuário, a outros apps ou à criação de processos, e com teto de memória. Chamadas fora do contrato podem encerrar o app. Sem teto de CPU ou disco. Abrir não equivale a compatibilidade: a situação de cada app fica na própria linha.

[AET-172](../../tasks/172-navegacao-local.md#quinta-parte--build-116) · Build 116, QuickCore. `ILocaleManager` 1, 2, 3 e 5 para o próprio pacote, com um idioma guardado. `setComponentEnabledSetting` e `getComponentEnabledSetting` do próprio pacote, persistidos. Mudança de componente que encerra o app e `setOverrideLocaleConfig` recusadas. Quatro aplicativos com [bateria completa](../../tasks/154-catalogo-de-compatibilidade.md#selos-no-quickcore).

[AET-172](../../tasks/172-navegacao-local.md#quarta-parte--build-115) · Build 115, QuickCore. `Activity.recreate()` da tela do topo e da coberta, `finish()` seguido de `startActivity()`, overlay da paleta dinâmica, `appwidget` sem launcher, provedor ausente e tipo de URI desconhecido. Demonstrado em OpenCalculator, Calculator++ e Unitto com entrada roteirizada. Os valores da paleta vêm do Android de referência. O restante não foi comparado com ele.

[AET-172](../../tasks/172-navegacao-local.md#lote-8--tamanho-da-janela-e-bateria-do-notes--build-112) · Build 112, QuickCore. O tamanho da janela do Mac vale para toda Activity da pilha, aplicado quando não há diálogo aberto. Relayout de Activity coberta com tamanho novo e retorno no tamanho que ela tinha. Diálogo que muda de tamanho com o conteúdo. Demonstrado em Notes com entrada roteirizada. Redimensionamento do Counter conferido em SystemServer, Híbrido e QuickCore.

[AET-172](../../tasks/172-navegacao-local.md#lote-9--apps-que-não-abriam-e-baterias-seguintes--build-113) · Build 113, QuickCore. Serviços do próprio app iniciados e vinculados no mesmo processo, `registerReceiver` e `sendBroadcast` internos, `queryIntentServices` e `resolveService` do próprio pacote, `KEYCODE_BACK` por Esc, `ConnectivityManager` sem rede com registro de callbacks e `media.audio_flinger`, `media.audio_policy` e `media.player` sem saída. Recusados: serviço em outro processo, instância isolada e broadcast ordenado ou fixo. Não comparado com o Android de referência.

[AET-172](../../tasks/172-navegacao-local.md#abrir-um-arquivo-num-programa-do-mac--23122026) · 23/12/2026, QuickCore. `ACTION_VIEW` de arquivo do próprio app abre uma cópia somente leitura no Mac: imagem, áudio, vídeo, PDF e texto simples. HTML, SVG, scripts e executáveis recusados. `IMediaCodecList` responde vazia, então player nenhum decodifica antes do M08, e o app não cai. Demonstrado no Gallery e no File Manager em sessão roteirizada. Falta o clique real.

[AET-172](../../tasks/172-navegacao-local.md#resultado-do-lote-7--build-111) · Build 111, QuickCore. `ACTION_SEND` de texto, `OPEN_DOCUMENT`, `GET_CONTENT` e `CREATE_DOCUMENT` pelos painéis do Mac, provedor `aether.documents`, `uri_grants` persistido, `shortcut` sem launcher, diálogos empilhados e bitmap em ashmem criado pelo app. Demonstrado em Notes, Markor e Calculator++ com respostas roteirizadas. Compartilhar arquivo e árvore de documentos não são atendidos.

[AET-172](../../tasks/172-navegacao-local.md#resultado-do-lote-6--build-110) · Build 110, QuickCore. Subjanelas sem foco (tipos 1000, 1002 e 1005), área de transferência de texto por sessão, acentos por tecla morta do `Virtual.kcm`, repetição de tecla e `ACTION_SCROLL`. Demonstrado no Notes 13. Arrastar um marcador de texto ainda derruba o app.

[AET-172](../../tasks/172-navegacao-local.md#resultado-do-lote-5--build-109) · Build 109, QuickCore. `alarm` sem disparo, `power`, `deviceidle` e `thermalservice`, identidade de PendingIntent sem envio, pedido de permissão respondido sem conceder, fuso do Mac, observação das tabelas `system` e `secure` e tecla física em campo de texto. Nenhum processo filho. Gallery, Calendar, Clock You e File Manager abrem. Fluxos não percorridos, sem promoção de compatibilidade.

[AET-172](../../tasks/172-navegacao-local.md#resultado-do-lote-4--build-108) · Build 108. Resultado entre Activities, abertura sem `finish()` antes do primeiro quadro, `appops`, `jobscheduler` sem execução de jobs, canais de notificação da sessão e nice da própria thread. Calculator++, Markor e Unitto abrem. Fluxos não percorridos, sem promoção de compatibilidade.

[AET-172](../../tasks/172-navegacao-local.md#resultado-do-lote-3--build-107) · Build 107. Troca de idioma do aplicativo com relançamento da Activity, diálogos que chegam antes da base, metadados tipados, ServiceInfo próprio e leitura inicial das tabelas system e secure. Currencies e Unit Converter Ultimate abrem. Fluxos não percorridos, sem promoção de compatibilidade.

[AET-172](../../tasks/172-navegacao-local.md#resultado-de-21122026) · Sobre o build 106. Providers privados múltiplos e bibliotecas Java opcionais ausentes no vínculo do QuickCore. Sete APKs passaram a executar código próprio e param em contratos nomeados. Sem promoção de compatibilidade.

[AET-077](../../tasks/077-tipos-e-instalador-macos.md) · Build 106. Calculator e Notes em revisão simultânea. APK inválido e troca após análise recusados. Abertura padrão pelo macOS verificada.

Build 104 · QuickCore abriu Notes 13 fora do catálogo. Uma sessão apresentou 34 quadros e encerrou normalmente. Outras perderam a conexão no encerramento. Abertura demonstrada, estabilidade pendente. Fechamento com a janela coberta [corrigido](../../tasks/172-navegacao-local.md#fechamento-com-a-janela-coberta--plano-de-21122026), 3/3 em sessão real. [AET-062](../../tasks/062-admissao-apks-terceiros.md) · [Aether Crash](../../tasks/079-launcher-macos.md) verificado com pilha sintética.

[AET-062 · Notes 13](../../tasks/062-admissao-apks-terceiros.md) · identidade e vínculo inicial singleTask conferidos no volume parado em 21/12. Reuso, entrada no worker e apresentação pendentes.

[Build 103 · Notes 13](../../tasks/076-execucao-instalada.md) · Listagem com vizinha incompleta, diagnóstico de recibo inválido e recusa pré-execução nos três regimes. Sem promoção de compatibilidade.

[Build 102 · instalação gerenciada](../../tasks/076-execucao-instalada.md) · Counter abriu duas vezes pelo caminho da pasta em QuickCore. Notes 13 instalado sem admissão, recusado antes do vínculo em três regimes. [Dock](../../tasks/079-launcher-macos.md) · teste AppKit de restauração e encerramento do Counter com outra sessão ativa. Resta a confirmação visual com cálculo real.

[AET-062 · build 101](../../tasks/evidencias/062/cli-isolada-e-launcher.md) · macOS ARM64, cinco instalações locais e cinco launchers assinados com ícones. QuickCore Calculator recuperou a preparação após a reposição do perfil, reabriu no mesmo volume e fechou pelo apresentador. Sem aceite de outros regimes, associação de arquivos ou execução geral.

[AET-169 · Counter Q](../../tasks/evidencias/169/matriz-validacao-d.md#implementação-c-e-coleta-dirigida-do-counter-2112) · QuickCore, build 95 debug, APK próprio, 1080×2400. 40/40 cliques com pares DOWN/UP, sequência fixa, conteúdo de 0 a 40, recibos Metal, dono e retirada verificados. Comparação Android, demais regimes e desempenho ainda pendentes.

[AET-169 · G10.3ak/G12.4bm](../../tasks/evidencias/169/vinculo-g12.md) · QuickCore, Calculator 1.4.0 build93. Cinco controles dirigidos passaram, incluindo resize 1080×1640, menu, conversor, Settings e About, recibos, retorno do cálculo e vida da sessão sem fatal. [QoS da própria thread](../../tasks/evidencias/169/prioridade-thread.md) com recorte nice 0/−2, negativa AET-030 e prova antes/depois do benchmark em build92. Validação diferencial e aceitação dos regimes pendentes.

[AET-169 · G11.5–6](../../tasks/evidencias/169/hibrido-g11.md) · Perfis gerenciados SDR, sem HAL térmica. Declaração da capacidade de conversão e métodos nativos de propriedades com autorização Java preservada. ABI e donos conferidos localmente, prontidão, negativa por UID e retorno autorizado em D.

[AET-169 · G10.3ab–ad](../../tasks/evidencias/169/operacoes-g10.md) · QuickCore. Observadores do snapshot público de Settings e consulta sem rastreador de IME no build 75. Após o build, dispositivo virtual da sessão em input 3 e 2. Controles locais de ABI, autorização e ciclo de vida. Pendentes comparação Binder, menu e teclado nos três regimes.

[AET-169 · G6.7z](../../tasks/evidencias/169/pacotes-g6.md) · A CLI por caminho de APK admitido agora cria e retira um volume exclusivo no QuickCore, usa installd separado e reentra na abertura instalada sem SystemServer.

[AET-169 · G6.7y](../../tasks/evidencias/169/pacotes-g6.md) · A prova local preparou o layout, publicou base.apk pelos nomes aleatórios, validou o código e criou os dados de Fossify na mesma árvore privada antes da publicação de identity.

[AET-169 · G6.7x](../../tasks/evidencias/169/pacotes-g6.md) · Os dois pares de registros iniciais compartilham uma única geração verificada antes de publicar identity por criação exclusiva.

[AET-169 · G6.7w](../../tasks/evidencias/169/pacotes-g6.md) · O processo de instalação recebe apenas descritores distintos de dados, política e pedido, sem nome de caminho ou canal de aplicativo.

[AET-169 · G6.7v](../../tasks/evidencias/169/pacotes-g6.md) · As 13 solicitações de dados geraram 26 diretórios principais CE e DE com inodes reais em área privada do teste.

[AET-169 · G6.7u](../../tasks/evidencias/169/pacotes-g6.md) · A instalação em memória gerou packages.xml (91.345 bytes), packages.list (2.007 bytes idênticos à captura) e package-restrictions.xml (1.375 bytes antes do primeiro uso).

[AET-169 · G6.7t](../../tasks/evidencias/169/pacotes-g6.md) · A leitura dos 13 APKs para a instalação verifica a revisão do produto, o descritor antes e depois, o tamanho e o digest dos bytes que entram no analisador.

[AET-169 · G6.7s](../../tasks/evidencias/169/pacotes-g6.md) · O gerador em memória reproduziu os 91.345 bytes de packages.xml da captura Fossify, com 14 APKs, dois usuários compartilhados e 19 domínios.

[AET-169 · G6.7r](../../tasks/evidencias/169/pacotes-g6.md) · O controle de primeiro uso exige WouldBlock com o proprietário vivo, InvalidData para identidade errada e PermissionDenied para estado divergente ou repetido.

[AET-169 · G6.7q](../../tasks/evidencias/169/pacotes-g6.md) · Os 13 APKs da imagem produziram caminhos, flags, ABI, versão, SDK alvo e IDs iguais às entradas tipadas de G6.7h.

[AET-169 · G6.7p](../../tasks/evidencias/169/pacotes-g6.md) · O cabeçalho ABX das versões interna e primary_physical coincide nos 426 bytes da instalação preservada.

[AET-169 · G6.7o](../../tasks/evidencias/169/pacotes-g6.md) · O inventário deriva os 14 IDs sem ler ut ou userId para decidir a ordem, mantendo a igualdade das tabelas de permissões e assinaturas.

[AET-169 · G6.7n](../../tasks/evidencias/169/pacotes-g6.md) · A autoridade filtra declarações e pedidos condicionados a flags desconhecidas no perfil hospedado e o escritor reproduz 993 definições em 72.823 bytes ABX com nomes reindexados.

[AET-169 · G6.7m](../../tasks/evidencias/169/pacotes-g6.md) · O escritor reproduz os 11.158 bytes das seções sigs e proper-signing-keyset dos 14 pacotes e keyset-settings depois de reindexar os nomes ABX.

[AET-169 · G6.7l](../../tasks/evidencias/169/pacotes-g6.md) · O escritor recupera os dados públicos de um signatário somente para os bytes exatos de um APK admitido, conferindo também o resumo do certificado.

[AET-169 · G6.7k](../../tasks/evidencias/169/pacotes-g6.md) · O registro ABX da instalação comum preserva as flags de varredura antes de aplicar o estado do usuário, inclusive Direct Boot parcial em componentes concretos.

[AET-169 · G6.7j](../../tasks/evidencias/169/pacotes-g6.md) · O QuickCore confere os inodes CE e DE lidos nas restrições seladas contra os dois diretórios que já valida antes de solicitar OPN1.

[Counter · build 72](../../tasks/evidencias/169/janelas-g12.md) · áudio 182 e 51 observados após busca. Retorno ao retrato com recibo. O perfil de software omitiu a animação de ripple. Sem leitura do valor ou aceite.

[AET-169 · G6.7i](../../tasks/evidencias/169/pacotes-g6.md) · O modelo local reconstruiu os 1.356 bytes das restrições de usuário preservadas após o primeiro uso da Fossify em G10.

[AET-169 · G12.5z](../../tasks/evidencias/169/janelas-g12.md) · O compositor distingue no prefixo da transação a alteração de uma camada da retirada de uma referência ao cache.

[AET-169 · G12.5y](../../tasks/evidencias/169/janelas-g12.md) · A sessão distingue o PID zero das notificações Binder do PID real das chamadas síncronas e verifica o UID, contexto visual do remetente e validade do display.

[AET-169 · G12.5x](../../tasks/evidencias/169/janelas-g12.md) · No Counter, o clique chega a View.performClick e encontra IAudioService nulo antes de chamar o listener.

[AET-169 · G12.5w](../../tasks/evidencias/169/janelas-g12.md) · O emissor interativo envia a extensão no bit 61 para todos os tamanhos e mantém o número Android nos 32 bits baixos.

[AET-169 · G12.5v](../../tasks/evidencias/169/janelas-g12.md) · No modelo local, os pedidos síncronos e assíncronos atualizam a região de entrada da mesma superfície sem reduzir o display lógico ou reenviar o foco.

[AET-169 · G12.5u](../../tasks/evidencias/169/janelas-g12.md) · O painel de entrada compara o recorte de tela inteira com a geometria vinculada ao latch.

[AET-169 · G11.1](../../tasks/evidencias/169/hibrido-g11.md) · Hybrid e SystemServer compartilham a política de produto nas onze linhas B2 revistas.

[AET-169 · G3.1](../../tasks/evidencias/169/transporte-g3.md) · O transporte devolve INVALID_OPERATION (-38 em STATUS_CODE) ao pedido síncrono reentrante e segue aguardando a resposta original.

[AET-169 · G12.4ag](../../tasks/evidencias/169/vinculo-g12.md) · A autoridade admite uma transição explícita antes do primeiro desenho e exige finishActivity da origem antes de activityPaused.

[AET-169 · G12.4af](../../tasks/evidencias/169/vinculo-g12.md) · O dono da janela aceita dois handles traduzidos do publicador original e exige o token vigente, PID, UID e contexto de sistema.

[AET-169 · G12.4ae](../../tasks/evidencias/169/vinculo-g12.md) · IPM11 projeta uma Activity direta com nome e exported=false sem filhos no pacote do UID chamador.

[AET-169 · G12.2ag](../../tasks/evidencias/169/vinculo-g12.md) · A autoridade visual oferece mount no cache do processo, condicionado ao vínculo e à concessão CE viva.

[AET-169 · G6.5d](../../tasks/evidencias/169/pacotes-g6.md) · IPM 35 responde com ParceledListSlice vazia somente quando o inventário exclui candidatos para a ação simples no usuário 0.

[AET-169 · G6.5c](../../tasks/evidencias/169/pacotes-g6.md) · IPM 14 retorna ausência tipada para uma classe ausente do inventário completo do pacote próprio no usuário 0.

[AET-169 · G12.2af](../../tasks/evidencias/169/vinculo-g12.md) · O QuickCore envia o provedor privado único ao processo selecionado e exige AMS 31 antes de finishAttachApplication nesse perfil.

[AET-169 · G6.5b](../../tasks/evidencias/169/pacotes-g6.md) · IPackageManager 15 responde pelo provedor privado único do próprio processo com metadados de texto sob demanda.

[AET-169 · G6.5a](../../tasks/evidencias/169/pacotes-g6.md) · A autoridade de pacotes atende IPackageManager 11 para o launcher próprio e o destino declarado do alias no usuário 0.

[AET-170 e AET-169 G12.4ac](../../tasks/evidencias/170/geometria.md) · A mesma geometria após a correção de compatibilidade ainda exige comparação dos pixels e do redimensionamento.

[AET-169 · G6.7h](../../tasks/evidencias/169/pacotes-g6.md) · O modelo Rust reproduziu byte a byte os 14 registros de packages.list preservados da Fossify.

[AET-169 G6.6a](../../tasks/evidencias/169/pacotes-g6.md) · user 77 do próprio processo condicionado a CE viva. Sem aceite da Fossify. A sessão Hybrid com exceção na thread de QueuedWork também não é positiva.

[AET-043 e AET-169](../../tasks/evidencias/043/cli.md) · CLI --bench nos três regimes, build 67. Validação do caminho até o Metal pendente.

[AET-169 · G12.2ad](../../tasks/evidencias/169/vinculo-g12.md) · O provedor atende o prefixo público e filtra overrides pelo namespace do app autorizado.

[AET-169 · G6.7g](../../tasks/evidencias/169/pacotes-g6.md) · A consulta para packages.list só declara grupos vazios quando o perfil não contém origem global ou por permissão.

[AET-169 · G6.7f](../../tasks/evidencias/169/pacotes-g6.md) · A sessão direta só prepara uma transição quando a instalação está parada e a confirma antes do sinal RUN_ACTIVITY.

[AET-169 · G6.7e](../../tasks/evidencias/169/pacotes-g6.md) · O armazém troca os dois nomes de um par existente na mesma geração e preserva a leitura do objeto já aberto.

[AET-169 · G6.7d](../../tasks/evidencias/169/pacotes-g6.md) · A transformação em memória retira stopped e nl do pacote selecionado e mantém intactos os demais valores tipados.

[AET-169 · build 66](../../tasks/evidencias/169/regimes.md#build-66) · Counter e Fossify Math falharam antes de servicemanager.ready no build 65. Corrigida a publicação de /data/system e verificados produtor e leitor locais. Execução real pendente.

[AET-169 · G6.7c](../../tasks/evidencias/169/pacotes-g6.md) · A linha do aplicativo comum em packages.list deriva de ApplicationInfo do usuário 0 e recebe a origem e os grupos suplementares em ordem.

[AET-169 · G12.4ab](../../tasks/evidencias/169/vinculo-g12.md) · Os dois XML de fontes têm cobertura dos 204 arquivos ativos. Renderização ainda sem comparação.

[AET-169 · G12.5t](../../tasks/evidencias/169/janelas-g12.md) · A janela com foco pode mudar o modo de toque no display admitido e a próxima janela herda o estado.

[AET-169 · build 65](../../tasks/evidencias/169/regimes.md#build-65) · Composição direta com display, pacotes, fachadas e contagem Binder opcional. Evidência local, sem equivalência funcional demonstrada.

[AET-169 · G12.2ab](../../tasks/evidencias/169/vinculo-g12.md) · O domínio visual grava oferta, consulta e primeiro uso em authority.stderr somente com -l completo.

[AET-169 · G12.2aa](../../tasks/evidencias/169/vinculo-g12.md) · Os codecs de configuração, Intent, transações, PackageInfo e seus tipos aninhados agora compilam seus leitores exclusivos de comparação apenas nos testes.

[AET-169 · G12.2z](../../tasks/evidencias/169/vinculo-g12.md) · A sessão oferece as cinco fachadas do G10.1 conforme Settings, associadas ao mesmo PID e UID do display.

[AET-169 · G12.2y](../../tasks/evidencias/169/vinculo-g12.md) · A consulta ao inventário depende dos pins compilados e não inicia processo nem reabre APK.

[AET-169 · G12.2x](../../tasks/evidencias/169/vinculo-g12.md) · A autoridade recebe o manifesto e o estado da instalação sob lease e oferece o nó local package ao mesmo PID e UID do display.

[AET-169 · G12.2w](../../tasks/evidencias/169/vinculo-g12.md) · A sessão oferece display pela autoridade visual com o PID e UID do cliente e a geometria da reserva viva.

[AET-169 · build 64](../../tasks/evidencias/169/regimes.md#build-64) · O comando experimental QuickCore aciona a sessão direta para instalação admitida. Apenas controles locais, sem lançamento Android. APK avulso depende de G6.7.

[AET-169 · G9.8f](../../tasks/evidencias/169/encerramento-g9.md) · O supervisor associa o PID ao recibo inicial, encaminha apresentação e resize pelo canal privado do worker e pede finish após o último quadro.

[AET-169 · G12.5s](../../tasks/evidencias/169/janelas-g12.md) · A cena com WindowManager local entrega eventos diretamente à única conexão exibida após o primeiro recibo, foco e conferência de superfície, recorte, PID, UID e pacote.

[AET-169 · G12.5r](../../tasks/evidencias/169/janelas-g12.md) · O compositor converte os eixos Q16 pela largura e altura do display admitido antes de verificar o recorte autorizado.

[AET-169 · G12.5q](../../tasks/evidencias/169/janelas-g12.md) · A espera Binder do compositor observa o canal da janela exibida e o prazo do evento mais antigo junto do display e da apresentação.

[AET-169 · G12.5p](../../tasks/evidencias/169/janelas-g12.md) · O primeiro finishDrawing entrega o evento de foco pelo canal da janela local elegível antes de autorizar sua entrada.

[AET-169 · G12.2u](../../tasks/evidencias/169/vinculo-g12.md) · A sessão direta prepara o snapshot privado, APEX verificados, identidade de boot, propriedades de build, inventário de montagem e somente a declaração VINTF do produtor gráfico.

[AET-169 · G12.2t](../../tasks/evidencias/169/vinculo-g12.md) · A reserva vincula display, preview opcional, domínio privado e ciclo da atividade à mesma abertura.

[AET-169 · G12.2s](../../tasks/evidencias/169/vinculo-g12.md) · A abertura direta inicia o alocador do produtor visual depois da inspeção de armazenamento e exige confirmação privada após registro VINTF.

[AET-169 · G12.2r](../../tasks/evidencias/169/vinculo-g12.md) · A operação recebe os canais da própria reserva após publicação autorizada do registro e confirmação de que o filho continua vivo.

[AET-169 · G12.2q](../../tasks/evidencias/169/vinculo-g12.md) · A reserva ativa determina a identidade de atividade e app nos seis canais privados, com notificação e propriedades exclusivas do servicemanager.

[AET-169 · G12.2p](../../tasks/evidencias/169/vinculo-g12.md) · A publicação autorizada de servicemanager.ready acorda os consumidores da sessão uma vez.

[AET-169 · G12.2o](../../tasks/evidencias/169/vinculo-g12.md) · A abertura reservada aciona installd para confirmar o layout e só então prepara vold.

[AET-169 · G12.2n](../../tasks/evidencias/169/vinculo-g12.md) · O encerramento do canal de CE ou qualquer byte extra rejeita a espera da atividade mesmo com sinal simultâneo do broker ou do display.

[AET-169 · G12.2m](../../tasks/evidencias/169/vinculo-g12.md) · A mesma conexão que mantém o listener de IVold publica os nomes da atividade após a preparação e permanece até a confirmação da drenagem.

[AET-169 · G12.2l](../../tasks/evidencias/169/vinculo-g12.md) · A preparação de CE usa o mesmo endpoint antes da publicação e exige quatro respostas vazias de sucesso e sinal privado único.

[AET-169 · G12.2k](../../tasks/evidencias/169/vinculo-g12.md) · O broker valida os quatro pedidos de IVold para CE interno pelo nó primário antes da política Binder.

[AET-169 · G12.2j](../../tasks/evidencias/169/vinculo-g12.md) · A reserva possui o canal de installd e recusa a segunda emissão.

[AET-169 · G12.2i](../../tasks/evidencias/169/vinculo-g12.md) · A abertura instalada usa OPN1 após ICE1 e um pedido O no canal privado, separado do APP1 de criação.

[AET-169 · G12.2h](../../tasks/evidencias/169/vinculo-g12.md) · O installd pode verificar as duas raízes existentes por descritor sem chamar createAppData.

[AET-169 · G12.2g](../../tasks/evidencias/169/vinculo-g12.md) · O processo visual direto aplica o confinamento e aguarda um byte no pipe privado antes de carregar a imagem, o linker ou o convidado.

[AET-169 · G9.8e](../../tasks/evidencias/169/encerramento-g9.md) · A saída do único cliente visual do domínio hospedado revoga o display mesmo antes do primeiro pedido Binder.

[AET-169 · G9.8d](../../tasks/evidencias/169/encerramento-g9.md) · A abertura direta entrega processo, app e atividade juntos e só admite saída ordenada com a confirmação da mesma geração.

[AET-169 · G12.5o](../../tasks/evidencias/169/janelas-g12.md) · O plano direto cria o display com a mesma configuração lógica que gerou o vínculo e consome a abertura ao reservar a janela.

[AET-169 · G12.5n](../../tasks/evidencias/169/janelas-g12.md) · A composição reserva o display por aplicativo e só entrega a projeção do processo após a admissão, sem bloquear o compositor.

[AET-169 · G12.2f](../../tasks/evidencias/169/vinculo-g12.md) · O plano instalado mantém código, autoridade de atividade e reserva de volume juntos até o início do worker.

[AET-169 · G12.2e](../../tasks/evidencias/169/vinculo-g12.md) · A mesma verificação de identidade protege a preparação instalada, a fronteira anterior ao spawn e a construção da autoridade com PID real.

[AET-169 · G12.2d](../../tasks/evidencias/169/vinculo-g12.md) · O APK fixado permanece aberto até o plano e a admissão direta exige o testemunho privado de installd além das identidades e rótulos de CE e DE.

[G12.4aa](../../tasks/evidencias/169/regimes.md#build-63) · Alias com destino privado projetado para Calculadora. Counter direto preservado. Entrega e comparação em D.

[G12.4z](../../tasks/evidencias/169/regimes.md#build-62) · Plano de Counter preparado, alias de Calculadora recusado. Ambos sem processo ou entrega.

[AET-169 · G12.4y](../../tasks/evidencias/169/vinculo-g12.md) · A projeção da origem Shell reutiliza o registro do pacote e a tabela de restrições já lidos do volume, sem nova consulta Binder ou leitura do disco.

[AET-169 · G12.4x](../../tasks/evidencias/169/vinculo-g12.md) · O launcher consulta ro.config.low_ram e só usa debug.force_low_ram se a primeira não resolver positivamente e ro.debuggable valer 1.

[AET-169 · G12.4w](../../tasks/evidencias/169/vinculo-g12.md) · A sessão visual constrói a configuração do vínculo e do lançamento a partir do perfil e das tabelas, sem receber uma Configuration integral.

[AET-169 · G12.4v](../../tasks/evidencias/169/vinculo-g12.md) · A configuração visual usa system_locales do usuário e debug.force_rtl da autoridade Global sem expor essas chaves no bundle.

[AET-169 · G12.4u](../../tasks/evidencias/169/vinculo-g12.md) · O modelo recompõe os campos de entrada, cor e modo da interface da captura G9 com o perfil visual sem periféricos físicos, HDR ou gama ampla.

[AET-169 · G12.4t](../../tasks/evidencias/169/vinculo-g12.md) · A projeção de compatibilidade do aplicativo instalado lê a densidade estável da origem do snapshot do app e mantém a densidade lógica independente.

[AET-169 · G12.4s](../../tasks/evidencias/169/vinculo-g12.md) · O display lógico e os limites de entrada do adaptador partem de um perfil comum de largura, altura e densidade do Core.

[AET-169 · G12.2c](../../tasks/evidencias/169/vinculo-g12.md) · O perfil visual hospedado usa SessionProduct::Visual sem canal ActivityLaunch quando aplicativo, autoridade e projeção ativa do display correspondem.

[AET-169 · G12.2b](../../tasks/evidencias/169/vinculo-g12.md) · O plano visual leva o mesmo dono de permissões do vínculo até o atendimento, com conferência de UID e pacote.

[AET-169 · G12.2a](../../tasks/evidencias/169/vinculo-g12.md) · A operação 257 de activity consulta diretamente a autoridade de permissões G7 da sessão, usando o UID autenticado pelo transporte como chamador e o UID do pedido como alvo.

[AET-169 · G12.3c](../../tasks/evidencias/169/settings-g12.md) · A preparação da sessão visual instalada reúne a projeção do vínculo, a autoridade da tabela Global e os metadados do provedor fixado na imagem antes de compor a atividade.

[AET-169 · G12.3b](../../tasks/evidencias/169/settings-g12.md) · O nó anônimo de Settings só atende o processo ligado após a emissão autorizada do holder na operação 30 da autoridade de atividades.

[AET-169 · G12.4r](../../tasks/evidencias/169/vinculo-g12.md) · O perfil de vínculo obtém escala e peso de fonte das mesmas tabelas da sessão que produzem o Bundle, sem adicionar essas chaves ao Bundle.

[AET-169 · G10.3f](../../tasks/evidencias/169/operacoes-g10.md) · O vínculo e o lançamento recebem a mesma projeção do gênero gramatical do aplicativo, sem herdar diretamente o valor privado do usuário.

[AET-169 · G10.3e](../../tasks/evidencias/169/operacoes-g10.md) · A projeção de janela autorizada usa a escala da autoridade de configurações da sessão somente quando as animações estão habilitadas.

[AET-169 · G12.4q](../../tasks/evidencias/169/vinculo-g12.md) · O plano de vínculo e lançamento usa o mesmo display e perfil e consome uma única preparação do processo vivo, conferindo aplicação e sequência antes de criar o filho.

[AET-169 · G12.4p](../../tasks/evidencias/169/vinculo-g12.md) · O comando do worker visual recebe os canais após conferir o caminho do APK e montar o perfil de confinamento.

[AET-169 · G12.4o](../../tasks/evidencias/169/vinculo-g12.md) · O plano visual sem atualizações de fontes usa o caminho r1 de fontes pré-instaladas no app e não importa handles ou FD da referência.

[AET-169 · G12.4n](../../tasks/evidencias/169/regimes.md#build-61) · Projeção inicial de 20 entradas em dois volumes instalados. Saída 3 antes do processo nos dois casos. Comparar conteúdo e entrega em D.

[AET-169 · G12.4m](../../tasks/evidencias/169/vinculo-g12.md) · A autoridade usa o UID exato, SDK e indicador testOnly do ApplicationInfo do pacote comum instalado.

[AET-169 · G12.4l](../../tasks/evidencias/169/vinculo-g12.md) · O leitor de configurações aceita a seção opcional namespaceHashes após settings sem importar linhas dessa seção.

[AET-169 · G12.4k](../../tasks/evidencias/169/vinculo-g12.md) · As 18 chaves de DeviceConfig do vínculo consultam apenas o override local correspondente antes do valor base e da conversão.

[AET-169 · G12.5m](../../tasks/evidencias/169/janelas-g12.md) · Apenas o publicador de window aguarda a conclusão dos dois registros do compositor e a confirmação de display ativo.

[AET-169 · G12.5l](../../tasks/evidencias/169/janelas-g12.md) · Start prepara a projeção no display ativo antes de registrar a atividade e o supervisor só a move ao compositor após conferir o par e a política.

[AET-169 · G12.5k](../../tasks/evidencias/169/janelas-g12.md) · A saudação dos dois endpoints locais exige o PID atual e a confirmação do processo pelo kernel do macOS.

[AET-169 · G12.4j](../../tasks/evidencias/169/vinculo-g12.md) · O broker restringe a região de fontes do vínculo hospedado ao mesmo par de autoridade e app admitido usado pela geração.

[AET-169 · G12.1d](../../tasks/evidencias/169/settings-g12.md) · A primeira consulta GET_global capturada do Counter passa por SettingsAuthority e send_reply no broker local e entrega a região de 16 KiB somente leitura.

[AET-169 · G10.3d](../../tasks/evidencias/169/operacoes-g10.md) · O instrumento separa papéis no mesmo PID e atribui window ao nó original do compositor.

[AET-169 · G12.1c](../../tasks/evidencias/169/settings-g12.md) · O broker confere app admitido, GET_global síncrono e nó 9 para a região de geração hospedada.

[AET-169 · G12.1b](../../tasks/evidencias/169/settings-g12.md) · O modelo exporta o provedor de configurações por um nó anônimo entregue ao processo ligado na resposta de activity 30.

[AET-169 · G12.1a](../../tasks/evidencias/169/settings-g12.md) · A autoridade de settings só cria a região de geração no primeiro GET_global autorizado com rastreamento.

[AET-169 · G9.8c](../../tasks/evidencias/169/encerramento-g9.md) · O modelo de encerramento entrega uma confirmação de destruição vinculada ao PID e à sequência de início.

[AET-169 · G9.8b](../../tasks/evidencias/169/encerramento-g9.md) · Um pipe privado por lançamento leva um único pedido de encerramento ao laço Binder existente.

[AET-169 · G9.8a](../../tasks/evidencias/169/encerramento-g9.md) · O modelo distingue activityDestroyed da perda de IApplicationThread, da falha no envio e do fim prematuro do transporte.

[AET-169 · G12.5j](../../tasks/evidencias/169/janelas-g12.md) · A preparação entrega ao compositor apenas a identidade do publicador e do processo, a escala do animador, o fator de compatibilidade e a geometria.

[AET-169 · G12.5i](../../tasks/evidencias/169/janelas-g12.md) · O gerente usa o handle retido do token da atividade para um único aviso Binder oneway após mostrar a janela.

[AET-169 · G12.5h](../../tasks/evidencias/169/janelas-g12.md) · A autoridade pode publicar a referência de janela e retê-la até o envio de bindApplication.

[AET-169 · G12.5g](../../tasks/evidencias/169/janelas-g12.md) · O compositor pode atender a raiz e as sessões de janela com a mesma cena e contador mediante composição explícita.

[AET-169 · G12.5f](../../tasks/evidencias/169/janelas-g12.md) · O processo da janela usa a identidade validada também por attach, a escala de CompatibilityInfo e a configuração do lançamento.

[AET-169 · G12.5e](../../tasks/evidencias/169/janelas-g12.md) · O modelo de domínio admite a resposta de SurfaceFlinger apenas para o app escolhido pela composição e exclui SystemServer nesse caso.

[AET-169 · G12.5d](../../tasks/evidencias/169/janelas-g12.md) · O modelo distingue handle remoto de nó local e verifica o token em add e relayout. Transporte da admissão pendente.

[AET-169 · G12.5c](../../tasks/evidencias/169/janelas-g12.md) · Sessão e cena com contador de nós compartilhado. Primeiro desenho sinalizado no modelo, sem apresentação em sessão.

[AET-169 · G12.5b](../../tasks/evidencias/169/janelas-g12.md) · Testes de liberação de janelas e callback compartilhado. Saldo real do broker pendente.

[AET-169 · G12.5a](../../tasks/evidencias/169/janelas-g12.md#identidade-da-sessão) · Controles locais de UID, PID e entrega oneway na sessão de janelas. Roteamento no compositor pendente.

[AET-169/170 · G12.4i](../../tasks/evidencias/169/vinculo-g12.md#densidade-do-dispositivo) · CompatibilityInfo da captura reproduzido com densidade de dispositivo parametrizada. Propriedades reais e entrega pendentes.

[AET-169 · Build 60](../../tasks/evidencias/169/regimes.md#build-60) · Estado de permissões em memória para o Counter e a Calculadora. Sem persistência, concessão em tempo de execução ou despacho pelo processo.

[AET-169 · G7.3a](../../tasks/evidencias/169/regimes.md#permissões-por-operação) · Projeção em memória sem registro parcial após recusa. Leitura de splits condicionada a pedidos aplicáveis. Sem concessão persistente.

[AET-169 · Build 59](../../tasks/evidencias/169/regimes.md#build-59) · Preparação instalada do Counter e Calculadora, SDK 35 e 36, com relógio de criação em milissegundos. Sem entrega ao processo. Alias da Calculadora pendente.

[AET-169/170 · G12.4g](../../tasks/evidencias/169/vinculo-g12.md#mudanças-de-compatibilidade) · Perfil de release sem overrides. Dez XML autenticados, projeções locais para os alvos 35 e 36. Referência histórica anterior ao XML do ART.

[AET-169 · G12.4f](../../tasks/evidencias/169/vinculo-g12.md#transação-inicial) · Reprodução unitária da conversa G9 com LaunchActivityItem derivado. O vínculo inicial ainda é entrada da captura.

[AET-169 · G12.4e](../../tasks/evidencias/169/vinculo-g12.md#intent-visual) · Intent visual do Counter reproduzido no modelo. Quatro modos de documento no perfil standard e recusas de identidade antes do vínculo. Sem despacho real.

[AET-169 · G12.4d](../../tasks/evidencias/169/vinculo-g12.md#atividade-inicial) · ActivityInfo completo do Counter na captura G9 reproduzido em modelo local com o ApplicationInfo do vínculo. Abertura e perfis de manifesto mais amplos pendentes.

[AET-169 · Build 58](../../tasks/evidencias/169/regimes.md#build-58) · Leitura local da instalação do Counter e das restrições do usuário 0 no perfil padrão. Escrita e efeitos no lançamento pendentes.

[AET-169 · Build 57](../../tasks/evidencias/169/regimes.md#build-57) · Counter instalado no usuário 0. Identidade e APK conferidos localmente. Sem concessão de execução, estado do usuário ou início do processo.

[AET-169 · Build 56](../../tasks/evidencias/169/regimes.md) · CLI experimental no macOS ARM64. Seletores expostos. QuickCore ainda sem criar processo, Hybrid sem nova transferência. Abertura funcional pendente.

[AET-169 · G12.4c](../../tasks/evidencias/169/vinculo-g12.md#geometria-do-display) · Android 15 r1, macOS ARM64. Configurações de tela cheia derivadas em testes locais, sem decoração ou recorte. Sem prova de apresentação.

[AET-169 · G12.4b](../../tasks/evidencias/169/vinculo-g12.md#configurações-iniciais) · Android 15 r1, macOS ARM64. Cópia inicial com 20 entradas no vínculo G9 e controles de sobrescrita. Sem prova de sessão, atualização dinâmica ou suporte numérico geral de Java.

[AET-169 · G12.4a](../../tasks/evidencias/169/vinculo-g12.md) · Android 15 r1, macOS ARM64. Mapa comum do processo admitido e presença de fontes conferidos no modelo. Acesso do processo isolado fora do perfil recusado. Origem dos handles, conteúdo do mapa e transferência em sessão pendentes.

[AET-169 · G12.3](../../tasks/evidencias/169/settings-g12.md) · Android 15 r1, macOS ARM64. ProviderInfo da imagem fixada igual ao modelo capturado na resposta 30. Teste unitário local com timestamp da referência. Integração com o handle, autorização e comparação em sessão pendentes.

[AET-169 · G10.3](../../tasks/evidencias/169/operacoes-g10.md) · Etapa C, Android 15 r1, macOS ARM64. Vínculo local com Build.UNKNOWN desde P ou em app instantâneo. Recusa do legado sem autoridade e de Intent fora do perfil de concessões. Captura e testes unitários, sem prova integrada ou diferencial.

[AET-153 · Decoder Vorbis SDK](../../tasks/evidencias/153/extracao-pacotes.md#fronteira-do-decoder-sdk-mediacodec--planejamento-2112) · Android API35 c2.android.vorbis.decoder software, sete fontes do extrator, 163 pacotes, 129326 frames segundo granules, EOS e flush com hashes iguais. Prefixos comuns FFmpeg/AudioConverter max1 LSB, cinco extensões Android +128 frames frente ao FFmpeg. Sem reprodução, integração Aether pendente.

[AET-153 · Extração Vorbis limitada por FD](../../tasks/evidencias/153/extracao-pacotes.md#próximo-recorte--referência-sdk-por-fd-2112) · Android 15 API35 e leitor comprimido local macOS ARM64. Sete arquivos, 163 pacotes e 14 CSDs conferidos. Referência Android também confirma timestamps/i32 de amostras, 21 seeks, EOF e fontes curtas sem pistas. Integração do serviço e decoder no Aether pendentes.

[AET-169 · UiMode R1/R2](../../tasks/evidencias/169/uimode-g10.md) · Android 15 API 35 de 16 KiB, Instrumentation própria sem janela. Configuração 0x11, modo normal/claro e contraste 0. Mudança de contraste para 0,5 entregou exatamente uma callback ao listener registrado, zero ao removido, repetição silenciosa, restauração e reabertura confirmadas. Cinco Parcels de leitura UiMode/Search capturados na referência SDK e reproduzidos localmente no codec ([R3](../../tasks/evidencias/169/uimode-g10.md#r3--planejamento-de-captura-de-leituras-2112)). [R4](../../tasks/evidencias/169/uimode-g10.md#r4--objeto-binder-de-callback-e-parcel-oneway-real-planejamento-2112) registrou objeto Binder real (span 28), callback ONEWAY code1 flags0x11 UID1000, valor 0,5 uma vez, restauração; codec 2/2 R3/R4. Retenção e oferta Aether pendentes.

[AET-169 · AppSearch G11.13x](../../tasks/evidencias/169/hibrido-g11.md#g1113x--referência-sdk-de-persistência-local-2112) · Android 15 API35, fixture própria headless, schema, dois documentos, busca por prefixo e namespace, id ausente, usage, reabertura e remoção em três PIDs. SDK 1/1; Aether headless confirmou mapa RO do log e avançou sem EBADF, persistência e manutenção pendentes.

[AET-169 · AppSearch G11.13y/z e G11.16h](../../tasks/evidencias/169/hibrido-g11.md#g1116h--retirada-do-canal-histórico-headless-2112) · Mesmo APK próprio target35 nas referências Android API35 e LAB macOS ARM64. Três processos por plataforma, schema, documento próprio e busca prefixada, uso, reabertura, exclusão e ausência após novo processo. Ambos 1/1, Mac sem fatal e retirada dos 42 processos em cada fase. Repetição G11.16i 1/1 com retirada coalescida sem foco e CRC do bucket válido após as três fases; CRC de conteúdo inválido nas preparações, regeneração inicial e componente de manutenção ausente permanecem registrados; contrato local SystemServer histórico, sem prova de busca global ou oferta QuickCore.

[AET-169 · Manutenção AppSearch G11.13ab/G11.14c](../../tasks/evidencias/169/hibrido-g11.md#g1114c--contrato-de-ausência-da-manutenção-na-imagem-fixada-2112) · Android 15 API35 referência fixada: controle de job resolvido, manutenção AppSearch ausente, job 461234957 desconhecido e mesma exceção capturada do LAB. Ausência do componente declarada por regime, saúde de AppSearch própria continua comprovada; demais falhas G11 permanecem.

[AET-156 · JNI canônico](../../tasks/156-binder-jni-canonico.md#recorte-c-de-2112--retirar-registros-originais-redundantes-no-perfil-canônico-planejamento) · Android 15 r1 histórico próprio, SystemServer com startReg original e app R6b target35. Remoção de 2118 tentativas repetidas de registro e três cargas auxiliares (59 tentativas repetidas residuais), sete overrides Process após OnLoad da mesma VM pelo launcher explícito, conjunto exato de 5478 métodos do servidor/2644 do app preservado, oito consultas SDK, 42 recolhidos/fatal0/drain. Fila, Binder/Parcel e Resources legados aprovados em provas locais. Debug.getMemInfo array26 e recusa de array curto preservados pelo original; getMemoryInfo por PID próprio retornou false, sem suporte demonstrado a smaps detalhado (AET-146). Visual e ponteiros finais pendentes.

[AET-157 · Encerramento interrompido](../../tasks/evidencias/157/power-denial.md#e6--interrupção-viva-e-reabertura-planejamento-2112) · Android 15 r1 SystemServer histórico, app próprio target35. Recusa Shell de sys.powerctl; interrupção no marcador AppOps original sem publicação de powerctl, seguida de reabertura do mesmo volume, oito consultas e retirada normal com drain. 42 workers recolhidos em cada caso, SIGKILL apenas no controle. Primeiro lote reprovado por reconexão LMKD preservado; validação visual pendente.

[AET-125/149 · Recuperação de restrições](../../tasks/evidencias/149/recuperacao-pm.md) · Android 15 r1 SystemServer histórico own target35. Após interrupção autenticamente selada entre rename do primário e retirada da reserva, PM leu backup e repôs par íntegro, oito consultas SDK idênticas e sete eventos, 42 recolhidos e fatal0. Cache frio original usa apenas backup-only autenticado, ABX do pacote e codePath fixado. Exemplar histórico read-only e testes positivos/negativos aprovados; visual e recuperação QuickCore pendentes.

[AET-169 · R6 consultas SDK sem permissão](../../tasks/evidencias/169/consumidores-g10.md#r6--fronteiras-de-consultas-sem-permissão-locationdropboxusagestats-planejamento-2112) · Android 15 API35 16 KiB, Instrumentation própria target35 sem permissões, Location e DropBox SecurityException, UsageStats lista vazia, app-op default3 e cinco permissões negadas antes/depois. 1/1 em duas rodadas, fatal0, instalação removida. [R6b](../../tasks/evidencias/169/consumidores-g10.md#r6b--planejamento-de-comparação-histórica-com-o-mesmo-apk-2112) ActivityProbe próprio idêntico 1/1 em AVD/histórico, oito observações e 42 recolhidos/fatal0. [R6c](../../tasks/evidencias/169/consumidores-g10.md#r6c--parcel-das-recusas-próprias-planejamento-2112) seis pares históricos próprios sem objetos, argumentos verificados, EX_SECURITY/EX_SECURITY/typed null, 42 recolhidos/fatal0. [G7.5b](../../tasks/evidencias/169/permissoes-g7.md#g75b--consulta-appops-própria-antesdepois-das-recusas-planejamento-2112) dois checkOperation de AppOps op43 para o UID10009/pacote próprio, mode3 antes/depois, oito pares wire e os mesmos resultados SDK, 42/fatal0. Catálogo/QuickCore pendentes.

[AET-169 · R5 consultas SDK próprias](../../tasks/evidencias/169/consumidores-g10.md#r5--consumidor-próprio-histórico-de-consultas-sdk-sem-janela-host-planejamento-2112) · Android 15 API35 16 KiB, APK próprio exato e histórico SystemServer, 1/1 em cada. Notification -1/false/0/null/0, UiMode 1/1/0/config17, Search null, Power false/0, TextClassification default ativo, override NO_OP local e restauração. Dois LIST_config com tracker para textclassifier e overrides concluídos após correção do contrato delimitado. Dez pares wire próprios sem objeto; sete eventos e 42 recolhidos, fatal0 no histórico. QuickCore/catalogados pendentes.

[AET-169 · Notification R1](../../tasks/evidencias/169/consumidores-g10.md#notification--r1-consulta-do-próprio-pacote-planejamento-2112) · Android 15 API35, Instrumentation própria target35 fresca, POST_NOTIFICATIONS declarada e negada, enabled=false, IMPORTANCE_NONE, canal próprio ausente e lista vazia em duas rodadas. SDK 1/1, sem postagem ou criação de canal; QuickCore pendente.

[AET-169 · TextClassification R1](../../tasks/evidencias/169/consumidores-g10.md#textclassification--r1-sdk-de-fallback-local-planejamento-2112) · Android 15 API35, Instrumentation própria, override público NO_OP, seleção intacta, entidades/ações e links vazios, sessões independentes, destroy e restauração. SDK 1/1. Fallback pela ausência real do serviço QuickCore ainda pendente.

[AET-170 · API oculta](../../tasks/evidencias/170/api-oculta.md) · Android 15 ARM64 de 16 KiB e macOS ARM64, mesmo DEX e mesmo ART 0004. Acesso por reflexão às listas `unsupported`, `max-target-o`, `max-target-q` e `blocked`: quatro combinações de política e target iguais. `target-36` com divergência conhecida do laboratório. Segundo recorte: Activity Probe headless target35/166236554, sete eventos e retirada confirmados. Após G11.16f, direct e event com android:ui aprovados sem fatal (2/3), Home transient 1/1 com usuário bloqueado. A janela HOME após desbloqueio permanece reprovada pelo IVold onUserStarted sem volume de media autenticado.

[AET-170 · Tethering compatconfig](../../tasks/evidencias/170/tethering-compat.md) · XML original da imagem Android API35 no APEX seletivo local, 7 mudanças, APK de recursos byte-idêntico. Mac LAB 1/1, 289→296 registros, 10 pedidos target35 69 disabled (hash exato); target36 modelo e teste local, coleta visual pendente. Sem nova capacidade de rede.

[AET-170 · restauração histórica autenticada](../../tasks/evidencias/170/api-oculta.md#recorte-de-armazenamento-autenticado-existente-2112-planejamento) · macOS ARM64 LAB próprio, reset tardio recusado, restauração com emulated;0 desmontado e reabertura direta com nova admissão 3/3. ART target35/disabled conferidos, custódia preservada. Fluxo de HOME window pendente.

[AET-170 · geometria](../../tasks/evidencias/170/geometria.md) · Etapa C, macOS ARM64. Preview avulso com stride alinhado, controles locais de Canvas em 1080×2400 e 1200×2667. A comparação com Android, os recibos nas duas escalas e a validação do OCR permanecem pendentes.

[AET-149 · build 38](../../tasks/149-confinamento-hospedado.md#resultado-do-build-38) · Sonda de isolamento Android 15 ARM64 em macOS com código nativo do APK no worker confinado: arquivos do host inexistentes, /dev/null aberto, socket EACCES, kill do pai EPERM, biblioteca com `svc #0x80` recusada no carregamento e dados próprios graváveis. Duas sessões simultâneas. CLI 8f560f23, nativo b38eb7e0, matriz 38a 44/44.

[AET-149 · build 37](../../tasks/149-confinamento-hospedado.md#resultado-do-build-37) · Counter Android 15 ARM64 em macOS com identidade visual vinda do registro do Core e worker confinado. CLI 16475b3c92 3/3, nativo e4bf01e855.

[AET-149 · build 36](../../tasks/149-confinamento-hospedado.md#resultado-do-build-36) · Counter Android 15 ARM64 em macOS com o worker visual confinado no host. CLI 7dbcc98411 3/3, nativo d766902eef. APKs de terceiros continuam sem execução.

[AET-148 · build 35](../../tasks/148-sessao-rust.md#resultado-do-build-35) · Counter Android 15 ARM64 em macOS. CLI 82a0706ff7 3/3, nativo d6a3bc95a7. Registro do PackageManager conferido pelo Core em cada sessão hospedada. Fossify Calculator só em inspeção estática, sem execução.

[AET-148 · build 34](../../tasks/148-sessao-rust.md#resultado-do-build-34) · Counter Android 15 ARM64 em macOS. CLI 15df253a7f 3/3, nativo 3ffde3a150. Instalação hospedada com registro do Core, assinatura verificada pelo PackageInstaller original.

[AET-148 · build 33](../../tasks/148-sessao-rust.md#resultado-do-build-33) · Counter Android 15 ARM64 em macOS. CLI 68277ffb00 3/3, nativo b37746f98a, concorrência e abertura sem logs aprovados. Pacote do registro do Core no preparo e na abertura.

[AET-138/141/148 · build 32](../../tasks/148-sessao-rust.md#resultado-do-build-32) · Counter Android 15 ARM64 em macOS. CLI 04d15c1110 3/3, nativo 8d9d73e7da, concorrência e abertura sem logs aprovados. Comprovante de installd consumido pelo Core. WAL instalado com quatro erros de índice, temporário com zero.

[AET-138/141/148 · build 31](../../tasks/148-sessao-rust.md#resultado-do-build-31) · Counter Android 15 ARM64 em macOS. CLI db42dfba65 3/3, nativo cd24dbb403 e concorrência aprovados. O WAL instalado continua com quatro erros de índice, o temporário com zero.

[AET-141/148 · build 30](../../tasks/141-reuso.md#resultado-do-build-30) · Android 15 ARM64, Counter, CLI e5de2a9b87 3/3 e nativo 935e2dbd. Um DEX exposto no app, mesma utilização de arquivos, três coletas completas. Recusa WAL do controle instalado preservada.

[AET-141 · build 29](../../tasks/141-reuso.md#resultado-do-build-29) · Android 15 ARM64, Counter. Catálogo com ordem, pinos e origens preservados. CLI 988d18dee8 3/3, nativo 22697b50, mesmos acessos nas três rotas e coleta completa. Sem aceite de desempenho global.

[AET-141/148 · build 28](../../tasks/141-reuso.md#resultado-do-build-28) · Android 15 ARM64, Counter hospedado. CLI d1395216fd 3/3 e cliente nativo fac2b7fb aprovados. SHA integral em blocos de até 64 KiB, 14 conferências dos cinco APEX, três aberturas com coleta de 16 processos cada. Falha gráfica anterior em observação.

[AET-141/148 · build 27](../../tasks/141-reuso.md#resultado-do-build-27) · Android 15 ARM64, Counter hospedado, 8d932b37c1 3/3 e cliente nativo 89839034 aprovados. Service Manager e provedor APEX sem abertura de JARs. Preservados os perfis ART e diferencial. Sem nova execução no Android de referência.

[AET-141/148 · build 26](../../tasks/141-reuso.md#resultado-do-build-26) · Android 15 ARM64, Counter instalado e temporário. Publicação dos quatro APKs após o lock em Prepare e Preview. A instalação continua com publicação imediata. 9317699a29 aprovado, sem mudança de suporte. Registro de falhas de apresentação e de Binder na tarefa.

[AET-141/148 · build 25](../../tasks/141-reuso.md#resultado-do-build-25) · Android 15 ARM64, Counter instalado e temporário. Cache autorizado por volume e geração, manifesto de JARs confirmado e sucesso do shell antes do app. [Falha de áudio](../../tasks/140-servicos.md#áudio-na-reabertura-temporária) em d3dc6c12f0, repetição 72db322c1b e lote c004765ed8 aprovados. Sem ampliação de suporte.

[AET-134/135/148 · build 24](../../tasks/134-prontidao.md#resultado-do-build-24) · sequência de prontidão em Rust nos dois clientes e estabilidade do usuário após três preparos. O controle instalado foi mais rápido neste par.

[AET-135/136/146/148 · build 23](../../tasks/148-sessao-rust.md#resultado-do-build-23) · resolução pelo supervisor e despacho direto nos dois perfis. CLI temporária e instalada no controle JNI, instalada na feature Rust.

[AET-135/136/146/148 · build 22](../../tasks/135-cliente.md#resultado-do-build-22) · despacho com titular e inode confirmados no supervisor. Counter instalado nas duas rotas. Remoção e troca de arquivo em fixture local.

[AET-135/136/146/148 · build 21](../../tasks/135-cliente.md#resultado-do-build-21) · duas aberturas Rust e duas ART com os mesmos seis pedidos do shell. [Consulta inicial alinhada em nova execução](../../tasks/135-cliente.md#consulta-imediata-verificada). Negativas integradas pendentes.

[AET-136/146 · build 20](../../tasks/146-escala.md#resultado-do-build-20) · Counter instalado, 16 pares com retirada normal e recibo Metal confirmado.

[AET-136/144/146/147 · build 19](../../tasks/146-escala.md#resultado-do-build-19) · seis sessões reprocessadas, 96 vidas reconciliadas. Cobertura parcial de CPU e I/O.

[AET-147 · build 18](../../tasks/147-painel.md#resultado-do-build-18) · leitura offline de três lotes do Counter, incluindo registro incompleto de métricas e falha temporária preservada.

[AET-141/148 · build 17](../../tasks/141-reuso.md#verificação-de-artefatos-em-blocos) · 3/3 na CLI com verificação em blocos e os mesmos limites do APK e dos contêineres.

[AET-134/135 · build 16](../../tasks/135-cliente.md#notificação-do-produtor) · 3/3 instalado e temporário. Sinal após registros do mesmo produtor e verificação de persistência preservados.

[AET-134/135 · análise offline](../../tasks/134-prontidao.md#decomposição-do-preparo) · 25 sessões preservadas, 12 preparos com soma exata. Sem nova execução Android.

[AET-134/135/141 · build 15](../../tasks/135-cliente.md#resultado-do-build-15) · Counter assinado, macOS 27 ARM64 e Android 15, [3/3](../../tasks/evidencias/135/5bad193de5.jsonl) com as rotas instalada e temporária. [Busca em bytes](../../tasks/141-reuso.md#resultado-do-build-15) equivalente nas quatro entradas e nas sequências curtas. Sem ampliação do suporte Android.

[AET-138 · concorrência local](../../tasks/138-wal.md#concorrência-e-custo-de-abertura) · SQLite do macOS 3.54.0, dois processos e mapa do Aether em banco sintético, leitura estável, exclusão recíproca, checkpoint, liberação da geração e reabertura aprovados. [AET-134 · CLI](../../tasks/134-prontidao.md#resultado-dos-sete-lotes) · 19 sessões em sete casos aprovados, seis falhas fora da medição. Não amplia o suporte Android.

[AET-148 · build 14](../../tasks/148-sessao-rust.md#registro-de-saída-no-darwin) · macOS 27 ARM64 e Android 15, Counter assinado. [SystemServer](../../tasks/evidencias/148/d8bfef378d.jsonl) e [processo visual](../../tasks/evidencias/148/684ed2bd37.jsonl) passaram nas duas rotas após repetição. [Pacotes do sistema](../../tasks/evidencias/148/52a2c2581a.jsonl) 2/3 com falha no encerramento temporário. [Projeção APEX fixa](../../tasks/evidencias/148/2712b125ce.jsonl) 3/3 sob verificação do Core. A execução sem Python continua pendente. [Instalado aprovado e reconexão ao lmkd no temporário](../../tasks/evidencias/148/2bd48e055d.jsonl). [Repetição seletiva](../../tasks/evidencias/148/1bb8f1fc4f.jsonl) 2/2 com os cinco manifestos equivalentes ao build 12. Intermitência ainda em investigação.

[0.6.0+2 · AET-148](../../tasks/148-sessao-rust.md#resultado-em-0602) · O Core supervisiona a política do Binder na instalação, preparação e abertura. [CLI 3/3](../../tasks/evidencias/148/cf36516bab.jsonl) com Counter. Adaptador Python ainda necessário.

[0.6.0+1 · AET-148](../../tasks/148-sessao-rust.md) · Counter instalado e temporário com cache e prontidão em Rust passaram no [lote seletivo](../../tasks/evidencias/148/a00a1597e5.jsonl) com logs completos. Abertura sem Python pendente e [retenção filtrada](../../tasks/148-sessao-rust.md#controles-adicionais-de-retenção) instável.

[WAL privado](../../tasks/138-wal.md#recuperação-do-counter-descartável) · Counter temporário 3d39c1f58d com cinco mapas autorizados em cinco sessões. Laboratório dfb4c2ee8b com preservação e troca de serial. [Interrupção c0aea7555f](../../tasks/evidencias/138/interruption.jsonl) após o cabeçalho do frame Android, commit anterior preservado e retomada com reconciliação. [Autorização](../../tasks/139-chaves.md#chamadores-em-sessões-completas) ainda falha nos dois chamadores. Escopo limitado ao banco de recuperação, sem aprovação de chaves protegidas.

[Preparação visual sem app](../../tasks/125-qgk-servicos-sob-demanda.md#resultado-do-perfil-de-preparação) · Counter 49b8b17b0f, aquisição pelo shell sem aguardar o término de StartServices, controle bloqueado, desbloqueio e persistência preservados.

[Pós-M06 · instalador e PackageManager](../../tasks/140-servicos.md#instalação-visual-e-áudio-lógico) · Counter assinado, perfil sem coletor opcional, retorno do escritor antes do recibo e conferência da reserva. Lote seletivo 1a7ed01bf7 aprovado 3/3.

[M06 · 44/44](../../tasks/evidencias/142/m06-fee3d7114d.jsonl) com composição de duas janelas e confirmação de resize por geração. [Recorte posterior do Counter](../../tasks/evidencias/135/slice-2d86c3908b.jsonl) com descritor compartilhado entre fila e cache local e cliente sem fila JNI. Pendente validar a mudança nos demais consumidores e medir memória privada. [PIDs e limites](../../tasks/144-compartilhamento.md).

[Counter · AET-133](../../tasks/133-correlacao-counter.md) · Aplicativo assinado instalado. Dois eventos DOWN/UP por gesto, quatro entregas e valores 0, 1 e 2 verificados na própria camada. [Fronteiras da prova](../research/auditoria-entrada.md). Sem conclusão sobre credenciais, terceiros ou latência de cliques físicos.

[Controles pós-M06](../../tasks/evidencias/043/README.md) · M06 mantém o resultado da revisão de controle. A frente posterior verifica identidade exata dos inodes, espera por evento, propriedade da resposta e recorte do alvo gráfico. Não estender a aprovação a outras gerações sem repetir os fluxos.

[AET-062 · instalação autenticada inativa](../../tasks/evidencias/062/instalacao-persistente-c.md) · Build 91, macOS 27 ARM64, SDK API 35/Build Tools 36.1.0, APK assinado próprio fora da tabela revisada. 7/7 controles CLI de instalação parada, integridade de código/volume/CE/DE, lista `installed-pending-admission`, recusa de `resolve`/`--check`, duplicata, atualização, conflito de signatário, alteração autenticada e destino por symlink. No [build 92](../../tasks/evidencias/062/identidade-instalacao-c.md#build-92--prova-cli-integrada-dos-recortes-3a-e-3b), 9/9 de reautenticação da segunda identidade, origem de Settings nativa explícita e projeção parcial, preservação de recibo legado e recusa de estado concorrente, mais 7/7 da regressão seletiva de instalação. Nenhum worker de APK foi iniciado nesses lotes. Evidência local de instalação/diagnóstico, sem teste diferencial de execução. Admissão operacional por contratos e isolamento integrado permanecem pendentes.

[AET-062 · bibliotecas Java opcionais e catálogo inativo](../../tasks/evidencias/062/bibliotecas-opcionais-plano.md#build-94--comprovação-cli-em-21122026) · Build 94, dois nomes opcionais ausentes em fixture própria, inventário verificado da imagem, instalação parada, vínculo e identidade conferidos, admissão pendente. A primeira prova CLI aprovou 7/10; repetição de três negativas de obrigatoriedade aprovou 3/3 após declarar a categoria de recusa prevista. Recusas de biblioteca declarada sem classloader, produtor e property preservadas. OpenCalc 3.2.0 pinado instalado inativo com list/check/resolve conferidos; verify recusou launcher. Notes pinado já instalado parado continua recusado pelo contrato singleTask. Referência Android própria 6/6 de instalação sem execução: aceitou opcionais ausentes sem classpath adicional, recusou obrigatórias, e resolveu o JAR da opcional presente que o Aether recusa. Nenhum teste diferencial de execução desses APKs. [Comparação](../../tasks/evidencias/062/bibliotecas-opcionais-plano.md#referência-android--21122026).

[AET-062 · prova física da instalação parada](../../tasks/evidencias/062/prova-instalada-plano.md#build-95--prova-cli-seletiva-3d) · Build 95, unitário conferiu mesmo descritor, outro volume e substituição por inode distinto com conteúdo/label iguais. Prova CLI seletiva 8/8, AETP1 legado, AETP2 anterior, vínculos positivos/negativos, optional ausente e candidatos Notes/OpenCalc inativos preservados. Diretório `.aet` próprio recusado em `--check`/resolve; formato ainda não implementado. Ausência de concessão de execução permanece.

[M06 · quatro APKs próprios e 27 inspeções externas](../../tasks/evidencias/118/README.md) · AET-062 bloqueia a execução externa. A [inspeção de assinaturas](../../tasks/evidencias/073-assinatura.md) conferiu certificados e rotação no recorte API 35.

[Apresentação AppKit](../../tasks/032-superficie-2d-macos.md) · Controle de host com pixels capturados do Hello aprovado. [Hello hospedado](../../tasks/evidencias/069-hello-host.md) produziu um quadro RGBX observado no AppKit. [Counter instalado](../../tasks/evidencias/033-counter-host.md) apresentou quadros sucessivos por memória compartilhada e recebeu cliques via InputDispatcher. [Input](../../tasks/evidencias/033-counter-host.md#edição-no-input) copiou texto entre campos no mesmo ambiente. O perfil CPU requer NO_FENCE. Teclado, retirada e múltiplos consumidores em validação.

[Fechamento integrado](../../tasks/evidencias/030-lote.md) · M05 aprovado para o Activity Probe assinado, headless, com recuperação, custódia e isolamento por ambiente. AET-119 integral após M06 pelo ADR 072.

[FWK e ENV · CLI](../../tasks/evidencias/030-cli.md) · APK próprio com appId 10009 em dois ambientes de desenvolvimento. [Áudio](../../tasks/056-audio-dispositivos.md) · Grupos e índices lógicos com topologia vazia, sem evidência de fluxo PCM, codec de reprodução ou microfone.

[SEC · perfil experimental](../../tasks/038-isolamento-arquivos-e-rede.md) · App Sandbox em bundle ad hoc recusou arquivo externo, symlink e conexão local. Pipe delegado e recurso próprio disponíveis. Controles repetidos no perfil dedicado do worker do APK.

[FWK, SVC, SEC e ENV · sessão protegida](../../tasks/evidencias/030-sessao-protegida.md) · Android 15 ARM64 no Mac. O perfil direto confirma admissão CE, resolução de Intent, display e ciclo de vida. Segundo reset encerra a geração. Restauração no mesmo boot permanece sem suporte.

[Perfil direto após SyncFence](../../tasks/evidencias/130-lab/README.md#comparação-final-sem-home) · 20 sessões com ACK de janela passiva e conclusão sem apresentação no volume provisionado. O ensaio requer mais descritores do que o perfil padrão do LaunchServices oferece.

[Perfil direto do M05](../../tasks/evidencias/130-lab/README.md#perfil-direto) · Android 15 ARM64 hospedado, volume provisionado, Activity Probe assinado e sete eventos sem HOME. Sem garantia para APKs de terceiros, janela visível ou reativação no mesmo servidor.

[Activity Probe · M05 no macOS ARM64](../../tasks/evidencias/130-lab/README.md) · Mesmo APK no AVD e no volume provisionado. Sete eventos em seis processos hospedados, cinco sessões aceitas pelo ensaio. Restauração por IVold reprovada em uma sessão. Reabertura em processo preservado verificada apenas no Android de referência.

A matriz registra capacidades por revisão do Aether, backend e fixture. Os estados abaixo distinguem artefatos verificados de capacidades executadas. A evidência local cobre o build e a inspeção da primeira fixture. Nenhum nível integral de API é declarado como suportado. [Identidade e versionamento](../foundation/identidade.md) · [Critérios das provas](../roadmap/roadmap.md)

A matriz de reaproveitamento descreve rotas candidatas por capacidade no macOS e no Windows. Esta matriz de compatibilidade registra os contratos efetivamente exercitados. [Host Native First](host-native-first.md)

| Contrato e capacidade | Backend e recorte | Compatibilidade binária a medir | Compatibilidade comportamental a medir | Estado |
| --- | --- | --- | --- | --- |
| BIN, ENV · Entrada ELF | M3 e Android ARM64 de 16 KiB | PIE, PT_INTERP próprio, argc/argv/envp e seis campos de auxv | Três controles retornaram 40, 45 e 42. Falta do intérprete diagnosticada antes da entrada. | Quatro casos equivalentes no contrato medido. [AET-011](../../tasks/011-entrada-processo-elf.md) |
| BIN, LNX · Linker Bionic | Mesma fixture importando getpagesize e _exit | linker64, libc e libdl da mesma imagem. A cópia RX recebe adaptações auditadas de TLS, SVC e x18. | Android e M3 encerraram com 40 após o PIE conferir o vetor de entrada e chamar a libc original. | Equivalente para a fixture dinâmica de 16 KiB. [AET-012](../../tasks/012-bionic-e-linker.md) |
| BIN · Fronteira de chamada ARM64 | macOS ARM64, uma assinatura fixa do NDK | Sete inteiros em registradores, ponteiro de callback em x7, dois argumentos estreitos na pilha | Callback síncrono de 64 bits, x19 preservado na volta, SP alinhado na entrada e retorno int16_t | Seis casos equivalentes ao Android de referência. [AET-009](../../tasks/009-abi-arm64.md) |
| BIN · Importação de função por ABS64 | macOS ARM64, um provedor ELF de 16 KiB | DT_NEEDED, RUNPATH=$ORIGIN, GNU hash, ABS64 local e importada | Argumentos assinados, RELRO e liberação das duas imagens, falhas de vinculação | Equivalência observada em cinco casos, incluindo `reloc_abs`. [AET-008](../../tasks/008-importacao-elf.md) |
| BIN · Fixture ELF para o primeiro marco | macOS ARM64, NDK r28c e páginas de 16 KiB | Build reproduzível, ELF AArch64 e símbolo exportado verificados | Retornos esperados documentados | Inspeção verificada. [AET-001](../../tasks/001-fixture-elf-arm64.md) |
| BIN · Native Probe com e sem APK | macOS ARM64, ELF de 16 KiB | Hash do ELF isolado e da biblioteca do APK | Retorno 42 pelo runner e teste com valor de controle | ELF isolado: execução observada, `42` e controle `7`, com o SHA-256 do binário carregado no relatório. APK: biblioteca extraída de `lib/arm64-v8a/libprobe.so` com o mesmo hash do artefato isolado e retorno `42` pelo mesmo runner. Mapeamento direto do APK não exercitado. Diferencial: `42` e `7` também no Android 15 de referência, com as mesmas regiões. No caso diferencial `probe_apk`, ambos receberam o mesmo APK e executaram o mesmo ELF extraído, com SHA-256 conferido em cada etapa e retorno `42`. [Resultado registrado](../../tests/differential/resultados/pre-aet-008.json) [AET-065](../../tasks/065-native-probe-42.md) · [AET-066](../../tasks/066-native-probe-apk.md) |
| BIN · ELF mínimo | macOS ARM64, ELF Android `arm64-v8a` compatível com 16 KiB | Carga da biblioteca própria e chamada do símbolo | Retorno esperado e rejeição controlada de arquivos inválidos | Execução observada para `int64_t f(int64_t, int64_t)` na fixture, com proteções efetivas `r--`, `r-x` e `rw-`. Assinatura ad-hoc local. Diferencial: retornos, regiões, `SIGTRAP` e liberação equivalentes no Android 15 de referência. [AET-002](../../tasks/002-execucao-elf-minima.md) · [AET-005](../../tasks/005-suite-diferencial.md) |
| BIN · Dados, BSS e proteção de segmentos | macOS ARM64, ELF de 16 KiB sem relocações nem RELRO | Três `PT_LOAD` (R, R E, RW) com BSS além das páginas do arquivo | Valores de `.data`, BSS zerado e gravável, proteções efetivas e faltas em acessos proibidos | Execução observada: `.data` 50, BSS zerado em 64 KiB, `r--`, `r-x` e `rw-` pelo kernel e `SIGBUS` em escrita em `r--` e `r-x` e em execução em `rw-`. W+X e segmento sem leitura rejeitados antes do mapeamento. Comparação com o linker do Android 15 pelo código-fonte: mesmo conteúdo visível, bytes de preenchimento de página diferentes. Diferencial no Android 15 de referência: valores, regiões e liberação equivalentes. `SIGSEGV` no lugar de `SIGBUS` (conhecida, R01). O segmento sem leitura executa como `--x` no Android (conhecida). Pedido de pilha executável ignorado nos dois ambientes com pilha NX confirmada. [Q10 e três observações de proteção](../engineering/consolidacao-pre-aet-008.md) [AET-006](../../tasks/006-segmentos-e-protecoes.md) · [AET-005](../../tasks/005-suite-diferencial.md) |
| BIN · Android de referência e suíte diferencial | Android 15 API 35 de 16 KiB no Android Emulator, `arm64-v8a` | Mesmo SHA-256 nos dois lados, ambiente conferido contra `reference.lock` | Resultado, regiões, faltas e liberação classificados por caso | Executada: 27 equivalentes, 8 conhecidas, 1 divergente, 1 não executado, com os casos da AET-007. [AET-004](../../tasks/004-referencia-android-16k.md) · [AET-005](../../tasks/005-suite-diferencial.md) · [AET-007](../../tasks/007-relocacao-e-relro.md) |
| BIN · Relocações relativas e RELRO | macOS ARM64, ELF de 16 KiB com `R_AARCH64_RELATIVE` em `DT_RELA` e `PT_GNU_RELRO`, sem símbolos importados | Relocações validadas antes do mapeamento, valores escritos e páginas do RELRO | Ponteiros relocados para código, `.rodata` e `.data`, RELRO `r--` e `.data` gravável depois da relocação | Execução observada: valor relocado menos a base igual ao addend, RELRO `rw-` durante a relocação e `r--` no fim, falta de escrita no RELRO. Diferencial no Android 15: valores e regiões equivalentes. O Aether é mais estrito na validação de destino e de RELRO (conhecida), e `R_AARCH64_ABS64` fica fora do recorte. [AET-007](../../tasks/007-relocacao-e-relro.md) |
| BIN, LNX · ELF exclusivo de 4 KiB | macOS ARM64 de 16 KiB | Admissão fora do recorte | Diagnóstico antes da execução | Rejeição antecipada por alinhamento aprovada para o perfil de 16 KiB. A divergência com o diagnóstico do Android permanece registrada. |
| BIN, LNX · Linking, ABI, Bionic e TLS | macOS ARM64, bibliotecas Android selecionadas | Símbolos, relocações simbólicas, namespaces e entrada dinâmica | Isolamento de TLS, sinais, sincronização e erros | Planejado |
| RUN · DEX interpretado | Android 15 e macOS ARM64, perfil 16 KiB sem imagem de boot | `dalvikvm64`, Bionic original e APEX de heap alto `d07ebc31…` no Mac, com loader padrão, W^X, sem MAP_JIT, SemiSpace e `-Xint` | Retorno, exceções, nulo, campos, arrays, primitivas, CAS, raízes, barreiras em cinco coletas móveis com heap verificado e 64 MiB no LOS recuperados, todos equivalentes ao Android. Contagem de GCs e heap Java iguais aos da mesma variante no emulador. Pausas de GC de 1,7 a 1,9 vez as dessa variante. | Verificado no perfil interpretado sem imagem. Card table sem consumo pelo SemiSpace. Tempo do processo do host inclui runner, trace e `clock_gettime` mediado. [AET-023](../../tasks/023-dex-interpretado.md#apex-com-o-0004) · [Evidência](../../tasks/evidencias/023-apex-0004.txt) · [Diferencial](../../tests/differential/resultados/aet-023-apex-0004.json) |
| PLAT · Arena de heap alto | macOS 27 ARM64 nativo, 16 KiB, SIP e assinatura ad hoc | Arena virtual de 4 GiB alinhada e offsets de 32 bits em fixture própria | Proteções e faltas, concorrência até 32 threads, princípio de forwarding, fragmentação e recuperação de páginas de volumes até 512 MiB. | Verificada em isolamento e integrada à APEX `d07ebc31…`, que executa DEX no perfil interpretado com SemiSpace. Limites de JIT, AOT, JNI e coletores na AET-024. [Baseline](../engineering/baseline-heap-art.md) · [AET-024](../../tasks/024-alternativas-art.md#limites-atuais) · [AET-023](../../tasks/023-dex-interpretado.md#apex-com-o-0004) |
| LNX · ProcFS e threads para ART | Android 15 e macOS ARM64 com o mesmo PIE Bionic | `/proc/self/stat` e `maps`, pilhas, mapeamentos, `pthread_create`, TLS, futex e join | Contratos exercitados equivalentes. Teste local exclui regiões do host da visão. | Recorte verificado. `status` e `smaps_rollup` têm validação própria. [Evidência](../../tasks/evidencias/023-art-procfs-threads.txt) |
| LNX · Contabilidade de ProcFS | Android 15 e macOS ARM64 com o mesmo PIE Bionic | `status` e `smaps_rollup` amostram a sessão | Reserva, RSS, pico amostrado, memória privada e liberação demonstrados. | PSS compartilhado sem equivalente direto. [Limites e evidência](../../tasks/023-dex-interpretado.md#procfs-de-memória) |
| RUN, LNX · Componente do heap alto | Mesmo PIE Android ARM64 de 16 KiB no Aether e na referência | Arena e referências tipadas compiladas do ART pinado com os patches da AET-023, linker Bionic original | Mesmo SHA-256 e status 0. Nulo, poison, forwarding, CAS de 32 bits, reaproveitamento e liberação. | Equivalência demonstrada para a prova do componente. A integração na APEX e a prova DEX estão na linha RUN · DEX interpretado. [Evidência](../../tasks/evidencias/023-art-high-heap-component.txt) |
| PLAT, RUN · Intervalo de heap baixo | macOS 27 ARM64, 16 KiB e SIP ativo | Mach-O com `__PAGEZERO` de 8 GiB e SDK 27 | Controle ad hoc inicia com dyld acima de 8 GiB e recebe `ENOMEM` no pedido fixo abaixo de 4 GiB. O controle alto verifica 64 MiB, proteção e liberação. | Layout estático e dyld observados. Rota opcional e independente: a prova do heap baixo aguarda perfil Apple autorizado e não bloqueia o heap alto. [AET-024](../../tasks/024-alternativas-art.md) |
| RUN · Resolução DEX | Aether e Android 15 de 16 KiB, APEX 0004 interpretada | Mesmo DEX com método removido da classe de runtime | Chamada presente retorna 42 antes e depois de `NoSuchMethodError`. Classe ausente produz `ClassNotFoundException` não capturada e saída 1. | Equivalente no recorte. [M03](../../tasks/023-dex-interpretado.md#diferencial-de-resolução-e-fechamento-do-m03) |
| RUN · JNI | Aether e Android 15 de 16 KiB, APEX 0004 interpretada | Mesmo ELF ARM64 de 16 KiB e DEX, namespace isolado do class loader | Símbolo ausente produz `UnsatisfiedLinkError`. Referências local e global preservam identidade, e callback retorna 22 e −2. | Equivalente na fixture síncrona. [AET-025](../../tasks/025-jni-minimo.md) |
| RUN · JIT do ART | macOS ARM64, perfil condicionado à publicação segura | Mapeamentos executáveis e código gerado pelo ART | Publicação, execução e invalidação | Prova separada e condicional. [AET-026](../../tasks/026-jit-memoria-executavel.md) |
| FWK · Activity Probe na referência | Android 15 ARM64, páginas de 16 KiB, SDK alvo 35 | APK próprio assinado, Application e Activity no manifesto, recurso e DEX | Contexto de aplicação, recurso, Intent com ação, URI e extra. Ordem Application → Create → Start → Resume → Pause → Stop → Destroy após `finish()`. | Verificado no Android. A execução correspondente no Aether está na [AET-031](../../tasks/031-activity-headless.md). [AET-027](../../tasks/027-fixture-activity.md) |
| FWK, SVC · Propriedades Android de leitura | Android 15 ARM64 16 KiB e Aether com APEX 0004 | Mesmo Properties Probe e snapshot separado com posse Android observada | Bionic mapeia os contextos, lê `ro.build.version.sdk=35` pelo callback, retorna ausência no controle e observa timeout ao aguardar um serial inalterado nos dois ambientes. | Leitura e espera no recorte verificadas. Publicação e notificação pelo serviço abertas. [AET-029](../../tasks/029-binder-transacao.md#espera-no-serial-e-transporte) |
| FWK, SVC · Atualização de propriedade admitida | Android 15 ARM64 16 KiB e Aether com APEX 0004 | Mesmo Properties Probe com dois waiters e área privada gravada pelo publicador host | Alteração de `debug.aether.publication`, notificação no serial da propriedade e no global, leitura do novo valor e snapshot original intacto. | Atualização de registro curto existente verificada. Serviço, criação e política do produto abertos. [AET-029](../../tasks/029-binder-transacao.md#publicação-e-notificação-de-propriedade-existente) |
| SVC · Dados, espera e arquivos em socket Unix concedido | Android 15 ARM64 16 KiB e Aether no macOS ARM64 | Mesmo ELF, comunicação entre processos, cancelamento e ida e volta de FD | Dados, timeout, cancelamento e offset compartilhado equivalentes. O servidor host conferiu o PID do worker, e o Aether recusou o arquivo não concedido. | Dados, espera e arquivos regulares somente leitura validados. [AET-029](../../tasks/029-binder-transacao.md#transferência-autorizada-de-arquivos) |
| FWK, SVC · Property Service Bionic por sessão | Android 15 ARM64 16 KiB e Aether com APEX 0004 | Mesmo ELF de prova, política Android e Bionic upstream. Inicialização original do SystemServer no Aether. | Escrita permitida e negada, códigos de validação e notificações global e por registro coincidiram. O SystemServer publicou seus três valores de início e gravou o fuso da sessão em userdata privado. | Testadas duas sessões simultâneas e expiração de solicitação incompleta. Ações especiais do init, readmissão do perfil de aplicativo e conclusão do bootstrap continuam abertas. [AET-030](../../tasks/030-inicializacao-sessao.md#property-service-por-sessão) |
| LNX · Espera relativa do SystemServer | Android 15 ARM64 16 KiB e Aether macOS ARM64 | Mesmo ELF ARM64, syscall 101 com `timespec` Linux | Espera relativa, saída intacta no sucesso, `EINVAL` e `EFAULT` coincidiram. | O SystemServer passou da espera após inicializar o JNI original de StatsD. Sinais convidados durante a espera e suspensão da máquina ainda exigem prova. [AET-030](../../tasks/030-inicializacao-sessao.md#avanço-após-a-espera-de-statsd) |
| LNX, FWK · Prioridade da thread principal do SystemServer | Android 15 ARM64 16 KiB e Aether macOS ARM64 | JNI Process upstream, concessão do principal SystemServer e Mach THREAD_PRECEDENCE_POLICY | O Android mostrou nice -2. O SystemServer no Aether alterou a precedência da thread e a consulta retornou o mesmo nice projetado. Uma thread nativa de controle permaneceu inalterada. | Contrato de prioridade da thread no recorte verificado. Escalonamento, grupos Linux e privilégios de outros participantes têm escopo separado. [AET-030](../../tasks/030-inicializacao-sessao.md#prioridade-da-thread-principal) |
| FWK · Registro Java e entrada JNI do SystemServer | Android 15 ARM64 16 KiB, Aether com APEX 0004 | Classpath upstream reduzido e `android_mallopt` via JNI original selecionado no namespace de plataforma | O SystemServer passou pelo registro Java, carregou o JNI selecionado e entrou em `createSystemContext`. O controle integral localizou a primeira dependência nativa ausente. | O recorte verifica bootstrap até o contexto do sistema. Política HWUI e lifecycle seguem abertos. [AET-030](../../tasks/030-inicializacao-sessao.md#jni-nativo-do-systemserver-e-entrada-do-contexto-do-sistema) |
| FWK · Política de memória HWUI no bootstrap | Android 15 ARM64 16 KiB e Aether com APEX 0004 | Mesmo ELF com setter, estado e seleção de política upstream | A categoria persistente aplicou seus limites de retenção e a reversão restaurou a política inicial nos dois lados. O SystemServer criou o contexto real e iniciou serviços críticos. | Prova da política de memória. Grupos de threads, Activity, superfícies e frames continuam abertos. [AET-030](../../tasks/030-inicializacao-sessao.md#política-hwui-e-início-dos-serviços-críticos) |
| LNX, FWK · Grupos de threads Android | Aether macOS ARM64 com perfis da referência Android 15 de 16 KiB | JNI upstream de `Process`, mediação por thread e precedência, política de disco e tier de latência nativos | O SystemServer aplicou `TOP_APP` e iniciou o watchdog. Dois domínios verificaram transições, prioridade, herança e recusas. O controle nativo verificou escopo e restauração. Uma thread muda o grupo de outra, e 30 de 54 perfis coincidem com a referência; os outros 24 são recusados e estão listados no teste. | Recorte experimental. A folga exata de temporizadores e grupos fora do perfil continuam abertos. [AET-030](../../tasks/030-inicializacao-sessao.md#perfis-de-escalonamento-por-thread) |
| FWK, SVC · Descoberta do serviço APEX | Android 15 ARM64 16 KiB e Aether com APEX 0004 | JNI e cliente do Service Manager upstream, nome `apexservice` e política SELinux | O SystemServer do Aether completou o watchdog e aguardou o fornecedor. A política confirmou registro por `apexd` e busca por `system_server`. O Android confirmou descoberta negada a `shell`. | Uma prova isolada registrou o inventário ART 0004 como `apexd` e verificou consulta, negação e morte por Binder. O SystemServer original consultou o perfil ART, publicou o nonce de cache por Bionic e completou PlatformCompat. O inventário completo e o bootstrap permanecem em aberto. [AET-030](../../tasks/030-inicializacao-sessao.md#descoberta-do-serviço-apex) |
| FWK · Inicialização JNI de PowerStats | Android 15 ARM64 16 KiB e perfil Aether 0004 | JNI original, biblioteca HIDL da referência e consulta real ao gerenciador do perfil | A referência anuncia o HAL AIDL. O Aether completou a fase de PowerStatsService após o resultado de ausência do HAL emitido pelo código original. | Energia e telemetria de hardware, IStats e bootstrap completo em aberto. [AET-030](../../tasks/030-inicializacao-sessao.md#inicialização-jni-de-powerstats) |
| FWK, SVC · Registro de IStats por AIDL | Android 15 ARM64 16 KiB e perfil Aether 0004 | JNI e bibliotecas Android, AIDL v2, VINTF e política SELinux | O SystemServer registrou a implementação AIDL efetiva e avançou até Memtrack. O registro HIDL devolveu o erro original de transporte. | Envio e consumo de eventos pelo StatsD e bootstrap completo em aberto. [AET-030](../../tasks/030-inicializacao-sessao.md#registro-de-istats) |
| FWK, SVC · Registro de Memtrack e Activity Task Manager | Android 15 ARM64 16 KiB e perfil Aether 0004 | JNI, proxy e classes Android originais sob Binder e SELinux | O SystemServer registrou `memtrack.proxy` e `activity_task`, e iniciou o construtor de ActivityManagerService. | O retorno ao dono preservou a instância nativa depois que o exportador soltou sua referência forte local. HAL Memtrack, Activity Manager pronto e ciclo de vida em aberto. [AET-030](../../tasks/030-inicializacao-sessao.md#registro-de-memtrack-e-início-do-activity-manager) |
| SVC, ENV · Binder concorrente e bootstrap de ActivityManagerService | ELF ARM64 comum, Android 15 e macOS ARM64 | Duas threads recebem as respectivas respostas do Service Manager. Confirmações e buffers controlam a posse do nó | O construtor recuperou PlatformCompat e chegou a IntentFirewall. Bionic observou 100 ticks/s nos dois ambientes | O erro histórico `BAD_VALUE` continua sem atribuição causal. Prontidão do Activity Manager e callbacks do app pendentes. [Evidências](../../tasks/030-inicializacao-sessao.md#transações-concorrentes-e-retorno-ao-exportador) |
| SVC · Bootstrap Binder RPC upstream | Android 15 ARM64 16 KiB e dois workers Aether no macOS ARM64 | Mesmo ELF de 16 KiB com `RpcServer` e `RpcSession`. Loopback no Android e socket Unix privado concedido no macOS. | Ambos acharam a raiz RPC, responderam ao ping, calcularam 42, concluíram callback reentrante com 43, recusaram exportar um handle para outra sessão RPC e notificaram a morte do objeto após encerrar o servidor. No Aether, o listener também rejeitou um PID fora da admissão. | Transporte ponto a ponto validado. Descoberta de serviços Android e identidade de transação continuam abertas. [AET-029](../../tasks/029-binder-transacao.md#bootstrap-binder-rpc-entre-dois-workers) |
| SVC · Bootstrap da UAPI Binder ARM64 | Android 15 ARM64 16 KiB e Aether macOS ARM64 | Mesmo ELF consulta versão, configura limite de threads, verifica flags, fecha/reabre o descritor e envia comandos de looper. | Ambos retornam versão 8, `EINVAL` para ponteiro inválido nos dois ioctls e `EBADF` após fechar. Os cursores da escrita do looper coincidem após sucesso, erro parcial e retomada. O worker sem admissão recebe `EACCES` ao abrir. | Admissão restrita à prova. A área de recepção vazia bloqueia escrita e mapeamento duplicado. O `ProcessState` upstream inicializa nos dois lados. Dados de transação, identidade e autorização efetiva de serviços continuam abertos. [AET-029](../../tasks/029-binder-transacao.md#bootstrap-da-uapi-binder) |
| SVC · Inicialização do Service Manager original | Imagem Android 15 ARM64 16 KiB e Aether macOS ARM64 | ELF e linker de bootstrap pinados, com inventário TLS, SVC, x18 e permissões RX/RELRO. | O binário original consultou a política SELinux, assumiu o contexto Binder na autoridade compartilhada e processou o temporizador do Looper. | Três workers observaram a mesma ocupação e revogação do contexto. Outro domínio conservou proprietário independente. O Service Manager original respondeu a consultas e ao ping por handle de dois clientes. Uma prova separada demonstrou a entrega síncrona de um objeto Binder entre três processos, com identidade autenticada e revogação do contexto. Os controles da UAPI também demonstraram entrega assíncrona em ordem, callback reentrante com retenção simultânea do parcel externo e do retorno aninhado e um parcel com 6.332 bytes e 21 offsets de objetos planos. O registro externo passou pela política original. O Service Manager removeu o serviço de prova após morte normal e abrupta. A prova de descritor conferiu concessão, política e opt-in. O endpoint de propriedades publicou e revogou a prontidão com notificação pelo serial do Bionic. [AET-029](../../tasks/029-binder-transacao.md#inicialização-do-service-manager-original) |
| FWK · Bootstrap seletivo de JNI | Android 15 ARM64 16 KiB e Aether com APEX 0004 | Mesmo DEX, framework.jar e módulo JNI com MessageQueue upstream. | As classes reais do framework resolveram no boot classpath. O Looper criou a fila nativa e sinalizou a saída nos dois lados. | O JNI original de ApkAssets e StringBlock também decodificou os recursos compilados da fixture e retornou IOException para APK ausente. O recorte também preservou a identidade de um objeto Binder através de Parcel e despachou callbacks imediatos e agendados pelo Looper original. As classes do APK foram resolvidas no classloader de aplicação. O JNI original de XmlBlock leu o manifesto compilado e confirmou o componente exportado nas duas plataformas. Resources resolveu as tabelas do APK e do sistema com ABI e SDK compatíveis. O ciclo de vida e o acesso via Resources de contexto seguem no M05. [AET-031](../../tasks/031-activity-headless.md#recorte-upstream-de-jni) |
| FWK, SVC · Variantes R8 dos serviços de permission e sdksandbox | Aether com APEX 0004, `framework.jar` da referência, módulos Binder e asset-manager | Jar dos APEX e saída do R8 r1 no contexto upstream, cada módulo em um class loader | Despacho por `transact` e `execTransactInternal` nos 8 `Stub`, `SecurityException` para token errado, nomes de trace e do resolvedor, tag AIDL e `equals` nas classes alteradas e nas duas formas de chamada | Equivalente: transcrição de 483 linhas idêntica na referência e no Aether (`9932505d…`). Variantes iguais em despacho e `equals`, nomes conforme a regra do fonte. Tag AIDL ativo fora do caso. Equivalência binária integral não declarada. [ADR 026](../decisions/decisoes.md#adr-026--divergência-conhecida-do-r8-do-system-server) · [Prova](../../tasks/030-inicializacao-sessao.md#divergência-conhecida-do-r8) |
| SEC · Conscrypt e SHA-256 no bootstrap | Android 15 de 16 KiB e Aether com APEX 0004 | Conscrypt Java e JNI upstream. BoringSSL upstream recompilada para a ABI hospedada e admitida por SHA-256. | Mesmo vetor SHA-256 via AndroidOpenSSL. O Android executou o autoteste dos módulos original e recompilado e rejeitou a cópia corrompida. A admissão hospedada recusou o hash divergente. | Equivalência do digest no recorte. Autoteste observado, com TLS, chaves e certificação fora do escopo dessa prova. [AET-031](../../tasks/031-activity-headless.md#build-upstream-com-verificação-de-integridade) |
| FWK, SVC · Transporte exigido pela Activity | Android 15 ARM64 16 KiB e Aether com APEX 0004 | Trace Binder e AIDL da Activity. Mesmo DEX e ELF no Binder Probe, com `strace` no Android e trace no Aether | O Android abre `/dev/binder`, encontra `activity`, responde ao ping e retorna ausência no controle. O Aether usa os mesmos DEX e JNI e registra o mesmo oráculo com Service Manager original e um provedor de prova separado, cujo ping é respondido pelo Binder upstream. | Descoberta, ausência e ping demonstrados. A prova do Aether exercita o contrato de transporte; os contratos funcionais de Activity Manager, pacote, recursos e callbacks seguem no M05. [AET-028](../../tasks/028-inventario-framework.md) · [AET-029](../../tasks/029-binder-transacao.md) |
| FWK, HW · APKs visuais próprios | Android 15 de 16 KiB, SDK 35 | Hello, Counter, Input e Layout | Texto, cliques, valores distintos em duas tarefas Counter, preservação do estado ao voltar, digitação e scroll | Verificado no Android. Janela e isolamento de sessões ainda sem prova no Aether. [AET-069](../../tasks/069-fixture-visual-probe.md) |
| FWK, HW · Renderizador original das janelas | Android 15 de 16 KiB (API 35) e Aether em QuickCore | Render Probe próprio, HWUI original, OpenGL ES sobre ANGLE, `AHardwareBuffer` e imagem EGL | 18 resultados: bitmap `HARDWARE`, `HardwareBuffer`, `TextureView`, `SurfaceView`, `PixelCopy`, desfoque, sombra e `RuntimeShader` | 18 iguais. Janela principal em RGB 565 por software recusada. [AET-194](../../tasks/194-renderizador-original.md) |
| RUN, HW · APK Flutter próprio em release | macOS ARM64, QuickCore | Engine 3.47.9, Dart AOT, Impeller em OpenGL ES sobre ANGLE | Quadro inicial, cliques contados pelo Dart, mudança de tamanho, fechamento e reabertura | Demonstrado em QuickCore. Sem comparação com Android e sem textura externa. [AET-050](../../tasks/050-flutter-apk-release.md) |
| FWK, SVC, HW · APK próprio | macOS ARM64, fixture de Activity | APK, DEX, recursos e bibliotecas exigidas | Serviço mínimo, ordem dos callbacks, janela e entrada | Planejado |
| ENV · Inventário de APK | macOS ARM64, APK próprio, inspeção estática | ZIP, manifesto binário, DEX e bibliotecas por ABI | Pacote, Activity inicial, DEX, ABIs e rejeição de ZIP truncado, duplicado, com caminho inválido ou acima dos limites | Inspeção verificada na fixture. Assinatura do APK não verificada. [AET-020](../../tasks/020-inventario-apk.md) |
| BIN, RUN, ENV · Diagnóstico | macOS ARM64, inspeção e execução controlada | Formato, ABI, alinhamento e dependências declaradas | Falha localizada por etapa, símbolo ou contrato | Verificados truncamento, ABI errada e alinhamento de 4 KiB antes do mapeamento. `SIGTRAP` no filho foi reportado pela CLI com saída 5. Diferencial: o Android também recusa essas entradas; para o ELF de 4 KiB, durante o dlopen, com diagnóstico de DT_HASH/DT_GNU_HASH ausente. [AET-003](../../tasks/003-validacao-cli.md) · [AET-005](../../tasks/005-suite-diferencial.md) |
| ENV, SEC · Fluxo de desenvolvimento | macOS ARM64, sessão ADB autorizada e APK Flutter de debug | ABI do app e conjunto de comandos da versão testada do SDK | Descoberta, instalação, logs, `flutter run`, hot reload, DevTools, reset e revogação, sem modificar o SDK. Ciclo medido contra o Android Emulator | Dependente de provas futuras. [M10](../roadmap/roadmap.md#provas-incrementais) |
| ENV, SEC · Container AET e instalação | macOS ARM64, APK próprio assinado | Assinatura v2/v3, layout e manifest do container | Instalação transacional, atualização com o mesmo signatário, dados preservados, remoção e recuperação após interrupção | Planejado. [M09](../roadmap/roadmap.md#provas-incrementais) · [ADR 009](../decisions/decisoes.md#adr-009--container-de-aplicativo-aet-e-integração-com-o-host) |
| ENV, SEC · Importação de distribuições GApps | macOS ARM64, ZIP trazido pelo usuário | Assinatura v2/v3 de cada APK | Inventário, plano, instalação em grupo e reversão, sem privilégio de sistema | Planejado. Open GApps só inspecionado. [Levantamento](../research/distribuicoes-gapps.md) · [ADR 115](../decisions/decisoes.md#adr-115--importação-de-distribuições-gapps) |
| AET-231 · Originais do Google | `0.23.53+211` counter-audit, laboratório, 27/12/2026 | Play Store 82921510, Drive 212668145 e Gmail 63090659, obtidos íntegros | Hash, v2/v3 e exame estático aceitos nos três. A Play Store abre até a tela de entrada, sem conta. | **Play Store: só a tela de entrada**, uma execução confirmada por foto ([evidência](../../tasks/evidencias/234/README.md)). Login, catálogo e download não testados. **Drive não abre**, para nas bibliotecas de 4 KiB ([AET-236](../../tasks/236-bibliotecas-4k-sem-extracao.md)), Gmail não instalado. [Evidência](../../tasks/evidencias/231/README.md) |
| AET-234 · Contratos da Play Store | counter-audit, laboratório, 27/12/2026 | Play Store 82921510 com microG 0.3.19 | Provedor em qualquer processo do app, `canRunHere`, `getStableDisplaySize`, `MATCH_FACTORY_ONLY`, `MATCH_ANY_USER` recusado com `SecurityException`, arquivo público do sistema entre apps | Testes de unidade e uma execução real. **Limite:** `MATCH_APEX` é aceito, mas os APEX não são listados. Falta comparar com o Android de referência. [Evidência](../../tasks/evidencias/234/README.md) |
| AET-234 e AET-236 · Drive original | counter-audit, laboratório, 27/12/2026 | Drive 212668145 com microG 0.3.19 e Companion | Concessão de URI na ordem do Android, visibilidade com host e caminho em consulta por tipo, bibliotecas ELF de 4 KiB próprias e do microG no linker convidado | Sem conta, pede uma e abre a tela de login. Com conta, autentica e lista os arquivos com miniaturas, em duas execuções. Abrir, enviar e editar arquivo não foram testados ([evidência](../../tasks/evidencias/236/README.md)). |
| AET-235 · Gmail original | counter-audit, laboratório, 27/12/2026 | Gmail 63090659 com microG 0.3.19 e Companion | Assinatura v3.1 com rotação e capacidades, componente próprio que encerra o app, filtro resolvido, documento na tarefa existente | **Caixa de entrada aberta com a conta.** Primeira vez completa numa só sessão, da apresentação à caixa. Sem comparação com o Android de referência. [Evidência](../../tasks/evidencias/235/README.md) |
| PLAT · Integração com o macOS | macOS ARM64, Aether.app | Tipos `.apk` e `.aet` no Launch Services | Confirmação de instalação, `.aet` como pacote, duplo clique e launcher opcional | Planejado. [AET-077](../../tasks/077-tipos-e-instalador-macos.md) |
| ENV · Ambientes e automação headless | macOS ARM64, CLI e runner de CI | — | Ambientes descartáveis sem resíduos, reutilizáveis isolados e testes Flutter com status estável | Planejado. [AET-082](../../tasks/082-ambientes-de-execucao.md) · [AET-089](../../tasks/089-testes-flutter-e-ci.md) |
| SEC · APKs de terceiros | macOS ARM64, runner distribuído a validar | Admissão de artefatos sujeita ao perfil | Identidade e negação efetiva de acesso a recursos | Fora do recorte inicial |
| SEC, PLAT · Publicação de código sob Hardened Runtime | macOS 27.0 ARM64, ad hoc, SIP ativo, nove perfis temporários, com e sem App Sandbox | Página RX do Native Probe por cópia anônima, `MAP_JIT`, alias, memória compartilhada, arquivo e Mach-O assinado | Retorno 42 com `MAP_JIT` e `allow-jit`, com Mach-O e `disable-library-validation` e com o controle `allow-unsigned-executable-memory`. Os demais perfis foram negados por assinatura, `EINVAL` ou `EPERM`. O bootstrap Bionic passou só no controle. | Verificada em fixture isolada. O runtime continua sem Hardened Runtime. Developer ID e notarização sem prova. [AET-092](../../tasks/092-publicacao-codigo-hardened-runtime.md) |
| SEC, PLAT · Publicação por MAP_JIT (experimental) | macOS 27.0 ARM64, ad hoc, SIP ativo, recurso `jit-publication` desligado por padrão, perfis com e sem App Sandbox | Fixtures ELF (segmentos, relocações, RELRO, imports, x18) e bootstrap Bionic completo, por cópia e por `MAP_JIT` | Contratos funcionais passaram nas duas variantes sob HR + App Sandbox + `allow-jit`, com falha fechada e diagnóstica sem o entitlement; suíte diferencial com as 72 classificações esperadas. Representação separa kernel `rwx`, mecanismo e efetivo `r-x` por thread. Validação de segurança do W^X por thread **incompleta e inconclusiva**. | Experimental, não promovido. Contenção de código não confiável depende da [AET-038](../../tasks/038-isolamento-arquivos-e-rede.md). [AET-093](../../tasks/093-publicacao-jit-experimental.md) · [SIGBUS na thread publicadora, 500/500 rodadas](../../tasks/117-diagnostico-teste-map-jit.md#verificação-no-processo-publicador) |
| SEC, PLAT · App Sandbox do runner | macOS 27.0 ARM64, ad hoc em bundle, SIP ativo | Native Probe ELF ARM64 de 16 KiB lido dos recursos do bundle | Retorno 42 e liberação com App Sandbox, `EPERM` na abertura externa pelo filho. Hardened Runtime negou execução ao primeiro fetch. | Verificada para a fixture própria. Acessos do convidado e perfil distribuído aguardam prova. [AET-037](../../tasks/037-perfil-runner-macos.md) |
| BIN, LNX, HW · Porte Windows | Arquitetura e ABI por definir | A definir | A definir | Adiado |

Para cada resultado novo, registrar separadamente:

- Revisão do Aether, backend, versão do host e configuração de assinatura quando relevante.
- Contrato, fixture e suas características, como ABI, alinhamento, APIs chamadas, nível de API de referência e `minSdkVersion`/`targetSdkVersion` quando aplicáveis.
- Revisões upstream, variante de build, hashes dos componentes e dependências relevantes.
- Capacidade efetivamente implementada e seu recorte, evidências binárias, evidências comportamentais, limitações, passos de reprodução e resultado observado.

A aprovação de uma dimensão não implica aprovação das demais. Um símbolo visível é evidência binária. A equivalência de retorno, erro e efeitos exige outra evidência.

BIN/LNX · TLS inicial observado em duas threads. No linker real, o observador confirmou o valor instalado ao alcançar getpid. A conclusão cobre este perfil e a revisão fixada. [AET-014](../../tasks/014-tls-e-registros.md)

BIN/LNX · Na AET-090, o stub da convenção TLV passou a ser a estratégia de produção. A janela de duas threads e o prefixo real do linker repetiram as observações da AET-014, e o custo por leitura caiu de 11.9 ns para 1.95 ns. [AET-090](../../tasks/090-otimizacao-tls.md#resultados)

BIN · `DT_INIT_ARRAY` e `DT_FINI_ARRAY` com uma dependência folha. Ordem dos inicializadores, argumentos do processo, finalizadores em ordem inversa e liberação equivalentes ao Android 15. A dependência ausente é recusada sem inicialização. `DT_INIT`, `DT_FINI` e `DT_PREINIT_ARRAY` continuam recusados. [AET-068](../../tasks/068-ciclo-de-bibliotecas-elf.md)

LNX · Memória anônima do convidado por syscalls Linux: `mmap` privado com e sem `MAP_FIXED`, `mprotect`, `munmap`, `mremap` para destino fixo e `prctl(PR_SET_VMA)`, com página de 16 KiB. Retorno, `errno` e proteção efetiva equivalentes ao Android 15 em quatro roteiros. RWX e execução acrescentada são negados com `EACCES`, como diferença registrada. O linker original sela o RELRO e alterna dados R/RW, com proteção efetiva confirmada pelo Mach VM. A prova de arquivo RX executa ARM64 após fechar o descritor. [AET-015](../../tasks/015-contratos-linux-memoria.md#resultado-parcial)

BIN/LNX · Os acessos explícitos de x18 no linker e na libc pinados usam uma célula por thread. A fixture SCS auditada é recusada no Aether. Seu controle comum é equivalente. [AET-091](../../tasks/091-x18-e-shadow-call-stack.md)

LNX · A thread inicial retorna o mesmo TID em set_tid_address e gettid, com substituição do registro e célula intacta. O linker usa essa identidade durante todo o bootstrap. A política de R/RW e RELRO para sua imagem tem teste local de proteção efetiva. [Identidade](../../tasks/016-sincronizacao-e-identidade.md) · [Memória](../../tasks/015-contratos-linux-memoria.md)

LNX · A referência confirma a vida útil do mmap de dados após close, cópia na escrita para MAP_PRIVATE|MAP_FIXED e a recusa de escrita em MAP_SHARED de arquivo somente leitura. A prova de threads confirma identidade, futex e término. O linker obtém entropia, configura sinais e encerra a fixture original. A sequência SCS auditada é recusada antes do mapeamento, com controle equivalente. [Memória](../../tasks/015-contratos-linux-memoria.md) · [Threads](../../tasks/016-sincronizacao-e-identidade.md) · [x18](../../tasks/091-x18-e-shadow-call-stack.md)

LNX · Recursos do processo de prova. `O_PATH`, aliases, metadados, leitura concorrente com cursores independentes, fechamento e relógio monotônico conferidos no diferencial. O linker usa um snapshot de arquivos e propriedades da mesma referência, com SHA-256 conferido. [AET-067](../../tasks/067-system-probe-recursos.md)

LNX · [G11.17 dispositivos virtuais](../../tasks/evidencias/169/hibrido-g11.md#g1117--reconectores-e-metadados-dos-dispositivos-virtuais-2112-investigação-e-plano). fstat/fstatat/readlink de urandom/null, leitura urandom e EOF null aprovados no host ARM64, modo projetado somente leitura. EntropyMixer Android 15 r1 próprio atualiza semente no boot e shutdown sem erro de leitura e recusa escrita. Caso diferencial compilado, Android de referência ainda não executado.

LNX · Relógio de CPU do processo. O DEX Probe usou o `svc` do vDSO no Android. A fixture com o Bionic original exercitou o fallback no Aether e confirmou retorno, `EFAULT`, avanço do relógio e retomada após SIGSEGV entre consultas. [AET-019](../../tasks/019-syscall-direta.md)

LNX · Relógios no perfil ART. A mesma fixture ARM64 confirmou estrutura de 16 bytes, sentinelas e `EFAULT` nos IDs Linux 0, 1, 2, 3, 6 e 7 no Aether e no Android. O identificador inválido da fixture devolveu `EINVAL` no Android e encerrou o worker Aether com diagnóstico de syscall pendente. Os custos e a atribuição pelo chamador foram medidos à parte. [AET-096](../../tasks/096-clock-gettime.md#custo-e-atribuição-observados)

LNX · Correção do perfil de relógios. Na nova fixture diferencial, IDs inválidos retornaram `EINVAL` antes da consulta ao ponteiro de saída. Uma syscall fora do perfil continuou a interromper o worker com diagnóstico e status 3. [AET-096](../../tasks/096-clock-gettime.md#contrato-do-identificador-inválido)

PLAT, RUN · Referência física complementar. No S21 Ultra com Android 15 e páginas de 4 KiB, o ART original executou os quatro DEX interpretados. Os ELFs de relógio, futex e ARM64 alinhados a 16 KiB também executaram. O ART da APEX 0004 carregado em espaço de usuário interrompeu a inicialização na guarda da arena de 16 KiB. [Provas e medições do S21](../engineering/referencia-fisica-s21.md)

Android · Compositor Binder headless. O ELF de conexão obteve um objeto `ISurfaceComposerClient` do SurfaceFlinger original e da autoridade Rust. O controle de sessão confirmou identidade, registro do listener, estado inicial real, confirmação, retirada do display e remoção do listener. O InputManager original concluiu seu construtor no boot diagnóstico. [AET-030](../../tasks/030-inicializacao-sessao.md#compositor-binder-headless)

LNX · Encerramento Unix utilizado pelo InputTracer. O mesmo ELF verificou o estado de um socket desconectado depois de `shutdown` em ambos os hosts, a prontidão no `poll` e os erros de descritor e de direção. O fechamento de escrita em stream conectado preservou a leitura da resposta e notificou EOF ao peer. [AET-030](../../tasks/030-inicializacao-sessao.md#encerramento-de-socket-no-inputtracer)

LNX · Par Unix por pacote do InputManager. O mesmo ELF confirmou comunicação bidirecional, fronteiras, truncamento, espera, prontidão e fechamento no Android e no Aether. O transporte Darwin aceita a transferência autorizada de arquivos regulares de leitura dentro da sessão. A prova do SystemServer criou o receptor com o JNI original de `InputEventReceiver`. [AET-030](../../tasks/030-inicializacao-sessao.md#par-de-sockets-unix-por-pacote)

LNX · Crescimento anônimo por `mremap`. O roteiro em ambas as plataformas confirma extensão no endereço original, mudança quando a página seguinte está ocupada, conteúdo e proteção preservados, páginas novas zeradas e os erros de origem desalinhada, desmapeada ou com proteções distintas. O SystemServer executou esse contrato ao ampliar o vetor `atexit` do Bionic. [AET-030](../../tasks/030-inicializacao-sessao.md#crescimento-anônimo-do-bionic-e-entrada-no-jni)

LNX · Sinais AArch64. A falha por endereço nulo entrega SIGSEGV na pilha alternativa, com máscara e contexto observados. A edição do PC e x0 permite retornar 42 nos dois hosts. O caso sem handler termina por SIGSEGV. A entrega dentro das pontes e a distinção histórica entre SIGBUS e SIGSEGV seguem registradas no perfil. [AET-017](../../tasks/017-sinais-e-contexto.md). A tabela atômica por worker foi validada com 512 janelas, remoção parcial e reutilização concorrente. O diferencial de contexto de sinais passou. [AET-030](../../tasks/030-inicializacao-sessao.md#capacidade-das-faixas-executáveis)


BIN/LNX · Namespaces Bionic. A fixture resolve dois ELF de mesmo SONAME para 7 e 35, rejeita símbolo oculto e o caminho do outro namespace, e termina com 42 nos dois ambientes. [AET-013](../../tasks/013-namespaces-linker.md)

ENV · O `doctor` classifica estrutura ZIP/manifesto, cabeçalho DEX e layout ARM64 verificáveis, incompatibilidades e condições indeterminadas. [AET-021](../../tasks/021-diagnostico-doctor.md)

## Implementações no bootstrap do Activity Manager

| Contrato | Classe | Evidência e alcance |
| --- | --- | --- |
| Espera por descritores na thread do Looper | NATIVE | Darwin fornece pipe, poll e kqueue. A tradução de eventos epoll pertence a Linux. [Looper](../../src/subsystems/linux/epoll.rs) |
| Observador de arquivo regular privado | HYBRID | Filas do convidado alimentadas pelas operações mediadas de abrir e fechar, com prontidão por pipe Darwin. IN_IGNORED, FIONREAD, poll e epoll comparados no mesmo ELF. Em diretórios privados com escrita mediada, nomes, cookies e cancelamento entre threads também coincidiram. Duas sessões observaram o mesmo caminho com filas independentes. [Diferencial](../../tasks/030-inicializacao-sessao.md#primeiros-contratos-de-inotify) |
| Regras de IntentFirewall e consumo de FileObserver | UPSTREAM | Classes e JNI do perfil Android. O parser carregou uma regra de Activity da fixture privada em modo 0600. O construtor instalou a marca e devolveu o controle ao Activity Manager. RuleObserver e FirewallHandler recarregaram a regra após dois movimentos. O teste de decisão de permitir e negar depende do PackageManagerInternal. |
| Consulta Binder local, identidade e descoberta de serviços | HYBRID | Service Manager e libbinder upstream, mediação em Rust, transporte e processos do host. A fixture provou a recuperação de referência e duas transações concorrentes. |
| Memória global e geometria ext4 de /data/system | STATIC_FIXTURE | Bytes de /proc/meminfo e de statfs coletados no Android. O perfil de diagnóstico projeta o volume somente leitura. |
| Leitura dinâmica de /proc/meminfo, espaço do volume e contabilidade por processo | UNIMPLEMENTED | MemTotal dinâmico, smaps, coleta de CPU e estatísticas reais de uso e espaço livre ainda exigem contratos e diferenciais. Os 100 ticks/s do perfil só fixam a unidade. |
| Monitores BPF e PSI, medidores de energia | UPSTREAM_FALLBACK | OomConnection, LowMemDetector e BatteryStats trataram a indisponibilidade. Pressão real por processo e leituras do HAL seguem sem implementação. |
| Estado gravável por sessão | HYBRID | O Property Service grava valores admitidos em uma área privada. Um diretório privado admite escrita, remoção e renomeação por descritores locais e política da sessão. A montagem geral de dados e a sua geometria dinâmica continuam pendentes. |
| Entrega incremental | UPSTREAM_FALLBACK | service.incremental e libincfs da imagem seguiram o caminho de indisponibilidade. A referência reportou ausência da feature e do serviço. Instalação incremental permanece fora da capacidade demonstrada. |
| Posicionamento de threads por cpuset | HYBRID | Como na referência, o cpuset contém todos os processadores e não restringe nada. O worker aplica o resto do perfil à thread pedida. O Darwin não tem máscara pública de processadores. [ADR 021](../decisions/decisoes.md#revisão-grupo-e-cpuset-entre-threads) |
| Bloqueios parciais internos do PowerManager | HYBRID | Contagem Java upstream e nomes por participante. IOKit fornece repouso ocioso por asserção da autoridade. Duas sessões, revogação por morte e timeout conferidos em pmset. [Prova](../../tasks/030-inicializacao-sessao.md#bloqueios-parciais-do-powermanager) |
| Power HAL no perfil headless | HYBRID | A consulta AIDL e o cliente HIDL 1.0 encontram ausência. O JNI mantém a referência Java e devolve indisponibilidade dos modos de energia. A posse de autosuspend usa a mesma asserção IOKit e permanece independente dos nomes. [AET-030](../../tasks/030-inicializacao-sessao.md#inicialização-de-energia-e-dependência-do-display-padrão) |
| Inventário APEX e HALs | HYBRID | O contrato APEX cobre o ART 0004 e seu arquivo. Inventário completo pendente. Os APEX r1 de permission, extservices e adservices foram montados e assinados no Mac com payload idêntico ao de referência, e o SystemServer original os varre pela projeção verificada. [Montagem](../../tests/fixtures/aosp-profile/README.md#montagem-local-dos-apex) O serviço Java PowerStats e o proxy Memtrack alcançaram o registro no perfil de prova. O fornecimento de telemetria de hardware segue pendente. |
| Display lógico privado | HYBRID | Métricas e identidade por sessão, autoridade exclusiva, SELinux e revogação verificados. O DisplayManager inicializou ColorSpace com o código Skia original e publicou seu serviço Binder. Um segundo processo observou a remoção após SIGKILL. O Looper do adaptador aceitou um leitor do pipe de revogação por sessão. O DisplayDeviceRepository observou FLAG_TRUSTED e o mapper atribuiu o display 0 ao grupo 0. Uma revogação do compositor chegou à MessageQueue e removeu o dispositivo com o worker vivo. O SystemServer concluiu a fase 100. O consumo pelo WindowManager permanece em aberto. [AET-030](../../tasks/030-inicializacao-sessao.md#display-lógico-privado) |
| Integridade persistente do ambiente | HYBRID | A autoridade do compositor verifica objetos e manifesto. O cálculo de fs-verity coincide com a biblioteca da imagem em oito casos. O UserManager original selou dois cadastros e duas reservas. Um novo worker leu o cadastro após SIGKILL da sessão anterior. [Prova](../../tasks/030-inicializacao-sessao.md#integridade-persistente) |
| Varredura de pacotes pelo PackageManager | HYBRID | O iterador de diretório só enumera arquivos admitidos. O código original de IncFS, NativeLibraryHelper e libandroidfw inspecionou o APEX do ART e o APK de plataforma. Com o perfil AOSP e os três APEX de papel, o PackageManager varre 12 pacotes no perfil original e 14 com SettingsProvider e Shell, e resolve os papéis obrigatórios. Com o `installd` em Rust, prepara os dados dos pacotes e publica o serviço `package`, ainda não consultado por outro processo. [Prova](../../tasks/030-inicializacao-sessao.md#packagemanager-com-o-perfil-aosp) |
| Configurações do PackageManager | HYBRID | O código original grava `packages.xml`, `package-restrictions.xml` e `packages.list`, e uma nova sessão os reconhece. Os dois primeiros e suas reservas ficam no armazém de integridade do ambiente. O rótulo de criação segue a política da imagem. O estado das permissões de runtime não é preservado. [Prova](../../tasks/030-inicializacao-sessao.md#configurações-do-packagemanager) |
| Dados de app pelo `installd` | NATIVE | Porta em Rust de seis métodos que o boot chama, registrada pelo Service Manager original. Diretórios, donos, modos e rótulos coincidem com a listagem da referência. Dono e rótulo ficam num registro do hospedeiro e ainda não são visíveis aos processos convidados. [Prova](../../tasks/121-installd-rust.md#resultado) |
| Encerramento por falta de memória pelo `lmkd` | NATIVE | Serviço em Rust que atende aos comandos do protocolo r1. Protocolo, seleção da vítima e avisos coincidem com o original em 103 linhas. A medida de pressão é a do macOS, e o momento de encerrar não é equivalente. Nenhum app real foi encerrado ainda. [Prova](../../tasks/122-lmkd-rust.md#resultado) |
| Retirada da cena privada | NATIVE | [Pai e filho liberados e revogação concorrente](../../tasks/130-consolidacao-qgk.md#compositor--espera-por-revogação). O compositor aguarda Binder e retirada do display. A apresentação e a autoridade integral de janelas seguem abertas. |
| Topologia de áudio sem HAL | NATIVE | Contagem sem filtro de portas e conexões pelo cliente Android original. [Consultas e limitações](../../tasks/130-consolidacao-qgk.md#checkpoint-4--inspect-e-política-de-áudio). [Negativas de DEVICE_NONE no AVD e no Mac](../../tasks/130-consolidacao-qgk.md#diferencial-sem-saída-de-áudio). Sem reprodução ou captura. |
| Bateria e carregador | NATIVE | HAL em Rust sobre o IOKit, que atende ao `BatteryService` original. Catorze respostas comparadas com a referência, três com diferença listada. Temperatura, tecnologia e capacidade em µAh ficam ausentes. [Observador sob demanda](../../tasks/130-consolidacao-qgk.md#checkpoint-3--observador-de-energia-sob-demanda). [Prova](../../tasks/124-hal-bateria-rust.md#resultado) |
| Inicialização do SettingsProvider | HYBRID | APK do AOSP com SQLite e MemoryIntArray originais sobre arquivos privados e ashmem do Aether. O provedor inicializou o usuário 0. Compartilhamento entre workers e persistência do provedor entre sessões seguem em validação. [AET-030](../../tasks/030-inicializacao-sessao.md#settingsprovider-shell-e-deviceconfig) |
| Inicialização do DeviceConfig | UPSTREAM | O JAR do AVD API 35 de 16 KiB é conferido por SHA-256 e entra no classpath do SystemServer. A classe original inicia antes de HintManager e RoleManager. Operações de leitura e escrita por outros processos seguem em validação. [AET-030](../../tasks/030-inicializacao-sessao.md#settingsprovider-shell-e-deviceconfig) |
| Inicialização do HintManager | UPSTREAM | O JNI r1 liga ao controlador Power original do AVD. Na sessão headless, o HAL está ausente. O SystemServer conclui o início do HintManager e o RoleManager inicia. As sessões ADPF do AVD e seus efeitos ainda precisam de prova no Mac. [AET-030](../../tasks/030-inicializacao-sessao.md#hintmanager-no-perfil-headless) |
| Inicialização do VibratorManager | UPSTREAM | O JNI e as bibliotecas do Android iniciam o serviço headless sem o HAL de vibração. O boot ultrapassa DynamicSystemService e chega ao AlarmManager. IDs de vibração, chamadas de cliente e efeitos no Mac seguem em validação. [AET-030](../../tasks/030-inicializacao-sessao.md#vibratormanager-e-chegada-ao-alarmmanager) |
| Permissão de despertar via timerfd | HYBRID | O kernel Android exige CAP_WAKE_ALARM. O AVD sem a capacidade e o worker do Mac recusam os relógios de despertar com EPERM. A fixture preserva o timer monotônico e EINVAL para flags inválidos. O boot usa o JNI de alarmes original e alcança SystemClockTime. Agendamento, cancelamento e despertar seguem em aberto. [AET-030](../../tasks/030-inicializacao-sessao.md#alarmmanager-sem-permissão-de-despertar) |
| Inicialização do relógio do sistema | UPSTREAM | JNI r1 de SystemClockTime com leitura do relógio civil existente. AlarmManager concluiu o início e alcançou InputManager sem pedir alteração da hora. Ajustes de relógio e RTC seguem fora da prova. [AET-030](../../tasks/030-inicializacao-sessao.md#systemclocktime-e-chegada-ao-inputmanager) |
| Diretório de dispositivos da sessão headless | HYBRID | O SystemServer autentica a concessão privada de `/dev` e observa criação e remoção via inotify. O mesmo ELF conferiu a identidade e a máscara no Android. A fixture no Mac confirmou `/dev/input` ausente, proteção do diretório de apoio e recusa para outro papel. Integração com o EventHub em andamento. [ADR 030](../decisions/decisoes.md#adr-030--raiz-de-dispositivos-privada-no-m05) |
| Pipe de despertar do EventHub | HOST | Pipe nativo do Darwin com modo não bloqueante por ponta e leitura e escrita verificadas pelo mesmo ELF no Android. O diferencial conferiu prontidão por EPOLLIN, EAGAIN, EBADF e EPIPE com SIGPIPE ignorado. O bloqueio de repouso do perfil headless foi verificado em uma fixture separada. [AET-030](../../tasks/030-inicializacao-sessao.md#systemclocktime-e-chegada-ao-inputmanager) |
| Construtor, notificação e destrutor do EventHub | UPSTREAM | O mesmo ELF usou o `libinputreader.so` original e encontrou o teclado virtual nos dois ambientes. No Mac, a asserção apareceu após `wake()` e foi liberada pelo destrutor. A execução do leitor na sessão do InputManager continua em andamento. [AET-030](../../tasks/030-inicializacao-sessao.md#systemclocktime-e-chegada-ao-inputmanager) |
| Autoridade de pacotes do perfil experimental | UPSTREAM | O verificador Android reconheceu o certificado comum da plataforma e de ExtShared, rejeitou DEX adulterado e recusou a capacidade de assinatura entre autoridades. A concessão pelo SystemServer hospedado está pendente. [Prova](../../tasks/030-inicializacao-sessao.md#perfil-experimental-de-pacotes-aosp) |
| Filtros do PackageManager | STATIC_FIXTURE | O SystemServer consumiu a área Bionic de 128 KiB da imagem API 35 após autorização SELinux. A validação upstream dos filtros avançou até a criação do UserManager. [AET-030](../../tasks/030-inicializacao-sessao.md#fase-100-e-inicialização-do-packagemanager) |
| Estado estável do display | HYBRID | AtomicFile e o serializador ABX originais, nomes concedidos por sessão, sincronização e rename Darwin. Android decodificou o arquivo hospedado com 1080 × 2400. [Prova](../../tasks/030-inicializacao-sessao.md#estado-estável-do-display) |
| IVold da sessão | HYBRID | AIDL original, SID do SystemServer e limpeza de buffers sensíveis. Listener, monitor, políticas CE, checkpoint e manutenção sem dispositivos elegíveis. FBE, OTA e partições fora do perfil. [AET-126](../../tasks/126-vold-rust.md) |
| NetworkStats | HYBRID | JNI original de BpfMap e [consulta de tags](../../tasks/030-inicializacao-sessao.md#identidade-dos-sockets-e-networkstats) no perfil seletivo. Duplicação e último fechamento medidos separadamente no Darwin e no AVD. [Controle privado](../../tasks/030-inicializacao-sessao.md#controle-privado-do-inetd) com configuração, regras inativas e permissões por appId. Sem IP. Darwin mediu TCP local e TrafficStats não teve o mesmo delta. Sem equivalência por UID. [AET-030](../../tasks/030-inicializacao-sessao.md#networkstats-e-contabilização-no-darwin) |
| Descoberta do provedor fused | UPSTREAM | [APK r1 assinado localmente e selecionado pelo ServiceWatcher](../../tasks/030-inicializacao-sessao.md#provedor-de-localização-e-alimentação-externa). Sem prova de posição. |
| Interação sob alimentação externa | HYBRID | [PowerManager e libgui](../../tasks/030-inicializacao-sessao.md#provedor-de-localização-e-alimentação-externa) enviam a notificação ao compositor a 60 Hz. Sem HAL de boost. |
| PackageManager e ActivityManager | UPSTREAM | [Descoberta de ModuleMetadata AOSP, UID e 20 eventos até o retorno da fase 550](../../tasks/030-inicializacao-sessao.md#catálogo-de-módulos-e-entrada-na-fase-550). Sem equivalência do catálogo Google. |
| INetd sem IP | HYBRID | [Alerta global indisponível e permissões por UID](../decisions/decisoes.md#adr-033--inetd-privado-por-ambiente). Sem tráfego, quota ou aplicação demonstrada em rede IP. |
| Rede dos apps | HYBRID | [Conexão TCP e UDP de saída entregue pelo supervisor](../decisions/decisoes.md#adr-106--rede-dos-apps-por-conexões-entregues-pelo-supervisor), DNS do macOS e estado da rede. `0.23.42+200`: [116 de 117 respostas iguais ao Android 15](../../tasks/evidencias/204/README.md), com servidor só dentro do próprio processo. TCP sobre IPv4 provado com app real. Sem escuta, multicast ou comparação diferencial. [AET-204](../../tasks/204-rede-dos-apps.md) |
| Fase 500 e estado de staging | HYBRID | [JNI HDR e modo de demonstração originais, 18 eventos e continuação](../../tasks/030-inicializacao-sessao.md#saída-da-fase-500). ENOENT sem partição metadata. Sem suporte declarado a instalação staged. |
| GateKeeper sem credencial | HYBRID | [Descoberta Binder por domínio e consulta restrita ao perfil vazio](../../tasks/030-inicializacao-sessao.md#gatekeeper-e-serviços-modulares). Sem cadastro, verificação de credenciais ou atestação. |
| Serviços modulares do SystemServer | UPSTREAM | [Prefetch original e verificação por carregador](../../tests/differential/README.md#serviços-após-a-política-de-áudio). JARs de referência para diagnóstico. |
| AudioSystem e AudioService | UPSTREAM | [JNI seletivo r1 e cliente verificado](../../tasks/030-inicializacao-sessao.md#cliente-de-política-de-áudio). O construtor avança pelos dois registros. A sessão configura [ISoundDose e libera o callback](../../tasks/030-inicializacao-sessao.md#controle-de-exposição-sonora). Entrega de callbacks, dispositivos e fluxos não validados. |
| IAudioPolicyService | HYBRID | [ADR 037 e prova no SystemServer](../../tasks/030-inicializacao-sessao.md#política-de-áudio-do-ambiente). Onze estratégias idênticas no Parcel do AVD. Registros e revogação observados em dois nós. Sem HAL, NO_INIT nos parâmetros, rota de voz vazia e limites públicos ainda não inicializados. Sem equivalência de dispositivos ou controle de volume. |
| ServiceConnectivityResources | UPSTREAM | [APK r1](../../tasks/030-inicializacao-sessao.md#serviceconnectivityresources-do-aosp-r1) com assinatura de fixture no [APEX seletivo](../../tasks/030-inicializacao-sessao.md#apex-seletivo-de-conectividade-e-descoberta-hospedada). Os 54 IDs e nomes coincidem com o AVD. Descoberta pelo PackageManager e consumo no construtor original demonstrados até a publicação de connectivity. O teste estrito de rede reprova por ENOSYS nos mapas de CLAT e portas. Sem equivalência do módulo integral. |
| IDnsResolver | HYBRID | [Descoberta e isAlive](../../tasks/030-inicializacao-sessao.md#idnsresolver-no-netd-e-recursos-de-conectividade) no mesmo processo de INetd. Shell sem visibilidade no AVD e no Aether. Chamada positiva com identidade system_server medida no Aether. Sem resolução, configuração, cache, eventos ou concessão IP. |
| Classloader standalone | HYBRID | ART 0004, ZygoteInit seletivo e ClassLoaderFactory originais. Namespace e carga JNI de service-connectivity comparados com o AVD. CLAT pendente. [AET-030](../../tasks/030-inicializacao-sessao.md#pré-carga-seletiva-do-systemserver) |
| Registro INetd | HYBRID | Cliente original, visibilidade, registro, morte Binder e revogação. Sem concessões IP. [AET-127](../../tasks/127-netd-rust.md) |
| Horários de last-fstrim | HYBRID | ARM64 88 com dois horários explícitos no registro privado do SystemServer. Horários e três erros comparados com o AVD. A manutenção depende de IVold. [AET-030](../../tasks/030-inicializacao-sessao.md#registro-da-tentativa-de-manutenção) |
| Reabertura do ambiente e artd | HYBRID | Duas sessões preservaram a lista de pacotes. Na segunda, artd iniciou só para manutenção. ART 0004 selecionou o VDEX de ExtShared para verify e exigiu compilação para speed. Escrita de novos artefatos e execução AOT continuam abertas. [AET-030](../../tasks/030-inicializacao-sessao.md#provisionamento-e-reabertura-do-ambiente-art) |
| Sincronização de `/data/system` | HYBRID | Com projeção privada e volume da sessão, `fsync` e `fdatasync` usam os dois diretórios abertos. SQLite no AVD sincronizou o pai do journal. O Watchlist original produziu o mesmo esquema v2 com integridade verificada. Recuperação após perda de energia permanece sem prova. [AET-030](../../tasks/030-inicializacao-sessao.md#sincronização-do-diretório-do-watchlist) |
| Camadas lógicas do display privado | HYBRID | O compositor Rust mantém a cena e o cliente `libgui` original cria os contêineres e envia transações Binder. A prova compara hierarquia, geometria, visibilidade herdada e destruição. [AET-030](../../tasks/030-inicializacao-sessao.md#camadas-lógicas-do-windowmanager) |
| Apresentação e pixels do display privado | UNIMPLEMENTED | Apresentação e validação de pixels pertencem ao M06. |
| Activity e pacote | UNIMPLEMENTED | O bootstrap publicou activity_task. Publicação de activity, resolução autorizada no Package Manager da sessão e lançamento sob a identidade do APK continuam sem prova. |

O manifesto distingue a inspeção estática, os testes da referência, a execução hospedada e os controles diferenciais. [Resultados do bootstrap](../../tasks/evidencias/030-binder-system-server.tsv) · [Dependências da janela do APK](../../tasks/028-inventario-framework.md#janela-de-lançamento-e-encerramento)

**Custódia AES de LockSettings.** Android API 35 confirmou importação em software e restrição de finalidade para a chave da fixture. No M3, CryptoKit recuperou a chave protegida entre dois processos locais. Comparação do mesmo cliente Binder pendente na [AET-128](../../tasks/128-keystore-locksettings.md).

**AET-030, perfil com custódia.** Importação pelo cliente real, superchaves v2, IVold 44 sem FBE e primeira entrega no Looper observados no Mac. O diretório do JobStore preservou os horários do ensaio ARM64 no AVD e no volume local. A estabilidade de settings_secure.xml, as recusas de áudio, o processo do aplicativo e a recuperação criptográfica via IKeystoreOperation continuam abertos. [Sessão](../../tasks/030-inicializacao-sessao.md#jobstore-custódia-e-retorno-de-startservices)

**AET-030, sessão com instalador.** O [diferencial de alarmes](../../tasks/evidencias/030-binder-system-server.tsv) preserva EPERM para os relógios privilegiados e compara o temporizador de tempo decorrido desde a inicialização. A [variante JNI](../decisions/decisoes.md#adr-044--alarmes-da-sessão-sem-autorização-para-despertar-o-mac) mantém o AlarmThread ativo na sessão, sem permissão de despertar. A entrega após suspensão e a notificação de ajuste do relógio civil ainda precisam de provas. No Mac, o PackageInstaller original criou e rotulou o diretório temporário. A reserva de espaço usa F_PREALLOCATE sobre arquivo novo no volume privado. A [prova da primeira Activity](../engineering/primeira-activity.md) distingue escrita do APK, confirmação do pacote e execução.

**AET-030, integridade do APK.** Em [3d4ee249](../../tasks/evidencias/030-binder-system-server.tsv), ZIP, assinatura e integridade passaram para o Activity Probe com leitura compartilhada de um snapshot APFS e registro original de StrictJarFile. A prova cobre o estágio privado do instalador. A publicação e a execução continuam abertas. Em b8bfd8e7 o PackageInstaller retirou cinco órfãos pelo installd.

**AET-030, publicação.** Em [00f1f2c3](../../tasks/evidencias/030-binder-system-server.tsv), o SystemServer resolveu os prefixos relativos no convidado, mudou o caminho, aplicou os rótulos originais e validou o código no APK. O diretório DE do UID 10009 existe. A verificação ART falhou e o callback do instalador expirou.

**AET-030 e AET-031, instalação e resolução.** O [callback de instalação](../../tasks/evidencias/030-binder-system-server.tsv) identificou o pacote da fixture no M3. Na reabertura o PackageManager confirmou assinatura e UID 10009. O usuário bloqueado impede a resolução comum. No AVD 35 o cliente Binder recebeu autorização e o [ciclo completo](../engineering/primeira-activity.md) coincidiu com o lançamento via am. Falta demonstrar o mesmo ciclo no Mac.

### AET-030 · Processo da HOME e fontes

No macOS ARM64 com ART 0004, o ZygoteProcess de Android 15 r1 solicitou android:ui ao supervisor privado. O PID real entrou no ActivityThread, fez attach e recebeu o Parcel com fontMap. A transferência usa uma abertura Darwin somente leitura e restringe reenvio. Cobertura limitada à HOME do usuário de sistema. Permanecem em prova o desbloqueio e os callbacks da Activity Probe. [Resultados](../../tasks/evidencias/030-binder-system-server.tsv) · [ADR 046](../decisions/decisoes.md#adr-046--solicitação-de-processo-pelo-zygoteprocess-da-sessão)

### AET-030 · HWUI antes da Application

A HOME do sistema executou a configuração original da versão de compatibilidade de Canvas e chegou a ResourcesManager.applyConfigurationToResources no M3. O inventário inclui a abertura dinâmica de libandroid.so. O controle com a BoringSSL da imagem abortou e o módulo hospedado da AET-031 permitiu avançar com verificação ativa. Nenhum callback do APK ou frame apresentado é inferido desse registro. [Prova e limites](../../tasks/030-inicializacao-sessao.md#recursos-no-processo-da-home)

### AET-030 · Canal de eventos do compositor

O Choreographer nativo da HOME recebeu os dois descritores da BitTube e ultrapassou a inicialização em 17d6ea71. A entrega de pulsos pelo canal foi exercitada em teste unitário. A sessão falhou no pré-carregamento de EGL. Não há prova de apresentação nem de consumo de VSync pela Activity. [Evidências](../../tasks/evidencias/030-binder-system-server.tsv)

### AET-030 · Consulta de identidade do provedor

O próprio PID numérico usa stat e status do procfs privado. A linha Uid acompanha a identidade Binder ou a identidade padrão da sonda, como getuid. O perfil JNI expressa a consulta original por readProcFile e readProcLines de libandroid_runtime. A sonda de memória detectou a interceptação indevida de smaps_rollup na primeira versão. [Registro das execuções](../../tasks/evidencias/030-binder-system-server.tsv)

### AET-030 · Entrada em onCreate da HOME

O PID 23018 passou pela leitura do SettingsProvider em 20afdba0. A HOME original entrou em onCreate e falhou ao carregar um desenho vetorial no layout. A Activity Probe continua sem prova de execução no Mac. [Relatório](../engineering/primeira-activity.md)

A HOME chegou a handleResumeActivity em 8f14ae68. Em 1df275a8, com a conexão da SurfaceSession restrita ao PID, houve timeout e falha de nativeSetInputWindowInfo no servidor. A M00 passou. A execução do aplicativo de UID 10009 continua pendente.

Na sessão 69f97896 o compositor validou a projeção enviada pela libgui. O diferencial de SurfaceFlinger confirmou identidade estável e ID ausente nulo. A HOME expirou após a recusa de 0x40000002 no ActivityRecordInputSink. A M00 passou. Ver ADR 050 e evidências da AET-030.

Em 15f031f1 o canal de entrada da HOME atravessou Binder e o compositor criou a camada BLAST oculta. A prova [continua reprovada](../docs/engineering/primeira-activity.md#do-canal-de-entrada-ao-primeiro-desenho) em GraphicBufferMapper, sem pixels apresentados ou lançamento do UID 10009.

O mesmo ELF consultou getMaxAcquiredBufferCount no AVD e no perfil lógico de 60 Hz. Ambos retornaram 1. A execução 03a30311 ainda abortou em GraphicBufferMapper. A transferência de AHardwareBuffer foi exercitada somente no AVD.

O [experimento nativo](../engineering/primeira-activity.md#armazenamento-dos-pixels) comprovou leitura Metal sobre IOSurface e memória compartilhada no M3. A integração Android permanece aberta.

[Mapper Stable C](../../tests/differential/README.md#mapper-de-cpu-da-home) em carga direta da sonda 29e351e4. Android e Aether conservaram ID e pixels da região compartilhada após liberar a primeira importação. O perfil cobre RGBA e a prova não inclui o alocador Binder, a apresentação ou o APK.

Na sessão 649b19a9 o Gralloc5 original da HOME encontrou o mapper e obteve 12.801.600 bytes do IAllocator por Binder. A entrega do desenho ao WindowManager falhou. A [prova da HOME](../engineering/primeira-activity.md#prova-direta-do-mapper) continua separada da execução do aplicativo.

Na [AET-030](../../tasks/030-inicializacao-sessao.md#da-janela-da-home-ao-fim-do-boot), o Android 15 hospedado confirmou a janela da HOME e registrou Displayed. Em 1db4db9a o compositor encaminhou o foco após vincular window e inputflinger. Houve BOOT TIMEOUT e falha do protocolo Zygote. A apresentação de pixels e o ciclo do Activity Probe continuam sem prova no Mac. [Eventos do APK de referência](../../tests/fixtures/activity-probe/events.expected)

A sessão e1e8bfa7 atingiu a fase 1000, confirmou o desbloqueio e criou o PID 56278 do Activity Probe, UID 10009. A consulta do serviço activity pela identidade untrusted_app foi permitida pela política. O SystemServer recebeu attach e falhou ao transferir o mapa de fontes em bindApplication. O APK de referência completou os sete eventos por am e Binder. [Estado da prova](../engineering/primeira-activity.md)

Em [cdf78f74](../../tasks/evidencias/031-cdf78f74.log), o código do APK executou ProbeApplication.onCreate no UID 10009 e obteve o recurso activity-probe-v1 e SDK 35. O primeiro evento conferiu. O RenderThread parou ao criar o Choreographer. [AET-031](../../tasks/031-activity-headless.md#primeira-execução-do-código-do-apk-no-mac)

Em [984059d1](../../tasks/evidencias/031-984059d1.log), o mesmo APK produziu os quatro primeiros eventos esperados até resume no Mac. O Intent e o contexto coincidiram. A [janela da Activity](../../tasks/031-activity-headless.md#entrega-do-intent-no-macos) exercitou os contratos de configuração e estatísticas do sistema. A criação da camada pelo WindowManager ainda deixa a apresentação de pixels sem prova.

**Ciclo headless observado em 4dce97d4.** O APK assinado completou [sete eventos](../../tasks/031-activity-headless.md#sete-eventos-no-macos) no PID 68281. Contexto, recursos, Intent e callbacks até destroy coincidiram byte a byte com am e Binder no Android. A sessão reprovou depois na validação de áudio. A configuração headless não oferece apresentação de pixels.

**Ciclo de vida e retirada do APK no M05.** As [dez execuções](../../tasks/031-activity-headless.md#sete-eventos-no-macos) do APK assinado coincidiram com os sete eventos da fixture e das referências Android por am e Binder. A [supervisão](../../tasks/030-inicializacao-sessao.md#encerramento-supervisionado-do-apk) recolheu 49 processos em cada um dos três casos verificados, sem SIGKILL. Em 54c71b8c o INetd e IVold passaram, a consulta original de codecs prosseguiu sem provedores e a sessão terminou com 34 recusas de áudio. Mantêm-se os limites da fixture, do modo headless e da parada explícita.

### Activity por pedido no M05

[Prova de 15 dez.](../../tasks/evidencias/030-qgk.md) no macOS arm64 com APK próprio e perfil persistente sem credencial. Sete eventos iguais à referência Android 15 em modo headless. Sem HOME, o componente permaneceu indisponível. Supervisão verificada em sucesso da Activity, interrupção, prazo e usuário bloqueado. Sessão integrada reprovada em áudio. Transação de animação incompleta. Sem declaração de suporte geral.

### HOME transitória de identidade própria

[Android 15, API 35](../../tasks/evidencias/119-home.md) executou a Activity NoDisplay com UID próprio, preservou o launcher padrão e reproduziu os sete eventos do APK antes e depois. O lançamento foi cancelado na telemetria de apresentação. No [Aether hospedado](../../tasks/evidencias/119-ab.md), a seleção explícita no usuário bloqueado permitiu observar NoDisplay até destroy sem desbloquear. A variante com janela e UID próprio chegou aos sete eventos e à retirada supervisionada em 9/10. Seleção automática, paridade de WMS alternativo e sessão global ainda não comprovadas.

### Foco da janela no controle M05

No macOS 27.0 ARM64, [756be9db](../../tasks/evidencias/119-focus-756be9db.log) confirmou a janela antes do envio do foco ao InputFlinger. O [APK](../../tasks/evidencias/031-756be9db.log) preservou os sete eventos. Em [a11bbfee](../../tasks/evidencias/030-activation-a11bbfee.jsonl) o controle sem HOME não ativou a interface. A prova continua usando WMS upstream. Entrega efetiva de entrada e autoridade independente seguem abertas.

[Identidade por ambiente](../research/identidade-ambiente.md) · Reanálise de 49 sessões no Mac. 23 ciclos com transições legítimas do perfil sem credencial e 21 controles bloqueados. Cinco falhas preservadas. Sem prova de CE independente, FBE, token de autenticação ou autorização de chaves de apps.

### M05 · estado lógico da tela no áudio

[Prova hospedada e limites](../../tasks/130-consolidacao-qgk.md#tela-e-política-de-áudio-sem-hal). Android 15 r1, SystemServer autorizado, parâmetros globais de tela on/off sem HAL. Transição local testada em Rust, duas repetições on observadas pelo Binder com NO_INIT no JNI. Reprodução, captura e diferencial físico continuam em aberto.

### M05 · reposição do usuário no IVold

[Transação 8](../../tasks/126-vold-rust.md#reposição-após-reset-durante-desbloqueio) observada na sessão hospedada. O perfil sem volume emulado distingue requisição válida sem suporte, entrada malformada e chamador sem direito. A reposição efetiva continua bloqueada.

## AET-241 · Controle de preservação em planejamento

28/12/2026 · [Operações e contraprovas](../research/reconstrucao/matriz.md). Congelar o comportamento por capacidade, a identidade das fixtures, os 79 IDs diferenciais da abertura e os 14 Perfect históricos. Os 78 resultados classificados no fechamento anterior não cobrem a população atual. Não há aceite novo, alteração de selo nem expansão de compatibilidade.
