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
