# AET-165 · PID da primeira oferta e custo de projeção

Plano anterior ao Red, em 8c853e88 com OR local. [Decisões por método](revisao_titular.md). Escopo previsto apenas em interfaces/studio/src/pages/services.rs. Não alterar o formato emitido, o Admin, o cache ou a forma de decidir retirada.

- **R165-OWN1** · test_first_offer_pid. Com um PID reaproveitado por dois workers, um papel QuickCore e uma segunda origem, o único dado comum verificável é o número que veio de Service::offer. Testar também ausência e PID sem worker. Mostrar First offer PID na coluna e no detalhe.
- **R165-OWN2** · test_projection_cost. Extrair a classificação real do Admin com contador local no piloto, manter a ordem estável das chaves e conferir uma classificação por serviço, inclusive com filtro que esconde todos. Preservar contagens globais, ausência de oferta, códigos de múltiplos clientes e mínimo dos carimbos. Não alocar uma versão minúscula de cada nome aceito pelo parser.
- **R165-OWN3** · test_detail_binding. Conferir o vínculo de um resultado filtrado ao índice original, manutenção de oferta, cliente e tempos do relatório, exibição dos papéis dos clientes e ausência de cruzamento de nomes. Cobertura estrutural dos pontos de chamada GPUI e de resultados vazios.

Pilotos em tests/reconstrucao/titular.py, prefixo tests.reconstrucao.titular.Titular. Usar rustc leve em diretório privado por seletor exato. Contagens representam custo de código local e não latência de desenho. Reverter apenas a página se uma dependência não documentada exigir o nome inferido. Confirmar a compilação do Studio separadamente.

## Execução isolada

macOS 27 arm64, Python 3.11.6, rustc 1.100.1. Um unittest por invocação. Os dois primeiros compilam Rust extraído em diretório temporário privado. O terceiro examina os vínculos da página. Cada linha foi executada em série por rodada.

```sh
~/.local/share/aether-context-tools/bin/evidence-run /bin/sh -ec 'umask 022; exec nice -n 12 python3 -B -m unittest -v tests.reconstrucao.titular.Titular.test_first_offer_pid'
~/.local/share/aether-context-tools/bin/evidence-run /bin/sh -ec 'umask 022; exec nice -n 12 python3 -B -m unittest -v tests.reconstrucao.titular.Titular.test_projection_cost'
~/.local/share/aether-context-tools/bin/evidence-run /bin/sh -ec 'umask 022; exec nice -n 12 python3 -B -m unittest -v tests.reconstrucao.titular.Titular.test_detail_binding'
```

Recibos após `run-20261228-`. Verificadas as saídas e mensagens de falha.

| Caso | Red · saída 1 | Falha | Green · saída 0 | Refactor · saída 0 |
| --- | --- | --- | --- | --- |
| OWN1 | 222915.6wfHr4pB | retornou o nome do primeiro worker antigo em vez do PID 37 | 223003.PMvx6TvD | 223041.XPBKqNKz |
| OWN2 | 222918.83oBhvVc | 9.374 classificações para 1.024 serviços | 223006.S4NWN66M | 223043.rS9ln1r8 |
| OWN3 | 222920.xwVDTdUZ | faltavam ambos os rótulos de PID | 223018.F2lB74JJ | 223044.30TNBFOv |

O primeiro corte de OWN3 ainda falhou em 223007.ijcOXOpt por manter x.idle() no detalhe. A correção usa o mínimo já apurado e checked_sub. O piloto de projeção passou a extrair também first_offer_pid quando a projeção incorporou o texto do PID. As asserções foram mantidas.

## Decisões e limites

- first_offer_pid substitui a varredura por processos e clientes em owner. A tabela e o detalhe mostram First offer PID com o valor da primeira oferta armazenada. A primeira oferta é definida pela ordem de leitura do Admin. Não representa a identidade atual do processo. Na falta de nome de cliente, usa-se o PID do próprio cliente. As declarações do regime, códigos e papéis fornecidos continuam acessíveis.
- project acumula published e contagens de uso sem depender do filtro. ServiceRow mantém a posição em Services::items, o mínimo e a soma de códigos. A busca opera em bytes ASCII aceitos pelo leitor. A ordem para empates permanece estável. service_map conserva a seleção por nome e a primeira linha de reserva. service_detail recebe a linha selecionada, usa o índice anterior à ordenação em report.offers e explica a diferença entre carimbos. O texto vazio não conclui que falta arquivo. Não foi criado cache persistente.
- Em OWN2 foi instrumentado o método real Service::usage. A versão inicial extraiu filtro e ordenação e reproduziu as chamadas de contagem e classificação do desenho. A medição de 9.374 chamadas sem filtro falhou antes dos outros dois cenários. Green e Refactor executaram a projeção real e contaram 1.024 chamadas em cada cenário, sem filtro, seleção de uma linha com texto e busca sem resultados. Não houve medição de tempo, alocação ou desenho real de GPUI. O check de Studio fica com a integração central.
- Rotas de contexto por daily, busca dirigida, leitura exata para os pontos de edição e ctx_execute na conferência do diff e dos logs. Índice Git preservado, sem suíte legada.
