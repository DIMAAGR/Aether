# AET-251 · Espera de descritores do convidado

## Plano antes do corte

Base f843702d. [Implementação](../../../src/subsystems/linux/fd_events.rs), [instrumento](../../../tests/reconstrucao/guest_poll.py). Dispatch 72 e 73 chegam a select e poll. Ambos leem sob SPACE, classificam sob FILES, esperam sem esses locks e revalidam as saídas. O arquivo nativo platforms/macos/fd_events.rs recebe uma fatia e devolve Vec de Ready. Manter ambas as assinaturas e todos os consumidores dinâmicos.

- POLL1. Em poll contar as entradas não nulas na escrita de revents, sem varredura final. Conferir filas mistas, repetição, índices, máscaras de inet, preservação de fd e events, escrita parcial e EFAULT. Medir visitas por iteração.
- POLL2. Em wait distinguir quantidade de pedidos e quantidade de interesses nativos. Evitar crescimento do vetor de interesses e nova procura de pronta resposta. Comparar realocações com igual número de linhas sem descritores e com todas nativas. Manter uma resposta por índice e o empréstimo dos handles retidos. Não reservar o máximo para listas vazias ou esparsas.
- POLL3. Não iniciar relógio sem prazo ou com prazo zero. Sem prazo, dispensar a aquisição de SPACE de writeback. Com prazo, manter a escrita inclusive zero, tentativa antes do resultado do host, falha opcional de cópia e ordem em caso de alias. Verificar também pselect6, EINTR e entradas inválidas. Restringir o lock de timeout à própria cópia. Não fundir leituras iniciais e escritas que exigem revalidação após a espera.

Dublês de memória do convidado, tabela, relógio e poll nativo. Executar apenas o piloto do método selecionado em diretório temporário, sem bloquear em descritor real nem medir tempos.


## Decisões por método e fronteira

- Manter `pipe`. Em pipe2 o espaço de saída permanece protegido antes de publicar as duas pontas e durante a cópia. As duas chamadas close em falha desfazem publicações distintas. Flags, limites do processo, do sistema e indisponibilidade mantêm erros próprios.
- Manter `read_pipe`, `try_write_pipe`, `write_pipe` e `pipe_error`. Uma leitura do host determina o tamanho efetivo e evita cópia se vazia. A escrita obtém ponta e fila sob FILES e solta o lock antes do acesso à memória. A cópia local mantém dados estáveis durante publish e write. Não preencher um buffer sem a validação da memória ou prolongar o lock do convidado durante I/O. A tradução Interrupted, WouldBlock e BrokenPipe difere de espera.
- Manter `read_timeout`. Ausência de ponteiro, erro de leitura e timespec inválido são distintos. O instante relativo é recapturado a cada syscall e não pode ser reutilizado entre chamadas. Em select o par de máscara é lido antes dos sets. A máscara não nula segue fora de perfil. O controle de fd inválido requer EBADF, enquanto poll marca POLLNVAL por linha. Manter `select` e a contagem por bit de saída, diferente da contagem por linha de poll.
- Em `wait` não consolidar números iguais. Eventos e posições independem da identidade do fd. `descriptors::pollable` retém os objetos com Arc. A consulta prévia de inet sem host resolve readiness local enquanto pollable precisa da referência viva quando há host. Preservar sequência de consultas para uevent, Unix, inet, arquivo, dispositivo e descritor restante. O perfil tem erros Pending próprios. A validação de máscara não se aplica a negativos e os bits normais de inet dependem do retorno do host. Manter a classificação na ordem original.
- A matriz de interesse só pode tomar referências depois de estabilizar o vetor de donos. Criar as duas coleções simultaneamente arriscaria invalidar empréstimos durante crescimento. A chamada host::poll recebe a fatia na ordem original e pode retornar interrupção mesmo sem interesse nativo. A presença de prontidão local requer delay zero para consultar o restante. Continuar calculando saldo sobre o prazo solicitado, inclusive nesse caso.
- Preservar a escrita por campo em `poll`. Uma cópia única do buffer original sobrescreveria fd e events potencialmente alterados pelo convidado durante a espera e mudaria quais linhas ficam publicadas se uma página for removida. O mesmo cuidado impede usar a leitura inicial como autorização da escrita após desbloquear SPACE.


Refino do plano após Red de POLL2. Na primeira passagem observamos duas alocações extras globais só na primeira execução. Repetir uma preparação sem interesse antes de zerar os contadores estabilizou a comparação. O custo comum de oito crescimentos também ocorre sem nenhum interesse. O único vetor de tamanho desconhecido no caminho do piloto antes da espera, além de interests, é a coleta de Result em requests. Reservar pelo limite inferior de rows, exato nos dois chamadores após validação de tamanho. A reserva pode antecipar memória em caso de rejeição do primeiro fd. Limite de 1.024 linhas e ausência de mudança no erro retornado. Exigir zero crescimento nos três cenários.


