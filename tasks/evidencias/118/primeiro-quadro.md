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

## Entrada durante a atualização do painel

Em `m05-suite-3b14349758`, o Input enviou os cinco passos AppKit, mas a Activity só confirmou dois pares de ponteiro. Em `activity-1b1ea909aeef4fee86670e620b4486f2/authority.stderr`, a mudança de alpha do PopupWindow abriu uma janela entre as confirmações 7 e 8. As duas mensagens recusadas nesse intervalo registram `focus=true acknowledged=false`. O Counter da mesma bateria perdeu o foco antes do segundo clique. As duas falhas têm causas distintas.

O apresentador liga a entrega de eventos após o primeiro recibo e desfaz o vínculo depois de cancelar teclas e gestos no fechamento. Na autoridade Rust, uma mensagem pode aguardar a atualização já oferecida ao listener da cena atual. A fila da camada guarda uma única mensagem e mantém as seguintes no canal. O identificador de atualização cresce dentro da autoridade e é conferido junto com o display e a geração da lista de janelas. A retirada da camada elimina a espera.

Durante a espera, o laço existente observa Binder, desconexão e um prazo monotônico de 250 ms. Esse limite defensivo ainda requer calibração. O prazo não se renova a cada notificação. A entrega exige confirmação explícita, produtor visível, foco e apresentação anterior. Expiração, troca de cena ou perda de autorização recusam o evento. O caminho já confirmado não instala temporizador.

Antes da mudança no Binder, o controle de perda passou na repetição `m05-suite-68d95bc8d5` e o fechamento antecipado passou em `m05-suite-11dfa08e6d`.

## Validação da revisão Rust

- Em `m05-suite-d83e14bfee`, 24/24 casos locais, sandbox e M00. O teste de admissão cobre atualização pendente, confirmação exata, outra geração com conteúdo igual, outro número e retirada do listener. O teste do laço nativo verifica expiração sem tráfego e desconexão. O dashboard passou nos quatro testes de controle, e a identidade visual passou nos nove casos independentes.
- Em `m05-suite-018735d316`, Input, Hello e Counter passaram. A Activity Input recebeu dez eventos, com os três pares de ponteiro e os dois atalhos. Houve 2.868 pixels alterados no painel. A segunda passagem do Input, `m05-suite-fcd1a692cf`, também passou. Nenhuma dessas duas sessões precisou aguardar a confirmação. A retomada após disputa ainda precisa de evidência no APK.
- O Layout não completou o arrasto em `m05-suite-018735d316` e `m05-suite-5b02217ad6`. O controle com dois Counters falhou por entrada incompleta em `m05-suite-010c831940` e passou em `m05-suite-9694a8be02`. O Hello com fechamento antecipado passou em `m05-suite-6eb47d80e9`. Repetições mantêm as tentativas originais e os mesmos critérios de aprovação. O resumo agora registra em `focus_interruptions` os passos suspensos por falta de foco observada pelo ensaio.
- Em `m05-suite-d88c7ce7c9`, o Layout chegou a solicitar 1200 × 750 e registrou os 13 passos de arrasto retidos por falta de foco. O ensaio continua reprovado. A M00 já enfileirada passou em `m05-suite-d50d35cf8f` e não substitui esse resultado.

Para o próximo lote, preparar antes a recuperação da janela e os casos de perda de foco antes e durante o gesto. Exigir a geometria final apresentada antes da rolagem, cancelamento do gesto interrompido sem repetição de eventos e nenhuma entrega sem foco. Repetir isoladamente o Layout após a correção. Reservar a integração e a M00 para o encerramento do lote.
