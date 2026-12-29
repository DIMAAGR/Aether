# AET-249 · Identidade de página e prontidão para desenho

## Plano sobre e8b1e115

[Fluxo por método](presenter_fila_d264.md) · [Prova de cancelamento do leitor](tdd_web_fetch.md).

O contrato de [WebView.postVisualStateCallback](https://developer.android.com/reference/android/webkit/WebView#postVisualStateCallback(long,%20android.webkit.WebView.VisualStateCallback)) exige que o desenho seguinte incorpore o estado solicitado. [WebView no AOSP](https://android.googlesource.com/platform/frameworks/base/+/refs/heads/main/core/java/android/webkit/WebView.java) delega ao provedor. O retorno de uma expressão constante em Page não cobre essa exigência. Usar uma confirmação do produtor de imagem com [afterScreenUpdates](https://developer.apple.com/documentation/webkit/wksnapshotconfiguration/afterscreenupdates?language=objc). Limitar a região a um ponto lógico dentro da vista. Descartar a imagem, não exportar pixels. Uma falha ou geração substituída não satisfaz a barreira. Não atribuir equivalência Android sem coleta diferencial do desenho. O suporte completo a estados fora da janela depende dessa prova.

- WP1 entrega uma resposta de avaliação JavaScript antes do sinal visual. Manter o id long do solicitante em Java, enviar o pedido visual em COMMAND e só completar uma resposta positiva de REPLY na thread principal. WP2 destrói a página entre Binder e o handler de callback, e repete a entrega sem destruir. Validar a vida no consumo e na entrada.
- WP3 troca o número de página de uma resposta e remove uma página com pendências. Link era para preservação. Sua tabela retém o consumidor e usa apenas o número da pergunta, sem dono para cancelar. Se o teste falhar, revisar somente a posse das esperas e o término dos leitores. Conservar o framing, os cookies de página zero e os checks do chamador. Não invocar cliente ou close sob o monitor. Não mudar a forma de saída de mensagens nesta etapa.
- WP4 observa dois pedidos antes da confirmação de desenho, ordem, erro e saída. Uma requisição em andamento não serve de prova para outra chegada depois dela. O Swift responde por página e por solicitação. Cada pedido explícito tem custo de captura, fora do caminho sem observador.
- WP5 cobre a cópia do histórico, troca de conteúdo com o mesmo tamanho e índice e índice inválido. WP6 verifica endereços e assinaturas da API pública refletida por Dispatch, mais a separação entre carregamento, retorno e histórico. Manter WebViewProvider como único ponto de entrada e evitar mutação da cópia entregue ao aplicativo. Revalidar WF6 após recompilar. Voltar provedor, digest e consumidor Swift em conjunto. Nenhum novo controle de Settings ou capacidade de host.
## Provas dirigidas em 29/12/2026

Ambiente e reprodução como em [WF1–6](tdd_web_fetch.md), trocando o seletor por R249-WP1 a R249-WP6. Prefixo run-20261229-.

| Caso | Red | Green | Refactor |
| --- | --- | --- | --- |
| WP1 | 051121.PSTdXEye | 051308.ZrP3qjSI | 051648.pmtOk5Y8 |
| WP2 | 051121.y8kZrm5G | 051309.sEW8DN68 | 051649.DXCv7YVt |
| WP3 | 051122.TWi1kqNj | 051310.i8GaPdt7 | 051649.fXqcgxJR |
| WP4 | 051129.WY31YWTx | 051310.ZMtYpLB2 | 051650.fWC8xFAp |
| WP5 | 051059.JaD9C59m | 051313.A88yW1Hn | 051650.Eh9hbkhV |
| WP6 | 051059.zyqho90K | 051314.vbsV3yOh | 051650.GH5kWBm5 |

Em WP1 uma expressão constante bastava, WP2 entregava um callback revogado e WP3 consumia a resposta errada. A partir de WP3 o mapa inclui o dono da pergunta, libera só suas pendências na saída, mantém a página global de cookies e drena leitores no encerramento do canal. O envio já sincronizado de fragmentos continua indivisível. A entrada de Link no mapa passa de preservação a revisão local por essa evidência. WP4 teve primeiro um erro de importação do dublê Swift em 051122.wsvB7hRX. Após importar CoreGraphics o controle acusou falta de pedido de frame. O teste emite dois sinais em ordem inversa, o segundo sem imagem, e encerra a geração antes do terceiro. Observa negação para 12, sucesso para 11 e nenhum envio para 13.

WP5 e WP6 começam como controles estruturais. O primeiro também testa duas listas de mesmo tamanho com conteúdo diferente. O segundo fixa 56 assinaturas refletidas, incluindo sobrecargas. Navigation normaliza a entrada, PageCallbacks delega ao cliente e PageHistory encapsula as cópias. Page verifica a vida na entrega e ao receber uma chamada. Cada barreira usa uma captura de um ponto, sem captura periódica. A prova usa produtores controlados e não mede o custo de renderização de uma WebView real. Continuam pendentes o desenho no host, os controles diferenciais de compatibilidade e a medição do custo por pedido.
