# M05 · Sessão protegida sem HOME

15 dez. 2026, Apple Silicon, macOS Darwin 27 arm64, 16 KiB, Android 15 r1, Java 25 com release 11, D8 36.1.0 e Rust 1.100.1. [Procedimento](../../tests/differential/README.md#admissão-do-armazenamento-no-lançamento-protegido). Os identificadores de execução abaixo correspondem a pastas locais de logs ou ao sufixo de run-20261215-. As trilhas contêm contadores de processos, sem dados do protetor.

## O que foi comparado

A referência com o APK assinado de SHA-256 `6b9df64ce8e58022776e63863c0fb9346b14afe7104dad0e6a68c90548a46826` é 001202.Vj9HjAda. A execução por am e a por Binder produziram o [oráculo da AET-027](../../tests/fixtures/activity-probe/events.expected). A tentativa com outro certificado falhou. O primeiro build de 7 dez. tinha outra assinatura descartável.

No Mac o shell UID 2000 verifica certificado, manifesto e elegibilidade no Android. A chamada normal de PackageManager não encontra o componente bloqueado. A consulta com flags explícitas só diagnostica a declaração. Antes da transição de ociosidade do ATMS, o servidor UID 1000 testa o IntentFirewall local contra o pacote instalado. Os dois Intents explícitos sem dados diferem apenas pela ação. RUN passa e DENIED é bloqueada pela regra XML. Essa prova de resolução é separada do Intent real, que leva URI e extra. O WMS confirma display 0 confiável, público no escopo Android, acesso do UID 10009, 1080 × 2400 a 420 dpi, contexto do display e recurso do sistema. A posse no host continua restrita à sessão.

A fila de StorageManagerService precisa processar o trabalho anterior. O listener, reset, reposição do usuário 0 serial 0 e prepareUserStorage interno CE passam pelo IVold da geração. O supervisor recebe a confirmação em socket privado de uso único. O fechamento retira a concessão. A notificação do Zygote continua insuficiente para o lançamento. O Android verifica o desbloqueio e resolve o componente, o supervisor valida APK, inode, UID e rótulos. O aplicativo recebe os diretórios do próprio pacote. A HOME de diagnóstico recebe apenas DE. A prova permanece limitada ao perfil sem credencial, sem FBE Android e com custódia privada do host.

## Ensaios

| Sessão | Resultado observado |
|---|---|
| 236bfc17 | Instalação nova 195054.a3b8OplC. Primeira geração artd retirada. Dois clientes de manutenção compartilharam a próxima e a reativação terminou normalmente. |
| f2225f1c | Controle bloqueado 195820.9sEzlVKC. 46 consultas em 45 s, sem componente, boot concluído ou APK. 40 processos recolhidos. |
| e81fd843 | Direct Boot separado com janela e barreira. Aether Home UID 10010 em create com unlocked=false, start e resume. O Probe UID 10009 só executou depois. 45 processos recolhidos. |
| 831f0c62, e62a0ed4, 2e9891d3 | Interrupção parcial, prazo e ciclo normal, respectivamente. Cada controle recolheu 42 processos, cinco negativas, seis verificações de revogação, prontidão retirada e nenhum SIGKILL. Verificadores 195504.56KJ0cCi, 195504.5zo2fWnO e 195504.rODQlo6H. |
| 195528.iKhjz13f | [Dez lançamentos](130-lab/m05-guarded.jsonl) no mesmo volume B. A auditoria 195825.QLIyaAkh comparou cada APK e todos os eventos com a referência, conferiu admissão e retirada e verificou a supervisão. |

O recurso activity-probe-v1, SDK 35, Application, contexto, ação RUN, URI, extra first, start, resume, pause, stop e destroy com finishing=true coincidiram. O fim da Activity deixa um processo em cache até a retirada. A apresentação física segue fora do perfil. ANGLE, composição lógica e reconhecimento da janela passiva permitem exercitar o framework. As recusas de transação de camada decorrem das verificações de chamador e proprietário. O Android não conseguiu aplicar a prioridade da RenderThread por divergência na identificação da thread. A inspeção ZIP do DEX cru da fixture pelo carregador também gera aviso. Preservar as verificações e investigar a apresentação na AET-119.

A política sem HAL usa os 27 pedidos distintos do diferencial Android. A instalação verificou 35 negativas, a abertura 47, todas com EX_ILLEGAL_ARGUMENT e BAD_VALUE no JNI. Os dois perfis rejeitam a trilha do outro e nove mutações. A interface de autorização do Keystore para chaves condicionadas ao desbloqueio permanece ausente. Nenhum aviso desse serviço comprova autenticação.

## Baseline da primeira campanha

[Série medida](130-lab/m05-guarded.tsv) com processos novos no volume B previamente inicializado, codecs locais e observação ligada. Mediana do comando até Application de 16,753 s, MAD 3,179 s, p95 20,946 s. Até destroy 17,088 s e retirada de prontidão 564 ms. CPU parcial 13,996 s, footprint parcial 336.945.984 bytes, 185 threads, 5,5 wakeups de idle e 7.076,5 de interrupção nas medianas. Dez sessões aprovadas, sem recompilação, lacuna no relógio ou timeout de boot. A série anterior de [20 execuções](130-lab/README.md#comparação-final-sem-home) usa outro volume. Não atribuir a diferença à verificação de CE. A série atual não mede instalação, retomada com processo vivo nem primeiro frame.

## Falha, rotação da concessão e persistência

Em [386d3104](030-activation-386d3104.jsonl), após destroy e a persistência do usuário, o processo 34576 ainda estava em cache. O controle pediu resetUser(0) ao StorageManagerInternal original. A fila entregou a segunda transação 4 ao IVold. A geração recusou com IllegalStateException (-5) antes de substituir o inventário, retirou o canal em 1,04 ms e o processo foi recolhido em 17,05 ms desde o pedido. O SystemServer permanecia vivo. Sessão **reprovada** em 195936.pXo4Uks0. O controle de revogação 200027.IviEBYVC confirmou 42 recolhimentos, SIGTERM do aplicativo, zero SIGKILL e prontidão retirada. O [teste de regressão](../../tests/differential/activity-shutdown-test.py) cruza ambas as classificações e remove marcadores obrigatórios.

Em 195956.iBAIyuu6 um escritor de teste criou um arquivo privado de estágio no volume B, gravou 11 bytes, fez fsync e saiu com 42 antes da publicação. Em [37166de3](030-activation-37166de3.jsonl), 195956.C9T2Pdy7, outra geração abriu a custódia, descartou apenas o temporário validado e executou o Probe. Em 200016.Q0OpmR6z o comparador confirmou os oito registros distintos e inalterados de identidade, proprietário, superchaves e protetor nos volumes B e D. O teste de Store também recusa um protetor transplantado entre dois proprietários. A interrupção exercita o estado em disco antes de rename. Permanece pendente interromper o próprio import Binder, comprovar revogação concorrente e exercitar a recuperação de um reset tardio no mesmo boot com os efeitos de onUserStarted, listener de volumes e storaged. AET-030 e 128 continuam abertas.

## Tentativas recusadas

- 2f1c185a e 17502099 expuseram respectivamente leituras posteriores de áudio e reativação legítima de artd antes da manutenção. O teste exige a sequência completa quando iniciada, saída normal das gerações do provisionamento e uma única geração compartilhada pelos clientes simultâneos. Uma tentativa paralela foi recusada pelo lock do volume em 194342.hAuPgsg9.
- ee435e10 atingiu o timeout com wallpaper. Em ee435e10 e 1a19f911 houve gravações iniciais de SettingsProvider. Em 9c30dd2d o controle bloqueado mudou zen_settings_updated e registrou 50 recusas de áudio. A tentativa ee29132b usou uma previsão incorreta de 50 recusas no volume estável. O controle final exige as 47 originais e igualdade byte a byte. A primeira utilização ainda precisa de um caminho de provisionamento reprodutível.
- 194600.cC1Ddyz0 com janela e sem barreira apresentou transação 8 sem suporte após início do desbloqueio. Com barreira, c01ffc54 e 92e04bb7 passaram com fábrica original e local, respectivamente. A barreira não altera estados Android. A rota normal segue sem HOME, android:ui ou processo de alocação gráfica.

## Regressão

- 200035.qsjFfMvT, 313 testes Rust com keystore. 200037.QG7dAKFF, Clippy de todos os alvos sem avisos. 200044.qF75qjAb, diferencial release compilado.
- 200034.bNmBRPzE e 200035.kRHUg8OL, auditoria de identidade e política do Keystore. 200035.O8O4WAvV e 200035.Qm72NJ1h, mutações de áudio. 200111.vFdsB9UJ, 11 testes de supervisão com as duas trilhas de reset.
- 200044.aeFbaBtC, tests/verify.sh com CARGO_BUILD_JOBS=1 e saída 0. A referência Android foi conferida pelos registros existentes. Nenhum novo lançamento no AVD nesta rodada.
