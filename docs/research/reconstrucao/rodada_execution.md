# AET-241 · Execution · ABI de invocação

Revisão de fonte em 51d083ba, posições 481–487 de `wave2/linux.queue.tsv` conferidas no arquivo local por SHA-256. A numeração começa em 1. O bloco termina antes de `call` (488). [Critérios vigentes](requisitos.md) e [divisão da onda](frentes_onda2.md).

## Plano e escopo

Confrontar consumidores de [abi.rs](../../../src/subsystems/execution/abi.rs) com o [runner](../../../src/subsystems/execution/runner/mod.rs), separar o custo de descrever a chamada do custo de executá-la e procurar trabalho repetido que possa sair do caminho crítico sem alterar a rejeição nem o texto observado. As frequências abaixo são condicionais ao fluxo. Não houve contagem em execução nem medição de latência.

GitNexus em 2f965ade, cinco commits atrás, retornou por Cypher uma aresta de chamada para `values` desde `eq` e duas para `check` desde `call_image` e `call`. Para `values`, context e impact indicaram um afetado, risco baixo e 40 ocorrências homônimas sem receptor determinado no índice. A fonte acrescenta `render` e `call` (abi.rs 148 e 204), distingue os três pontos de validação e confirma formatação no runner. As demais ausências de arestas não provam desuso.

## Decisões por método

| Posição e linha | Frequência e custo inferido | Duplicação, consumidor e decisão |
| --- | --- | --- |
| 481 · MixedIntegers::values 33 | Uma conversão por renderização mista, outra ao chamar e duas por igualdade. Nove inteiros de tamanho fixo. | Preservar a única ordem de extensão, inclusive os dois argumentos de pilha. Guardar a expansão na invocação aumentaria o estado transportado sem economia medida. |
| 482 · MixedIntegers::eq 51 | Por comparação mista, até nove valores e endereço da função se os valores coincidirem. | Reutiliza a projeção de 481. Preservar a identidade do callback entregue em x7 e o curto-circuito. |
| 483 · HostCallback::eq 80 | Uma comparação de endereços por igualdade do callback. | Mesmo primitivo de 482, com tipo distinto e sem a carga mista. Manter fn_addr_eq local, sem camada intermediária. |
| 484 · Invocation::check 89 | Teste de variante e comprimento constante por entrada (runner 78 ou 103) e de novo na fronteira nativa (abi 182). | A primeira rejeição evita trabalho de carga. A última protege a chamada de entradas por outros caminhos. Manter ambas, inclusive o limite de dois argumentos Int64. |
| 485 · Invocation::declaration 97 | Uma assinatura quando execute_checked alcança runner 136. String proporcional ao símbolo e à lista de tipos. | A reserva e a montagem direta já evitam lista intermediária em Int64. Preservar void para zero argumentos e a assinatura própria de cada variante. |
| 486 · Invocation::render 128 | Uma descrição ao alcançar runner 201. Custo proporcional ao símbolo e aos algarismos, com reserva para i64 mínimo em Int64. | O diagnóstico mostra valores e callback, enquanto 485 mostra tipos. Preservar a escrita direta e a projeção de 481. |
| 487 · ArityError::fmt 160 | Por exibição da rejeição, proporcional aos dígitos da contagem. | RunnerError::fmt (62) acrescenta contexto. Manter a escrita no formatador e o limite vindo de MAX_ARGS, sem pré-formatar no caminho de sucesso. |

Para os sete métodos, manter o contrato no subsistema de execução. Nenhum define política compartilhada do Core. Os valores, a ordem de verificação e o destino de escrita pertencem à mesma chamada. Não há trabalho independente que justifique criar threads. Em 481–484 não há emissão própria. Em 485–487 o runner controla a saída. Preservar ordem e conteúdo, sem criar logs duplicados ou temporizadores por método. Antes de considerar escrita direta no destino em 485–486, medir alocações separadamente da carga ELF e conferir byte a byte os dois registros, inclusive símbolo vazio, limites de i64, callback e chamada mista.

## Limites da revisão

Sem mudança de runtime, Settings ou contrato Android. Sem testes, bateria ou alegação de ganho. Para eventual alteração, começar pelos testes locais de assinatura e aridade, incluir igualdade com campos de pilha distintos e verificar rejeição de três argumentos antes de qualquer chamada. O fechamento depende do recibo atualizado, comparação histórica dos consumidores, relatório incremental e revisão independente. Não avançar a fila oficial por este registro.

Consulta por Context Mode com fonte exata após rejeição de parâmetro e busca por prefixo sem resultado. O acesso por file à skill externa foi recusado pelo escopo local e exigiu leitura direta apenas da instrução. Estado Git consultado por daily. Sincronização centralizada na coordenação.
