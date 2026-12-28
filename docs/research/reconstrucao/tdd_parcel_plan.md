# AET-249 · Preparação e tamanho do Parcel

Base `6cf2f2a7`. Continuação do [plano do codec](revisao_context_transport.md) e dos [controles de buffers](tdd_transport_buffer.md). O formato de transporte, os seletores Android, a autoridade Binder e as condições de limpeza permanecem os mesmos. Nenhum parâmetro novo no Settings ou na CLI.

## Decisão e fronteiras

| Método após a alteração | Responsabilidade |
|---|---|
| `parcel.rs::payload_len` 1071 | Testa o teto de bytes e a conversão para u32. É a única validação desse comprimento por escrita. |
| `write_body` 1078 | Emite a extensão já validada e os bytes. Os dois chamadores privados fornecem a extensão do mesmo slice por construção. |
| `write_payload` 1083 | Preserva a entrada independente, inclusive para o contexto de segurança. |
| `write_parcel` 1255 | Preserva a assinatura de stream, repassando o escritor original sem vetor intermediário. |
| `parcel_kind` 1259 | Preserva a ordem de classificação, inclusive quando vários marcadores estão presentes. Cinco modalidades de arquivo exigem uma única verificação comum de presença e ausência de região e tubo. Withheld e BitTube mantêm as regras específicas. |
| `encode_parcel` 1328 | Confere corpo, quantidade de offsets e espécie antes de solicitar o destino. Cria uma vez o cabeçalho de dois bytes e as fatias little-endian de região, emprestando Settings. Soma seus comprimentos, a extensão u32, os offsets u64 e o corpo. Escreve exatamente essas partes. |
| `context_transport.rs::RemoteContext::submit_parcel` 273 | Só conhece o cabeçalho CALL ou REPLY de 21 bytes. O destino recebe o tamanho exato via FnOnce, reserva a soma com header.len() e escreve o prefixo. O cliente não precisa conhecer as regiões ou os limites do codec. |

A preparação vive na pilha durante a chamada. Um callback para obter o escritor após validação substitui o objeto de plano da alternativa inicial. Não há estado público a invalidar, segunda classificação nem tamanho calculado por uma passagem de contagem. Limites vigentes de 256 KiB e 64 offsets mantêm a soma com o maior sufixo e o prefixo em 262719 bytes ou menos. O contrato medido é o tamanho solicitado ao alocador. Não se pressupõe igualdade de capacidade física com a quantidade solicitada.

## Erros, limpeza e limites

Só o resultado de codificação bem-sucedido segue para `exchange_with_file`. Um erro de codificação e um erro de transporte convergem na limpeza de `frame[..len]` quando `clear` ou `CLEAR_BUF` estiver ativo. O erro original retorna ao chamador. A fixture força um erro após três bytes de corpo, situação que uma escrita normal para Vec não costuma produzir. Não há promessa adicional para panic, abort, falta de memória ou término por sinal.

O servidor conserva `send_received` 1789 integralmente. O cabeçalho de resposta de 33 bytes ainda pode ter saído antes de uma recusa local pelo codec. A ordenação de direitos e do contexto permanece. O piloto de stream cobre escritas parciais aceitas e retomadas por write_all. Não executou o broker, transferência real de FDs, falha de socket durante direitos, validação completa de tubo nem encerramento de sessão. Nenhuma prova integrada ou teste legado foi executado. A comparação com a base confirmou os mesmos textos do transporte desde `thread_exit`, do módulo de testes de parcel e da classe de controles `TransportBuffer`. Apenas o adaptador de extração desses controles recebeu a opção de instrumentar a cópia e localizar os novos corpos.

## TDD focal

macOS 27.0 26A428 arm64, rustc 1.100.1, Python 3.11.6. Pilotos em diretório temporário e um nome de unittest por execução. Os IDs são sufixos de `run-20261228-`.

| Caso | Red (1) | Green (0) | Refactor (0) |
|---|---|---|---|
| R249-PLAN1 · test_exact_layout | 192227.3RDECyyl | 192315.ZJsfyuhe | 192359.gFJYSccY |
| R249-PLAN2 · test_invalid_before_allocation | 192236.ZT9A8o91 | 192320.tHoXnaVF | 192402.I3qhBwyP |
| R249-PLAN3 · test_partial_write_cleanup | 192239.2INvafy2 | 192320.W53HH0d3 | 192403.4CvZCTnU |

- PLAN1 mediu o Layout da primeira alocação do pedido. Excedentes em bytes passaram de `[0,28,28,28,32,24,24,0]` a oito zeros. Cada pedido teve uma alocação e nenhum crescimento. A fixture inclui as cinco regiões, com e sem crédito onde permitido, e o caso sem região. Um writer aceitando no máximo três bytes por vez produziu os mesmos bytes esperados, inclusive para oito outras tags de arquivo ou conteúdo retido. O escritor de payload isolado recusou excesso sem gravar bytes.
- PLAN2 preservou a recusa de oito formas inválidas e não transmitiu ou escreveu o parcel em nenhuma. Seis dessas formas causavam alocação antes da recusa, inclusive Graphics sem leitor com corpo de 256 KiB. Ao final, todas registraram zero alocações e realocações.
- PLAN3 injetou BrokenPipe durante a escrita apenas na cópia temporária. A instrumentação confirmou zeros após a limpeza real. Extensões limpas passaram de `[0,0,0,0]` para `[0,30,30,30]`, na ordem sem marca, clear, CLEAR_BUF e ambas. O prefixo tinha 21 bytes, a contagem e espécie 2, a extensão 4 e o corpo parcial 3. O parcel de origem permaneceu intacto e nenhuma troca ocorreu.

Green introduziu a validação antes da reserva e a limpeza em caminho comum. Refactor isolou a classificação, eliminou verificações textuais duplicadas de arquivo e usou o comprimento do próprio cabeçalho. Após o refino os controles R249-BUF1 a BUF4 passaram individualmente em `192408.ccnJfSGF`, `192409.Z0B6RoT9`, `192409.csOnQdJw` e `192410.o9gtLG80`. Os trinta envios de BUF2 ainda usam uma alocação sem crescimento. As medidas são locais à montagem, sem inferência de latência.

## Reprodução e reversão

```sh
~/.local/share/aether-context-tools/bin/evidence-run /bin/sh -c 'umask "$1"; shift; exec "$@"' sh "$(umask)" python3 -B -m unittest -v tests.reconstrucao.parcel_plan.ParcelPlan.test_exact_layout
~/.local/share/aether-context-tools/bin/evidence-run /bin/sh -c 'umask "$1"; shift; exec "$@"' sh "$(umask)" python3 -B -m unittest -v tests.reconstrucao.parcel_plan.ParcelPlan.test_invalid_before_allocation
~/.local/share/aether-context-tools/bin/evidence-run /bin/sh -c 'umask "$1"; shift; exec "$@"' sh "$(umask)" python3 -B -m unittest -v tests.reconstrucao.parcel_plan.ParcelPlan.test_partial_write_cleanup
```

Os quatro comandos BUF continuam no [registro anterior](tdd_transport_buffer.md). Se uma operação mudar bytes, autoridade ou limpeza, reverter coordenadamente o cliente e o codec para a montagem de BUF2, mantendo as provas novas para reproduzir o desvio.
