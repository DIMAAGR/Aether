# AET-069 — Preparar os APKs Android nativos do Visual Probe

**Estado** — Em investigação. APKs e primeira prova de referência preparados.

**Dependências** — [AET-031](031-activity-headless.md), [AET-119](119-substituicao-seletiva-componentes.md) para execução hospedada.

## Entrega

Hello, Counter, Input e Layout são APKs Android próprios, compilados com o SDK. O caso Multi-instance usa o mesmo APK Counter duas vezes. O código do app possui a interface e o estado que os testes observam. As fontes e os oráculos do Android podem ser preparados em paralelo; o fechamento do M06 depende da AET-031.

## Critérios de conclusão

- [ ] Reexecutar o Visual Probe hospedado pela autoridade da AET-119, preservando APKs e oráculos Android já produzidos.
- [ ] Registrar fonte, build, hash, nível de API e recursos gráficos usados.
- [ ] No Android de referência, registrar o frame inicial, os valores após cliques e a sequência de encerramento.
- [ ] Definir os sinais observáveis para comparação no Mac, incluindo contador e conteúdo do frame gerado pelo app Android.
- [ ] Fixar oráculos portáveis para pixels e fontes, escala, eventos, contador e sequência de fechamento. A imagem e o contador devem vir da Activity Kotlin, com entradas reproduzíveis para comparar futuros backends. [Host Native First](../docs/compatibility/host-native-first.md)

[Visual Probe e demais fixtures](../docs/engineering/aether-probe.md#provas-seguintes)

## Execução no Android de referência

Os quatro APKs Java usam SDK 35, com hashes fixados para os artefatos não assinados. Hello apresentou o texto esperado. Counter respondeu a cliques e duas tarefas do mesmo APK chegaram a 2 e 3. Ao voltar da segunda, a primeira ainda tinha 2. Ao voltar de Hello, manteve 2. Essas tarefas Android podem compartilhar processo e não provam isolamento dos workers no Aether. Input exibiu `Olá 世界` e recebeu `android` por entrada de teclado via ADB no campo focado. Layout rolou da primeira até a linha 24.

A execução em janela no Mac, teclado físico e seleção, escala, clipping, simultaneidade dos workers e falha independente continuam pendentes. [Fontes e hashes](../tests/fixtures/visual-probes) · [Harness](../tests/differential/visual-probes.py) · [Evidência](evidencias/069-visual.tsv)
