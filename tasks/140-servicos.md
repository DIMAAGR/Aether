# AET-140 — Extrair serviços e subgates do SystemServer

**Em andamento** · Pós-M06 · Composição QGK · depende de AET-133.

## Implementação

Cruzar 146 componentes e 223 relações com despachos, callbacks, LocalServices, JNI e efeitos persistentes. Classificar por operação e dono. Remover inicializadores sem consumidor comprovado. Extrair os contratos mínimos de AMS e ATMS com ativação Binder autorizada sem processo global obrigatório.

## Matriz e aceite

Comparar rota upstream e candidata com dependência retirada, morte, cancelamento e duas sessões. Provar prontidão sem SystemServer original na rota migrada, zero autoridade dupla e liberação após o último consumidor. Medir CPU exclusiva, esperas e processos antes do spawn.

Aplicar o [protocolo comum e reversão](../docs/research/consolidacao-pos-m06.md#saída-do-pós-m06). Registrar falhas, condições e métricas por tentativa antes de decidir.

## Perfil de texto por consumidor em 16/12/2026

Android 15 r1, SystemServer.java, startOtherServices, linhas 1456 e 2023. A propriedade upstream config.disable_systemtextclassifier usa o contexto config_prop do produto. O domínio exige um único consumidor visual revisado e display autorizado. A decisão é local à geração, antes de publicar propriedades. Somente Hello e Counter assinados usam este recorte, por inspeção das Activities sem edição ou seleção. Preservar Input e Layout. Reavaliar em qualquer alteração das fixtures. A reversão remove a escolha de produto na nova sessão.

[Marcos e registros de oferta](evidencias/140/pre-spawn.jsonl) em ms desde session.prepare. Cinco controles instrumentados com uma inicialização, uma oferta e seis callbacks de fase. O [candidato instrumentado](evidencias/140/counter-f189.json) e a execução pública da68e588 registraram zero nos três indicadores. Foram preservados package, activity e o despacho por shell. Os dois testes Rust de seleção e a prova de 0 → 1 → 2 passaram. O custo inclusivo inicial de 4 ms em 01a6 não explica as diferenças de segundos entre execuções. O recorte não dispensa o SystemServer.

## Áudio e conectividade no Counter público

[Primeiro despacho por código](evidencias/144/consumers.log), sessão 2d86c3908b. Os 22 códigos de política e oito de flinger partiram de system_server. A primeira chamada 51 chegou 987,374 ms depois da oferta. Em src/subsystems/android/audio/mod.rs:17–20 os códigos 51, 52, 53 e 80 correspondem ao registro do cliente, callbacks de porta, callbacks de volume e lista de estratégias. [SystemServer:2262](https://android.googlesource.com/platform/frameworks/base/+/android-15.0.0_r1/services/java/com/android/server/SystemServer.java#2262) inicia AudioService.Lifecycle. O [trecho StartAudioService](evidencias/144/audio.log) foi de 49 ms inclusivos no managed.stderr:6531–6611. O framework também reportou setParameters -19. A [AET-056](056-audio-dispositivos.md) distingue construção de política e saída física.

Desacoplar a publicação lógica da instalação de observadores, topologia, volume e uso de dispositivo por aplicativo. Garantir estado inicial legítimo antes do primeiro callback, morte do listener, cancelamento concorrente, revogação de captura e última saída. Não remover a oferta porque o APK não reproduz áudio. Não interpretar -19 como sucesso. Comparar perfis sem hardware e com uso real autorizado. O cliente do Counter também aparece em connectivity 32. Investigar o motivo da chamada com a revisão AIDL correspondente antes de remover descoberta, sem autorizar tráfego.
