# AET-089 — Executar testes Flutter e o Aether em CI

**Estado** — Condicional.  
**Dependências** — [AET-051](051-flutter-debug.md), [AET-054](054-perfis-e-automacao.md), [AET-010](010-toolchain-e-regressao.md).  
**Marco** — [M15 · Comunicação e segundo plano](../docs/roadmap/roadmap.md#provas-incrementais)

## Objetivo

Executar `flutter test integration_test` e `flutter drive` contra o Aether, e o mesmo fluxo headless num runner de CI macOS ARM64, com resultados estruturados.

## Contexto

O modo Automation usa ambientes descartáveis e execução headless ([ADR 010](../docs/decisions/decisoes.md#adr-010--modos-de-uso-sobre-um-único-runtime)). A [AET-010](010-toolchain-e-regressao.md) cobre a CI do próprio Aether, e esta tarefa cobre o Aether como alvo de testes de apps.

## Escopo

- Testes de integração da fixture Flutter.
- Ambiente descartável por execução.
- Resultados e códigos de saída estáveis.
- Integração com a saída estruturada da [AET-055](055-integracao-externa.md), quando houver necessidade provada.

## Fora de escopo

Matrizes de dispositivos e sharding.

## Critérios de aceitação

- [ ] Um teste de integração passa e outro, propositalmente quebrado, falha com o status correto, localmente e no runner de CI.
- [ ] Nada resta do ambiente após cada execução, inclusive em timeout.
- [ ] As limitações do runner hospedado (GPU, assinatura, memória executável) ficam registradas.

## Estratégia de testes

Pipeline de exemplo versionado no repositório da fixture.

## Riscos

Runners hospedados virtualizados com restrições de JIT ou de GPU.

## Limitações

Runner e versões registrados.

## Referências

[AET-054](054-perfis-e-automacao.md) · [Ferramentas Android](../docs/research/ferramentas-android.md)
