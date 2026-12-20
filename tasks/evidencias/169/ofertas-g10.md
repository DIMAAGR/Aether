# G10.3a · Publicações Binder e primeiro uso

Etapa C em 19/12/2026 sobre `30632fe8`. Inspeção estática e leitura de seis sessões já arquivadas do Counter, build 55, Android 15 r1, macOS 27 ARM64. Não houve novo boot ou teste de equivalência.

## Resultado

As 89 responsabilidades sob demanda da [B2](matriz-b2.tsv) correspondem a **92 nomes identificados** neste recorte. A lista pode crescer com a revisão de outros caminhos de publicação. [Projeção por nome](ofertas-g10.tsv) e [hashes dos insumos](ofertas-g10-fontes.tsv).

- 87 nomes tiveram uma oferta em cada uma das seis aberturas. Nenhum dos 92 nomes teve primeiro despacho Binder registrado pelo instrumento, seja do PID do Counter ou de outro PID. Isso não mede chamadas locais dentro do SystemServer, dependências de boot ou uso após interação.
- Cinco nomes ficaram sem oferta observada nas seis aberturas. São `textclassification`, `consumer_ir`, `hardware_properties`, `tethering` e `network_time_update_service`. Verificar perfil, recursos e condições de publicação antes de decidir por indisponibilidade.
- A2 removia tudo até o último ponto inclusive em literais. O DEX de `SystemServer.startOtherServices` em `00f7` e `00fa` mostra `telephony.registry` como argumento de `ServiceManager.addService`. A oferta aparece nas seis sessões. Corrigidos o extrator e a linha correspondente em A2 e B2, preservando os demais dados. Não houve regeneração integral das fontes AOSP. A constante de contexto `telephony_registry` é distinta.
- O inventário inicial tinha 78 nomes literais e 13 constantes pendentes, cinco delas chamadas `SERVICE_NAME` em classes diferentes. A [revisão dos JARs](publicacoes-g10.tsv) vincula cada símbolo à classe e à posição da chamada no método DEX. O nome do serviço de altitude vem do descritor e do sufixo `/default`. A linha com traço acrescenta `netd_listener` ao lado de `connmetrics` em `IpConnectivityMetrics.onBootPhase`. As outras classes com dois nomes são VirtualDeviceManagerService e StatsCompanion.

## Limite operacional

`FirstUse::dispatched` observa uma tentativa de publicação enviada ao Service Manager. Não confirma autorização, prontidão ou aquisição. O inventário da AET-125 relaciona cada primeiro despacho à oferta usando o nome e o instante da geração. Os contadores são sessões distintas, não número de transações. O instrumento verifica a identidade do lote e os hashes de `activation.jsonl` e `authority.stderr`. Não escreve nos originais.

Antes da composição, confrontar os cinco casos com as condições do perfil e os demais com os consumidores internos da A4. Tratar os nomes de uma mesma classe sem duplicar estado. Identificar contrato e dono, distinguir consulta de despacho e testar recusa, consumidores simultâneos, morte, retirada e drenagem. Nenhuma tabela desta investigação participa do runtime. G10.3 continua aberta.

## Reprodução

Na raiz, Python 3.11.6 e dexdump do Build Tools 36.1.0. O leitor de publicações confere os quatro JARs contra os hashes de `125/services-r1.jsonl` antes da inspeção. A revisão dos registradores é manual. Os logs completos estão em `~/.local/share/aether-context-tools/logs/run-20261219-<id>` com umask 022 restaurada no subprocesso.

```sh
batch=target/differential/suites/aet-169/20261219-084249-baseline-b55
python3 tasks/evidencias/169/publicacoes_g10.py \
  "$HOME/Library/Android/sdk/build-tools/36.1.0/dexdump" \
  target/differential/aet-030-alarm-upstream/assets-clock "$batch"/launch-00/activity-*
python3 tasks/evidencias/169/ofertas_g10.py "$batch"
python3 tasks/evidencias/169/ofertas_g10_test.py
python3 tests/differential/service_inventory_test.py
```

Inspeção DEX em `220213.dlkDwbCo`, projeção em `220302.Hgavz9Bf`, unitários 5/5 em `220302.nzx2Rt0H` e 4/4 em `220303.w1hOU1BS`. Todos com exit 0. Os controles incluem nome pontuado, símbolos homônimos, múltiplos nomes, publicação sem uso, dois consumidores, geração ambígua e despacho sem oferta.
