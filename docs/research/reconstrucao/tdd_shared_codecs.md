# AET-241 · Modelos de membros lzip

Plano anterior à edição da produção. [Fluxo e decisões](revisao_shared_codecs.md). O objetivo é reduzir a alocação de caixas de Models em membros concatenados sem reutilizar as probabilidades. Não alterar produce, o dicionário, o momento de leitura, a verificação do trailer ou os orçamentos.

- R241-LZ1 `test_members` intercala dois conjuntos com dados diferentes e um vazio em 48 membros contidos no buffer. Com saídas de um byte e 64 KiB exige a mesma saída exata, consumo integral, uma alocação de modelos e nenhuma caixa pendente no EOF. Entrada adicional fragmentada em bytes exercita fronteiras sem antecipação disponível. O segundo membro de dados dá mais de uma volta no dicionário declarado.
- R241-LZ2 `test_isolation` exige a mesma economia quando o último CRC é inválido. Rejeita também cada corte não vazio do membro seguinte, tamanho declarado alterado, lixo após membro, excesso de dicionário e de saída total. Confere classe e parte do diagnóstico, falha terminal, liberação após descarte e ausência de reserva quando não há membro ativo. Um membro ativo inválido pode continuar retido até Drop como na origem.

Python produz membros sintéticos em temporário privado com lzma bruto, dicionários de 32 e 4 KiB, propriedades 3/0/2, CRC zlib e comprimentos explícitos. Piloto rustc 2024 usa apenas produção de lzip e CRC. O alocador conta alloc e dealloc com o tamanho exato de Models durante a leitura, sem estimar tempo ou RSS. Não executa testes congelados. Comando para cada sufixo em série, substituindo só o nome final, `~/.local/share/aether-context-tools/bin/evidence-run /bin/sh -ec 'umask 022; exec nice -n 15 python3 -B -m unittest -v tests.reconstrucao.shared_codecs.SharedCodecs.test_members'`.

Recuo por remoção do slot privado e retorno à alocação após prefixo válido de cada membro, sem mudança de API. O benefício esperado depende de bytes remanescentes no buffer. A fragmentação pode limitar o ganho.

## Resultados de 29/12/2026

macOS 27.0, Python 3.11.6, rustc 1.100.1. Prefixo `~/.local/share/aether-context-tools/logs/run-20261229-`. Cada invocação exercitou um seletor, com saídas 1, 0, 0 nessa ordem.

| Caso | Red | Green | Refactor | Observação |
| --- | --- | --- | --- | --- |
| R241-LZ1 | 005608.Jq6YtW8F | 005619.Kkn70qc1 | 005628.M5uC6C9X | 48 alocações de 14638 bytes para cada tamanho de saída antes do corte, uma após o corte em ambos. |
| R241-LZ2 | 005610.Lqfk4o8V | 005620.GYVZgJos | 005629.i4XCzxPH | Três alocações no caso de CRC inválido antes, uma após. Os controles negativos passaram em todas as etapas. |

O Refactor transferiu a retirada da caixa para a construção do membro, após a validação do prefixo. A limpeza em read cobre o caso de recusa anterior à retirada. Entre dois membros o leitor pode reter uma caixa enquanto há dados já disponíveis. Se o consumidor parar nesse ponto, Drop libera o conjunto. Nenhuma retenção global, alteração de janela, API pública ou antecipação de E/S. A prova mede este leitor e seus cenários locais, não inspeciona uma distribuição real.
