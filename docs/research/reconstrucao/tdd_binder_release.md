# AET-165 · Confirmação de liberação de oferta

Plano anterior ao corte em 5fed4a97. [Caminhos e alternativas](revisao_retirada_binder.md). A observação do broker fecha depois do join de todos os participantes. Examinar ali uma referência fraca por oferta. A contagem forte zero é definitiva, seu horário observado é um limite superior. Não inferir o instante de retirada do ServiceManager ou de entrega da notificação de morte. Retirada forçada com detentores vivos é inconclusiva.

1. Conservar o deslocamento validado por Offer::decode. Após transfer consultar o handle traduzido no destinatário enquanto o buffer o retém. Obter Weak do Object exato sem promover nem clonar Arc. Só com saída de sessão explícita.
2. Vincular ordinal da linha binder-offer, PID e nome somente após post aceito. Sem novas travas ou callbacks no caminho de retirada. Limitar a 1.024 recibos pois Weak conserva a reserva da alocação. Falha de observação nunca decide IPC. Fim após join em Authority::finish_observation. Emitir binder-release com us, pid, name, ordinal e origem. Registrar cobertura incompleta. Não gravar endereços, cookie ou handle.
3. Correlacionar ordinal dentro de uma fonte antes de exibir conclusão. SVC ignora tipos sem interpretação de uso. Separar o ciclo dos Gates físicos e a declaração de uso. Reversão de offers, domain, parcel e first_use juntos. Sem nova flag ou Settings.

## Pilotos planejados

Trecho real de send_call com política sintética, fila, tradução, referências e traço reais. Sem boot ou temporização.

- R165-END1. Transferência negada, post recusado, oferta local, fim duplo. Só post aceito produz oferta e liberação. Comparar contadores com observação desligada.
- R165-END2. Publicador e compositor no mesmo PID. Encerrar o publicador mantendo o filho vivo. Objeto vivo não recebe liberação e o dado se declara incompleto.
- R165-END3. Reuso de número de nó, nova alocação e alias. Revogação repetida não mistura gerações nem o observador adquire posse.
- R165-END4. Limite de 1.024 recibos e erro de saída. Não inventar liberação por saturação nem esconder falha do relatório.

## Resultado

Base 5fed4a97, macOS 27.0 arm64, Python 3.11.6 e rustc 1.100.1. [Pilotos](../../../tests/reconstrucao/binder_release.py). Usar evidence-run com nice -n 12 python3 -B -m unittest e um seletor de [cases.tsv](../../../tests/reconstrucao/cases.tsv) por invocação. Recibos locais com prefixo run-20261228-.

| Caso | Red | Green | Refactor |
| --- | --- | --- | --- |
| END1 | 220509.1TvlIo0V | 220621.MIFQFxOT | 220901.8aNn1hnY |
| END2 | 220510.gDTCynOa | 220624.cFuPkMS8 | 220906.uHUS8tUw |
| END3 | 220511.HsUltnBZ | 220626.6ll8CcVN | 220908.qKU4bfmV |
| END4 | 220511.DUNEzFOt | 220627.nwuGU9Sg | 220909.eGigI4ZP |

Os quatro Reds falharam por falta das respectivas linhas. Em END1 o número de referências fortes e os contadores Binder ficaram idênticos. Uma referência fraca adicional enquanto observado. Transferência proibida e post em caixa fechada ficaram sem oferta. END2 manteve o filho do compositor vivo mesmo com saída do publicador e distinguiu o controle fechado. END3 confirmou duas ofertas sobre a instância retirada e conservou a terceira inconclusiva. A testemunha fraca da instância viva já estava solta após finish. END4 preservou 1.025 ofertas do mesmo nó, 1.024 confirmações e um marcador de cobertura incompleta. Uma escrita recusada não recusou o IPC e a segunda finalização não entregou o arquivo inválido ao contador. OBS1–3 repetidos com dublê de Object e adaptação da montagem para o método restrito aos testes, sem alterar as asserções, em 220911.F3futRPN, 220912.uoy32eCU, 220913.VV1SrFsg.

## Revisão nominal e custo

