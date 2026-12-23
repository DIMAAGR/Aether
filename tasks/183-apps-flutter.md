# AET-183 — Apps Flutter em release no QuickCore

**Estado** · Concluída em 23/12/2026, com a M00 e a [matriz de encerramento](149-confinamento-hospedado.md#matriz-de-encerramento-do-m07--23122026). Cobre o recorte da [AET-050](050-flutter-apk-release.md) e da [AET-034](034-graficos-gles.md) exigido por dois apps da [coorte M07](../docs/roadmap/coortes-pos-m06.md#m07--instalação-e-navegação-local). A abertura geral de APKs continua na [AET-172](172-navegacao-local.md).

**Apps** · Converter NOW 4.7.0 (`com.ferrarid.converterpro`) e Flutter McSweepy 1.1.0 (`de.justquitstudios.fluttermcsweepy`), ambos sem mudança no APK.

**Decisão ligada** · [ADR 096](../docs/decisions/decisoes.md#adr-096--egl-e-gles-do-aplicativo-sobre-angle), proposta. A parte gráfica depende dela. As partes 1 a 3 não dependem.

## Fatos levantados em 21/12/2026

Leitura dos APKs, do engine nas tags exatas e do código do Aether. Nada aqui é resultado de execução, salvo quando dito.

| Fato | Fonte |
| --- | --- |
| Converter NOW usa o engine do Flutter 3.50.0 e McSweepy o do 3.29.3 | revisão gravada em `libflutter.so`, conferida nas tags do SDK local |
| Os dois param em `library "libandroid.so" not found` | execução, activity-7fc4728c6e83343cb5dde493dc52c40a |
| O nativeloader recebe a lista de laboratório com cinco bibliotecas | log da mesma sessão e `tests/fixtures/dex-probe/public.libraries.txt` |
| `libandroid`, `libEGL`, `libGLESv2` e `libhwui` originais já são projetadas para o framework | `tests/differential/activity-hwui.lock` |
| `libjnigraphics.so` não está no inventário | `art-images.tsv` |
| Um executável admitido tem teto de 16 MiB. O Converter mapeia código direto do APK, que tem 60 MB | `thread_pointer/library.rs` |
| O segmento RX da `libflutter` do Converter inclui `.dynsym` e `.rodata`. Sete palavras de dados têm a forma de `svc` com imediato e fazem a biblioteca ser recusada. Todas ficam antes de `.text` | varredura do ELF |
| Não há `svc` real nas bibliotecas dos dois apps. As leituras de `ID_AA64*` ficam atrás de `HWCAP_CPUID`, que o runtime não anuncia | desmontagem e `initial_stack.rs` |
| `--enable-software-rendering` não é permitido em release no 3.50.0 | `FlutterEngineFlags.java` da tag |
| O Impeller tenta Vulkan e cai para GLES quando ele não existe | `android_context_dynamic_impeller.cc`, `flutter_main.cc` |
| O Flutter desenha em um `SurfaceView` | `FlutterActivity.getRenderMode` |
| O worker visual fixa `sRendererEnabled=false`. Canvas continua por software mesmo com EGL disponível | `framework-probe/visual/FrameworkProbe.java` |
| McSweepy traz as bibliotecas comprimidas e pede extração na instalação | manifesto do APK |

## Partes

| Parte | Entrega | Dono do código |
| --- | --- | --- |
| 1. Carga nativa | Lista pública com as bibliotecas NDK demonstradas, `libjnigraphics` original, páginas sem seção executável só para leitura, código mapeado do APK acima de 16 MiB | `thread_pointer/library.rs`, `execution/elf`, `package/inspection.rs`, projeção do worker |
| 2. Extração | `lib/arm64` extraída na instalação quando as entradas estão comprimidas | `package`, instalação externa |
| 3. Superfície filha | Camadas do `SurfaceView` compostas sob a janela, com recorte, posição e retirada | `display/surface_flinger` |
| 4. EGL e GLES | Adaptador do convidado e provedor ANGLE conforme o ADR 096 | `runtime` do convidado e `core/app/activity/angle.rs` |
| 5. Entrada, vsync e plugins | Toque, voltar, teclado, preferências e links conforme cada app pedir | donos existentes |
| 6. Prova | Fluxos principais, reabertura e fechamento nos dois APKs | esta tarefa |

## Controles negativos

- Biblioteca fora da lista pública continua ausente para o app, com o erro do linker.
- `svc` de imediato estranho em página executável continua recusado. Uma página de dados do segmento RX não executa no host.
- Cabeçalho de seção mentiroso só pode retirar execução, nunca acrescentar.
- APK com digest diferente do admitido não mapeia código.
- Provedor gráfico ausente ou encerrado devolve erro EGL ao app e não derruba a sessão.
- Tamanho, contagem ou identificador inválido no protocolo encerra só o canal daquele processo.
- Notes, CalcYou e Calculator preservados, sem iniciar o provedor gráfico.

## Compartilhar arquivo · plano de 22/12/2026

**Fatos.** Exportar no Converter NOW abre, no [Android de referência](evidencias/172/referencia/converter-export.png), o seletor com um arquivo `.json`. O pedido é `ACTION_CHOOSER` sobre `ACTION_SEND` com `EXTRA_STREAM` de um provedor do próprio app. Aqui `host_request` recusa qualquer `STREAM` e só texto chega ao Mac. Galeria, File Manager e Calendar usam o mesmo contrato.

**Leitura do r1.** `Intent.migrateExtraStreamToClipData` acrescenta `FLAG_GRANT_READ_URI_PERMISSION`. O receptor chama `IContentProvider.openFile` (14) no processo do app. O provedor não exportado pergunta `checkUriPermission` (53) ao Activity Manager antes de abrir.

**Desenho.** O receptor é a autoridade da sessão, em nome do Mac.

| Parte | Mudança | Dono |
| --- | --- | --- |
| Pedido | `SEND` e `SEND_MULTIPLE` com URIs e o bit de leitura | `android/intent.rs`, `binder/bundle.rs` |
| Provedores | Guardar o binder que o app publica no vínculo, hoje conferido e descartado | `activity/authority.rs` |
| Leitura | `openFile` em modo `r`. Durante essa chamada a única pergunta aceita é `checkUriPermission` da mesma URI, para leitura | `binder/host_service.rs`, `authority/documents.rs` |
| Descritor | Resposta marcada com um arquivo regular do app, aberto só para leitura. O broker só a entrega à autoridade do mesmo app e só como resposta a esse `openFile` | `linux/binder.rs`, `binder/domain.rs`, `binder/parcel.rs` |
| Mac | Cópia em pasta temporária 0700 e seletor nativo com os arquivos | `macos/window_actions.rs`, `android_window.swift` |

**Recusados.** Ler o XML de caminhos do `FileProvider` para achar o arquivo no volume: vale para uma biblioteca, não para o contrato. Liberar descritores privados em qualquer resposta Binder.

**Controles negativos.** URI de provedor alheio, URI sem o bit de leitura, `file://`, descritor de escrita, descritor em resposta a outra chamada ou a outro destinatário, pergunta sobre outra URI ou para escrita, nome com barra ou ponto inicial, mais de 32 arquivos ou 1 GiB, sem clique recente.

**Settings.** Nada a configurar: cada envio depende do clique e do seletor do Mac.

**Estado em 22/12/2026.** Implementado, com os controles negativos em testes locais. Suíte: 1072 aprovados na biblioteca, 1 falha e 18 ignorados (`run-20261222-190213.iewWHnEH`). A falha, `input_channel_requires_client_fd_and_connection_token`, recebeu `WouldBlock` ao esperar o fim de um canal. Isolada passou em 200 de 200. Em 8 suítes paralelas, 3 falharam, com um teste por vez, da família intermitente já registrada na [AET-172](172-navegacao-local.md). Clippy limpo com `keystore`.

**Com janela, em 22/12/2026.** A primeira exportação foi recusada com `invalid Activity handoff` (activity-4ab41fa6890ea08d722c42d736117c8c). `Intent.createChooser` com `IntentSender` põe o remetente em `CHOOSER_RESULT_INTENT_SENDER`, ou em `CHOSEN_COMPONENT_INTENT_SENDER` sem a flag do r1, e a autoridade só aceitava pedidos sem outro objeto Binder. Agora ela aceita esse objeto se ele estiver exatamente nesse campo e for um `PendingIntent` vivo do próprio app. O Mac não informa um componente Android, então o remetente nunca é disparado. O pedido chega ao Mac com `20261222_converternow.json` (activity-43ee825eddd16dd7e4d1634c7a85b5d8). O modo automático recusa abrir o seletor.

O seletor nativo foi aberto por roteiro (`app_flow.py --share`), com o arquivo legível e 21 bytes depois de mudar um ajuste (activity-92804ec0aba8922601001d534c1a1ac7). O roteiro fecha o seletor sem enviar nada.

## McSweepy · 22/12/2026

| Caso | Resultado | Evidência |
| --- | --- | --- |
| Partida real até a vitória e próxima fase | Passou | `run-20261222-184708.1d1dNEY8`, activity-1729184a1baf00d2d386b8b3d38ce130 |
| Derrota, bandeira por toque longo, novo jogo, redimensionar, perder foco e minimizar | Passou, saída 0 sem falha fatal | activity-23a53b4316d4ebcb4d49a270abb6ef12, activity-cfda6a637a13c69f0738d9068fd678c2 |
| Reabrir duas vezes | Passou | activity-8e6689abb85fb17051fe71d2ad3309d4, activity-249b66831a778b59c8696dbafa3e4645 |
| Bandeira some ao redimensionar | Igual ao [Android de referência](evidencias/172/referencia/sweepy-flag-resize.png), mesmo processo | Referência |
| Bandeira depois de perder o foco e minimizar | Passou, três imagens idênticas | activity-7d4f1fd05767557c4853362c664ab7ac |
| Abertura, memória e entrada medidas | Passou, valores na [AET-154](154-catalogo-de-compatibilidade.md#selos-no-quickcore) | activity-59bd8d1b9b9725c29d0c9f8e3725b8d1 |

O [jogador](evidencias/183/sweepy_player.py) lê a janela, compara com as imagens do APK e escolhe as casas seguras. Ele usa o passo `more` do roteiro, que espera novos passos sem fechar a janela.

## Critérios de conclusão

- [x] Os dois apps abrem no QuickCore com quadro real do engine e sem falha fatal nos logs ([ADR 084](../docs/decisions/decisoes.md#adr-084--falha-fatal-nos-logs-reprova-o-caso-positivo)).
- [x] Converter NOW converte um valor, muda de categoria e mantém a preferência ao reabrir.
- [x] McSweepy joga uma partida, vence ou perde e reinicia.
- [x] Fechar a janela encerra a sessão e o provedor gráfico.
- [x] Latência de toque medida com p50, p95 e p99, sem outra compilação em curso.
- [x] Testes, `cargo fmt` e Clippy limpos. Classificação de cada app com evidência: Perfect nos dois.

## Resultados

Ainda não há.

## Texto para integrar depois

Esta seção reúne o que a sessão principal deve copiar para o diário, a AET-172, a continuidade e a matriz. Vazia até haver resultado.

## Estado em 2026-12-22, sobre o build 112

**Entrega para a frente dos apps.** Converter NOW e McSweepy seguem com quem cuida dos apps da coorte. Esta tarefa fica aberta pelo que falta na tabela e pela imagem EGL.

Duas regressões minhas no Notes, corrigidas ao juntar a `main`:

- Queda ao abrir. Com o serviço `shortcut` presente, o app monta o ícone, `Bitmap.asShared` recebia nulo do ashmem e o libhwui lia o endereço 0x78. O serviço e a região anônima do build 112 resolvem os dois lados. O meu serviço de atalhos saiu.
- Queda ao selecionar texto. A barra de seleção consulta `PROCESS_TEXT` sem pacote, e eu respondia com exceção. Agora a consulta procura nos pacotes da sessão. Sem filtro com a ação, a lista é vazia. Com filtro que o recorte não sabe comparar, a lista também é vazia e o log registra `activity query not matched`.

**Lupa do editor (`handle-drag.script`).** Não derruba mais o app. O HWUI pede contexto GLES 2, e a leitura do quadro no `eglSwapBuffers` usava alvos do GLES 3 (`GL_INVALID_ENUM`), então nenhum quadro saía. Corrigido no provedor, com caso em `gles_stream.c`. As camadas recebem os quadros, a posição e `setLayer(5)`, e saem no fim do arrasto. **Falta o conteúdo ampliado:** o `PixelCopy` importa o `AHardwareBuffer` da janela com `eglCreateImageKHR` e uma textura externa, que o driver não oferece (`Could not create EGL image`). A imagem mostrada durante o arrasto não foi conferida.

Corrigido e provado nos APKs reais:

- Atalhos com Command: a tecla Control desce antes e sobe depois da letra. Selecionar, copiar, colar e recortar funcionam no Converter NOW.
- Primeiro quadro: ligar 56 programas levou 19,6 s com o Mac ocupado. A janela espera 60 s e o provedor compila com a prioridade da janela.
- Camadas reaproveitadas: a ANGLE no Metal troca o armazenamento da textura quando `GL_TEXTURE_MAX_LEVEL` muda, e a camada ficava com o primeiro conteúdo. O provedor reanexa a textura. Caso mínimo em `gles_stream.c`.
- Último quadro de uma animação preso na fila do compositor. Depois da correção, 7 de 7 transições terminaram com a mesma imagem.

| App | Provado | Falta |
|---|---|---|
| Converter NOW | Conversões, busca, calculadora, menu, tema escuro, edição, redimensionar, configurações mantidas ao reabrir | Cotação pela rede (M11, AET-176), exportar e importar, links externos |
| Flutter McSweepy | Abrir casas, bandeira, derrota, novo jogo, redimensionar | Vitória |

Sem falha fatal nos logs dos dois apps. Nenhum foi classificado como Perfect. Latência da entrega da entrada até o recibo da janela, em build de auditoria: teclas p50 29,6, p95 43,5 e p99 66,5 ms (59 amostras). Toques p50 50,5, p95 100,9 e p99 212,0 ms (39 amostras). Acima da meta de 16 ms.

Depois de juntar a `main`: Notes abre e seleciona, Converter NOW (seleção e calculadora) e McSweepy (partida), todos com saída 0 e sem falha fatal. Clippy com `keystore` sem avisos. Suíte da lib com 984 testes: uma falha em nove rodadas, `a_closed_or_misbehaving_app_breaks_or_is_refused` (EAGAIN depois de fechar o par), em arquivo que esta branch não altera. Fica com os testes intermitentes. M00 e regressão integral ficam para o encerramento do marco.

**Correção de 22/12/2026.** Formas grandes podiam sair invertidas no primeiro quadro de uma superfície nova, ao abrir ou redimensionar. Corrigido no provedor pela [AET-050](050-flutter-apk-release.md). Refazer com `angle_display.sh build` em cada worktree.

Para integrar: rodar `extract-ndk.sh`, `egl_probe/build.sh`, `angle_display.sh build` e `build-mapper.sh`. `target/m07-modules` e `visual-worker-v4` vêm da `main`. O `samplerExternalOES` segue sem suporte.
