# AET-165 · Observação de power.health.notifications

Base `e0801c84`. O gate abrange a assinatura de notificações de energia do processo Health. A contagem de consumidores é a de handles Binder distintos retidos em `Health.callbacks`. O recurso medido é a assinatura de `Health.changes`, que possui um descritor de leitura de libnotify. O último valor em `known` também deve desaparecer ao soltar o último consumidor. O domínio Binder, o transporte, a capacidade do vetor e a memória do processo não compõem esse contador.

## Fronteira

- `serve` mantém o caminho de `HostService::run` com `Health` diretamente. O registro no domínio, principal, nome e estabilidade são os mesmos em `serve_observed`. Somente este último cria o observador, com uma publicação inicial antes de entrar no laço.
- O serviço atende em série. Só `answer` e `died` podem alterar a posse. Uma aquisição começa com um registro pendente antes de ler a fonte, para não perder mudanças. Só após `Peers::watch` o handle é retido e o registro se torna definitivo. A observação depois da chamada vê o resultado do dono. Ler um snapshot não lê energia, consome avisos ou adquire referência.
- `event_source` continua delegado a `Health`. Pode drenar o descritor e enviar uma nova leitura. Não modifica a posse. `answer_with_file` e `oneway` usam o padrão de `Service` que encaminha a `answer`. Health não especializa `drawing`, `reply_flags`, `released`, `active`, `retry_pending` ou `idle`. Se passar a especializar algum deles, a delegação precisa ser revista.
- `Health::trim` toma a decisão no dono, após examinar os callbacks atuais. Recusa com consumidor vivo, mesmo quando o último snapshot externo está atrasado. A saída do último consumidor cancela a assinatura e limpa `known` antes de devolver o handle. Um trim posterior é idempotente. A CLI não ganhou um comando de trim.
- A geração avança somente em 0 → 1. Duplicata, erro, nova amostra, remoção parcial e morte repetida não criam uma geração. A entrega inicial de bateria a um registro duplicado continua obrigatória. Nenhum destrutor ou sinal publica uma transição terminal presumida.

## Prova local

macOS 27.0 26A428 arm64, rustc 1.100.1. Módulo `subsystems::android::health::reconstrucao_health`. A fixture fornece `Peers`, a leitura de bateria e o pacote de entrada. Executa a resposta, a leitura do handle, o tratamento de morte e o registro de energia reais. Duplicar o descritor emprestado com `try_clone_to_owned` e descartar a cópia prova que está aberto. Comparamos o número somente durante a mesma posse. Após a saída verificamos ausência de callback, cache, assinatura e evento. Não consultamos o antigo número depois de fechado, pois pode pertencer a outro usuário. Não medimos descritores globais, duração ou memória do processo. A prova não executa uma sessão Binder completa.

## Custos e transições

O caminho sem observador não instala função vazia, não mantém geração ou histórico e não faz uma consulta condicional por chamada para decidir se observa. O wrapper usa uma única cópia da última observação e um sink síncrono. O custo de escrita do sink depende do consumidor. Não é uma medição de latência. A variante observada inspeciona o comprimento da lista e a presença do registro sem percorrer consumidores. Após o Refactor faz isso na abertura, no retorno de registro ou cancelamento e após morte. Outras consultas e atualizações de bateria passam direto. A inspeção usa apenas a observação copiada. O registro de energia continua pertencendo ao serviço.

A prova de morte compartilhada com o Core produz a sequência abaixo. A morte repetida do primeiro consumidor não emite uma nova amostra.

| Transição | Consumidores | Geração | Assinaturas |
|---|---:|---:|---:|
| Antes da demanda | 0 | 0 | 0 |
| Primeiro registro | 1 | 1 | 1 |
| Segundo registro | 2 | 1 | 1 |
| Primeira morte | 1 | 1 | 1 |
| Última morte | 0 | 1 | 0 |
| Novo registro | 1 | 2 | 1 |
| Cancelamento | 0 | 2 | 0 |

O teste de falha injeta a recusa de `Peers::watch` com a notificação pendente e com outro registro já ativo. Também injeta erro de leitura após armar a fonte. Não simula falha interna de `notify_register_file_descriptor`. O teste de abandono do wrapper ainda ativo cobra que o sink não receba uma liberação fictícia. Não envia SIGTERM.

A comparação por conteúdo contra a base confirmou o mesmo corpo de `struct Health` e o mesmo módulo legado de testes. Não executamos uma sessão integrada ou testes antigos nestas provas.

## Evidências de execução

