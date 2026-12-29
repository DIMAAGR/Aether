# AET-241 · atributos Darwin e argumentos de execução

Plano prévio em 45693345, após [a revisão](revisao_process_policy.md). Mudança restrita a `process::limit_memory`. Nenhum ajuste de autorização, ABI, `thread_policy`, limite, ordem de hooks ou modo de execução. Sem configuração nova.

- R241-PR1 · `test_attributes_ownership`. Esperar zero destruições se init falha e uma por inicialização bem sucedida, incluindo rejeição dos flags, jetsam, NUL ou descarte sem spawn. Preservar erro, ausência de callback nas falhas e validação do limite antes de init.
- R241-PR2 · `test_program_once`. Esperar uma construção do programa antes de pre_exec e nenhuma dentro dele, mesmo endereço em path e argv[0]. Preservar bytes não UTF-8, argumentos vazios, ambiente explícito, sentinelas, limites ativo e inativo, SETEXEC e erro de spawn.

Extrair a função real com seu Drop. Interceptar registro de callback, contar a conversão usada pelo programa e simular libSystem. Manter os getters de Command reais. O teste nunca chama fork, exec ou jetsam. A contagem cobre conversões, sem inferir bytes alocados ou custo temporal. Reverter apenas a preparação local de atributos e ponteiros se a matriz divergir.

## Execução focal de 28/12/2026

macOS 27.0 arm64, rustc 1.100.1 (20ddd0171 2026-11-25), Python 3.11.6. Diretório temporário de `selecao.pilot`, rustc edition 2024. Um seletor por invocação, um por vez na raiz. Prefixar cada nome da tabela inicial com `tests.reconstrucao.process_policy.ProcessPolicy.` em SELETOR.

```sh
~/.local/share/aether-context-tools/bin/evidence-run /bin/sh -c 'umask "$1"; shift; exec "$@"' sh "$(umask)" env CARGO_BUILD_JOBS=1 CARGO_NET_OFFLINE=true nice -n 15 python3 -B -m unittest "$SELETOR"
```

| Caso | Red, saída 1 | Green, saída 0 | Refactor, saída 0 |
|---|---|---|---|
| PR1 | run-20261228-232308.KqE8jDqY | run-20261228-232320.BqTwt4AH | run-20261228-232332.fGlAQdvv |
| PR2 | run-20261228-232302.C5mfReSY | run-20261228-232324.ROQ14jqU | run-20261228-232333.tkuo9ALt |

O primeiro ensaio de PR1, run-20261228-232300.eBa5sis3, saiu 1 antes da asserção decisiva. A preparação com NUL em argumento retornou Ok neste caminho que apenas lê os getters. Usou-se NUL em valor de ambiente para exercitar de fato a rejeição da conversão, antes da edição de produto. Não há conclusão sobre spawn real com argumentos inválidos.

- PR1 mediu [1,1,1,1,1] destruições em falha de init, falha de flags, falha de jetsam, NUL no ambiente e descarte da preparação. Passou a [0,1,1,1,1]. A guarda nasce só após o retorno bem sucedido de init. O próprio Drop continua inalterado. O limite fora de i32 nem inicia a preparação.
- PR2 mediu (2,2,0) para conversões acumuladas do caminho antes e depois do callback e identidade dos ponteiros. Passou a (1,1,1). O prefixo opcional inclui o programa só em argv. O callback retém os donos após o descarte do Command no dublê. A comparação vale para esta entrada cujo caminho difere dos demais argumentos. O erro de spawn simulado foi 8.
- No Refactor a declaração de tipo foi simplificada e documentaram-se os dois vínculos de propriedade. A configuração preserva a ordem, SETEXEC, flags 0x0c, prioridade -1 e o mesmo limite de 512 para os dois estados do piloto. Nenhuma modificação na declaração externa, política ou cadeia de chamadas. Sufixo do arquivo a partir de `pub(crate) enum Ending` idêntico à base 45693345, SHA-256 aa7bab54a1ba10340a6e83b5c25e8e2eb6a984a1139352cf923c29ae1e5c2d32.

A interposição avalia ordem, posse, conversões e vetores C, sem atestar integração de ABI com Darwin, efeito no consumo do processo ou validação de lote. A pesquisa consultou o índice local, o processamento local conferiu as saídas originais e as regiões preservadas, e daily forneceu resumos de Git. A leitura pontual da função numerada foi necessária para editar o trecho. Sincronização e integração a cargo do responsável central.
