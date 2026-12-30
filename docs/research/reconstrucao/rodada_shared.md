# AET-241 · Arquivos 51–67

## 65–67 · Leitores little-endian

Base `31ba87f8`. A fila `wave2/arquivos.queue.tsv` (SHA-256 conferido, prefixo `07df94128cbf`) coincide com [little_endian.rs](../../../src/shared/codecs/binary/little_endian.rs) nas três linhas. O item 68 já pertence a outro arquivo. O grafo `fb786bdd` está dois commits atrás. Nenhum dos cinco arquivos Rust alterados cita esses leitores ou o módulo e o diff Rust não contém os identificadores. Reconfirmar as relações no recibo atualizado antes do fechamento.

Cada ocorrência textual em `src` conta uma expressão de chamada explícita, exceto as definições. Inclui testes e não mede frequência dinâmica. O impacto apresenta os nós por profundidade ascendente no GitNexus com testes, iniciando nos chamadores diretos. Um chamador pode ler vários campos.

| ID | Método e linha | Expressões / arquivos | Impacto 1 / 2 / 3 | Frequência, custo e decisão |
|---|---|---|---|---|
| 65 | u16_at 4 | 46 / 8 | 20 / 21 / 25 | Uma leitura de 2 bytes por campo, O(1). Em ZIP, directory.rs:107 lê comprimentos por deslocamento. Manter a largura e deixar a conversão para usize no consumidor. |
| 66 | u32_at 8 | 67 / 10 | 34 / 26 / 24 | Uma leitura de 4 bytes por campo, O(1). Em directory.rs:72 os dois acessos recuperam tamanho e início em posições diferentes. Preservar ambos e reutilizar o leitor em AXML (axml.rs:143). |
| 67 | u64_at 12 | 31 / 5 | 10 / 11 / 12 | Uma leitura de 8 bytes por campo, O(1). Em aligned.rs:38 e 43 há um deslocamento da tabela ELF e uma leitura de alinhamento por segmento elegível visitado. Manter a política de iteração no leitor ELF. |

Os três métodos trabalham em fatias previamente verificadas pelo chamador. Cada um converte uma largura fixa sem alocação de heap. A estrutura repetida seleciona tipos de retorno diferentes. Manter as funções em shared, sem despacho, estado compartilhado, serviço no Core ou configuração no Settings. Não há trabalho independente suficiente dentro de uma leitura para introduzir paralelismo. Nenhuma delas emite logs ou mede tempo. Caso surja uma hipótese de custo, medir o parser por documento e contar campos fora da leitura individual.

Não foi identificada mudança funcional para TDD nesta etapa. Qualquer consolidação futura deve primeiro provar a leitura em deslocamento não nulo, bytes assimétricos e campo encerrado no último byte, além de preservar nos consumidores a recusa de entradas truncadas antes da leitura. Não há resultado de execução ou revisão independente atribuído a esta seção.

## 51–64 · Acumuladores e representação de resumos

Revisão funcional em `0838045c`. A fila local `wave2/arquivos.queue.tsv` foi lida após conferir o conteúdo descompactado com o hash do catálogo. Os IDs seguem a ordem original. Em [checksum.rs](../../../src/shared/algorithms/checksum.rs) as linhas coincidem. Em [digest.rs](../../../src/shared/algorithms/digest.rs), os itens 60–64 passaram de 20, 27, 46, 54 e 67 para 17, 36, 55, 63 e 76. O vínculo usa arquivo, tipo e nome.

## Frequência e custo por operação

G conta chamadores distintos por arestas CALLS do GitNexus, incluindo testes. A frequência é condicional ao uso pelo consumidor. N representa bytes processados, D bytes a representar e K textos candidatos. Tempos e frequências em produção permanecem sem medição.

