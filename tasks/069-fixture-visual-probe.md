# AET-069 — Preparar os APKs Android nativos do Visual Probe

[Campanha de 16/12](evidencias/118/README.md) · [Matriz de admissão](evidencias/118/matrix.md).

[Counter instalado](evidencias/033-counter-host.md) · A janela interativa lê a memória compartilhada via Metal. Cliques e quadros sucessivos observados no APK. O fechamento e a validação entre consumidores têm critérios próprios.

[Prévia do Hello instalado](evidencias/069-hello-host.md) · O primeiro buffer chegou ao AppKit.

[ADR 072](../docs/decisions/decisoes.md#adr-072--m06-com-autoridade-composta) · Começar pelo Hello original. A captura da referência serve somente ao controle de pixels.

**Estado** — Concluída · 6/6 critérios. Quatro APKs próprios, regiões, estados de interface, encerramento e comparação com Android 15. [Evidências e regressão](evidencias/118/lote-m06.md) · Aprovada.

**Dependências** — Preparação independente da execução no Mac. A validação hospedada requer [AET-032](032-superficie-2d-macos.md) e [AET-033](033-entrada-e-foco.md).

## Entrega

Hello, Counter, Input e Layout são APKs Android próprios, compilados com o SDK. O caso Multi-instance usa o mesmo APK Counter duas vezes. O código do app possui a interface e o estado que os testes observam. As fontes e os oráculos do Android podem ser preparados em paralelo; o fechamento do M06 depende da AET-031.

## Preparação

- [x] Registrar fonte, build, hash, nível de API e recursos gráficos usados.
- [x] No Android de referência, registrar o frame inicial, os valores após cliques e a sequência de encerramento.
- [x] Definir os sinais observáveis para comparação no Mac, incluindo contador e conteúdo do frame gerado pelo app Android.
- [x] Fixar oráculos portáveis para pixels e fontes, escala, eventos, contador e sequência de fechamento. A imagem e o contador devem vir da Activity Java, com entradas reproduzíveis para comparar futuros backends. [Host Native First](../docs/compatibility/host-native-first.md)

[Visual Probe e demais fixtures](../docs/engineering/aether-probe.md#provas-seguintes)

Fixar por APK o SDK 35, tema Material Light, densidade, orientação, tamanho do display, hierarquia e captura PNG no mesmo passo. Para texto comparar conteúdo Unicode e limites do nó, registrando fonte e escala. Para Layout comparar o recorte visível antes e depois da rolagem. Excluir decoração do sistema da comparação do conteúdo. Preservar as capturas completas para diagnóstico.

## Validação hospedada

- [x] Com AET-032 e AET-036, apresentar os buffers dos mesmos APKs assinados, registrar tamanho, formato, clipping, cores e diferenças por região com o oráculo Android.
- [x] Com AET-033, comparar entradas, contador, seleção, fechamento e continuidade do outro consumidor. Repetir a retirada por falha com AET-039.

## Execução no Android de referência

Os quatro APKs Java usam SDK 35, com hashes fixados para os artefatos não assinados. Hello apresentou o texto esperado. Counter respondeu a cliques e duas tarefas do mesmo APK chegaram a 2 e 3. Ao voltar da segunda, a primeira ainda tinha 2. Ao voltar de Hello, manteve 2. Essas tarefas Android podem compartilhar processo e não provam isolamento dos workers no Aether. Input exibiu `Olá 世界` e recebeu `android` por entrada de teclado via ADB no campo focado. Layout rolou da primeira até a linha 24.

A referência isolada não exercitou teclado do Mac, seleção, escala, clipping nem retirada entre sessões. Ver [provas hospedadas](evidencias/118/lote-m06.md). [Fontes e hashes](../tests/fixtures/visual-probes) · [Harness](../tests/differential/visual-probes.py) · [Evidência](evidencias/069-visual.tsv)

## Repetição em 15 dez. 2026

O build Java 200404.1KQpPOVO validou os quatro hashes sem assinatura. Nas duas primeiras tentativas o XML mostrou o ANR do System UI sobre Hello (incluindo 201728.corNcGMa). A tentativa 202301.w0tpbjHA não obteve XML na preparação. Em 202435.gGYLNNaW a conferência antes da instalação não evitou o mesmo ANR. Preservados os quatro APKs assinados dessa tentativa.

Em 203009.QKtI5Fh8, reinstalados os mesmos arquivos no AVD dedicado API 35 de 16 KiB, ocorreu ANR antes do exercício. O controle escolheu Wait uma vez, confirmou o desaparecimento do diálogo e invocou a rotina exercise original. Houve doze capturas e desinstalação dos quatro pacotes. A [tabela](evidencias/069-referencia.tsv) registra os resultados de 203212.o0PlCogk. Conferir texto e pacote no XML, rotação zero e PNG 1080 × 2400, 420 dpi e escala de fonte 1,0. Arquivos locais em target/differential/visual-probes/ref-m05-close4 (APKs) e ref-m05-close5 (XML e PNG). Hash integral serve à rastreabilidade. Falta o oráculo portátil de pixels e fontes por região para comparar o backend hospedado.

## [Retomada gráfica de 16/12/2026](evidencias/118/retomada.md)

Hello, Counter, Input e Layout passaram na bateria hospedada. Naquela rodada, o diferencial de Layout ficou aberto. A [comparação posterior](evidencias/118/lote-m06.md) confere as regiões e a rolagem até a linha 24.

[Painel de seleção do Input](evidencias/118/painel.md) · Dois buffers RGBA apresentados sobre a superfície principal, com retirada, conferência de pixels e foco preservado no campo Android.

[Redimensionamento contínuo](evidencias/118/resize.md) · O Layout recalculou o conteúdo no quadrado, na paisagem e no retorno ao retrato. A densidade do display permaneceu fixa.
