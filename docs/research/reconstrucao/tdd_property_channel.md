# AET-249 · Canal de concessão de propriedades e conexão de dados

Plano anterior à edição em d914a80a. [O16](tdd_channel_reuse.md) apontou que após o par encerrar a própria escrita, shutdown(Both) pode falhar em Darwin e deixar a outra direção viva. Verificar se o mesmo acontece com a conexão privada do serviço de propriedades, sem alterar a política de concessão nem o formato Bionic.

## Rota e alcance

* `linux/mod.rs:259` constrói PropertyClient. `linux/descriptors/opening.rs:63–77` guarda o cliente em Arc e Mutex. `linux/sockets/endpoints.rs:489–505` solta FILES antes de conectar e revalida o token do endpoint ao publicar. Falha de conexão resulta em ECONNREFUSED. Outro consumidor é LMKD em supervision.rs e clients.rs, que usa set_property em lmkd/mod.rs:128. A chamada de set só faz uma conexão. Uma falha na emissão posterior do diagnóstico próprio de LMKD pertence a outro recorte.
* `android/properties/service.rs:529–566`. new aplica os dois prazos e exige par conectado. connect envia o byte 1 e espera o direito pelo canal reutilizável. A leitura de marcador em `platforms/macos/unix_rights.rs:95–135` recusa ausência, marcador divergente e contagem inválida de descritores, preservando a regra especial de recibo. Uma falha de envio ou recebimento do controle deixa a correlação ambígua. Retirar ambas as direções sem reenvio e devolver o erro original. O cliente recebe um UnixStream independente para cada escrita de propriedade.
* Em set os erros de timeout local, envio de dados e leitura de status afetam apenas esse novo endpoint. Um status não nulo é resposta, 0x18 continua PermissionDenied. Comando, comprimentos e campos são enviados uma só vez. Não estender a retirada do canal de controle a esse socket temporário. O piloto anterior property_service.py substitui connect por try_clone para medir custo. Os testes originais cobrem solicitação parcial e recusa, mas não a reutilização de controle após EOF do marcador.
* `binder/context_transport/mod.rs:548–559` fixa a identidade do participante na thread de serviço. Em serve_participant, EOF do controle encerra a participação, byte inválido ou erro de criação e transferência abortam a função. Depois de transferir, o proprietário mantém sua cópia até a resposta da troca limitada ao prazo original. serve separa comandos legados e modernos. read, number e text respeitam o mesmo prazo por leitura e não chamam set para dados truncados. Uma falha na escrita do status pode ocorrer depois de set, inclusive após alteração da área. Não executar set de novo, nem perder o controle por falha de stderr.

## Proposta de focais locais

R249-PCH1 test_control_eof com o par já sem escrita após o primeiro pedido. PCH2 test_bad_marker rejeita um marcador impossível e um marcador sem direito. PCH3 test_data_reply exige reuso após resposta incompleta, status de recusa e sucesso em endpoints distintos. PCH4 test_broken_log recusa a leitura da primeira resposta depois de preparar um SET completo e exige uma segunda operação sem duplicação, com stderr fechado e com saída disponível.

Usar pares Unix reais e somente dados de ensaio. No lugar da transferência nativa de direitos, duplicar o File em fila privada do processo, mantendo a validação de receive_marked_descriptor e os bytes do protocolo. Sem Cargo, sem execução de legado. A interoperabilidade com SCM_RIGHTS de Darwin e publicação no convidado permanece na fase 4. Em Red comprovado usar a primitiva de retirada do host coordenada com Binder e Zygote. Sem criar novo protocolo, alocação ou estado no produto.

## Novos controles antes de editar a folha

O primeiro PCH3 retornou InvalidInput em vez de UnexpectedEof (074731.gJ2pqx7q). Uma segunda leitura detalhada do erro em 074741.lVGNoDgA confirmou EINVAL 22. A cópia instrumentada 074805.0vMq8FHX identificou o ponto preciso, set_read_timeout com 1,999999417 s restantes antes de ler a resposta. 074756.kornbw08 errou na geração da mensagem do instrumento e foi descartado. Preparar R249-PCH5 test_deadline com o relógio fixo na cópia, duração observada, valores vizinhos e socket real. Manter erro no prazo esgotado e fração positiva, limitar somente a fração acima de 999999 microssegundos para não atravessar um segundo. Não renovar o prazo absoluto nem antecipar um timeout integral de segundo. Não encontrei helper para essa normalização em src. Não generalizar a todos os temporizadores.

