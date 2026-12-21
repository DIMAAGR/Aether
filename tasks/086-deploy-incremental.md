# AET-086 — Reaproveitar validação e extração em implantações repetidas

**Estado** — Condicional.  
**Dependências** — [AET-048](048-instalacao-adb.md), [AET-075](075-atualizacao-aet.md), [AET-071](071-reuso-analise-apk.md).  
**Marco** — [M14 · Mapas e localização](../docs/roadmap/roadmap.md#provas-incrementais)

## Objetivo

Reduzir a latência de implantações repetidas do mesmo app, reaproveitando validação, inventário e extração quando o artefato não muda e refazendo só o que mudou.

## Contexto

No ciclo de desenvolvimento, o mesmo APK é reinstalado muitas vezes. O QGK pede resolver uma vez e reaproveitar, com cache invalidado pela revisão dos artefatos ([QGK §16](../docs/architecture/qgk.md#16-estratégia-incremental)).

## Escopo

- Cache por hash de APK e revisão do runtime.
- Atualização pelo caminho atômico da [AET-075](075-atualizacao-aet.md).
- Medição antes e depois.

## Fora de escopo

Hot reload, que trafega pelo Dart VM Service, e instalação incremental v4.

## Critérios de aceitação

- [ ] A latência de reinstalação sem mudança e com mudança é medida antes e depois, com mediana e p95 ([AET-088](088-bench-ciclo-dev.md)).
- [ ] Mudar um byte do APK invalida o cache. Mudar a revisão do runtime invalida os derivados.
- [ ] O resultado funcional é igual com e sem cache.

## Estratégia de testes

Benchmark reproduzível e testes de invalidação.

## Riscos

Cache que mascara um artefato adulterado.

## Limitações

Só artefatos do próprio ambiente.

## Referências

[Aplicativos e modos de uso](../docs/architecture/aplicativos.md)
