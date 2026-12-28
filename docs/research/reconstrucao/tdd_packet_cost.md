# AET-251 · Custo e falhas de envio de PacketStream

## Plano antes do corte

Base ed262133. No [índice](indices/revisoes.tsv) send_record já era changed pela [migração para poll_one](tdd_native_poll.md). Manter essa operação única no próprio método. [Arquivo do produto](../../../src/platforms/macos/packet_stream.rs), [pilotos](../../../tests/reconstrucao/packet_cost.py). Nenhuma mudança de ABI, de consumidor, do receptor ou de teste antigo.

- R251-PACKET1. Preservar o frame contínuo com comprimento little-endian e payload. Medir novas alocações em 0, 1, 52, 216, 252, 253 e 4.096 bytes e negar 4.097 antes de enviar. Substituir o Vec incondicional por 256 bytes locais para os frames que cabem. Manter heap acima desse tamanho.
- R251-PACKET2. Medir relógio em entrega completa e atômica, direitos e recusa inicial. Não iniciar deadline em entrega completa. Em parcial o prazo começa imediatamente após a tentativa inicial, como hoje. Verificar retomada por sufixo, duração restante do poll e expiração.
- R251-PACKET3. Em sufixo Ok(0) não progredia. Injetar uma tentativa zero e depois uma resposta bem-sucedida de guarda para que o Red termine sem laço infinito. Exigir BrokenPipe, tentativa de shutdown Both e nenhuma terceira tentativa. Cobrir o envio atômico curto sem esperar.
- R251-PACKET4. Depois de prefixo seguido de WouldBlock, interromper poll_one. Preservar o erro e exigir shutdown antes de soltar o mutex, inclusive quando o próprio shutdown falha. Manter a diferença entre falha de espera e recusa sem bytes.

O instrumento deve usar os métodos reais em piloto rustc isolado com transporte, espera e relógio controlados. Preservar a exclusão mútua do envio e a autorização por par. Não inferir do piloto desempenho end-to-end, garantia do kernel ou entrega efetiva de SCM_RIGHTS.


## Caminhos e limites

- Manter new e pair. new valida a conexão e mantém mutex por direção. pair cria dois sockets, instala SO_SNDLOWAT para um frame máximo em cada um e associa um único estado atômico. Manter local e export_channel. A duplicação pode falhar antes da transição de estado, e o compare_exchange ainda precisa decidir a corrida com WITH_RIGHTS. Não antecipar a transição para evitar um dup apenas no caminho recusado. O teste cobre exclusão nas duas direções, sem simular corrida.
- Manter buffer, buffer_setting e set_buffer. A capacidade contábil é diferente da configuração Darwin. O mutex de envio serializa a alteração de SO_SNDBUF com a transmissão. A leitura da configuração de recepção é independente. Manter shutdown e as_fd como delegações. Connected::shutdown encerra a escrita e só encerra a leitura sem dados pendentes. Em falha posterior ao prefixo é preciso ao menos tentar Both preservando o erro primário.
- Manter send, send_files e try_send_record. Na rota Linux, sockets/packets.rs::send_with_files repete a tentativa em WouldBlock. Uma recusa inicial pode ser repetida sem ter transferido direitos. Depois de um prefixo a continuação nunca deve reenviar SCM_RIGHTS. InputDispatcher envia o primeiro item da fila e o remove conforme o resultado. Em vsync.rs, event gera 216 bytes e o canal revogável usa try_send_record. LMKD recebe requisições de até 52 bytes e responde por send. O maior InputMessage pode chegar a 2.472 bytes. A reserva curta não se aplica a todo pacote.
- Connected::send_files escolhe send com MSG_DONTWAIT quando não há direitos ou unix_rights::send com os arquivos. As duas rotas recebem uma fatia contígua. Connected não oferece escrita vetorizada equivalente. Escrever cabeçalho e carga em chamadas independentes alteraria atomicidade, tratamento da primeira recusa e semântica dos direitos. Não duplicar FFI com sendmsg neste módulo.
- Em src há quatro threads com stack_size explícito identificadas, keeper in_transit e parent-watch com 64 KiB, web-writer com 128 KiB e neighbor-code com 256 KiB. Nenhuma dessas rotinas é a transmissora de PacketStream. Para syscall, arch/aarch64_darwin/linux_entry.S entra na pilha hóspede e chama o handler pela ponte. Não se demonstrou folga adicional de 4.100 bytes em todas as threads. A opção local acomoda o frame de vsync, mantém fallback no heap e evita retenção permanente por canal. A pilha real de cada build depende do compilador, sem medição aqui.
- Manter receive e receive_record. O primeiro peek sem direitos valida tamanho e disponibilidade. O consumo só lê o registro completo, com direitos se solicitados e locais. Não eliminar uma dessas leituras ou confundir peek do chamador com retirada. O custo de um Vec zerado de 4.100 bytes inclusive em WouldBlock permanece. Manter o último payload no mutex até close aumentaria retenção por canal, especialmente em tabelas grandes. Uma sondagem curta exigiria revalidar frames maiores antes da retirada. Avaliar essa troca separadamente.


