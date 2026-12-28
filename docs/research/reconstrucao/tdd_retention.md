# AET-248 · R248-RET1 e R248-RET2 · retenção após o encerramento

[Plano, inventário inicial e triagem dos chamadores](revisao_retention.md). Base `d83a14e6`, macOS 27.0 arm64, Python 3.11.6, rustc 1.100.1 (20ddd0171 2026-11-25). Os dois riscos foram reproduzidos antes de alterar o produto.

## Reprodução focal

O [piloto](../../../tests/reconstrucao/retention.py) compila com rustc o módulo completo de diagnóstico e o enum LaunchLogs do produto. Cada cenário roda em um processo próprio com diretório temporário exclusivo. A árvore de controle outside fica no mesmo temporário, fora da árvore descartável. O adaptador de Held mantém o FD vivo sem simular concorrência de locks. Entrada no reparo de APEX ou na rotação de laboratório é proibida na fixture. O arquivo do piloto manteve SHA-256 `d0725425e7e6d9bed069434ad6adfab419cb8965dbe950289c67408833158992`.

```sh
~/.local/share/aether-context-tools/bin/evidence-run /bin/sh -ec 'umask 022; exec python3 -B -m unittest -v tests.reconstrucao.retention.Retention.test_broken_stderr'
~/.local/share/aether-context-tools/bin/evidence-run /bin/sh -ec 'umask 022; exec python3 -B -m unittest -v tests.reconstrucao.retention.Retention.test_regular_sources'
```

Os comandos foram executados individualmente, em série, na janela de rustc. Cada diretório em `~/.local/share/aether-context-tools/logs/` preserva o comando, stdout, stderr e código.

| Caso | Red, saída 1 | Green, saída 0 | Refactor, saída 0 | Refactor com leitor compartilhado, saída 0 |
|---|---|---|---|---|
| R248-RET1 | run-20261228-195507.vd5nE2p7 | run-20261228-195527.VQdiSLTO | run-20261228-195616.wGFFIh94 | run-20261228-195643.0LPxwbee |
| R248-RET2 | run-20261228-195513.6jJP4GCb | run-20261228-195547.GPgmay0J | run-20261228-195618.NAX7SaiU | run-20261228-195645.JGYYwkwy |

## Decisões e controles

**RET1.** O controle com stderr funcional confirmou exatamente a causa com ID de revogação e tela bloqueada, a linha de erro do worker, o resumo do supervisor e o anúncio do arquivo. O aviso filtrado não foi publicado. Com a ponta leitora de um pipe fechada antes de iniciar o filho, três cenários terminaram em 101 no Red. Foram a emissão normal com Only, a publicação em destino preexistente e o aviso no Drop com a raiz previamente removida. O piloto não depende da interpretação de um FD inválido como canal fechado pela biblioteca.

No Green, as mensagens de console em Scratch::finish, Drop de Scratch e Drop de Rotation passaram a usar escrita consultiva. Os quatro cenários terminaram em zero. Com o pipe fechado, filtered.log permaneceu exato e o descarte ocorreu. O erro de publicação AlreadyExists foi exigido e observado no próprio filho. Falhas de criar ou escrever arquivo continuam a propagar. A rotação em si não foi executada. A fonte de retention.rs no Green tinha SHA-256 `707a939bb3290a3367e45b873ffca7c66321f9ad3ce8527ea30c32698747b1e8`.

**RET2.** O Red comprovou três efeitos distintos. O resumo usou a revogação 991 de um link em preview.stdout, publicou o texto da origem externa por link em host.stderr e, com session apontando a um diretório externo, substituiu o arquivo sentinela externo pela movimentação do host. O quarto caso atingiu o limite de três segundos antes de retornar da abertura do FIFO sem escritor. O timeout apenas encerrou o processo privado do piloto. Diretório no lugar do preview e staging ausente foram os controles sem falha.

No Green, os seis cenários completaram preservando o conteúdo externo. A leitura de host indisponível produziu o fallback session failed. A ausência de preview válido não acrescentou ID nem marca de bloqueio. Quando session é um link já no momento da seleção, o supervisor usa a raiz de scratch para filtrar, sem mover o arquivo através do link. O atalho de sucesso sem filtragem evita consultar a árvore. SHA-256 do Green de retention.rs `1eec227dc2822c265dd6b79b2d04aa7da0171e970db4b3df03d6107eb3f5f6f3`.

**Refactor.** O primeiro passo documentou as decisões de autoridade e descartou a construção antecipada do caminho do host. O segundo concentrou a abertura em checked_stream. A função recebe um nome fixo de worker ou o componente real de DirEntry::file_name. A versão imprimível do nome serve só para apresentação. O_NOFOLLOW e O_NONBLOCK precedem a validação de tipo. O mesmo metadata do FD determina o deslocamento dos 512 bytes finais. O leitor de linhas usa o próprio descritor conferido, e worker_stream mantém a assinatura para GuestLog e os recibos. As quatro reexecuções deram um unittest exato aprovado cada.

## Inventário final

| Arquivo em src/core/app/activity/diagnostics | SHA-256 | Métodos desta intervenção |
|---|---|---|
| mod.rs | `528aed76fbf9e94721b286c912b319c60c8d331ef601add7c25de1ec677df4e7` | worker_stream 24:4 adaptado, checked_stream 30:4 novo, category 42:4 preservado |
| retention.rs | `ad4af986b0ae0d296fb17b824872b2f1f07c2f9b017e806f9e254fb73f3cc7a7` | Alterados drop 51:8 e 64:8, tail 90:4 e finish 143:29. Preservados prepare_removal 17:4, cleanup 35:8, printable 103:4, create 109:29, new 115:29 e host_log 136:29 |

Os testes não demonstram imunidade à troca concorrente de um diretório pai entre a inspeção e o uso do caminho. Não alteram os escritores extras do host, os avisos do presenter, a limpeza de projeções somente leitura ou a ordem de propagação de erros dos chamadores. Sem execução de Cargo, testes legados, sessões Android ou rotação global. Nenhuma opção de configuração foi criada.
