# M4 · Insumos próprios de mídia

20/12/2026, Apple Silicon, macOS 27.0 26A428, Python 3.11.6, FFmpeg e ffprobe 9.1 e afconvert do sistema. O host já não possui o FFmpeg 8 previsto no plano. Registrar nova referência se a ferramenta mudar, sem substituir os hashes automaticamente. [Gerador](../../../tests/fixtures/media/generate.py) e [SHA-256](../../../tests/fixtures/media/SHA256SUMS).

A receita cria notas MIDI 69, 72, 76 e 81, meio segundo cada, em PCM estéreo de 48 kHz e 16 bits com envelope de 5 ms nas bordas. O segundo canal tem metade da amplitude. O MIDI tipo 0 registra as quatro notas a 120 bpm. O AAC vem do afconvert com remultiplexação em M4A para não herdar metadados de criação. O FFmpeg gera MP3, FLAC, Ogg Vorbis e Ogg Opus. O encoder Vorbis nativo experimental é usado somente para criar o insumo. A saída fica em um diretório novo, sem sobrescrever referências.

Comandos a partir da raiz, cada um via evidence-run, com nomes novos a cada geração.

```sh
python3 -B tests/fixtures/media/generate.py target/media-153-01
python3 -B tests/fixtures/media/generate.py target/media-153-02
diff -r target/media-153-01 target/media-153-02
python3 -B tests/fixtures/media/generate.py --verify target/media-153-02
python3 -B tests/fixtures/media/test_generate.py
```

Registros locais run-20261220, saídas completas com os argumentos de cada codec. Inventário 214753.0MvvymXC e 214754.MVFxCFOB, afconvert -hf 214754.7di2gvZU (imprime formatos e sai 2), versões 214915.yJZB7Jzq e 214915.wfcgabn1. AMR-NB condicional ausente, sem libopencore_amrnb. afconvert rejeitou samr a 8 kHz em AMR e 3GPP (214915.aG9Yzk6m e 214923.IHH3B5Qx). Também rejeitou o ensaio ADTS mono a 8 kHz (214923.o6BKy9yP). Este não é o formato de entrada da geração AAC final.

214959.IFKk0JQn e 215015.ivzO7zEK produziram os mesmos sete arquivos e manifesto (215016.4izmULdj). 215031.8IRth3WI conferiu cada fluxo, canais, taxa, duração decodificada de 2 s com tolerância de 100 ms ao preenchimento, frequência central de cada trecho com tolerância de 20 Hz e digests. O MIDI foi comparado em bytes. 215031.wCAWZ9vK repetiu a geração e rejeitou MIDI truncado, FLAC no lugar do WAV e PCM zerado. Nenhuma saída de áudio ativada.

Em D, distinguir leitura do contêiner, codec, preparação, sequência de notas, posição após busca e liberação ao fim ou após interrupção. O arquivo MIDI ainda requer sintetizador. A validação local dos insumos não comprova reprodução pelo Android nem decide M5.
