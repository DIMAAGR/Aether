# AET-228 — GApps: achar o original de um APK remontado

**Marco:** M07.5 · **Estado:** Planejada, aguarda o [ADR 115](../docs/decisions/decisoes.md#adr-115--importação-de-distribuições-gapps) · **Depende de:** AET-227

**Objetivo.** Trocar cada APK remontado pelo original íntegro, com consentimento.

**Origem.** [Levantamento de distribuições GApps](../docs/research/distribuicoes-gapps.md).

**Hoje.** APK remontado é recusado e o usuário fica sem saída.

## Trabalho

- Identificar pacote, versão e signatário da v1 com um tipo que não pode ser usado para instalar.
- Consultar o ponteiro Git LFS e conferir SHA-256, tamanho e assinatura.
- Aceitar também o original trazido pelo usuário.
- Registrar a origem de cada arquivo no recibo da instalação.

## Critérios

- [x] Primeira prova: os três originais passam no hash, no `apksigner` e no exame estático do Aether. [Evidência](evidencias/231/README.md). Instalar e abrir são outras tarefas.
- [ ] Recusa: hash errado, outro signatário, outra versão, v2/v3 inválida e redirecionamento para host não previsto.
- [ ] Sem rede ou sem original, o plano continua e explica a exclusão.
- [ ] Nenhum pedido de rede antes do consentimento. Nada do usuário vai no pedido.
- [ ] Descobrir por que 26 APKs sem bibliotecas perderam o bloco.
- [ ] Exposição no Aether Settings avaliada. A tela é da AET-232.

## Risco e reversão

Servidor de terceiros pode sumir. Os termos de uso continuam em aberto. Reversão: desligar a busca e manter o arquivo local.
