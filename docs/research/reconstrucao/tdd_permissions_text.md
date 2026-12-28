# AET-252 · Texto e argumentos de permissões

Base `e0801c84`. Recorte de `src/interfaces/cli/permissions.rs` após a filtragem no Core. As decisões em `indices/revisoes.tsv` para listagem e gravação descreviam outra revisão. Neste recorte os três métodos mudaram. A comparação com a base confirmou a igualdade do trecho anterior a `text`, inclusive JSON, e do módulo legado de testes.

| Símbolo | Antes | Agora e limites |
|---|---|---|
| `text` (75) | Lia o resultado para consultar bloqueio e outra vez para obter pedidos. Cada linha passava por `format!` e concatenação. | Examina os dois resultados em sequência, com a mesma mensagem de indisponibilidade. Só compara o nome da permissão se o macOS bloqueou notificações. `writeln!` escreve no buffer de saída. Mantém largura 11, espaço, acentos, sinal de multiplicação, ordem e quebra final. |
| `list` (99) | Copiava todas as referências dos argumentos para um vetor antes do reconhecimento. | Consome por empréstimo apenas o prefixo opcional de pacote e reconhece os três sufixos autorizados. Um nome de pacote pode coincidir com uma opção. Conserva a consulta única ao Core, os canais de saída e o erro de filtro vazio. O formato JSON segue no codificador anterior. |
| `decide` (132) | Construía o vetor inclusive ao rejeitar sintaxe, com ação e pacote no mesmo bloco das permissões. | Valida ação e presença de nomes antes da conversão. Um nome usa array local. Vários usam uma única fatia de `&str` construída sobre um vetor apenas dos nomes. A API recebe a escolha inteira na mesma chamada, com ordem e duplicatas. Separar gravações poderia alterar o comportamento em falha. |

## Prova focal

Python 3.11.6, rustc 1.100.1, macOS 27.0 26A428 arm64. `tests/reconstrucao/permissions_text.py` extrai os três métodos e constantes reais. `selecao.pilot` compila o recorte em diretório temporário. `allocations.FRESH_COUNTER` conta novas alocações via `alloc`, excluindo `realloc`, capacidade em bytes e tempo. No texto conta até retornar a string. Em comandos conta desde a entrada até a primeira chamada de uso ou despacho, antes da captura da trace. A fixture substitui Core, JSON, códigos de saída e emissão no terminal. Verifica textos reais dos métodos e ordem de chamadas, sem demonstrar integração com Settings, persistência, bytes do JSON ou E/S real.

| Caso | Red (1) | Green (0) | Refactor (0) | Resultado |
|---|---|---|---|---|
| R252-TXT1 · test_rows | 183745.9jM1U5Ou | 183807.hndVxk6F | 183845.vscSwppx | 4 e 64 linhas passam de 5 e 65 alocações a 1 e 1. Quatro decisões, bloqueio ativo e inativo, vazio e erros interno e externo. |
| R252-TXT2 · test_listing | 183731.sclNL31r | 183809.V4qqktFO | 183846.sKdVd8R1 | 14 chamadas com seis formas aceitas, pacote ausente, erro do Core e seis formas inválidas. De 1 alocação para cada entrada não vazia a 0 em todas. |
| R252-TXT3 · test_decisions | 183732.YEuROd39 | 183810.fa0bvD5l | 183847.RhtZziyf | Nove chamadas entre uso, permissão única e erro de gravação. De 1 por entrada não vazia a 0. O lote de três nomes continua em 1. |

IDs relativos a `run-20261228-`. Antes do Red de TXT1 a execução `183729.zDdH2rUI` falhou por acesso privado a `text`. Um invólucro só na fixture resolveu a visibilidade. Os três Red falharam nas contagens depois dos controles funcionais. Green removeu temporários e Refactor explicitou as saídas antecipadas, o loop e o filtro de pacote. `rustfmt --edition 2024 --check src/interfaces/cli/permissions.rs` saiu com 0 em `183847.WB00ETeE`. Nenhuma bateria, teste legado ou build de produto.

## Reprodução por caso

```sh
mask=$(umask)
~/.local/share/aether-context-tools/bin/evidence-run sh -c 'umask "$1"; shift;exec "$@"' sh "$mask" python3 -B -m unittest -v tests.reconstrucao.permissions_text.PermissionsText.test_rows
~/.local/share/aether-context-tools/bin/evidence-run sh -c 'umask "$1"; shift;exec "$@"' sh "$mask" python3 -B -m unittest -v tests.reconstrucao.permissions_text.PermissionsText.test_listing
~/.local/share/aether-context-tools/bin/evidence-run sh -c 'umask "$1"; shift;exec "$@"' sh "$mask" python3 -B -m unittest -v tests.reconstrucao.permissions_text.PermissionsText.test_decisions
```
