# AET-165 · Confirmação por oferta no Inspector

Plano antes do Red em 69f44fd0. [Revisão da origem](revisao_consumo_retirada.md). Executar R165-OR1 a OR6 na ordem sources, ordinals, partial, window, publication, cost. Os testes extraem o coletor atual com a biblioteca Admin de produção em projeto local temporário. Os dados representam um encerramento QuickCore e apenas as linhas descritas na prova do produtor. O consumidor deve preservar APIs de uso e autorização. Em arquivo antigo nenhum resultado de confirmação é inferido. A apresentação depende da sentinela terminal do produtor acordada na revisão.

## Provas em sequência

macOS 27 arm64, Python 3.11.6, rustc 1.100.1. Cada chamada passa pela fixture [BrokerReader](../../../tests/reconstrucao/broker_reader.py), Cargo offline --locked -j1 com o mesmo target e exatamente um teste de [offer_report.py](../../../tests/reconstrucao/offer_report.py). A função cria uma raiz de trabalho privada, com a biblioteca Admin de produção e o Collector extraído sem as provas existentes. Comandos individuais de cada rodada.

```sh
~/.local/share/aether-context-tools/bin/evidence-run /bin/sh -ec 'umask 022; exec nice -n 12 python3 -B -m unittest -v tests.reconstrucao.offer_report.OfferReport.test_sources'
~/.local/share/aether-context-tools/bin/evidence-run /bin/sh -ec 'umask 022; exec nice -n 12 python3 -B -m unittest -v tests.reconstrucao.offer_report.OfferReport.test_ordinals'
~/.local/share/aether-context-tools/bin/evidence-run /bin/sh -ec 'umask 022; exec nice -n 12 python3 -B -m unittest -v tests.reconstrucao.offer_report.OfferReport.test_partial'
~/.local/share/aether-context-tools/bin/evidence-run /bin/sh -ec 'umask 022; exec nice -n 12 python3 -B -m unittest -v tests.reconstrucao.offer_report.OfferReport.test_window'
~/.local/share/aether-context-tools/bin/evidence-run /bin/sh -ec 'umask 022; exec nice -n 12 python3 -B -m unittest -v tests.reconstrucao.offer_report.OfferReport.test_publication'
~/.local/share/aether-context-tools/bin/evidence-run /bin/sh -ec 'umask 022; exec nice -n 12 python3 -B -m unittest -v tests.reconstrucao.offer_report.OfferReport.test_cost'
```

Identificadores locais após `run-20261228-`. Mantidos inclusive os erros de compilação. A primeira tentativa de cada piloto apontou ausência da API (E0432/E0599). A segunda, com a superfície mínima e confirmação vazia, detectou conflito de nome com o campo das versões publicadas do aplicativo (E0124/E0062). Corrigido o nome para offer_report antes de iniciar a lógica. Somente as asserções após essa correção contam como Red comportamental.

| Caso | API ausente · 1 | Colisão · 1 | Red comportamental · 1 | Green · 0 | Refactor · 0 |
| --- | --- | --- | --- | --- | --- |
| OR1 | 221726.rGfviyq3 | 221755.sTHXOjQc | 221845.XARLDj7I | 221946.FCl1c252 | 222155.7maHPVVS |
| OR2 | 221729.ZFjDxvIn | 221811.ONURdTdt | 221851.Y7iirO5i | 221955.t6BrIecB | 222211.Bkmg6JRH |
| OR3 | 221729.eD4yWw4G | 221812.aQQwlbDZ | 221854.CxAhr8Oo | 221956.o97hq5uP | 222214.dJ23mu5O |
| OR4 | 221730.1eqT8C8b | 221813.frDEXlRN | 221856.YcV5Go8m | 221958.mqpIGge9 | 222217.9E7lB7Ke |
| OR5 | 221730.iN9XvECW | 221814.Hqxhilbf | 221858.3QhaPw8D | 222027.3BpRgZwM | 222219.2tZEZaV8 |
| OR6 | 221731.QnybzPDD | 221814.O2TXCzVy | 221900.kbtdYN3m | 222002.f8B1e15G | 222222.GUjLlahX |

OR2 adicional falhou em 222055.jmh1ia8S e passou em 222121.wFxlOY2D e no Refactor. Cobriu extensão da oferta, sinais, zeros à esquerda e relógio de uso posterior à confirmação. OR1 e OR4 falharam originalmente por ausência de confirmação válida. OR2, OR3 e OR6 não obtinham as evidências parciais. OR5 não publicava nova observação ao terminar a sessão com broker inalterado. Um unittest por comando confirmado, sem executar legado.

## Decisões por método

