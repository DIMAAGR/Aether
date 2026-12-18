# AET-154 — Catálogo progressivo de compatibilidade

**Estado:** aberta (18/12/2026). É uma frente paralela às otimizações estruturais do Pós-M06.
**Dependências:** [AET-062](062-admissao-apks-terceiros.md) (admissão), [AET-118](evidencias/118/README.md) (baterias), [AET-149](149-confinamento-hospedado.md) (worker confinado), [AET-152](152-latencia-de-interacao.md) (latência), [AET-153](153-mediaplayer-system-server.md) (multimídia).

## Pedido do mantenedor (18/12/2026)

- Iniciar uma frente paralela de expansão da compatibilidade com aplicativos reais, sem interromper as otimizações estruturais. As duas frentes avançam juntas.
- **Catálogo progressivo, não critério de saída.** Os 20 aplicativos não são critério obrigatório para encerrar o Pós-M06. Nada antecipa o M07 nem altera os critérios existentes sem autorização.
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

A classificação final usa a escala do README: Perfect, Usable, Partial, Boots, Broken ou Untested.

## Catálogo

| # | Aplicativo | Pacote | Origem | No cache local | Estado |
|---:|---|---|---|---|---|
| 1 | Fossify Calculator | org.fossify.math | APK do mantenedor (`calculator-10-foss-release.apk`) | sim | Admitido (AET-149). Faltam janelas secundárias (diálogo do histórico) e a recuperação do `packages.xml` |
| 2 | Fossify Notes | org.fossify.notes | F-Droid 1.7.0 (5a56e0e3…) | sim (`target/compat`) | Inspeção estática de 16/12 |
| 3 | OpenCalc | com.darkempire78.opencalculator | F-Droid 3.2.0 (26426138…) | sim | Inspeção estática de 16/12 |
| 4 | Markor | net.gsantner.markor | F-Droid 2026.10.0 (c29412e0…) | sim | Inspeção estática de 16/12 |
| 5 | Fossify Clock | org.fossify.clock | F-Droid 1.6.0 (43cf9f0e…) | sim | Inspeção estática de 16/12 |
| 6 | Fossify Music Player | org.fossify.musicplayer | F-Droid | não (a obter) | Não testado |
| 7 | AOSP Music | com.android.music | imagem de referência arm64-v8a-35_r02 (1ae9e773…) | sim (`Music.apk`) | Inspeção estática de 16/12 |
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

Os digests vêm do [inventário de 16/12](evidencias/118/inventory.json). Uma versão mais nova exige conferir de novo a assinatura e o digest.

## Ordem e cadência

1. **Fossify Calculator até Perfect.** Janelas secundárias (composição de várias camadas, escurecimento, z-order e entrada para a janela focada), recuperação do `packages.xml` e bateria funcional completa.
2. **Fossify Notes, AOSP Music e OpenCalc**, um a cada três builds, com análise prévia, admissão revisada e bateria funcional.
3. **Fixture mínima de `MediaPlayer`** (AET-153), antes ou junto do AOSP Music.
4. Os demais aplicativos, na ordem do catálogo, ajustada pela análise estática.

## Subtarefas

- [x] Catálogo e ficha registrados (18/12).
- [ ] Fossify Calculator: investigação das janelas secundárias (só leitura).
- [ ] Fossify Calculator: plano e implementação genérica das janelas secundárias.
- [ ] Fossify Calculator: recuperação do `packages.xml` (matriz da AET-125).
- [ ] Fossify Calculator: bateria funcional completa e classificação.
- [ ] Análise prévia de Fossify Notes, AOSP Music e OpenCalc.
- [ ] Fixture mínima de `MediaPlayer` e leitura do AOSP para a AET-153.
