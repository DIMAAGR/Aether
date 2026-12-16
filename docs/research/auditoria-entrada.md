# Counter instalado · da entrada à apresentação

[AET-119](../../tasks/119-substituicao-seletiva-componentes.md) · [dados por gesto e quadro](../../tasks/evidencias/043/35ab/clicks.json) · [controle Android 15](../../tasks/evidencias/069-referencia.tsv)

## Evidência de 16/12/2026

Uma sessão no macOS 27.0 26A428 arm64, Swift 6.4, Python 3.11.6. O presenter de diagnóstico entregou dois pares de eventos AppKit locais à janela 21589. O APK Java instalado `dev.aether.probes.counter` foi resolvido pelo PackageManager com UID 10009. O PID 57306 produziu a camada 49 e recebeu DOWN, UP, DOWN, UP em (540, 1260). O foco do host permaneceu na janela durante ambos os gestos. Houve ACK de cena visível, foco submetido ao inputflinger e quatro injeções concluídas. Este ensaio começa em NSEvent sintético dentro da janela. Exclui mouse físico, HID e entrega pelo WindowServer.

| Estado observado | Quadro | Faixa RGB do drawable após recibo | OCR em ms | Verificação total em ms |
|---|---:|---|---:|---:|
| Inicial | 1 | [Count 0](../../tasks/evidencias/043/35ab/clicks/count-0.png) | 249,175 | 282,696 |
| Após o primeiro UP | 7 | [Count 1](../../tasks/evidencias/043/35ab/clicks/count-1.png) | 6,198 | 7,894 |
| Após o segundo UP | 13 | [Count 2](../../tasks/evidencias/043/35ab/clicks/count-2.png) | 9,777 | 12,621 |

O mesmo buffer 246127395864576 foi reutilizado nos três estados. O vínculo usa geração da sessão, dono, quadro, recibo e digest do recorte. Um descarte do drawable foi excluído. A captura usa um blit de 1200 × 144 sobre o alvo BGRA de 1200 × 2667, leitura após conclusão da GPU e confirmação de apresentação, comparação de pixels e Vision somente quando mudam. O segundo DOWN começou 0,255 ms após a verificação do valor 1. As 37 apresentações incluem animações e drenagem. O fechamento foi solicitado após o valor 2 e aguardou os buffers pendentes. Houve `finish`, pause, stop, destruição, revogação, retirada e 17/17 filhos recolhidos sem SIGKILL. O supervisor registrou SystemServer com saída −15. A conclusão espontânea do SystemServer segue separada.

