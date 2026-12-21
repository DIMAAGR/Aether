# AET-071 — Analisar o APK uma vez entre inventário e extração

**Estado** — Condicional. Não bloqueia o M01.

**Marco** — [M09 · Arquivos e documentos](../docs/roadmap/roadmap.md#provas-incrementais)

**Dependências** — [AET-066](066-native-probe-apk.md).

## Motivo

No caminho do `aether probe app.apk`, o diretório central do ZIP é analisado duas vezes: uma em `package::inspect`, outra em `package::extract_native_library`. A biblioteca nativa também é descomprimida duas vezes, uma para o SHA-256 do inventário e outra para a execução. O formato é decidido em uma abertura do arquivo, e o conteúdo é lido em outra. Com os 1960 bytes do Native Probe, o custo é irrelevante. Com bibliotecas de dezenas de MiB, como as de apps Flutter, a descompressão dobra. [Auditoria QGK](../docs/architecture/qgk.md#15-evidências-encontradas-no-código)

## Entrega

O inventário e a extração reaproveitam a mesma análise do ZIP, e a biblioteca escolhida é descomprimida e verificada uma única vez. O arquivo é lido uma vez no fluxo do Native Probe.

## Critérios de conclusão

- [ ] Medir antes e depois, com o APK de teste e um APK próprio com biblioteca de ao menos 16 MiB, o tempo e a memória máxima do caminho de extração.
- [ ] Preservar os limites, as rejeições e as etapas relatadas da [AET-020](020-inventario-apk.md) e da [AET-066](066-native-probe-apk.md), com a [baseline do M00](../docs/engineering/baseline-m00.md) verificada.
- [ ] Manter `android` sem depender de `execution` e a composição em `core/app`.

## Quando executar

Antes da primeira fixture com biblioteca nativa grande, ou quando a medição do caminho de extração mostrar o custo. O mais tardar, antes do Flutter Probe.
