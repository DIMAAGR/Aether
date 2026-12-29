# AET-241 · limites e autorização das consultas no host

Plano prévio em 82643d44. Arquivos confirmados contra a revisão publicada. [Revisão por método](revisao_host_queries.md). Provar no SQLite local em memória, com esquema privado sintético e rustc isolado. Sem arquivos de mídia, dados pessoais ou execução de convidados. Não alterar os controles congelados.

| Caso e seletor de HostQueries | Hipótese e matriz |
|---|---|
| R241-HQ1 test_answer_budget | Contar materializações de Statement::column. Exigir a mesma resposta no limite exato para UTF-8, null, inteiro, real e texto com NUL, inclusive correção com substituição de UTF-8 inválido. Recusar antes da primeira célula se os slots excedem o orçamento, na primeira célula excedente se o texto ultrapassa, sem ler as seguintes. Preservar o erro e não devolver resultado parcial. |
| R241-HQ2 test_authorizer_registration | Simular falha do registro no lugar da chamada nativa e exigir falha interna sem preparar a instrução solicitada. Em sucesso usar a função nativa, manter consulta e argumentos, recusar mutação ou instruções múltiplas. Contar preparo, abertura, fechamento e finalização em erros e sucessos. |

Manter MAX_ANSWER de 64 MiB, peso 16 por coluna, MAX_BYTES, quarentena da consulta, limites de anexos e de progresso. O piloto reduz apenas MAX_ANSWER na cópia privada de HQ1 para testar fronteiras com entradas pequenas. O custo medido cobre a conversão Rust após step. O custo da VM, das estruturas do banco e dos nomes não é limitado por essa métrica. Uma célula convertida pode ultrapassar o saldo até a recusa, sem recontar o texto pelo tamanho bruto de origem. Não confundir a conta da resposta com o tamanho de uma janela de Cursor.

Manter API, tipos de retorno, argumentos faltantes como nulos, fechamento por Drop e regras de autorização. Tratar registro recusado como Failure::Host sem dados da consulta. Reverter a contagem separadamente se mudar a aceitação no limite. Preservar recusa segura se a instalação do autorizador falhar. Sem nova capacidade para CLI ou Settings.

## Registros locais

macOS 27.0 arm64, Python 3.11.6, rustc 1.100.1 edição 2024, SQLite vinculado ao sistema pelo próprio módulo. Em cada invocação, SELETOR é `tests.reconstrucao.host_queries.HostQueries.test_answer_budget` ou `tests.reconstrucao.host_queries.HostQueries.test_authorizer_registration`.

```sh
~/.local/share/aether-context-tools/bin/evidence-run /bin/sh -c 'umask "$1"; shift; exec "$@"' sh "$(umask)" env CARGO_BUILD_JOBS=1 CARGO_NET_OFFLINE=true nice -n 15 python3 -B -m unittest "$SELETOR"
```

| Caso | Red, código 1 | Green, código 0 | Refactor, código 0 |
|---|---|---|---|
| R241-HQ1 | run-20261228-235057.pyBWTzoN | run-20261228-235116.YxSIG2Sl | run-20261228-235130.HXIMt4A9 |
| R241-HQ2 | run-20261228-235100.NEfInuCA | run-20261228-235119.z2baGjFq | run-20261228-235133.uYojuLsE |

HQ1 mediu respectivamente excesso de slots em uma linha, excesso no primeiro texto, terceira linha além do saldo e expansão na segunda célula por UTF-8 inválido. Em Red, [5,3,6,3] células convertidas. Green e Refactor, [0,1,4,2]. Em Green o saldo foi verificado por linha e texto com subtração verificada. Refactor reusou o comprimento da lista de nomes já materializada e acrescentou o controle de resposta sem linhas com mais colunas que o saldo comportaria em uma linha. O custo fixo por linha só é debitado após step informar ROW. A resposta exatamente no limite foi aceita.

HQ2 registrou (1,1,false) em Red para tentativas de instalação, preparos da instrução solicitada e classificação como falha de host quando a instalação é recusada no dublê. Após verificar o retorno, Green e Refactor obtiveram (1,0,true). As consultas positivas, os argumentos ausentes, a recusa de mutação e de múltiplas instruções usaram o registro real. Cada consulta encerrou com igual número de criações e descartes de guardas de conexão e de instrução, inclusive nos erros. Os contadores atestam chamadas de limpeza, não o estado interno do SQLite.

O bloco congelado desde cfg(test) permaneceu idêntico a 82643d44, SHA-256 b959f92190fbd0f6ced460a3a2b32a3ad8b4e3047be9666d2cf4c0463637178c. Comparação local e inspeção dos resultados preservados via Context Mode. Resumos de revisão e diff com daily. Sem execução de legados ou integração com MediaProvider. A sincronização fica centralizada.
