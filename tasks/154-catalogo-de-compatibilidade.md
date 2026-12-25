# AET-154 — Catálogo progressivo de compatibilidade

**Estado:** aberta (18/12/2026). O catálogo recebe evidências desde M07. Em 23/12/2026 o mantenedor passou a tarefa para o M08, porque ela atravessa vários marcos.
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

O encerramento do M07 exige as tarefas e validações do marco e pelo menos [14 aplicativos distintos com Perfect no QuickCore](../docs/roadmap/coortes-pos-m06.md#m07--instalação-e-navegação-local). Registrar os percursos completos por pacote, com evidência de execução.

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

## Selos no QuickCore

Mac ARM64, macOS 27, builds 116 e 119 em 22/12/2026. Sessões gráficas roteirizadas, com cada imagem conferida. Faltam a reconfirmação integrada do M07 e uma volta completa feita por uma pessoa. Tempos medidos com o Mac de 8 GB em swap: mediana e faixa da CLI até a primeira imagem, memória em repouso, e p50 e p95 da entrada em um percurso.

| Item | Calculator 1.4.0 | CalcYou 5.3 | Unitto Titanium yellow | OpenCalculator 3.2.0 |
| --- | --- | --- | --- | --- |
| SHA-256 do APK | 7c5443c22d6d… | ca9e0a308c01… | 84867d992141… | 2642613868a8… |
| 1. Abrir e reabrir | cb3e1ee1 | 5ea77004 | b6851513 | 249995a2 |
| 2. Fluxos e telas | 933abca3, 410f86a3, d88c56db | 82db2dd8, da96a20b, 17389a20 | 192785d9, e6d6ff8c | 225a0544, 6eb0821b |
| 3. Clique, rolagem e gestos | 410f86a3 | 5ea77004 | b6851513 | 633ea3c9 |
| 4. Texto | Sem campo de texto. O toque longo no resultado chama a área de transferência, f61a2c3f | 60f85816 | 530b7839 | 249995a2 |
| 5. Dados preservados | Histórico, cb3e1ee1 | O app não guarda conta nem ajuste | Histórico e tema, b6851513 | Histórico, 249995a2 |
| 6. Idioma | eb2258c1, 479524f9 | O app não declara idiomas nem tem ajuste | d1d4f2a7 | aa9676cc |
| 6. Tema | 4eeda33c, f4ffda69 | O app não tem ajuste | b6851513 | 2cfcadb1 |
| 6. Redimensionar e perder o foco | 933abca3 | 60f85816 | 530b7839 | 2cfcadb1 |
| 7. Abertura (ms) | 3419 (3061 a 3753) | 3913 (3301 a 8013) | 3560 (3417 a 3893) | 3790 (3612 a 4730) |
| 7. Memória em repouso (MiB) | 154 | 148 | 203 | 184 |
| 7. Entrada p50 e p95 (ms) | 65,5 e 1301 | 53,4 e 600 | 71,9 e 150 | 56,3 e 483 |
| 8. Saída 0 sem falha fatal | todos os casos | todos os casos | todos os casos | todos os casos |

| Item | Converter NOW 4.7.0 | Flutter McSweepy 1.1.0 | Calculator++ 2.3.3 |
| --- | --- | --- | --- |
| SHA-256 do APK | db227b14a962… | c701af040deb… | b11ac8828061… |
| 1. Abrir e reabrir | 6adcba59, b8d867ba | 8e6689ab, 249b6683 | 30e5bf9c, 02341687 |
| 2. Fluxos e telas | Converter e mudar de unidade 7fb577a0, ajustes 6adcba59, importar 09e622ed, exportar 92804ec0 | Vitória e próxima fase 1729184a, derrota e novo jogo 23a53b43 | Conta 9a2f9f25, ajustes e diálogos e7535921, menu de contexto e gráfico de `x^2` d22da26b, histórico 02341687 |
| 3. Clique, rolagem e gestos | defeb639, 7fb577a0 | 59bd8d1b, 7d4f1fd0 | b0fc1150, d22da26b |
| 4. Texto | f904b5a9 | Sem campo de texto | 9a2f9f25 |
| 5. Dados preservados | Ajustes, tema e idioma, b8d867ba, 84013c2d | O jogo não guarda partidas | Conta, histórico, idioma e tema, 02341687 |
| 6. Idioma | Español, 14596e7a, 84013c2d | O app não declara idiomas nem tem ajuste | Português, 30e5bf9c |
| 6. Tema | Escuro, 14596e7a, 84013c2d | O app não tem ajuste | Metro Purple, 30e5bf9c, 02341687 |
| 6. Redimensionar e perder o foco | f904b5a9 | 23a53b43, 7d4f1fd0 | 02341687 |
| 7. Abertura (ms) | 4768 (4625 a 5430) | 4749 (4516 a 11325) | 2889 (2644 a 3093) |
| 7. Memória em repouso (MiB) | 480 | 361 | 392 |
| 7. Toque até a imagem, p50 e p95 (ms) | 47,8 e 77,3, ce62c3a4 | 56,7 e 72,2, 59bd8d1b | 16,4 e 38,0, b0fc1150 |
| 8. Saída 0 sem falha fatal | todos os casos | todos os casos | todos depois da correção |

**Calculator++.** A bateria encontrou uma queda ao tocar no resultado (fcc77a73). Todo menu de contexto do Android usa `TYPE_APPLICATION_ATTACHED_DIALOG`, que nomeia uma janela em vez da Activity, e a sessão recusava. Corrigido por contrato no build 120, com controles negativos em teste.

**Converter NOW.** As taxas de câmbio usam a rede e ficam para o M11. Sem rede, o app avisa e usa as taxas embutidas. Na primeira abertura depois de instalar, o primeiro toque pode esperar os shaders, 907 ms em 7fb577a0. Nas seguintes eles vêm do cache. Voltar com o menu lateral aberto não fecha o menu. No [Android de referência](evidencias/172/referencia/converter-drawer-back.png) também não: o app sai para a tela inicial.

### Perfect com um limite de outro marco

**Decisão do mantenedor em 23/12/2026.** O que depende de outro marco fica anotado e não impede o Perfect do M07.

| App | O que ainda não funciona | Marco |
| --- | --- | --- |
| Clock You, Fossify Clock | O alarme toca sem som | M08 |
| Fossify Calendar, Fossify Notes | Imprimir não faz nada | M16 |
| Fossify Gallery | O vídeo abre e mostra a duração, mas sem imagem, som ou miniatura | M08 |
| Markor | Abrir a prévia, ou compartilhar como imagem, PDF ou captura, **fecha o app**. Precisa de WebView | M16 |
| VLC 3.7.2 | Saída de áudio ausente (`libaudioeffect_jni.so`/`libOpenSLES`) e `ThumbnailUtils.createVideoThumbnail` (`NumberFormatException` capturado no scan inicial; `ThumbnailerWorker.cpp` gera `thumbnails/1.jpg` e `2.jpg`) — exige `media.player`/`IMediaMetadataRetriever` e áudio | M08 |

**Clock You 13.0.** Passou em todos os itens, menos o som: o alarme abre a tela na hora marcada e fica mudo, `Failed to play ringtone: setDataSource failed` (bad90599). A reprodução é da [AET-173](173-reproducao-audio.md), no M08.

| Item | Clock You 13.0, SHA-256 0f07bfefd186… |
| --- | --- |
| 1. Abrir e reabrir | bad90599, 597e5c63 |
| 2. Fluxos e telas | Alarme dispara bad90599, temporizador zera, abre a tela e é dispensado c521816e, cronômetro minimizado c521816e, relógio mundial 916e1dfa, exportar 54a477b7, importar em instalação nova d67cfd88 |
| 3. Clique, rolagem e gestos | c4de78a4, 192745bf, c521816e |
| 4. Texto | "Café às 8", bad90599 |
| 5. Dados preservados | Alarme 597e5c63, tema cc2a4392, idioma b8e2e1b5 |
| 6. Idioma, tema, redimensionar e perder o foco | Türkçe 9b94d2da, escuro 916e1dfa, b8e2e1b5 |
| 7. Abertura (ms) e memória em repouso (MiB) | 3198 (2955 a 3691), 174 |
| 7. Toque até a imagem, p50 e p95 (ms) | 20,3 e 57,2, 45 toques, c4de78a4 |
| 8. Saída 0 sem falha fatal | todos os casos depois das correções |

A bateria achou duas quedas, corrigidas por contrato:

- **Temporizador ao zerar (784c586d).** Um serviço abre a tela sem Activity de origem e com `FLAG_ACTIVITY_NO_USER_ACTION`. A sessão recusava as duas coisas. Agora a tela abre numa tarefa, sem resultado, e a Activity pausada não recebe `onUserLeaveHint`, como no Android 15. Um token desconhecido continua recusado.
- **Tela do Mac apagada (5eade2f0).** O macOS descarta os quadros de qualquer janela, e as oito tentativas do primeiro quadro acabavam quando a tela voltava. A janela agora não gasta tentativas com a tela apagada nem nos dois segundos seguintes. O controle em `window_checks.swift` passa. A sessão real com a tela apagada ainda não foi repetida.

Um arrasto que começa em x=1060, na borda dos ajustes, não rola a lista. No meio rola (192745bf). Não foi comparado com o Android de referência.

**Fossify Clock.** O alarme dispara na hora e publica a notificação, mas sem som. O roteiro imita o launcher, então falta ver o aviso na Central de Notificações do Mac com o launcher real do app.

| Item | Fossify Clock, SHA-256 43cf9f0ec45f… |
| --- | --- |
| 1. Abrir e reabrir | 6672ba4d, 8a2d71dc, ee4fdece |
| 2. Fluxos e telas | Abas 22b9a4e1, alarme dispara e notifica 59cb863d, temporizador zera e notifica 106b53d4, cronômetro minimizado 1ae2156e, fusos fd9c8897, ajustes ea52e581, exportar ad01ed47, importar em instalação nova b501985a |
| 3. Clique, rolagem e gestos | 250b34cb, 64a7ad39, ea52e581 |
| 4. Texto | "Café às 8", 6672ba4d, 59cb863d |
| 5. Dados preservados | Alarme f024dc2c, tema ee4fdece, idioma 45c54d1b |
| 6. Idioma, tema, redimensionar e perder o foco | Português 9e724637, escuro 8a9787a2, estreito c2b1ff9a, 1ae2156e |
| 7. Abertura (ms) | 3283 (3160 a 5353), 5 execuções no build local n38 |
| 7. Memória em repouso (MiB) | 239 em duas execuções e 448 em três. O relógio redesenha a cada segundo. Causa das duas faixas não investigada |
| 7. Toque até a imagem, p50 e p95 (ms) | 42,7 e 50,3, 40 trocas de aba, 250b34cb |
| 8. Saída 0 sem falha fatal | todos os casos depois das correções |

A bateria achou três faltas, corrigidas por contrato: o fechamento com um diálogo animando ([AET-172](172-navegacao-local.md)), o pedido de uma permissão de tela cheia que o app já tinha e a notificação perdida do serviço de alarme ([AET-185](185-notificacoes-macos.md)).

**Fossify Calendar.** Tocar em Print não faz nada, porque o Aether não tem serviço de impressão, previsto para o M16. A mesma questão vale para o Notes.

| Item | Fossify Calendar 1.12.2, SHA-256 2825816d0a97… |
| --- | --- |
| 1. Abrir e reabrir | 7f47a35c, 017f367c |
| 2. Fluxos e telas | Evento com lembrete que dispara e notifica 7f47a35c, tarefa diária e visões 6d570dd2, feriados e busca e1f262f5, editar e apagar 48ac6002, exportar fa3df5f0, importar em instalação nova 9a670c30, compartilhar bf7e2bf8 |
| 3. Clique, rolagem e gestos | 7a592264, 1bbb0032, trocar de mês arrastando 5c2571d8 |
| 4. Texto | "Café com São João", 7f47a35c, 48ac6002 |
| 5. Dados preservados | Evento 017f367c, tema 48696779, idioma 5c2571d8 |
| 6. Idioma, tema, redimensionar e perder o foco | Português 6cbdb2de, escuro 5eefda4d, estreito e minimizado 48696779 |
| 7. Abertura (ms) e memória em repouso (MiB) | 3244 (3042 a 3445), 293, 5 execuções no build local n40 |
| 7. Toque até a imagem, p50 e p95 (ms) | 68,2 e 74,1, 40 trocas de mês, 7a592264 |
| 8. Saída 0 sem falha fatal | todos os casos |

Aniversários de contatos pedem a permissão e voltam ao mês sem importar nada: o Aether ainda não tem contatos do sistema (7a80300b). Uma abertura caiu com a tela do Mac bloqueada (a2a26289), e as duas repetições passaram.

A bateria achou duas faltas, corrigidas por contrato: o lembrete chegava sem banner ([AET-185](185-notificacoes-macos.md)), e o painel de arquivos do Mac não abria quando o app perguntava uma permissão antes. O clique que autoriza o painel vale um segundo e vencia enquanto a pergunta era lida (96de7f15). Agora ele volta a valer quando o usuário toca em Permitir. Negar, ou uma pergunta sem clique, não libera painel nenhum.

**Markor.**

| Item | Markor 2026.10.0, SHA-256 c29412e02d03… |
| --- | --- |
| 1. Abrir e reabrir | b22a5321, b6ab0c22, 9bd52996 |
| 2. Fluxos e telas | Abas, menus e seleção 0c847fbd, To-Do, QuickNote e informações 1ac9762b, criar nota b80ce48d, renomear, criar pasta e buscar 3a2db8b8, ordenar 4f080ba6, apagar e ajustes 224314ff, importar 5d39b03c, compartilhar texto 38f8936c e arquivo af8c5b4e |
| 3. Clique, rolagem e gestos | 0c847fbd, 78d111c5, a56ec82e |
| 4. Texto | "Reunião às 9" b80ce48d, selecionar, copiar e colar d39f93e9 |
| 5. Dados preservados | Arquivos b6ab0c22, tema e7ed53ae, idioma 9bd52996 |
| 6. Idioma, tema, redimensionar e perder o foco | Português 7b18543a, escuro 569ed374, estreito, tela cheia, minimizado e sem foco 7a109e50 |
| 7. Abertura (ms) e memória em repouso (MiB) | 3224 (2917 a 3477), 414, 5 execuções no build local n48 |
| 7. Toque até a imagem, p50 e p95 (ms) | 38,4 e 55,0, 45 toques, a56ec82e |
| 8. Saída 0 sem falha fatal | todos os casos depois das correções, menos a prévia, d4024e3b |

O app declara uma lista de provedores com a consulta `queryContentProviders`, que o Aether não respondia. Compartilhar um arquivo não fazia nada (38f8936c). Agora responde com os provedores do próprio app. As outras faltas da bateria estão na [AET-172](172-navegacao-local.md) e no [diário](../docs/progress/engineering-log.md): digitação em nota nova, tema escuro e Voltar.

Clicar abaixo do texto não desfaz a seleção (ace6047f). No Android de referência também não.

**Fossify Gallery.**

| Item | Fossify Gallery, SHA-256 2d330eda6157… |
| --- | --- |
| 1. Abrir e reabrir | 60d56754, 026537ba |
| 2. Fluxos e telas | Cortar, filtrar e salvar 942abc94, 7ffb8384, 4fc489c6, girar d934bb13, redimensionar a foto 34b47fef, apresentação 46a845a6, ordenar e filtrar 1cc3198c, pasta nova 637c3ec0, renomear 7c964e58, copiar, mover, apagar e lixeira 18ce676c, 9e2a74d0, compartilhar 752eecfd, "Open with" 270a46a9, ajustes 7dab92d8 |
| 3. Clique, rolagem e gestos | Seleção com toque longo c7862499, 9a30bc09 |
| 4. Texto | "Viagem à praia" 637c3ec0, renomear 7c964e58 |
| 5. Dados preservados | Fotos no armazenamento comum 4fc489c6, tema 026537ba, idioma 1226ba30 |
| 6. Idioma, tema, redimensionar e perder o foco | Português 4dd4cd44, escuro 60d56754, janela 228bcf4a, c95d3427, 2b5255df |
| 7. Abertura (ms) e memória em repouso (MiB) | 4267 (4238 a 4494), 268, 5 execuções no build local n55 |
| 7. Toque até a imagem, p50 e p95 (ms) | 12,5 e 73,6, 42 toques, 9a30bc09 |
| 8. Saída 0 sem falha fatal | todos os casos depois das correções |

Tocar um vídeo derrubava o app (4f3de265). O `media.player` devolvia uma lista de codecs nula, e o r1 então os procurava no próprio processo, onde `Codec2Client` aborta sem o gerenciador de hardware. Agora a lista existe e está vazia. O app lê a duração, não mostra imagem e continua (8bd8b54d). A primeira busca pode vir vazia na primeira abertura, por uma corrida do próprio app.

**Fossify File Manager.**

| Item | Fossify File Manager, SHA-256 ba653eade094… |
| --- | --- |
| 1. Abrir e reabrir | a8aa3867, 3225db4b |
| 2. Fluxos e telas | Criar pasta e arquivo ea8c817e, 4705874b, editar texto 58e97e57, renomear feb3d85b, copiar 774d591d, mover 6a8af588, apagar 07bc3897, compactar 23573149, abrir e extrair zip 0e4c76f0, propriedades 0e4c38de, busca, recentes, memória e ordenar 42198e1b, favorito df90ddc0, grade b6e1c0d7, foto no Mac, "Open with" e compartilhar 3b0029e9, ajustes 642e2bda |
| 3. Clique, rolagem e gestos | 7d55c85f, 774d591d, 8bb32c18 |
| 4. Texto | Nomes com acento ea8c817e, feb3d85b, conteúdo 58e97e57 |
| 5. Dados preservados | Arquivos fe421f79, tema d9b57faf, idioma 3225db4b |
| 6. Idioma, tema, redimensionar e perder o foco | Português a8aa3867, escuro 321fd3e1, estreita, baixa, tela cheia, minimizada e sem foco 138912b0 |
| 7. Abertura (ms) e memória em repouso (MiB) | 3660 (3490 a 4244), 235, 5 execuções no build local n55 |
| 7. Toque até a imagem, p50 e p95 (ms) | 17,0 e 50,4, 42 toques, 8bb32c18 |
| 8. Saída 0 sem falha fatal | todos os casos |

Depois de extrair um zip, a lista só mostra a pasta nova ao sair e voltar. O app não recarrega a lista nesse caminho. No Android de referência, tocar num texto pergunta com qual app abrir. No Aether abre direto no editor do próprio app, porque um app ainda não enxerga os outros.

**Um armazenamento para todos.** O texto editado no File Manager abre no Markor com o mesmo conteúdo (fe421f79, 03cff386). A foto salva pelo Gallery aparece no File Manager com miniatura (4fc489c6, 45669e90).

**Fossify Notes.** A bateria está na [AET-172](172-navegacao-local.md#bateria-do-notes). Os roteiros foram repetidos com o renderizador original: 8d4b5502, e8b5799d, 52cf92cb, 0421ba8e, af4e3a69, 11ad7a41 e d0308381. A lupa aparece ao arrastar o marcador (bfdc7a49, 8371613b).

| Item | Fossify Notes 1.7.0, SHA-256 5a56e0e39cc4… |
| --- | --- |
| 7. Abertura (ms) e memória em repouso (MiB) | 3272 (3145 a 3393), 296, 5 execuções no build local n55 |
| 7. Toque até a imagem, p50 e p95 (ms) | 17,0 e 58,9, 42 toques, ef4344d3 |
| 8. Saída 0 sem falha fatal | todos os casos |

Nestes apps a entrada é medida por [touch_latency.py](evidencias/183/touch_latency.py), do toque na janela à primeira imagem nova, com 40 toques por app.

Os números são prefixos de `activity-` em `target/differential`. O percurso do M07 também passou: 7+8 com visita a Settings e About, 15 na volta e link sem abrir nada fora (f61a2c3f). O p95 inclui a abertura de telas e está longe da meta de latência, que é trabalho à parte.

A Calculator deixa os números quase invisíveis ao voltar do tema escuro, até reabrir. O [Android de referência](evidencias/172/referencia/calculator-dark-return.png) mostra a mesma tela com o mesmo APK. É do aplicativo e não conta contra o selo.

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
| 10 | Unitto | com.sadellie.unitto | F-Droid Titanium yellow (76) | sim | [Perfect no QuickCore, build 116](#selos-no-quickcore) |
| 11 | Material Files | me.zhanghai.android.files | F-Droid 1.7.5 (2fe900bf…) | sim | Não inicia (22/12): `ShizukuProvider`, exportado e com permissão, é recusado |
| 12 | Fossify File Manager | org.fossify.filemanager | F-Droid 1.6.5 (ba653ead…) | sim | Inspeção estática de 16/12 |
| 13 | Audio Recorder (Axet) | (a confirmar) | F-Droid | não | Não testado |
| 14 | Saber | (a confirmar) | F-Droid ou GitHub | não | Não testado (Flutter) |
| 15 | AnkiDroid | (a confirmar) | F-Droid | não | Não testado |
| 16 | AntennaPod | de.danoeh.antennapod | F-Droid 3.13.0 (61ebc5e7…) | sim | Não inicia (22/12): a instalação recusa `android:autoVerify`, a verificação de links. F-Droid e Wikipedia também o declaram |
| 17 | Aalvated | (a confirmar com o mantenedor) | — | não | Não testado |
| 18 | VLC | org.videolan.vlc | F-Droid 3.7.2 (e748c3e0…) | sim | **[Perfect no QuickCore, build 167](#perfect-com-um-limite-de-outro-marco)** (limites M08: som `AET-173` e `ThumbnailUtils` `AET-153`). 8/8 itens verificados: abrir/reabrir (`out-05`), MKV 68 quadros/2,5 s + controles + seek `0:14/1:18` (`out-07`), MP3 capa (`out-06b`), `vídeo` + `Cmd+A/C/Delete/V` sha256 idêntico (`out-08`), `Black theme` persistido (`out-12`), `Español` persistido (`out-14b`: `PREFERENCIAS`/`ACERCA DE`/`Flujos`/`Vídeo`/`Más`), tela cheia rail + `600×900` + `blur` (`out-05`), `--bench` `5,43 s` / `0` fatais no Launch 1 (`BadParcelable=0` em `out-02-165`) |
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
- [x] Fossify Calculator: bateria funcional completa e classificação. [Perfect no QuickCore, build 116](#selos-no-quickcore).
- [x] Procedência dos APKs de multimídia (18/12): Fossify Music Player da F-Droid conferido. O arquivo da Uptodown foi descartado, e a variante do AOSP Music fica em aberto.
- [x] [Análise prévia](evidencias/154/catalogo.md) de Fossify Notes, Music.apk do Android 15 e OpenCalc. O stub é referência por intenção VIEW; a variante navegável permanece a decidir.
- [ ] Fixture mínima de `MediaPlayer` e leitura do AOSP para a AET-153.

## Reavaliação pela AET-169 (19/12/2026)

20/12 · [Plano progressivo de operações](evidencias/154/plano-catalogo.md), seis controles comuns de admissão e 19 operações por aplicativo. [Procedência](evidencias/154/origens-catalogo.md), reconferência dos cinco APKs com o índice F-Droid fixado, Calculator 1.4.0 idêntica ao artefato publicado. O AOSP Music android-9.0.0_r1 possui launcher navegável e target 24, fora da admissão atual. Android 10–15 r1 permanece referência por intenção. Dependências e critérios D/F preservados. Abertura dos novos apps continua dependente da AET-062. Nenhuma classificação funcional nova.

20/12 · O mantenedor pediu ampliar a cobertura enquanto evolui o QuickCore. Os cinco APKs da nova análise estão inventariados com identidade, certificado, manifesto, contratos potenciais, bibliotecas e recusas esperadas. A seleção progressiva inclui cliente F-Droid e Fossify Music Player. Em D e F, separar os critérios de abertura, navegação, persistência, reprodução e ações restritas. A admissão segue o ADR 079. [Evidência](evidencias/154/catalogo.md).

Continua na produção atual. Os apps do catálogo são o conjunto de aceitação das etapas D e F da AET-169, e cada app novo acrescenta seus contratos estáticos à tabela A6. Ver [QuickCore, seção 11](../docs/architecture/quickcore.md#11-tarefas-coordenadas-b6) e o [ADR 085](../docs/decisions/decisoes.md#adr-085--quickcore-como-autoridade-fundamental-do-ambiente-hospedado).
