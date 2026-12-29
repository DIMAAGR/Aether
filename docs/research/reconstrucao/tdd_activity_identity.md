# AET-248 · Identidade da fachada e recortes de entrada

Base 08e473cb. [Plano, custos e alternativas](raiz_activity_400d.md). A declaração de activity permanece na aplicação com o mesmo cfg. O resolvedor de Binder e o hash da raiz precisam ver a mesma fotografia. Um único caminho físico, o plano literal e a cadeia de declarações externas são necessários. A presença de um segundo candidato ou um plano ambíguo deve recusar a migração. As rotas genéricas não mudam.

1. ActivityIdentity.test_route congela somente dados sintéticos, transfere Binder e depois a raiz, verifica o estado intermediário, preservação do manifesto e extensibilidade. test_authority verifica a atribuição dos erros à origem da raiz, incluindo função, módulo e ancestrais. test_boundaries verifica o plano completo, duplicatas, caminhos concorrentes e ausência. Só Python e dados privados.
2. Depois do catálogo anterior verificar hash e sufixo integral, preservar activity.args onde os instrumentos o leem, testar a transferência nominal e mudar apenas a montagem de AR, SP e RES. Comparar os catálogos pelos critérios da passagem 0 do plano com o coordenador.
3. Isolar os comandos de bootstrap no mesmo ponto da cadeia de validação, mantendo a fachada pública seletiva e as features. Provar o limite de window e a sequência de confinamento. Isolar provision com os dois snapshots de cada rodada, falhas e teto de três tentativas. Manter o oráculo de identidade de diretório e os perfis na fachada. Sem mudança de escolha Android ou superfície configurável. Para reverter, restaurar o último corte integral, sem admitir duas raízes em paralelo.

## Prova estática da rota

Dados exclusivamente sintéticos em TemporaryDirectory. Para cada sufixo abaixo use `nice -n 15 python3 -m unittest tools.architecture.test_activity_identity.ActivityIdentity.test_<sufixo>`, por evidence-run com umask 077 restaurado. Recibos run-20261229, em ordem Red (1), Green e Refactor (0).

|Sufixo|Red|Green|Refactor|
|---|---|---|---|
|route|040652.vgSvsK5b|040725.T0ZkYYGA|040800.blm2VbGN|
|authority|040652.6En1lFpA|040726.6S0gI8GY|040800.TSVVOQc5|
|boundaries|040652.Fujs1JJD|040726.9Dvq5i0D|040800.6gEraaIV|

A primeira falha listava as sete origens Binder apesar da transferência correta. As outras não incluíam a raiz entre os erros de autorização da rota ou ambiguidade. activity_target agora seleciona a raiz de ambas as verificações e valida os ancestrais uma vez. unique_module recusa candidatos alternativos, inclusive links quebrados. require_routes verifica projeções completas antes da redução genérica do mapa e também rejeita aliases de origem. O refactor deriva os destinos reservados das próprias rotas e separa o resultado comum do conjunto Binder. A presença de todos os arquivos futuros não é condição para a transferência nominal. O multiconjunto de blocos permanece extensível sob a declaração original. A comparação do sufixo completo no corte protege ainda os auxiliares e intervalos não testados pelo multiconjunto.

## Corte de entrada

O catálogo anterior keystore de 040517.FdmATj3Z (SHA-256 f998c96ff032658a3d00532fd66167d5d97bfdf172bcc0275071afe0bf728e82 em 040817.OoeKsYEl, listas 040817.QHyb7pg3 e 040819.duE1fjVj) precedeu a primeira edição da aplicação. Nessa fotografia a origem tinha o hash previsto no plano, 2ef3de4b39c8f7aa6373e1354e5b6d717ccdcd46f9362d4ab011aaf6932bbba2. O primeiro corte trocou só o caminho lexical de activity.args para ../activity.args e conferiu o arquivo todo revertendo essa única diferença em memória. O segundo retirou os três comandos de diagnóstico, confine_worker e launch_client para bootstrap e a sequência de instalação para provision. O refactor concentrou as declarações e os imports junto dos irmãos na fachada.

* O reexport de launch_client preserva keystore e doc(hidden). O registro do ponteiro de confine_worker não exige outro caminho. Ficam na raiz execute, validação do APK, workspace, seleção de sessão e perfis. O limite de 300 segundos continua antes de execute. Não se abre a entrada do worker se a aplicação do perfil falhar. Somente o pedido de espera clona stdin.
* Em provision permanecem os dois níveis de posse. A raiz identifica o volume. Os quatro componentes são abertos a cada verificação de usuário, inclusive após o Prepare, e o par dev e ino antecede a leitura limitada de settings_secure.xml. user_directory e provision são pub(super) e chegam pelos imports privados anteriores à família visual e a volume. settings_snapshot chega à fachada apenas com cfg(test). Sem cache entre tentativas. A estabilização requer de uma a três sessões Prepare, até seis leituras e uma instalação. Nenhuma leitura adicional pelo corte. O recorte separa responsabilidades sem atribuir redução medida de tempo.
* session continua com composição e coleta. Não há redistribuição de Phase, Launch, argv ou posse do processo nesta etapa. Os destinos session/adapter.rs e session/collection.rs e a parte restante dos ativos e composição ficam para a passagem seguinte do plano. Não houve recaptura do manifesto, alteração de nome de teste, alteração de feature da aplicação, execução do convidado ou acesso a instalações pessoais.

