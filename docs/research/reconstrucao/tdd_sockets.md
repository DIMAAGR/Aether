# AET-243 · Fronteiras de sockets

R243-S1 usa a árvore real de `src/subsystems/linux/sockets` em `90578167` como fixture inicial. Em macOS 27.0 (26A428), arm64, Python 3.11.6 e rustfmt 1.11.0-stable, reproduzir na raiz com o coletor local e a máscara original do terminal.

```sh
mask=$(umask)
~/.local/share/aether-context-tools/bin/evidence-run sh -c 'umask "$1"; shift; exec "$@"' sh "$mask" python3 -B tests/reconstrucao/test_sockets.py -v SocketArchitecture.test_socket_roles_and_imports
```

| Etapa | Saída | Registro local | Observação |
| --- | --- | --- | --- |
| Red inicial | 1 | run-20261228-163652.nicqYGaJ | A fachada ainda implementava `pair` e o IP ainda estava em `inet.rs`. |
| Red definitivo | 1 | run-20261228-163807.lBtddoar | Mesmas duas falhas. Antes do corte restringi a contagem à fachada e aos papéis do mapa. `local::bind` trata um endereço local e tem outra assinatura. |
| Green | 0 | run-20261228-163840.S9jUx0sm | Um teste com dois subcasos. Os 15 pontos de entrada têm dono único e reexportação explícita. |
| Refactor | 0 | run-20261228-163917.dYgfNxUr | Constantes comuns de opções e flags de mensagem passam às duas famílias pela fachada. O controle textual deixou passar dois imports obsoletos. |
| Refactor revisado | 0 | run-20261228-163925.MSDx67El | Corrigidos os imports em `endpoints.rs`. Mesmo caso focal. |
| Inspeção | 0 | run-20261228-163935.FLl6XUjq | Comparação local em Python com `git show 90578167`. Coincidem 30 e 25 funções livres após descontar visibilidade, formatação, qualificação de três caminhos e quatro constantes locais movidas. |

## Responsabilidade e compatibilidade

O despachante Linux continua chamando `sockets` e `sockets::inet`. A fachada conserva a leitura e a escrita de memória validada, a espera e a transferência de pares. `endpoints` reúne admissão, publicação e transições do descritor. Sob a guarda de `FILES`, `app_network_of` recebe a tabela já bloqueada. `options` consulta primeiro o descritor IP e conserva o tratamento de credenciais e buffers locais. A recusa mantém a distinção entre errno e `Pending`.

Dentro de `inet`, o estado, a conexão mediada, a adoção, a espera e o encerramento continuam com `Socket`. `messages` valida memória e prepara os vetores antes da transferência. `options` concentra leitura, escrita e a tradução reutilizada ao adotar um descritor. Os módulos filhos ficam privados, com visibilidade das funções limitada ao ancestral que já as consumia. Os usos exclusivos dos testes estão em `cfg(test)` nas fachadas. Nenhuma chave de cache ou inclusão literal de código apontou para `sockets/inet.rs` na busca. O inventário histórico mantém a origem.

A inspeção comparou byte a byte o sufixo desde o primeiro `#[cfg(test)]` seguido da declaração de módulo, incluindo o teste focal de rede anterior. SHA-256 dos nove testes em `mod.rs` é `c78a0fb3c8e7ced42d0367a4a508129b513c577c8559274780f4af44ff52545a`. Para os nove de `inet.rs` em `inet/mod.rs` é `4dbf87b97765aa58b4a88aa57d7721493029a636ebcebf6e4e8a6129bbe50556`.

O controle textual usa funções livres no formato da árvore, veda importação glob nos quatro filhos e dependência literal de netd em opções e mensagens. A compilação Rust e as provas de comportamento pertencem à validação coordenada. Nenhum teste legado foi executado aqui. Não há nova capacidade configurável para Settings.
