# Counter instalado no Aether

Mac M3, macOS 27.0, ART 0004, Android 15 r1, SDK 35. A [tabela assinada](../../tests/fixtures/visual-probes/signed.lock) identifica os quatro APKs do laboratório. Usar o volume provisionado correspondente. A CLI recusa a troca de fixture.

```sh
target/release/aether activity run m06-counter-ba0a56b8ac target/differential/visual-probes/ref-m05-close4/counter.apk --hold 20
```

Sem `--hold`, fechar pela janela. A prévia de um quadro e o controle com a referência do AVD continuam separados. O aplicativo escreve em Canvas. A [Activity](../../tests/fixtures/visual-probes/src/dev/aether/visualprobes/CounterActivity.java) possui o contador. O AppKit desconhece o valor, o botão e a árvore de Views. Não há arquivo de imagem, captura ou vídeo no transporte. Capturas externas da própria janela foram usadas somente para inspeção.

## Cadeia de evidências

- O log installer.stdout identifica o componente admitido. O supervisor confere o processo, a disponibilidade do armazenamento e a conexão privada. A cena usa a identidade do produtor, a visibilidade e o canal. O ponteiro em Q16 passa pelo recorte lógico de 1080 × 2400, pelo foco da autoridade Rust e pela verificação do alvo retomado no ATMS e WMS. O InputDispatcher processa MotionEvent direcionado ao UID. O log managed.stdout registra a conclusão da injeção.
- O log authority.stderr correlaciona camada, número e ID do buffer. O compositor aceita RGBX 1200 × 2667, stride 1200, sem fence de aquisição pendente. Cada fila retém no máximo três alocações. Transações de cache exigem o mesmo produtor, listener e geração. O recibo de apresentação depende de presentedTime positivo. Apenas a conclusão do sucessor libera o buffer anterior ao produtor. O perfil não admite fences assíncronas de produtores GPU.
- Sessão 91f343cecc117b43b2057eb36a68874b, execução 234736.GHrgzRAz. Sem gerador de eventos. A janela passou de Count: 0 para Count: 7 durante os cliques, com 159 quadros apresentados na sessão. O fechamento foi aceito por ATMS. O executor recusou a sessão com código 5 porque a retirada do canal derrubou o WindowAnimator. Este resultado demonstra interação e não aprova o encerramento.

## Apresentação direta e retirada ordenada

O adaptador usa mmap somente leitura sobre a alocação do produtor e MTLBuffer com bytesNoCopy. O Metal lê RGBX e grava o drawable BGRA. O objeto retém o mapeamento até a conclusão do comando. Não há garantia sobre cópias internas do driver. A compilação local do adaptador ocorre em paralelo à inicialização do convidado.

- Sessão 077b778108b6287ea857ebb455bb89df, execução 235123.p2vFPW1h. Com o caminho direto, Count: 0 e Count: 4 observados na janela. Houve 357 apresentações e 34 eventos UP concluídos pelo dispatcher. Fechar durante desenho interrompeu a devolução de buffers e bloqueou o consumidor. O InputDispatcher detectou ANR e o supervisor recusou a sessão.
- Sessão f6dd961b620a371f5aa1f152ccffae18, execução 235424.3jqddIGN, saída 0. AppKit deixou de aceitar novos gestos, cancelou o toque pendente e pediu fechamento pelo canal privado. A janela manteve a apresentação até WMS retirar o canal. Após 55 quadros, PID 7835, ACTION_CANCEL, finish aceito, camada 49 passiva, configuração 29 e região vazia reconhecida pelo listener na atualização 4. Sem morte do WindowAnimator. A retirada observada e a aceitação de finish não demonstram isoladamente onDestroy.

Ainda é preciso correlacionar o ciclo de vida final com a retirada das referências, validar teclado e seleção, variações de escala e foco entre consumidores. Reservar a campanha de estresse, distribuição de latência clique até apresentação e sincronização sob carga para depois da base funcional. A correção de propriedade, sincronização e liberação continua obrigatória no M06.

