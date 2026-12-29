# HC1 e HC2 • custo de inventários condicionais

Plano antes da edição do produto, base 630ab7bb. [Fronteiras](revisao_host_context.md). Métodos de `tests.reconstrucao.host_context.HostContext`, com selecao.pilot em diretório privado, rustc isolado e sem Cargo.

- R241-HC1 `test_tls_inventory`. Extrair encode_at e Adapted. O plano e as palavras de entrada são artificiais, sem codificação ARM64 real. Medir alocações no trecho em que não há digest esperado. Restam a cópia do arquivo e o espaço da saída. Excluir exatamente a reserva de 8192 bytes do inventário. Com digest obrigatório conferir os pares em ordem, inclusive offset relativo não nulo, divergência, lista vazia, erro anterior e preservação das saídas com e sem inventário.
- R241-HC2 `test_service_inventory`. Extrair add_svc com marcadores artificiais no lugar dos padrões de instrução, reserva e retorno em dados inertes. Não chamar emissores. A saída já tem capacidade. Não deve haver alocação transitória de inventário quando expected é None. Exigir hash dos pares corretos quando informado, hash vazio obrigatório, divergência e recusa de marcador inválido independentemente do inventário.

A prova usa um contador de alocações sobre System em processo monothread e um observador em lugar de SHA para verificar o conteúdo exato recebido, inclusive ordem e cardinalidade. Não medir tempo. Não invocar asm, ponte, MMU, callbacks, handlers ou funções de sinal do host. Guardar somente o trabalho descartável sem alterar o resultado de autorização, o tratamento de divergência ou as funções reais de hash. Reverter por função e confirmar preservação via comparação de fonte fora dos blocos de coleta.

## Execuções de 29/12/2026

macOS 27.0 arm64, Python 3.11.6 e rustc 1.100.1. Uma seleção por vez no ambiente isolado. SELETOR corresponde ao nome qualificado do método Python.

```sh
~/.local/share/aether-context-tools/bin/evidence-run /bin/sh -c 'umask "$1"; shift; exec "$@"' sh "$(umask)" env CARGO_BUILD_JOBS=1 CARGO_NET_OFFLINE=true nice -n 15 python3 -B -m unittest "$SELETOR"
```

Duas falhas iniciais no instrumento foram separadas dos Reds. Em run-20261229-004316.eCOv6V4S, saída 1, pub(super) não cabia na raiz do piloto. Em run-20261229-004318.CfKOmGbk, saída 1, a contagem também abrangia a constante de continuação de outro caminho. Corrigidas a visibilidade só da cópia e a delimitação dos dois marcadores sintéticos do classificador. Nenhuma regra de produção foi ajustada antes dos dois Reds.

| Caso | Red, saída 1 | Green, saída 0 | Refactor, saída 0 |
|---|---|---|---|
| HC1 | run-20261229-004325.RjKn6jZN | run-20261229-004336.Mc3usttX | run-20261229-004357.4Dcwuz5g |
| HC2 | run-20261229-004328.RN6HQabb | run-20261229-004337.FR764Czw | run-20261229-004358.WWRqkki7 |

Com dois sítios sintéticos e sem referência, HC1 caiu de três solicitações de 12.304 bytes ao todo para duas de 4.112. HC2 caiu de duas solicitações somando 24 bytes para nenhuma, com saída pré-reservada e ponte simulada na pilha. Os números são pedidos observados no alocador da fixture, sem extrapolação para pico residente ou custo do emissor real. Em ambos os casos houve zero chamadas de hash quando opcional ausente e uma por conferência, inclusive para a lista vazia. As recusas anteriores à conferência impediram sua execução.

Green condicionou a reserva e alimentação do inventário à presença da referência. Refactor reuniu referência e vetor no mesmo Option. A comparação com 630ab7bb via ctx_execute confirmou que as mudanças de produção se limitam às linhas dos dois inventários e suas verificações. Uma primeira consulta de comparação teve conflito de nomes em Python e foi corrigida sem repetir nenhuma execução de teste. A revisão usou daily para o estado Git e Context Mode para a busca e leitura focal. Integração e testes congelados não foram executados.
