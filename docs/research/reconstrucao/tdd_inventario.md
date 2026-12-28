# AET-242 · Congelamento do legado

Base 0ef394ce, macOS 27 arm64, Python 3.11.6, 28/12/2026. A fixture de `tools/architecture/test_inventory.py` cria uma árvore temporária com TSV, binário, scripts inertes e Rust sintético. Cada invocação usa um único método exato, sem descoberta nem execução do legado. Comando reproduzível trocando NOME pelo método da linha.

```sh
~/.local/share/aether-context-tools/bin/evidence-run /bin/sh -c 'umask 022; exec python3 -B -m unittest -v tools.architecture.test_inventory.InventoryTests.NOME'
```

Evidências locais com prefixo `run-20261228-`. Vermelho teve saída 1, verde e refatoração tiveram saída 0, um caso por execução. Os tempos unitários da fixture são custos de controle, sem inferência sobre o runtime.

| Método | Divergência inicial e contrato agora exigido | Red | Green | Refactor |
|---|---|---|---|---|
| test_freeze | Aceitava script adulterado. Conferir origem antes de gravar, criação exclusiva | 161803.32nudQgC | 161816.ihAzJyDa | 161828.tBJWn9VD |
| test_check | Omitia quatro danos. Detectar edição, remoção, perda ou ganho de execução e link. Admitir arquivo novo | 161829.X6u0cCZa | 161838.Y4WqFSrE | 161850.0cRjsSOo |
| test_inline | Recusava adição e edição de produção. Preservar atributos, módulo e corpo do caso, incluindo chaves em literais e comentários | 161906.H4yfbhk5 | 161928.RXT9zUiQ | 161944.3wyefGYg |
| test_migration | Contava helper cfg(test) e depois recusava fachada equivalente. Admitir somente mod.rs previsto, recusar parte secundária | 161945.iI1J39H2 e 161948.M6L49tu4 | 161957.WdPnU2Gn | 161957.x2PugVRR |
| test_cli | Reportava sucesso ao sobrescrever. Distinguir 0 íntegro, 1 divergência e 2 entrada inválida | 162003.cR89Uzlw | 162011.AAY36IG7 | 162012.0fGFgyQB |
| test_missing_oracle | Lista inline truncada ocultava ausência. Conferir multiplicidade contra legado.tsv | 162022.4c2jqLcB | 162030.biDS6cHD | 162030.t66L8CX8 |

Antes da migração usar `python3 -B tools/architecture/inventory.py freeze arquivo.json` uma vez e guardar o SHA-256 externo do JSON. Reutilizar o original com `python3 -B tools/architecture/inventory.py check arquivo.json`. Tratar o manifesto, base.tsv, legado.tsv e o mapa de migração como insumos revisados. Regerar o manifesto depois da mudança invalidaria a comparação.

Arquivos dedicados ficam congelados integralmente. Adições independentes usam arquivos novos. Nos mistos o índice aponta 1.291 funções em 300 arquivos. A comparação lexical admite novos casos, preserva multiplicidade e identidade local e não verifica ligação pelo módulo pai, expansão de macros, helpers externos, registro por alvo ou resultado de execução. A enumeração por perfil e a regressão continuam necessárias. O bit de execução é observado no congelamento e não consta na base histórica. O índice local orientou a seleção, ctx_execute conferiu hashes e contagens e o RTK resumiu Git. Os logs originais ficam fora do índice.
