# AET-247 · Descida por diretório e posse do manifesto

Plano antes do Red em 96be9ceb. Revisão em [revisao_cache_pacotes.md](revisao_cache_pacotes.md). Apenas cache_dir, apk e Pending::publish em src/core/app/activity/package_cache.rs. Sem mudar medição, instantâneos, armazenamento verity ou testes anteriores.

1. **R247-PC1** · test_cache_root. Eliminar somente o clone da raiz na primeira descida. Contar duplicações e aberturas em diretório privado. Manter 0700 e UID efetivo inclusive no primeiro segmento. Recusar modo ou titular incorreto em qualquer nível. Conservar propagação de NotFound e descritor original utilizável.
2. **R247-PC2** · test_apk_root. Exigir pai e arquivo regular, sem duplicar a raiz para obter o primeiro pai. Contar níveis, confirmar pai entregue, uma leitura da versão da origem, erro em caminho inválido e recusa de diretório no lugar do APK. Sem mudar a primitiva de caminhos do host.
3. **R247-PC3** · test_manifest_move. Extrair publish integral. Uma entrada com capacidade de sobra permite distinguir identidade da alocação e comprovar a eliminação da cópia. Conferir concatenação, retorno de contagem e decisão, ordem da checagem das cópias antes e depois do rename, erro anterior que impede publicação e substituição posterior que impede sucesso. A rotina toma posse do manifesto somente após a última validação. Sem transferir a responsabilidade pelo FD original.

Pilotos rustc privados por nome em série. Prefixo tests.reconstrucao.package_cache.PackageCache. Os contadores se referem à fronteira instrumentada de cada método. Não demonstram latência de inicialização ou comportamento integral da plataforma.

## Execução em 28/12/2026

macOS 27 arm64, Python 3.11.6, rustc 1.100.1. Cada execução usou um temporário privado. Comando de PC1, repetido separadamente por seletor da tabela em cada etapa.

```sh
~/.local/share/aether-context-tools/bin/evidence-run /bin/sh -ec 'umask 022; exec nice -n 12 python3 -B -m unittest -v tests.reconstrucao.package_cache.PackageCache.test_cache_root'
```

IDs com prefixo `run-20261228-`. Cada comando executou um caso. Código 1 em cada Red, 0 em cada Green e Refactor.

| Caso | Red e primeira divergência | Green | Refactor |
| --- | --- | --- | --- |
| R247-PC1 test_cache_root | 223716.Pu5X1keG · 1 duplicação da raiz do volume, esperado 0 | 223733.Kr98oIVG | 223752.LXKPpL8h |
| R247-PC2 test_apk_root | 223718.nrBfCg6k · 1 duplicação da raiz do sistema, esperado 0 | 223736.NxFe27oY | 223754.uuTJBtJG |
| R247-PC3 test_manifest_move | 223719.s9cHTKdV · alocação diferente apesar da capacidade livre | 223737.qEUIgDyj | 223755.ItdOksl4 |

No Green a primeira descida partiu do descritor emprestado e a publicação moveu os bytes já validados. No Refactor a função local `checked` concentrou as quatro verificações de diretório incluindo `data`. A descida de APK separa o primeiro componente e mantém a posse do pai devolvido. O arquivo do manifesto permanece vivo durante a publicação.

PC1 e PC2 usam descritores reais locais, contadores na fronteira de abertura, metadados e duplicação e injeção de UID divergente. No sucesso, PC1 manteve quatro aberturas e quatro consultas de metadados dos filhos. PC2 verificou dois níveis e uma consulta do arquivo. PC3 usa dublês para ordenar as checagens e falhas de publicação. O vetor ainda pode crescer se faltar capacidade. Nenhum contador equivale a rastreamento de syscalls. Os cenários de concorrência de verity permanecem separados conforme a revisão. A prova não inclui compilação integrada, regressão ou boot.

Git resumido por RTK, consulta por fonte via Context Mode e processamento dos registros e do diff original com ctx_execute. A leitura exata confirmou alterações restritas aos três métodos. A sincronização e a integração dos resultados cabem à coordenação da campanha.
