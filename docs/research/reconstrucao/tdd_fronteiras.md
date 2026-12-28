# AET-242 · Fronteiras do runtime

28/12/2026, base 0ef394ce com 18 edições preservadas, macOS ARM64 27.0 26A428, Rust e Cargo 1.100.1. Ferramenta isolada [architecture](../../../tools/architecture/README.md) com syn 2.0.119 travado. A ferramenta não afeta Settings ou execução do produto. O fixture é o trecho próprio de cada função de teste. Logs brutos em run-20261228 seguido dos identificadores abaixo.

| ID do [manifesto](../../../tests/reconstrucao/cases.tsv) | Falha esperada e observada | Red 101 | Green 0 | Refactor 0 |
|---|---|---|---|---|
| R242-01 | Ausência das duas direções por alias e reexportação. Após correção, apontar a origem proibida e o ciclo, sem contar homônimo ou teste. | 161715.AclSoOop | 161842.5guXYKLS | 162110.dVzWJORQ |
| R242-02 | Importação ausente não diagnosticada. Após correção, marcar a lacuna e selecionar a dependência só no perfil solicitado. | 161725.miRJSZgv | 161845.kxH7nCw6 | 162110.nt9GkG0Z |
| R242-03 | helper.rs não localizado. Após correção, seguir path, recusar duas fontes para o mesmo módulo e ignorar ramo de teste ausente. | 161942.q7lMLljr | 162031.5EeB9uOk | 162110.CdMD28sD |

Red e Green por `cargo test --locked --manifest-path tools/architecture/Cargo.toml --bin architecture -- NOME --exact --nocapture`. Após formatação e ligação ao executor, `python3 -B tools/architecture/focused.py ID` confirma uma execução por nome e saída. Cada invocação passou por evidence-run com umask original restaurada no subprocesso. Sem uso de bateria. Inventário inicial congelado por `python3 -B tools/architecture/inventory.py freeze tools/architecture/legacy.json` em 162036.gD77i2z8 antes de alterar o produto, 2.856 arquivos e 300 origens inline. Verificação integral e avaliação de custo pendentes. [Limitações explícitas do analisador](../../../tools/architecture/README.md).
