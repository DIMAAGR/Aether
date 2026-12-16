# Corpus Android 15 · AET-062, AET-070 e AET-118

Lote `m05-suite-0d7583e455`. [Inventário, certificados, permissões e dependências](inventory.json). A coluna Activity conta entradas launchable-activity de aapt2. Zero exige verificar aliases ou intents. O PackageManager hospedado ainda não resolveu essas Activities. O perfil indica a partição de origem, sem conceder privilégios.

| Aplicativo | Origem | Versão | SDK mín./alvo | DEX | Activity | Bloqueio |
|---|---|---|---|---|---|---|
| ExactCalculator | AOSP | — | — | — | — | ausente da imagem |
| DeskClock | AOSP app | 15 | 35/30 | 1 | 1 | fora do perfil próprio |
| Calendar | AOSP app | 15 | 35/30 | 1 | 1 | fora do perfil próprio |
| Gallery2 | AOSP app | 1.1.40030 | 35/28 | 1 | 1 | fora do perfil próprio |
| DocumentsUI | AOSP priv-app | 15 | 29/35 | 1 | 0 | fora do perfil próprio |
| Contacts | AOSP priv-app | 1.7.34 | 34/34 | 1 | 1 | fora do perfil próprio |
| Music | AOSP app | 15 | 35/30 | 1 | 0 | fora do perfil próprio |
| SoundRecorder | AOSP | — | — | — | — | ausente da imagem |
| Settings | AOSP priv-app | 15 | 35/35 | 3 | 0 | limite de 16 MiB |
| Camera2 | AOSP app | 2.0.002 | 35/1000 | 1 | 0 | fora do perfil próprio |
| LatinIME | AOSP app | 15 | 21/30 | 1 | 1 | limite de 16 MiB |
| Launcher3 | AOSP priv-app | 15 | 35/35 | 7 | 0 | limite de 16 MiB |
| Dialer | AOSP priv-app | 23.0 | 35/30 | 1 | 1 | fora do perfil próprio |
| Messaging | AOSP app | 1.0.001 | 35/24 | 1 | 1 | fora do perfil próprio |
| com.darkempire78.opencalculator | F-Droid | 3.2.0 | 21/34 | 1 | 1 | fora do perfil próprio |
| org.fossify.notes | F-Droid | 1.7.0 | 26/36 | 1 | 0 | fora do perfil próprio |
| org.fossify.clock | F-Droid | 1.6.0 | 26/36 | 1 | 0 | fora do perfil próprio |
| net.gsantner.markor | F-Droid | 2026.10.0 | 21/35 | 2 | 4 | fora do perfil próprio |
| org.fossify.calendar | F-Droid | 1.12.2 | 26/36 | 1 | 0 | fora do perfil próprio |
| me.zhanghai.android.files | F-Droid | 1.7.5 | 23/36 | 2 | 1 | fora do perfil próprio |
| org.fossify.filemanager | F-Droid | 1.6.5 | 26/36 | 1 | 0 | fora do perfil próprio |
| org.fossify.gallery | F-Droid | 1.14.3 | 26/36 | 1 | 0 | limite de 16 MiB |
| org.fossify.contacts | F-Droid | 1.6.0 | 26/36 | 2 | 0 | fora do perfil próprio |
| org.wikipedia | F-Droid | r/50622-r-2026-12-02 | 24/37 | 3 | 1 | limite de 16 MiB |
| de.danoeh.antennapod | F-Droid | 3.13.0 | 23/36 | 1 | 1 | fora do perfil próprio |
| org.schabi.newpipe | F-Droid | 0.29.3 | 23/35 | 3 | 1 | limite de 16 MiB |
| org.videolan.vlc | F-Droid | 3.7.2 | 17/36 | 6 | 1 | limite de 16 MiB |
| net.sourceforge.opencamera | F-Droid | 1.57 | 23/36 | 2 | 1 | fora do perfil próprio |
| org.localsend.localsend_app | F-Droid | 1.19.0 | 24/37 | 1 | 1 | limite de 16 MiB |

Cada linha ficou bloqueada antes da instalação. Abertura, quadro, entrada, resposta funcional, persistência, fechamento e reabertura não foram exercitados. Nenhuma conclusão de compatibilidade parcial ou integral. A assinatura verificada pelo SDK não substitui a autorização do Aether.
