# AET-249 · Contas locais, cache e projeções

[Análise por método](revisao_facade_accounts.md). Plano de controles isolados antes da implementação, todos com entradas artificiais em temporário privado. Nunca consultar o HOME padrão. Usar apenas o módulo de armazenamento sem a feature keystore, sem manipular chaves, valores pessoais ou material persistente. Não registrar o conteúdo de nenhum registro nos logs.

Comando de uma prova por processo, substituindo o método em `~/.local/share/aether-context-tools/bin/evidence-run /bin/sh -c 'umask "$1"; shift; exec "$@"' sh "$(umask)" nice -n 15 python3 -B -m unittest tests.reconstrucao.facade_accounts.FacadeAccounts.test_refresh`.

| ID | Método | Controle |
| --- | --- | --- |
| R249-FACCT1 | test_refresh | Ausência inicial, versão legível, erro de leitura, desaparecimento, reaparecimento, falha antes de substituir o índice, segundo diretório e usuário Android inválido. Nunca devolver o estado antigo em ausência confirmada. |
| R249-FACCT2 | test_news | Avisos forçados e diferenças só projetam tipo, nome e visibilidade. Ordem antes/depois, consumo único, ausência, mudança silenciosa, sem consulta de tipos quando não há ouvinte. |
| R249-FACCT3 | test_visibility | Não copiar nomes recusados, no máximo uma consulta por candidato de GET_ACCOUNTS_AS_USER e por ADD. Manter autorização, identidade desconhecida e alvo legado. |
| R249-FACCT4 | test_reply | Resposta já reservada, sem vetores e Writer intermediários. Conferir bytes, ordem e comprimentos para conta, tipo, mapa, nulo e Unicode. |
| R249-FACCT5 | test_index | Formato exato, Unicode, delimitadores escapados e concessões ordenadas. Comparação do custo de gravação e de listagem sem duplicar chaves. |
| R249-FACCT6 | test_put | Substituição na cota sem alocação de chave nem perda de valor, entrada nova recusada, remoção e limites anteriores. |

Priorizar preservação de callbacks, privacidade e ordem dos erros. Em regressão, reverter o método e manter a reprodução local. Capacidades criptográficas e publicação de múltiplos arquivos exigem validação própria. A suíte diferencial e a integração com o runtime permanecem pendentes.

## Evidência local

macOS 27.0, rustc 1.100.1, edição 2024. Bases edec7810 e 3cd33622 idênticas na unidade e no codec de Parcel. Cada identificador completa o prefixo `run-20261229-`. Red reproduziu o problema por asserção, código 1 em cada seletor. Green e Refactor terminaram com código 0, um processo a cada vez.

| Caso | Red | Green | Refactor | Resultado observado |
| --- | --- | --- | --- | --- |
| FACCT1 | 011419.4BSBlTOQ | 011604.3D7YSlQQ | 011636.VZk2XEAI | Uma conta antiga após ausência confirmada → nenhuma. |
| FACCT2 | 011421.ub8V04O9 | 011608.sfYjZYT5 | 011642.wkszBEFW | Cinco grupos de campos dispensáveis no aviso forçado → zero. Consultas de tipos sem ouvinte 1 → 0. |
| FACCT3 | 011512.XmpNKX7s | 011609.PRXgFH3L | 011647.Fa5VZq1A | Para uma ou três contas recusadas, 3 e 5 alocações → 2 e 2. Consultas de tipo ao listar e adicionar 6 e 2 → 3 e 1. |
| FACCT4 | 011514.4SvKUCFn | 011609.dgs5NlgY | 011647.tjumWeMz | Alocações de tipos, usuário, pacote, mapa de pacotes e mapa de contas [1,3,3,5,6] → [0,2,2,4,3], equivalentes às da entrada e consulta ao armazenamento. |
| FACCT5 | 011515.jsFj51hp | 011610.UBMMBeIl | 011648.wovNAMcr | Gravação de índice simples e com concessões 6 e 21 alocações → 4 e 4. Chamadas a key na listagem 4 → 2. |
| FACCT6 | 011516.NHPh1WVo | 011610.hPujwrEa | 011648.v0kMUPCH | Substituição com 512 entradas 1 → 0 alocações. |

## Interpretação e salvaguardas

1. `Vault::refresh` mantém a versão correspondente aos registros anteriores quando a leitura falha. O erro continua propagando. A versão seguinte, inclusive ausência, é comparada com os últimos dados instalados. O caso abrange ausência inicial, índice ilegível por UTF-8, ausência após erro, segunda falha, reaparecimento por rename de conteúdo do mesmo tamanho e reinício. A criação proposital de diretório na posição do temporário impede a abertura para gravação, sem alterar a cópia ou enfileirar aviso. Um diretório vizinho ficou independente e a requisição Binder para usuário 1 recebeu EX_SECURITY. Não há prova de isolamento multiusuário Android ou recuperação entre dois renames diferentes.
2. `AccountRecord::notice` é compartilhado entre `told` e `Vault::touch`. A fila recebe apenas tipo, nome e visibilidade. O teste de memória usa marcadores sintéticos vazios sem persistência. A fila preserva o par anterior/atual e não anuncia alteração silenciosa. `Facades::account_news` preserva a diferença entre None e Some(false), incluindo a entrega geral quando não há ouvinte específico.
3. `Facades::accounts_shown` copia apenas o nome selecionado. `answer` mantém a exigência de um autenticador conhecido em GET_ACCOUNTS_AS_USER e de gestão em ADD. A consulta de visibilidade só busca diretamente o alvo no caso legado positivo. Preservados solicitante, valor indefinido, tipo desconhecido, caso de gestão e recusa anterior à primeira escrita.
4. `write_filtered` conta itens à medida que `write_accounts` ou a resposta de tipos e mapas escreve. O índice do campo sobrevive a uma realocação. Para um mapa de pacotes a cardinalidade já é conhecida. VAL_PARCELABLE recebeu tamanho exclusivo sem construir um segundo Writer. A sonda usa Reader e Writer do produto. A expectativa de bytes é composta separadamente com os primitivos do mesmo codec. O Refactor adicionou conferência de crescimento sem pré-reserva e rejeição de sufixo inválido antes de emitir. O medidor ainda usa a capacidade reservada e separa alocações iniciais de realocações.
5. `save_all` e `escape` escrevem em um único índice. A coleta exige o texto exato e a releitura pública das concessões em ordem. `list_token_grants` move as chaves de cada registro e ainda fornece uma cópia própria para cada concessão. As alocações observadas não incluem o número de crescimentos da String. Sem mudança na ordem de publicação ou no formato de armazenamento.
6. `put` preserva remoções e limites em bytes e usa get_mut para substituir na cota. A inserção nova verifica a cota antes de copiar a chave.

Nenhum dado pessoal, serviço criptográfico ou usuário real foi consultado. O piloto substitui a resolução do diretório padrão por uma falha explícita e injeta apenas diretórios sob o temporário privado. A declaração de serviços, a tabela de autenticadores e o suporte a extras fora das rotas exercitadas são dublês. O trecho entre encode_u32 e load_index permanece idêntico à revisão edec7810. Testes antigos intocados em accounts/tests.rs, prefixo SHA-256 cd5dea0c0962ceab. Diff --check limpo. Context Mode para busca, grafo de chamadas, comparação dos trechos e auditoria compartilhada. RTK nos resumos Git e leitura direta dos trechos para análise completa e edição. Evidência focal curta verificada diretamente. Sem indexar valores privados ou saídas RTK. Sem Cargo, Android, suite legada ou experiência de falha no provedor real. Integração e sincronização centrais separadas.