- Members::lock recupera a guarda. join cria a sentinela individual e associa a identidade de processo. find recusa PID negativo e devolve o membro associado. Membership::drop compara a identidade completa antes de remover para suportar reuso de PID. O FD termina na liberação da sentinela. Nenhum desses passos autoriza afirmar desaparecimento de um objeto. Manter separados os espaços de nomes de endpoints hospedados e processos supervisionados.
- Offer::decode_at devolve a posição já lida para o registro local e para window. PackageOffers::new deixa o sinal ligado apenas até o par do mesmo titular. observe descarta PID zero e só consome o canal na primeira coincidência. sample usa o relógio apenas para o rastreio correspondente, com conversão verificada. Não deduplicar sinal e publicação. A chegada do par não prova prontidão.
- Authority::send_call mantém a permissão e a transferência anteriores. Endpoint::offered_object lê o handle no deslocamento traduzido sob proteção do buffer, busca uma entrada importada com parcels positivo e faz downgrade sem promover o objeto. Acesso adicional ao mapa só para ofertas observadas no arquivo de sessão. Sem novo timer, inscrição, leitura da bateria ou aquisição de endpoint. Provas com os métodos reais e identidades e política sintéticas. Não se exercitou serviço Android completo nem saída sob disputa de vários processos.
- FirstUse::tracks_releases restringe ao destino de sessão sem erro. delivered registra depois de post sob a mesma exclusão que ordena as ofertas. report_releases percorre no máximo 1.024 posições e emite uma linha por prova. O nome é copiado uma vez por recibo, com limite de 127 bytes. O vetor e o espaço da alocação retido por Weak são custo adicional da observação. finish consome o destino mesmo na falha. Uma oferta nunca pode ser tomada por vinculada ao receptor apenas porque recebeu número. O ordinal só vale na mesma fonte sem lacunas. Nenhuma conclusão sobre ofertas cujo relatório não chegou, nem pareamento entre sessões. O leitor administrativo de uso ignora as confirmações. Exibição individual e prova de completude no consumidor continuam pendentes.

## Fechamento verificável da fonte · plano sobre 69f44fd0

[Risco no consumidor](revisao_consumo_retirada.md). END5 executa também Authority::finish_observation. Exigir um marcador terminal exato binder-release-end com totais offers e confirmed antes de eventuais totais da campanha de contagem. Recusar publicação do marcador em caso de falha de escrita. Uma segunda finalização não repete marcador nem entrega destino falho. Contar as linhas produzidas sem reler arquivo, sem mais uma trava nem reter nomes extras. Verificar desligado, vazio, um objeto vivo, liberação demonstrada, mais de 1.024 e arquivo recusado. Sem alterar as linhas de uso anteriores ou o resultado de IPC. A contagem permite detectar perdas de linhas inteiras nos arquivos normais de sessão, sem garantir autenticidade contra edição.

### Plano de integração END6

Passar o arquivo de saída do mesmo produtor, byte por byte, ao leitor de Admin usado por Studio. Em dois cenários privados, registrar um alias e uma reoferta, variar a existência de referências fortes, fechar e confirmar os ordinais do primeiro serviço. O mesmo arquivo sem o marcador terminal deve invalidar a atribuição. Reutilizar os pilotos de transporte e de leitura. Proibir edição dos dados no caminho positivo. Conferir também uma saída com contagens após o marcador. Esta prova de ligação complementa o Red de cada ponta.

### Resultados em 28/12

Recibos sob run-20261228-. END5 Red 221649.9XBTJr9u com zero marcadores em vez de um, Green 222234.gsVaWBnT. END6 222235.8DHgqQHd recebeu os bytes reais nos dois estados e reprovou o corte em ambos. A primeira solução entregava uma tupla com os totais para Authority. O refactor preserva a assinatura de FirstUse::finish e reúne a escrita no próprio report_releases. A mesma falha do destino suprime a sentinela, sem segunda trava, novo relógio ou varredura do arquivo. A contagem acompanha apenas ofertas publicadas. Omissão antes da emissão também indica relatório parcial mesmo se todos os recibos observados foram confirmados.

O piloto novo OBS3 222302.wsJgnQym encontrou sete leituras para oito linhas. Oito linhas com sete eventos e a fronteira sem hora são o contrato. Agora o piloto exige exatamente sete leituras, sete horários, oito linhas e o marcador com os dois totais esperados. END1 222318.SPtC8iLA procurou a prova na última linha anterior. Passou a exigir a mesma prova imediatamente antes do marcador exato. Não houve edição do legado.

Após refactor, END1 a END6 passaram individualmente em 222344.7kQM94vY, 222323.l1YaJ530, 222325.5UE1pxqm, 222326.phFveqmO, 222329.UuDopRzg e 222330.Bi5ab6zc. OBS1 a OBS3 verdes em 222334.jwwfrXg7, 222335.bAWzacfg e 222336.bTtS3O7o. O leitor do [Inspector](tdd_offer_report.md) recebeu exatamente a captura com três ofertas para o mesmo objeto, dois nomes e dois cenários. Mantém as posições 1 e 3 do primeiro serviço e 2 do segundo. As contagens opcionais vieram depois da sentinela. A prova usa Broker e Session controlados, sem boot.
