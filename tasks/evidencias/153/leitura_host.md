# M5 · Leitura de áudio e sequência MIDI no host

Plano de 20/12/2026, etapa C. Usar apenas os sete insumos de [M4](amostras.md) com hash fixado. Em cada fluxo estéreo, confrontar o formato do arquivo, PCM decodificado até EOF, duração, cursor e frequência após busca não sequencial. Separar rejeição na abertura de divergência após decodificação. Para MIDI tipo 0 confrontar quatro eventos, altura, posição e duração, inclusive conversão nos dois sentidos entre segundos e pulsos. Negativos com arquivos truncados. A chamada de leitura é a única consumidora e libera o arquivo ou iterador e sequência no mesmo escopo, inclusive após falha. Não usar saída, microfone, sintetizador, HAL, volume, rede ou player Android. A decisão M5 permanece aberta.

## Evidência no macOS 27.0 26A428 ARM64

Sobre 0f4fb621, antes da integração. Apple clang 21.0.0 (2100.3.34.2), SDK 27.0, Python 3.11.6. Fontes locais do SDK AudioToolbox, ExtendedAudioFile.h 399–425 e 490–527 (posição em frames do arquivo), MusicPlayer.h 1000–1010 e 1535–1558 (conversão de tempo e leitura do evento). O [instrumento C](../../../tests/fixtures/media/host_probe.c) usa as APIs públicas do SDK diretamente. O [controle](../../../tests/fixtures/media/check_host.py) compara cada SHA-256 com o manifesto versionado de M4 antes de passar a cópia temporária ao leitor. Executar a partir da raiz, após gerar os insumos de M4. Cada comando foi registrado por evidence-run com a máscara original restaurada no filho.

```sh
xcrun clang -std=c17 -Wall -Wextra -Werror -O2 tests/fixtures/media/host_probe.c -framework AudioToolbox -framework CoreFoundation -o target/media-153-probe
python3 -B tests/fixtures/media/check_host.py target/media-153-probe target/media-153-02
```

Registros locais run-20261220. Compilação 215441.bHZw7Gk2, versões 215515.r6ZCPdOp e 215516.nHqdpaaG, hashes 215448.nSlAsBz2. Cada linha abaixo tem uma execução inicial independente com código 0.

| Insumo | Formato observado | Frames | Frequências em Hz na ordem das buscas | Evidência |
|---|---|---:|---|---|
| WAV | lpcm | 96000 | 656, 432, 872, 520 | 215448.sA6LPnlL |
| M4A | aac | 96000 | 656, 440, 872, 520 | 215449.6OduTA1k |
| MP3 | .mp3 | 96000 | 656, 440, 880, 520 | 215449.XLP9W2jS |
| FLAC | flac | 96000 | 656, 432, 872, 520 | 215449.8bbbIF6a |
| Ogg Vorbis | vorb | 96000 | 656, 440, 880, 520 | 215449.35LLMBVH |
| Ogg Opus | opus | 96000 | 656, 440, 880, 520 | 215449.5miqAGME |
| MIDI tipo 0 | 1 pista | — | notas 69, 72, 76, 81 | 215449.R7J7cGpk |

ExtAudioFile converteu seis fluxos estéreo a 48 kHz em PCM Float32 intercalado até EOF (janela de aceitação de M4, 2 s ± 100 ms). Após EOF, buscas nos frames 54000, 6000, 78000 e 30000. Nas 24 buscas o cursor correspondeu ao destino e avançou 6000 frames por leitura. A contagem de cruzamentos por zero ascendentes no canal esquerdo (resolução 8 Hz, tolerância 20 Hz) distingue as quatro notas. Esta comparação não mede precisão de fase, fidelidade do canal direito ou latência.

MusicSequence carregou o arquivo, com eventos nas batidas 0 a 3, canal 0, velocidade 64 e inícios em 0, 0,5, 1 e 1,5 s. Duração de 0,5 s por nota. A conversão inversa recuperou cada batida com tolerância de 0,000001. A sequência não gerou PCM.

WAV e MIDI de quatro bytes rejeitados na abertura com OSStatus 1954115647 e −10871, exit 1 esperado (215449.OHjf3OH2 e 215449.Fm6iSr4D). No primeiro controle combinado 215516.IfX9AAc6 a alteração isolada do note-on também afetou a duração. O controle definitivo 215525.g8mLEHwP deslocou note-on e note-off juntos, mantendo a duração. Resultado de sete leituras positivas e quatro recusas esperadas, incluindo a nota 70 de 0,5 s no lugar de 69 e o WAV de 96000 frames sem sinal.

## Consequências e limites

A hipótese de que este host precisaria de outro decodificador para este Vorbis foi refutada. A leitura de MIDI informa a linha do tempo, deixando síntese por demonstrar. AMR-NB segue sem amostra. Esses resultados se limitam às revisões e arquivos medidos. Não implicam autorização para produção, equivalência Android, reprodução audível ou suporte geral aos contêineres.

M5 continua aberta. Antes de decidir, comparar o relógio do consumidor e a posição realmente apresentada em AudioUnit com autorização específica, incluindo fila, busca, interrupção e drenagem. Manter separadas a cadeia MediaPlayer e a de MediaCodec com AudioTrack. Aplicar a aquisição sob demanda por sessão, revogar novas operações antes de drenar e liberar o último consumidor. A leitura offline de arquivos não deve virar requisito de inicialização.
