# AET-251 · Diferencial de posições repetidas em ppoll

Plano prévio em f843702d. R251-REF1..3 validam localmente o instrumento, com recibos sintéticos. A execução diferencial R251-REF-DIFF fica para a fase autorizada. Sem alteração dos runners, do legado ou da seleção oficial. O roteiro deve funcionar como argumento de linux-memory em ambos os drivers e o verificador deve consumir recibos completos de evidence-run, sem executar comandos.

- REF1. Conferir limite do runner, posições não contíguas e máscaras diferentes, sucesso, quantidade, ambos os bytes de revents, controles de erro e aceite do par sintético íntegro.
- REF2. Recusar associação por fd em lugar de posição, divergência compartilhada pelos dois lados, erro indevido e número errado de prontos. Um simples diff entre execuções não detectaria erro concordante.
- REF3. Recusar perda de proveniência, código de saída não zero, morte de filho, stderr e truncamento, mesmo que os passos retornem os valores esperados.

A fronteira de integração será [linux_memory.rs](../../../tests/differential/linux_memory.rs) e [aether_ref.c](../../../tests/differential/runner/aether_ref.c). A preparação executada nesta onda limita-se à análise e aos pilotos individuais do verificador.


## Contrato e limites do roteiro

[ppoll_reference.txt](../../../tests/reconstrucao/ppoll_reference/ppoll_reference.txt) tem 59 passos, dentro do limite de 64 do executor C. SHA-256 `d79a81271a07d00baf33aa751d319331e33b177bc52086acd49d1a20bd63044d`. É entrada de dados para os drivers existentes, fora de cases.tsv da suíte legada. Os dois removem comentários iniciados por # antes de interpretar. Os comentários finais formam o oráculo aprovado na revisão do roteiro. Nenhum endereço do processo ou número absoluto de descritor precisa coincidir.

