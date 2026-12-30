# AET-241 · Android após a posição 66 de pacotes

## Escopo e plano

Continuação de [criação](rodada_installd.md) em `7f4b1b22`. Preservar a
[divisão](frentes_onda2.md) e os números físicos do TSV, inclusive o cabeçalho
na primeira linha. A leitura de `wave2/pacotes.queue.tsv` conferiu o SHA-256
dos bytes descompactados. O grafo nessa revisão conta 490 arquivos sob
`src/subsystems/android`. Essa contagem não mede métodos revisados.

### Pacotes 67–72 · installd/app_data/migration.rs

GitNexus context e impact upstream com testes e profundidade 3 para cada
método. A contagem é a de símbolos alcançados, sem inferir frequência.
O grafo não resolve as três entradas de protocolo. A fonte
[protocol.rs](../../../src/subsystems/android/installd/protocol.rs)
mostra os consumidores nas linhas 192, 180 e 185 respectivamente.
O custo abaixo é estático, por solicitação.

| Posição e método | Impacto | Decisão e condição a preservar |
|---|---|---|
| 67 migrate_app_data | 0, indeterminado | Valida usuário, volume e pacote nessa ordem antes de formar CE/DE. Manter o diagnóstico de erro de migração e os testes diretos em app_data/mod.rs. |
| 68 migrate | 1 | inspect verifica marca e descritor. A segunda inspeção de DE protege contra troca antes da primeira marca em CE. verify_transfer repete a verificação de identidade e marca em torno da remoção. Conservar as cinco autorizações e o erro de transferência após remoção. |
| 69 cleanup_invalid_package_dirs | 0, indeterminado | Até quatro raízes, custo proporcional às entradas e aos subdiretórios excluídos. Eliminar a coleção intermediária de caminhos e a cópia no erro de enumeração. Preservar ordem, diretório ausente tolerado, falha de enumeração fatal e aviso sem nome bruto para erro de exclusão. |
| 70 fixup_app_data | 0, indeterminado | Duas raízes do usuário 0. Interromper no primeiro erro, com caminho da raiz. Não paralelizar. |
| 71 fixup_user | 1 | Por pacote lê dono e os dois inodes anotados uma vez. Nome canônico evita ler inode do filho. Manter ambas as formas de identificar cache. |
| 72 fixup_group | 2 | Recursão pós-ordem, pilha proporcional à altura. FORCE pode exigir descendentes mesmo sem mudança local. Preservar grupos alheios, autorização SETATTR e modo de cache. |

Plano focal da posição 69 antes da edição. Extrair o método real em fixture
Rust isolada, observar ordem e falhas com diretórios simulados e comparar
alocações de caminhos com o percurso de referência sem coleção. Cobrir
zero, CE, DE e ambos. Reversão local ao laço anterior. A hipótese é de
alocação por chamada, sem estimativa de latência, disco ou RSS. Sem nova
configuração, coordenação no Core, roteamento QGK ou capacidade do Settings.
Revisão independente e reconciliação incremental permanecem abertas.

### Resultado focal 69

Na [fixture](../../../tests/reconstrucao/installd_diagnostics.py), o contador
local de chamadas a `format!` observa a construção de caminhos para usuário 7.
Mede formatações, sem interceptar o alocador. Nas quatro combinações de CE/DE,
os percursos completos ficaram na ordem prevista. Diante de falha ao enumerar
a primeira raiz com ambas as opções, a versão anterior formatava quatro
caminhos. O piloto inicial `PrDS7l0D` mostrou saída 101 em duas execuções.
Acrescentar stderr à asserção revelou 4 em vez de 1 em `bIE2fc3X`.
[cleanup_invalid_package_dirs](../../../src/subsystems/android/installd/app_data/migration.rs)
agora encadeia os caminhos sob demanda e move o caminho para o erro.
`evidence-run python3 -B -m unittest tests.reconstrucao.installd_diagnostics tests.reconstrucao.installd_paths tests.reconstrucao.installd`
passou 14/14 em `m6JpBzDy`. Rustfmt 2024 acusou disposição do laço
em `Nu7rCYqQ`, ajustada em `tV2icV6E` e conferida em `NPB8lKSE`.
Diagnósticos após a formatação passaram 3/3 em `qnFWvnK9`, inclusive
stderr fechado. O coletor restaurou a máscara do chamador no subprocesso.
O parâmetro file recusou o caminho externo do log. O processamento usou
ctx_execute com a fixture local e os recibos pelo identificador.

### Pacotes 73–86 · app_data/mod.rs e paths.rs

Mesma revisão e parâmetros do grafo. A busca por chamadas na fonte, excluindo
testes, completa o impacto ausente dos helpers importados. São sítios
estáticos. Não inferir contagem de solicitações.

| Posição e método | Consumidores e custo | Decisão |
|---|---|---|
| 73 require | 22 símbolos upstream, médio. Criação, exclusão, migração, reparo e perfis | Uma chamada de política por decisão com classe DIRECTORY. Não memorizar entre mudanças de identidade. |
| 74 valid_package | check_package, decode e limpeza, linear nos bytes | Preservar segmentos ASCII e sufixo depois do primeiro hífen. A limpeza também trata nomes de exclusão. |
| 75 check_package | criação e migração | Compartilha 74, só formata erro quando inválido. |
| 76 check_user | protocolo, criação, migração e limpeza, cinco pontos | Limite constante de multiplicação. A conversão rejeita negativos pelo limite superior. |
| 77 check_volume | criação, migração, limpeza e reparo | Distinguir ausência, UUID malformado e volume fora da sessão. Busca de barra linear. |
| 78 uid | criação e perfis | Composição aritmética após validação. Não incluir métodos homônimos do endpoint. |
| 79 cache_gid | cinco pontos entre criação e reparo | Conserva o usuário e o UID fora da faixa de aplicações. Repetição aritmética sem acesso a disco. |
| 80 shared_gid | preparação de perfil | Grupo compartilhado, identidade de sistema ou ausência. Não unificar com cache_gid. |
| 81 home_mode | dois pontos de criação | Regra única por SDK, custo constante. |
| 82 ce_path | criação, migração, limpeza, reparo | Caminho especial data para 0. Uma String por chamada. |
| 83 de_path | mesmos quatro fluxos | Formata user_de inclusive para 0. Manter separado de CE. |
| 84 sandbox_paths | criação e limpeza | Até duas formatações sob demanda, preservadas em 69. |
| 85 open_optional | criação e migração, cinco pontos | Uma abertura. Apenas NotFound permite ausência, erros de permissão continuam fatais. |
| 86 subdirectories | seis pontos entre criação e reparo | Varredura linear e vetor de nomes. Coleta completa antes de qualquer alteração dos filhos impede reparo parcial se existir arquivo não diretório. Manter a barreira. |

Sem estado novo ou nova instrumentação em produção. As decisões de
autorização, erros e marcas de disco continuam observáveis pelos contratos
existentes. O piloto não demonstra paridade Android nem fecha a revisão.
