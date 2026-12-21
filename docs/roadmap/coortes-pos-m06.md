# Coortes de aplicativos de M07 a M16

Dez candidatos distintos por marco de M07 a M16 no [roadmap](roadmap.md). Cada marco reúne contratos do [QuickCore](../../tasks/169-quickcore-autoridade.md), otimizações e testes de aplicativos. A [decomposição da AET-169](decomposicao-169.md) registra os responsáveis e o destino das tarefas anteriores. A lista de candidatos é uma proposta de cobertura para o [ADR 092](../decisions/decisoes.md#adr-092--compatibilidade-e-otimização-por-coorte). A entrada de cada APK depende dos pré-requisitos técnicos da operação.

## Leitura e disponibilidade

Seleção de **100 IDs distintos com APK listado**, dos quais 81 declaram arm64-v8a e 19 não declaram ABI no índice. Cada nome aponta para a ficha oficial do F-Droid. O número entre parênteses é o versionCode. A coluna ABI registra a informação publicada para essa versão. O roteiro é uma hipótese de teste a verificar, sem classificação de compatibilidade nem alegação de instalação ou execução. As versões de catálogo podem mudar.

- Fonte primária da seleção em 21/12/2026, [índice v1 do F-Droid](https://f-droid.org/repo/index-v1.jar), instantâneo de 20/12/2026 às 20h13 UTC. SHA-256 observado do JAR `3305124d046ece4ec8930f3be8530edda66c7990972f9271bf8b7d485a69c3a2`. [Formato e APIs](https://f-droid.org/en/docs/All_our_APIs/). Para cada ID, maior versionCode entre arquivos APK com mínimo declarado de até API 35 ou ausente e ABI ARM64 ou não declarada. Identidade do catálogo não substitui autenticação do artefato.
- Antes da execução, conferir assinatura, digest do APK, licença, origem, ABI real, [alinhamento de 16 KiB](https://developer.android.com/guide/practices/page-sizes), SDK e dependências da versão fixada. Registrar incompatibilidade ou bloqueio sem substituir silenciosamente o pacote. A Calculator 1.4.0 do índice tem o mesmo SHA-256 da [referência local](../../tasks/evidencias/169/navegacao-up.md), `7c5443c22d6d62c67dfe80df33ea9161ff0fa440f92590bcb45d7008b57613ed`.
- O rótulo **Flutter** remete à receita pública de compilação ou à identificação do projeto nos metadados. Cobrir nos primeiros exemplos o carregamento de libflutter e do código AOT, o ciclo da superfície, teclado, acessibilidade e canais de plataforma. A ausência do rótulo não identifica o framework utilizado.
- O Music do AOSP em M08 serve apenas de referência fora da contagem. Não houve download em massa dos APKs. A disponibilidade no catálogo não assegura serviço remoto ativo, conta, hardware ou licença para redistribuição.

## Protocolo comum

Para cada pacote, fixar uma sessão limpa e uma com estado anterior, as entradas, os controles negativos, o resultado esperado no Android de referência e a primeira falha causal. Distinguir instalação, inicialização, apresentação de conteúdo, uso, volta, encerramento e revogação. Medir tempo até o Metal e custo em repouso separadamente da retirada. Registrar lacunas por operação e consumidor. Priorizar serviços compartilhados com demanda observada, preservar QGK e manter SystemServer, Hybrid e QuickCore identificados sem fallback.

Integrar os casos de cada coorte à matriz cumulativa. Após implementar o conjunto, executar os casos aplicáveis e as regressões anteriores na fase prevista. Agrupar falhas, repetir localmente os afetados e bloqueados e só então consolidar o lote. Não tratar bloqueios, resultados parciais ou simples abertura como Perfect. Aplicar ADRs 075, 084 e 085, retenção global de dez lotes e coleta oficial pelo evidence-run. Manter as provas de cada marco reproduzíveis sem exigir instalação simultânea de todo o catálogo.

## M07 · Instalação e navegação local

Começar por resultados determinísticos e janelas curtas. Comparar entrada, recomposição, retorno e preservação do estado antes de introduzir serviços residentes. Preparar o Flutter Probe próprio e, depois da estabilização nativa, usar a dupla Flutter para exercitar o carregamento da engine e a apresentação da primeira superfície, sem inferir que os plugins de outros apps funcionem.

Recusar destino externo sem gesto, remover o foco no meio de uma visita e revogar a janela durante uma animação. Exigir resultado correto, histórico coerente e processo coletado.

| Nº | Aplicativo e fonte | ID | Versão (código) | ABI | Percurso proposto |
|---:|---|---|---|---|---|
| 1 | [Fossify Calculator Beta](https://f-droid.org/packages/org.fossify.math/) | `org.fossify.math` | 1.4.0 (10) | ARM64 | Digitar 7+8, visitar Settings e About, voltar, obter 15 e conferir recusa segura do link |
| 2 | [CalcYou](https://f-droid.org/packages/net.youapps.calcyou/) | `net.youapps.calcyou` | 5.3 (11) | ARM64 | Editar uma expressão e corrigir um dígito |
| 3 | [Calculator++](https://f-droid.org/packages/org.solovyev.android.calculator/) | `org.solovyev.android.calculator` | 2.3.3 (161) | Sem indicação | Comparar expressão com parênteses e histórico |
| 4 | [Unitto — calculator and unit converter](https://f-droid.org/packages/com.sadellie.unitto/) | `com.sadellie.unitto` | Titanium yellow (76) | ARM64 | Alternar calculadora e conversor sem perder a entrada |
| 5 | [Converter NOW: Unit Converter](https://f-droid.org/packages/com.ferrarid.converterpro/) · [Flutter](https://gitlab.com/fdroid/fdroiddata/-/blob/master/metadata/com.ferrarid.converterpro.yml) | `com.ferrarid.converterpro` | 4.7.0 (56) | ARM64 | Converter uma distância e inverter unidades |
| 6 | [Unit Converter Ultimate](https://f-droid.org/packages/com.physphil.android.unitconverterultimate/) | `com.physphil.android.unitconverterultimate` | 5.7.3 (50703) | Sem indicação | Comparar duas escalas de temperatura |
| 7 | [Fossify Clock Beta](https://f-droid.org/packages/org.fossify.clock/) | `org.fossify.clock` | 1.6.0 (10) | ARM64 | Criar um temporizador curto, pausar e cancelar |
| 8 | [Clock You](https://f-droid.org/packages/com.bnyro.clock/) | `com.bnyro.clock` | 13.0 (26) | ARM64 | Comparar cronômetro antes e depois de minimizar |
| 9 | [Currencies: Exchange Rate Calculator](https://f-droid.org/packages/de.salomax.currencies/) | `de.salomax.currencies` | 1.23.0 (12300) | Sem indicação | Consultar taxa com cache e rede indisponível |
| 10 | [Flutter McSweepy](https://f-droid.org/packages/de.justquitstudios.fluttermcsweepy/) · [Flutter](https://gitlab.com/fdroid/fdroiddata/-/blob/master/metadata/de.justquitstudios.fluttermcsweepy.yml) | `de.justquitstudios.fluttermcsweepy` | 1.1.0 (4) | ARM64 | Abrir uma rodada e verificar toque e redimensionamento |

## M08 · Áudio e reprodução

Reutilizar a navegação para escolher uma faixa e conferir o caminho até a saída do host. Separar decodificação, metadados, foco, volume, sessão e encerramento. Comparar o [Music do AOSP](https://android.googlesource.com/platform/packages/apps/Music/+/refs/tags/android-15.0.0_r1/) como referência adicional da [AET-153](../../tasks/153-mediaplayer-system-server.md), fora dos dez APKs. O mesmo resultado visual pode esconder silêncio.

Aplicar áudio de teste conhecido e medir a saída sem alterar o volume do usuário. Negar microfone, interromper a fonte, trocar de saída e cancelar a reprodução. Exigir silêncio após retirada e ausência de callbacks tardios.

| Nº | Aplicativo e fonte | ID | Versão (código) | ABI | Percurso proposto |
|---:|---|---|---|---|---|
| 11 | [Fossify Music Player](https://f-droid.org/packages/org.fossify.musicplayer/) | `org.fossify.musicplayer` | 1.8.6 (19) | ARM64 | Listar pasta de teste, tocar faixa, buscar e conferir título |
| 12 | [Vanilla Music](https://f-droid.org/packages/ch.blinkenlights.android.vanilla/) | `ch.blinkenlights.android.vanilla` | 1.3.2 (13200) | Sem indicação | Navegar na biblioteca e avançar uma faixa |
| 13 | [Auxio](https://f-droid.org/packages/org.oxycblt.auxio/) | `org.oxycblt.auxio` | 4.1.5 (75) | ARM64 | Comparar ordenação de álbuns e retomada |
| 14 | [Booming Music](https://f-droid.org/packages/com.mardous.booming/) | `com.mardous.booming` | 1.4.2 (1420300) | ARM64 | Exercitar fila, repetição e perda de foco |
| 15 | [Phonograph Plus](https://f-droid.org/packages/player.phonograph.plus/) | `player.phonograph.plus` | 1.12.1 (1121) | ARM64 | Conferir arte do álbum e transporte na notificação |
| 16 | [Vinyl Music Player](https://f-droid.org/packages/com.poupa.vinylmusicplayer/) | `com.poupa.vinylmusicplayer` | 1.11.0 (202) | Sem indicação | Alterar a ordem da fila e conferir a próxima faixa |
| 17 | [Fossify Voice Recorder Beta](https://f-droid.org/packages/org.fossify.voicerecorder/) | `org.fossify.voicerecorder` | 1.7.5 (22) | ARM64 | Gravar sinal sintético e reproduzir o arquivo |
| 18 | [Timidity AE](https://f-droid.org/packages/com.xperia64.timidityae/) | `com.xperia64.timidityae` | 3.0.6 (96) | ARM64 | Reproduzir MIDI conhecido com banco de instrumentos de teste |
| 19 | [Transistor - Simple Radio App](https://f-droid.org/packages/org.y20k.transistor/) | `org.y20k.transistor` | 4.3.11 (118) | Sem indicação | Sintonizar fluxo local e simular interrupção |
| 20 | [AntennaPod - Podcast Player](https://f-droid.org/packages/de.danoeh.antennapod/) | `de.danoeh.antennapod` | 3.13.0 (3130095) | ARM64 | Baixar episódio de feed controlado, pausar e retomar offline |

## M09 · Arquivos e documentos

O áudio já exige leitura delimitada de conteúdo. Ampliar para concessão de URI, escolha de diretório, descritor, troca entre apps e revogação. Usar arquivos pequenos, documentos longos e nomes Unicode.

Recusar diretório alheio, retirar acesso durante a leitura e abrir documento inválido. Conferir que a autorização anterior não reaparece após reinício.

| Nº | Aplicativo e fonte | ID | Versão (código) | ABI | Percurso proposto |
|---:|---|---|---|---|---|
| 21 | [Fossify File Manager](https://f-droid.org/packages/org.fossify.filemanager/) | `org.fossify.filemanager` | 1.6.5 (17) | ARM64 | Copiar e renomear arquivos em pasta descartável |
| 22 | [Amaze File Manager](https://f-droid.org/packages/com.amaze.filemanager/) | `com.amaze.filemanager` | 3.11.5 (127) | ARM64 | Selecionar pasta, listar e conferir tamanho |
| 23 | [Material Files](https://f-droid.org/packages/me.zhanghai.android.files/) | `me.zhanghai.android.files` | 1.7.5 (40) | ARM64 | Abrir documento concedido por outro aplicativo |
| 24 | [Fossify Documents Beta](https://f-droid.org/packages/org.fossify.documents/) | `org.fossify.documents` | 1.2.2 (30) | ARM64 | Comparar texto, CSV e Markdown sem rede |
| 25 | [DiskUsage](https://f-droid.org/packages/com.google.android.diskusage/) | `com.google.android.diskusage` | 5.0-alpha1 (5001) | ARM64 | Medir árvore de arquivos conhecida |
| 26 | [MJ PDF](https://f-droid.org/packages/com.gitlab.mudlej.MjPdfReader/) | `com.gitlab.mudlej.MjPdfReader` | 3.2.3 (6202) | ARM64 | Pesquisar texto em PDF e alternar página |
| 27 | [MuPDF viewer](https://f-droid.org/packages/com.artifex.mupdf.viewer.app/) | `com.artifex.mupdf.viewer.app` | 1.28.5a (270) | ARM64 | Ampliar página com imagens e mudar orientação |
| 28 | [KOReader](https://f-droid.org/packages/org.koreader.launcher.fdroid/) | `org.koreader.launcher.fdroid` | v2026.07.1 (119462) | ARM64 | Retomar leitura de EPUB no capítulo anterior |
| 29 | [Librera Reader](https://f-droid.org/packages/com.foobnix.pro.pdf.reader/) | `com.foobnix.pro.pdf.reader` | 10.3.0-fdroid (7907) | ARM64 | Alternar livros e conferir marcadores |
| 30 | [Chaka Book Reader](https://f-droid.org/packages/net.timelegend.chaka.viewer.app/) | `net.timelegend.chaka.viewer.app` | 1.27.1a.29 (1754) | ARM64 | Abrir PDF extenso e conferir última página |

## M10 · Edição e produtividade

Combinar I/O com seleção, teclado, persistência e provedores de calendário e contatos. Saber volta a exigir Flutter, agora com escrita e desenho. Controlar a precisão do relógio e a consistência após relançamento.

Usar perfis descartáveis. Negar escrita, simular falha ao salvar e encerrar durante edição. Verificar o arquivo anterior e o isolamento entre perfis.

| Nº | Aplicativo e fonte | ID | Versão (código) | ABI | Percurso proposto |
|---:|---|---|---|---|---|
| 31 | [Fossify Notes Beta](https://f-droid.org/packages/org.fossify.notes/) | `org.fossify.notes` | 1.7.0 (13) | ARM64 | Editar nota multilinha, desfazer e reabrir |
| 32 | [Fossify Calendar](https://f-droid.org/packages/org.fossify.calendar/) | `org.fossify.calendar` | 1.12.2 (25) | ARM64 | Criar recorrência em fuso controlado |
| 33 | [Fossify Contacts](https://f-droid.org/packages/org.fossify.contacts/) | `org.fossify.contacts` | 1.6.0 (13) | ARM64 | Importar vCard de teste e conferir campos |
| 34 | [Markor](https://f-droid.org/packages/net.gsantner.markor/) | `net.gsantner.markor` | 2026.10.0 (164) | Sem indicação | Editar Markdown com acentos e alternar prévia |
| 35 | [Notally · Minimalist Notes](https://f-droid.org/packages/com.omgodse.notally/) | `com.omgodse.notally` | 6.2 (57) | Sem indicação | Criar lista, reordenar e conferir após reinício |
| 36 | [Tasks.org: Open-source To-Do Lists & Reminders](https://f-droid.org/packages/org.tasks/) | `org.tasks` | 15.14.2 (151414) | ARM64 | Programar e cancelar lembrete de teste |
| 37 | [Loop Habit Tracker](https://f-droid.org/packages/org.isoron.uhabits/) | `org.isoron.uhabits` | 2.3.2 (20302) | Sem indicação | Comparar registro diário na virada da data |
| 38 | [AnkiDroid: Flashcards](https://f-droid.org/packages/com.ichi2.anki/) | `com.ichi2.anki` | 2.25.3 (225033003) | ARM64 | Importar baralho de laboratório e revisar um cartão |
| 39 | [Saber](https://f-droid.org/packages/com.adilhanney.saber/) · [Flutter](https://gitlab.com/fdroid/fdroiddata/-/blob/master/metadata/com.adilhanney.saber.yml) | `com.adilhanney.saber` | 1.37.1 (1370102) | ARM64 | Desenhar, desfazer traço e reabrir a página |
| 40 | [Xournal++](https://f-droid.org/packages/online.xournal.mobile/) | `online.xournal.mobile` | 1.1.11 (27) | ARM64 | Abrir caderno de teste e comparar traços após zoom |

## M11 · Conectividade e catálogos

Adicionar clientes HTTP, atualização de catálogos e transferência com pares de laboratório. O instalador continua dono da instalação. Uma seleção no catálogo não concede escrita ou execução por si só.

Preparar conteúdo próprio e servidor isolado. Negar rede local e transferência sem pareamento, interromper downloads e preservar o pacote anterior. Não publicar arquivos do host.

| Nº | Aplicativo e fonte | ID | Versão (código) | ABI | Percurso proposto |
|---:|---|---|---|---|---|
| 41 | [F-Droid](https://f-droid.org/packages/org.fdroid.fdroid/) | `org.fdroid.fdroid` | 2.1.0-alpha1 (2001001) | ARM64 | Abrir catálogo e solicitar instalação de APK próprio |
| 42 | [F-Droid Basic](https://f-droid.org/packages/org.fdroid.basic/) | `org.fdroid.basic` | 2.1.0-alpha1 (2001001) | ARM64 | Repetir seleção com cliente alternativo |
| 43 | [Droid-ify](https://f-droid.org/packages/com.looker.droidify/) | `com.looker.droidify` | 0.7.8 (780) | ARM64 | Conferir atualização disponível e cancelamento |
| 44 | [Feeder](https://f-droid.org/packages/com.nononsenseapps.feeder/) | `com.nononsenseapps.feeder` | 2.25.0 (4191) | ARM64 | Importar RSS local e abrir item em cache |
| 45 | [Read You](https://f-droid.org/packages/me.ash.reader/) | `me.ash.reader` | 0.16.2 (47) | ARM64 | Comparar leitura e atualização de feed Atom |
| 46 | [Translate You](https://f-droid.org/packages/com.bnyro.translate/) | `com.bnyro.translate` | 20.0 (57) | ARM64 | Traduzir texto sintético com provedor controlado |
| 47 | [LocalSend](https://f-droid.org/packages/org.localsend.localsend_app/) · [Flutter](https://gitlab.com/fdroid/fdroiddata/-/blob/master/metadata/org.localsend.localsend_app.yml) | `org.localsend.localsend_app` | 1.19.1 (663) | ARM64 | Descobrir par de teste e recusar recebimento |
| 48 | [KDE Connect](https://f-droid.org/packages/org.kde.kdeconnect_tp/) | `org.kde.kdeconnect_tp` | 1.37.6 (13706) | ARM64 | Parear dispositivo de laboratório e desfazer vínculo |
| 49 | [Syncthing-Fork](https://f-droid.org/packages/com.github.catfriend1.syncthingfork/) | `com.github.catfriend1.syncthingfork` | 2.2.0.2 (2020002) | ARM64 | Sincronizar pasta descartável e interromper sessão |
| 50 | [DAVx⁵](https://f-droid.org/packages/at.bitfire.davdroid/) | `at.bitfire.davdroid` | 4.5.23-ose (405230001) | ARM64 | Sincronizar agenda sintética com servidor de teste |

## M12 · Gráficos, vídeo e Flutter

Combinar áudio, acesso a arquivos e janelas com cadência de apresentação e superfícies gráficas. Conferir o Flutter Probe release separadamente de Aves Libre. Comparar decodificação de vídeo, desenho 2D, bibliotecas nativas e renderização 3D usando o caminho gráfico existente.

Trocar tamanho da janela e suspender a sessão durante movimento. Conferir quadros efetivamente apresentados, sincronia, descarte de buffers e consumo após fechar. Não iniciar um motor gráfico próprio.

| Nº | Aplicativo e fonte | ID | Versão (código) | ABI | Percurso proposto |
|---:|---|---|---|---|---|
| 51 | [VLC](https://f-droid.org/packages/org.videolan.vlc/) | `org.videolan.vlc` | 3.7.2 (13070206) | ARM64 | Reproduzir vídeo local com legenda e buscar trecho |
| 52 | [mpv-android](https://f-droid.org/packages/is.xyz.mpv/) | `is.xyz.mpv` | 2026-09-17-release (48) | ARM64 | Comparar sincronia e alternância de escala |
| 53 | [Fossify Gallery](https://f-droid.org/packages/org.fossify.gallery/) | `org.fossify.gallery` | 1.14.3 (50) | ARM64 | Abrir grade de miniaturas e ampliar foto |
| 54 | [Fossify Paint Beta](https://f-droid.org/packages/org.fossify.paint/) | `org.fossify.paint` | 1.4.0 (7) | ARM64 | Desenhar e exportar uma imagem |
| 55 | [Tux Paint](https://f-droid.org/packages/org.tuxpaint/) | `org.tuxpaint` | 0.9.35 (9350) | ARM64 | Comparar pincel e desfazer ação |
| 56 | [Aves Libre](https://f-droid.org/packages/deckers.thibault.aves.libre/) · [Flutter](https://gitlab.com/fdroid/fdroiddata/-/blob/master/metadata/deckers.thibault.aves.libre.yml) | `deckers.thibault.aves.libre` | 1.15.14 (18802) | ARM64 | Percorrer coleção local e conferir metadados |
| 57 | [Unciv](https://f-droid.org/packages/com.unciv.app/) | `com.unciv.app` | 5.0.7 (1292) | ARM64 | Executar turno e salvar partida local |
| 58 | [SuperTuxKart](https://f-droid.org/packages/org.supertuxkart.stk/) | `org.supertuxkart.stk` | 1.4 (312) | ARM64 | Iniciar corrida offline e medir fluidez |
| 59 | [Mindustry](https://f-droid.org/packages/io.anuke.mindustry/) | `io.anuke.mindustry` | 8-fdroid-160.8 (1116) | ARM64 | Ampliar mapa local e suspender sessão |
| 60 | [Shattered Pixel Dungeon](https://f-droid.org/packages/com.shatteredpixel.shatteredpixeldungeon/) | `com.shatteredpixel.shatteredpixeldungeon` | 4.0.3 (932) | ARM64 | Retomar partida salva e conferir entrada |

## M13 · Captura e sensores

Acoplar permissões sob demanda à câmera, ao microfone e a sensores opcionais. Distinguir dispositivo disponível de dispositivo ausente no Mac. Os casos positivos exigem fonte real autorizada ou instrumento de laboratório claramente identificado.

Negar acesso antes e durante o uso. Confirmar desligamento e remoção do observador. Não apresentar dado inventado como medição nem transmitir telemetria real.

| Nº | Aplicativo e fonte | ID | Versão (código) | ABI | Percurso proposto |
|---:|---|---|---|---|---|
| 61 | [Open Camera](https://f-droid.org/packages/net.sourceforge.opencamera/) | `net.sourceforge.opencamera` | 1.57 (97) | Sem indicação | Conferir enquadramento e foto de alvo de laboratório |
| 62 | [Fossify Camera Beta](https://f-droid.org/packages/org.fossify.camera/) | `org.fossify.camera` | 1.5.0 (11) | ARM64 | Alternar prévia e captura |
| 63 | [Barcode Scanner](https://f-droid.org/packages/com.atharok.barcodescanner/) | `com.atharok.barcodescanner` | 1.27.0 (53) | ARM64 | Decodificar código local sem abrir seu destino |
| 64 | [QR Scanner (PFA)](https://f-droid.org/packages/com.secuso.privacyFriendlyCodeScanner/) | `com.secuso.privacyFriendlyCodeScanner` | 4.6.19 (102) | Sem indicação | Conferir classificação de QR textual |
| 65 | [OpenCamera Sensors](https://f-droid.org/packages/com.opencamera_sensors.app/) | `com.opencamera_sensors.app` | 1.48.3.1 (81) | Sem indicação | Correlacionar quadros e amostras de movimento |
| 66 | [phyphox](https://f-droid.org/packages/de.rwth_aachen.phyphox/) | `de.rwth_aachen.phyphox` | 1.3.0 (1030003) | ARM64 | Executar experimento com série conhecida |
| 67 | [Compass](https://f-droid.org/packages/com.bobek.compass/) | `com.bobek.compass` | 2.3.1 (38) | ARM64 | Verificar comportamento sem magnetômetro |
| 68 | [Sensors Sandbox](https://f-droid.org/packages/com.mustafaali.sensorssandbox/) | `com.mustafaali.sensorssandbox` | 1.8 (8) | Sem indicação | Comparar inventário e inscrição em sensor |
| 69 | [Sensor Spot](https://f-droid.org/packages/com.github.umercodez.sensorspot/) | `com.github.umercodez.sensorspot` | 1.16.0 (28) | ARM64 | Encaminhar dados sintéticos a broker MQTT isolado |
| 70 | [Tuner](https://f-droid.org/packages/org.billthefarmer.tuner/) | `org.billthefarmer.tuner` | 1.58 (158) | Sem indicação | Medir frequência de tom de teste |

## M14 · Mapas e localização

Reutilizar sensores e persistência para exercitar localização, mapas locais, rotas e assinaturas de atualização. Separar localização concedida em primeiro plano, uso contínuo e acesso recusado.

Usar coordenadas fictícias, sem publicar alterações nem rastros. Revogar permissão após a primeira amostra e conferir parada das atualizações. Registrar separadamente indisponibilidade de servidores externos.

| Nº | Aplicativo e fonte | ID | Versão (código) | ABI | Percurso proposto |
|---:|---|---|---|---|---|
| 71 | [Organic Maps・Offline Map & GPS](https://f-droid.org/packages/app.organicmaps/) | `app.organicmaps` | 2026.12.02-5-FDroid (26120205) | ARM64 | Abrir mapa offline e calcular rota curta |
| 72 | [OsmAnd~](https://f-droid.org/packages/net.osmand.plus/) | `net.osmand.plus` | 5.5.4 (550403) | ARM64 | Comparar rota alternativa em mapa local |
| 73 | [StreetComplete](https://f-droid.org/packages/de.westnordost.streetcomplete/) | `de.westnordost.streetcomplete` | 65.1 (6501) | ARM64 | Abrir tarefa de edição sem enviá-la |
| 74 | [Vespucci - an OSM Editor](https://f-droid.org/packages/de.blau.android/) | `de.blau.android` | 22.2.0.0 (3601) | ARM64 | Visualizar objeto de mapa e cancelar edição |
| 75 | [OpenTracks (Non-reproducible)](https://f-droid.org/packages/de.dennisguse.opentracks/) | `de.dennisguse.opentracks` | v4.29.1irreproducible (6792) | Sem indicação | Gravar percurso sintético e comparar distância |
| 76 | [OwnTracks](https://f-droid.org/packages/org.owntracks.android/) | `org.owntracks.android` | 2.6.0 (420600069) | ARM64 | Conferir intervalo de localização em servidor isolado |
| 77 | [RunnerUp](https://f-droid.org/packages/org.runnerup.free/) | `org.runnerup.free` | 2.11.0.1 (23000372) | Sem indicação | Pausar treino e conferir tempo ativo |
| 78 | [Trackbook - Movement Recorder](https://f-droid.org/packages/org.y20k.trackbook/) | `org.y20k.trackbook` | 2.5.2 (62) | ARM64 | Exportar trilha simulada para arquivo |
| 79 | [Transportr - Public Transit](https://f-droid.org/packages/de.grobox.liberario/) | `de.grobox.liberario` | 2.2.7 (131) | ARM64 | Consultar conexão de transporte com dados de teste |
| 80 | [Offi](https://f-droid.org/packages/de.schildbach.oeffi/) | `de.schildbach.oeffi` | 14.0.12 (140012) | Sem indicação | Comparar paradas e horário em fuso local |

## M15 · Comunicação e segundo plano

Integrar notificações, ciclo de vida, retomada de rede, filas e armazenamento por conta. Testar apenas com contas e destinatários de laboratório. Separar recursos que dependem de telefonia ou infraestrutura externa.

Desativar notificações, perder rede e retirar a conta. Conferir ausência de entrega duplicada e de dados entre perfis. Sem mensagens reais ou cobrança de SMS.

| Nº | Aplicativo e fonte | ID | Versão (código) | ABI | Percurso proposto |
|---:|---|---|---|---|---|
| 81 | [Telegram X FOSS](https://f-droid.org/packages/org.thunderdog.challegram/) | `org.thunderdog.challegram` | 0.28.11.1800 (1800202) | ARM64 | Testar navegação em conversa de laboratório |
| 82 | [SimpleX Chat](https://f-droid.org/packages/chat.simplex.app/) | `chat.simplex.app` | 7.1.9 (408) | ARM64 | Abrir conversa e recuperar estado após reinício |
| 83 | [K-9 Mail](https://f-droid.org/packages/com.fsck.k9/) | `com.fsck.k9` | 26.1 (39049) | ARM64 | Pesquisar caixa IMAP de testes offline |
| 84 | [Thunderbird: Free Your Inbox](https://f-droid.org/packages/net.thunderbird.android/) | `net.thunderbird.android` | 26.1 (36) | ARM64 | Editar rascunho e conferir sincronização |
| 85 | [FairEmail](https://f-droid.org/packages/eu.faircode.email/) | `eu.faircode.email` | 1.2344 (2344) | ARM64 | Anexar documento de laboratório e descartar rascunho |
| 86 | [Cheogram](https://f-droid.org/packages/com.cheogram.android/) | `com.cheogram.android` | 2.19.4-1+free (4206604) | ARM64 | Reabrir sessão XMPP de teste |
| 87 | [Conversations](https://f-droid.org/packages/eu.siacs.conversations/) | `eu.siacs.conversations` | 2.21.5+free (4218804) | ARM64 | Conferir notificação em conversa local |
| 88 | [Element Classic](https://f-droid.org/packages/im.vector.app/) | `im.vector.app` | 1.6.62 (40106622) | ARM64 | Retomar sala Matrix após queda da conexão |
| 89 | [FluffyChat Matrix Messenger](https://f-droid.org/packages/chat.fluffy.fluffychat/) · [Flutter](https://gitlab.com/fdroid/fdroiddata/-/blob/master/metadata/chat.fluffy.fluffychat.yml) | `chat.fluffy.fluffychat` | 2.11.6 (3580) | ARM64 | Comparar sincronização e retorno à sala em Flutter |
| 90 | [Fossify Messages](https://f-droid.org/packages/org.fossify.messages/) | `org.fossify.messages` | 1.10.3 (27) | ARM64 | Abrir conversa sintética e verificar ausência de telefonia |

## M16 · Web e integração final

Distinguir navegador autônomo, ACTION_VIEW, Custom Tabs e conteúdo incorporado em WebView. Conferir especificamente a rota usada por cada versão. Combinar mídia, autenticação de laboratório e troca de documentos sem pressupor uma engine comum.

Bloquear esquemas indevidos e abertura externa sem gesto. Isolar cookies e arquivos entre aplicativos e usuários. Conferir voltar, cancelamento e revogação de mídia sem depender de contas pessoais.

| Nº | Aplicativo e fonte | ID | Versão (código) | ABI | Percurso proposto |
|---:|---|---|---|---|---|
| 91 | [Fennec F-Droid](https://f-droid.org/packages/org.mozilla.fennec_fdroid/) | `org.mozilla.fennec_fdroid` | 162.0.0 (1620020) | ARM64 | Navegar por páginas de teste e restaurar abas |
| 92 | [DuckDuckGo Privacy Browser](https://f-droid.org/packages/com.duckduckgo.mobile.android/) | `com.duckduckgo.mobile.android` | 5.306.0 (53060000) | ARM64 | Conferir redirecionamento e limpeza do estado local |
| 93 | [FOSS Browser](https://f-droid.org/packages/de.baumann.browser/) | `de.baumann.browser` | 25.2 (162) | Sem indicação | Abrir HTML de teste e conferir histórico |
| 94 | [Privacy Browser](https://f-droid.org/packages/com.stoutner.privacybrowser.standard/) | `com.stoutner.privacybrowser.standard` | 3.20.1 (81) | Sem indicação | Comparar permissões por origem controlada |
| 95 | [Wikipedia](https://f-droid.org/packages/org.wikipedia/) | `org.wikipedia` | r/50625-r-2026-12-14 (50625) | ARM64 | Abrir artigo e navegar por referências |
| 96 | [Nextcloud](https://f-droid.org/packages/com.nextcloud.client/) | `com.nextcloud.client` | 35.1.1 (350010190) | ARM64 | Visualizar documento em servidor de teste |
| 97 | [NewPipe](https://f-droid.org/packages/org.schabi.newpipe/) | `org.schabi.newpipe` | 0.29.3 (1017) | ARM64 | Navegar em conteúdo autorizado e alternar reprodução |
| 98 | [Jellyfin](https://f-droid.org/packages/org.jellyfin.mobile/) | `org.jellyfin.mobile` | 2.7.3 (2070399) | ARM64 | Reproduzir biblioteca local via servidor de teste |
| 99 | [Tusky](https://f-droid.org/packages/com.keylesspalace.tusky/) | `com.keylesspalace.tusky` | 33.1 (145) | ARM64 | Abrir publicação de instância de laboratório e seguir link |
| 100 | [Joplin](https://f-droid.org/packages/net.cozic.joplin/) | `net.cozic.joplin` | 3.7.14 (2097823) | ARM64 | Alternar edição e prévia de nota com anexo |