IDs relativos a `run-20261228-`, com stdout, stderr e status originais. Duas compilações iniciais de HEALTH1 falharam antes das asserções. Em `184224.AanfAfJc` o offset do objeto Binder na fixture era um temporário curto demais (E0716), corrigido com `Option::as_slice`. Em `184306.lLNEYZnK` faltava temporariamente o módulo `reconstrucao_trace` do trabalho paralelo (E0583). Essas tentativas não são Red comportamental.

No Red o invólucro delegava ao serviço, sem emitir e com observação fixa, e o trim recusava até o serviço ocioso. O caso 2 flagrou o estado fixo mesmo com descritor válido, o 5 a recusa indevida e os demais a ausência de publicações. Green publicou o estado confirmado e transferiu a decisão de trim à lista viva. No Refactor, a fixture passou a usar o mesmo construtor de Health da produção, o cálculo da amostra foi unificado e as duas operações Binder relevantes ganharam constantes compartilhadas com o despacho.

| ID | Nome exato no módulo | Red (101) | Green (0) | Refactor (0) |
|---|---|---|---|---|
| R165-HEALTH1 | `dormant_read` | 184340.Le1bPIZ3 | 184612.vEMOG7u2 | 184915.ehNWTLrn |
| R165-HEALTH2 | `first_consumer` | 184604.GW1F7O9V | 184655.8OmpNgpX | 184948.8gni1F3n |
| R165-HEALTH3 | `duplicate_consumer` | 184608.AJyP8oO1 | 184656.QWqFS2Kb | 184948.jwOwYasc |
| R165-HEALTH4 | `failed_watch` | 184609.YPlgLbXp | 184656.LpKyOPwa | 184948.IGRmtxzV |
| R165-HEALTH5 | `refuse_live_trim` | 184609.hHSGhniW | 184656.nGhKA7m2 | 184948.1SVLe4GC |
| R165-HEALTH6 | `death_and_reactivation` | 184609.0dfFSuxw | 184656.LemQ2su4 | 184949.tsJt8ZcT |
| R165-HEALTH7 | `last_release` | 184609.w3E6xzAs | 184657.bQamZQHV | 184949.yXSCeZSi |

Cada execução final selecionou 1 teste, 0 falhas e 1538 filtrados, com `keystore,telemetry`. A árvore passou por `19d73da1` antes do Refactor, sem mudança nos campos de Health ou nos testes anteriores.

Para reproduzir uma prova individual, escolha o identificador correspondente na tabela.

```sh
~/.local/share/aether-context-tools/bin/evidence-run /bin/sh -c 'umask "$1"; shift; exec "$@"' sh "$(umask)" python3 -B tools/architecture/focused.py R165-HEALTH1
```

## Apêndice · revisão por chamada em `19d73da1`

Leitura da árvore com as mudanças locais de AET-165, incluindo arquivos ainda sem commit. `changed` significa introduzido ou editado na primeira implementação do Health observado, mesmo quando a alteração é apenas o nome de uma constante. `kept` registra a decisão de conservar o método. As linhas são as do código revisto, pois o inventário anterior ainda apontava para métodos deslocados. A revisão deste apêndice não executou testes nem alterou o produto.

### Serviço em `src/subsystems/android/health/mod.rs`

