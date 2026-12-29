# AET-249 · O16 e estado do canal após recusa

Plano anterior ao Red em d914a80a, 29/12/2026. [Matriz](aceite_subsistemas_edb8.md). Distinguir a resposta completa de um corpo truncado ou byte que não pertence ao vocabulário do opcode. Testar com UnixStream local, RemoteContext real incluindo o handshake por PID e a trava compartilhada por escrita e leitura. O outro extremo controlado confere os bytes recebidos e preserva sua metade de leitura mesmo após simular EOF. Exigir que a segunda consulta passe e apareça no par após recusa completa. Em resposta inválida deve falhar, sem byte novo no par. Sem emular supervisor morto ou canal de descritores.

* R249-CHN1 test_refusal controla o status 2 válido, erros adicionais de compute_access, resposta válida de tamanho fixo ou variável e outro pedido confirmado.
* R249-CHN2 test_short injeta EOF no tamanho, no corpo e no limite da resposta de exibição. Inclui tamanho excessivo com byte pendente.
* R249-CHN3 test_display usa um status fora do contrato dos dois tipos de resultado de tela, seguido de byte nulo, para detectar aceite espúrio no pedido seguinte.
* R249-CHN4 test_access repete para compute_access, cobrindo também o limite local de admissão antes do envio.

A seleção de transport_buffer.py fornece um exchange simulado. common_adapters.py fixa o mapeamento completo de policy_status mas sem socket. O teste congelado de netd cobre só os status da enumeração. Nenhum destes controles prova reutilização nessas três operações. Não executar os casos congelados.

## Emissores e efeitos

Em binder/context_transport/endpoint.rs, serve_with_observer valida a origem e serve_endpoint converge em run_endpoint. Erro de PID, TID ou leitura sai sem fabricar status. A função local reply trata falha na entrega e o fim comum escreve o único byte devolvido pelo match, sem substituição. O opcode inválido retorna InvalidData antes do envio. No encerramento, o servidor revoga a locação e as exportações. O piloto prova o shutdown do cliente e o EOF visto pelo par, sem simular a retirada de objetos do servidor.

* DESCRIBE_DISPLAY em 206 e DISPLAY_REFRESH_HZ em 261 respondem 0 e 32 ou 4 bytes respectivamente, ou somente 2. O retorno de falha não passa pelo codificador de erros de política. A checagem equivalente existe em watch_display, com transferência de FD em vez de valor fixo.
* COMPUTE_ACCESS em 405 lê o pedido com read_access_frame. A autoridade em domain/context.rs:177 verifica forma, origem e delegação e chama access_vector. Sucesso produz 0, comprimento u16 e bytes. Toda recusa passa por policy_error em context_transport/mod.rs:114, que produz 2, 4, 5, 6 ou 7. Preservar PermissionDenied, Other, InvalidInput, Other e Other no cliente. A tabela de network_control tem estados adicionais exclusivos de netd. policy_status aceita qualquer outro valor como Other, contrato exercitado para 256 valores em COPY4. Não reutilizar este decodificador para corpo tipado.
* Em client.rs, exchange_with_file mantém o canal no erro de aplicação completo com status não zero, exceto em recepção de trabalho. Em erro de transporte, corpo incompleto ou InvalidData executa shutdown(Both). A correção condicional ao Red deve ser no decodificador, sem alterar esta regra ou a ordem dos locks. As chamadas de domain/connection.rs isolam o domínio local. linux/binder_policy.rs converte falha inesperada em EIO sem publicar resposta. linux/display.rs mantém -13 em falha de REFRESH_HZ e em recusa válida de descritor. No descritor, um byte impossível passaria de -13 para -5, coerente com erro de transporte. Nenhuma alteração em respostas geradas pelo protocolo de produção.

## Refinamento após os primeiros focais

DF4 em delivery_frame.py extrai exchange e fornece callbacks sintéticos. Cobre inclusive status 2 de CALL, 7 de REPLY e interrupção de processamento com o par vivo. Não usa os três decodificadores, nem fecha a metade de escrita do servidor. O caso antigo permanece sem alteração. O seletor de políticas COPY4 mantém inclusive a resposta Other aos bytes altos que fazem parte de seu contrato específico.

