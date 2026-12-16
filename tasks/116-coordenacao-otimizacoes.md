# AET-116 — Coordenar otimizações medidas nas trilhas existentes

Cruzar [ofertas e callbacks](evidencias/125/README.md) por geração. Separar a eliminação de trabalho da variação de carga e observar dependências internas antes de retirar outros serviços.

[Frente pós-M06](evidencias/043/README.md) · Atribuir a espera observada ao supervisor e separar o custo inclusivo da criação do PackageManager.

**Dependências** — AET-043 gráfica e casos iniciais da AET-118. AET-071 e AET-095 a 102 conforme causa.

**[Consolidação pós-M06](../docs/research/consolidacao-pos-m06.md)** — Evitar que runner, ART, PackageManager e serviços contabilizem o mesmo ganho. Classificar por custo exclusivo, impacto na abertura e risco. Comparar eliminar, adiar, paralelizar, reutilizar ou manter cada operação.

**Aceite e reversão** — Entregar por hipótese o dono, stack, consumidor, custo evitável e ganho medido. Conferir W^X, identidade de artefatos e invalidação. Isolar a reversão por alteração, preservando a referência de cada trilha. Aplicar os controles comuns de segurança, lote e evidência do plano.

**Prioridade vigente pelo [ADR 069](../docs/decisions/decisoes.md#adr-069--fechamento-funcional-e-segunda-campanha).** Preservar a baseline e corrigir regressões agora. Executar a segunda campanha da [AET-130](130-consolidacao-qgk.md) após M06 e antes de M07.


**Estado** — Coordenação gráfica em andamento após M06.


## Sequência de trabalho

Antes do M06 só se preservam as evidências da execução e as regressões. Após o M06 e antes do M07, cruzar o caminho crítico da AET-043 com a AET-125. Manter AET-095 concluída. Retomar pendências de AET-096 e AET-097 e selecionar AET-071 ou AET-098 a AET-102 somente com custo atribuído ao runner, ART ou análise do APK. A coordenação não bloqueia o M05.

## Entrega do lote 13

Cada hipótese entra na tarefa existente abaixo. Usar o release do lote estrutural como candidato apenas se a mudança realmente atingiu o custo medido.

## Critérios de conclusão e validação

Executar o conjunto A e os conjuntos da operação. Registrar controle, dispersão, trabalho equivalente, RSS/footprint e critério de parada. Reverter a alteração de desempenho independentemente da organização de arquivos.

Executar e registrar os conjuntos aplicáveis do [plano A–F](../docs/research/architecture-migration.md#validações-reproduzíveis) e a [baseline M00](../docs/engineering/baseline-m00.md). O [mapa de responsabilidades](../docs/research/architecture-proposal.md#árvore-proposta-e-destinos) fixa as fronteiras.

## Unidade de rollback

Reverter a otimização na tarefa que a implementou, preservando a organização.

Matriz estática da ADR 077. Fixar services.jar pelo mesmo SHA da prova de framework, distinguir classes aninhadas, chamadas diretas, métodos de registro, filas e módulos ausentes. Não contar referências como chamadas executadas. Confirmar referências cruzadas de AMS, ATMS, WMS, PackageManager e armazenamento. Falhar em DEX incompleto ou divergente. Preservar inventários históricos com a classificação proposta na data da coleta.

### Fronteira transitiva por operação

O [mapa de candidatos](evidencias/125/closure.tsv) classifica 146 classes sobre 223 relações do DEX. Reproduzir com `python3 tests/differential/service_closure.py tasks/evidencias/125/services-r1.jsonl`. O teste local de inventário passou em 180124.FrNje9nb, inclusive o ciclo de janelas e a recusa de nomes ambíguos.

Entre as classes inventariadas, os pontos de entrada declarados alcançam 11 na instalação, 9 na resolução, 18 na execução, 21 na apresentação e 17 no encerramento, com 24 na união. O fecho é mínimo apenas para essas raízes e arestas. Invocações condicionais podem superestimar a necessidade. JNI, reflexão, Binder e callbacks podem introduzir outras dependências. Cruzar com os consumidores reais e retirar uma responsabilidade por vez sob diferencial antes de eliminar qualquer provedor.

Destinos propostos para este perfil, com 97 upstream por precaução, 18 adaptações ao host, 14 interfaces Rust, 15 eliminações candidatas e 2 fronteiras de processo. Installer e LockSettingsService sinalizam a separação de installd e das credenciais protegidas, respectivamente. As classes Java não precisam de um processo novo cada. Preservar os contratos Android na adaptação e manter o caminho de referência.
