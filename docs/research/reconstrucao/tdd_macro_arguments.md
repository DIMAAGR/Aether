# AET-242 · Chamadas possíveis em argumentos de macros

Base `38441d5b`, macOS 27 arm64, Rust 1.100.1 e syn 2. Rodar o [comando da ferramenta](../../../tools/architecture/README.md) com `--macro-arguments` no lugar de `--calls`. O arquivo de saída é separado. Não usar as linhas de argumentos para atualizar hashes, aprovar revisões ou estimar o número de execuções.

## Decisão

[Inventory](../../../tools/architecture/calls.rs) visita uma vez cada argumento reconhecido até profundidade 16. A gramática de expressões separadas por vírgulas atende formatação, escrita, asserções comuns, dbg e panic. vec aceita lista ou valor e tamanho. matches examina somente o operando. O padrão e sua guarda continuam fora da análise. O scanner aceita nomes simples ou qualificados com std, alloc e core. Um nome local pode ocultar a implementação usual. Ignora itens declarados no bloco de um argumento, testes reconhecidos, sintaxes desconhecidas e listas que não puder analisar. Não resolve bindings ou expansão. O diagnóstico de ausência continua limitado.

- argument-file identifica caminho e tamanho no percurso físico comum.
- argument-edge registra arquivo, posição da função, posição da chamada, nome, expressão com literais mascarados e classes. macro-arg sempre indica uma hipótese. Inclui os contextos do laço ou desvio externo. Condições internas da expansão permanecem desconhecidas.
- argument-repeat tem as mesmas colunas de call-repeat, mas exige pelo menos uma ocorrência em argumento. Pode agrupar uma ocorrência externa e outra dentro da macro. Associar por arquivo e posição da função. Os índices dos literais são locais ao percurso daquele corpo. Não somar os totais dos dois relatórios.

## Provas de 28/12

Prefixo run-20261228-. Executar IDs por evidence-run python3 -B tools/architecture/focused.py ID. Os dois Reds usaram a visita original e falharam com código 101. Os Greens e as repetições passaram com código 0.

| ID | Red | Green | Refactor |
|---|---|---|---|
| R242-MAC1 | 181613.dA1Phfuo | 181658.crYYmqDn | 181723.8yVTwdXj |
| R242-MAC2 | 181616.o0HL1sQh | 181701.7hbmmz7m | 181725.XiJRUcRs |

MAC1 encontrou quatro pontos adicionais e um grupo de três usos atravessando a fronteira. MAC2 encontrou seis possíveis chamadas, sem interpretar padrão, guarda, item aninhado, caminho alheio, teste ou lista inválida. Em 181725.wsAwEctt a saída de --calls coincidiu byte a byte com 181410.QDWEtYWA, conforme cmp 181746.xpyct1Pc. A fila aceitou o inventário em 181746.fvHbVvEE. O controle negativo 181746.egGwN6DQ recusou a saída de argumentos na primeira linha, código 1.

Em 181731.phklgMBS, 563 arquivos, 1.577 pontos em 507 corpos, 241 em laço. 232 grupos candidatos em 144 corpos, 690 ocorrências incluindo pontos externos. Exemplos de falsos positivos por inspeção. Em environment/manifest.rs::installed o SHA de um split e o do APK principal têm bindings diferentes. Em android/intent.rs::host_request as clonagens do MIME pertencem a ações exclusivas. Em interfaces/cli/permissions.rs::json o pacote e a permissão usam variáveis distintas de mesmo nome. Nessa função há outra despesa real, a formatação hexadecimal por byte de ícone. Conferir o trabalho dentro de cada laço mesmo sem segundo sítio.

Sem efeito no produto, Settings ou CLI do runtime. Desfazer o novo modo, os testes novos e as três unidades da ferramenta juntos preserva a fila original.
