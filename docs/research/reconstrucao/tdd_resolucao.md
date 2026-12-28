# AET-242 · Resolução de referências Rust

Na revisão `65211e2d`, as fixtures de `tools/architecture/layers/resolution/tests/reconstrucao_resolucao.rs` usam arquivos Rust em memória, processados por `syn` e pelo mesmo `Graph` da ferramenta. Ambiente macOS 27.0 (26A428), arm64, rustc 1.100.1 (20ddd0171), Cargo 1.100.1 (3acc79c0c). O primeiro Red foi produzido durante a passagem de `90578167` para `65211e2d`. A coleta de produção da ferramenta, a bateria e os testes anteriores não foram executados neste recorte.

## Provas focais

Executar na raiz. Trocar o sufixo de `nome` pelo caso desejado. Cada chamada usa um único nome completo.

```sh
nome=layers::resolution::tests::reconstrucao_resolucao::relative_aliases_follow_their_declaring_scope
mask=$(umask)
~/.local/share/aether-context-tools/bin/evidence-run sh -c 'umask "$1"; shift; exec "$@"' sh "$mask" cargo test --offline --locked --manifest-path tools/architecture/Cargo.toml --bin architecture "$nome" -- --exact
```

Os IDs abaixo têm prefixo local `run-20261228-`. Cada Red saiu com 101 por uma asserção da fixture. Cada Green e repetição final saiu com 0. Na repetição final cada chamada selecionou um teste, com 14 filtrados.

| ID | Sufixo exato | Red | Green | Refactor |
| --- | --- | --- | --- | --- |
| R242-L1 | `relative_aliases_follow_their_declaring_scope` | 164428.2nIlDhPu | 164502.ag2qdgnq | 164904.dPMIUsl5 |
| R242-L2 | `local_globs_resolve_reexports_and_reject_ambiguity` | 164534.SDqv0tqJ | 164614.a5VaVuvu | 164916.hnCUmTvs |
| R242-L3 | `uncertain_conditions_remain_visible` | 164639.UyMXSg1N | 164711.0AItLGE9 | 164916.9dRH0yzC |
| R242-L4 | `missing_local_targets_never_look_external` | 164749.rsp73Ugo | 164810.KlHYp8X2 | 164916.JW7jnIwR |

L1 também falhou em `164412.mgQuIuGW` antes de mover a fixture para o namespace aceito pelo seletor. L4 também falhou em `164735.msvv0mBw` antes da inclusão do controle de `use crate as root`, ainda antes da implementação correspondente.

## Resultado por contrato

- **L1.** O conjunto vazio de arestas escondia `shared → core/app`. A coleta agora preserva o escopo de declaração do alias e o distingue do escopo de uso. Uma reexportação pode anteceder o alias que usa. Dois blocos podem reutilizar o nome sem sobrescrever a decisão do outro. A expansão repetida do mesmo prefixo gera diagnóstico.
- **L2.** O glob da segunda fachada perdia a dependência do item publicado pela primeira. O resolvedor expande módulos locais até estabilizar os nomes, filtra visibilidade por componentes de caminho e preserva a precedência de declarações explícitas. A fixture cobra o destino proibido, um destino permitido, uma publicação privada que deve ficar de fora e diagnósticos de ambiguidade e alvos desconhecidos. No refino, o conjunto de nomes explícitos ficou restrito aos escopos com glob.
- **L3.** O Red registrou apenas a aresta proibida. Faltavam três diagnósticos de condição desconhecida. O mesmo seletor avalia `cfg`, `cfg_attr` aninhado e `path` ativo. Um item definitivamente desabilitado sai da análise. Se a condição puder alterar a seleção, a ferramenta informa arquivo e linha e inspeciona a referência possível. O teste também verifica o nome de arquivo retornado ao caminhador.
- **L4.** O Red retornou uma lista vazia para membros locais ausentes. Agora a inspeção verifica o prefixo local e o destino resolvido, inclusive nas fachadas sem proprietário. Uma reexportação de `std` válida não cria dependência local. Identificadores brutos e aliases da raiz preservam o proprietário real.

A ferramenta permanece uma análise de código-fonte. Ao atingir um item declarado, a validação de componentes termina, pois métodos e itens associados dependem de tipos. Globs fora de módulos locais, inclusive variantes de enum e crates externas, exigem revisão e continuam como lacunas. Duas rotas de glob podem gerar diagnóstico conservador mesmo quando chegam à mesma definição. Expansão de macros, nomes gerados e resolução completa de valores locais continuam dependendo do compilador. Os testes não demonstram ausência de pendências no grafo do produto. A mudança é exclusiva da ferramenta de desenvolvimento e não cria uma opção de runtime.

R242-NESTED · Seleção por tools.architecture.test_focused.FocusedTests.test_resolution_namespace via python3 -B -m unittest. O nome exato do novo módulo era recusado em 164527.fjECH6aw. Passou em 164540.l0az8NAn e 164541.H1MWhtWU, recusando módulo desconhecido, teste fora do prefixo e features indevidas.
