# AET-154 — Catálogo progressivo de compatibilidade

**Estado:** aberta (18/12/2026). O catálogo recebe evidências desde M07.
**Dependências:** [AET-062](062-admissao-apks-terceiros.md) (admissão), [AET-118](evidencias/118/README.md) (baterias), [AET-149](149-confinamento-hospedado.md) (worker confinado), [AET-152](152-latencia-de-interacao.md) (latência), [AET-153](153-mediaplayer-system-server.md) (multimídia).

## Seleção vigente em 21/12/2026

A [coorte oficial](../docs/roadmap/coortes-pos-m06.md) incorpora as dez substituições da [auditoria](evidencias/154/auditoria/README.md). O Notes passa a M07 e o provedor IME entra em M10. Os [dez controles históricos](../docs/roadmap/controles-regressao-coortes.md) permanecem disponíveis para regressões seletivas. As vagas não concedem admissão nem alteram classificações funcionais.

## Pedido do mantenedor (18/12/2026)

- Iniciar uma frente paralela de expansão da compatibilidade com aplicativos reais, sem interromper as otimizações estruturais. As duas frentes avançam juntas.
- **Catálogo progressivo, não critério de saída.** A amostra de 20 aplicativos é histórica. Avaliar os cenários da [coorte de cada marco](../docs/roadmap/coortes-pos-m06.md), preservando os critérios de aceite.
- **Sem exceções por aplicativo.** Toda correção beneficia genericamente os aplicativos que usam o mesmo contrato Android.
- **Cadência:** um aplicativo novo a cada três builds, preservando as regressões dos anteriores.
- **Prioridade inicial:** Fossify Calculator, Fossify Notes, AOSP Music e OpenCalc.
- **Multimídia.** AOSP Music e Fossify Music Player também servem para investigar os contratos de multimídia da AET-153, com uma fixture mínima de `MediaPlayer` ao lado dos apps reais.

## Antes de admitir cada APK

Analisar e registrar:

- procedência: repositório, assinatura e build reprodutível;
- manifesto;
- dependências e tecnologias (Kotlin, Compose, Room, Flutter, motores de jogo);
- bibliotecas nativas e ABIs;
- serviços, receivers e providers;
- permissões;
- contratos Android exigidos.

A admissão continua sendo uma linha revisada em `admitted-apps.lock`, com digest, assinante, pacote, versão, launcher e targetSdk ([ADR 079](../docs/decisions/decisoes.md)). O confinamento do worker é a fronteira de segurança.

## Registro por aplicativo

Cada aplicativo tem uma ficha com:

- **Uso:** instalação, inicialização, apresentação, cliques e digitação, navegação.
- **Comportamento:** diálogos e janelas secundárias, funcionalidades principais, persistência, ciclo de vida e estabilidade.
- **Recursos e desempenho:** consumo de CPU, GPU e memória; latência e desempenho comparados ao Android de referência.
- **Lacunas:** contratos ausentes ou incompletos.

