# AET-250 · Separação de apresentação sem misturar as duas origens

Plano antes da transformação sobre a origem 602. O pai mantém `src/subsystems/android/display/surface_flinger/presentation.rs`, as definições únicas da fila, estados e tipos compartilhados, a declaração de input e panel, o auxiliar enqueue sob cfg(test) e todas as provas no nível atual. A fila originalmente previa presentation/mod.rs. Preservar a fachada .rs evita deslocar para outro caminho o patch local e o módulo contabilizado no inventário. Não criar o segundo ponto de entrada. A atualização da fila e a aplicação às duas árvores cabem à coordenação.

## Fronteiras e custos

* control recebe resize, resize_packet, covered, unseen, admission e next_serial. Queue mantém no controle a retirada, admissão de extensão, autorização, identificação e cache. A serialização precisa avançar mesmo quando um produtor volta ao frame inicial. Não reutilizar uma decisão de foco ou autorização depois de atualizar a cena.
* pacing reúne a janela de Pace, enable_backpressure, supersede, enqueue_charged, unreturned, frames_ahead e os predicados takes. A contagem de quadros não pode confundir redraw com uma nova imagem Android. Manter os limites de callbacks e o orçamento de avanço.
* receipts reúne consumo incremental de 8 bytes, release, release_id, marca de leitura e apresentação, avanço, descarte e drenagem. O mesmo endpoint envia entrada, disponibilidade de composição, recibos do painel e da base. Uma leitura parcial não concede visibilidade. Não eliminar validação de serial ao concluir nem confundir a marca de leitura do GPU com apresentação.
* metrics preserva now, timing condicional, stats e as formas de oferta e resposta, incluindo o caminho IOSurface e o formato com composição. A emissão da linha temporal fica condicionada à feature. Manter a origem do relógio, bytes e ordem de publicação.
* coordinator reúne base_format e os métodos de SurfaceFlinger, incluindo present_visible, settle_app_layers, release_retired_dialog e present_next. A decisão continua numa única sequência de consumo e devolução de recursos. O plano de separação física não redistribui ownership de descritores ou callbacks em tempo de execução.
* events recebe wheel, keyboard e gesture. A transição do teclado pertence ao módulo input existente. Não editar input nem reinterpretar flags de repetição. O teste final de acentos e roda segue no módulo pai nas duas versões.

## Controles previstos

| ID | Método de tests.reconstrucao.presentation_owners.PresentationOwners | Oráculo |
|---|---|---|
|R250-POW1|test_boundaries|Um proprietário para cada grupo, visibilidade externa e caminhos relativos corretos, sem duplicar a fachada.|
|R250-POW2|test_frozen|Todos os nomes do ledger no pai, incluindo os testes soltos e o último caso local. Nenhuma prova nas folhas novas ou produção intercalada nas suítes. A equivalência literal de cada versão será verificada separadamente sem gravar o patch no repositório.|
|R250-POW3|test_receipt|AND-601. Porção de 1 a 7 bytes do recibo, pausa, mudança de oferta e chegada do restante. Recusar serial antigo sem confirmar o novo. Distinguir EOF, leitura da GPU, MIXES, painel e fila esquecida.|

Reds de estrutura em Python. Para o terceiro usar somente os métodos da fila em um programa temporário e leitor determinístico sem GPU, plataforma, aplicação ou relógio. O piloto anterior presentation_queue.py fatia diretamente a origem. Ajustar somente montagem após aprovação e repetir cada seletor individualmente. Riscos de alteração de nível incluem SharedSlot, Message, vsync, métodos privados de Pace e visibilidade restrita dos símbolos reexportados. Reverter o conjunto de folhas e restaurar a fachada e a montagem na versão correspondente sem descartar o delta local.

## Evidência de execução

Árvore de partida 08662da8, macOS 27.0, Python 3.11.6 e rustc 1.100.1 edição 2024. Cada seletor abaixo foi executado individualmente em série com o prefixo tests.reconstrucao. Os diretórios de evidência usam o prefixo `run-20261229-`.

```sh
~/.local/share/aether-context-tools/bin/evidence-run nice -n 15 env PYTHONDONTWRITEBYTECODE=1 python3 -m unittest "tests.reconstrucao.$CASO"
```

