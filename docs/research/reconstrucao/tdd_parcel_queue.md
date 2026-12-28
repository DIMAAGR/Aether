# AET-249 · Seleção externa e soltura de mensagens no Binder

Base `d8e5d2d2` e [revisão antes da alteração](revisao_parcel.md). Decisão `changed` para `Endpoint::receive` e `Endpoint::cancel_thread` em `src/subsystems/android/binder/parcel.rs`. O protocolo e a elegibilidade por ticket, identidade, TID e profundidade de pilha permanecem no contrato existente. Sem nova capacidade configurável na CLI ou no Settings.

## Seleção e guarda

Em `receive` (943), a espera externa com mensagem elegível na posição k a partir de 1 examinava o prefixo duas vezes por any e position. O primeiro Green reaproveitou o índice externo e usou a busca convencional para os demais modos. O refino deixa uma única chamada a position depois da espera opcional. A Condvar continua examinando o predicado enquanto espera e pode liberar o mutex. Não existe índice salvo de antes dessa liberação. Com wait externo e fila fechada, NotConnected precede a busca. Se não há acerto, só o modo externo com wait arma ou compartilha o leitor sob a mesma guarda. Com acerto, o índice vem da própria deque sem mutação intermediária. A remoção mantém a ordem restante e só consome o marcador ao esvaziar.

Em `cancel_thread` (867) o particionamento por destino e a verificação de NodeWork dirigido ao TID ficam como estavam. A mesma regra de saída com erro se aplica nos dois métodos. A leitura do marcador continua dentro da região crítica. Em falha, soltar explicitamente a guarda antes de retornar o erro original evita que o Drop das mensagens retiradas tente reentrar na fila ainda bloqueada. Não há retentativa, reinserção de resposta, mudança de precedência do erro ou liberação antecipada durante a operação normal. Green usou uma condição interna de erro e o refino reuniu as condições em cada local.

## Piloto e evidência

Em `tests/reconstrucao/parcel_queue.py` o piloto de rustc extrai os métodos de fila e destino e incorpora node_refs.rs. A fixture reduz os campos de Message e Endpoint, admite o tráfego sintético, conta os marcadores e usa um par UnixStream com leitor não bloqueante para testemunhar EOF. O caminho de falha injeta Interrupted na leitura. Apenas nesse trecho, em um processo de uma thread, a entrada de post sonda try_lock antes do lock normal e registra WouldBlock para evitar um travamento do piloto. Uma Reply carrega diretamente um NodeHold local real. O piloto solicita a aquisição, observa NodeWork, confirma WEAK e STRONG e só então entrega ou cancela a mensagem. A destruição passa por NodeHold::drop e NodeRefs::schedule reais.

Ambiente da série PLAN, macOS 27.0 26A428 arm64, rustc 1.100.1 edição 2024 e Python 3.11.6. Sufixos dos registros locais `run-20261228-`. A tentativa de montagem `193448.rvlA6U0c` falhou em E0616 por visibilidade dos campos simulados. Corrigida na fixture antes de obter Red, sem alteração de produto.

| ID e seletor final | Antes | Green | Refactor |
| --- | --- | --- | --- |
| R249-QUEUE1 · test_external_selection | 193500.0H9mfvxP | 193524.CoVBWhS1 | 193547.19QdKtC2 |
| R249-QUEUE2 · test_receive_release | 193506.OxmReK5y | 193526.qnI82Sgk | 193549.G5RUT8YT |
| R249-QUEUE3 · test_cancel_release | 193507.hMElFqdD | 193527.95LSVGvW | 193549.o04NvVTl |
| R249-QUEUE4 · test_wait_modes | 193507.nSGiInIq | 193527.OMlUZbhN | 193550.Z5JPvbmZ |

1. As três primeiras execuções da coluna Antes saíram com 1 pela divergência esperada. QUEUE1 contou [2, 4, 512] avaliações para primeiro, intermediário com outro elegível e último. Green e Refactor mediram [1, 2, 256]. Ordem residual, ausência de criação de leitor e marcador por transição também conferidos.
2. QUEUE2 e QUEUE3 mediram uma tentativa de publicação com mutex indisponível em cada Red. Em Green e Refactor mediram zero e recuperaram exatamente um NodeWork de soltura do mesmo objeto com transição STRONG e WEAK, sem mensagem residual. Interrupted permaneceu observável. O controle de primeira aquisição pendente preservou InvalidData.
3. QUEUE4 foi controle de preservação com saída 0 nas três etapas. Exercita fila vazia, ausência com item inelegível, leitor compartilhado, EOF por post, despertar e fechamento, leitura sem espera e produtor coordenado por canal durante Condvar. Aceita expiração com nova tentativa limitada por prazo. Todos os Green e Refactor saíram com 0.

Reprodução de um único caso por vez, substituindo o nome final pelo seletor da tabela.

```sh
~/.local/share/aether-context-tools/bin/evidence-run /bin/sh -c 'umask "$1"; shift; exec "$@"' sh "$(umask)" python3 -B -m unittest -v tests.reconstrucao.parcel_queue.ParcelQueue.test_external_selection
```

## Limites e reversão

A prova demonstra o risco de reentrada quando a leitura falha e há um pin local pronto para liberar. A frequência dessa falha no pipe privado real, o estado do byte após erro, latência, retenção dos slots no servidor, autoridade completa e operação do driver seguem fora desta prova. Nenhuma bateria, Cargo ou comparação com Android foi executada. Uma divergência de seleção permite restaurar a pesquisa anterior isoladamente, mantendo a proteção de Drop. Para rever a propagação de erro, exigir que o marcador continue sob a guarda e que a queda das mensagens continue fora dela nas duas saídas.