## Corte realizado

Somente `send_record` (143) mudou. O comprimento de quatro bytes e o payload vão em uma única fatia. O primeiro envio continua sob o mutex. Um retorno igual ao frame inteiro encerra a operação antes de acessar o relógio. O primeiro zero continua retornando BrokenPipe sem prefixo transferido. Uma entrega parcial no modo atômico é fatal. Fora dele o deadline continua calculado após o primeiro envio e antes da primeira tentativa de sufixo. Um zero posterior tentaria para sempre se repetido. Agora encerra com BrokenPipe. Uma falha de poll_one tentava sair sem fechar uma escrita incompleta. Agora, assim como na falha de send do sufixo, tenta shutdown Both antes de devolver o erro original. A expiração preserva a regra anterior, propagando erro se o próprio shutdown falhar. Uma tentativa de shutdown não garante sua efetivação. Não adicionar estado concorrente de falha neste corte.

Mantidos new 51, pair 62, local 77, export_channel 83, shutdown 93, buffer 97, set_buffer 101, buffer_setting 120, send 128, send_files 132, try_send_record 139, receive 225, receive_record 230 e as_fd 270. A comparação de bytes após o delimitador `#[cfg(test)]` com ed262133 confirmou o bloco legado inalterado, SHA-256 bb10cb741d1393bbc42ca72c0bcd484a4e932d43b7cf35be232e30d4d06a6518. Confirmada uma única chamada poll_one na parte de produção.

## Prova reproduzível

macOS 27.0 arm64, Python 3.11.6, rustc 1.100.1. Uma invocação isolada por linha, prefixo local run-20261228-. Substituir METODO pelo nome correspondente em cada execução. Red com saída 1, Green e Refactor com saída 0.

```sh
~/.local/share/aether-context-tools/bin/evidence-run nice -n 12 python3 -B -m unittest tests.reconstrucao.packet_cost.PacketCost.METODO
```

| ID | Método | Red | Green | Refactor |
|---|---|---|---|---|
| R251-PACKET1 | test_frame_allocations | 203220.hFbeKxjR | 203323.fEjOUzen | 203421.Xjb7ceYp |
| R251-PACKET2 | test_complete_deadline | 203230.1yy2AgDv | 203338.PkbmI6mp | 203430.OD0bk7rS |
| R251-PACKET3 | test_zero_progress | 203240.S3KgWJmr | 203347.t3zvdTZV | 203441.So9YI9iQ |
| R251-PACKET4 | test_interrupted_suffix | 203254.Vgc6ILqY | 203355.R0tHhmXh | 203450.nYF8AXOL |

O programa temporário usa `selecao.pilot`, os métodos reais, o contador de allocations.py e pares UnixStream para fornecer descritores válidos. O dublê guarda os bytes em Vec pré-alocado. O teste controla as respostas do transporte e substitui Instant, poll_one e a constante EMSGSIZE no programa temporário. Não chama o poll real, não transmite direitos pelo kernel nem mede I/O entre processos. Os avisos de variável não usada de três pilotos Red foram removidos renomeando a ponta mantida viva para _right antes do Green.

1. Sete envios antes alocavam uma vez cada. Agora o contador de alocações novas resulta em 0/0/0/0/0/1/1. Todos os bytes, o limite e a recusa acima dele são conferidos. Não inferir tempo, contagem de realocações ou memória da fila do convidado.
2. Duas entregas completas e uma recusa inicial somavam duas consultas desnecessárias ao relógio, agora zero. Uma continuação bem-sucedida envia o sufixo sem repetir o prefixo e consulta poll_one com 1.950 ms após avanço sintético de 50 ms. Expirar em 2.000 ms dispensa novo poll. A passagem local de um direito impede exportar e a exportação bloqueia enviar direitos na outra ponta.
3. O sufixo sem progresso era seguido de sucesso artificial no Red. Agora a tentativa de shutdown ocorre uma vez e nenhuma nova chamada aceita o restante. A escrita curta atômica também não espera.
4. O primeiro Interrupted de poll_one registrava zero tentativas de fechamento. Agora registra uma tentativa mesmo quando ela falha e o resultado continua Interrupted. Falha direta do sufixo preserva ConnectionReset.

A revisão final retirou o preenchimento extra de zeros da opção longa e reuniu o encerramento por erro após prefixo. Reverter separadamente a formação da fatia e a gestão do sufixo, mantendo os controles para localizar regressões. Sem flags ou configurações novas de CLI e Settings. Provas integradas do transporte Darwin e comparação de latência ficam pendentes do lote.
