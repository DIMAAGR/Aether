# CLI de inspeção e encaminhamento

[Decisões anteriores à edição](revisao_cli_inspection.md). Exercitar um seletor por vez com `~/.local/share/aether-context-tools/bin/evidence-run /bin/sh -ec 'umask 022; exec nice -n 15 python3 -B -m unittest -v tests.reconstrucao.cli_inspection.CliInspection.test_apk'`, trocando só o método. Rust 2024 isolado em temporário privado por seletor. Sem Cargo, APK real, SDK, convidado ou coletor.

1. CX1 `test_apk` compara relatórios completos vazio e preenchido, depois aumenta aliases e libs a 128. Exigir total constante de alocações novas no segundo e no terceiro relatório.
2. CX2 `test_container` compara campos obrigatórios e opcionais, Unicode e sequências de controle. De dois a 128 signatários, exigir alocações novas constantes.
3. CX3 `test_gapps` conta alocações até a admissão simulada ou a recusa de uso. Exigir zero e a mesma gramática, incluindo caminho vazio como no original, posição de opção, Unicode, erro de I/O e de limite.
4. CX4 `test_forward` observa o endereço da cadeia logo após display e no supervisor simulado, exige transferência sem segunda cópia e valida ordem, caminho, modo, extremos de i64, timeout, sinais e saídas. As mensagens de falha simulada no log são esperadas.

As estruturas de apresentação são sintéticas com tipos de inventário extraídos da fonte. O contador exclui realocações. Não mede tempo de execução nem custo de validação. Recuo por método, mantendo provas e contratos. Nenhuma nova capacidade ou mudança de ordem das recusas prevista.

## Evidência de 29/12/2026

macOS 27.0, Python 3.11.6, rustc 1.100.1. Cada sufixo identifica `run-20261229-<sufixo>` em `~/.local/share/aether-context-tools/logs`. Em cada linha, o primeiro processo terminou com 1 na asserção de custo, os dois seguintes com 0 e um teste exato por processo.

| Caso | Red | Green | Refactor | Observação |
| --- | --- | --- | --- | --- |
| CX1 | 005121.p0FJZ7WU | 005200.OQ2Vog3M | 005222.nof6Ul5R | Pequeno e grande com 34 e 661 alocações na origem, 3 e 3 após escrita direta, 2 e 2 após anexar ABIs sem string intermediária. |
| CX2 | 005123.9BMBVL9L | 005202.1iUdGN2B | 005224.4ilXGGGx | De 9 e 135 para 5 e 5 nas duas passagens após o corte. |
| CX3 | 005123.YH9M0R0D | 005203.rjf9euH2 | 005224.nuBWt1fq | De 15 para 0 alocações de parser no conjunto, incluindo cauda com 2048 itens e argumento vazio. |
| CX4 | 005124.FPhN1rB4 | 005204.LAikNmeb | 005225.svTMxybS | De 7 para 0 trocas de endereço da cadeia ao montar os sete pedidos. |

Refactor também isolou o comando em CX3 antes das alternativas para não comparar seu nome duas vezes. Em CX2 e CX4 os comentários explicitam a propriedade do texto. Dois avisos de visibilidade em CX1 e CX2 no dublê de manifesto e cabeçalho foram removidos equiparando os tipos sintéticos públicos à visibilidade de Inventory. As asserções permaneceram idênticas. As mensagens de término inesperado, sinal, timeout e falha de spawn são negativas sintéticas do CX4. Nenhuma capacidade ampliada ou alteração de precedência das falhas. CX3 e CX4 verificam o despacho e os códigos sem execução do domínio real. A integração e a regressão continuam nas fases coordenadas.
