# AET-242 · Recibo de uma tentativa Python

Plano em d914a80a. O [adaptador PYA](tdd_python_case.md) já é responsável pela seleção PF, pelo processo, pelos eventos de unittest, pelo prazo, diagnóstico e status. A [pré-verificação](prontidao_suite_ea1c.md#corte-mínimo-ainda-necessário-para-executar-por-id) pede uma trilha durável mesmo em erro. Acrescentar apenas a embalagem de uma tentativa e uma conferência offline, sem nova regra de aprovação, descoberta, agendamento ou alteração em focused. Os testes chamarão somente módulos inventados em diretório privado.

* R242-PYR1 sealed. Vincular ID, posição, hashes de origem e estado dos manifestos antes de iniciar. Confirmar uma única chamada ao adaptador, um método e eventos, stdout e stderr brutos inclusive bytes fora de UTF-8, verificação repetível sem despacho. Diretório de uso único.
* R242-PYR2 outcomes. Resultado íntegro e reprovado continua reprovado. Distinguir skip, falha em subteste, erro, fatal com código zero e controle negativo declarado. Não aceitar como prova uma linha textual de OK.
* R242-PYR3 partial. Preservar fluxos incompletos e causa em timeout e saída abrupta, sem inventar término de unittest. Separar indisponibilidade de infraestrutura do código real do processo.
* R242-PYR4 integrity. Recusar adulteração, truncamento, links, ID incorreto, troca de manifesto, alteração da fonte e digest externo errado. Distinguir gravação de falha por deriva da autorização de reutilizar sob outra origem.

## Contrato de uso pelo coordenador posterior

[python_receipt.py](../../../tools/architecture/python_receipt.py) expõe record(adapter, case_id, directory, timeout=segundos) e verify(adapter, case_id, directory, digest). O adaptador é o PythonCases já construído pelo coordenador na projeção aprovada, com os controles negativos declarados antes da tentativa. directory é um Path novo em pai privado estável. A primeira operação confere a origem no catálogo, reserva a pasta e grava start.json antes do único despacho. O cabeçalho fixa ID, origem, posição e hashes do método e módulo, hashes de cases.tsv e diagnostic_methods.tsv, início monotônico, prazo e compromisso com o diagnóstico negativo, se houver. Somente o digest do literal, fluxo e contagem são incluídos no cabeçalho.

Em case/ ficam os arquivos do próprio adaptador. stdout.log e stderr.log são fluxos binários separados, inclusive se interrompidos. unittest.json guarda eventos e contadores quando a execução chegou até eles. result.json contém PID, duração e avaliação do executor. O fechamento vincula o retorno à identidade pedida e ao resultado em disco. Em sucesso, reconfere evidência com os próprios _status, _diagnostics e _verify de PYA. O envelope não executa outro método nem faz parsing textual do resumo de unittest. Uma tentativa que falhou preserva seu status mesmo quando há um recibo completo.

A operação retorna o par de receipt.json interpretado e seu SHA-256. Esse JSON registra estado, causas cumulativas, código assinado, instante final e nomes fixos com tamanhos e hashes dos materiais disponíveis, incluindo o cabeçalho. Distingue ausência de término de unittest, não zero, sinal, timeout, skips, falhas, erros, expectativa, diagnósticos e origem instável. Se o adaptador levantar OSError ou ValueError antes de devolver o código, o envelope preserva os arquivos já disponíveis e informa falha de infraestrutura, classe, errno se conhecido e código nulo. Se a própria reserva, conferência ou gravação do envelope falhar, a exceção cabe ao coordenador. Não assumir término pelo conteúdo de um diretório incompleto nem sobrescrevê-lo.

O coordenador deve conservar o digest devolvido por meio independente junto do lote, ID, tentativa, versão de ferramenta, revisão aprovada e contrato de ambiente. verify não despacha nenhum caso. Confere esse digest, hashes dos arquivos presentes e sua origem atual no adaptador, incluindo contrato negativo, sem seguir ligações nos arquivos previstos ou aceitar hardlinks. Devolve o estado histórico mesmo em falha, skip ou timeout. Somente um estado passed com evidência íntegra pode entrar como sucesso nessa etapa. Uma troca posterior de fonte impede a reutilização. Um recibo por deriva durante o caso continua sendo registro de falha mesmo que a origem já não esteja disponível para reconferência.

### Limites

O digest externo serve para comparação, sem autenticação do emissor. O mecanismo pressupõe executor confiável, pai privado, árvore estável e custódia do digest fora do diretório. Não sela arquivos arbitrários ou sessões de netos. Não verifica revisão Git, variáveis, executável Python, ferramentas externas, dependências transitivas ou troca e restauração entre leituras. A verificação dos fluxos adiciona uma leitura por arquivo para hash em blocos de 64 KiB. No fechamento de um sucesso há também a reconferência de diagnóstico pelos leitores de PYA. Essa leitura não limita consumo de disco nem representa todas as linhas capturadas internamente por subprocessos. O journal da campanha, retenção, ambiente, quota, tratamento de queda durante escrita e autorização da AET-254 continuam a cargo do coordenador.

## Evidência sintética

macOS 27.0 arm64, Python 3.11.6. [Pilotos](../../../tests/reconstrucao/python_receipt.py) com TemporaryDirectory privado e módulos inventados. A alteração de fonte, o encerramento abrupto e a espera pertencem exclusivamente ao processo fictício. Nenhuma chamada a compilador ou despacho do catálogo real. Comando individual por SUFIXO, recibos locais run-20261229-.

```sh
mask=$(umask)
~/.local/share/aether-context-tools/bin/evidence-run /bin/sh -c 'umask "$1"; shift; exec "$@"' focal "$mask" nice -n 15 python3 -B -m unittest "tests.reconstrucao.python_receipt.PythonReceipt.test_${SUFIXO}"
```

| ID | SUFIXO | Red | Green | Refactor final |
|---|---|---|---|---|
| R242-PYR1 | sealed | 073559.enGHeuCs | 073632.H9Uab9ZX | 073726.9QpkTGuI |
| R242-PYR2 | outcomes | 073600.4vJdjSTQ | 073633.Iixp4zTB | 073727.CypIcGt1 |
| R242-PYR3 | partial | 073600.TOaQyJGp | 073633.tp7oYOH2 | 073728.E3vaJYRK |
| R242-PYR4 | integrity | 073601.11T2C0ea | 073635.KYHDvVqW | 073729.NH8Cv1LJ |

Reds com 1, a API provisória devolvia unavailable e não entregava o resultado esperado. Green e Refactor com 0, um método por recibo. Reforço de PYR3 em 073655.s1wfBd7o, Red por falta de errno na falha simulada de armazenamento após 14 bytes de stdout, Green em 073701.fAuz7yUK. PYR4 inclui truncamento, substituição de bytes de mesmo tamanho e link para bytes iguais. Refatoração separou a confirmação de resultado do fechamento de arquivos. Passagem intermediária 073717.WnN3TOng, 073718.YyJFbKdn, 073718.baDpYqK2 e 073720.puDvGcII antes de explicitar a exigência de retorno estruturado do adaptador. Todos os resultados observados desta unidade referem-se a testes sintéticos. Consulta de três fontes por Context Mode local, conferência dos corpos e recibos por ctx_execute, revisão e estado por daily/RTK.
