# AET-244 · CAT1–6 em tools/architecture

Plano anterior ao Red em 157a0b7f. Aplicar [catálogo por variante](plano_catalogo_sites.md), primeiro corte observacional. Sem chamar o produto, alterar seus arquivos, executar casos antigos ou atestar cobertura dinâmica. Os recibos de sites são independentes dos formatos --calls, --macro-arguments e grafo de camadas. Um inventário produzido com lacunas é uma fila de revisão. Não habilita o aceite integral.

* CAT1 body_ownership. Manter identidade de corpos sem site, funções locais, closures, ABI C, método default e impls homônimos.
* CAT2 resolve_stage. Caminho real de stages, reexportação, alias local, glob e sombreamento. Rejeitar falso vínculo.
* CAT3 variant_selection. Não misturar perfis, cfg_attr, teste, escopo inativo e condição desconhecida.
* CAT4 macro_boundary. Separar candidato em macro de ponto direto e registrar geração opaca, limite e rótulo fora do vocabulário sem exportar texto arbitrário.
* CAT5 transport_collision. Rejeitar duplicidade na chave serializada sem coluna. Preservar pontos de mesmo nome em linhas distintas e distinguir encaminhador.
* CAT6 source_roots. Separar raízes, reconhecer somente montagens hospedadas declaradas, recusar caminhos estranhos, links e ciclos. Fixtures mínimas em diretório privado.

Executar somente o seletor novo exato por vez, offline, -j1, sem incremental ou símbolos de depuração, no target preexistente de tools/architecture. A pasta de dependências desse target estava ausente. A coordenação autorizou reconstruir apenas as quatro dependências fixadas no lock da ferramenta.

## Execução CAT1–6

29/12/2026, macOS 27.0 arm64, Rust 1.100.1. Ferramenta em target próprio, proc-macro2 1.0.107, unicode-ident 1.0.27, quote 1.0.47 e syn 2.0.119. Após os focais o target ocupava 318 MiB. Usar a raiz do checkout, com mais de 25% de memória livre e mais de 2 GiB de disco. Um processo por vez. Definir seletor com o nome na tabela e raiz com lib ou bin. Cada comando abaixo guarda um recibo independente, restaurando a máscara do chamador.

```sh
mask=$(umask)
~/.local/share/aether-context-tools/bin/evidence-run /bin/sh -c 'umask "$1"; shift; exec "$@"' focal "$mask" env CARGO_INCREMENTAL=0 CARGO_PROFILE_TEST_DEBUG=0 CARGO_PROFILE_DEV_DEBUG=0 nice -n 15 cargo test --locked --offline --manifest-path tools/architecture/Cargo.toml --target-dir tools/architecture/target -j1 --bin architecture -- "sites::tests::$seletor" --exact
~/.local/share/aether-context-tools/bin/evidence-run /bin/sh -c 'umask "$1"; shift; exec "$@"' focal "$mask" env CARGO_INCREMENTAL=0 CARGO_PROFILE_TEST_DEBUG=0 CARGO_PROFILE_DEV_DEBUG=0 nice -n 15 cargo run --locked --offline --manifest-path tools/architecture/Cargo.toml --target-dir tools/architecture/target -j1 --bin architecture -- --sites "$raiz" keystore telemetry
```

Recibos locais com prefixo run-20261229-. Fixtures sintéticas. Cada Red compilou e falhou no oráculo com 101 porque a coleta inicial vazia não entregava os fatos esperados. Cada Green e Refactor retornou 0 com um teste aprovado e 27 filtrados.

| ID | Seletor | Red | Green | Refactor |
| --- | --- | --- | --- | --- |
| CAT1 | body_ownership | 055944.5LF7SvYF | 060211.jCJwwKkh | 060406.LxFFIqui |
| CAT2 | resolve_stage | 055956.W2Y3nUU0 | 060219.PzQBuhk4 | 060409.hwx6tkS0 |
| CAT3 | variant_selection | 055956.eF9Qszoh | 060219.WCtalw5D | 060409.JcBwV1zl |
| CAT4 | macro_boundary | 055957.tA1oOlrH | 060220.tmnCTzjh | 060409.bzMAkOCD |
| CAT5 | transport_collision | 055957.6X4HFNaV | 060220.Yw3Y58o0 | 060409.L4anmykg |
| CAT6 | source_roots | 055957.6MP9bSXK | 060220.5aENN3QO | 060409.t2xAjlAv |

