# AET-230 — GApps: componentes de sistema sem privilégio

**Marco:** M07.5 · **Estado:** Planejada, aguarda o [ADR 115](../docs/decisions/decisoes.md#adr-115--importação-de-distribuições-gapps) · **Depende de:** AET-227, AET-200

**Objetivo.** Saber o que cada componente espera do sistema e responder sem conceder privilégio.

**Origem.** [Levantamento de distribuições GApps](../docs/research/distribuicoes-gapps.md).

**Hoje.** O Aether não lê esses XML. App recusado não diz quais permissões de sistema faltariam.

## Trabalho

- Ler `privapp-permissions`, `default-permissions`, `sysconfig` e `library` como dados para relatório.
- Decidir, com prova, o suporte a biblioteca estática compartilhada.
- Investigar as recusas “processo inválido” e alvo menor que o mínimo.
- Rever o limite de 256 MiB por APK com medida de memória.

## Critérios

- [ ] Relatório por app: pedido, negado e efeito conhecido.
- [ ] Teste prova que nenhuma permissão do XML é concedida, inclusive com XML adulterado.
- [ ] Cada operação recusada tem causa, resposta do Android, resposta do Aether e caso negativo. Nenhuma resposta neutra geral.
- [ ] Biblioteca estática só casa com nome, versão e certificado exatos.
- [ ] Casos na suíte diferencial onde o contrato for do Android.
- [ ] Exposição no Aether Settings avaliada. A tela é da AET-232.

## Risco e reversão

Tentar parecer sistema sem ser. Reversão: relatório isolado da admissão.
