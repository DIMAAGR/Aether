# AET-247 · Seleção e representação do launcher

Plano em 93520ed5. [Revisão nominal](revisao_display_catalog.md). Pilotos propostos em tests.reconstrucao.display_catalog.DisplayCatalog com compilação isolada de funções em diretório privado.

* DC1 test_launcher_selection. Contar percursos das declarações e acessos ao manifesto no contrato Declares. Em admissão de linha, conservar ordem de digest, pacote, versão, target e launcher. Não varrer declarações de uma entrada já recusada. Uma busca por launcher mais a validação independente do alvo no caso de alias. Conservar as mensagens específicas de visual_profile e admit.
* DC2 test_launcher_record. Comparar launcher-v1 sem criar vetores de campos. Validar o número do dispositivo armazenado como u64, admitir mudança de dispositivo e nenhuma divergência em proprietário, inode, digest, certificado ou sufixo. Exigir a mesma gramática de separadores e terminação.
* DC3 test_rebind_prefix. Observar as cópias do prefixo de origem em rebind. Não alterar a consulta de titular, versão do volume, a decisão de reescrita ou a ausência legítima. Bloquear origem alheia.
* DC4 test_screen_arithmetic. Simular dimensões extremas retornadas por main_extent, inclusive u32::MAX e tamanhos assimétricos. Preservar precedência da janela existente, ajustes de orientação, título, limites e ordem de arredondamento. O piloto não exige monitor conectado.

Os recibos de catálogo e os registros de Settings têm contratos próprios. Não inferir concessão de execução a partir de um desses registros. Reverter qualquer corte que relaxe validações ou altere mensagens e prioridade de recusas.

## Execução focal

macOS 27 arm64, Python 3.11.6 e rustc 1.100.1. Casos em série pelo helper selecao.pilot. Cada comando compilou e executou um único piloto extraído do arquivo ativo.

```sh
~/.local/share/aether-context-tools/bin/evidence-run /bin/sh -ec 'umask 022; exec nice -n 15 python3 -B -m unittest -v tests.reconstrucao.display_catalog.DisplayCatalog.test_launcher_selection'
~/.local/share/aether-context-tools/bin/evidence-run /bin/sh -ec 'umask 022; exec nice -n 15 python3 -B -m unittest -v tests.reconstrucao.display_catalog.DisplayCatalog.test_launcher_record'
~/.local/share/aether-context-tools/bin/evidence-run /bin/sh -ec 'umask 022; exec nice -n 15 python3 -B -m unittest -v tests.reconstrucao.display_catalog.DisplayCatalog.test_rebind_prefix'
~/.local/share/aether-context-tools/bin/evidence-run /bin/sh -ec 'umask 022; exec nice -n 15 python3 -B -m unittest -v tests.reconstrucao.display_catalog.DisplayCatalog.test_screen_arithmetic'
```

| Caso | Red, saída 1 | Green, saída 0 | Refactor, saída 0 |
| --- | --- | --- | --- |
| DC1 | run-20261228-234504.IaEcmzOv | run-20261228-234528.bLPqeyXJ | run-20261228-234552.JOup1Sfc |
| DC2 | run-20261228-234505.oW3OCY9K | run-20261228-234530.ZpnTl473 | run-20261228-234554.2FFm4gnv |
| DC3 | run-20261228-234506.CfAzynaZ | run-20261228-234530.f23O9iHp | run-20261228-234555.O1U5Ldpb |
| DC4 | run-20261228-234507.jXFsvkwM | run-20261228-234531.rP0FXnn0 | run-20261228-234556.OvBjEpjM |

* DC1 contou duas buscas em entrada direta no Red. check_visual reduziu a uma e conservou a verificação adicional do alvo de alias. O digest recusado deixou de percorrer as declarações. O piloto usa Declares e processos simulados e confere a ordem de diagnósticos inclusive com launcher duplicado e primeiro item desabilitado.
* DC2 contou 356 construções de vetores no conjunto de entradas antes da mudança e zero após splitn. O Refactor nomeou os quatro campos, incluindo a cauda literal. A referência do piloto preserva a semântica anterior em separadores vazios, espaços, Unicode, CRLF, número de campos e limites de u64. O contador observa as construções explícitas de Vec, não o alocador global.
* DC3 observou 16 cópias de prefixo pela projeção antiga e zero após o empréstimo em volume_prefix. Nenhuma escrita em ausência, prefixo divergente ou registro igual. Uma escrita na troca de digest aceita. A fixture substitui os serviços de leitura, prova de titular e publicação.
* DC4 reproduziu overflow na multiplicação de dimensões. O cálculo intermediário em u64 coincide com a referência em u128 nos 40 pares de dimensões dos dois formatos. O Refactor documentou o limite antes da conversão para u32. O piloto usa pontos sintéticos, sem abrir janelas reais.

O código a partir do primeiro cfg(test) de cada arquivo permaneceu idêntico a 93520ed5. Sem execução do legado ou build Cargo.