| Método e linha | Revisão | Chamadas, necessidade e risco |
|---|---|---|
| `HostService::watch` via `Peers` 61 | kept | Converte o handle no cookie. O transporte faz RETAIN, pede aviso de morte e desfaz a retenção se falhar. Repetir para o mesmo handle seria incorreto. |
| `Peers::forget` 65 | kept | `HostService::forget` confirma morte quando aplicável, cancela interesse no handle e libera a referência. Os dois avisos usam argumentos diferentes. Falha de transporte após a limpeza local deve ser contada separadamente. |
| `Peers::changed` 69 | kept | Uma notificação Binder de mão única por destinatário, com código do callback. Otimizar a montagem do parcel não autoriza suprimir destinos. |
| `serve` 85 | changed | Registro comum seguido de `run` sobre Health, sem invólucro, sink ou amostras. |
| `register` 90 | changed | Uma conexão remota e um registro VINTF por worker. Não depende de assinante de energia. |
| `observe` 100 | kept | Cliente de consultas Binder, distinto do observador de posse. Cada código passa por `call_by_name`, que consulta o Service Manager, mantém a referência enquanto usa o buffer e o libera. Reutilizar a referência entre chamadas exigiria preservar visibilidade e morte. |
| `Health::answer` 113 | kept | Ping e identificação não usam `dispatch`. A resposta bem-sucedida acrescenta o status e copia os bytes do Writer de resultado. Medir essa cópia antes de tentar escrever diretamente após o status. Erros não podem deixar corpo parcial no parcel. |
| `Health::died` 136 | kept | Uma busca linear pelo cookie, depois remoção pelo índice. Morte repetida não chama `forget` duas vezes. |
| `Health::event_source` 146 | kept | Sem assinatura retorna None. Com assinatura tenta consumir um aviso, repete em interrupção e deixa WouldBlock seguir para a espera. A consulta final a `changes` ocorre depois da chamada mutável a `refresh`. Os guardas podem avaliar `kind()` duas vezes, sem repetir a leitura do SO. |
| `Health::new` 169 | changed | Constrói estado vazio e guarda o ponteiro de leitura. Não executa IOKit. |
| `Health::trim` 181 | changed | Consulta a lista viva, preserva o recurso se ocupada e solta assinatura e última leitura se vazia. |
| `Health::refresh` 191 | kept | Só lê com consumidor. Compara uma amostra com `known` antes da publicação. Erro da fonte não deve virar bateria vazia. |
| `Health::dispatch` 201 | changed | Compartilha os códigos de registro e cancelamento com o observador. As seis chamadas textuais a `source` pertencem a casos exclusivos (1, 3, 5, 7, 9 e 12), no máximo uma por despacho. As duas leituras de handle também são mutuamente exclusivas. |
| `Health::source` 279 | kept | Uma leitura indireta via `self.read`, com tradução de falha em exceção do serviço. `known` descreve a última publicação, não necessariamente o estado atual. |
| `Health::publish` 286 | kept | Itera os consumidores e atualiza o valor conhecido após o envio. No update explícito, eliminar leitura ou envio por igualdade alteraria o resultado observável. |
| `Health::tell` 293 | kept | Reescreve cabeçalho e HealthInfo para cada destino. Candidato a preparar os bytes uma vez por publicação e replicar para os demais, preservando propriedade de Vec, ordem, falha por destino e caminho de um só consumidor. |
| `Health::release` 303 | changed | Uma remoção por troca, trim depois de remover e `forget` com o motivo correto. Há log de falha de `forget`, não garantia de liberação Binder remota. |

### Observação em `inspection.rs`

| Método e linha | Revisão | Custo e contrato |
|---|---|---|
| `Observation::sample` 13 | changed | Consulta tamanho e presença da assinatura. Não infere a existência do recurso pela contagem. |
| `serve_observed` 24 | changed | Registra uma vez e entra no mesmo laço, agora com observação. |
| `Observed::new` 39 | changed | Amostra inicial antes de receber comandos, geração zero sobre Health recém-criado. |
| `Observed::snapshot` 49 | changed | Cópia de três escalares, sem consultar o host. |
| `Observed::update` 53 | changed | Uma amostra e comparação com a anterior. Sem mudança, nenhuma chamada ao sink. Sem fila de histórico no subsistema. |
| `Observed::answer` 68 | changed | Delega antes de observar. Só os dois códigos que mudam callbacks pedem amostra. Conferir aqui se a ABI ganhar outro caminho de posse. |
| `Observed::died` 78 | changed | Delega e compara inclusive quando o cookie já saiu, evitando uma segunda busca por handle. |
| `Observed::event_source` 83 | changed | Uma delegação. Consumir aqui e outra vez para inspecionar drenaria uma notificação indevidamente. |

### Parcelables em `info.rs`

| Método e linha | Revisão | Decisão |
|---|---|---|
| `status` 16 | kept | Prioridade da bateria ausente, carga ativa, uso sem alimentação externa, carga completa e inatividade. Reutilizado em chamadas distintas. |
| `write_battery_data` 28 | kept | Os três i64 zerados têm posições diferentes. Serial nulo e estado de peça sem suporte também têm campos próprios. Não expor o serial do host. |
| `write_info` 39 | kept | Os zeros repetidos têm posições e significados próprios. A marca de presença, o tamanho e a escrita posterior desse tamanho em `wire::Writer::parcelable` 319–326 são necessários ao leitor. Conversões de corrente e tensão usam grandezas distintas. O clone de Battery copia escalares e Options, sem vetor interno. Verificar o código gerado antes de propor empréstimo em vez de cópia. |

Questão de compatibilidade separada da otimização. O código 14 devolve `CHARGING_POLICY_DEFAULT` igual a 1, enquanto `write_info` grava 0 no campo de política. Conferir a semântica no AIDL congelado e no serviço de referência antes de alterar qualquer um. A referência corrente não substitui Android 15 r1. Não houve verificação diferencial neste recorte.


### Chamadas em `src/platforms/macos`