Dois controles adicionais antes do Refactor. CAT3 detectou #[test] isolado contado como ativo em 060302.fS7NbmZx e passou com metrics::test_only em 060333.3EKyZNlE. CAT6 recusou inicialmente a montagem válida de release_label pelo Admin em 060311.p6I1K4A0 e passou em 060337.9apJZMs7 com autorização pela tripla pai, atributo e nome lógico. Trocar o nome continua recusado. As outras rotas ascendentes previstas ligam binder_domain a broker_layout e session_broker, system_config a compat_changes, CLI a release e o binário a três origens hospedadas. A caminhada recusa links e ciclos em árvore estável. Não garante atomicidade diante de substituição concorrente da árvore.

A ferramenta separa --sites dos modos de chamadas e grafo. Compartilha avaliação de condições, declarações, resolução após a coleta e análise de argumentos de macros conhecidos. A saída TSV delimita variante, arquivos, corpos e posições desde 1, locais por dono lexical, encaminhamentos, inativos, lacunas e total anterior ao terminador. Só nomes de eventos no vocabulário são publicados. O Refactor conservou os oráculos extras. Nenhuma bateria, compilação do produto ou execução histórica nestes recibos.

## Recibos de inspeção

keystore e telemetry são nomes fornecidos ao analisador. Não acionam features de compilação do produto. A biblioteca inicia em src/lib.rs. O executável inicia em src/main.rs, refere-se à biblioteca pelo nome externo e monta os caminhos hospedados a partir de src/hosted.rs. Os dez pontos de m03.rs (nove em launch, um em child) integram o segundo universo mesmo estando fisicamente sob tests. Os inativos são marcas sintáticas nos limites de seleção, não contagens de funções. As demais raízes previstas são interfaces/admin/src/lib.rs e interfaces/{settings,studio}/src/main.rs, sem recibo real nesta etapa.

| Raiz e recibo | Arquivos | Corpos | Locais | Inativos | Encaminhadores | Lacunas | site-end |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| lib 060413.4AbgB0C9 | 759 | 6075 | 38 | 744 | 1 | 232 | 7850 |
| bin 060417.EzFjJWP4 | 44 | 239 | 12 | 39 | 0 | 67 | 402 |

Ambos saíram com 0. A amostra prévia coincide em 50 posições e 48 nomes. process.main em hosted.rs:191,215 e select.signature em admission_check.rs:66,98 aparecem em linhas distintas. Uma colisão de arquivo, linha e nome independe da coluna e permanece sinalizada em CAT5. Não se conclui daí que toda operação esteja instrumentada.

## Decomposição e próxima prova

A leitura dos dois recibos e das respectivas posições via Context Mode encontrou 299 lacunas, distribuídas abaixo. Preservar a procedência de cada uma nas novas emissões. Arquivar por raiz e variante as posições antes e depois, motivos antigos e novos e destinos resolvidos. Toda posição precisa continuar pendente ou ter resolução demonstrada. Reportar entradas adicionais em separado.

* 94 ambiguous-binding em lib, 37 arquivos. Hipótese CAT9 em layers/resolution.rs:65–90. Um módulo e o valor importado homônimo dividem uma única chave. Quando selection::installed é qualificado, substituir o prefixo selection pela função selection::selection repete o prefixo até o detector de ciclo recusar a consulta. Exemplos análogos em activity/mod.rs:124–125 e linux/threads/mod.rs:7,9. Provar em sites::tests::namespace_prefix o uso de mod + use homônimo, chamada simples, alias que realmente aponta para stages, via glob, alias concorrentes e ciclo real. Limitar o ajuste ao resolvedor usado por --sites. Um prefixo qualificado de módulo declarado continua módulo, o último segmento em posição de chamada pode ser um valor. Preservar recusa de conflitos não provados e a semântica do grafo de camadas. Medir o saldo antes de prometer redução.
* 11 importações glob em lib, duas super, sete referências a variantes de Principal, FixturePrincipal ou BinderFixturePrincipal e duas a io::ErrorKind. Verificar primeiro a resolução de super. Enum externo requer procedência explícita. Não descartar ambiguidades por grafia.
* 166 macros opacas, 100 lib e 66 bin. Os 62 include_str!, 19 include_bytes!, 9 env!, 6 concat! e 14 cfg! permitem testar uma classificação de insumo estático quando a origem e os argumentos forem comprovados. Não imprimir seu conteúdo. Restam 16 unreachable! (11 vazias), 14 line! locais de cli/inspect.rs:35 que escrevem saída, 11 transaction_class!, 6 setting!, 4 addr_of!, 2 offset_of!, 2 asset! e um asm!. Analisar argumentos executáveis e registrar o que for expansão não provada. Não promover line! por semelhança ao builtin nem eliminar a leitura de propriedades em setting!.
* 22 macros de item, 21 lib e uma bin. Doze thread_local! podem inicializar valores. Cinco macro_rules! exigem vínculo de uso. Cinco global_asm! requerem fronteira específica. Uma regra geral de exclusão esconderia trabalho.
* Cinco receptores e um sombreamento, em lib. profile.rs:95,98 e stages.rs:258,304 encaminham chamadas. installd/app_data/migration.rs:43 trata metadados de diretório. O mark de binder_domain/managed.rs:315,328 recebe callback. Registrar o destino ou exigir decisão por dono e versão, sem inferir da palavra mark.

