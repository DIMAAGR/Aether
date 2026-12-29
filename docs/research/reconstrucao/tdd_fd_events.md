# AET-241 — espera de descritores e reversão dos sinais

Plano após a [revisão das fronteiras](revisao_fd_events.md). Não editar poll, assinaturas de clientes, trace, revogação, testes RDY ou extras de espera. Os [pilotos](../../../tests/reconstrucao/fd_events.py) separam a espera nativa do contrato de erro injetado.

| ID | Seletor após python3 -B -m unittest |
|---|---|
| R241-KQ1 | tests.reconstrucao.fd_events.FdEvents.test_wait_capacity |
| R241-SIG1 | tests.reconstrucao.fd_events.FdEvents.test_signal_rollback |

KQ1 usa rights_cost.probe em projeto privado offline com a versão travada de libc. Contar alocações frescas e crescimento na espera em fila Darwin real vazia e com dados. Para 1, 2, 5, 16, 17 e 1024 posições verificar teto, tokens, prontidão, hangup e associação após remoção. Garantir que uma revogação simultânea continue visível, inclusive se o consumidor examinar todos os eventos fora da ordem de registro. Verificar capacidade zero sem espera e capacidade irrepresentável antes de alocar. Trocar apenas a área temporária de até dezesseis registros por pilha, mantendo a espera única e a tradução do prefixo inicializado. O vetor de resultados continua de propriedade do chamador.

SIG1 usa selecao.pilot com Signals extraído, substituindo as chamadas de registro por dublês. Não instalar sinais, chamar raise ou iniciar sessão no host. Injetar falha de kevent e retorno SIG_ERR em cada posição, alterar errno durante restauração, verificar prefixo aplicado, manutenção do dono concorrente e nova aquisição posterior. A proposta é manter uma guarda desde a aquisição, anotar somente trocas confirmadas e deixar o mesmo Drop restaurar as disposições já adquiridas. Em session_control.rs 144–175, queue é OwnedFd local até Signals::take concluir e a construção de Self receber o descritor. Retorno antecipado por erro deixa a fila para o Drop local, incluindo inscrições parcialmente instaladas. Não adicionar segundo fechamento ao dono de sinais. O canal de controle visível por nome e o caso de fila cheia são riscos separados.

As provas não medem tempo, não alteram a regra de revogação, a ordem das respostas nem o contrato do guest. Reversão por método para KQ1 e conjunta da representação, instalação e descarte para SIG1.

## Execução focal em 78652be7

Os dois arquivos do produto na revisão executada eram idênticos aos do levantamento. macOS 27.0 arm64, Python 3.11.6, rustc e Cargo 1.100.1. Com SELETOR da tabela, invocar um caso por vez.

```sh
~/.local/share/aether-context-tools/bin/evidence-run /bin/sh -c 'umask "$1"; shift; exec "$@"' sh "$(umask)" env CARGO_BUILD_JOBS=1 CARGO_NET_OFFLINE=true nice -n 12 python3 -B -m unittest "$SELETOR"
```

| ID | Red, saída 1 | Green, saída 0 | Refactor, saída 0 |
|---|---|---|---|
| R241-KQ1 | run-20261228-231542.mrnFRG4F | run-20261228-231701.LNSqKlmX | run-20261228-231712.Uc8M4Fot |
| R241-SIG1 | run-20261228-231655.wdb1ElPe | run-20261228-231703.xhNfxza5 | run-20261228-231715.rbz2FLAt |

Os dois Reds ocorreram nas asserções previstas. Cada ciclo positivo executou exatamente um caso por invocação, sem falha fatal. Após o Red de KQ1, a campanha pausou as compilações por pressão de disco. Após liberação da janela foram observados 5,2 GiB livres antes de SIG1 e antes e depois de Refactor. Não houve limpeza local pelo piloto fora do diretório temporário dele.

### KQ1

Em ReadQueue::wait L382, as capacidades 1, 2, 5 e 16 passaram de uma alocação fresca para zero na espera vazia e de duas para uma com um evento pronto. As capacidades 17 e 1024 continuaram em uma e duas. Não houve crescimento de buffer nos cenários medidos. Com dados e revogação simultâneos, a capacidade um entregou um evento e a capacidade dois permitiu observar os dois tokens com hangup na ponta encerrada. A substituição de token e a remoção da observação anterior foram verificadas. A capacidade zero continua entregue ao kevent, observada com timeout zero e retorno vazio. O código confere representação i32 antes de preparar armazenamento e valida o prefixo em relação à capacidade antes de assumir inicialização. usize::MAX deu InvalidInput sem alocação gigante. O piloto não injetou um tamanho de retorno inválido no kernel nem testou a disponibilidade de memória para todas as capacidades representáveis. No guest, epoll.rs 291 limita a 1024.

### SIG1

Antes da alteração as três falhas de registro deixaram TAKEN ocupado. Na segunda e na terceira posições sobraram disposições modificadas. Nos três retornos SIG_ERR a criação foi considerada bem-sucedida e houve tentativa de restaurar o sentinela inválido. Após a alteração de Signals::take L59 e Drop L105, cada posição confirmou a reversão somente das alterações concluídas e preservou o errno inicial 5 ou 13 mesmo quando o dublê escreveu 22 na restauração. Uma segunda aquisição não assumiu a posse durante o uso, e duas aquisições completas sucessivas restauraram os três valores de origem. A guarda mantém três opções privadas. Restauração no Drop continua de melhor esforço. Nenhum sinal real foi instalado ou enviado. A prova não simula uma falha do próprio sistema ao restaurar nem valida o escalonamento de sinais do kernel.

A refatoração documentou o motivo da pilha limitada e a divisão de posse entre sinais e fila. O bloco congelado de session_control.rs manteve SHA-256 dc19754c31c52b15ceb6d01a6fb9f8175bd91273ca9d76cf1507c018c5069592. Os consumidores de RDY, o marcador de revogação e os chamadores Linux permaneceram intactos. Sem build do produto, execução de RDY ou bateria legada.