- interfaces/admin/src/services.rs:68–85. OfferReport::eligible exige sessão finalizada QuickCore sem falha e sem evento final marcado como cortado. verified indica coincidência das contagens da fonte terminada. partial preserva a declaração explícita de cobertura incompleta. offers filtra pela posição original da tabela da mesma leitura, inclusive sob reoferta. Usar o resultado apenas com o Focus entregue junto.
- ReleaseLog::accept e release, linhas 104–201. O contador avança inclusive nas reofertas acima de 1.024. Só as primeiras 1.024 posições guardam índice, PID, ordinal e tempos. Uma confirmação acessa diretamente sua posição e compara nome e PID. Exige ordem de confirmação crescente, sem compactar lacunas, tempo monotônico, prova exata e fechamento único. Um erro torna o resultado inconclusivo. O marcador unconfirmed aceita pares positivos, inclusive em caso de capacidade esgotada. Ausência de prova não distingue testemunha indisponível de retenção real. O limite de 32 MiB e o tamanho mínimo da linha mantêm o contador dentro de u64.
- FocusVersion::probe, read_with_releases e read_inputs em 205–304. Reutilizam a mesma abertura com versão do descritor, quantidade de bytes consumida, checagem final e o mesmo JSON do regime. O primeiro membro de BROKER_LOGS é authority.stderr e isso importa para o limite inferior de tempo de uso. Apenas essa fonte alimenta as confirmações. A segunda alimenta uso e composição. Não mudar essa ordem sem separar a referência temporal. Leitura de fragmento, linha final sem LF, arquivo excedente, link e troca não validam o relatório. O arquivo antigo continua oferecendo uso.
- Services::record e line em 403–461 devolvem a posição já localizada para ofertas válidas. observation e decimal em 465–540 distinguem campos de oferta do emissor das extensões aceitas para uso. A linha de confirmação não entra no parser de uso nem altera o índice. O relógio agregado de uso, o significado de Service::offer e as APIs públicas existentes permanecem. OR6 com 1.025 ofertas do mesmo nome confirmou 1.024 posições, um nome e until igual a um. A prova controla cardinalidade e o fluxo do parser, sem cronômetro nem medidor de alocações.
- interfaces/studio/src/collect.rs:832–895. clear_focus e focus retiram e publicam o conjunto com Arc na mesma mudança. A elegibilidade integra a chave mesmo com broker idêntico. Um segundo turno estável compartilha o resultado. Graphics mantém a projeção de quadros sem relatório. Studio::acquire solta o relatório na troca de turno. service_map e service_detail em pages/services.rs:47–161,222–281 propagam o índice anterior ao filtro, mostram até 24 ofertas da autoridade do serviço selecionado e sinalizam corte e parcialidade. Um único filtro sobre no máximo 1.024 posições no detalhe. Nenhuma leitura de arquivo no desenho.
- O horário é limite superior observado no relógio do broker. A conclusão se limita à ausência de referências fortes naquela testemunha. Não há confirmação de revogação do serviço, entrega de morte ou data exata. O marcador confere contagens e ordem, sem autenticar conteúdo reescrito consistentemente. OR5 inclui controle estrutural da página. A compilação de Studio e a integração com o emissor real têm evidências separadas do agente principal. Nenhuma suíte integrada ou medida de desempenho foi realizada nesta unidade.

A retomada utilizou daily/RTK para resumos Git e o índice de mesma árvore. Uma busca ampla foi interrompida pelo limite de apresentação da saída e outra detectou troca de HEAD. O status confirmou 4.040 fontes atualizadas em 69f44fd0, com nova consulta dirigida. Processamento de fontes, símbolos e logs via ctx_execute e leitura direta em regiões de edição. Sem inferir economia de tokens da cobertura do índice.

### Complemento OR7 · plano

A revisão cruzada encontrou tolerância de split_ascii_whitespace a espaços extras, CR e tabulação mesmo na trilha que exige forma canônica. Cobrir as variações com a mesma linha de uso e dois resultados independentes. A API de uso continua reconhecendo a oferta. O relatório de liberação exige delimitadores exatos. Manter passagem única sobre os campos, sem construir uma segunda String. Verificar também que nomes inválidos e ordinais inválidos continuam recusados.

OR7 Red 222517.vpzWUlj5 com espaço extra em us, Green 222538.miYypmsT e Refactor 222624.ZZDhJfEc com OR2 222643.xIyDqKN8. Verificar a posição dos separadores a cada campo e o tamanho total, aproveitando parse para validar os dígitos. canonical_prefix rejeita apenas prefixos não canônicos antes do parse. Nada de alocar ou rever todos os bytes do número em uma segunda validação. Os exemplos com separadores históricos continuam visíveis para uso e não autorizam confirmação. A elegibilidade é revalidada em Admin porque a chave local de Studio não substitui a fronteira do leitor.

[END6](tdd_binder_release.md) novamente verde 222650.0wgNpsHS após OR7 e WIRE4–5. Idem FS4 222655.ldFbj6QQ, FOC5 222701.3aCe6xSM, SEL3 222706.jgtmrxl9, LOG1 222706.BKObmOLv, SVC3 222707.dnF0K6t1, SVC5 222708.sI8LW27U, OBS1 222709.VaG1OvZM e WIRE2 222711.qjegZ370. PATH6 222705.rTesQUCa tentou compilar OfferReport com a sessão mínima porque o extrator de FOCUS_FILES incluía tudo até impl FocusVersion. Delimitar no fim do array sem tocar nas asserções. PATH6, depois PATH1–5 verdes 222736.akaqlEeE, 222740.ADVxXhFq, 222742.XzdsFsfq, 222746.dljYjazt, 222750.dArXOmjc e 222758.eAp4Sdi6. Prefixo run-20261228-. Checks offline locked -j1 com avisos na CLI com keystore,telemetry,rust-window 222808.uX04ybA3 e sem defaults 222829.nF48sgY1. Studio 222840.UNCbQbGu compilou em modo check. Sem ensaio gráfico.
