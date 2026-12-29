# AET-249 · Reconstrução de Bundle e leituras compartilhadas

Plano anterior à execução. Base [revisão por método](revisao_bundle.md) e [controles de posse](tdd_wire_objects.md). A unidade não altera rotas, ABI, Settings, direitos de concessão ou retenção nativa. Os únicos alvos de produção previstos após autorização são `src/subsystems/android/binder/bundle.rs` e `src/subsystems/android/activity/authority/accounts/choice.rs`, neste último apenas Accepts::read. Testes legados congelados.

## Instrumento

```sh
~/.local/share/aether-context-tools/bin/evidence-run /bin/sh -c 'umask "$1"; shift; exec "$@"' sh "$(umask)" python3 -B -m unittest tests.reconstrucao.bundle.BundleCost.MÉTODO
```

Um seletor por processo e janela coordenada. O arquivo `tests/reconstrucao/bundle.py` usa pilot com rustc edition 2024 em diretório temporário. Wire e Kept vêm dos módulos reais. Bundle é incluído em memória com acesso de prova ao endereço do corpo e, conforme o caso, contador em spans ou nas comparações de chaves. A fixture usa a constante de limite do Parcel e o alocador instrumentado de WIRE1. Não recebe dados pessoais.

Os pilotos BND1 a BND3 registram chamadas de alocação e realocação, além do volume solicitado em blocos com pelo menos 16 KiB. Uma expansão contribui só com o acréscimo, uma redução contribui com zero. Isso identifica armazenamento intermediário grande, sem contar instruções de cópia, RSS ou tempo. A reserva final pode exceder o tamanho ocupado. Os blocos opacos têm 20 KiB e a contagem não inclui a preparação nem a montagem do resultado esperado. O custo da leitura de uma chave pequena não é confundido com uma cópia do corpo. Para determinar cópias também verificar as chamadas de extensão e se o corpo original foi reutilizado.

## Seletores e critérios

| ID | Método | Hipótese anterior à mudança |
|---|---|---|
| R249-BND1 | test_rebuild | O volume de alocação grande em with excede uma vez e meia o resultado devido a to_vec por intervalo e nova cópia na montagem. |
| R249-BND2 | test_fill | filled clona o corpo antes de descobrir que todas as chaves já existem. A saída deve conservar a mesma alocação com zero crescimento grande. |
| R249-BND3 | test_metadata | without_pictures passa por vários destinos grandes. Uma saída com tamanhos corrigidos ao final deve ficar dentro de uma vez e meia o tamanho final na fixture mista. |
| R249-BND4 | test_choice | Duas visitas a spans(true) em Accepts::read com e sem a chave de opções devem passar a uma. |
| R249-BND5 | test_unique | Diagnóstico de custo e precedência, sem alteração de produto prevista. Comparar o algoritmo real a um modelo com índices ordenados. |

### BND1 · Intervalos e retenção

Criar uma mensagem de seis entradas, com dois handles de mesmo valor em posições distintas, um nó e um null listado. Remover uma chave textual, trocar o tipo de outra e inserir uma terceira. A ordem de BB antes de Aa deve permanecer por empate de hash Java, apesar da ordem lexicográfica inversa. Comparar o corpo completo com bytes compostos na ordem esperada e transladar todas as posições. A reconstrução não herda Kept, só publica null antes de manter suas próprias referências. A mensagem anterior libera as duas ocorrências ao último descarte. A remoção das entradas retira suas posições. Entrada a remover com comprimento inválido deve produzir InvalidData antes de uma adição Unsupported.

Proposta de conservar uma lista de intervalos emprestados e adições até a classificação estável por hash. Emitir diretamente os bytes no destino e recolher posições por categoria sem vetores locais por entrada. Não assumir ordenação prévia das posições. A verificação de tipos permitidos nas adições deve continuar posterior à validação de todo o corpo original. Uma solução que evite apenas o Vec por intervalo mas multiplique a memória de reserva proporcionalmente ao corpo descartado requer revisão. Reverter só with se o corpo, a ordem, a retenção ou as recusas divergirem.

### BND2 · Preenchimento

