# AET-250 · plano de controles para a janela Rust

Base 93520ed5, [revisão de métodos e escopo](revisao_window_inputs.md). Planos antes de edição em produto. Rustc standalone, `selecao.pilot`, `allocations.FRESH_COUNTER`. O contador observa alloc, exclui realloc e não mede tempo, frequência real de uso ou custo de AppKit. Os módulos puros são incorporados por caminho ao piloto, sem publicar eventos, navegar, abrir arquivos de usuário ou chamar a janela.

- R250-W7 `tests.reconstrucao.window_inputs.WindowInputs.test_keystroke_work`. Comparar teclas acentuadas compostas e decompostas, modificadores, letras equivalentes, entrada inválida inclusive ao final, repetição, perda de foco com toque ativo e cancelamento único. Exigir ausência de vetores de busca, inclusive quando nada é traduzido, e retirar a coleta intermediária do fluxo de teclas. Medir após aquecer o mapa com uma tecla diferente. Preservar o vetor entregue ao chamador.
- R250-W8 `tests.reconstrucao.window_inputs.WindowInputs.test_desk_work`. Validar consumo do clique, foco, prazo, recusa sem efeito de sintaxe inválida, rótulos públicos e internos, promessa de arquivo e preservação de quebra de linha no caminho. Medir validação pura e rejeição sem alocação, permissão e Show com apenas as duas strings necessárias de cada saída. Preservar os formatos e a autoridade atual.

A prova de custo diz respeito à implementação Rust isolada. Não executar os vetores legados, Swift ou UI. Reverter separadamente as mudanças em cada módulo se houver mudança de sequência, elegibilidade, resposta ou efeitos laterais.

## Resultados de 28/12/2026

macOS 27.0 arm64, Python 3.11.6, rustc 1.100.1 edição 2024. Um seletor por execução com diretório temporário próprio. SELETOR é um dos dois nomes completos acima.

```sh
~/.local/share/aether-context-tools/bin/evidence-run /bin/sh -c 'umask "$1"; shift; exec "$@"' sh "$(umask)" env CARGO_BUILD_JOBS=1 CARGO_NET_OFFLINE=true nice -n 15 python3 -B -m unittest "$SELETOR"
```

| Caso | Red, código 1 | Green, código 0 | Refactor, código 0 |
|---|---|---|---|
| R250-W7 | run-20261228-234511.b9FSuGqV | run-20261228-234533.TApOoJxd | run-20261228-234556.WZjOzRsC |
| R250-W8 | run-20261228-234506.RB6s578U | run-20261228-234534.XG1Fu5hs | run-20261228-234558.l38Y2cwJ |

W7. O primeiro Red run-20261228-234503.YCQhpRRg mostrou 6 e 5 alocações na composta e na rejeição. Antes de alterar produto, a segunda captura imprimiu também o total da sequência. Os três valores passaram de 6,5,16 para 1,0,3. accented percorre pares diretamente e Input::key_down usa peekable para reter o último golpe traduzido sem coletar presses. Refactor calcula a letra do novo golpe uma vez por golpe e documenta o sufixo rejeitado. O caso escolhe uma letra da última linha da tabela. Não generalizar a contagem para qualquer acento ou para um mapa ainda sem nós.

W8. Permissão malformada, permissão válida, Show e nome público passaram de 1,3,3,1 para 0,2,2,0. Desk::ask separa os campos fixos antes de consumir a promessa. web identifica o sufixo e valida rótulos sobre o texto de origem. Refactor recusa host longo antes de buscar o último ponto e documenta o caminho com quebra de linha. Preservadas recusas de esquema e rótulo, elegibilidade e consumo. O gesto de instalação sem promessa segue fora da decisão Rust.

A conferência de integridade por Context Mode comparou contra 93520ed5 o bloco de testes de actions.rs (SHA-256 15121b5cb67ed6165d08e9533d7411161bc443660b4772966941700f25023b09), geometry.rs e window/tests.rs, todos idênticos. As consultas ao índice e a leitura dos consumidores separaram o custo da camada pura do produto em operação. Resumos Git via daily. Sem execução de baterias, integração visual ou alegação de paridade de todos os vetores. Sincronização pelo coordenador.
