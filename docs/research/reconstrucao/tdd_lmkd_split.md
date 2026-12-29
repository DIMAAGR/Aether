# AET-243 · separação interna de LMKD

AND-658 em 6ffb8fe2. Origem src/subsystems/android/lmkd/mod.rs, SHA-256 7b023379ecc04fc4dc292fbf2930a3207155b6806d3c8549887d21f245a63028. [Mapa](indices/migracao.tsv), [laço](tdd_lmkd_poll.md). O módulo público deve continuar exportando Config, Budget e serve. src/hosted.rs:194 seleciona o serviço e tests/differential/m03.rs:656–686 monta a sessão. Nenhuma operação do host ou chamada a Linux nova. Os testes legados residem em módulos vizinhos, fora das origens editadas.

* mod.rs fica com tipos e propriedade únicos. Config, Admitted, Shared, Client, Dying e Service nas linhas originais 51–140. shared:211 recupera o lock. property, booted, load_settings e set_property:508–537 continuam comuns à construção e atualizações. Mesmo com leitor, contexto e permits para o PID são obrigatórios antes do get. Não reter autorizações ou valores entre leituras.
* supervision.rs recebe serve:141, Source::as_fd, gone, pending, run:215 e forget_the_dead:379. Entrada pelo Domain remoto Lmkd e listener antes de propriedades, monitor ou script, watchdog com try_lock, configuração de monitoramento, aviso e laço. Os Arc mantêm cada snapshot durante poll sem prender o registro. Descartar as referências inclusive após EINTR. Remoção em ordem inversa, despacho por identidade, novo cliente e depois pressão. Não alterar o ciclo de deadlines nem a confirmação do roteiro.
* clients.rs recebe accept, drop_client, command, reply, prioritize, set_targets:337–506, sem forget_the_dead. Conferir PID com a origem do canal, direitos do descritor, PacketStream e limite de três clientes. O fechamento solta reivindicações, conserva processos. Prioridade válida atualiza no registro ou pede admissão à autoridade sem o mutex. Não confundir recusa de dono com ausência. Resposta que falha pode retirar cliente. Manter limite temporal, truncamento e publicação de níveis, sem otimizar a montagem da string nesta divisão.
* pressure.rs recebe Process para Admitted, Shared::{level,pressure,bite}, Service::{follow,next_look,relieve,choose,announce,notify}. Uso, vida e encerramento pertencem à identidade admitida. A pressão compara a pegada do conjunto com o orçamento. O watchdog só atua como último recurso. Manter controle de monitoring, settle, término pendente e falha de leitura. choose:570 usa exclusivamente guest_abi::PAGE_SIZE no min_adj, sem confundir bytes livres ou file_backed com páginas. No nível médio há outra consulta ao subconjunto recuperável. Os processos e o consumo podem mudar e o recorte por prioridade difere. Não fundir essas leituras. announce e notify mantêm ordem, lazy e percurso inverso diante de remoção.
* R243-LMS1 test_distribution localiza as responsabilidades e a única consulta à ABI. R243-LMS2 test_pages diferencia a seleção com a página real de 16 KiB e um hospedeiro simulado de 4 KiB. R243-LMS3 test_claims separa pedido inválido, admissão, atualização, conflito e nova admissão. Fixtures em tests.reconstrucao.lmkd_split.LmkdSplit com registros sintéticos. Nenhum sinal, pressão real, boot ou processo Android. Primeiro Red de arquitetura e caracterização do original. Depois, repetir sob a divisão e adaptar só a montagem de LMK1–3 e LMK9–10. Reversão conjunta da fachada, três filhos e caminhos das montagens com coordenação do R243-ABI. Não mudar Settings nem protocolo Android.

## Verificação

Pilotos isolados em macOS 27.0, Python 3.11.6 e rustc 1.100.1, Rust 2024. O espaço excedeu 3 GiB e a memória livre mínima observada antes de cada piloto foi 29%. Um método por invocação, com montagem em diretório privado.

```sh
~/.local/share/aether-context-tools/bin/evidence-run /bin/sh -c 'umask "$1"; shift; exec "$@"' sh "$(umask)" nice -n 15 python3 -B -m unittest tests.reconstrucao.lmkd_split.LmkdSplit.test_distribution
```

Recibos run-20261229. Apenas o Red arquitetural teve status 1.

| Método | Original | Green | Refactor |
|---|---|---|---|
| test_distribution | 031754.pvU83JD6 | 031829.1rAJfz0q | 031857.rNatgCc7 |
| test_pages | 031754.n08PBd1d | 031830.nSBVRkFU | 031857.gQV4bp4a |
| test_claims | 031755.toCv69n5 | 031832.Tr9CAkZB | 031859.eGQ6dbst |

A origem não declarava supervision. Os dois controles funcionais caracterizaram a versão anterior com as implementações reais de registro, política, parse de prioridades e métodos selecionados, usando identidades e autoridade sintéticas. Após Green removi o caminho provisório de montagem do monólito, conferi o nome da função genérica sem acoplar a prova à forma do parâmetro e mantive a atribuição AOSP nos destinos.

* Com 16 KiB livres, limiares (2,700) e (9,900), o controle de 4 KiB resulta em 900 e o fluxo real com página convidada de 16 KiB em 700. Para um registro de prioridade 800, o piloto recusou quando file_backed dominou, recusou pegada 42 abaixo do mínimo 43, aceitou o mínimo exato 42 e registrou um único encerramento sintético.
* Pedido inválido não consulta o domínio. Um recusado e um admitido fazem duas consultas. Alteração autorizada, conflito de dono e transferência após release_claims não consultam de novo. Identidade antiga morta pede uma terceira admissão. O dublê conferiu try_lock a cada chamada e nenhum encerramento.
* Repetições com apenas mudanças na montagem das fontes. LMK1–3 em lmkd_poll.LmkdPoll, métodos test_ready_cost, test_poll_allocations e test_rotation, passaram em 031859.pCypo08q, 031859.QlcUu958 e 031900.yrwPf5PE. LMK9–10 em lmkd_state.LmkdState, métodos test_subscriptions e test_initial, passaram em 031901.vhER5Y2O e 031901.ttVX1cTL.

Comparação direta com a origem do índice Git por método desde o final do nome até a chave de fechamento. Todos os 29 trechos conferem, cinco em mod, seis em supervision, seis em clients e doze em pressure. A visibilidade adicional é restrita a pub(super) onde irmãos colaboram. Os arquivos deadline, policy, protocol, registry, settings e watchdog permaneceram idênticos ao índice, com testes nos mesmos caminhos. A única consulta a PAGE_SIZE está em pressure::choose. R243-ABI e compilação integrada pertencem ao coordenador. Nenhum resultado desses controles se infere dos pilotos.

Context Mode para pesquisa por origem, processamento dos recortes, conferência dos métodos e diagnóstico do Red. daily/RTK para estado e revisão Git. Conferência direta para extração precisa e controle das montagens. Sincronização e auditoria sob coordenação do lote. Não houve medição de pressão real, ganho de desempenho ou validação diferencial.
