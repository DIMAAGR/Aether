# AET-196 — Conferir a assinatura do APK em Rust

**Marco:** M08 · **Estado:** Planejada · **Depende de:** AET-073

## Problema

Cada abertura de um app fora do catálogo confere de novo a assinatura dos bytes instalados, como o [ADR 094](../docs/decisions/decisoes.md) pede. Quem confere é o `apksigner` do SDK, num processo Java novo. São 1,2 a 1,5 s de CPU e cerca de 160 MiB por abertura, e o app só roda em Mac com o SDK do Android instalado.

## Evidência

[Custo por processo](evidencias/043/README.md#sessão-por-etapa-e-por-processo--23122026) do Fossify Gallery: 4,6 s até o primeiro quadro, contra 2,5 s do Fossify Calculator, que está no catálogo e pula essa etapa. A parte dessa diferença que vem do Java não foi isolada, porque as etapas correm em paralelo.

## Critérios de conclusão

- [ ] Medir quanto da abertura espera a verificação, com ela ligada e desligada só no laboratório.
- [ ] Esquemas v2, v3 e v3.1 em Rust, com os algoritmos que o Android 15 aceita. Escolher a biblioteca de RSA e ECDSA com licença e manutenção conferidas.
- [ ] Mesmo resultado do `apksigner` em todos os APKs do laboratório e na [campanha de assinaturas](../tests/differential/signature_campaign.py), que tem os controles negativos.
- [ ] Recusa quando os dois verificadores discordam, enquanto o antigo existir nos testes.
- [ ] Conferência em toda abertura mantida. Nenhum recibo em disco substitui a leitura dos bytes.
- [ ] App de terceiros abre sem Java e sem o SDK do Android.