- Em Linux a unidade de sucesso é uma entrada cujo revents ficou não nulo. Um fd negativo é ignorado. Um fd fechado produz POLLNVAL na própria posição. Prazo inválido e vetor inacessível produzem EINVAL e EFAULT. Ver [poll(2) e ppoll(2)](https://man7.org/linux/man-pages/man2/poll.2.html). O caso usa syscall arm64 73, seis linhas de oito bytes a partir do deslocamento 128, timespec separado no 64, máscara nula e argumento de tamanho 8. A página RW anônima de 16 KiB inicia zerada. O teste escreve nos dois bytes de revents o sentinela 255 antes da primeira sondagem.
- Em `linux_memory::{value,run,child}` mapa e abertura publicam rótulos. A operação chamada registra resultado ou errno sem publicar o retorno numérico para o passo seguinte. `memory_value` e `memory_script` no C seguem esse limite. Por isso o roteiro abre três vezes o arquivo da própria fixture. Mantém a primeira referência regular e fecha w e r, nessa ordem, antes de pipe2 (59) não bloqueante e close-on-exec. Não há abertura intermediária no roteiro nem outro participante compartilhando a tabela. Os rótulos continuam sendo os dois números anteriores.
- Em [descriptors/mod.rs](../../../src/subsystems/linux/descriptors/mod.rs) open (1220) usa next_fd (1246), a primeira vaga a partir de 3. Dispatch 57 solta por unlink antes de finish_close. Em publish_pipe (1520), publish_event_pipe_end (1554) usa next_fd para leitura e depois escrita. Em Linux [open(2)](https://man7.org/linux/man-pages/man2/open.2.html) escolhe o menor número disponível. [Android Common android15-6.6, fs/file.c](https://android.googlesource.com/kernel/common/+/refs/heads/android15-6.6/fs/file.c) mostra a procura do próximo livre e o recuo do índice na liberação. [Linux 6.6, fs/pipe.c](https://github.com/torvalds/linux/blob/v6.6/fs/pipe.c#L906-L918) reserva leitura e escrita nessa ordem. Isso sustenta a hipótese sem exigir adjacência ou igualdade de números entre os sistemas. A revisão consultada não identifica o kernel binário do AVD. Verificar o [lock da referência](../../../tests/differential/reference.lock) e o comportamento real no lote.
- A chamada 64 precisa escrever exatamente um byte em w. Depois de ppoll, read em r precisa devolver 1, o byte lido em outra posição deve valer 90 e uma nova sondagem deve encontrar o pipe vazio. A prova falha se a hipótese das vagas não se confirmar. A ausência de produtor ou reuso diferente deve ser examinada na preparação antes de atribuir falha ao mecanismo de poll.
- O primeiro pedido tem nanossegundos iguais a um bilhão e exige erro 22 sem trocar o sentinela inspecionado. O segundo usa ponteiro 1 para o vetor e espera erro 14. O caso vazio só consulta as cinco primeiras posições. Com o marcador em fila a sexta entra no conjunto e o total é 3. A leitura dos dois bytes em cada posição detecta união indevida, perda de posição ou truncamento. Após drenagem e close de r, quatro posições devem indicar POLLNVAL inclusive a de máscara zero. Fechar w e o arquivo e desfazer o mapa são observações obrigatórias.

| Índice | Recurso | events | Pronto | Depois de close de r |
|---|---|---|---|---|
| 0 | r | IN | 1 | 32 |
| 1 | r | OUT | 0 | 32 |
| 2 | negativo | IN | 0 | 0 |
| 3 | r | IN e OUT | 1 | 32 |
| 4 | r | 0 | 0 | 32 |
| 5 | arquivo | IN e WRNORM | 257 | fora da consulta |

## TDD do instrumento

[Reference](../../../tests/reconstrucao/ppoll_reference/test_reference.py) cria recibos sintéticos em diretório temporário. receipts limita tamanho, quantidade de argumentos e número de passos e rejeita rótulos duplicados. test_complete_pair confere os endereços das posições, máscaras e valores esperados independentemente do comparador. refuse altera os documentos locais e exige erro. test_wrong_position também altera ambas as saídas no mesmo ponto. test_bad_receipts muda status, stderr, hashes, saída do filho e completude.

[verify.py](../../../tests/reconstrucao/ppoll_reference/verify.py) lê somente arquivos locais. receipt exige código 0 e stderr vazio. oracle extrai a expectativa de cada passo. compare exige cada linha completa e na ordem e indica a primeira divergência sem imprimir entrada desconhecida. verify valida as duas identidades do roteiro, a página e o encerramento do filho. O primeiro comparador apenas confrontava os corpos entre si e aceitava erro compartilhado ou código de falha sem divergência de texto. A versão final exige correspondência de cada lado ao oráculo. Sem comprovação adicional da origem dos recibos, o comparador isolado não comprova que um dispositivo executou o roteiro.

macOS 27.0 arm64, Python 3.11.6. Prefixo de evidência run-20261228-. Um caso por invocação, código 1 no Red e 0 no Green e Refactor.

| ID | Método de Reference | Red | Green | Refactor |
|---|---|---|---|---|
| R251-REF1 | test_complete_pair | 202259.dwghMlu3 | 202328.2DNcnt28 e 202348.r9dJGZyp | 202405.3bqfSlI3 |
| R251-REF2 | test_wrong_position | 202328.4iPUEtwZ | 202348.as0Jywzt | 202406.hfSHjpmO |
| R251-REF3 | test_bad_receipts | 202329.kdh7gK8G | 202349.JORVZmeq | 202406.h1hmiQwa |

REF1 começou sem roteiro e falhou explicitamente nessa condição. REF2 e REF3 demonstraram falta de rejeição no comparador inicial. Refactor separou os limites dos processos do diagnóstico de posição. Para reproduzir, substituir METODO individualmente no comando abaixo.

```sh
~/.local/share/aether-context-tools/bin/evidence-run python3 -B -m unittest tests.reconstrucao.ppoll_reference.test_reference.Reference.METODO
```

## Protocolo de R251-REF-DIFF na fase 4

1. Usar os binários de revisão conferida produzidos pela [suíte diferencial](../../../tests/differential/README.md), o AVD pinado, a validação de imagem e o diretório remoto isolado do runner. Preservar o script original, revisão, hashes de binários e metadados, sem misturar com suíte legada. Publicar e verificar o runner e o roteiro em diretório da sessão de teste sem escritores concorrentes. Usar o nome remoto abaixo. Bloquear a comparação se publicação ou identidade falhar.
2. Armazenar os três recibos brutos em diretórios distintos. DRIVER corresponde ao executável differential, SERIAL ao AVD conferido. Aplicar o supervisor de prazo da campanha ao comando local. Manter os limites de dispositivo de main.rs, com adb shell propagando o status remoto, sem eco extra ou conversão por terminal.
3. Verificar os resultados no mesmo lote e correlacionar separadamente encerramento, erros fatais e sinais nos logs do supervisor conforme ADR 084. O verificador compara só os fluxos desses comandos. Retenção conforme RULES. Registrar execução faltante, divergência, falha de setup e falha fatal separadamente. Não transformar o sucesso dos testes Python em equivalência do convidado.

```sh
E="$HOME/.local/share/aether-context-tools/bin/evidence-run"
D=tests/reconstrucao/ppoll_reference
R=/data/local/tmp/aether-diff
"$E" adb -s "$SERIAL" shell -T sha256sum "$R/ppoll_reference.txt"
"$E" "$DRIVER" linux-memory "$D/ppoll_reference.txt"
"$E" adb -s "$SERIAL" shell -T timeout -k 2 15 "$R/aether-ref" linux-memory "$R/ppoll_reference.txt"
"$E" python3 -B "$D/verify.py" "$MAC_RECEIPT" "$ANDROID_RECEIPT" "$HASH_RECEIPT"
```

Nenhum driver, compilador ou emulador executado aqui. Sem afirmação de suporte a sinal concorrente, fechamento em outra thread, agrupamento de alias por descritores distintos ou desempenho. O custo local e a restauração de prazo têm [piloto próprio](tdd_guest_poll.md).
