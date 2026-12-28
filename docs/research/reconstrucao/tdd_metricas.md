# AET-242 · métricas sintáticas

28/12/2026, base 0ef394ce, macOS 27.0 arm64 26A428. Rust 1.100.1, Cargo 1.100.1, syn 2.0.119, proc-macro2 1.0.107 e quote 1.0.47. [Módulo e fixtures](../../../tools/architecture/metrics.rs) na versão de SHA-256 `1aaf1383f34d072828074823dfefe3327d0e7838566f45d8ac37ffdf6c4a5dc8`. Sem Android ou alteração do produto. Cada processo executou exatamente um teste novo no perfil test. Comando interno de evidence-run com umask restaurada a 022 e NOME da tabela.

```sh
cargo test --manifest-path tools/architecture/Cargo.toml --locked --bin architecture -- metrics::tests::NOME --exact
```

Evidências sob `~/.local/share/aether-context-tools/logs/run-20261228-` mais o sufixo. Cada Red falhou na asserção indicada, saída 101. Cada Green e Refactor observou o esperado, saída 0.

| ID e NOME | Fixture, esperado e Red observado | Red | Green | Refactor |
|---|---|---|---|---|
| M242-1 `counts_decisions_and_nested_items_once` | Função local, trait e impl. Esperava 4 corpos, máximo 10 decisões incluindo base, profundidade 3 e extensão 6. Recebeu 0 corpos. | 161724.nE9pTg5L | 161755.GnuRbkAH | 161812.Ni5QSUa4 |
| M242-2 `groups_equal_and_renamed_bodies_without_losing_operators` | Cinco arquivos em ambas as ordens. Esperava par textual e trio estrutural, excluindo operador e controle diferentes. Recebeu lista vazia. | 161826.orFf4dqT | 161851.86Lvx2PJ | 161905.38pIso0S |
| M242-3 `reports_declared_api_and_excludes_only_proven_test_items` | cfg, reexports e visibilidade restrita. Esperava 8 declarações e ausência do impl exclusivo de teste. Recebeu 0 declarações. | 161921.NYvxgQvk | 161951.hs3APi2r | 162012.TXyAQYZf |
| M242-4 `includes_associated_and_foreign_exports_with_cfg_controls` | Constante associada, FFI, macro e aliases aninhados. Esperava 8 declarações. Recebeu 3 com self repetido. | 162029.k1muwYSH | 162047.BmziExMz | 162102.q40tAinm |

Após refatorar o visitante, M242-1 a 3 repetidos individualmente em 162106.YGazhQi9, 162106.6qcou1wA e 162107.pOVat5C6, todos 1/1. O executor informou 0,00–0,01 s por teste, sem estimar custo da árvore real. A análise usa corpos Rust com pelo menos 150 bytes de tokens para clones, inclui funções menores no relatório de concentração e distingue API escrita de alcance efetivo. Não expande macros nem atribui equivalência semântica, acesso externo ou inutilidade por contagem. A CLI e o Settings permanecem inalterados.
