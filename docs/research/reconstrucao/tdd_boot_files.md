# AET-247 · Projeções textuais do boot

Plano prévio sobre 40648878. [Fluxos e decisões](revisao_boot_files.md). Testes sintéticos em tests.reconstrucao.boot_files.BootFiles. Extrair somente as funções puras de produção. Usar o contador de alocações e realocações do piloto private_objects, em processo separado por caso. Excluir criação da entrada, comparação e impressão da contagem. Não inferir latência, RSS ou bytes a partir de chamadas do alocador.

* BF1 test_mount_rows. Em boot_files::mounts a quantidade de alocações de sucesso deve ser a mesma para uma ou 500 cópias de uma sequência com os mesmos mounts. O iterador deve recusar linha fs malformada mesmo para destino ignorado. Conferir ext4, flags, 240 caracteres hexadecimais e nomes APEX a cada ocorrência relevante antes de deduplicar. Uma repetição tardia inválida deve falhar. Exigir data e system, preservar acesso, LF, ordem lexicográfica da linha integral, colisão entre nome de módulo e montagem convencional. Não criar cache fora da chamada.
* BF2 test_configuration_paths. Em system_profile::base_without_library_config e config_path eliminar as alocações por linha e segmento na aceitação. Conferir aridades permitidas de dir, file, fs e alias antes da análise dos caminhos, inclusive a presença de campos excedentes. Recusar caminhos relativos, componentes especiais ou vazios, árvore de permissões ou sysconfig e destinos inseguros de alias. Manter Unsupported e InvalidData distintos, inclusive precedência na mesma linha e entre linhas. Não ampliar a gramática.

Reverter apenas a função envolvida se mudar conteúdo publicado, classificação de erro ou validação de duplicatas. Não modificar leitura de arquivo, versão, pins, funções de hash, ordem de criação dos objetos ou tabelas entre sessões. Sem teste legado, emulador ou benchmark.

## Execução em 28/12/2026

Base 40648878. macOS 27 arm64, rustc 1.100.1 e Python 3.11.6. Um piloto por vez em diretório temporário privado. Antes das seis execuções a memória livre informada variou de 29% a 32%, com mais de 3 GiB livres em disco. O primeiro pedido de leitura dos limites não encontrou RTK no PATH, bloqueando a execução. A consulta com o diretório das ferramentas locais no PATH confirmou os limites antes do Red.

```sh
~/.local/share/aether-context-tools/bin/evidence-run /bin/sh -ec 'umask 022; exec nice -n 15 python3 -B -m unittest -v tests.reconstrucao.boot_files.BootFiles.test_mount_rows'
~/.local/share/aether-context-tools/bin/evidence-run /bin/sh -ec 'umask 022; exec nice -n 15 python3 -B -m unittest -v tests.reconstrucao.boot_files.BootFiles.test_configuration_paths'
```

Logs com prefixo `run-20261228-`. Um caso por invocação, falha por contagem no Red (1), sucesso em Green e Refactor (0). Medida em chamadas de alocação mais realocação na função extraída. BF1 compara uma sequência com a mesma sequência 500 vezes. BF2 usa 500 repetições de onze linhas válidas.

| Caso | Red | Green | Refactor |
| --- | --- | --- | --- |
| BF1 | 230858.jaFQuCgL · 40 / 18.004 | 230924.fXHxbNFi · 11 / 11 | 230945.sKoIzvtl · 9 / 9 |
| BF2 | 230858.OBVhX1qf · 14.000 | 230924.CvtYewLr · 0 | 230945.dkd9L6EJ · 0 |

No Green, mounts separou os destinos fixos dos módulos emprestados. O Refactor reservou exatamente os lugares das linhas finais e explicitou a ordem usada no digest. Duplicatas inválidas continuaram falhando. A regra de aridade do manifesto passou a dispensar o vetor e config_path passou a acompanhar o componente anterior sem guardar segmentos. No Refactor, a terceira palavra fica disponível para validar o destino do alias e a contagem para ao constatar excesso. Os casos exercitam separadamente a gramática e os caminhos, preservando a prioridade do erro da linha.

Estado e recursos por RTK. Context Mode para busca por fonte, recuperação das seis contagens e conferência de igualdade de ambos os blocos cfg(test) com a origem. Nenhuma execução de legado ou compilação do produto. A quantidade de alocações no fixture não estabelece tempo de boot nem ganho integrado.
