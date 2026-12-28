# AET-249 · buffers de saída de RemoteContext

Base `96e3a26f`, escopo B3 e B4 da [revisão por método](revisao_context_transport.md). BUF1 a BUF4 são os identificadores de execução deste corte. Nenhuma mudança no servidor, em `parcel.rs`, na política de permissões ou nos testes legados. A comparação com a base encontrou sete métodos alterados e confirmou o mesmo conteúdo a partir de `free_buffer`. O recorte não introduz configuração ou opção de Settings.

## Decisões por método

| Método de `src/subsystems/android/binder/context_transport.rs` após a mudança | Alteração e limite |
|---|---|
| `compute_access` 112 | Reserva o quadro inteiro depois do limite de 768 bytes. O pedido soma opcode, oito bytes de TID, dois de tamanho e corpo. O cálculo anterior ignorava o TID. |
| `suspend_blocker` 251 | Usa 257 bytes locais e transmite só o prefixo e o nome. O limite u8 é aplicado antes de construir a fatia. Vazio continua selecionando os opcodes de autosuspend. |
| `submit_parcel` 273 | Antes da reserva, exige os limites do codec para corpo e número de offsets. Soma 21 bytes do cliente, dois de tipo e contagem, oito por offset, quatro de comprimento, payload e até 36 de região se houver. O teto é 262719 bytes. O maior sufixo atual é o nome Settings. O codec continua dono dos tipos, da validação e da escrita. |
| `thread_exit` 311 | Nove bytes locais para opcode e TID. |
| `receive_parcel` 324 | Treze bytes locais para opcode, TID e slot. NODE_WORK precede o ramo waitable. O leitor de resposta foi preservado. |
| `acknowledge` 428 | Dezoito bytes locais para opcode, tipo, binder e cookie. |
| `retire` 442 | Dez bytes locais para opcode, force e binder. |

A reserva antes da cópia evita crescimento durante a montagem. O envio continua usando `exchange_with_file` com o parcel original e a mesma limpeza por `parcel.clear` ou `CLEAR_BUF` depois da troca, inclusive em erro. Uma região menor que o máximo deixa até 32 bytes de capacidade adicional. Um parcel local de tamanho permitido mas combinação inválida de região pode reservar o corpo antes da rejeição pelo codec. Não existe buffer compartilhado ou retenção entre pedidos. Se o formato de região crescer, reavaliar o limite e incluir a nova espécie no piloto. A reserva é uma otimização, não substitui os limites do codec. Para reverter, restaurar a montagem anterior por grupo de métodos, sem alterar o outro lado do canal.

## Medição e controles

macOS 27.0 26A428 arm64, rustc 1.100.1, Python 3.11.6. O piloto de `tests/reconstrucao/transport_buffer.py` extrai os métodos reais, o leitor de acesso, as constantes de protocolo, `write_parcel`, `write_payload` e a limpeza volátil. O processo é temporário e usa somente dados sintéticos. Antes da chamada zera os contadores de alloc e realloc. Na entrada da troca simulada, antes de decodificar a resposta, registra os dois contadores e exige uma única chamada, bytes independentes e o mesmo endereço do parcel. As respostas de acesso usam UnixStream local. O custo exclui preparação, leitura da resposta e transporte real. Nenhum resultado representa tempo de CPU, número de syscalls, memória residente ou tráfego Binder integrado.

| Caso | Entradas e controles | Red | Green e Refactor |
|---|---|---|---|
| R249-BUF1 · `test_access` | Pedidos com 0, 1 e 768 bytes. 769 recusado antes da troca. Resposta válida, truncada ou acima do limite. Status 2 e 5. | Uma alocação por quadro e 2, 2, 1 realocações. | Uma alocação por quadro e zero realocações. |
| R249-BUF2 · `test_submission` | 30 quadros de CALL ou REPLY, sem região e nas cinco espécies. Corpo até 256 KiB e até 64 offsets. Confere zeros e extensão da limpeza após sucesso e recusa, preserva entrada, recusa excesso de corpo, offsets e Graphics sem leitor. | Uma alocação e 3 a 9 realocações por quadro. | Uma alocação e zero realocações por quadro. |
| R249-BUF3 · `test_fixed_requests` | Dez pedidos, quatro pares de seleção de receive, TID multibyte, slot 31, cookie e força. Status 0, 2, 5 e 7 nos ramos aplicáveis. | Uma alocação e 1 ou 2 realocações por pedido. | Zero alocações e realocações. |
| R249-BUF4 · `test_suspend_names` | Seis pedidos, 0, 1 e 255 bytes nos dois sentidos. Recusa 256 sem despachar. Sucesso, permissão, entrada inválida e pressão. | Uma alocação por pedido, crescimento para cada nome não vazio. | Zero alocações e realocações. |

O piloto usa uma representação reduzida de Parcel com indicadores de presença para os arquivos. Não entrega FDs, não cobre tube, transferência de objetos, leitura de parcel completo ou validação de políticas. As combinações são vetores de teste da serialização, não concessões válidas de produção. A verificação de limpeza usa o corpo de `wipe` seguido de uma asserção na cópia de teste, sem registrar o conteúdo dos quadros.

## Evidência

Cada sufixo pertence a `run-20261228-`. A primeira tentativa BUF1 `191604.75o3gdjs` encontrou E0433 antes do Red. O piloto colocava os métodos na raiz e precisou remover `pub(super)` apenas na cópia. Os quatro Red seguintes falharam nas contagens depois dos controles funcionais. Green aplicou a reserva e os arrays. Refactor explicitou as parcelas da capacidade e limitou o nome à fatia transmitida.

| Caso | Red (1) | Green (0) | Refactor (0) |
|---|---|---|---|
| R249-BUF1 | 191618.Ni18flNp | 191648.48oWF41y | 191704.vtMx7cHJ |
| R249-BUF2 | 191624.vy6ZjHgF | 191649.qjatoMkk | 191705.6SQ12WjD |
| R249-BUF3 | 191627.MmrPpnmX | 191650.vqgFuMs9 | 191706.X1gu48IB |
| R249-BUF4 | 191627.DJID5yr5 | 191651.mjRpCA4t | 191706.UN7KNmBt |

Reprodução individual a partir da raiz, sem Cargo ou seleção de casos antigos.

```sh
~/.local/share/aether-context-tools/bin/evidence-run /bin/sh -c 'umask "$1"; shift; exec "$@"' sh "$(umask)" python3 -B -m unittest -v tests.reconstrucao.transport_buffer.TransportBuffer.test_access
~/.local/share/aether-context-tools/bin/evidence-run /bin/sh -c 'umask "$1"; shift; exec "$@"' sh "$(umask)" python3 -B -m unittest -v tests.reconstrucao.transport_buffer.TransportBuffer.test_submission
~/.local/share/aether-context-tools/bin/evidence-run /bin/sh -c 'umask "$1"; shift; exec "$@"' sh "$(umask)" python3 -B -m unittest -v tests.reconstrucao.transport_buffer.TransportBuffer.test_fixed_requests
~/.local/share/aether-context-tools/bin/evidence-run /bin/sh -c 'umask "$1"; shift; exec "$@"' sh "$(umask)" python3 -B -m unittest -v tests.reconstrucao.transport_buffer.TransportBuffer.test_suspend_names
```
