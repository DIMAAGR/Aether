# AET-229 — GApps: instalar, atualizar e reverter em grupo

**Marco:** M07.5 · **Estado:** Planejada, aguarda o [ADR 115](../docs/decisions/decisoes.md#adr-115--importação-de-distribuições-gapps) · **Depende de:** AET-074, AET-227

**Objetivo.** O usuário escolhe os componentes. A seleção, com suas dependências, entra inteira ou não entra.

**Origem.** [Levantamento de distribuições GApps](../docs/research/distribuicoes-gapps.md).

**Hoje.** `container.rs` publica um app por vez, recupera restos e preserva dados na atualização. Não há grupo nem volta.

## Trabalho

- Resolver dependências por manifesto: biblioteca estática com versão exata, `uses-library`, splits, API e arquitetura.
- Seleção parcial: cada peça escolhida traz o que precisa, e o plano diz por quê.
- Plano com hash, confirmado pelo usuário.
- Diário em disco, preparação completa, nova verificação e publicação.
- Cópia APFS de código e dados antes de atualizar.
- Tipo de instalação sem tela inicial, fora do Finder e do Launchpad.

## Critérios

- [ ] Queda simulada em cada passo termina no estado anterior ou no novo, nunca no meio.
- [ ] Só a Play Store escolhida entra com o que ela exige e nada mais do ZIP.
- [ ] Retirar uma dependência avisa quem deixa de funcionar.
- [ ] Falha no último app desfaz os demais.
- [ ] Reverter restaura código e dados, e recusa código antigo sobre dados novos.
- [ ] Recusa downgrade, signatário trocado, dependência ausente, ciclo, plano alterado e espaço insuficiente.
- [ ] App aberto não é alterado.
- [ ] Instalação de um só app sem regressão.
- [ ] Exposição no Aether Settings avaliada. A tela é da AET-232.

## Risco e reversão

Cópias ocupam disco. Definir retenção e mostrar o espaço no plano. Reversão: caminho atual de um app continua separado.