O encerramento do M07 exige as tarefas e validações do marco e pelo menos [18 aplicativos distintos com Perfect no QuickCore](../docs/roadmap/coortes-pos-m06.md#m07--instalação-e-navegação-local). Registrar os percursos completos por pacote, com evidência de execução.

A classificação final usa a escala do README: Perfect, Usable, Partial, Boots, Broken ou Untested.

**Bateria exigida para Perfect.** Decisão do maintainer em 21/12/2026. Todo aplicativo passa por uma bateria completa antes de receber Perfect. Abrir não basta. No QuickCore, com evidência por item:

1. Primeira abertura após instalar, abertura seguinte e reabertura após fechar.
2. Fluxos principais do aplicativo, inclusive menus, diálogos, configurações e troca de tela.
3. Clique, rolagem e gestos usados pelo aplicativo.
4. Digitação com teclado físico, acentos, seleção, copiar e colar, quando houver texto.
5. Dados e preferências preservados depois de fechar e reabrir.
6. Idioma, tema, redimensionamento e perda de foco.
7. Abertura, latência de interação e memória medidas.
8. Encerramento normal e nenhuma falha fatal nos logs ([ADR 084](../docs/decisions/decisoes.md#adr-084--falha-fatal-nos-logs-reprova-o-caso-positivo)).

Um item que não se aplica é declarado com o motivo. Um item não executado ou reprovado impede Perfect.

## Catálogo

| # | Aplicativo | Pacote | Origem | No cache local | Estado |
|---:|---|---|---|---|---|
| 1 | Fossify Calculator | org.fossify.math | APK do mantenedor (`calculator-10-foss-release.apk`) | sim | Admitido (AET-149). Faltam janelas secundárias (diálogo do histórico) e a recuperação do `packages.xml` |
| 2 | Fossify Notes | org.fossify.notes | F-Droid 1.7.0 (5a56e0e3…) | sim (`target/compat`) | Inspeção estática de 16/12 |
| 3 | OpenCalc | com.darkempire78.opencalculator | F-Droid 3.2.0 (26426138…) | sim | Inspeção estática de 16/12 |
| 4 | Markor | net.gsantner.markor | F-Droid 2026.10.0 (c29412e0…) | sim | Inspeção estática de 16/12 |
| 5 | Fossify Clock | org.fossify.clock | F-Droid 1.6.0 (43cf9f0e…) | sim | Inspeção estática de 16/12 |
| 6 | Fossify Music Player | org.fossify.musicplayer | F-Droid 1.8.6, código 19 (bdc2adc4…) | sim (`target/compat`) | Inspeção estática de 18/12, assinante igual ao da Fossify Calculator |
| 7 | AOSP Music | com.android.music | imagem de referência arm64-v8a-35_r02 (1ae9e773…) | sim (`Music.apk`) | Stub sem launcher (ver procedência abaixo). Variante a decidir |
| 8 | Fossify Gallery | org.fossify.gallery | F-Droid 1.14.3 (2d330eda…) | sim | Inspeção de 16/12: limite de 16 MiB |
| 9 | Fossify Calendar | org.fossify.calendar | F-Droid 1.12.2 (2825816d…) | sim | Inspeção estática de 16/12 |
| 10 | Unitto | (a confirmar) | F-Droid | não | Não testado |
| 11 | Material Files | me.zhanghai.android.files | F-Droid 1.7.5 (2fe900bf…) | sim | Inspeção estática de 16/12 |
| 12 | Fossify File Manager | org.fossify.filemanager | F-Droid 1.6.5 (ba653ead…) | sim | Inspeção estática de 16/12 |
| 13 | Audio Recorder (Axet) | (a confirmar) | F-Droid | não | Não testado |
| 14 | Saber | (a confirmar) | F-Droid ou GitHub | não | Não testado (Flutter) |
| 15 | AnkiDroid | (a confirmar) | F-Droid | não | Não testado |
| 16 | AntennaPod | de.danoeh.antennapod | F-Droid 3.13.0 (61ebc5e7…) | sim | Inspeção estática de 16/12 |
| 17 | Aalvated | (a confirmar com o mantenedor) | — | não | Não testado |
| 18 | VLC | org.videolan.vlc | F-Droid 3.7.2 (e748c3e0…) | sim | Inspeção estática de 16/12 |
| 19 | NewPipe | org.schabi.newpipe | F-Droid 0.29.3 (57622843…) | sim | Inspeção estática de 16/12 |
| 20 | Mindustry | (a confirmar) | F-Droid | não | Não testado (motor de jogo) |
| 21 | F-Droid | org.fdroid.fdroid | F-Droid 2.0.3 (dac55a0d…) | sim | [Inspeção estática de 20/12](evidencias/154/catalogo.md), alvo 37, admissão e execução pendentes |

Os digests vêm do [inventário de 16/12](evidencias/118/inventory.json). Uma versão mais nova exige conferir de novo a assinatura e o digest.

## Bateria estática do build 52 (18/12/2026)

A bateria rodou sobre as cópias privadas já conferidas, sem executar código dos APKs:

- Fossify Calculator;
- Fossify Music Player;
- `Music.apk` da referência;
- `aosp-music.apk`;
- o instalador Uptodown.

Todos os passos foram aprovados, como no build 49:

- a calculadora, admitida, passou também no `install --check`;
- nos demais, a instalação e a execução sem linha revisada foram recusadas antes de qualquer worker, sem ambiente novo.

O build 52 não mudou a admissão. Resultados em `external/*-b52.jsonl`. A próxima rodada vem dentro de 3 a 5 builds.

## Procedência dos APKs de multimídia (18/12/2026, build 49)

Bateria estática (`tasks/evidencias/118/external_battery.sh`), sem executar código do APK. Em todos os casos a instalação e a execução sem linha revisada foram recusadas antes de qualquer worker, sem ambiente novo. Resultados em [external/](evidencias/118/external/).

| Arquivo | Pacote · versão | Assinante | Leitura |
|---|---|---|---|
| `uptodown-org.fossify.musicplayer.apk` (011000da…), trazido pelo mantenedor | `com.uptodown` 7.49, alvo 36 | 822b9ca1… | **Não é o Fossify Music Player.** É o instalador da loja Uptodown, com `INSTALL_PACKAGES`, `DELETE_PACKAGES`, `ACCESS_SUPERUSER`, `QUERY_ALL_PACKAGES`, contas e identificador de anúncios. Descartado para o catálogo. [Bateria](evidencias/118/external/fossify-musicplayer-uptodown-b49.jsonl) |
| `org.fossify.musicplayer_19.apk` (bdc2adc4…), baixado de `f-droid.org/repo` | `org.fossify.musicplayer` 1.8.6, mínimo 26, alvo 36, launcher por alias | **affdb124…, o mesmo da Fossify Calculator admitida** | Procedência conferida. Serviço de reprodução em primeiro plano (`FOREGROUND_SERVICE_MEDIA_PLAYBACK`), `READ_MEDIA_AUDIO`, `MODIFY_AUDIO_SETTINGS`, 2 serviços, 2 provedores, 4 receptores, uma biblioteca ARM64 alinhada a 16 KiB. Alvo acima da API 35 de referência. [Bateria](evidencias/118/external/fossify-musicplayer-b49.jsonl) |
| `Music.apk` da imagem de referência (1ae9e773…) | `com.android.music` 15, mínimo 35, alvo 30 | a40da80a… (chave da plataforma da imagem) | **Stub:** 10 classes, sem activity de launcher, só `AudioPreview` e `MusicPicker`. É o caminho de `VIEW` de áudio do Android 15, útil como cliente de `MediaPlayer`, mas não um player navegável. [Bateria](evidencias/118/external/aosp-music-reference-b49.jsonl) |
| `aosp-music.apk` (2715e73f…), trazido pelo mantenedor | `com.ishacker.android.music` 1.3.6, mínimo 9, alvo 25 | de5dfab8… (não fixado) | Port do AOSP Music clássico por terceiro, sem fonte de publicação conferida. Pede `WRITE_SETTINGS` e `SYSTEM_ALERT_WINDOW`. Fica fora da admissão até o mantenedor indicar a origem. [Bateria](evidencias/118/external/aosp-music-b49.jsonl) |

**Questão ao mantenedor:** qual variante ocupa a vaga do AOSP Music. Pode ser o stub da imagem, aberto por intenção `VIEW` de áudio, o port clássico de origem conferida, ou outra.

## Ordem e cadência

1. **Fossify Calculator até Perfect.** Janelas secundárias (composição de várias camadas, escurecimento, z-order e entrada para a janela focada), recuperação do `packages.xml` e bateria funcional completa.
2. **Fossify Notes, AOSP Music e OpenCalc**, um a cada três builds, com análise prévia, admissão revisada e bateria funcional.
3. **Fixture mínima de `MediaPlayer`** (AET-153), antes ou junto do AOSP Music.
4. Os demais aplicativos, na ordem do catálogo, ajustada pela análise estática.

## Subtarefas

- [x] Catálogo e ficha registrados (18/12).
- [x] Fossify Calculator: investigação das janelas secundárias (só leitura), [origem e evidências](evidencias/169/vinculo-g12.md), menu/Settings/About, transferência e resize.
- [ ] Fossify Calculator: plano e implementação genérica das janelas secundárias.
- [ ] Fossify Calculator: recuperação do `packages.xml` (matriz da AET-125).
- [ ] Fossify Calculator: bateria funcional completa e classificação.
- [x] Procedência dos APKs de multimídia (18/12): Fossify Music Player da F-Droid conferido. O arquivo da Uptodown foi descartado, e a variante do AOSP Music fica em aberto.
- [x] [Análise prévia](evidencias/154/catalogo.md) de Fossify Notes, Music.apk do Android 15 e OpenCalc. O stub é referência por intenção VIEW; a variante navegável permanece a decidir.
- [ ] Fixture mínima de `MediaPlayer` e leitura do AOSP para a AET-153.

## Reavaliação pela AET-169 (19/12/2026)

20/12 · [Plano progressivo de operações](evidencias/154/plano-catalogo.md), seis controles comuns de admissão e 19 operações por aplicativo. [Procedência](evidencias/154/origens-catalogo.md), reconferência dos cinco APKs com o índice F-Droid fixado, Calculator 1.4.0 idêntica ao artefato publicado. O AOSP Music android-9.0.0_r1 possui launcher navegável e target 24, fora da admissão atual. Android 10–15 r1 permanece referência por intenção. Dependências e critérios D/F preservados. Abertura dos novos apps continua dependente da AET-062. Nenhuma classificação funcional nova.

20/12 · O mantenedor pediu ampliar a cobertura enquanto evolui o QuickCore. Os cinco APKs da nova análise estão inventariados com identidade, certificado, manifesto, contratos potenciais, bibliotecas e recusas esperadas. A seleção progressiva inclui cliente F-Droid e Fossify Music Player. Em D e F, separar os critérios de abertura, navegação, persistência, reprodução e ações restritas. A admissão segue o ADR 079. [Evidência](evidencias/154/catalogo.md).

Continua na produção atual. Os apps do catálogo são o conjunto de aceitação das etapas D e F da AET-169, e cada app novo acrescenta seus contratos estáticos à tabela A6. Ver [QuickCore, seção 11](../docs/architecture/quickcore.md#11-tarefas-coordenadas-b6) e o [ADR 085](../docs/decisions/decisoes.md#adr-085--quickcore-como-autoridade-fundamental-do-ambiente-hospedado).
