# AET-119 — HOME transitória e custo dos controles

15 dez. 2026, árvore sobre bb0ae3d. Apple M3, macOS 27.0, Android 15 ARM64 de 16 KiB. Uma captura utilizável por cenário, sem inferência estatística. Os controles hospedados abriram sessões novas sobre o mesmo volume já provisionado. A HOME mínima rodou em AVD descartável já desbloqueado. Não há comparação de velocidade entre plataformas nem prova de boot da HOME mínima.

## Resultado funcional

| Cenário | Medida de abertura | Dependência gráfica e saída |
| --- | --- | --- |
| Original em badfa1ae | WaitResult da HOME de 2 951 ms, 40 272 ms até desbloqueio após a espera de lançamento, 47 785 ms de launch.prepare até Application | Janela de android:ui, alocador e display lógico. Timeout de boot do WMS, fase 1000 e sete eventos no PID 97995. Da parada até retirada de prontidão 699 ms. |
| Aether Home no AVD AE3A.240806.043 | am start -W devolveu Status ok, WaitTime 709 ms e nenhum TotalTime. O traço marcou lançamento cancelado após resume | Theme.NoDisplay, sem layout, widget, desenho próprio, wallpaper ou animação solicitada. ViewRootImpl zero na amostra, nenhuma janela ou camada residual do pacote. O processo 3762 continuou em cache. |
| Sem solicitar HOME em 297d785d | 46 consultas durante 45 003 ms. Controle observado aos 46 962 ms do pedido. Sem Application | Fase 600, usuário bloqueado e componente indisponível. Sem android:ui, alocador, cliente ANGLE ou APK. Da parada até retirada de prontidão 606 ms. |

Os controles hospedados recolheram respectivamente 44 e 40 participantes, sem SIGKILL, com cinco recusas de acesso e seis verificações de revogação. A sessão retornou 1 em ambos, com 34 e 33 recusas de áudio. Houve também falha de android.anim em badfa1ae. As três comparações de eventos com a fixture e as duas capturas Android anteriores passaram.

A fixture dev.aether.home obteve UID 10208, separado do APK e do sistema. PackageManager a incluiu entre candidatos e o launcher padrão permaneceu intacto. A Activity registrou create, start, resume, pause, stop e destroy com finishing=true. Um Intent VIEW foi recusado. O controle no mesmo AVD abriu o APK sem invocar a fixture e depois de invocá-la, com WaitTime de 2 668 e 944 ms. Ambos reproduziram os sete eventos. A ordem, os caches e a coleta impedem atribuir a diferença à HOME. Esse controle no AVD tinha um launcher Android padrão ativo.

APK de referência 6b9df64ce8e58022776e63863c0fb9346b14afe7104dad0e6a68c90548a46826. SHA-256 dos sete eventos 1d1dc471e0e0ed7b60ad8bccbb53ee502060b4f789ef67fcea07b411f8d6a355. Aether Home compilada com javac 25, release 11, D8 e build-tools 36.1.0, API 35. APK sem assinatura 7dd3c1d03c8bf830ec546d531a2f1502def0cc9166519456f65f81fd9681760d. Assinatura efêmera de teste. O hash do pacote assinado está no extrato do AVD.

## Contadores observados

macOS, CPU acumulada no intervalo e footprint físico final em bytes. SystemServer e autoridade Binder foram amostrados desde a fronteira do pedido até a parada. HOME e alocador foram amostrados do spawn e da prontidão respectivos até antes da parada. Os dois tipos de wakeups são os contadores de pacote ocioso e interrupção do Darwin.

| Cenário e processo | CPU ms | Footprint | Wakeups ocioso | Wakeups interrupção |
| --- | ---: | ---: | ---: | ---: |
| Original · SystemServer | 2843 | 134778456 | 171 | 10127 |
| Original · autoridade | 2850 | 4637224 | 1085 | 83892 |
| Original · HOME | 2695 | 80742416 | 139 | 7128 |
| Original · alocador | 163 | 1868184 | 0 | 0 |
| Sem HOME · SystemServer | 1782 | 145296864 | 144 | 9233 |
| Sem HOME · autoridade | 2627 | 4260392 | 1124 | 76239 |

No Android, o escalonador registrou 215 intervalos completos em 12 threads da HOME mínima, 135,007 ms de CPU e 105 sched_wakeup. A amostra de dumpsys meminfo após destroy deu PSS de 14 659 KiB e RSS de 88 832 KiB. Havia seis Views e uma Activity ainda contabilizada. Esses contadores diferem dos do Darwin. A captura não exclui uso interno de infraestrutura gráfica pelo Android. O custo integral do boot e a dormência ainda precisam da AET-043.

## Falhas preservadas e condição de revisão

- 62c870d0 registrou ANR de foco da HOME após 5 001 ms. O APK perdeu o prazo de attach de aproximadamente 10 s. O registro já havia sido removido quando o cliente chegou e a chamada JNI de Process.sendSignalQuiet ausente encerrou o SystemServer. Correlação temporal sem prova de causa comum.
- f8f8cdff confirmou usuário bloqueado, mas o lmkd perdeu a resposta ao publicar sys.lmk.minfree_levels. O verificador recusou a limpeza incompleta. Essas falhas permanecem fora das amostras bem supervisionadas.
- SystemUserHomeActivity não estava disponível no AVD. No Aether, o Zygote só aceita android:ui e o APK fixado. A prova também exige o componente e UID de plataforma e WaitResult com tempo válido. A HOME própria requer pacote instalado em ambiente independente, perfil de processo e política Binder próprios. Alterar a identidade de um dos perfis existentes invalidaria a prova. A opção não foi admitida no Aether. Não há medição de WMS nativo ou híbrido alternativo.
