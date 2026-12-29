# AET-241 · Filtragem e agregação de serviços Binder

Plano anterior ao corte em [revisao_servicos_binder.md](revisao_servicos_binder.md). Manter as APIs e a ordem pública. Recusar tipo desconhecido e campos de identidade ou numéricos necessários inválidos antes de calcular tempo e procurar o nome. Preservar extensões, ordem livre dos campos e since_offer_us opcional. Medir as comparações do nome sem colocar contadores no produto.

Executar `evidence-run /bin/sh -c 'umask "$1"; shift; exec "$@"' sh "$(umask)" nice -n 12 env CARGO_PROFILE_TEST_DEBUG=0 python3 -B -m unittest -v tests.reconstrucao.service_lines.ServiceLines.test_NOME` uma vez por seletor e etapa. SVC1–4 usam BrokerReader com Admin real, Cargo offline locked -j1, diretório privado e filtro Rust exato. SVC5 usa rustc em diretório temporário com o leitor textual extraído, o clean real e contadores nas comparações e chamadas de limpeza.

| R241 | Nome | Prova |
|---|---|---|
| SVC1 | unknown | Ruído, evento futuro, retirada isolada e contador não criam serviço nem mudam o relógio. |
| SVC2 | malformed | Recusa por campo, controle negativo em nome já conhecido, PID, nome e papel, código e duplicação. |
| SVC3 | parity | Comparar texto, arquivo e Focus. Duas fontes sem LF final, reoferta, cliente repetido, papéis com dois-pontos, códigos extremos e quatro categorias. |
| SVC4 | capacity | 1.024 linhas estranhas seguidas de 1.025 nomes válidos e novo uso de um nome retido. |
| SVC5 | search_cost | Ordem inversa, 8.192 ocorrências adicionais do último nome, tamanhos 1, 8 e 1.024. Até 12 comparações por evento em média e no máximo uma limpeza por nome na carga de ofertas. |

## Resultados

f6f38697, macOS 27.0 arm64, rustc 1.100.1 (20ddd0171 2026-11-25). Evidências locais com prefixo `run-20261228-`. Cada Red terminou com 1 pela divergência registrada. Cada Green e Refactor saiu com 0 em execução individual.

| Caso | Red e resultado observado | Green | Refactor |
|---|---|---|---|
| SVC1 | 215644.SBQfSIOu · quatro serviços em vez de um | 215736.JoAx8LfD | 215820.OsSafMDK |
| SVC2 | 215653.GHayj1y0 · primeiro uso sem código criou item e avançou until para 5 | 215746.RuwH4iT7 | 215826.bnOM4ooO |
| SVC3 | 215655.aVoEhO4M · nome bad apareceu a partir de uma retirada | 215748.mtNLYXhi | 215829.Wrlz4g1d |
| SVC4 | 215656.O98mO0c8 · zero das 1.024 ofertas válidas retidas | 215749.oHohZ043 | 215829.N40TXW7m |
| SVC5 | 215658.mjQ7vps5 · 8.912.384 comparações e 9.216 limpezas | 215749.9bgbMcKs | 215830.By42XhPg |

SVC5 no Refactor também instrumentou a materialização da String por inserção. Para 1, 8 e 1.024 nomes distintos, com mais 8.192 repetições do último nome inserido em cada caso, obteve 8.192, 32.789 e 100.342 comparações e respectivamente 1, 8 e 1.024 cópias de nome. Nenhuma chamada a clean nessa carga de ofertas no Refactor. O Green tinha uma limpeza por nome distinto. A primeira falha do Red ocorreu no caso de 1.024 nomes, sem resultados originais dos dois tamanhos menores. A instrumentação conta as chamadas no algoritmo, não tempo ou alocações internas do sistema. Não há ganho universal inferido para busca do primeiro nome em coleção pequena.

## Implementação e limites

* O decodificador privado observation devolve uma ocorrência tipada por empréstimo da linha. Recusa prefixo desconhecido, campos reconhecidos repetidos, tempo ou PID não representáveis, PID não positivo, nome fora do formato do produtor, papel ausente ou que sofreria alteração na limpeza, interesse sem código 1 ou 2 e primeiro uso sem u32 válido. valid_role reconhece o caso ASCII sem alocar e mantém a limpeza como critério de estabilidade fora dele. A ordem dos campos e extensões desconhecidas continuam livres. O campo since_offer_us continua dispensável para a agregação. Uma linha binder-release permanece sem efeito até existir um contrato de geração próprio.
* Services::line só atualiza until após validação. A busca binária usa um vetor temporário de posições da própria coleção, ordenado por nome. Services::parse, Services::read e FocusVersion::read criam cada um seu vetor vazio, sem pré-alocar nomes nem expor o índice em Services. Em cada leitura de dois arquivos o índice abrange ambos. Services::file e record encaminham o mesmo estado sem abrir novamente o arquivo no caminho de Focus. A única cópia persistente do nome é criada na inserção. A posição de chegada em items e a ordem de códigos e clientes são preservadas.
* O teto de 1.024 nomes independe dos tipos rejeitados. Nomes válidos adicionais ainda contribuem para o tempo observado, e os já retidos continuam aceitando dados. O custo adicional de inserir no vetor ordenado é deslocar posições, até 523.776 deslocamentos para 1.024 inserções em ordem inversa. O armazenamento útil chega a 8 KiB em 64 bits sem contar folga do alocador. Buscas de papéis, clientes e códigos seguem lineares. O custo do índice não foi convertido em ganho de tempo ou de memória global.
* Preservados Service::{usage,idle,codes}, Use::name, Services::{published,count}, Ownership, Methods, os tipos públicos, broker_lines, o filtro inicial de bytes e a leitura conjunta com Scene. As fontes da interface e do dashboard não foram alteradas. Este recorte não estabelece a vida do serviço, a correção de caches por ID do dashboard, nem uma gramática que substitua os inventários diferenciais. Não houve execução dos testes legados, do Studio ou de bateria. Sem configuração nova para Settings.
* Reversão seletiva possível trocando apenas a busca pelo percurso linear e mantendo a decodificação antes de qualquer alteração de estado. A manutenção das asserções de SVC5 exige justificar regressão de custo. O registro de roteamento RTK e Context Mode está no plano de investigação associado.