Verificar identidade da alocação e bytes de uma mensagem com handle retido quando a única chave recebida já existe. Depois acrescentar duas ocorrências de chave nova, preservando a regra de consultar apenas o conjunto original para decidir conflito. A posição original e a referência devem sobreviver até o último descarte. Cobrir objeto no doador, receptor malformado com doador vazio, doador malformado com receptor válido, transferência opaca com receptor vazio e limite de 512.

Proposta de validar os dois conjuntos na ordem atual e somente copiar o corpo ao encontrar uma nova chave. Uma falta de adições não dispensa a validação. Preservar a saída antecipada para receptor vazio depois da proibição de objetos no doador. Reversão local a filled.

### BND3 · Metadados

Exigir bytes exatos para ausência, envelope vazio, corpo de contagem zero, somente imagens e mistura de texto, classe desconhecida grande, comprimento não alinhado e nome de classe ilegível. Manter o filtro atual em parcelable, lista e mapa, o sufixo integral, a reescrita da presença não zero no caso reconstruído, a recusa de resto mal alinhado e o segundo processamento idêntico. Verificar Unsupported para tipo desconhecido e InvalidData para tamanho ou texto malformado. Não chamar o filtro antecipadamente no serviço de mídia. O piloto chama apenas a função de Bundle, sem provar notificações desse serviço.

Proposta de uma única saída com presença, espaço para tamanho, magic e espaço para contagem. Acrescentar uma vez cada intervalo preservado e corrigir os dois valores sem confundir contagem zero escrita em quatro bytes com envelope de comprimento zero. Evitar reserva proporcional às imagens que serão excluídas. Reversão local a without_pictures.

### BND4 · Opções sem regra de conta no codec

O piloto usa o trecho real de Accepts, account e Accepts::read com Key e Intent mínimos. Exige as restrições de contas e tipos, seleção, tipo de token, recursos solicitados e opções. A primeira ocorrência da chave vale mesmo nula. Validar tipo errado, corpo truncado, objeto apenas fora do intervalo, objeto dentro dele e presença simultânea de filtro inválido e objeto interno. Nesse último caso InvalidData do filtro deve preceder Unsupported do objeto. A contagem termina antes de examinar as entradas da mensagem filha.

Compartilhar o resultado único de spans(true). Os campos de Entry são privados e a autoridade não deve ganhar acesso aos offsets brutos ou decidir como reconstruir o filho. Uma visão com projeção de valores e leitura diferida do filho é aceitável se mantiver o mesmo corpo emprestado e não duplicar dados. Alternativa menor é um visitante genérico no Bundle que registra o primeiro intervalo relevante e processa os valores presentes em ordem. Só após o sucesso dos filtros confere objetos naquele intervalo e abre o filho. A chave concreta e a seleção ficam em Accepts::read. Nenhuma política de conta entra em Bundle. Reversão coordenada dos dois métodos.

### BND5 · Medir antes de introduzir índice

Conte as comparações de nomes no read escalar para 0, 1, 2, 8 e 512 chaves com prefixo comum em duas ordens. Um modelo sobre chaves já decodificadas ordena índices sem duplicar strings e informa comparações, deslocamentos e alocações adicionais. O custo de ler os bytes do Bundle não faz parte do modelo. Comparar separadamente a ordem mantida para BB e Aa, chave repetida com tipo desconhecido antes ou depois da repetição, limite excedido e sobra de dados. A leitura do valor precede a decisão sobre duplicata, que por sua vez precede a próxima entrada. Não deduzir vantagem no produto apenas de menos comparações. Sem mudança de read, sem Green artificial e sem índice enquanto não houver decisão baseada nos resultados.

## Execução em 28/12/2026

macOS 27.0, rustc 1.100.1 (20ddd0171 2026-11-25), edição 2024. Prefixo local `run-20261228-`. Cada invocação selecionou exatamente um piloto. As quatro falhas iniciais ocorreram nos limites de custo depois dos controles funcionais. A prova diagnóstica independente foi executada uma vez sobre a função de leitura original.

| Caso | Red, saída 1 | Green, saída 0 | Refactor, saída 0 |
|---|---|---|---|
| R249-BND1 | 223354.GknzqdYj | 223501.DX24eEL8 | 223544.zbM1AeXR |
| R249-BND2 | 223357.8I6nPTYR | 223504.QyzJicXc | 223547.xCRZIdQ2 |
| R249-BND3 | 223358.KviEwUNM | 223507.TuGZzNWU | 223548.LfMzrgeo |
| R249-BND4 | 223400.wS7zfXFL | 223507.zvHFMVZn | 223549.FdUFejhz |

