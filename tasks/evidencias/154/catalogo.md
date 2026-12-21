# AET-154 · Referências estáticas para o QuickCore

20/12/2026, etapa C. [Inventário por versão](catalog.json) e [A6 ampliada](../169/contratos-a6.tsv). Cinco APKs inspecionados sem executar código deles. Nenhum deles foi instalado, admitido ou classificado funcionalmente. As verificações de procedência não substituem a reprodução dos builds de origem, ainda pendente.

## Identidade e manifesto

| Pacote | Versão (código) | SDK mínimo / alvo | Esquema API 35 | Serviços / providers / receivers | Nomes A6 |
|---|---|---|---|---|---:|
| org.fdroid.fdroid | 2.0.3 (2000053) | 24 / 37 | v3 | 10 / 4 / 9 | 32 |
| org.fossify.musicplayer | 1.8.6 (19) | 26 / 36 | v2 | 2 / 2 / 4 | 26 |
| org.fossify.notes | 1.7.0 (13) | 26 / 36 | v2 | 2 / 1 / 5 | 22 |
| com.darkempire78.opencalculator | 3.2.0 (53) | 21 / 34 | v3 | 1 / 1 / 1 | 44 |
| com.android.music | 15 (35) | 35 / 30 | v3 | 1 / 0 / 0 | 1 |

Os quatro primeiros vêm da revisão assinada do F-Droid fixada em [compat_sources.py](../../../tests/differential/compat_sources.py). A seleção dos cinco candidatos deste levantamento é local ao instrumento. O cliente recuperado tem o mesmo SHA-256 dac55a0d… da AET-118. No manifesto, os aliases IconCalculatorActivity e panic.CalculatorActivity estão desativados. A CLI 87 e o manifesto concordam em org.fdroid.IconActivity → org.fdroid.MainActivity. Os dois aplicativos Fossify usam o alias SplashActivity.Green e o mesmo signatário affdb124… da Calculator. OpenCalc entra em activities.MainActivity. Os hashes completos, permissões declaradas, componentes, nomes de launcher, tecnologias observadas e licenças constam do inventário.

O APK da imagem Android 15 arm64-v8a-35_r02 coincide com o [inventário da AET-118](../118/inventory.json) por digest do arquivo e do certificado. Foi reutilizada a cópia de Music.apk sem extrair outra imagem. O port com.ishacker.android.music da coluna aosp-music.apk continua separado, com procedência de distribuição pendente. A coluna uptodown-org.fossify.musicplayer.apk representa a loja com.uptodown. As interpretações iniciais de A6 associando essas duas colunas aos players oficiais ficam superadas.

## Dependências e próximos controles

