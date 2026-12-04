# AET-085 — Atender aos comandos de shell exigidos pelas ferramentas

**Estado** — Condicional.  
**Dependências** — [AET-084](084-inventario-adb-flutter.md), [AET-047](047-descoberta-adb.md), [AET-031](031-activity-headless.md).  
**Marco** — [M10 · Developer Workflow](../docs/roadmap/roadmap.md#provas-incrementais)

## Objetivo

Responder ao subconjunto de `adb shell` inventariado na [AET-084](084-inventario-adb-flutter.md), como propriedades, início e parada de Activity e consulta de pacotes, a partir de uma sessão do Aether.

## Contexto

No Android, `pm`, `am` e `cmd` dependem de serviços do framework. Reaproveitar `adbd`, toybox e os comandos upstream é a primeira opção. Uma implementação restrita vale só para o que o upstream não puder atender, com justificativa ([QGK §18](../docs/architecture/qgk.md#18-critérios-para-introduzir-abstrações)).

## Escopo

- Os comandos inventariados.
- Operações fora do subconjunto retornam erro explícito.
- Escopo limitado ao ambiente autorizado.

## Fora de escopo

Shell interativo genérico com acesso ao host.

## Critérios de aceitação

- [ ] Cada comando do inventário produz a mesma saída relevante e o mesmo status do dispositivo de referência para a fixture.
- [ ] Um comando fora do subconjunto e um ambiente não autorizado recebem negação.
- [ ] Nenhum comando alcança arquivos do host fora do ambiente.

## Estratégia de testes

Testes diferenciais de comandos contra o Android de referência.

## Riscos

Dependência transitiva de serviços do framework.

## Limitações

Subconjunto fixado pela versão inventariada.

## Referências

[Ferramentas Android](../docs/research/ferramentas-android.md)