O primeiro CHN2 retornou UnexpectedEof para o cliente mas o par recebeu um novo byte 3 de REQUIRE_MANAGER_POLICY. No recorte instrumental privado do mesmo teste, 073626.6aryOmb6 confirmou erro Darwin 57 NotConnected em shutdown(Both) após EOF. Na variante de diagnóstico 073628.rIl7K07l, somente Write impediu o segundo envio. O [corte de Zygote](tdd_zygote_dispatch.md) na revisão f8e8c0ad descreve a mesma condição e a ordem Write, Read. Empregar essa ordem no cliente em ambas as falhas de exchange e em disconnect. O processo local tem de bloquear a escrita primeiro, liberar a leitura restante e manter a guarda até o término. Sem retry de transação, estado global ou modificação de RemoteContext. O helper de Zygote é privado e seu ciclo de propriedade é separado. Os dois domínios não devem depender um do outro. Como controle adicional, R249-CHN5 test_disconnect exige idempotência sob EOF já observado e ausência de novo pedido quando o par não respondeu sequer o status.

Para CHN3 e CHN4 o par respondeu com um byte inválido e outro nulo. Os métodos devolveram PermissionDenied ou Other e mantiveram o canal. A operação seguinte tomou o nulo residual por uma resposta de sucesso. Isso demonstra perda de delimitação no transporte privado sob resposta malformada. Não demonstra que o servidor real concedeu autoridade. Não se trata de um contrato AIDL externo. O controle diferencial Android permanece reservado para operações públicas compatíveis.

## Resultado e reprodução

Em macOS 27.0 e rustc 1.100.1, cada comando passou uma vez por etapa por `evidence-run /bin/sh -c 'umask "$1"; shift; exec "$@"' sh "$(umask)" nice -n 15 python3 -B -m unittest tests.reconstrucao.channel_reuse.ChannelReuse.<método>`. Recibos locais com prefixo run-20261229-. Diretório temporário privado, um processo de compilação por vez. Consultas de escopo e análise das rotas e recibos por Context Mode, revisão e estatística da diferença por daily/RTK. Sem Cargo e sem aparelho.

| ID | Método | Abertura | Green | Refactor |
|---|---|---|---|---|
| R249-CHN1 | test_refusal | 073555.V7Gp6D40 | 073917.PJvyFDXC | 073932.mDNB6kfL |
| R249-CHN2 | test_short | 073557.1RIuY1Zf, detalhe 073609.rwtaaXCP | 073921.AK6nWfUo | 073935.8VVjOm7R |
| R249-CHN3 | test_display | 073557.4eyIqBuR | 073921.rXefFtIN | 073936.SJxC0le9 |
| R249-CHN4 | test_access | 073558.EXWtaxGE | 073922.qJO0BHt4 | 073936.0UgboLvd |
| R249-CHN5 | test_disconnect | 073908.7tOgA6je | 073922.rB7qbpAT | 073937.k06hEq70 |

CHN1 preservou o controle positivo desde a abertura. CHN2 a CHN5 saíram em 1 pelos comportamentos descritos. Todos os Green e Refactor saíram em 0. Os primeiros ensaios 073545.q0NEkKF9, 073545.UXxzkEPU, 073546.86Uy8Vjk e 073546.3PqBZTF2 não extraíam o método genérico. 073858.YA4jpH8J tentou usar o campo privado channel. Esses erros de montagem não contam como Red. O piloto final usa um descritor testemunha por try_clone em CHN5 e o trecho genérico real do impl no lugar de uma réplica.

A folha client.rs agrupa a decodificação da tela em display_value com tamanho determinado em compilação, mantendo arrays de pilha. Em compute_access preserva as recusas completas do emissor e entrega InvalidData para status impossível. Self::retire_channel atende a desconexão e os dois erros de protocolo. Muda de uma tentativa de shutdown para duas operações direcionais só na retirada. Não adiciona consulta ou syscall na rota de sucesso ou recusa completa. Não há promessa de recuperação se o sistema recusar inclusive a retirada da direção de escrita.

No Refactor, CHN3 e CHN4 passaram a varrer todos os bytes impossíveis com um zero residual. São 254 casos por operação de tela e 250 em acesso. O teste exige a recusa da segunda chamada e zero bytes adicionais no outro extremo, e distingue falha de transporte da recusa 2. CHN5 cobre ainda a falta do primeiro byte de resposta. A repetição focal de R249-DF4 passou em 073937.FJzTUmPU e R249-BUF1 em 073938.2HQyNOzH, com uma alocação e nenhum crescimento para cada um dos três tamanhos ensaiados. As duas montagens permaneceram intactas.

Sem alteração na CLI, Settings ou versão de protocolo. Reverter a folha volta a permitir envio após EOF no caso observado. Em regressão de compatibilidade conferir primeiro a tabela de emissão e a cadeia de erro antes de alterar o ramo de retirada. Em F4 restam direito transferido, reentrada, revogação da autoridade, encerramento do supervisor e limpeza da sessão real.
