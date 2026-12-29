# Fluxos da CLI, plano de provas focais

[Revisão de 52 métodos](revisao_cli_workflows.md), leitura de 7beafa17. Os pilotos em tests.reconstrucao.cli_workflows.CliWorkflows usam somente material sintético. Sem alterar assinaturas externas, controles do Core, ajuda, nomes de eventos, mensagens, códigos de saída ou testes anteriores. Reverter o respectivo método em divergência de bytes, ordem de ações ou cobertura. Nenhuma instalação pessoal, conta real, processo convidado ou benchmark de produto entra no piloto.

- CW1 test_catalog. Executar apps::run e supersede reais com fonte ordenada como container_states. Controlar admitido presente, ausente e incompleto, repetição de pacote e de recibo, pendente sobreposto e isolado, ordem das sobras, erro antes da emissão e modo JSON/texto. Contar resoluções de package no cruzamento. A saída não pode depender de uma tabela hash ou transformar múltiplos recibos em um.
- CW2 test_bench. Exercitar repeat com Command controlado, stdout íntegro e corrompido, registro host/FD repetido antes do sufixo, registro opcional ausente, UTF-8 inválido, fases, máximos, falha de saída e sinal. Verificar uma validação UTF-8 por execução bem-sucedida, zero em erro de status, uma passagem de linhas, stdout bruto antes da decisão e contagem das válidas. Confirmar assinaturas de bytes consumidas por testes existentes com controles próprios.
- CW3 test_confirmation. Substituir terminal, saída, entrada e Core por dublês. Exigir recusa sem terminal, erro de escrita e flush sem leitura, mesmo texto e normalização, ordem entre signatário e downgrade, desistência sem efeito, atualização vinculada ao digest da prévia sem nova cópia. O erro de prompt deve retornar como io::Error.
- CW4 test_dispatch. Cobrir aridades e flags de display, microg e accounts, HOME ausente antes de qualquer efeito e custo de argv para uma chamada sintética. Recusa de argumentos excedentes, rótulos e saída de erro originais. O piloto não consulta HOME do usuário.

## Registro Red de 29/12/2026

Base 7beafa17, sem diferença nos seis arquivos até a autorização de edição em 58a3a4a5. macOS 27 arm64, rustc 1.100.1, edição 2024 e Python 3.11.6. Executar por nome com `~/.local/share/aether-context-tools/bin/evidence-run /bin/sh -ec 'umask 022; exec nice -n 15 python3 -B -m unittest -v tests.reconstrucao.cli_workflows.CliWorkflows.NOME'`. Um piloto por vez em TemporaryDirectory. Prefixo local dos IDs `run-20261229-`. stderr e exit.txt conferidos com Context Mode. Os Red abaixo saíram com código 1.

| Caso | Red | Evidência |
|---|---|---|
| CW1 | 001816.07hF1Dt0 | 29 resoluções do nome de pacote para cinco linhas admitidas |
| CW2 | 001853.nUBlvZ0m | Dez validações UTF-8 e doze construções de iteradores de linhas para duas saídas válidas |
| CW3 | 001925.ENCTst6N | Pânico de impressão em BrokenPipe e ponteiro diferente no digest de confirmação |
| CW4 | 002028.kgrFnxTc | 26 alocações de vetores de argumentos no conjunto de despachos |

002012.TWoyuBpy foi ensaio inválido de CW4. O dublê de GraphicsEngine e WindowShape não implementava Copy como o produto. Corrigida a declaração do dublê antes do Red real.

CW1 usa o contrato de ordenação de container_states por chave crescente. A ordem de retorno dos admitidos e dos pendentes permanece livre. Os contadores excluem a formatação da tabela e do JSON, onde cada nome ainda é necessário. CW2 mede a construção dos iteradores e a validação UTF-8, não a soma dos bytes de todos os iteradores, pois alguns anteriores já terminavam nos últimos registros. CW3 substitui a macro print somente na prova para simular o pânico no escritor recusado. O extrator captura o fluxo inteiro de instalação interativa, sem executar o instalador. CW4 isola argv do custo de I/O e de apresentação, por meio de dublês sem alocação para os dados sintéticos. Também preserva erros de HOME antes da validação de aridade.

## Green e Refactor

| Caso | Green | Refactor |
|---|---|---|
| CW1 | 002300.ALyElyJT | 002328.7DpMQjTf |
| CW2 | 002303.t66UgEsU | 002334.D7jlStBI |
| CW3 | 002305.qOQ2xOHO | 002339.QwUOgNic |
| CW4 | 002306.NXViImPS | 002342.VcmB0oPZ |

Todos com código 0 e um teste por invocação, inclusive os controles negativos em cada executável. O extrator de CW2 inclui as cinco fachadas de bytes no piloto sem executar os testes originais. Não houve Cargo, teste real de aplicativo ou validação do marco.

- CW1. apps::supersede e run aproveitam a sequência já ordenada sem copiar nomes. A primeira ocorrência fornece o estado ausente e toda a faixa fica marcada para não imprimir um recibo adicional. A repetição do admitido ainda usa a primeira ocorrência antes de interromper a marcação já concluída. A consulta é uma por entrada admitida quando há containers, cinco no exemplo. A troca usa um vetor de booleanos por listagem com ambos os conjuntos presentes. O custo adicional é linear no número de containers. Não confundir com custo de varredura de diretórios no Core.
- CW2. bench::Report::read empresta até sete linhas finais, contando prefixos de host e FDs em todas as linhas. Os cinco métodos validam os mesmos campos. Fachadas privadas sob cfg(test) mantêm a assinatura em bytes. repeat preserva a saída bruta inclusive em erro de status e UTF-8 malformado. Para duas saídas válidas houve duas validações e dois iteradores. A leitura de linhas agora é completa mesmo na ausência de uma última linha válida. Não se introduziu limite de tamanho ou relaxamento para UTF-8 inválido. O relatório é local ao processo pai e a cada resultado.
- CW3. installer::confirm propaga BrokenPipe e WriteZero sem consumir entrada e sem efeito no Core. install transfere a própria String aprovada nas duas respostas positivas de instalação e atualização, com a mesma sequência de bytes. Mantém a checagem posterior do Core. O controle de negativa cobre EOF, resposta não afirmativa e letra s longa.
- CW4. display_command, microg_command e accounts_command fazem o casamento diretamente na fatia recebida. O contador de alocação nova foi de 26 para zero na matriz com operações simuladas. As saídas reais e o armazenamento do Core continuam com custos próprios. Não mudar accounts::list_public por parecer repetida no código, pois os ramos de JSON e texto são excludentes.
