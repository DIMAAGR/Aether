# Fossify Music Player · contratos por operação

Inspeção estática em 20/12/2026, AET-153 e [catálogo](../../154-catalogo-de-compatibilidade.md), etapa C da [AET-169](../../169-quickcore-autoridade.md). Android SDK Build Tools 36.1.0 no macOS ARM64. Sem executar o APK, instalar pacote, reproduzir, alterar admissão ou iniciar serviço.

## Identidade e método

Fossify Music Player 1.8.6, código 19, org.fossify.musicplayer, alvo 36. Cópia local de F-Droid em target/compat/org.fossify.musicplayer.apk, SHA-256 bdc2adc4e75399838eebda71b53906902ab7db2df8674d9f8700bb85b17c7b92, conferido antes das leituras contra o [inventário do build 52](../118/external/fossify-musicplayer-b52.jsonl). Assinante SHA-256 affdb124d3f4720c2f98dbca9eacba0514fba4306e20a2786c861c3c0d6ff292. A mesma assinatura da Calculator não concede as permissões dela.

Evidências locais run-20261220, código 0, com evidence-run e restauração da máscara original no filho.

- 215802.9vm3Kk3D, aapt2 dump xmltree APK --file AndroidManifest.xml. Linhas XML 412–418, serviço exportado org.fossify.musicplayer.playback.PlaybackService, foregroundServiceType 2, ações androidx.media3.session.MediaLibraryService e android.media.browse.MediaBrowserService. O manifesto pede READ_MEDIA_AUDIO.
- 215803.h6HmF1ll, apksigner verify --print-certs APK.
- 220040.RG2Ow27Y e 220113.3ogf9lHg, leitura de classes.dex e classes2.dex pelo dexdump -d APK. Python 3 reteve o descritor da classe e o nome do método correntes, emitindo relações únicas com o destino de invoke e new-instance. Primeiro filtro pelos tipos Android AudioTrack, MediaCodec, MediaPlayer, MediaMetadataRetriever, AudioManager e pelo PlaybackService. Segundo filtro pelos chamadores no caminho da saída, ContentResolver e marcadores literais MediaLibraryService, ExoPlayerImpl, MediaCodecAudioRenderer, AndroidXMedia3 e DefaultAudioSink. Os identificadores ofuscados abaixo valem só para esse digest. A análise não resolve reflexão, código dinâmico, despacho virtual em runtime ou quais ramos uma música específica exercita.

## Evidência das chamadas

1. PlaybackService.onBind testa a ação de biblioteca e delega a bt2.onBind. onCreate constrói wv1, f91, z91, i94 e jp2, além de chamar PendingIntent.getActivity. O construtor de z91 contém os marcadores AndroidXMedia3 e ExoPlayerImpl e chama wv1.p para obter renderizadores. wv1.p constrói hr0. A classe hm2 usa o marcador MediaCodecAudioRenderer e hm2.u chama hr0.n.
2. hr0.b chama rr.a. Nesse método AudioTrack.Builder recebe AudioAttributes, AudioFormat, modo de transferência, tamanho do buffer e sessão antes de build. Existe opção setOffloadedPlayback, sem prova de acionamento. hr0.d chama or.g, que contém AudioTrack.write(ByteBuffer,int,int) e a variante com timestamp. hr0.n chama play, hr0.f pause, hr0.o stop e b8.run contém flush e release. sr.a consulta getPlaybackHeadPosition e or.a consulta getTimestamp. Consultar posição é distinto de escrever PCM.
3. zj3.l e z94.d chamam MediaCodec.createByCodecName. zj3.a e up.p contêm configure e start. jj4.b e nf3.b enfileiram entrada e jj4.g e up.g liberam saída. Isso não prova que todo formato passa pelo mesmo codec ou que a consulta ao codec exige iniciar uma saída. O APK possui pedido e abandono de foco por AudioManager em oq.c e oq.a.
4. bc1.a e bc1.e combinam consultas e leitura de URI ou arquivo com MediaMetadataRetriever.setDataSource e extractMetadata. bc1.e contém ContentResolver.openFileDescriptor e openInputStream. Nenhuma invocação direta de android.media.MediaPlayer foi localizada no recorte DEX. A ação MediaBrowserService também não implica uso de MediaPlayer. O contrato C1 ainda importa para o Retriever e outros consumidores, como o AudioPreview de AOSP Music. O caminho de reprodução identificado aqui é C2.

Correspondência com o AOSP r1 local, target/m05-audio/AudioTrack.java 876 e 958 (native_setup), 2047 (release), 2400 e 2583 (posição e timestamp), 3022, 3050, 3080 e 3109 (início, parada, pausa, limpeza), 3507 (escrita direta). IAudioFlingerService.aidl 63 declara createTrack. É o contrato de referência para comparar a criação de faixa. Não há medição Binder nem decisão de backend nesta leitura.

## Plano de integração e controles

| Consumidor e operação | Aquisição sob demanda | Controle a produzir em D |
|---|---|---|
| Activity e biblioteca | Vincular apenas sob pedido legítimo do cliente, separar descoberta de serviço e criação de faixa | Abertura sem tocar, contagem de consultas e chamadas por UID e geração, negar cliente não autorizado |
| Biblioteca e metadados | Consulta ao provedor e descritor autorizado por URI, com fechamento pelo leitor | Coleção vazia, permissão recusada, item válido de M4 e descritor revogado. Não conceder acesso global ao volume |
| Sessão e player | Identidade de controlador, PendingIntent, serviço em primeiro plano e notificação conforme a operação observada | Cliente desconectado, controles após revogação, retorno de segundo plano, falha de notificação registrada |
| Decodificador | Formato selecionado por faixa. Isolar descoberta, criação, configuração, entrada e consumo de saída | PCM antes dos comprimidos, item truncado, formato indisponível, troca de faixa e liberação após falha |
| AudioManager e AudioTrack | Política de foco por cliente, autorização de saída independente, formato e buffer por faixa | Foco perdido, escrita parcial, buffer cheio, pausa, retomada, posição e timestamp, busca sem PCM anterior, parada e drenagem |
| Último consumidor | Revogar operações antes de liberar fila, callbacks e saída | Morte do cliente, comando atrasado e reabertura em nova geração, sem acesso à anterior |

Priorizar fixture própria pelo mesmo contrato C2 e cruzar a sequência observada com o player quando admitido. Comparar também a fixture MediaPlayer de C1 separadamente. A [sonda M5](leitura_host.md) informa formatos e posição offline. O MIDI foi lido como sequência, sem síntese ou prova de suporte do player. A seleção de saída física, a autorização e a decisão M5 permanecem pendentes nos termos dos ADRs 071 e 085. Nenhum item deste mapa implica fallback, publicação antecipada ou compatibilidade funcional.