| Método e linha | Revisão | Trabalho efetivo |
|---|---|---|
| `power_source::PowerSource::read` 54 | kept | Pede correspondência a IOKit, procura a entrada, materializa propriedades e solta a entrada antes de tratar o resultado. Os dois ponteiros nulos inicializam a saída e selecionam o alocador padrão em posições independentes. |
| `PowerSource::mains` 80 | kept | Sem entrada, retorna alimentação externa sem percorrer dicionário. |
| `PowerSource::from_properties` 87 | kept | No ramo completo há até 13 consultas de chaves, contando o subdicionário do adaptador. Cada `Dictionary::get` em `core_foundation.rs` cria um Text de chave, lê o valor e verifica tipo. `zip` avalia MaxCapacity mesmo sem CurrentCapacity. TimeRemaining é consultado antes do filtro de carga. Adiar essas duas consultas quando sabidamente inúteis é uma hipótese focal. Não reter o dicionário entre amostras. |
| `percent` 127 | kept | Conversão alargada, divisão verificada, conversão e limite. Preservar ausência para denominador zero. |
| `watch_power` 134 | kept | Solicita uma assinatura do nome fixo, sem reaproveitamento de descritor externo. `live_mode` e o processo pmset não participam desse caminho. |
| `fd_events::set_nonblocking` 73 | kept | Lê flags e grava o modo sem perder outras flags. A oportunidade de omitir a gravação quando já ajustado exigiria decidir se um erro dessa gravação continuaria observável. |
| `read_pipe` 94 | kept | Uma leitura, distinguindo erro de quantidade de bytes. |
| `Notification::as_fd` 460 | kept | Empréstimo vinculado à assinatura. Não duplica o recurso. |
| `Notification::drop` 467 | kept | Executa `notify_cancel` uma vez e não captura o retorno. A prova atual mostra descarte local, não o status da biblioteca. |
| `Notification::subscribe` 482 | kept | Chama registro com flags zero. Adota o token antes de configurar o modo não bloqueante, garantindo Drop inclusive em erro de configuração. |
| `Notification::consume` 499 | kept | Exige quatro bytes. A leitura decide se é preciso atualizar o estado, não quantas alterações físicas houve. |

### Proposta de medição AET-165, ainda sem execução

1. Comparar `HostService::run` sobre Health direto, Observed com coletor em memória e Observed com o sink real do worker. Fixar revisão, perfil, máquina, principal, versão do SO e número de consumidores. Alternar a ordem das variantes e separar primeira inicialização de libnotify, registro Binder e custo por transação. Não imprimir ou sincronizar arquivos dentro do trecho cronometrado da variante em memória.
2. Reproduzir uma sequência fixa de chamadas reais com leituras controladas e repetir com IOKit, separando os resultados. Incluir consulta 12 dormente, registro A, duplicata A, registro B, consulta 12 ativa, saída A, morte B, reativação C e cancelamento C. Sem eventos espontâneos ou falhas, a previsão por leitura de código é seis leituras da fonte, duas assinaturas, dois cancelamentos, três retenções, três liberações Binder e sete publicações de posse com observador. A duplicata entrega novamente a bateria. Sem observador a expectativa é zero amostras de posse e o mesmo tráfego Binder. Separar avisos espontâneos no experimento real. Comparar respostas byte a byte e a ordem das entregas antes de interpretar tempos.
3. Medir monotonicamente duração da transação e do processamento local, trabalho de CPU, alocações e bytes de parcel. Informar distribuição por operação, incluindo mediana e p95, amostras e dispersão entre repetições. Contar separadamente tentativas de registro, erros, leituras de notificação, WouldBlock, atualizações da fonte, serializações, entregas e publicações ao sink. Não inferir registro físico apenas por geração. Executar os contadores intrusivos em série separada das amostras de tempo.
4. Para priorizar otimizações, variar número de destinatários e comparar custo de `write_info` por handle com o custo de copiar um parcel já preparado. Medir a abertura de propriedades CF com e sem bateria, sem estimativa e sem alimentação externa. Preferir adiar consulta inútil a adicionar cache compartilhado. Não tratar essas hipóteses como ganhos medidos.

### Cancelamento físico sem confundir um FD reaproveitado

Plano de teste futuro isolado no dono de plataforma. A documentação de Apple Libnotify, `notify.h` 239–248, vincula o fechamento ao cancelamento de todos os tokens associados. A implementação de referência em `notify_client.c` 1500–1517 reduz a contagem e fecha as pontas no último uso. Em XNU, `bsd/man/man2/kqueue.2` 319–328 e 753–761 descreve remoção no fechamento, recibos e erros. São fontes públicas da Apple em `apple-oss-distributions`, branch main, não uma execução no host instalado.

