# AET-241 · Operações ZIP em arquivos próprios

Base 58a3a4a5. [Grafo e decisões](revisao_zip.md). Antes de alterar a produção, executar cada seletor novo isolado. Instrumentação fora do produto. A fixture usa zipfile Python, Rust no modo 2024, miniz_oxide e adler2 nas versões do lock, temporário privado, Cargo offline em série. Nenhum APK pessoal ou sessão Android.

| ID | Critério e controles |
| --- | --- |
| R241-ZIP1 | Com 128 entradas ordenadas, no máximo 128 nomes, um conjunto e o vetor. Mesmo conteúdo e ordem por arquivo e por bytes, incluindo diretório invertido. Rejeitar duplicata, nome local divergente e sobreposição efetiva. |
| R241-ZIP2 | Diretório mínimo com contagem impossível não reserva dezenas de milhares de entradas. Preservar erro na primeira estrutura truncada e controles de zero entradas e sentinela. |
| R241-ZIP3 | Em leitura por descritor, entrada de 32 KiB deve caber sem crescimento do vetor. Preservar conteúdo Stored e DEFLATE, limite, CRC, última leitura e arquivo truncado depois da abertura. Comparar também fluxo e leitura por bytes. |
| R241-ZIP4 | Uma localização em cada visita a resources.arsc, inclusive ausência, Stored, DEFLATE, CRC incorreto e limite. Contar entradas na busca real. Simular apenas o mapa do host. Preservar consulta fresca entre visitas e validação antes do callback. |

Reverter o recorte afetado em caso de erro de conteúdo, perda de limite ou diferença de classificação não prevista. Comparar operações e reservas locais, sem converter em tempos de abertura nem extrapolar para inicialização do Android.
## Resultado em 29/12/2026

macOS 27 arm64, rustc 1.100.1, Python 3.11, miniz_oxide 0.9.1 e adler2 2.0.1. Reproduzir uma linha com `python3 -B -m unittest tests.reconstrucao.zip_reader.ZipReader.test_directory` e substituir o método pela coluna correspondente. Cada caso constrói seu binário offline em pasta temporária própria. Prefixo de evidência `run-20261229-`. Red saiu com 1, demais com zero.

| Caso | Método | Red | Green | Refactor |
| --- | --- | --- | --- | --- |
| ZIP1 | test_directory | 002558.a7Ne0GyV | 002724.MivgaB0k | 002833.XLuzTUsr |
| ZIP2 | test_count | 002606.X4tQf4dU | 002730.UZpQtrH5 | 002837.uAegZmPa |
| ZIP3 | test_buffer | 002611.15XYYL16 | 002731.ogbFk1oG | 002839.S0bRz0UB |
| ZIP4 | test_preview | 002627.HYrx2ES6 | 002735.DchnLQ3S | 002842.IPBmbqpB |

- ZIP1. Alocações em memória 259 → 130, por descritor 261 → 132. Manter nomes no conjunto emprestados do diretório e dispensar vetor ordenado se os intervalos já provam disjunção. Ordem invertida, duplicata, divergência e sobreposição exercitadas.
- ZIP2. Com 65534 entradas declaradas em diretório vazio, três alocações passaram a uma para o diagnóstico de truncamento. A reserva é limitada pelo número possível de cabeçalhos fixos. O sentinela continua recusado.
- ZIP3. Por entrada de 32 KiB, onze crescimentos para zero em Stored e em DEFLATE. Reserva limitada a 64 KiB, com espaço para a leitura de EOF quando a entrada é menor que a janela. Sem prometer zero crescimento acima dela. Arquivo truncado após abertura e CRC inválido falharam conforme esperado.
- ZIP4. Ausência, Stored, DEFLATE, CRC inválido e limite passaram de 2, 1, 2, 1, 1 para 1, 1, 1, 1, 1 localizações. O piloto inicial 002614.J7bDreal forneceu limite positivo de cinco bytes, menor que os sete comprimidos. A correção para 16 apenas nesse positivo precedeu o Red válido. Permanecem cinco bytes de saída e o negativo com teto quatro. O dublê copia por descritor, não mede mmap. A observação de mudança de comprimento antes de mapear agora encerra a prévia em erro em vez de consultar novamente outra versão. Ver o controle posterior ZIP5 abaixo.

Formato 002731.GM4SvF6N revelou divergências, corrigidas em 002829.ZL33sfLj. A estrutura Preview mantém o descritor emprestado, deslocamento e tamanhos juntos só entre a localização e o uso. `peek_stored_span` permanece disponível e `peek` consome a mesma representação. Os testes preexistentes ficaram intocados. Não houve medição de tempo, boot ou caso diferencial.
### Controle de regressão complementar ZIP5

`test_changed_size` foi adicionado depois do corte de ZIP4. Não conta como Red prévio à implementação. Reproduzir com a mesma invocação e o seletor R241-ZIP5. O piloto reescreve o mesmo inode com outro ZIP válido antes da consulta de tamanho do adaptador. Em diretório temporário com `src/shared/codecs/zip/*.rs` e `inspection/file.rs` extraídos de 58a3a4a5 via git show e os mesmos módulos auxiliares e Cargo.lock, 003133.4KV3osoa falhou com duas buscas e uma visita. Na árvore atual 003136.vWbUCaB5 passou com uma busca e zero visitas. Uma nova chamada explícita ao mesmo descritor lê a versão atual. Não foi exercitada reescrita de mesmo tamanho ou alteração durante o mapa.