| CASO | Red | Green | Refactor |
|---|---|---|---|
|presentation_owners.PresentationOwners.test_boundaries|052818.sCJuBUYD|052855.rfmyNVbJ|052912.5MH5r0Eg|
|presentation_owners.PresentationOwners.test_frozen|052818.NaugHVcl|052855.Bz4O71eA|052912.KkBpc8kU|
|presentation_owners.PresentationOwners.test_receipt|052829.zYwORSRu|052856.4SvQQ3uD|052912.pRr8kmVa|
|presentation_queue.PresentationQueue.test_rejected_miss|controle anterior|052857.EPSx09cG|052914.I1mcWU6H|
|presentation_queue.PresentationQueue.test_rejected_hit|controle anterior|052858.aTVJVRKn|052914.HoIWBBkQ|
|presentation_queue.PresentationQueue.test_stats|controle anterior|052858.KDuqzB9i|052915.p7ZJSsUf|

Os primeiros Reds de estrutura (052653.1r0JeoQl e 052653.DLYS1UOz) já distinguiam ausência de control e presença de impl entre casos. Antes de concluir o Red, delimitei a busca do método message por &mut self e exigi a permanência do auxiliar homônimo de teste. Assim o oráculo preserva os dois símbolos e não precisa imprimir o corpo da suíte em caso de erro. Em POW3 as sete divisões de recibo preservaram os resultados já na origem. O Red ocorreu apenas pela ausência da folha. Um serial antigo não esquecido, montado parcialmente antes da troca, foi recusado. O leitor manteve o estado e classificou separadamente a marca de painel, MIXES, READ e a confirmação do serial novo. O serial esquecido foi tolerado, e EOF no meio de um valor foi erro. A montagem substitui o fluxo por um leitor local determinístico. Não observa callbacks de uma sessão completa nem faz alegação de sincronização real do painel.

O Refactor da montagem anterior concentrou a diferença de um nível dos caminhos relativos no carregamento de folhas e evitou ler métricas nos pilotos de fila e vice-versa. Preservados os três oráculos de crédito e cache em recusa e bytes, offsets, número de passagens e alocações em stats. Os 12 recibos de Green e Refactor indicam um caso, status zero e ausência de sinais fatais nos logs. Em ambas as execuções de test_stats há três avisos de visibilidade dos dublês Stability, Frame e Parcel no programa temporário, sem supressão. O ensaio não mede tempo de apresentação.

## Integridade nas duas versões

A transformação privada e determinística aceita ROOT explícito, verifica a origem exata, percorre cada linha uma vez na partição, recusa destinos ocupados e conserva os corpos congelados no pai. Não consulta nem altera Git. O primeiro ensaio privado 052740.pn5MafGX interrompeu a transformação antes da escrita por uma linha separadora sem destino após enqueue. Corrigida a partição, 052749.IosxnyYv mostrou seis folhas idênticas entre as cópias e uma única diferença no pai, com contexto original de três linhas, agora começando na linha 1461. A aplicação real foi coordenada pelo responsável do índice em 052845.s0oHR31X.

Conferi por Context Mode a igualdade de cada fachada aplicada com a cópia privada correspondente. Ao recolocar os blocos de teste do novo pai nos intervalos antigos 1296–1304, 2149–2183 e 2222 até o fim, os hashes SHA-256 completos coincidiram com os de entrada, prefixos 5ad97a63ba68 no índice e 045e90036ef2 na árvore. O auxiliar das linhas 620–623 também está literal em ambas. Há 41 casos em cada versão e 1485 e 1486 linhas nas fachadas, respectivamente. Nenhuma decisão sobre qual versão do último teste deve prevalecer foi incorporada a uma folha. A camada de integração em Cargo e a auditoria de inventário são separadas.

Consulta das origens por Context Mode local, processamento de métodos e chamadas, resumos Git via daily e comparação direta da pequena diferença necessária ao recorte. Releitura pontual das linhas para as âncoras da transformação. A contagem de linhas movimentadas não é uma economia de tempo ou de memória em execução.
