# AET-247 · Custo da preparação e revogação antes do worker

Base 1ea33c51, macOS 27 arm64, Python 3.11.6 e rustc 1.100.1 em 28/12/2026. As linhas nas tabelas são da abertura. Context Mode processou `target/call-inventory-local.tsv`, o corpo de cada método citado e os consumidores internos. RTK resumiu Git. As contagens são chamadas deduzidas do fluxo, sem inferir ganho de latência ou de CPU. As leituras nomeadas que seguem esperas, escrita ou passagem de autoridade têm finalidade própria.

## src/core/app/activity/package_cache.rs

| Método | Custo por caminho e decisão | Controle de revogação |
|---|---|---|
| check_manifest 85–106 | Versão estável usa uma metadata. Se muda apenas ctime, read_limited 72–81 reposiciona e lê até 1 MiB mais um byte. A nova via observa o descritor uma única vez após essa leitura. Em conteúdo igual com segunda alteração de versão, três metadata passam a duas. Se os bytes já divergiam, o curto-circuito original também fazia duas. | A observação que reprova alimenta check_version. Nova mudança ou falha de I/O posterior não pode mascarar a negativa. Mantidos comparação de conteúdo, inode, titular, links, modo, tamanho e tempos. |
| apk 190–201, bind 242–292, framework_status 900–933 | Retornar a metadata que comprovou arquivo regular elimina a segunda consulta à origem em bind e ao framework em framework_status. Quatro entradas válidas no lock economizam quatro chamadas a metadata. Se a via com cache examina framework-res, mais uma. O descritor do framework permanece vivo. | A versão de origem é fixada mais cedo. Pending::check reabre o nome e compara antes de publicar. Uma troca durante o preparo pode ser recusada mais cedo. As duas consultas ao manifesto original em 250 e 255 cercam a leitura e a comparação pelo nome em 256 protege contra substituição. |
| matches 160–181 e unchanged 183–186 | m.len() agora usa um valor local. Eram três acessos ao mesmo objeto de metadados, sem três chamadas ao kernel. Mantidos digest limitado e reabertura. | Tamanho, data e perfil de acesso não substituem o conteúdo nem a conferência posterior do nome. |
| Pending::check 294–315 e prepare 317–336 | Versões da pasta retida e da localizada, manifesto nomeado e descritor original, origem e destino por pacote. O caso de ctime isolado pode reler os bytes por ambos os descritores. | Não reutilizar a conclusão de um descritor como prova do outro. A verificação antes de decidir não cobre o trabalho de cache posterior. |
| Pending::publish 355–410 | Para cada destino, conferir a versão vazia, clonar, verificar digest da cópia, eventualmente aplicar set_times e observar a nova versão. A closure em 385 roda duas vezes. Com a verificação interna de self.check, são cinco consultas a p.dest.metadata por pacote dentro de publish bem-sucedido. | verify_copies verifica pai, nome e cardinalidade antes e depois do rename. A abertura nomeada do manifesto em 397 ocorre depois de verificar todas as cópias. Compartilhar a fotografia anterior ocultaria substituições. |
| Setup::decide 121–145 e publish_checked 679–729 | Duas verificações de dono em torno da decisão e dois vínculos em torno da preparação das réplicas. | A decisão pode demorar. A publicação de identity depende da releitura das réplicas e do vínculo atual. Não se compartilha uma autorização entre as etapas. |

## src/core/app/activity/app_worker.rs

| Método | Custo e fronteira observada |
|---|---|
| profile 75–111 | Guardar os caminhos data, obb e media elimina duas construções comuns e uma adicional quando o acesso é limitado. Mantém a ordem das negações e aberturas antes das concessões de escrita. O caminho canônico do confinamento não substitui o caminho original entregue ao comando. |
| WorkerSpec::command 151–268 | Três chamadas a package passam a uma. Com splits, duas consultas a splits passam a uma. admission.rs:180–201 seleciona registro imutável ou sessão vinculada. Os dois fd.to_string de ramos diferentes usam descritores distintos. Mantidos perfil, herança, ordem e argumentos. |
| start 858–986 | Três host.check permanecem após a espera de installd e antes da projeção, após preparar o perfil e antes de obter endpoints, e após a entrega e antes do spawn. authority.rs:374–376 chama vold.rs:287–300. Cada consulta faz leitura não bloqueante de um byte, repetindo Interrupted. WouldBlock autoriza prosseguir, EOF revoga e marcador inesperado fecha o canal. InternalStorage::acquire 260–280 já faz duas consultas em torno do protocolo inicial. Não compartilham validade futura. |
| Mesmo start, validação interna | As cinco chamadas windows.configuration consultam uma referência fraca e o writer sob mutex em display.rs:387. As quatro Binding::checked de volume.rs:26–34 reabrem raiz e data e comparam titular, modo e identidade. O registro da testemunha, criação dos canais e preparação são fronteiras distintas. visual_request.rs:338–360,382–410 repete verify_dispatch_target antes e depois da testemunha e depois de prepare. Com a chamada do worker são quatro validações, cada uma com base e splits nomeados e retidos. Nenhuma foi suprimida. |
| Companions::start 485–524, Worker::require_live e release_activity 626–644 | A limpeza sonda filhos anteriores. O processo novo é sondado antes de publicar a chegada e depois da entrega ao canal, antes do byte que libera a Activity. Os pares UnixStream distintos têm papéis Binder e EGL diferentes. |

## Evidências isoladas

Substituir NOME por um método individual. Prefixo local `run-20261228-`. Red saiu com 1, Green e Refactor com zero. Tempos de unittest entre 0,000 e 1,67 s incluindo compilação de pilotos quando aplicável.

```sh
~/.local/share/aether-context-tools/bin/evidence-run /bin/sh -c 'umask 022; exec python3 -B -m unittest -v tests.reconstrucao.custo_pacote.Cost.NOME'
```

| Método | Red | Green | Refactor |
|---|---|---|---|
| test_manifest_reports_the_observation_that_failed | 171212.kwoF1II6 | 171232.DvBZ3xAc | 171302.dKauJUdU |
| test_boundaries_and_source_metadata | 171213.lJQF2veQ | 171234.lyLyuJBc | 171304.MSpmnvWX |
| test_command_reuses_only_stable_inputs | 171213.Euh7oGSq | 171235.B8A1Rdke | 171304.PkNFr3QM |
| test_channel_revocation_after_an_accepted_check | Preservação sem Red | 171246.SvT1J3yJ | 171304.F8NNXqwD |

A fixture compila check_manifest real com observações injetadas. A consulta excedente devolvia BrokenPipe no lugar de InvalidData. Os dois controles estruturais encontraram a consulta extra à origem e três resoluções do pacote. A caracterização compila InternalStorage::check real, observa aceitação e depois EOF ou marcador duplicado em dois pares UnixStream. Não exercita processos convidados, confinamento, volumes reais ou publicação completa. A compilação do produto fica com a coordenação. Sem mudança de CLI, Settings, formatos ou permissões. Para reversão, restaurar o retorno de apk e ambos os chamadores em conjunto, preservando os controles temporais.
