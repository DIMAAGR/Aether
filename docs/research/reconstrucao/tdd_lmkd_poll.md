# AET-249 · Iteração de espera de lmkd

Base `f843702d`. Plano anterior ao Red sobre `src/subsystems/android/lmkd/mod.rs`. O dono de fd_events::poll permanece em platforms. Não trocar o mecanismo de espera, alterar prioridades, consultar processos reais ou executar o encerramento de processos durante esta prova.

## Plano

- R249-LMK1. Instrumentar pending por posição de saída e contar alocações no despacho posterior ao retorno de poll. Remover a coleção transitória de índices de clientes que saíram, mantendo a ordem inversa. Particionar o resultado das mortes em processos registrados e processo em término. Avaliar cada fatia independentemente, sem sondar antes a união.
- R249-LMK2. Medir alocações entre esperas sucessivas com população estável. Reutilizar somente o armazenamento local dos vetores proprietários se houver diferença. Os empréstimos de Interest não podem sobreviver à iteração. O vetor de saída e a montagem nativa de poll permanecem separados da medição.
- R249-LMK3. Simular mudança do registro enquanto poll está em andamento e uma interrupção. Conferir posse dos Arcs durante a espera, soltura antes do próximo registro, retomada sem despacho na interrupção, ordem de clientes e identidade após remoções, reavaliação de processo em término e erros da espera. A autoridade do registro permanece no mutex. Em qualquer mudança de ordem ou posse, reverter o corte correspondente e preservar o piloto.

## Decisão e posse

Somente `Service::run` (216) mudou. Os vetores locais de Arc para as conexões e os descritores de término conservam capacidade entre passagens. No início de cada passagem clear solta primeiro as referências do registro e do processo em término e depois as dos clientes, antes de reconstruir a lista, inclusive após Interrupted. Em retorno definitivo os vetores caem por escopo. Não há espera, acesso ao registro ou callback entre uma interrupção e a limpeza. A capacidade máxima já alocada pode permanecer até o fim do serviço mesmo depois de o registro diminuir. Isso não retém nenhum descritor da passagem anterior.

A clonagem de Arc é necessária. O watchdog pode intervir no registro após a captura. O mutex protege apenas a coleta das referências e fica livre em poll. Os interesses são empréstimos sobre o listener, fonte, streams e deaths dessa passagem. O número de clientes é limitado a três, mas a contagem de processos do registro é dinâmica. Manter o vetor de Interest com duração local e a operação fd_events::poll de tamanho variável. Não inventar limite de processos nem reter BorrowedFd entre iterações.

A saída de poll continua dividida em dois descritores fixos, clientes na ordem da fotografia e processos. O laço reverso percorre a fatia pronta imutável, chama drop_client na mesma ordem de índices decrescentes e dispensa a lista left. O predicado gone só lê os bits de prontidão. A direção da inspeção muda sem mudar efeitos. A posição original de um índice menor continua válida depois da remoção de um maior. A fatia de processos é dividida no número coletado antes de acrescentar o processo em término. Sondar independentemente as duas fatias permite tratar ambos no mesmo ciclo. A busca por Arc::ptr_eq antes do comando continua necessária porque drop_client, command e reply podem remover clientes e deslocar índices. A fila de comandos preserva a ordem crescente das conexões da fotografia. A filtragem read e !gone impede comando em conexão já sinalizada como encerrada.

## Revisão nominal das demais chamadas, todas mantidas