Comando individual de cada controle em diretório temporário, `nice -n 15 python3 -m unittest tests.reconstrucao.activity_transfer.ActivityTransfer.test_<sufixo>`, sob evidence-run. Um processo por vez, memória livre acima de 25% e disco acima de 2 GiB.

|Sufixo|Red|Green|Refactor|
|---|---|---|---|
|facade|040938.cWEoKS6r|040952.YTssZdsY|041036.Ck5M6Guu|
|bootstrap|040939.NffcUIpi|041019.wzmo1LqZ|041036.UmXpOV75|
|provision|040939.NHTbkRIc|041009.gHBvA7mU|041039.t4o2zHTp|

Red estrutural legítimo em cada destino, com a origem ainda existente e os dois filhos ausentes. Em 041008.7FfUCWmH o primeiro build isolado de bootstrap encontrou E0382 no dublê de AdmittedApp, que não tinha Copy. Corrigido exclusivamente no dublê. Os controles finais observam o seguinte.

* facade fixa SHA-256 dos 5.531 bytes do trecho histórico desde cfg(test) incluindo auxiliares e espaços, além da identidade do perfil. Tolera adições posteriores fora do trecho.
* bootstrap compila o arquivo inteiro com keystore e dublês de execute, configurações do perfil, catálogo e provedor de lançamento. Observa a ordem de cinco entradas válidas e a recusa da sexta, digest desconhecido sem consulta ao catálogo, certificado e argumentos do lançamento, espera inválida ou sem perfil, ausência, falha e sucesso com ou sem espera. Cada execução recebe só as variáveis sintéticas e stdin nulo.
* provision compila o arquivo inteiro e usa diretórios temporários, arquivos abertos e troca real de diretório controlada com sessões simuladas. Observa checked, identidade inicial, quatro passos por abertura, verificações de dono, tamanho máximo, comparação e sequência exata. Cobre falhas e false de Install e Prepare, falha de cada snapshot, igualdade na primeira ou última rodada, oscilação persistente e troca entre leituras antes de ler bytes do substituto. O caminho sem lease e a aplicação real de confinamento não foram exercitados pelo piloto.

## Repetições e limites

Quatro casos sintéticos ModuleIdentity.test_routes, test_declarations, test_boundaries e test_aliases passaram em 040838.caYhuN9T, 040838.8fl4plf5, 040839.iKy40T7s e 040839.JkiPIb4f. O comando `python3 tools/architecture/inventory.py check tools/architecture/legacy.json` sob o mesmo wrapper saiu 0 antes da transferência (040839.GlymuTnp), no corte nominal (040952.uun4XjYB) e depois das duas extrações (041059.HNFewqP9).

Na montagem substituí o caminho da raiz em activity_root.py, system_split.py e recursos.rs. AR1 e AR2 passaram em 041039.QRJz24c5 e 041040.A7VlrQ4c, SP1 em 041041.RR4lunFQ. RES1 em 041041.8YjnbE1Q inicialmente não compilou porque o leitor real de ativos já exige libc::O_NONBLOCK e a montagem avulsa não vincula libc. A mesma constante de plataforma usada na prova CI4 foi fornecida pela montagem de recursos.rs, mantendo open, flags e revalidação de bytes reais. Sem mudança das asserções. RES1–4 passaram em 041055.UAoKcdGf, 041057.TT09xH8W, 041057.9tDEOE0j, 041058.XbnwL4pS e CI4 em 041059.pnT5uCxT. Seletores individuais constam em tests/reconstrucao/cases.tsv e foram executados no mesmo formato de unittest. Não se executou teste histórico.

## Catálogo posterior e rastreabilidade

IDs R248-AI1–3 e R248-AT1–3 nas ordens das duas tabelas. macOS 27.0, Python 3.11.6, rustc avulso edição 2024 nos pilotos Rust. A coordenação produziu o segundo artefato keystore em 041111.3TuftVw0, SHA-256 c4c75e61e858bcbffe0ab5b32f76c5e86e0b93a2ff3fac4027ee5c8a0c67b08c em 041200.fnPUResC e catálogos 041201.HP3rlg3h e 041202.1VBntjDK. A comparação de multiconjuntos com collections.Counter e compare_lists em 041210.OQGMQ455 saiu 0. As listagens integrais de 1.521 nomes e 22 ignorados e as específicas do Binder com 40 e dois ignorados não tiveram diferença. A lista de keystore não demonstra cobertura de configurações exclusivas de counter-audit.

As consultas usaram o prefixo local aether-v1/d96463b6f8f59c6b/, processamento MCP de originais e logs, conferência direta das regiões de edição e RTK daily nos resumos Git. Durante a redistribuição, stats e verify registraram 4.597 de 4.615 fontes, nove antigas, nove pendentes e uma órfã. A sincronização fica com o coordenador. A cobertura do índice não mede utilização. ctx_stats indicava zero economia de contexto na sessão compartilhada nesse instante, sem denominador próprio deste corte.