## Corte e evidência

Mudaram `poll` (168) e `wait` (293). Mantidos `pipe` (29), `read_pipe` (65), `try_write_pipe` (86), `write_pipe` (100), `pipe_error` (133), `read_timeout` (149) e `select` (215). O vetor de pedidos nasce antes de FILES e, em erro na classificação, as referências acumuladas podem cair após liberar o lock. Em sucesso duram toda a espera. O vetor de interesses é reservado pelo número de descritores nativos contado durante a classificação. A mesma passagem que empresta esses descritores agora decide se há prontidão local. Retorno do host, associação em ordem e transformação de máscara foram mantidos. SPACE só volta a ser adquirido em wait se há prazo e é liberado antes da tradução dos erros e da montagem do resultado.

macOS 27.0 arm64, Python 3.11.6, rustc 1.100.1, edição 2024. Cada linha abaixo invoca exatamente um caso e gera um piloto novo com o trecho a partir de Request até o final do arquivo em diretório privado. Registros locais run-20261228-. Red com saída 1, Green e Refactor com saída 0.

```sh
~/.local/share/aether-context-tools/bin/evidence-run python3 -B -m unittest tests.reconstrucao.guest_poll.GuestPoll.test_writeback_once
~/.local/share/aether-context-tools/bin/evidence-run python3 -B -m unittest tests.reconstrucao.guest_poll.GuestPoll.test_native_interest_growth
~/.local/share/aether-context-tools/bin/evidence-run python3 -B -m unittest tests.reconstrucao.guest_poll.GuestPoll.test_deadline_and_errno
```

| ID | Red | Green | Refactor |
|---|---|---|---|
| R251-POLL1 | 201344.t1ZkB0nO | 201408.QPJBDf6F | 201423.j5sYncfP |
| R251-POLL2 | 201402.0ywsBJZ0 | 201409.ngO7nrcP | 201425.8gyFTHtL |
| R251-POLL3 | 201347.JD8RYCiX | 201410.wF3lRvcn | 201426.PaZ5gfGe |

- POLL1 instrumenta os iteradores sobre ready em poll. Seis linhas passam de 12 para 6 visitas, com cinco prontas. Inclui negativo, pipe repetido, inet com hangup e máscaras normais, arquivo e ausente. Preserva alteração simulada dos bytes de entrada durante a espera. Escrita negada na segunda linha mantém a primeira. Falha ao copiar revents retorna EFAULT. Mesmo com delay nativo zero, dois segundos solicitados menos 17 ns sintéticos retornam 1 s e 999.999.983 ns.
- POLL2 usa o alocador de allocations.py com contador adicional em realloc. Captura logo ao entrar no host, excluindo a criação da resposta nativa. Red preliminar 201346.9g4mJYVK teve 4/3/3 alocações novas e 8/8/16 crescimentos. Com preparação prévia 201354.Hzov9wjK e no Red final, 2/3/3 novas e 8/8/16 crescimentos. Green e Refactor 2/3/3 novas e 0/0/0 crescimentos para 1.024 linhas e respectivamente 0, 1 e 1.024 descritores nativos. O instrumento não separa bytes de capacidade nem mede latência.
- POLL3 registra aquisições de SPACE, inícios e leituras de tempo decorrido. Sem timeout passou de (3,1,0) para (2,0,0). Após também chamar com prazo zero o relógio acumulava (2,1), agora (0,0). Mantém cópia mesmo de zero sobre mutação simulada, saturação e saldo positivo, escrita de timeout opcional em erro, EINTR, Pending nativo, EINVAL e EFAULT antes de aguardar. Com sobreposição do timespec e pollfds, sucesso restaura o saldo antes de revents e EINTR só escreve o saldo. Em select há EBADF após atualizar o prazo e leitura pronta válida. As cópias verificam SPACE e ausência de FILES. O host exige ambos livres.
- Refactor documenta o limite dos iteradores, diferença entre delay e prazo e ordem de restauração. Reverter separadamente contagem em poll, reserva e montagem em wait e bloco do relógio com writeback. Sem configuração nova no Settings ou na CLI. O piloto não mede espera real, sinais do sistema, reutilização concorrente de fd, contenção, kernel Darwin ou comportamento de dispositivos reais. Reservar essas provas para integração e validação autorizadas.