| Símbolos e linhas da base | Dependências e justificativa |
| --- | --- |
| `Admitted::usage`, `kill`, `is_alive` 71–81 | Delegam à identidade do processo. A observação de vida da instância não se infere pelo PID nem pelo último poll. |
| `Shared::level`, `pressure`, `bite` 93–111 | Nível roteirizado ou pressão do host sob demanda. Somar footprint no universo de MIN_ADJ antes da avaliação do orçamento. O watchdog decide com a pressão vigente quando consegue o mutex. |
| `serve` 141–187, `Source::as_fd` 195 | Adquirir Domain e listener da sessão, áreas de propriedades opcionais, script ou monitor. O watchdog usa try_lock. Selecionar carga inicial e monitoramento conforme boot, anunciar suporte antes da espera. Cada as_fd empresta o recurso real da variante. |
| `gone`, `pending`, `Service::shared` 203–214 | Encerramento, erro ou invalidez bastam para gone. pending também inclui leitura. Recuperação do mutex envenenado preservada. |
| `follow`, `next_look` 312–334 | Script aceita somente três níveis e zera o intervalo de acomodação anterior. deadline::next descarta consulta se o registro está vazio ou o prazo já domina a decisão. Não transportar uma amostra de agendamento para a escolha de vítima. |
| `accept`, `drop_client`, `forget_the_dead` 336–383 | Ler PID e descritor marcado na ordem. Aceitar nova conexão depois de processar saídas. No limite derrubar conexões conforme regra atual. O registro perde reivindicações, não todos os processos do cliente. Quando qualquer processo sinaliza, retain revalida os marcadores do registro atual sob mutex. Reduzir essa etapa à posição sinalizada confundiria fotografia e registro atual. |
| `command`, `reply` 385–458 | Um pacote por conexão pronta. WouldBlock preserva pacote incompleto, EOF e falha de envio podem retirar a conexão, comando inválido não concede posse. Atualização de propriedades, consultas e sinalização de boot têm respostas próprias. |
| `prioritize` 460–488 | Validar prioridade. Registry::update confirma a vida e o dono atuais. Só pedir admissão à autoridade fora do lock quando necessário. O registro da nova instância recebe um Arc do descritor de fim. |
| `set_targets`, `property`, `booted`, `load_settings`, `set_property` 490–536 | Não aplicar alvos vazios ou precoces. A montagem da lista de pares de texto com join é possível recorte separado, condicionado ao limite de 91 bytes. Leitura de propriedade depende de autorização sobre o contexto atual do nome. O boot pode mudar e as configurações têm recarga explícita. |
| `relieve`, `choose` 538–579 | Conferir monitoramento, acomodação e prazo da vítima anterior. Nova leitura de memória após os limites. A soma em pressure inclui o registro inteiro elegível a MIN_ADJ. Em pressão média a segunda soma usa min_adj calculado, possivelmente um subconjunto. Reuso de amostra exigiria prova de estabilidade e política própria. |
| `announce`, `notify` 581–612 | Reportar estatísticas somente se habilitadas e evento de término aos inscritos. Percorrer clientes em ordem reversa porque reply pode remover a conexão. |

## Evidências focais

Ambiente da série de 28/12/2026 em macOS 27.0 arm64, rustc 1.100.1 edição 2024 e Python 3.11.6. Prefixo local dos registros `run-20261228-`. O piloto extrai gone, pending, shared e o laço de run. Usa FDs privados e simula poll, comandos, marcador de ocupação do watchdog e fronteiras do registro. A mudança durante a espera é determinística, com try_lock e retirada no simulador. Nenhuma decisão real de encerramento de processo é executada.

| ID e método de LmkdPoll | Antes | Green | Refactor |
| --- | --- | --- | --- |
| R249-LMK1 · test_ready_cost | 201153.FTxYkZsh | 201208.cbIxxgH1 | 201220.KcNiSG7h |
| R249-LMK2 · test_poll_allocations | 201156.bvkbLvrn | 201210.3kdhB7lc | 201221.nhO0xOQ5 |
| R249-LMK3 · test_rotation | 201156.TQzUVLlf | 201210.d7LSMz76 | 201222.Tr1EYo26 |

- LMK1 em Red, saída 1. Três clientes, dois encerramentos, três registros com o último pronto e um processo em término também pronto. pending nas posições de término caiu de 7 para 4 visitas. As alocações novas entre retorno do poll sintético e entrada em accept passaram de 1 para 0. Ordem observada preservada, saídas 3 e 1, reavaliação do registro, comando do cliente 2 e atendimento ao listener.
- LMK2 em Red, saída 1. Quatro intervalos após a primeira espera com o mesmo número de descritores. As alocações novas entre esperas passaram de [3, 3, 3, 3] para [1, 1, 1, 1]. A medição não conta realloc, realocações por expansão posterior, construção interna do poll nativo nem custos reais dos comandos e da política. O interesse emprestado continua alocado por iteração.
- LMK3 é controle de preservação com saída 0 nas três etapas. O registro pode ser travado durante poll. Após perder a referência do registro, o descritor ainda tinha uma referência durante a espera e zero antes de processes na tentativa posterior a Interrupted. Testou também remoção intermediária, avanço para o próximo stream por identidade após retirada pelo comando, término sinalizado sozinho, processo registrado sinalizado sozinho, ausência de referências residuais dos clientes e propagação final de BrokenPipe. Só as duas esperas bem-sucedidas iniciaram trabalho do watchdog.

Green introduziu clear e extend e usou índices reversos e duas fatias. Refactor trocou o acesso por índice por enumerate().rev(), nomeou as duas fatias de split_at e documentou a posse dos descritores. Todos os Green e Refactor saíram com 0.

Reprodução de um único piloto por vez, substituindo o método pelo seletor da tabela.

```sh
~/.local/share/aether-context-tools/bin/evidence-run /bin/sh -c 'umask "$1"; shift; exec "$@"' sh "$(umask)" python3 -B -m unittest -v tests.reconstrucao.lmkd_poll.LmkdPoll.test_ready_cost
```

Não foram executados Cargo, diferencial, legado, telemetria integrada ou ensaio de pressão real. O resultado não quantifica latência, uso máximo de memória ou escalonamento concorrente no Darwin. Não houve mudança de contrato Android ou opção para Settings.
