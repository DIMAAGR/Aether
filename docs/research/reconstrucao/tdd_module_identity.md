# AET-242 e AET-248 · Identidade física e lógica

## Plano antes do corte

O [grafo](plano_binder_domain.md) de 3d393b00 motiva duas provas privadas. BD1 cobre a transferência conjunta, primeiro com direct externo e depois com direct interno, os hashes em contexto, a permissão de novos casos e o isolamento das fachadas antigas. BD2 deve negar declarações inativas, aliases, ambiguidade de arquivo e desvios do plano mesmo com hashes idênticos. O inventário permanece ancorado em legado.tsv, base.tsv e no manifesto congelado. A tabela de migração só confirma a projeção esperada. Não pode introduzir outra.

O exercício usa uma biblioteca Rust fictícia, sem compilação, com nomes repetidos em origens distintas e um teste ignorado. O diretório privado, o manifesto e as mutações são descartados em cada seletor. Os controles negativos começam na projeção aceita para que uma recusa genérica não simule sucesso. Nenhum teste ou manifesto histórico será executado ou regravado.

## Decisão e limites

Em [inventory.py](../../../tools/architecture/inventory.py), check carrega a projeção uma vez. Enquanto não houver destinos Binder, preserva os caminhos históricos. Quando aparece um dos onze destinos, require_binder_plan exige as oito origens, tarefa, decisão e listas exatas. Outra linha não pode reivindicar um destino reservado, mesmo com ponto, recuo ou troca de caixa. binder_targets verifica a unidade inteira antes de escolher um arquivo para cada conjunto de hashes. A recusa invalida o grupo e deixa a verificação dos demais arquivos prosseguir. A regra antiga de fachada nos módulos alheios continua em destination.

declarations usa os tokens existentes para conferir cabeçalhos externos completos em escopo de arquivo, incluindo visibilidade, cfg, path e nome. A comparação exclui comentários e espaço. Rejeita duplicatas, invocações de include, atributos internos, identificadores de módulo crus, módulos esperados ocultos em blocos e testes da suíte dentro de outra expressão. source continua verificando arquivos e caminhos físicos. A cadeia começa em src/lib.rs, mantém keystore na aresta de activity e só aceita activity.rs. Uma futura transferência para activity/mod.rs requer outra prova de raiz. No estágio intermediário direct ainda aponta a ../direct_domain.rs e usa os dois irmãos locais. Depois, direct/mod.rs usa ../../angle.rs e ../../presenter.rs. layout e session continuam externos e trace resolve no diretório de session_broker.rs.

Cada origem conserva a exigência do multiconjunto de blocos com contexto. Os novos casos podem ser acrescentados. Não se congela um hash novo da suíte completa. O piloto de transferência do produto ainda deve comparar os sufixos com auxiliares presentes no plano, inclusive reconstrucao_stop. O reconhecimento léxico restringe a forma aceita e não comprova expansão de macros, seleção real de crate pelo Cargo, identidade de libtest ou compilação. BD3 e a migração de produto permanecem pendentes. Nenhuma operação do runtime ou Settings mudou.

## Evidências de 29/12/2026

macOS 27.0, Python 3.11.6. Para cada sufixo de [ModuleIdentity](../../../tools/architecture/test_module_identity.py), em série com umask 077 restaurado, usar `~/.local/share/aether-context-tools/bin/evidence-run nice -n 15 python3 -m unittest tools.architecture.test_module_identity.ModuleIdentity.test_SUFFIX`. Recibos locais com prefixo run-20261229-. Cada Red saiu 1, cada Green e repetição saiu 0 com um teste reportado.

| Caso e sufixo | Red | Green | Refactor |
| --- | --- | --- | --- |
| BD1 routes | 032928.GlGFYWfA | 033015.hIirOCyV | 033058.1zrr1bU4 |
| BD2 declarations | 032928.ktQeTzZ8 | 033015.MDm7xxFV | 033059.42aQqUGP |
| BD2 boundaries | 032928.PZLpYRPV | 033015.8Pe09N37 | 033059.GgQ0YTRt |
| BD2 aliases | 033037.3dkwCnSh | 033043.u2hDukN1 | 033059.fCUD9UIU |

Os três primeiros Red recusaram as transferências válidas antes dos subcasos negativos, com cinco origens no estágio parcial e seis no completo. No Green passaram as mesmas projeções e recusaram alterações de nome, corpo, atributo, escopo, caminhos, vínculos, origens concorrentes e symlink. O quarto Red expôs separadamente cinco aliases aceitos, três na projeção e dois nas declarações. A correção passou os cinco subcasos. A refatoração separou a confirmação do plano e retirou a dupla resolução física na mesma passagem sobre o grafo. Context Mode local para retomada, pesquisa, processamento de fontes e recibos, RTK para estado e resumo Git. Sem execução de legado, Cargo, varredura do produto ou atualização do manifesto.
