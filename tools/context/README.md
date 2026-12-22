# Índice local do Aether

Este instrumento é exclusivo de desenvolvimento. Git, arquivos atuais e evidências originais são as fontes de verdade. O índice é uma projeção local para investigação. O runtime, a distribuição e os testes Android não dependem dele.

## Operação

Com Python 3.11 e o ambiente local existente, execute na raiz da árvore desejada.

```sh
python3 tools/context/install.py
export PATH="$HOME/.local/share/aether-context-tools/bin:$PATH"
aether-context index
aether-context status
aether-context sync
aether-context verify
aether-context stats
aether-context search 'G10.3' --source tasks/169-quickcore-autoridade.md
aether-context search 'G10.3' --source tasks/169-quickcore-autoridade.md --exact
aether-context prune
```

O instalador copia o comando e o observador para o ambiente existente. Recusa substituir hooks alheios ou alterar `core.hooksPath`. O Git compartilha hooks entre árvores, por isso somente árvores registradas pelo instalador têm sincronização automática. Para desativá-la nessa árvore remova apenas o marcador criado por ele em `git rev-parse --git-path aether-context.enabled`. Reinstale após revisar alterações na ferramenta. Os hooks chamam a cópia instalada, nunca executam scripts da branch.

- `index` reconcilia verificando todos os hashes. No início da sessão use `sync`, que compara metadados e só reprocessa alterações. Há uma segunda conferência antes da publicação do manifesto. Após interrupção execute `sync` novamente. Não apague o diário parcial.
- `post-checkout`, `post-merge` e `post-rewrite` aguardam a sincronização, inclusive em pulls com merge ou rebase. `post-commit` solicita uma atualização oportunista em segundo plano. Se o terminal encerrar o processo filho, a próxima chamada a `sync` reconcilia o estado. Uma operação sem alteração não precisa disparar hook. Confira `logs/context-last.log` e `logs/context-failed-*.log` no ambiente local. Em caso de edição ativa opcionalmente rode `aether-context watch` em primeiro plano. Usa FSEvents pelo Node, agrupa eventos por 1,5 s e termina com Ctrl+C. Pause antes de medir desempenho.
- `status` compara a árvore ao manifesto e aos IDs presentes. `verify` também relê conteúdos e falha com revisão divergente, pendências, fontes desatualizadas ou órfãs. Não certifica a relevância semântica da pesquisa. `prune` retira fontes administradas obsoletas apenas da própria árvore. Use `sync` para preencher lacunas.
- Para pesquisar use `ctx_search` com `scope: worktree` e o campo `prefix` de `status` seguido do caminho relativo completo como `source`. Descarte resultados de outros rótulos ou revisões. `search` sincroniza, consulta via MCP e confere a assinatura do arquivo. `--exact` procura frases tokenizadas diretamente no FTS5 do mesmo índice em modo somente leitura, sem ranking do MCP e limitado a cinco trechos por expressão. Não substitui uma busca exaustiva.
- `stats` acrescenta a medição nativa de conteúdo poupado. A cobertura local mede fontes vigentes sobre elegíveis. Sem contagem independente de todas as leituras, a fração de operações atendidas pelo MCP é desconhecida. Compressão não mede essa fração. A métrica de disco mostra bytes do banco de projeto compartilhado e sua variação, sem WAL e sem atribuir escritas simultâneas. CPU soma o processo e filhos concluídos. RSS é o maior pico individual no macOS. Contadores de blocos podem ser zero no host.

## Escopo e segurança

A seleção começa por arquivos rastreados e novos não ignorados do Git. Inclui as linguagens, scripts, configurações, testes, documentos, tarefas e evidências textuais admitidas pelas extensões em `aether-context`. A receita versionada em `tests/fixtures/aosp-profile` aponta para Android 15 r1. Para cadastrar fontes externas, separe em uma pasta revisada **apenas** os arquivos upstream pertinentes de cada tag e use `aether-context index --aosp android-15.0.0_r1 /diretorio/revisado/android-15.0.0_r1`. A associação é local, por árvore, com rótulos `aosp/TAG/arquivo`. Não registre uma árvore Android inteira ou diretórios pessoais. Nenhum download é feito.

Exclua de antemão dados privados, credenciais e segredos. Filtros de nomes e padrões são proteção adicional e não reconhecem todo dado sensível. O índice rejeita links, arquivos binários, UTF-8 inválido, arquivos acima de 8 MiB, chaves, sinais de credenciais, diretórios ocultos não aprovados, dependências e saídas geradas, inclusive `target`. Remove URLs, e-mails e caminhos pessoais reconhecidos. O texto pesquisado pode divergir do original. Logs fora do repositório exigem avaliação manual e projeção segura antes de `ctx_index`. Não indexe saídas do RTK.

O manifesto privado em `~/.local/share/aether-context-tools/indexes/PROJETO/ÁRVORE` registra revisão, árvore, caminhos relativos, assinaturas, hash SHA-256 do original e da projeção, tamanho e ID. Há um escritor cooperativo por projeto, checkpoints por fonte, substituição atômica do manifesto e limite mínimo de 1 GiB livre para iniciar novas gravações. O identificador lógico é estável por árvore e caminho. Branches na mesma árvore substituem o conteúdo. Árvores distintas recebem rótulos distintos porque o servidor pode procurar um rótulo no projeto e remover todas as fontes homônimas. Nunca faça purge global. Árvores distintas podem duplicar conteúdo para preservar escopo. O servidor 2.2.7 apaga por `source_id` numa tabela FTS sem índice nessa coluna. Cada arquivo trocado varria o banco inteiro com a trava de escrita, e outros processos desistiam em 5 s com `database is locked`. O `install.py` aplica [source_index.py](source_index.py), que localiza as linhas pela tabela de conteúdo, e `sync` cria uma vez o índice `idx_aether_chunks_source`. Só a versão 2.2.7 com o texto esperado é editada. Os originais ficam ao lado, com sufixo `.aether-original`, e `python3 tools/context/source_index.py restore` os devolve. `status` e `stats` não esperam um `sync` em andamento e informam `sync_running`. O `ctx_doctor` acusa a configuração do Claude Code porque ela é personalizada. Não rode `setup` nem `ctx_upgrade` para calar esse aviso.

## Contrato verificado

Consulte o [projeto oficial](https://github.com/mksglu/context-mode), o [código-fonte do servidor](https://github.com/mksglu/context-mode/tree/main/src/core) e confira a versão efetivamente instalada antes de adaptar o cliente. No pacote local 2.2.7 foram consultados o README e `server.mjs`, especialmente `resolveProject`, `pickSource`, `deleteChunkRows` e `purgeScope`. As mutações passam exclusivamente pelo stdio local com `ctx_index` e `ctx_purge` por rótulo. A consulta SQLite é somente leitura. Uma alteração no esquema, formato de resposta ou versão exige rever a integração e repetir a prova.

Execute `python3 -B tools/context/validate.py` via `evidence-run` com a máscara original do chamador. A fixture cria um projeto temporário, duas árvores, duas sessões e escritores simultâneos. Confere criação, edição, desaparecimento da versão anterior, renomeação, remoção, checkout, commit, isolamento, filtros de conteúdo, interrupção e recuperação. O teste não limpa sessões de terceiros.
