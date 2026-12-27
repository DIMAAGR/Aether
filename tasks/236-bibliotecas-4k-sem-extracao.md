# AET-236 — Bibliotecas de 4 KiB em app que não as extrai

**Marco:** M07.5 · **Estado:** Planejada · **Depende de:** AET-061

**Objetivo.** Abrir apps com `extractNativeLibs=false` cujas bibliotecas foram feitas para 4 KiB.

**Origem.** [Levantamento de distribuições GApps](../docs/research/distribuicoes-gapps.md#11-o-que-nos-trava-hoje). [Evidências](evidencias/231/README.md).

**Hoje.** `copied_libraries` recusa se alguma biblioteca não estiver alinhada a 16 KiB no APK. O exame estático diz “compatível” e a preparação falha depois. No Drive original, as sete bibliotecas ARM64 estão nesse caso.

## Trabalho

- Ler o que o Android faz nesse caso com páginas de 16 KiB, no 15 r1 e nas versões seguintes.
- Classificar cada biblioteca do Drive pela regra W^X do ADR 109.
- Avaliar a extração compatível, sem alterar o APK, com o caminho que o app enxerga.
- Fazer o exame estático repetir a decisão da preparação.

## Critérios

- [ ] Fixture própria com biblioteca de 4 KiB sem extração, aceita e recusada pela regra W^X.
- [ ] Exame e preparação dão a mesma resposta.
- [ ] O APK instalado não muda.
- [ ] O Drive original abre, ou a biblioteca que o impede é nomeada.
- [ ] Exposição no Aether Settings avaliada: o motivo aparece no detalhe do app.

## Risco e reversão

O app pode depender do caminho dentro do APK. Reversão: recusar com o motivo.
