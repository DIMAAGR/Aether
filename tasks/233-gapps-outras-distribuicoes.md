# AET-233 — GApps: MindTheGapps, NikGapps e BiTGApps

**Marco:** M07.5 · **Estado:** Planejada, aguarda o [ADR 115](../docs/decisions/decisoes.md#adr-115--importação-de-distribuições-gapps) · **Depende de:** AET-227, AET-229

**Objetivo.** Ler as outras três distribuições pelo mesmo caminho.

**Origem.** [Levantamento de distribuições GApps](../docs/research/distribuicoes-gapps.md).

**Hoje.** Só o Open GApps foi lido por dentro.

## Trabalho

- **Prioridade: MindTheGapps para Android 15**, à frente do Open GApps no uso prático. Fonte já lida, [levantamento](../docs/research/distribuicoes-gapps.md#12-mindthegapps-para-android-15). Falta a assinatura.
- NikGapps com seus pacotes internos. O catálogo ajuda, mas não substitui a assinatura.
- BiTGApps depois de ler um pacote real.

## Critérios

- [ ] Inventário e verificação de um pacote real de cada, com hash e versão.
- [ ] Nenhuma regra de instalação própria por distribuição.
- [ ] API mínima conferida por peça.
- [ ] Formato desconhecido ou nova versão de formato é recusado com motivo.
- [ ] Exposição no Aether Settings avaliada. A tela é da AET-232.

## Risco e reversão

Cada pacote tem cerca de 500 MB ou mais. Baixar só com autorização e espaço. Reversão: remover o leitor do formato.