As tentativas de PCH4 em 074731.EWuWRKnp e 074743.HGU0GLTU não produziram a falha pretendida no escritor. O direito duplicado é retido pelo dono até a resposta. Preparar uma interrupção explícita da primeira direção de escrita no socket da cópia logo antes de escrever o status, após a chamada de set. Verificar efeito único em cada entrega, EOF no primeiro cliente e resposta posterior efetiva no mesmo participante.

A composição do controle de artd exige posse mutável para retirar o canal uma vez após falha. R249-PCH6 test_mutable exige uma closure que guarda o histórico em um Vec local, recebe uma recusa e um sucesso subsequente e entrega o histórico depois que o serviço retorna. Mudar serve_participant para aceitar FnMut e reemprestar a cada mensagem. O método interno serve por valor aceita tanto &mut da mesma closure como o caso existente de &Fn. Não usar RefCell, não transferir a decisão de autorização nem introduzir uma segunda mutação. O corte de artd e o helper de desligamento são coordenados separadamente.

## Correção da hipótese de tempo

O primeiro plano de limitar a fração foi descartado antes de editar o produto. A [implementação Unix da biblioteca padrão](https://doc.rust-lang.org/src/std/sys/net/connection/socket/unix.rs.html) trunca a fração em microssegundos, com a proteção do mínimo positivo. A localização exata do EINVAL não demonstrava que a duração fosse inválida. O controle independente PCH5 em 075056.WObu31zK congelou o mesmo intervalo 1,999999417 s após disponibilizar quatro bytes. O socket vivo, o par com Shutdown::Write e o par com Shutdown::Both devolveram os quatro bytes. Somente quando o par foi descartado por completo, a programação do timeout falhou com EINVAL e nenhum byte foi lido. Não alterar duração, teto ou arredondamento.

Em PCH3 075058.9OXwuX1Q a leitura de uma resposta truncada após o descarte do remetente devolveu o mesmo EINVAL. A montagem de direitos usa arquivo e marcador reais de ensaio sob titularidade própria com passagem em memória. Depois do refinamento inclui o recibo de pipe e os predicados de in_transit. O remetente guarda uma cópia duplicada até o EOF do recibo e o próprio serve_participant preserva o extremo cliente até o fim da resposta. Isso não prolonga a vida do outro extremo, que serve a resposta. A montagem não reproduz a thread do keeper nem substitui SCM_RIGHTS.

## Decisão e evidências de 29/12/2026

* O controle de concessão é retirado por `unix_stream::retire` somente quando connect falha, porque só essa falha perde a correlação. Um erro no endpoint de dados não o toca.
* Em `read`, EINVAL ao programar o prazo passa por uma única tentativa sem bloqueio. Bytes ou EOF já disponíveis seguem o caminho normal. WouldBlock devolve o EINVAL original. O modo bloqueante é restaurado antes de avaliar o resultado, e o prazo absoluto não muda. A troca de O_NONBLOCK é aceitável aqui porque os dois chamadores possuem o endpoint com exclusividade. A alternativa com MSG_DONTWAIT continua registrada na [triagem](triagem_timeout_4dd0.md).
* `serve_participant` aceita FnMut e o diagnóstico de falha usa writeln! com erro ignorado, então a perda de stderr não derruba o participante.

| ID | Método | Red | Green | Refactor |
|---|---|---|---|---|
| R249-PCH1 | test_control_eof | 075152.Gs09k6ye | 075200.CnMF0yc0 | 075353.eai9Sic0 |
| R249-PCH2 | test_bad_marker | 075152.lytJsDWB | 075200.3BQxCH5J | 075354.nRNS9Dce |
| R249-PCH3 | test_data_reply | 075058.9OXwuX1Q | 075343.f0ZsdJYY | 075354.1T4OWaH8 |
| R249-PCH4 | test_broken_log | 075152.gPHeIW7J | 075201.XeuAFsUC | 075355.gPwbdkO9 |
| R249-PCH5 | test_deadline | 075056.WObu31zK (controle da fixture) | 075344.bYz0NyqV | 075356.5EOfs6hC |
| R249-PCH6 | test_mutable | 075059.KiFCileu | 075344.1xPp5BqP | 075356.cRfuXIrN |
| R249-PCH7 | test_unavailable_timeout | 075331.3x0ylBQ6 | 075345.PkbSPyRs | 075357.pALsRwpP |

Regressões focais do serviço, cinco casos de property_service, em 095422.XjrTsoRI a 095424.YqZDtapt. O transporte real por SCM_RIGHTS e o convidado permanecem para a fase 4.
