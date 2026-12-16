# M06 · Operações antes da primeira apresentação

Em 16/12/2026, no Mac M3 com 8 GB, macOS 27.0 arm64, páginas de 16 KiB, Swift 6.4 e Cargo 1.100.1. Fixtures próprias assinadas do Android 15 em volumes instalados. O coletor evidence-run restaura a umask do chamador no processo observado. Os identificadores abaixo apontam para sessões locais em `target/differential`.

## Contrato

AppKit pode expor a janela enquanto Metal ainda não confirmou o primeiro drawable. O apresentador deve manter o canal até o recibo real, consolidar pedidos de fechamento e enviar um único pedido ao produtor autorizado. Fechar tem precedência sobre mudar de tamanho. Sem fechamento, somente a última geometria pendente deve chegar ao Android quando a janela tiver foco. Nenhuma tecla ou gesto iniciado antes da admissão da entrada deve produzir uma soltura avulsa.

O controle usa AppKit no próprio apresentador de laboratório antes do primeiro desenho. Não injeta mensagens Binder ou recibos. O build normal exclui o acionamento automático. EOF inesperado, falhas de apresentação e limites de espera continuam sujeitos ao supervisor.

```sh
target/release/aether test visual --early-close m06-hello-ba0a56b8ac
target/release/aether test visual m06-layout-5a03477127
target/release/aether test visual --pair --lose-guest m06-counter-ba0a56b8ac m06-counter-06653d3d0f
```

## Evidência observada

- Antes, em `m05-suite-8663417ddd`, o primeiro pedido de fechar o Hello derrubou o apresentador. O supervisor registrou `Visual preview input revoked` e a execução saiu com código 5. Essa reprodução explica uma forma de obter o erro. A causa do episódio anterior do Counter sem diagnóstico (`084821.uegrkGQF`) permanece indeterminada.
- Em `m05-suite-7a40bfdf30`, dois pedidos de fechamento produziram um adiamento e um envio após a apresentação do quadro 1. A janela 20087 recebeu conteúdo do APK. O processo 21210 teve um único finish aceito, pausa, parada e destruição. O supervisor recolheu 44 de 44 processos, sem encerramento forçado.
- Em `m05-suite-ad8251101c`, o Layout passou por 270 × 480 e 300 × 480 pontos antes da primeira apresentação. O primeiro pedido entregue foi 1200 × 1920 pixels. Houve 15 atualizações durante o redimensionamento contínuo, passagem por 1200 × 1200 e 1200 × 750, retorno a 1200 × 2667, gesto de rolagem e 44 de 44 processos recolhidos sem força.
- Em `m05-suite-d777eb83b5`, as duas janelas perderam foco após um clique cada. O ensaio de perda do segundo convidado falhou por sequência incompleta. Em `m05-suite-5cf2897759`, o Input registrou `selection focus timeout step=1`. Preservar essas tentativas e exigir a sequência inteira na repetição.

Os eventos locais exercitam o caminho da janela até o APK. Ainda faltam validações físicas em duas escalas e de tela cheia. Esses casos também não demonstram liberação de uma infraestrutura Android compartilhada pelas duas sessões.
