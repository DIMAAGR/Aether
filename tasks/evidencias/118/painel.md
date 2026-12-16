# Painel de seleção do Input · M06 · 16/12/2026

[Captura da apresentação Metal](input-panel.png) · [Histórico anterior](retomada.md) · [APK assinado](../../../tests/fixtures/visual-probes/signed.lock)

A [campanha](README.md) usa o Input instalado em volume de teste no Mac M3 de 8 GB com macOS 27.0 e páginas de 16 KiB, Rust 1.100.1 e o build release com Keystore. O teste usa eventos AppKit locais e a área de transferência Android do próprio ambiente. Reproduzir no laboratório provisionado com `target/release/aether test visual m06-input-230977eed0`. O coletor evidence-run preservou os fluxos e códigos de saída com restauração do umask do chamador.

## Contrato observado

Antes, a janela auxiliar gerava dois buffers de 54.288 bytes, sem oferta ao apresentador. No lote 5469885042, a camada principal 49 apresentou 19 quadros. A camada 52 do mesmo produtor apresentou os dois buffers RGBA. Foram seis recibos auxiliares incluindo animação e retirada. A primeira composição alterou 2.868 pixels dentro do retângulo [0, 1303, 106, 1421) no destino 1200 × 2667 e zero fora. O teste compara cada linha ao drawable confirmado imediatamente anterior, com o mesmo quadro de fundo. Verifica ainda a sequência de buffers, a devolução do primeiro após o segundo, a retirada do painel e a leitura de Olá no segundo campo. O supervisor recolheu os filhos após o fechamento.

O Rust seleciona um painel visível acima da superfície principal já apresentada, no mesmo ambiente, pacote, UID e PID. A cena deriva posição, escala e opacidade pela hierarquia do WMS. O painel não assume foco. A transmissão utiliza o socket privado da janela. Cada novo buffer exige um descritor somente leitura com tamanho alinhado e proprietário conferido. Alterações de geometria usam o mapeamento vigente e não geram conclusão de buffer Android. A retirada elimina a referência do painel e reapresenta o quadro principal. Metal preserva as referências até concluir o comando. A apresentação usa alfa pré-multiplicado sobre RGBX e recorta nos limites do destino.

A validação cobre um painel simultâneo do Input com buffer CPU completo, sem fence de aquisição pendente. Não demonstra composição arbitrária, troca de densidade, redimensionamento do produtor, cache de painéis, canais de entrada próprios para menus ou equivalência pixel a pixel com Android. A captura é um blit de teste do drawable Metal confirmado, anterior à composição do desktop.

## Controles e falhas preservadas

- c62f0a1cbe falhou no conteúdo. O contêiner foi retirado sem submissão de buffer auxiliar.
- c08c3de4b5 e 3b74343b9b confirmaram os buffers, mas reprovaram a sequência de entrada. No segundo, a janela perdeu foco antes da cópia. A automação agora mantém a ordem e tenta reativar a janela uma única vez antes de desistir. Nada é enviado em segundo plano.
- d986f0eaa1 aprovou a sequência, com 18 quadros principais, dois buffers auxiliares, cinco recibos auxiliares e 44 filhos recolhidos. A comparação de pixels foi acrescentada depois desse lote.
- 075312.RNAPcYTg e 075312.lRDGSQBv passaram nos controles de transporte e identidade. Foram exercitados truncamento, PID alheio, ausência de descritor para metadados de novo buffer e recibos inconsistentes. 075612.IM0RHnut passou no teste de visibilidade, produtor, ordem Z e retirada da camada.

## Regressão gráfica

O lote 5469885042 (075647.508i71LX) passou em 4/4. Foram 19 apresentações principais no Input, uma no Hello, 68 no Counter e 31 no Layout. Cada sessão recolheu 44 de 44 filhos, sem retirada forçada, com retorno 0. O Metal informou uma tentativa descartada no Input e duas no Layout. O apresentador repetiu essas tentativas antes de confirmar. Os descartes não contam como apresentações. O lote verifica funcionalidade e não estabelece uma meta de latência.

A regressão 6c803000e7 (075845.GWxjdtRl) aprovou 23/23, incluindo Clippy, sandbox e M00. O sandbox registrou cinco recusas, seis verificações de revogação e 42 filhos recolhidos. A etapa tests/verify.sh registrou 395 testes Rust aprovados.
