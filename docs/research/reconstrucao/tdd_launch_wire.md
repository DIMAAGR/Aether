# AET-241 · Mensagens do cliente Shell

[Decisões por método](revisao_launch_wire.md) sobre 9d74936e. Pilotos Rust 2024 fora do runtime. LA1 constrói a sequência esperada independentemente em Python, confere bytes e ordem, testa recusas em cada etapa, sinais e ausência de crescimentos do vetor de cada pedido. A resolução usa um dublê. LA2 injeta os quatro tipos de falha de laboratório, exige uma mudança de byte na vez certa, erro em mensagens curtas e nenhuma alocação para procurar o sufixo. LA3 injeta stderr quebrado para confirmar o status de ActivityInfo, liberação do slot e recusa de resposta com objetos ou erro de liberação. Sem conexão com PackageManager, ActivityManager ou artd.
## Resultados de 29/12/2026

macOS 27 arm64, rustc 1.100.1, prefixo run-20261229-. `python3 -B -m unittest tests.reconstrucao.launch_wire.LaunchWire.test_sequence` com um método por vez. Red saiu 1 e os demais saíram 0.

| Caso | Método | Red | Green | Refactor |
| --- | --- | --- | --- | --- |
| LA1 | test_sequence | 010134.9wYDmFnv | 010233.gGPtUOBu | 010257.QoCYKZu1 |
| LA2 | test_fault | 010215.3xqUJAsf | 010234.IaYhogdb | 010258.Uc7I4SRp |
| LA3 | test_diagnostic | 010206.JsmeixYO | 010235.Q64NIQky | 010259.EeM26DuW |

No caso curto, 30 realocações dos pedidos passaram a zero. O nome longo também ficou sem crescimento. Contar separadamente a alocação inicial, que continua em cada mensagem. O componente para exibição é simulado. A busca pelo sufixo fazia duas alocações e agora dispensa ambas. O primeiro Red de LA2, 010206.VbvK6GjP, incluía abertura de stderr. Repetido com aquecimento idêntico nos dois lados. Diagnósticos quebrados preservaram sucesso, recusa e liberação de slot nas fronteiras exercitadas. A saída padrão do protocolo continua obrigatória.
Após retirar imports redundantes indicados por Cargo com counter-audit, LA1–3 passaram de novo em 010405.C8elxOZT, 010407.UmF8EbUw e 010407.7M0ob16q.