| ID | Método e linha atual | G | Frequência e custo | Reuso e decisão |
|---|---|---:|---|---|
| 51 | Crc32::new 28 | 4 | Uma vez por acumulador, constante | Manter inicialização local inclusive nos fluxos ZIP e LZIP |
| 52 | Crc32::update 31 | 6 | Por trecho, N consultas à tabela constante de 256 entradas | O estado anterior alimenta o próximo byte. Reusar o mesmo acumulador |
| 53 | Crc32::finish 36 | 5 | Ao obter o resultado, complemento constante | Sem segunda varredura |
| 54 | crc32 42 | 4 | Uma passagem por fatia, O(N) | Reúne 51–53. Preservar a entrada por fatia dos leitores ZIP |
| 55 | Adler32::new 60 | 0 | Uma vez por acumulador, três campos constantes | Estado próprio usado em DEX. Corrigir a interpretação de G abaixo |
| 56 | Adler32::update 67 | 3 | Por trecho, O(N), redução a cada 5.552 bytes acumulados | Preservar a contagem entre chamadas |
| 57 | Adler32::finish 83 | 2 | Duas reduções e composição por resultado, constante | Inclui o trecho residual sem reler a entrada |
| 58 | sha256_hex 6 | 42 | Uma passagem por fatia e 64 caracteres, O(N + 1) | Reusa sha2 e 61. A entrada já está em memória |
| 59 | sha256_stream_hex 11 | 3 | Uma leitura sequencial via 60 e conversão só no sucesso | Manter para commit_session, resolve_locked_with_preverified e stream_base |
| 60 | sha256_stream 17 | 3 | Uma chamada a 64, retorna 32 bytes | verified_code recebe bytes diretamente. Preservar InvalidData para excesso |
| 61 | digest_hex 36 | 9 | Por conversão, reserva 2D bytes, escreve via append_hex e valida UTF-8, O(D) | Buffer reaproveitado na String. Manter a representação textual |
| 62 | sha256_matches 55 | 1 | Por verificação com keystore, um candidato | Encaminha a 63 por fatia unitária sem copiar texto |
| 63 | sha256_matches_any 63 | 4 | Por fluxo, uma passagem e, para tamanho válido, uma conversão e até K comparações de até 64 bytes | Sem releitura por candidato. Manter a comparação textual exata e a propagação de erro |
| 64 | bounded_digest 76 | 2 | Por fluxo, buffer de 64 KiB, até limite + 1 bytes lidos. Leituras curtas e interrupções afetam o número de chamadas | Centraliza a leitura de 60 e 63. Preservar EOF, intervalo inclusivo, nova tentativa em Interrupted e demais erros |

## Consumidores e divergências

O impacto ascendente de `crc32` alcançou 4, 21 e 8 nós nas três profundidades. O de `bounded_digest` alcançou 2, 6 e 6. São relações estáticas. Os dois caminhos de 64 diferenciam retorno booleano de erro de tamanho. Fundi-los eliminaria essa distinção.

Na consulta de construtores, G atribuiu `adler32` e `adler32_matches_reference_values` a 51. A fonte de checksum nas linhas 93 e 119 chama 55. Em `src`, a conferência textual encontrou sete chamadas explícitas de 51 e três de 55, incluindo testes. Para 51, há três em lzip.rs (471, 738, 850), uma em extraction.rs (86), uma em file.rs (88) e duas em checksum.rs (43, 106). Para 55, soma-se dex.rs (27). Manter em aberto a reconciliação de consumidores do grafo e do recibo anterior.

O original local `wave2/arquivos.handoffs.tsv` (SHA-256 conferido, prefixo `0a35aa54a01d`) não contém linhas com `shared/algorithms/`. Isso não comprova ausência de consumidores anteriores. Os caminhos externos ao arquivo dos acumuladores são relativos a `src/shared/codecs` para lzip.rs e zip/{extraction,file}.rs e a `src/subsystems/android/package` para dex.rs.

## Plano e controles

Para todos os IDs, manter em shared. São operações sobre bytes, estado local ou Read. A seleção de artefatos, intervalos e valores esperados cabe ao consumidor. Nenhum método exige política ou ciclo de vida no Core, novo serviço QGK ou configuração no Settings. Manter a ordem dentro de cada fluxo. Somente o consumidor pode decidir sobre concorrência entre artefatos independentes considerando memória e E/S.

Não há log nem cronômetro nesses métodos. Se houver hipótese de custo no consumidor, medir tempo total por artefato, bytes, chamadas de leitura e resultado, separando entrada em memória e fluxo. Evitar registro por byte ou bloco. Não há medição que justifique cache, paralelismo interno ou troca de implementação nesta rodada.

Preservar controles de referência e fragmentação para ambos os acumuladores, igualdade entre bytes e texto, limite exato, excesso de um byte, tamanho mínimo, último byte alterado, interrupções e erro de leitura. Distinguir casos condicionados a keystore. A execução focal, o relatório incremental dos [requisitos](requisitos.md), o confronto histórico e a revisão independente precisam de recibos próprios antes do encerramento. Esta análise não altera runtime, fila ou critérios.