- F-Droid, Fossify Music Player e Notes incluem a mesma lib/arm64-v8a/libandroidx.graphics.path.so, SHA-256 41e9a793c43a0f4fddb19e33f346bace464f30f888ba7b9eaf96294ea115bfb6. Dados ZIP alinhados a 16 KiB. Três segmentos PT_LOAD AArch64 com alinhamento 0x4000, congruência de endereços e offsets e sem escrita e execução simultâneas. DT_NEEDED de libm.so, libdl.so e libc.so. Investigar a carga somente quando solicitada. Há descritores Kotlin, Compose e Room nos três. OpenCalc e Music.apk sem bibliotecas em lib/*. As strings DEX não provam execução nem permitem excluir código ofuscado.
- F-Droid declara serviços de sincronização e instalação, permissões de rede, consulta e instalação de pacotes. Em D e F distinguir abertura offline, consulta do próprio pacote, navegação e tentativa de ação restrita. Preservar recusa de instalação, inventário alheio e rede sem autorização. Nenhuma dessas capacidades vira pré-requisito de inicialização por causa do manifesto.
- Fossify Music Player declara PlaybackService, READ_MEDIA_AUDIO, FOREGROUND_SERVICE_MEDIA_PLAYBACK, POST_NOTIFICATIONS e MODIFY_AUDIO_SETTINGS. Aparecem referências a AndroidX Media3, AudioTrack, MediaSession e MediaStore. Investigar acesso negado, seleção de insumo próprio de [M4](../153/amostras.md), foco, início, pausa, busca e liberação. Confirmar os despachos de cada operação antes de atribuir responsabilidades. A citação de midi também ocorre em Notes e não demonstra reprodução de MIDI.
- Music.apk da imagem contém AudioPreview e MusicPicker, sem MAIN/LAUNCHER. O descritor android.media.MediaPlayer e a referência MediaSession justificam investigar VIEW com URI e concessão de leitura restrita ao arquivo de teste. Controle negativo com concessão ausente ou revogada. Não inventar um launcher. A fixture media da AET-153 separa o JNI do player do caminho de seleção de arquivo.
- Notes permite isolar edição, teclado, persistência local e restauração após reabrir. Tratar alarme e widget como operações independentes. No OpenCalc conferir lançamento direto, aritmética, navegação e retorno sem conceder sobreposição ou tela cheia privilegiada. Não inferir AppOps obrigatório pelo nome no DEX.
- Após revisão para admissão individual, manter em cada regime resultados distintos para instalação, abertura, apresentação, interação, persistência e saída. Registrar lacunas de contrato e a primeira falha causal. ADRs 079, 084 e 085 permanecem aplicáveis.

A6 passou de cinco para nove colunas de APKs com as 141 linhas originais. O cliente F-Droid já tinha coluna e suas 32 marcações foram reconfirmadas. A união passou de 41 para 54 nomes. Novas citações em account, appwidget, batterymanager, captioning, consumer_ir, device_policy, launcherapps, media_metrics, media_projection, media_router, midi, textservices e tv_input. A [B2](../169/matriz-b2.tsv) continua sendo a fotografia das cinco colunas originais e da baseline b55. Nenhuma regra de boot ou oferta foi alterada.

## Reprodução e evidências

macOS ARM64, Python 3, SDK Build Tools 36.1.0, apkanalyzer do SDK, NDK 28.2.13676358, CLI 0.10.10 build 87. Usar o cache original da AET-118 em target/compat. A verificação de entrada exige a imagem Music.apk previamente extraída e os hashes fixados. Comandos a partir da raiz via evidence-run, com diretório de saída novo. O coletor preservou a máscara original por meio do subprocesso.

```sh
python3 -B tasks/evidencias/154/catalog_a6.py target/catalog-154-03
cmp target/catalog-154-03/catalog.json tasks/evidencias/154/catalog.json
cmp target/catalog-154-03/contratos-a6.tsv tasks/evidencias/169/contratos-a6.tsv
python3 -B -m unittest discover -s tasks/evidencias/154 -p 'test_*.py'
```

Registros locais run-20261220, sobre 0f4fb621 e reconferência sobre 03153419. Índice 215415.3JLJHo26, recuperação 215436.3a18Jw0K, primeira extração 215538.osMbfxaG, CLI inspect e inspect --signature 215623.PRHKuMqt, llvm-readelf -hlWd sobre a biblioteca comum 215641.rQcyY56o. O keytool avisou sobre a assinatura SHA1withRSA do certificado do repositório. O índice teve a entrada assinada, impressão do signatário e digest fixos verificados. O apksigner emitiu aviso de acesso nativo do Java. Não houve alteração de política ou permissões.

215703.ClOSyp78 confrontou o manifesto com a CLI e os signatários com o SDK. 215742.eVoCqdiM aprovou três testes locais de preservação, repetição e recusa de alteração e truncamento. 215742.p3RhhWKU comparou byte a byte as 13 colunas originais com 0f4fb621. 220044.klLLoNae e 220051.9BBKyDj2 regeneraram os dois artefatos de modo idêntico e verificaram B2 sem mudanças.

### Instalações inativas em 20–21/12

AET-062 avançou o diagnóstico frio dos dois candidatos. Notes pinado foi instalado parado no build 93 e recusou o vínculo do launcher singleTask. OpenCalc pinado recusou dependências Java opcionais no 93, passou a instalação inativa no build 94 depois da resolução por inventário fixado, e continuou recusado no vínculo launcher. Os dois volumes preservam a identidade do APK/assinatura, CE/DE e a admissão pendente. Nenhuma classificação funcional ou execução dos candidatos foi feita. [Evidência do 93](../062/contratos-vinculo-c.md) · [Evidência do 94](../062/bibliotecas-opcionais-plano.md#build-94--comprovação-cli-em-21122026).
