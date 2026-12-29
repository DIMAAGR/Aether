# AET-248 · Duração do APK de origem e custo do fallback

Plano anterior ao Red em [visual.rs](../../../src/core/app/activity/visual.rs). [Revisão](revisao_visual.md). Dois pilotos isolados em `tests.reconstrucao.visual.Visual`, sem abrir volumes reais. Cada chamada usa rustc em diretório temporário privado. O helper de selecao.py extrai somente a função sob teste.

* VI1 `test_release_source`. Extrair create_admitted e instrumentar o parâmetro Vec por uma estrutura que contém o Vec, empresta os mesmos bytes e conta Drop. Conservar a ordem de publicação do APK, aquisição, provisionamento, validação de vínculo, verificação de código, identidade e resolução de catálogo. Antes de entrar em open a origem deve ter sido destruída exatamente uma vez e a reserva ainda deve estar compartilhada. Exercitar regimes com e sem SystemServer, persistência, recusa de provisionamento, recusa de catálogo, falha de abertura e prova nativa apenas em criação durável QuickCore. Os consumidores de dados e as autoridades são dublês. A métrica é vida do objeto, sem estimar RSS ou tempo.
* VI2 `test_legacy_fallback`. Extrair installed e registrar a ordem das consultas. Usar diretórios sintéticos relativos ao temporário e dublês de raiz, estado e recibo. Uma variante da mesma função força o ramo counter-audit sem ler a configuração pessoal. Exigir raiz inicial mesmo em retorno antecipado, preservar avaliação curta de external, installation e kept. Só montar o nome do pacote legado ao examinar efetivamente essa instalação. Exercitar ausência, legado incompleto e completo, precedência de runtime, dados preservados, app externo e recusa do recibo. A métrica é a chamada para formar o nome, não a quantidade total de alocações.

Não consolidar leituras de autorização, alterar a descoberta do bundle nem reaproveitar o vetor original para dispensar a leitura dos arquivos publicados. Reverter a alteração correspondente se a ordem de erros, a reserva, os metadados, a prova ou a seleção mudar.

## Resultado em 45693345

Fonte idêntica à revisão de planejamento. macOS 27 arm64, rustc 1.100.1, Python 3.11.6. Um comando por vez em cada fase.

```sh
~/.local/share/aether-context-tools/bin/evidence-run /bin/sh -ec 'umask 022; exec nice -n 15 python3 -B -m unittest -v tests.reconstrucao.visual.Visual.test_release_source'
~/.local/share/aether-context-tools/bin/evidence-run /bin/sh -ec 'umask 022; exec nice -n 15 python3 -B -m unittest -v tests.reconstrucao.visual.Visual.test_legacy_fallback'
```

| Etapa | VI1 | VI2 | Observação |
| --- | --- | --- | --- |
| Red | run-20261228-232121.KViMRfJK | run-20261228-232121.T8VvYT35 | Ambos 1. Em open o contador de descarte ainda era zero. A consulta de nome legado ocorria logo após root, antes de container, runtime e kept. |
| Green | run-20261228-232128.HLcxS4Y1 | run-20261228-232129.ACknXlSE | Ambos 0. Descarte explícito após Entry::resolve, composição do nome apenas na queda para o laboratório. |
| Refactor | run-20261228-232136.GGwmaQGo | run-20261228-232139.KSLgVbf4 | Ambos 0. Variável legacy_root separada do caminho final e comentários de propriedade e ordem. |

Cada Green e Refactor executou exatamente um caso por invocação. VI1 observou um descarte antes da sessão e nenhuma liberação antecipada da reserva. VI2 preservou a busca inicial da raiz em todos os ramos sem acrescentar cfg, com zero consultas de nome legado nos retornos antecipados. Os cinco testes congelados no arquivo coincidem byte a byte com 45693345. Não houve Cargo, execução do legado, medição de RSS nem abertura de apps reais.
