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