CAT7 propõe um verificador focal de decisões por variante, posição e SHA-256 da fonte. Detectar edição do mesmo tamanho, mudança de corpo, exclusão sem justificativa, remoção, dupla atribuição e deriva de posição UTF-8. Conservar no denominador corpos sem evento e pendências, separando exclusão, acompanhamento parcial e suficiente. CAT8 propõe integração do recibo à governança com falha explícita em gerador ausente, versão incompatível, total incorreto, término ausente, origem órfã e variante faltante. A emissão de uma fila íntegra deve admitir lacunas. O aceite integral precisa recusá-las. Evitar nova visita de AST por função.

## Limites da prova

O visitante opera na sintaxe. Não resolve todos os padrões de sombra, métodos por tipo, expansão procedural, geração de corpos, todas as posições com atributos condicionais nem igualdade semântica entre tipos genéricos. A verificação lexical de rotas não confere o hash do artefato, fechamento Cargo real ou proveniência inteira das montagens externas. Hash, decisão e recibo do binário devem ser vinculados depois. Swift e assembly permanecem fora do denominador Rust.

A medição posterior precisa conferir nomes e caminhos efetivamente exportáveis, correspondência por artefato, tempo de ativação autorizada e execução por PID e thread. launch.rs:285,323,330 e reservation.rs:119 precedem a captura. O destino de stages.rs:205–236 está em TLS. Confirmar o que fica fora do escopo, sem antecipar autorização. Medir perdas, amostragem, filtros, custo desligado, impacto de captura, entrega à interface e interpretação de falhas. Returned em Producer::timed não discrimina um Err interno. Nem duração exclusiva, nem CPU, espera ou alocação decorrem da contagem de locais. Esses recibos não satisfazem a medição de fase 4 ou o aceite integral de AET-244.

## CAT9 e CAT10 · namespace e política

Mesmos comandos, com namespace_prefix e graph_policy_isolation, 33b766c6 e edições paralelas. CAT9 confirmou em 060836.EwjydltO o falso unresolved glob de super no filho adapter. A primeira solução passou no caminho positivo, mas 060858.I4yfzgWB apontou uma fixture incorreta no ciclo. O scanner só coleta aliases de nome arbitrário com argumento. Dar um argumento às chamadas da fixture inclusive a do ciclo conservou a exigência de três recusas (ciclo, múltiplos destinos e destino desconhecido). Green 060917.d4lcdq1s, Refactor 060925.XUHnHy7s. CAT10 é o controle de preservação da política. Passou antes em 060840.6EAD4HZY, durante em 060902.tjuRRPWt e depois em 060927.MCvIZFGK. CAT2 repetido em 060927.gJMPwi7d. Cada sucesso teve um teste aprovado e 29 filtrados.

Graph mantém o conjunto de funções apenas para o visitante de sites. resolve_path usa essa distinção quando um prefixo qualificado ou alvo de glob corresponde a módulo declarado, com alias único para função declarada. Um valor na posição final ainda percorre seu alias. O controle do grafo continua recusando o alias no exemplo sintético. Não há exclusão por nome nem mudança de política.

Nova emissão lib 060930.WnI2mQ9b terminou em 7755 com 6076 corpos e 136 lacunas. bin 060934.mnIt37Jg repetiu integralmente os registros anteriores. Diferença de linhas por multiconjunto nos dois pares via ctx_execute, com saídas brutas preservadas. Todas as 50 posições de chamada foram mantidas. Saíram as 94 ambiguidades e os dois globs de super, sem lacuna nova. Restam 203, sendo 166 macros opacas, 22 de item, 9 globs, 5 receptores e 1 sombra. Não é uma comparação de checkouts congelados. Seis origens Android mudaram de tamanho na janela, em authority/{others,others/listing,projection}, launcher, launcher/eligibility e microg. Dez linhas de corpos saíram e onze entraram, além de três linhas inativas deslocadas. Uma prova de paridade de todos os corpos exige fontes idênticas. O controle isolado da resolução vem das fixtures.
