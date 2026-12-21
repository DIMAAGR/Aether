# AET-088 — Medir o ciclo de desenvolvimento contra o Android Emulator

**Estado** — Condicional.  
**Dependências** — [AET-051](051-flutter-debug.md), [AET-043](043-bench-sessao.md).  
**Marco** — [M15 · Comunicação e segundo plano](../docs/roadmap/roadmap.md#provas-incrementais)

## Objetivo

Medir de forma reproduzível o ciclo de desenvolvimento Flutter no Aether, no Android Emulator oficial e num dispositivo físico, para sustentar ou refutar a hipótese de ganho de desempenho.

## Contexto

O [ADR 010](../docs/decisions/decisoes.md#adr-010--modos-de-uso-sobre-um-único-runtime) proíbe afirmar superioridade sem evidência. A metodologia segue as tarefas AET-043 e AET-064.

## Escopo

- Inicialização fria e quente do dispositivo e da sessão.
- Latência de instalação, de inicialização do app, de hot reload e de hot restart.
- Memória ociosa e por app.
- CPU ociosa.
- Com e sem renderização acelerada, e em modo headless quando aplicável.

## Fora de escopo

Otimizações, que entram em tarefas próprias.

## Critérios de aceitação

- [ ] Script reproduzível, com hardware, versões, imagem do emulador, aceleração e número de amostras registrados.
- [ ] Mediana, p95 e dispersão por métrica nos três alvos, com o mesmo app e o mesmo SDK.
- [ ] Diferenças de configuração que impeçam a comparação são declaradas, e nenhuma conclusão é publicada fora delas.

## Estratégia de testes

Repetição em duas máquinas ou duas sessões frias. Resultados versionados.

## Riscos

Comparações injustas, como cache aquecido em só um alvo.

## Limitações

Válido para o app e as versões medidos.

## Referências

[Validação](../docs/engineering/validacao.md) · [AET-064](064-bench-comparativo.md)