Na [AET-069](../../tasks/evidencias/069-referencia.tsv), os PNGs Android com SHA-256 conferido de `counter-initial` e `counter-one` mostram 0 e **2**. Vision lê a grafia do zero como O também no controle. A única normalização de caractere permitida é `Count:O` para o zero. Não há amostra Android de 1 nessa dupla. O valor intermediário foi conferido no alvo do Aether e contra a semântica do [listener original](../../tests/fixtures/visual-probes/src/dev/aether/visualprobes/CounterActivity.java#L23). A execução não gerou um novo diferencial Android.

## Tempo medido

| Gesto | Mapeamento AppKit µs | Escrita no canal µs | Fim da escrita → supervisor µs | Supervisor parede / CPU µs |
|---|---:|---:|---:|---:|
| 1 DOWN | 0,709 | 9,333 | 395,792 | 80,250 / 67,042 |
| 1 UP | 0,375 | 0,833 | 899,667 | 21,833 / 15,458 |
| 2 DOWN | 0,333 | 3,500 | 137,375 | 12,500 / 11,750 |
| 2 UP | 0,250 | 0,709 | 176,500 | 1,958 / 1,834 |

| Intervalo em ms | Gesto 1 | Gesto 2 |
|---|---:|---:|
| Fim do repasse de UP → recepção do buffer com o novo texto | 164,463 | 158,637 |
| Recepção → submissão Metal | 0,112 | 0,130 |
| Submissão → apresentação | 32,646 | 32,416 |
| Apresentação → confirmação no presenter | 0,405 | 0,418 |
| **UP → apresentação do valor correto** | **198,144** | **191,362** |
| DOWN → mesma apresentação | 198,199 | 191,380 |

Relógios monotônicos do mesmo Mac em ns. O presenter usa CACurrentMediaTime e o supervisor usa time.monotonic_ns, com time.thread_time_ns para CPU. Os totais se sobrepõem. O trânsito ao supervisor inclui IPC, escalonamento, validação da cena e eventual espera pelo ACK. A maior faixa inclui injeção, execução do app, produção e fila do compositor. Submissão até apresentação inclui espera pelo display. Nenhuma delas determina isoladamente o custo de CPU, GPU ou de um método Java. O teste instrumentado adiciona um blit e impede o próximo gesto até o OCR. Mesmo fora do intervalo do gesto medido, a observação síncrona pode alterar a fila. Duas amostras não estimam p95 ou ganho em produção.

Nesta sessão a preparação do renderer levou 38,129 ms. A criação e exposição AppKit após o primeiro pacote levaram 305,596 ms, dentro dos 397,541 ms entre receber esse pacote e a primeira apresentação válida. O valor histórico próximo de 580 ms não é constante. O renderer precisa de dispositivo, fila, biblioteca e pipeline Metal e já começa após a admissão em paralelo ao APK. A construção oculta pode ocorrer nesse intervalo se existir demanda gráfica autorizada. Separar custo de criar NSWindow e CAMetalLayer do de tornar visível, adquirir foco e obter drawable. Comparar variantes intercaladas, incluindo sessão cancelada antes do primeiro pacote. Exigir nenhuma exposição, gesto ou prontidão antecipada. Manter preparação tardia se o ganho líquido, isolamento ou cancelamento não forem comprovados.

No [lote ABBA da AET-133](../../tasks/evidencias/043/133/window.jsonl), duas sessões por variante confirmaram 0 → 1 → 2. A média da preparação no caminho do quadro passou de 292,598 ms para 24,313 ms com 265,540 ms de construção oculta antecipada. A recepção até a apresentação inicial passou de 364,582 ms para 115,813 ms. As médias desde a solicitação foram 9.419,563 ms e 8.606,779 ms. A diferença de ponta a ponta excede o trecho deslocado e o controle variou mais de um segundo entre sessões. Cada execução registrou um descarte. O lote sustenta a viabilidade da sobreposição local. Não permite atribuir todo o delta da abertura à janela nem aprovar a troca em produção.

## Responsabilidades e fronteiras do código

| Percurso | Implementação no recorte | Limite de autoridade |
|---|---|---|
| Plano → Activity | [VisualRequest::check_dispatch e supervise_finish](../../src/core/app/activity/visual_request.rs#L109), [present_visual](../../src/core/app/activity/session.py#L2144), [ATMS.startActivityAsUser](https://android.googlesource.com/platform/frameworks/base/+/android-15.0.0_r1/services/core/java/com/android/server/wm/ActivityTaskManagerService.java#1253) | QuickCore vincula sessão e filho. ATMS conserva tarefa, Activity retomada, token e encerramento. |
| Activity → janela | [WMS.addWindow, relayoutWindow e updateFocusedWindowLocked](https://android.googlesource.com/platform/frameworks/base/+/android-15.0.0_r1/services/core/java/com/android/server/wm/WindowManagerService.java#1523), [WindowAuthority::apply](../../src/subsystems/android/display/window_authority.rs#L134) | WMS conserva colocação, foco solicitado e associação ao display. Rust controla conexão, cena aceita, alvo de apresentação e submissão do foco com ACK. |
| AppKit → tela lógica | [PresentationArea.position](../../src/platforms/macos/android_window.swift#L21), [AndroidContent.mouseDown, mouseUp, cancel, emit](../../src/platforms/macos/android_window.swift#L97), [windowDidResize e requestLayout](../../src/platforms/macos/android_window.swift#L396) | O host possui janela, foco local e retângulo aspect-fit. Q16 com Y invertido. Só publicar geometria após quadro válido. Perder foco cancela arraste e teclas. |
| Pacote de 8 bytes → 13 bytes | [present_next](../../src/subsystems/android/display/surface_flinger/presentation.rs#L339), [admission](../../src/subsystems/android/display/surface_flinger/presentation.rs#L58), [gesture](../../src/subsystems/android/display/surface_flinger/presentation.rs#L670), [WindowFocus::permits](../../src/subsystems/android/display/window_focus.rs#L174) | Compositor Rust seleciona produtor, listener, região e atualização reconhecida. Não herdar ACK nem entregar entrada antes de apresentar. Impedir gestos durante resize pendente. |
| Supervisor → alvo Android | [supervise_preview](../../src/core/app/activity/session.py#L2018), [HeadlessServer.visualInput](../../tests/fixtures/framework-probe/HeadlessServer.java#L175), [InputManagerService.injectInputEventToTarget](https://android.googlesource.com/platform/frameworks/base/+/android-15.0.0_r1/services/core/java/com/android/server/input/InputManagerService.java#884) | Kqueue, validação do PID e escrita atômica no pipe. Java verifica Activity, pacote, UID, PID, display 0, foco e ordem. MotionEvent.obtain, injeção para UID 10009 em modo 2 fora do lock de ATMS, recycle em finally. |
| Framework → estado | [ViewRootImpl.processPointerEvent](https://android.googlesource.com/platform/frameworks/base/+/android-15.0.0_r1/core/java/android/view/ViewRootImpl.java#7947), [View.onTouchEvent](https://android.googlesource.com/platform/frameworks/base/+/android-15.0.0_r1/core/java/android/view/View.java#17862), [performClick](https://android.googlesource.com/platform/frameworks/base/+/android-15.0.0_r1/core/java/android/view/View.java#8019), [CounterActivity.onCreate](../../tests/fixtures/visual-probes/src/dev/aether/visualprobes/CounterActivity.java#L14), [TextView.setText e checkForRelayout](https://android.googlesource.com/platform/frameworks/base/+/android-15.0.0_r1/core/java/android/widget/TextView.java#7289) | A aplicação mantém o contador, executa ++count e altera o texto. A cadeia interna do framework é leitura de fonte. |
| Canvas → compositor | [ViewRootImpl.drawSoftware](https://android.googlesource.com/platform/frameworks/base/+/android-15.0.0_r1/core/java/android/view/ViewRootImpl.java#5709), [enqueue_charged](../../src/subsystems/android/display/surface_flinger/presentation.rs#L189), [ANGLE](../../src/core/app/activity/session.py#L418) | A rota observada usa Canvas RGBX do produtor. O fornecedor EGL ANGLE é iniciado separadamente, validado por digest e retirado por EOF. Seu início não prova uso de GLES pelo Counter. |
| Compositor → monitor | [prepareRenderer](../../src/platforms/macos/android_window.swift#L305), [receive, mapPixels, draw, observe e presented](../../src/platforms/macos/android_window.swift#L431), [DisplayReceipt](../../src/platforms/macos/android_window.swift#L181) | Validar formato, dimensões, origem e descritor somente leitura. Mapeamento compartilhado, conversão no kernel Metal e recibo único com GPU concluída e tempo positivo. |
| Fechamento | [windowShouldClose](../../src/platforms/macos/android_window.swift#L684), [drenagem e ação 9](../../src/subsystems/android/display/surface_flinger/presentation.rs#L482), [retirada do proprietário](../../src/core/app/activity/session.py#L3370), [WindowAuthority::revoke](../../src/subsystems/android/display/window_authority.rs#L85) | Concluir quadros em trânsito, bloquear entrada nova, vincular finish ao filho, observar destruição e retirar recursos da geração. |

## Próxima transferência e condições de reversão

1. **Separar espera de trabalho efetivo.** Marcar chegada e concessão no compositor, recebimento no pipe Java, aquisição e saída de mGlobalLock, lookup, MotionEvent, chamada e retorno de inject, entrega no processo, listener, invalidação, produção e posição na fila. Correlacionar por sequência e quadro com a mesma compilação do APK. Usar traço externo ou instrumentação do runtime em perfil separado quando o contrato proibir mudar o APK. Manter lacuna explícita se a marca faltar. Não transferir os 164 ms inteiros ao InputManager.
2. **Eliminar buscas repetidas antes de trocar o protocolo.** Hoje `HeadlessServer.visualInput` resolve classes, métodos e serviços em cada iteração. Comparar com métodos vinculados uma vez ao consumidor e objetos locais de serviço vinculados somente ao primeiro uso. Invalidar referência Binder na morte ou troca da geração, falhar o gesto interrompido e revalidar o próximo. Continuar consultando Activity retomada, PID, UID, foco, região e display por gesto e ação. Não guardar uma autorização de toque como se fosse imutável. Medir alocações, consultas e entradas no lock por evento. A complexidade de remover o pipe ou expor um Binder ao apresentador só se justifica com ganho adicional e isolamento equivalente.
3. **Tornar explícita a concessão por sessão, janela e display.** Vincular token, geração, produtor, região e ACK no dono Rust da cena. Migrar uma decisão por vez, incluindo política de foco e display lógico. Conservar adaptador Android para as consultas ainda observáveis. A camada de display padrão, os contêineres OneHanded, magnificação e cutout aparecem mesmo neste Counter. Verificar em diferencial quais podem desaparecer sem mudar insets, acessibilidade, teclado ou geometria. Dispensar a ativação do provedor ANGLE somente após distinguir a demanda real por EGL da produção por Canvas. Transferir ao AppKit a mecânica física da janela mantendo os contratos de coordenadas e ciclo de vida. Não transferir decisão de autorização ao host.
4. **Critérios por candidato.** A/B pareado no mesmo APK, artefatos e perfil, latência por gesto, IPC, CPU, wakeups, memória, quedas e recursos após retirada. Exigir 0 → 1 → 2, ACK atual, ordem e alvo idênticos, isolamento entre dois aplicativos, resize e restauração. Rejeitar token trocado, geração antiga, CANCEL seguido de UP, perda do produtor, morte Binder, retirada de display e troca de foco sem ACK. Se houver divergência, descartar a geração e reabrir com a decisão upstream exclusiva. Substituição integral do WMS, mudança de ABI de entrada e otimização do shader ficam fora deste ensaio.

## Reprodução

A variante exige a feature `counter-audit`, log completo, digest autorizado do Counter instalado e hold de 25 s. O apresentador padrão continua sem o código de OCR. Exigir sessão gráfica ativa e não retirar foco enquanto a faixa de automação estiver visível. Para o ensaio de preparação oculta, acrescentar `AETHER_COUNTER_PREPARE=1` ao ambiente da variante de diagnóstico. O stdout bruto identifica a sessão do comando.

```sh
python3 tests/differential/counter_clicks_test.py -v
xcrun swiftc -warnings-as-errors -parse-as-library tests/fixtures/graphics-buffer/counter_clicks.swift -o target/read_counter
target/read_counter tasks/evidencias/043/35ab/clicks/count-*.png
# Usar o binário instrumentado e registrar stdout bruto, stderr e status.
AETHER_COUNTER_CLICKS=1 target/release/aether run counter -l --hold 25
python3 tests/differential/counter_clicks.py "$SESSION" --relay "$STDOUT"
```

Registros locais da execução 183959.kFdCjmzR, controle AET-069 183909.bbLKnA58, releitura dos três PNGs 184059.HmSeIFAo, testes isolados 184244.TP6SgD89 e correlação 184244.UNKGTKRW. A [fixture](../../tests/fixtures/graphics-buffer/counter_clicks.swift) limita os eventos ao próprio contentView. O [analisador](../../tests/differential/counter_clicks.py) rejeita recibos sem imagem correspondente, ordens inválidas e retirada incompleta. As verificações [isoladas](../../tests/differential/counter_clicks_test.py) usam sequências sintéticas exclusivamente para testar o analisador.

## Intervalos Java do mesmo gesto

[Prova a1b6](../../tasks/evidencias/043/35ab/dispatch-a1b6.json) · servidor 064fa05b em modo de diagnóstico, janela oculta, 17 processos recolhidos, 37 apresentações e zero descartes. Os três recortes foram idênticos byte a byte aos de 35ab. Execução 191100.bljmXc0E, correlação 191122.eCR0YI9i. Cada linha abaixo usa somente diferenças de System.nanoTime no TID Android 6. O PID 67088 é o alvo, não o servidor.

| Gesto | Verificar alvo e foco | MotionEvent | Resolver método e serviço | Injeção síncrona |
|---|---:|---:|---:|---:|
| 1 DOWN | 1,317 | 0,228 | 1,015 | 47,242 |
| 1 UP | 0,810 | 0,040 | 0,537 | 21,304 |
| 2 DOWN | 1,150 | 0,076 | 0,531 | 25,924 |
| 2 UP | 0,623 | 0,034 | 0,454 | 32,303 |

Valores em ms desde a leitura do pacote completo. A primeira coluna inclui descoberta de activity_task, reflexão e aquisição do lock global. A injeção inclui espera de processamento e não isola o listener. O relógio do host registra UP até apresentação de 197,104 e 189,436 ms. Entre saída do supervisor e chegada do quadro alterado foram 163,693 e 156,575 ms. De submit até Metal foram 32,599 e 32,497 ms. Não somar esses intervalos às durações Java. Os eventos de Down e Up do apresentador são enviados em sequência e o servidor os trata em série. A maior duração observada no adaptador foi a injeção síncrona, ainda insuficiente para atribuir o restante do atraso a ART, InputDispatcher ou fila gráfica.

A captura não altera o APK. A referência Android de 0 e 2 valida o oráculo, sem estabelecer equivalência de tempo. Repetir com os mesmos hashes e relógios antes de decidir sobre sincronização. A mudança de controle em HeadlessServer não promove o encerramento de um processo perdido a finish.
