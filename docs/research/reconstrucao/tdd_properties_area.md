# AET-249 • Plano focal de propriedades

Referência 24b45efe, trechos inalterados na consolidação 630ab7bb. [Leitura e contratos](revisao_properties_area.md). Comando por caso `~/.local/share/aether-context-tools/bin/evidence-run /bin/sh -c 'umask "$1"; shift; exec "$@"' sh "$(umask)" nice -n 15 python3 -B -m unittest tests.reconstrucao.properties_area.PropertiesArea.test_NOME`. rustc independente, Rust 2024, arquivo próprio em temporário privado por invocação, sem Cargo, Android ou dados do usuário.

| Caso | NOME | Prova e limite |
|---|---|---|
| R249-PRP1 | mapping | Contar bytes lidos ao abrir o serial e consultas de metadados. Até 240 bytes após validar arquivo de tamanho exato e uma consulta no contexto. Rejeitar alias e tamanho alterado antes de novo map. Simular falha do primeiro wake após publicação, conferir serial, backup e segundo wake. |
| R249-PRP2 | reader | Uma validação do cabeçalho do snapshot por tentativa. Manter releitura integral do registro com serial, troca de tamanho, valor mutável, dirty, truncamento e ausência. |
| R249-PRP3 | insert | Alocações da cadeia de nós independentes do número de segmentos. Conferir offsets, cabeçalho, leitura de valor longo, ausência de escrita após recusa e controle de espaço. |
| R249-PRP4 | snapshot | Nenhum mapa temporário em atualização ou adição offline. Comparar área inteira com inserção publicada, inclusive bytes não alcançados, limpeza da cauda, comprimento e erros. |
| R249-PRP5 | persistent | Diminuir temporários por registro na escrita. Medir alocações em save real e conferir o arquivo protobuf, decode, truncamento, duplicatas e recusa com temporário preexistente. |
| R249-PRP6 | ready | Nenhuma alocação da carga na interpretação do handshake exclusivo. Conferir resposta, publicação única, recusa, truncamento, comprimentos, falha do publicador e comando desconhecido com UnixStream real. |

Fronteiras simuladas incluem map, unmap, lock e wake. Os pilotos não provam as primitivas Darwin. Falha de wake posterior à escrita não reverte estado. Manter uma releitura para cada tentativa, sem reusar dados de uma tentativa anterior. Nenhuma mudança na política ou chamada indireta do broker.

## Resultados

macOS 27.0 e rustc 1.100.1, alocador System instrumentado no processo do piloto. IDs locais após `run-20261229-`. Cada Red terminou em saída 1 por custo após os controles de comportamento. Todos os Green e Refactor terminaram com saída 0. Não há inferência de ganho de tempo ou memória residente a partir das contagens.

| Caso | Red | Green | Refactor | Diferença observada |
|---|---|---|---|---|
| PRP1 | 004228.Z3Hho6MB | 004421.r2OarAnn | 004445.ptQ5GPTf | 131.072 → 240 bytes de leitura inicial, duas → uma consultas de metadados do contexto dentro de map_context |
| PRP2 | 004230.RywkWKGk | 004425.NjQQIA2P | 004449.c0SEbqRl | duas → uma validações de cabeçalho. Mantidos 131.072 + 96 bytes de leitura para obter o valor |
| PRP3 | 004230.EHX2WuwA | 004426.6Wq3WqoT | 004449.HizmyhZt | 49 nós com valor longo, 50 → 1 alocações e 6 → 1 crescimentos |
| PRP4 | 004234.S4cwCYvw | 004426.wKbLDBVe | 004450.WME20YJP | 3 → 0 mapas simulados nas três operações de tamanho válido |
| PRP5 | 004234.OYaz3HOJ | 004427.MBpxsy9r | 004450.NR08TrLY | 128 registros, 131 → 4 alocações e 396 → 15 crescimentos durante save |
| PRP6 | 004235.QeqxAtXy | 004427.AxlFqKwE | 004451.teaBx7XF | 2 → 0 alocações na chamada de sucesso |

**Aplicação.** validate_area devolve o Metadata da checagem. Publisher::open limita a leitura do serial depois de conferir o tamanho do arquivo inteiro e adquirir exclusividade. map_context ainda compara o serial por identidade. reader::value e find_property chegam ao mesmo find_record com o recorte validado. A releitura não foi removida. O piloto altera bytes, serial ou comprimento entre leituras sem esperar por corrida real de thread. Em PRP1 o erro injetado no primeiro wake deixou o valor e o serial publicados e não suprimiu o segundo wake.

**Montagem.** insert dimensiona a cadeia restante por tokens e escreve os offsets conhecidos ao emitir cada nó. Insertion e plan mantêm link, início e bytes prontos até o commit. Area::add conserva a publicação Release do fim e do link. with_property prepara seu próprio Vec sem mapa, aplicando o mesmo bloco ao adicionar. No Refactor o percurso aproveita o offset do pai já encontrado e a via offline entrega a plan o mesmo recorte de data sem repetir a validação. O dublê File foi tornado público somente no executável do piloto para eliminar aviso de interface privada das primeiras invocações. As asserções permaneceram intactas.

**Outros donos.** Persistent::save limpa o mesmo vetor temporário entre entradas imediatamente após consumir a anterior. Nenhuma retenção adicional entre chamadas de save. Em serve_readiness, matches_text substitui text por comparação após leitura completa no limite de cada campo. Nenhuma alteração em código de comando, timeout, autorização ou publicação de prontidão. Reverter cada recorte se a integração contrariar o contrato. Os testes simulam a fronteira do host sem executar o código Darwin de mapeamento e bloqueio. O handshake usa socket Unix próprio e a persistência grava somente na pasta temporária privada.

**Conferência.** diff --check limpo. Verificação byte a byte contra 24b45efe preservou os testes de area_add, mod, persistent, reader e readiness (prefixos SHA-256 e4ad8da81b58, 43bf03964a46, 29a514f106b2, 58c0ab9cf364, 1f1a8d679c68) e info.rs e service.rs integrais (547334a588c1, 2ad0f3316b82). RTK no estado e resumo Git, Context Mode nas pesquisas, no levantamento de consumidores e na conferência do legado. A mudança de HEAD durante consulta invalidou a verificação de revisão do helper local. Refeita a busca via ctx_search nativo e depois por IDs no índice atualizado. Sem diferença de produto no recorte após o avanço. Leituras diretas das fontes para cobertura integral, edição e conferência dos logs curtos. Sem estimativa de economia a partir de volume indexado. Sincronização central coordenada, sem Cargo, boot, bateria, testes antigos ou validação diferencial neste recorte.
