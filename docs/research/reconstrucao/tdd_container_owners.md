# AET-247 · API e responsabilidades do container instalado

Plano sobre 08662da8. Retomar [caminhos e custos](revisao_container_fluxos.md) e [leituras](tdd_custo_container.md). A fachada mantém a API pública, instalação e publicação de launcher, a política de instalação em install_received e os testes locais. A divergência sobre linhagem na seleção do signatário pertence ao checkout do mantenedor. Não transportar essa decisão para o índice. Na distribuição preservar as palavras e o contexto dos dois lados desse trecho.

A transação no sistema de arquivos já é responsável por reserva, ocultação e recuperação. Mover o preparo do recibo e dos APKs para publication.rs, preservando o arquivo de transação existente e o teste avulso de publicação. location trata descritor, recibo e lease. approval trata prévia e pedido da loja, inventory reúne verificação da instalação e enumeração, removal trata armazenamento e retirada. Todos continuam sob visual::container. Não transformar o nome do aplicativo em autorização ou trocar verificação por cache. A separação não concede nova opção de Settings.

- CO1 garante API, posição das decisões, nomes dos donos e os três blocos congelados por hash.
- CO2 testa a recusa de atualização pelo comportamento do leitor de decisão já controlado. Garantir que a chamada continue atravessando a verificação de versão e assinatura e não aceite movimento parcial. Preservar os demais focais de atualização.
- CO3 controla que a verificação de APK e a enumeração permaneçam no local certo sem perda de controles de erro. Repetir seletivamente as montagens atingidas nos casos de substituição, leituras, splits, perfil e catálogo. Verificar o patch nas duas cópias antes de aplicar. Reversão por fachada e folhas em conjunto, conservando o delta original.
## Execução em 29/12

Prefixo run-20261229-. A montagem usou macOS 27 ARM64, Python 3.11.6 e rustc 1.100.1. CO1, CO2 e CO3 falharam em 052949.FKXOlSVh, 052949.m17iSP0t e 052951.w1MbPG6d pela ausência dos donos. A semântica original de mesmo signatário, versão inferior e pacote sem assinatura não exigiu mudança. A projeção privada 053017.pa463yh3 reaplicou o patch com contexto na cópia do índice e comparou os bytes com a projeção da árvore de trabalho. Aplicação 053045.yQq965nI. Uma única diferença local, mantida em install_received.

CO1 e CO3 passaram em 053108.S6V7jXjv e 053108.Xls6QlUu. CO2 em 053108.uPQLnQzq apontou a leitura da localização antiga de update_identity.py após interrupção do ajuste de selecao.py. Corrigida a seleção de fontes, CO2 passou em 053117.YzHhA8GE. Os demais controles diretamente afetados estão abaixo. Cada ID usa o nome exato da terceira coluna de cases.tsv com `python3 -B -m unittest`. A montagem container_source.py reúne apenas as folhas necessárias e compensa o nível de visibilidade do recorte. Cargo verifica separadamente os módulos reais. Após restringir os imports de remove e storage_of ao teste, CO1 a CO3 passaram em 053842.8G3lI7os, 053842.18iY6EQa e 053843.A70QrKCn.

| Controle | Recibo |
|---|---|
| R247-E1 | 053120.5xEhi3L2 |
| R247-E2 | 053120.UKX4sX1o |
| R247-E3 | 053120.XoDGQMeP |
| R247-C1 | 053121.GrMst7l9 |
| R247-C2 | 053121.CfsXS7nl |
| R247-C3 | 053122.P2nsnlcO |
| R247-AR1 | 053122.xk3PHabS |
| R247-AR2 | 053123.Q5ZKAeIt |
| R247-AR3 | 053123.nsfwivvK |
| R247-AR4 | 053124.j4S5jtKq |
| R247-AR5 | 053124.qinygcGQ |
| R247-AR6 | 053124.1hlUmCNu |
| R247-SET1 | 053125.ktc2vYcj |
| R247-SET2 | 053125.3ykYirLq |
| R247-SET3 | 053126.sOy78R90 |
| R247-SET4 | 053126.rJRVKHzh |
| R241-UPI1 | 053127.VKSZ2Kma |
| R241-UPI2 | 053127.ACTeQ1CH |
| R241-UPI3 | 053128.G0sIxV41 |
| R241-UPI4 | 053129.16dNkzr2 |
| R241-UPI5 | 053129.M2K2rJHr |
| R245-NEXT1 | 053130.AICy80fx |
| R245-NEXT2 | 053130.61IGw2ld |
| R245-NEXT3 | 053131.wErGZdZ6 |
| R245-NEXT4 | 053131.OfVqpReQ |
| R245-NEXT5 | 053132.Ls0pOv5B |
| R245-NEXT6 | 053132.vxhU8c8I |
| R245-NEXT7 | 053132.EshUVl9h |
| R245-NEXT8 | 053133.k3loV7M1 |
| R245-NEXT9 | 053133.332IeXQu |
| R247-NI1 | 053134.yo5V7s0j |
| R247-NI2 | 053134.bahPX2Kt |
| R247-NI3 | 053135.aFRPE3PC |
| R247-NI4 | 053136.QqtfOvUk |
| R247-NI5 | 053136.GDJNHNss |
| R247-PW1 | 053137.UZFxuAi0 |
| R247-PW2 | 053137.7yCnfZiO |
| R247-PW3 | 053138.xOwO4OKz |
| R247-PW4 | 053138.VMpg15nM |
| R249-NBO1 | 053139.PkTl0Z7g |
