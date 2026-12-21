# G11.10d · Extração de pacotes Vorbis por descritor limitado

20/12/2026, Pós-M06 C. Investigação offline autorizada após [identidade lógica G11.10c](identidade-logica.md#referência-explícita-do-build-93). A [leitura anterior](leitura_host.md) demonstrou PCM por `ExtAudioFile` e eventos MIDI; a [origem e conteúdo dos assets](referencia-soundpool.md#g1110b--insumos-de-sonificação-da-referência) foram fixados. Esta frente investiga o contrato que precede o decoder no caminho original SoundPool → AMediaExtractor → MediaCodec. M5 continua pendente; a preparação não modifica o perfil Android, não publica serviço, arquivo ou saída no convidado.

## Fase 1 · Contrato de extração

AOSP Android 15 r1, `frameworks/av/media/module/extractors/ogg/OggExtractor.cpp`, fonte já autenticada em `231049.SfnKiHDm`. `MyOggExtractor::init` (979–1027) extrai três cabeçalhos de configuração antes dos pacotes de áudio, e a posição granule final determina a duração quando o tamanho é conhecido. `MyVorbisExtractor::verifyHeader` (1249–1335) exige tipo 1, 3 ou 5 e assinatura `vorbis`; a identificação (1) fornece CSD-0, taxa, canais e bitrate, o comentário (3) fornece metadados e o setup (5) fornece CSD-1. A extração de pacote (807–972) remonta segmentos pelo lacing, verifica leitura de todos os bytes e limita o pacote a 16 MiB. A primeira amostra de cada página recebe `VALID_SAMPLES`, diferença não negativa entre os granules; a posição temporal usa o estado do pacote anterior, a média dos tamanhos dos blocos sobrepostos e unidades de microssegundos. Seek (490–565) seleciona página, busca o granule anterior e reseta o estado de pacote. O caminho `NuMediaExtractor` seleciona a pista Vorbis (420–435), acrescenta um i32 ao fim de cada pacote (`640–650,697–760`) com número de amostras de página ou -1, retorna `getSampleTime` em 778–790 e avança explicitamente. Portanto os bytes PCM decodificados e a contagem de frames do host são uma capacidade distinta do contrato de pacotes, metadados, CSD, posição, seek e padding r1.

No host, `AudioToolbox/AudioFile.h` do SDK macOS 27 fornece `AudioFileOpenWithCallbacks` (736–763), `AudioFileReadPacketData` (828–864), `AudioFilePacketTableInfo` (483–502), `AudioFramePacketTranslation` (434–447) e propriedades `MagicCookieData`, `AudioDataPacketCount`, `PacketToFrame`, `FrameToPacket`. Avaliar diretamente se o leitor nativo fornece ao consumidor pacotes comprimidos Vorbis e os cabeçalhos/finalização necessários ao Android, além da leitura PCM já comprovada. A documentação do header distingue tradução de pacotes e frames da busca por páginas do Android. A equivalência depende dos resultados, inclusive dos primeiros pacotes da janela de sobreposição.

## Fase 2 · Plano de inspeção/prova local

- Usar somente `notes.ogg` de M4 com digest do manifesto e os seis Ogg de UI já autenticados no CAS. O arquivo de prova de FD contém prefixo e sufixo sentinela fora do trecho válido. Abrir a cópia de teste em read-only com limite explícito de offset e comprimento, validar arquivo regular e faixa antes da API, entregar apenas funções de leitura e tamanho com `pread` limitado. Nenhum callback de escrita, API de saída, URI de app ou dispositivo. Fechar o AudioFile e o fd em todos os caminhos. Medir o número de pedidos, bytes lidos e o máximo offset físico atendido.
- Conferir formato, taxa, canais, número de pacotes, limite de tamanho, magic cookie e tabela de frames e tradução packet/frame. Ler cada pacote comprimido, registrar tamanho, bytes/hashes, frames e posição informada. Testar leitura não sequencial de último e primeiro pacote pela mesma instância e tentativa além do final. Se uma propriedade não estiver disponível, registrar o OSStatus e preservar a falha da etapa. Conferir em separado a existência dos três cabeçalhos usando lacing dos bytes Ogg autenticados, SHA-256 de cada pacote e comparação independente com ffprobe dos pacotes e duração. Não interpretar uma timeline Apple ou FFmpeg como a timeline r1 sem comparação por contrato.
- Controles negativos: offset ou comprimento fora do arquivo, extensão/truncamento do limite, corrupção de cabeçalho ou conteúdo, troca de insumo detectada pela pinagem. Qualquer leitura do prefixo/sufixo à parte da faixa admitida invalida o instrumento. Conferir liberação ao terminar o escopo. Não executar os plugins Android nem alterar propriedades para contornar `media.extractor`; o próximo planejamento de mídia depende do resultado real da extração e da decisão M5.

## Fases 3–4 · Prova offline no macOS

Implementação reproduzível nos instrumentos [packet_probe.c](../../../tests/fixtures/media/packet_probe.c) e [check_packets.py](../../../tests/fixtures/media/check_packets.py), separados do código de produção. O C usa `AudioFileOpenWithCallbacks` com hint 0, fd regular read-only aberto com `O_NOFOLLOW`, limite de origem e tamanho conferido por fstat, e entrega apenas `pread` relativo ao intervalo e consulta do tamanho. Não passa callback de escrita. O controle Python autentica os sete inputs, cria cópia privada com prefixo sentinela de 31 bytes e sufixo de 47 bytes e passa somente o intervalo autenticado ao leitor. Verifica a cópia inteira depois da chamada. Lê o magic cookie, tabela e tradução de frames, cada pacote comprimido e seu SHA-256; consulta o último, primeiro e EOF. O comparador independente lê a estrutura de páginas com CRC Ogg e confronta todos os pacotes com ffprobe, preservando separado o cálculo de tempo por leitura do r1. O intervalo é somente leitura durante todo o escopo e o probe fecha o AudioFile e o fd em todas as saídas previstas.

Reprodução a partir da raiz com M4 e o CAS de G11.10b preparados. Escolher os destinos novos para preservar resultados anteriores.

```sh
xcrun clang -std=c17 -Wall -Wextra -Werror -O2 \
  tests/fixtures/media/packet_probe.c -framework AudioToolbox -framework CoreFoundation \
  -o target/aet153-packet-probe
python3 -B tests/fixtures/media/check_packets.py \
  target/aet153-packet-probe target/media-153-02 target/aet153-packet-results
```

macOS 27.0 ARM64, Apple clang/SDK 27.0 e FFprobe 9.1. Execução final pelo evidence-run, restaurando a máscara original no processo filho. Compilação `235110.1eaeQzCC` (0), controle `235126.0h707C9j` (0). A primeira execução do comparador versionado (`235115.v9Bec8bX`, exit 1) falhou por raiz de projeto calculada incorretamente, corrigida antes das provas. `target/aet153-DVxpKJ/packet-extraction/final-controls-v2/` conserva, por insumo e controle, os argumentos, stdout e stderr originais e código de saída de cada subprocesso, inclusive a saída JSON do ffprobe e os dados das divergências. A pasta é distinta dos resultados experimentais anteriores. Não houve novo Android, HAL, sintetizador ou execução de áudio.

### Embalagem de pacotes e cabeçalhos

O tipo de arquivo nativo é `Oggf`, formato `vorb`, dados comprimidos de tamanho e número de frames por pacote variáveis. As sete aberturas por callback sem hint retornaram status 0. Todos os sete cookies são Xiph-laced com três cabeçalhos, permitindo reconstruir exatamente os CSD-0 e CSD-1 exigidos pelo OggExtractor r1. Em M4 e KeypressInvalid, o cabeçalho de comentário do cookie foi normalizado de 45 para 22 bytes e de 114 para 61 bytes. A identificação e setup do codec permanecem byte a byte iguais ao original. Se o consumidor Android requer os metadados de comentário, conservar a fonte original autenticada, cuja informação pode diferir do cookie do host. O primeiro comparador `234657.zwO8jmm8` (exit 1) exigia erroneamente igualdade de todos os três cabeçalhos. A correção de escopo separou CSD exigido de metadados e preservou ambos os hashes e a diferença medida.

163/163 pacotes de áudio deram o mesmo SHA-256 e tamanho na leitura nativa, na remontagem pelos segmentos Ogg e no ffprobe. A comparação de metadados e a de pacotes são verificações independentes. Nenhum cabeçalho é contado como pacote de áudio. Os sete inputs têm um único serial Ogg, páginas completas, sem continuação de pacote entre páginas. A duração informada pelo packet table nativo e `duration_ts` do ffprobe coincide com o granule final em todos.

| Arquivo | Pacotes | Bytes de pacotes | Granule final | CSD 0/1 iguais | Comentário original/cookie (bytes) |
|---|---:|---:|---:|---|---:|
| notes.ogg | 95 | 8341 | 96000 | sim/sim | 45/22 |
| Effect_Tick.ogg | 7 | 1160 | 4512 | sim/sim | 45/45 |
| KeypressDelete.ogg | 10 | 1727 | 5191 | sim/sim | 45/45 |
| KeypressInvalid.ogg | 15 | 5508 | 8050 | sim/sim | 114/61 |
| KeypressReturn.ogg | 15 | 2135 | 5191 | sim/sim | 45/45 |
| KeypressSpacebar.ogg | 11 | 1845 | 5191 | sim/sim | 45/45 |
| KeypressStandard.ogg | 10 | 1732 | 5191 | sim/sim | 45/45 |
| **Total** | **163** | **22448** | | | |

### Timeline e trimming

`AudioFileReadPacketData` informa `mVariableFramesInPacket` e `AudioFileGetProperty(PacketToFrame)` fornece a posição acumulada dos frames dos pacotes. `FrameToPacket` recuperou no frame intermediário um índice/offset cuja soma corresponde à posição. A chamada de seek ao último e depois ao primeiro pacote retornou seus hashes originais em todas as sete instâncias, EOF com zero pacotes e close 0. Essa busca por índice nativo difere de `OggExtractor::seekToTime`, que busca por página/granule e reinicia a referência de sobreposição.

O cálculo de posições r1 a partir do código `_readNextPacket` usa a posição granule anterior da primeira página, repete o timestamp para o segundo pacote e avança pelos tamanhos efetivos dos blocos subsequentes. O comparador usa a duração de cada pacote medida pelo ffprobe, a partir do segundo pacote (exclui o primeiro priming e não utiliza a duração final truncada para avançar a outro pacote). Para os sete Ogg fixados, a posição nativa inicial é 0 e o primeiro pacote informa 128 frames. As 156 posições seguintes divergem do cálculo r1 pelo mesmo valor. Ajustar somente a origem para os pacotes depois do primeiro (posição nativa menos os frames do primeiro) produz coincidência com as 163 posições estimadas. Esse ajuste de 128 frames é observado neste corpus, sem generalização para outros blocos Vorbis, páginas continuadas, streams encadeados ou seek do Android. A comparação é source-derived com ffprobe, e a equivalência de timestamps ainda requer a referência Android.

| Arquivo | Soma de frames de packets | Frames válidos | Priming nativo | Remainder nativo | Soma − válido − priming − remainder |
|---|---:|---:|---:|---:|---:|
| notes.ogg | 96384 | 96000 | 128 | 256 | 0 |
| Effect_Tick.ogg | 4928 | 4512 | 416 | 416 | -416 |
| KeypressDelete.ogg | 6208 | 5191 | 1017 | 1017 | -1017 |
| KeypressInvalid.ogg | 8640 | 8050 | 128 | 462 | 0 |
| KeypressReturn.ogg | 5952 | 5191 | 761 | 761 | -761 |
| KeypressSpacebar.ogg | 5440 | 5191 | 249 | 249 | -249 |
| KeypressStandard.ogg | 6208 | 5191 | 1017 | 1017 | -1017 |

Cinco amostras de uma página de dados apresentam priming e remainder iguais à diferença inteira entre a soma dos frames dos pacotes e o granule. Subtrair ambos geraria os deltas negativos acima. O segundo comparador `234726.MJDh8pSL` (exit 1) detectou a divergência na primeira amostra UI, que passou a integrar o oráculo explícito. O comparador `234752.nhOoXkDL` (exit 0) confirmou todos os deltas, e o instrumento versionado os reproduziu. Os valores de PCM já observados em M4 e G11.10b são medição separada. A futura integração deve preservar a contagem de amostras por página do Android, inclusive a extensão i32 acrescentada pelo NuMediaExtractor r1. O magic cookie e a tabela de frames por si só são insuficientes para inferir a semântica de trimming, nem a diferença de 128 frames autoriza um ajuste global no runtime.

Os valores derivados do granule por página são M4 47104, 48128 e 768 (primeiros pacotes 0, 47, 94). KeypressInvalid tem 6464 e 1586 (pacotes 0, 13); os outros cinco Ogg UI têm uma página e seus valores são os granules finais acima, no pacote 0. No contrato `IMediaExtractor/IMediaSource`, isso pertence aos metadados de `MediaBuffer` do primeiro pacote de cada página. Mantendo o `NuMediaExtractor` original, ele acrescentará os quatro bytes ao entregar o pacote à NDK. Um adaptador direto da NDK teria de fazê-lo na própria fronteira. A escolha da fronteira evita acrescentar duas vezes o mesmo campo.

### Controles de confinamento e integridade

Os sete casos completos reportam `invalid=0`, máximo offset relativo atendido igual ao tamanho validado, nenhum callback de escrita, sentinelas/cópia preservadas, e `fd_close_status=0`. Alguns pedidos ultrapassaram o fim do intervalo e o callback limitou a contagem ao restante. O probe registra leituras e bytes atendidos; são contagens de API, não benchmark. Nos controles de offset fora do arquivo, tamanho total em vez de comprimento do trecho e comprimento vazio, a admissão falhou antes de chamar AudioFile (exit 1, zero leituras). O arquivo de quatro bytes e o cabeçalho corrompido geraram `kAudioFileUnsupportedFileTypeError` (1954115647, exit 1); a entrada por symlink foi recusada pelo `open` (exit 1). Cada um tem argumentos/saída/código preservados no resultado final.

Ao reduzir o intervalo de M4 de 11908 para 11907 bytes, o leitor do host retornou abertura, EOF e encerramento bem-sucedidos (exit 0), com 94 pacotes em vez de 95 e 95232 frames válidos em vez de 96000. A validação independente de lacing detectou página truncada, o digest recusou a troca e o controle de CRC rejeitou um bit alterado no corpo. A abertura nativa coerente exige uma verificação de completude da faixa de origem ou erro explícito conforme a política de acesso e leitura do contêiner. Os assets fixados exigem digest/CRC/EOS e identidade do comprimento. Para streams parciais e formatos gerais, especificar o contrato de completude e erro com o consumidor real em D, incluindo sua semântica de seek. A projeção dos seis Ogg na referência continua pendente da cadeia de serviço/decoder e dos controles de isolamento.

### Consequência para o próximo recorte

O leitor AudioFile do host é candidato concreto a fornecer o conteúdo comprimido e CSD de Vorbis sobre uma faixa autorizada. A camada original de extração/decoder requer ainda adaptação de metadados da pista, contagem de amostras da página, relógio e busca pelo contrato Android, e verificação integral com recuperação coerente. O próximo lote deve:

1. Capturar em Android de referência, na fixture própria, abertura por FD, codificação de CSD, hash bruto de pacotes e sufixo de quatro bytes do NuMediaExtractor, timestamps e seek; comparar sequências e falhas sem precisar acionar áudio.
2. Mapear os contratos `IMediaExtractorService`, os objetos `IMediaExtractor`, `IMediaSource`, `IDataSource` e seus buffers entre processos. Selecionar autenticação do descritor ou do objeto callback, extensão acessível, posse, SELinux, memória compartilhada, morte e prazo antes de qualquer publicação. A autoridade deve adquirir somente o leitor necessário por consumidor.
3. Investigar `AudioConverter` por pacotes e cookie para verificar a fronteira do decoder e PCM/trimming/posição, separado da leitura por `ExtAudioFile`, sem conceder dispositivo. Comparar a máquina real de MediaCodec e seu orçamento de ResourceManager; M5 deve definir a opção de arquitetura com o mantenedor.
4. Preservar apenas a classificação MIME observada de MIDI até consumidor real; os eventos da fixture M4 continuam preparados. A síntese e o relógio de saída continuam provas próprias.

Nenhuma projeção, recurso de áudio, worker Android ou novo serviço foi introduzido por estes instrumentos. A capacidade medida é de extração por descritor limitado no host, com divergências explícitas de metadados, posição e integridade em D. A reversão local remove os dois instrumentos e seus resultados de teste, mantendo as amostras autenticadas de M4/G11.10b e a autoridade de áudio existente.