Regressão da apresentação em 15 dez. 2026. 35 testes Rust de display e cinco controles de identidade aprovados. Bateria 6ac1594751, 25/25 incluindo graphics, sandbox do APK e M00. Registros 235512.XXbjjzgj, 235512.DD5H9sDj e 235536.NJk47cVF.

## Observação do ciclo final da Activity

O worker visual usa Application.ActivityLifecycleCallbacks ao receber o pedido de fechamento. A inscrição termina antes de ATMS receber finish. O observador confere a mesma instância em pausa, parada e destruição com isFinishing. O supervisor rejeita ausência, duplicação ou ordem diferente. O observador pertence ao laboratório e não altera o APK.

- Counter, execução 235800.oDTbWObP, PID 10744, saída 0. Os três callbacks apareceram na ordem esperada antes do encerramento do processo.
- Input, execução 235846.3GtcayXP, PID 11061, saída 0. A janela exibiu Olá 世界 e Notes. Mesma sequência de callbacks. Esta execução não testa digitação.

## Teclado do Input em 16 dez. 2026

No ambiente m06-input-230977eed0, executar o mesmo comando com input.apk. A [receita do laboratório](../../tests/differential/README.md#janela-interativa-das-fixtures-assinadas) prepara os mapas originais e a variante automática claramente identificada.

- 000309.diF3dl4X. InputDispatcher confirmou as teclas. O campo continuou vazio. O log do InputReader registrou ausência de mapa para Virtual. 000423.xAVo3CDt alcançou a leitura de Virtual.kcm e parou no conselho sequencial de acesso a arquivo. O Darwin agora recebe MADV_SEQUENTIAL apenas sobre páginas integralmente atribuídas ao convidado. Roteiro 000743.vrcjGyQS no Mac confirmou leitura inalterada, proteção r--, EINVAL para desalinhamento e ENOMEM após retirada. O caso do Android de referência ainda não foi executado.
- 000640.ujQztw0o. Toque gerado no AppKit em (540, 1259) lógico e sequência de teclas. A janela mostrou android e o cursor antes da última letra, com os três callbacks finais. O deslocamento do cursor não comprova seleção.
- 000725.FU041aud. Entrada manual e dois campos. O popup do cursor pediu uma transação de animação e depois retirada sem canal. A falha das threads do WMS invalidou o encerramento.
- 000930.0KlwCJct. Controle AppKit local sobre o Input original. Alternância entre dois campos e digitação de `android!;'"` confirmada visualmente. A sessão apresentou 26 quadros e terminou com código 0. O painel auxiliar sem foco não recebe o foco de teclado da janela principal. Composição do marcador auxiliar e arraste de seleção continuam pendentes. A cobertura de teclado é parcial para caracteres ASCII. Não há prova de IME, composição de acentos ou repetição.
- 001010.6aoOKMGg. Sessão manual de 60 s com teclado, sem a sequência sintética. 137 apresentações, retirada e callbacks finais confirmados, saída 0. A execução 001113.m0zjTCtP aprovou 38 testes unitários de display.
- Regressão 001134.er1dcaOA, lote 626a24235b, 25/25 com sandbox e M00.

### Edição no Input

Em 16/12/2026 no mesmo Mac, com o DEX de build-direct.sh e o Input de signed.lock, a sequência local `AETHER_LAB_KEY_SEQUENCE=selection` enviou dois cliques na primeira palavra e ⌘C, depois um clique no segundo campo e ⌘V. A janela encaminha os atalhos ao Android com Ctrl, sem ler o pasteboard do macOS. Na execução 001823.QOdiVmGb o primeiro campo manteve “Olá 世界”, o segundo exibiu “Olá” e a sessão terminou com código 0. O controle injeta NSEvent na janela de teste e chama performKeyEquivalent para os atalhos. Não valida o teclado físico, ⌘X, ⌘A ou troca com um editor macOS.

Durante a retirada o WMS ainda envia transações de animação. O compositor mantém a interpretação do agendamento da sessão após remover a concessão de apresentação. O teste recusa falha das threads android.anim, android.anim.lf e android.ui.

### Duas janelas e configuração tardia de volume

No mesmo host, 002503.8JB0JbKU abriu a instalação CLI do Counter com `AETHER_LAB_PAIR=A` e hold de 56 s. A execução 002524.56lks4e9 abriu o volume m06-counter-06653d3d0f com `AETHER_LAB_PAIR=B` e hold de 8 s. Os dois clientes usaram o mesmo APK assinado. As janelas 19314 e 19318 mostraram 52 e 3 durante a sobreposição. Houve mais cliques em A do que os dois programados, portanto esta amostra não prova a contagem exata dos eventos. B encerrou com código 0. A voltou ao foco, chegou a 53 após a saída de B e registrou paused, stopped e destroyed finishing. A execução A terminou com código 5 na validação de áudio.

O perfil passou de volume_music padrão ao conjunto fechado com cinco sufixos em settings_system.xml. O log JNI registrou 20 recusas de setStreamVolumeIndex às 03:25:15 e outras 15 às 03:25:45. O lote tardio contém cinco repetições ordenadas de (stream, índice) (11,5), (10,6), (9,5). O AudioService do recorte chama SoundDoseHelper.configureSafeMedia em systemReady. A atribuição de cada chamada a esse agendamento é hipótese até obter rastreio da pilha. O teste só admite o lote adicional em lançamento gráfico com transição de perfil verificada e mantém as verificações individuais de DEVICE_NONE, EX_ILLEGAL_ARGUMENT e BAD_VALUE. A reanálise 002816.kbOjkEvq passou e recusou mutações de perfil, índice, erro JNI e intervalo. Não substitui a repetição integrada.

```sh
python3 tests/differential/audio-none-test.py target/differential/activity-62d0b863c44e5f8666dd5d96ca74ac12 --volume-transition
```

### CLI visual do checkout

Mac Apple Silicon, macOS 27.0, rustc 1.100.1, build release com keystore, APK counter.apk do perfil ref-m05-close4, digest em tests/fixtures/visual-probes/signed.lock. [Uso](../../tests/differential/README.md#janela-interativa-das-fixtures-assinadas).

- 002209.UBKPVVvl · install confirmou PackageInstaller, preparação sem Activity, desbloqueio e CounterActivity com uid 10009. Código 0.
- 002503.8JB0JbKU · run counter abriu A no ensaio em duas janelas acima. Falha posterior na verificação de áudio.
- 002622.imEDYaTD · run por caminho com hold 4 em volume independente, mesmo com o pacote já instalado. Pausa, parada, destruição, saída 0 e remoção verificada do diretório temporary-0fdf10fb13109cd08bc6275dd03dc0c2. Aproximadamente 202 s incluindo registro, três preparações, compilação, abertura e encerramento. Não é medição de abertura fria.
- 002944.Us3MpMFx · tentativa simultânea no mesmo volume barrada por flock. A versão seguinte reserva a instalação antes de iniciar o backend e mantém a exclusão independente do supervisor. 003215.5c7aSrRo confirmou recusa com código 3 sem iniciar worker tanto com a instalação reservada quanto com o volume ocupado. 003102.lZSHgjzG verificou reserva, liberação e aliases. 002248.PRKaHFAH verificou opções inválidas e recusa de arquivo fora do perfil.
- 003223.RbQe9zpd · run dev.aether.probes.counter com hold 5 reabriu a instalação após a sessão temporária. Desbloqueio, resolução, aceite da Activity, apresentação, pausa, parada e destruição confirmados. Código 0 e volume livre.
- Lote a17b7cde89 (003001.c4UV8f0a) · 24/25, M00 e sandbox aprovados. Falha do controle isolado de visibilidade da referência Hello em hello.swift:47. Repetição 003432.W0N4CjEp aprovada com hold 2. A causa da intermitência continua aberta.
