# AET-029 — Validar a primeira transação de serviço

**Estado** — Planejada.  
**Dependências** — [AET-023](023-dex-interpretado.md), [AET-028](028-inventario-framework.md).

## Entrega

Escolher o primeiro serviço exigido pela fixture e provar o transporte Binder no recorte.

## Critérios de conclusão

- [ ] Demonstrar descoberta e chamada entre dois processos com resposta equivalente à referência.
- [ ] Testar perda de serviço, identidade do chamador e limpeza de recursos.
- [ ] Comparar as opções de conservar o caminho upstream e adaptar seu transporte ou fornecer o contrato mínimo observado. Provar descoberta, volta de erro, identidade autenticada, autorização, vida útil e morte do serviço com dois processos. Exercitar handles, FDs, chamadas assíncronas e reentrância quando a transação selecionada os usar. [Host Native First](../docs/compatibility/host-native-first.md)

[Referência de escopo](../docs/roadmap/roadmap.md#provas-incrementais)