1. Em processo de teste isolado, criar kqueue privado antes da aquisição. Instalar uma testemunha EVFILT_READ para o FD emprestado ainda vivo com EV_ADD, EV_DISABLE e EV_RECEIPT. Conferir recibo individual bem-sucedido, fila válida e filtro correto. Sem EV_ONESHOT, sem manter duplicata do FD e sem drenar o pipe. Restringir todo acesso a essa fila ao teste.
2. Enquanto outro consumidor está ativo, modificar o registro existente sem EV_ADD e exigir sucesso. Um controle negativo com o dono mantido vivo deve detectar registro presente. Fazer aquisição e cancelamento adicionais em outra instância para conferir independência.
3. Registrar o retorno real de `notify_cancel` em instrumentação exclusiva de teste, inclusive nos caminhos de rollback. Depois da saída final, usar EV_DELETE com EV_RECEIPT na fila privada e o identificador numérico antigo, sem criar BorrowedFd inválido, fechar ou consultar o novo ocupante. Sucesso na remoção denuncia registro ainda existente. Exigir recibo correlacionado de ausência (ENOENT ou EBADF do identificador), nunca aceitar erro global de fila ou recibo faltante. Uma segunda testemunha viva na fila valida a própria fila. Se o cancelamento for assíncrono, estabelecer prazo e protocolo de consulta não destrutiva antes da decisão final.
4. Exercitar o reúso abrindo recursos próprios no processo isolado até obter o mesmo número, sem forçar fechamento por dup2. A nova abertura não deve ter registro na fila privada. Exigir sua integridade depois do teste. Se não conseguir reutilizar o número dentro do limite, registrar esse controle como inconclusivo. Não aceitar contagem de `/dev/fd`, ausência de eventos ou erro de uma leitura posterior como substituto.
5. Repetir nos cenários de duas saídas explícitas, última morte e falha após a aquisição pendente. Instrumentar a aquisição antes da falha, pois a notificação não chega a `Health.changes` nesse ramo. Os critérios distinguem retirada local, sucesso de cancelamento por token e desaparecimento do registro original de leitura. A testemunha de leitura não prova por si só o fechamento da ponta privada de escrita, a limpeza de todo o processo ou o comportamento sob SIGTERM.

### R165-HEALTH8 · saldo do processo isolado

`no_residual_descriptors` é uma extensão de validação da implementação anterior. A compilação e a execução são coordenadas pelo responsável do lote. Esta prova não altera o caminho do produto e não corresponde a um novo ciclo Red de implementação.

A API pública interna de `ReadQueue::change` exige `BorrowedFd` vivo. A testemunha kqueue descrita acima exigiria suporte adicional na plataforma após a soltura. Para medir o saldo sem simular esse empréstimo, a prova usa `shared::testing::isolated`. O filho tem somente esse teste, com uma thread de teste. Aquece libnotify com uma assinatura já descartada e compara conjuntos exatos de números abertos no mesmo processo. Enumera os números em `/dev/fd`, termina o iterador e então confirma cada posição com `fcntl(F_GETFD)`. A chamada não recebe posse nem muda flags. EBADF indica posição fechada, EINTR pede nova tentativa e outro erro reprova a coleta. Nenhum descritor de terceiros é fechado, adotado ou duplicado.

O controle positivo exige que o descritor do proprietário exista no conjunto ativo e não exista na referência ociosa. Duplicata, segundo consumidor e primeira saída não devem alterar o conjunto ativo. Após falha de watch, última morte, último cancelamento explícito e destruição com assinatura viva, o conjunto deve voltar exatamente à referência ociosa. O filho evita corrida com outros testes. A biblioteca ou o SO ainda podem fazer trabalho assíncrono. A amostra não é atômica, não identifica os objetos de kernel por número, não prova limpeza anterior ao aquecimento e não captura o retorno de `notify_cancel`. Saldo estável nesse processo é um controle complementar ao estado do proprietário, não uma confirmação independente da identidade do token.

Resultado da execução coordenada em `run-20261228-185537.zw4hnpGP`: saída 0, 1 aprovado, 1539 filtrados. O controle de descritor vivo e os quatro retornos à referência ociosa passaram. Não houve medição de latência nem acesso ao status de cancelamento.

```sh
~/.local/share/aether-context-tools/bin/evidence-run /bin/sh -c 'umask "$1"; shift; exec "$@"' sh "$(umask)" python3 -B tools/architecture/focused.py R165-HEALTH8
```