| Caso | Crescimento em blocos grandes, bytes | Alocações e realocações, todos os tamanhos | Resultado funcional |
|---|---|---|---|
| BND1 | 164.036 → 82.032 | (22, 12) → (14, 7) | 82.040 bytes com envelope externo, ordem e objetos preservados |
| BND2 | 20.504 → 0 | (5, 0) → (4, 0) | Mesmo endereço do corpo quando todas as chaves são ocultadas |
| BND3 | 102.752 → 20.588 | (12, 7) → (11, 1) | 20.588 bytes finais, sem figuras, sufixo intacto |
| BND4 | Não medido | Não medido | 2 → 1 análises de intervalos externos, com e sem opções |

### Decisões após o Green

- Em `PrivateExtras::with` (525), os intervalos originais seguem para a ordenação estável. A chamada final copia uma vez cada intervalo. Antes havia uma cópia por to_vec e outra no destino. As adições continuam usando seu próprio Writer. O helper local relocate (528) trata as duas tabelas sem coleções intermediárias por entrada. Permanece uma busca linear por tabela para cada entrada retida. O objetivo medido foi reduzir cópias e alocações.
- Em `filled` (347), a criação da cópia ficou condicionada à primeira chave nova. O receptor não vazio ainda exige validação dos dois corpos antes do retorno. A autorização de recebimento de objetos continua antes de qualquer transferência.
- Em `without_pictures` (220), a saída é reservada uma vez após conhecer o tamanho exato. A lista de intervalos removidos permite escrever as partes preservadas diretamente. A versão anterior copiava para entries, depois para bundle e por fim para whole. O tamanho final agora é conhecido sem preenchimento posterior. Os intervalos ocupam memória proporcional ao número de imagens removidas. A ordem de validação no serviço não mudou.
- Em `visit_with_inner` (476), um visitante genérico consome apenas valores presentes do mesmo resultado de spans. Um único intervalo identifica a primeira ocorrência da chave, inclusive se nula. A recusa por objetos continua depois dos erros do visitante. Uma visão sem callback exigiria expor um novo tipo com estado diferido e vinculá-lo ao corpo original, ou resolver o filho antes dos filtros. O visitante mantém privados os intervalos e a autoridade conserva a seleção, o nome da chave e as regras de conta em `Accepts::read` (55–84). A releitura da chave e do cabeçalho da entrada selecionada permanece para abrir apenas aquela subfatia sem posições.

### Diagnóstico R249-BND5

Evidência `223402.ftm6Bihu`, saída 0. O modelo de índice é calculado sobre o vetor pronto e custa uma alocação adicional para toda entrada não vazia. As comparações contam chaves e não caracteres. A ordem inversa força deslocamentos de índices sem copiar as strings.

| Chaves | Comparações em read | Comparações no modelo | Deslocamentos crescentes | Deslocamentos inversos |
|---|---|---|---|---|
| 0 | 0 | 0 | 0 | 0 |
| 1 | 0 | 0 | 0 | 0 |
| 2 | 1 | 1 | 0 | 1 |
| 8 | 28 | 21 | 0 | 28 |
| 512 | 130.816 | 4.599 | 0 | 130.816 |

Decisão de manter `bundle::read`. O modelo reduz comparações no limite, acrescenta memória e preserva trabalho quadrático no caso inverso. Não houve medição da distribuição de tamanhos ou latência em produção. Reabrir somente com evidência representativa e controle de precedência de erros.

### Preservação

SHA-256 idênticos antes e depois. Desde o primeiro cfg(test) até o fim de bundle.rs, `fc5d68f43603ae9dcf7839df830477367e1160e8f2e238decd24ba2b5faa5d46`. Em accounts/choice.rs, prefixo anterior a Accepts::read concatenado ao sufixo a partir de is_screen, `ecdd11d9b774ba9b6dac85c5261b52fe103f4e65461b2fc0191ca809a127e56e`. Sem execução de legado, Cargo, bateria ou diferencial. Os resultados descrevem os pilotos isolados, sem estimativa de desempenho global.
