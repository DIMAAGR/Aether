# AET-028 — Rastrear os contratos do primeiro APK

**Estado** — Em investigação.

**Dependências** — [AET-023](023-dex-interpretado.md), [AET-027](027-fixture-activity.md).

## Entrega

Identificar a cadeia de framework, serviços, recursos e propriedades usada pelo primeiro APK.

## Critérios de conclusão

- [ ] Registrar chamadas, dependências observadas e política inicial de SDK_INT no recorte.
- [ ] Separar hipóteses de contratos efetivamente observados e atualizar o grafo.
- [ ] Para cada dependência da janela de lançamento e encerramento, registrar o contrato observável, o componente AOSP responsável, a operação que pode ser delegada ao host e a lacuna que impede equivalência. Usar a captura da fixture para escolher a primeira transação da AET-029. [Host Native First](../docs/compatibility/host-native-first.md)

[Referência de escopo](../docs/roadmap/roadmap.md#provas-incrementais)

## Inventário inicial

O APK da AET-027 demonstrou no Android de referência a resolução do componente no manifesto, inicialização de `Application`, leitura de recurso compilado, entrega de ação, URI e extra do `Intent`, e o fluxo de `finish()` via looper. O processo Android observou `SDK_INT=35`, coerente com a API mínima e alvo da fixture. Esse valor é o oráculo da referência. Para o Aether, a política deve associar a API declarada ao perfil de contratos efetivamente presente.

O diferencial ainda precisa identificar transações, identidade do chamador e respostas de serviços efetivamente usadas. O sucesso de `am start -W` e os callbacks observados delimitam a janela para essa captura. [AET-027](027-fixture-activity.md) · [Grafo](../docs/compatibility/componentes.md)
