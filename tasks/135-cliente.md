# AET-135 — Retirar o ART auxiliar do lançamento

**Em andamento** · Pós-M06 · QuickCore e Binder · depende de AET-133.

## Implementação

Inventariar as seis primeiras transações do shell. Confrontar catálogo assinado, versão instalada, usuário, componente e UID com PM. Portar o cliente usando contratos AIDL e identidade shell isolada. Medir primeiro sem VM, depois avaliar eliminação do processo sem transferir UID 2000 ao servidor.

## Matriz e aceite

Comparar chamadas e recusas em instalação, troca de certificado, remoção durante resolução, UID incorreto, usuário bloqueado e recusa de AMS. Exigir zero ART de lançamento adicional, nenhum start indevido e menos CPU por abertura. Reter isolamento se fusão exigir privilégio extra.

Aplicar o [protocolo comum e reversão](../docs/research/consolidacao-pos-m06.md#saída-do-pós-m06). Registrar falhas, condições e métricas por tentativa antes de decidir.

## Fronteira Binder em 16/12/2026

[Sete sessões](evidencias/140/pre-spawn.jsonl) e [cliente atual](../tests/fixtures/framework-probe/InstallActivityProbe.java). As seis chaves de primeiro despacho são as duas consultas de descritor 1598968902, package 169 e 11, activity 114 e 140. A leitura do cliente associa essas operações a hasSigningCertificate, getActivityInfo, isUserRunning e startActivityAsUserWithFeature. Não usar os números como ABI universal. A coleta de primeiro uso não contabiliza repetições. Conferir argumentos, respostas Parcelable, códigos gerados pelo AIDL da referência e repetição de identidade após desbloqueio.

Em da68e588 o shell nasceu em 3894,981 ms e possuía ambos os proxies em 4759,828 ms. A fila de armazenamento ficou disponível em 5527,225 ms. A solicitação veio só 0,350 ms depois. Em 8b8cb3f8 essa distância foi de aproximadamente 690 ms. Eliminar a VM economizaria trabalho concorrente. Atribuir toda sua vida ao caminho crítico superestimaria o ganho. A sessão nova deve continuar validando o usuário pelo AMS e o componente pelo PM, com admissão final por QuickCore. Proibido executar em nome do UID 1000.

## Cliente visual síncrono

Em 16/12, o caminho de lançamento das quatro fixtures assinadas passou a omitir publicação e carga de libaether_framework_queue.so e a construir apenas o Intent MAIN necessário. A instalação, o Activity Probe e o serviço conservam suas dependências próprias. O DEX foi recompilado com a toolchain fixada e o digest foi atualizado no build e no carregador. [Teste seletivo](evidencias/135/slice-2d86c3908b.jsonl) do Counter confirmou a carga Binder, ausência do adaptador da fila, apresentação e revogação. [Consultas](evidencias/135/interest-2d86c3908b.log) confirmam procura de package e activity pelo shell. Não foi eliminada a segunda VM. Validar os outros consumidores na próxima consolidação.
