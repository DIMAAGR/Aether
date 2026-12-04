# AET-081 — Migrar containers entre versões do schema

**Estado** — Condicional.  
**Dependências** — [AET-072](072-especificacao-aet.md), [AET-074](074-instalacao-aet.md).  
**Marco** — Nenhum. Tarefa técnica condicional, sem marco, como a [AET-071](071-reuso-analise-apk.md).

## Objetivo

Migrar containers de um schema maior para o seguinte, de forma transacional.

## Contexto

Condicional à existência de um schema v2. A [AET-072](072-especificacao-aet.md) define a política de versões.

## Escopo

Migração v1 → v2 com preparação e troca atômica, recusa de versões futuras e registro da migração no manifest.

## Fora de escopo

Rebaixar a versão do schema.

## Critérios de aceitação

- [ ] Um container v1 migra para v2, e `data/` fica preservado byte a byte.
- [ ] Uma migração interrompida em cada etapa deixa o container v1 válido.
- [ ] Um schema maior desconhecido é recusado com diagnóstico.

## Estratégia de testes

Corpus de containers v1 de fixture mantidos no repositório.

## Riscos

Acúmulo de caminhos de migração.

## Limitações

Uma migração por versão maior.

## Referências

[Aplicativos e modos de uso](../docs/architecture/aplicativos.md)
