# AET-130 · Segundo ciclo de consolidação

15 de dezembro de 2026 · macOS Apple Silicon, Darwin 27 · Android 15 ARM64, 16 KiB. Mesmo Mac e Activity Probe assinado, SHA-256 `6b9df64ce8e58022776e63863c0fb9346b14afe7104dad0e6a68c90548a46826`. [Reprodução](../../../tests/differential/README.md) · [apksim](../../../docs/research/apksim.md) · [controle anterior](../119-ab.md).

## Volume provisionado do Aether

[Primeira série](aether.jsonl) 173216.YWa2Cydi com saída 1, seguida de [outro par](repeat.jsonl) 173430.C7dV22dl com saída 0. Ordem janela, original, original, janela, janela, original. Mesmo volume persistente em série, sem restauração integral entre execuções. Hash de configurações protegido pelo ensaio. Cada comando recria workers, inclusive o ART. Sem papel de parede, com preparação de áudio, métricas de mídia sem destino desativadas e contadores ligados. O comando inclui o driver diferencial. O ponto spawn é o marcador do supervisor e os callbacks são observações do coletor. A janela do teste é da HOME. Não há primeiro frame do APK headless.

[Estatística](host.tsv) com mediana, desvio absoluto mediano e percentis por posto superior. Para n menor que dez, p90 e p95 são o máximo. São amostras exploratórias, sem estimativa confiável da cauda. O denominador de falhas inclui a execução com recompilação. As latências excluem recompilação, divergência de relógio e reprovação.

| Mediana | HOME original, 3/3 | Janela mínima, 2/3 |
|---|---:|---:|
| Comando até spawn do APK, ms | 27621 | 18838 |
| Spawn até Application, ms | 2088 | 2087 |
| Comando até Application, ms | 29709 | 20924 |
| Desvio absoluto mediano, ms | 159 | 190 |
| Retirada de prontidão após pedido de parada, ms | 562 | 558 |
| CPU parcial, ms | 17622 | 16555 |
| Footprint parcial, bytes | 416689384 | 431123712 |
| Threads parciais | 198 | 199 |
| Wakeups idle / interrupção | 267 / 16220 | 114 / 9414 |
| Workers iniciados | 44 | 45 |

Os contadores de [home_results](../../../tests/differential/home_results.py) cobrem servidor, autoridade, HOME, alocador, APK, manager, health, lmkd e netd quando ambos os marcadores existem. CPU e wakeups são diferenças. Threads e footprint são somas de observações finais em instantes distintos. Faltam pico simultâneo, memória residual e consumo ocioso após retirada. A janela dispensa android:ui, conserva um processo HOME próprio e o alocador. Nenhum timeout de 30 s. A diferença de 8,785 s entre medianas mede as variantes neste perfil. Não isola o ganho da mudança de classpath ou do reaproveitamento de canais.

## Ordem de investigação

[Intervalos consecutivos](detail-timeline.tsv) reconstituem a origem com precisão de microssegundos a partir do tempo até spawn. [Árvore interna](detail-spans.tsv) por PID e TID mostra spans a partir de 100 ms, com duração e saldo exclusivo de filhos rastreados. Tempo exclusivo inclui bloqueios. O trabalho paralelo não se soma à parede. Medianas independentes não precisam fechar o total.

1. **HOME original até boot_completed** ocupa 12,050 s contra 2,688 s. A janela mínima reduz a espera por idle, mantendo desenho e autorização. ATMS e WMS ainda conduzem a primeira Activity até o idle. AMS termina o boot, a fase 1000 permite o avanço do UserController e o PM só então expõe o componente dependente de CE. Sem HOME, o controle anterior a9176a64 permaneceu bloqueado. Para retirar as duas HOMEs, separar essa notificação da disponibilidade real de identidade, chaves e volume. Não declarar boot ou unlock antecipado.
2. **Servidor até preparação do cliente** ocupa 8,422 s na janela. Em 60f04c0b o TID principal 88694 gasta 951 ms antes dos serviços e 5815 ms em StartServices. Dentro deles, 2183 ms no PM, incluindo 1885 ms de criação, com 1456 ms exclusivos. Preservar resolução, dados por usuário e grants. Medir leituras e escritas antes de reutilizar índices por versão. Fontes e prepareAppData já rodam em paralelo. Separar provedores, conectividade e notificações somente após verificar acessos por outros serviços e callbacks de fase.
3. **Shell até autorização da HOME** ocupa 3,050 s. O cliente de reabertura dispensa a publicação do DEX de diagnóstico e de services.jar. O instalador conserva o receptor do PM e o servidor mantém seu classpath. Repetir instalação hospedada e isolar o efeito em pares com o cliente anterior. Não atribuir o intervalo inteiro à resolução de classes.
4. **Preparação da sessão até servidor** ocupa 2,852 s. A requisição incompleta de propriedades é um controle diferencial concorrente. Preservar erro e EOF no teste. Não transportar a injeção de falha para o caminho de produto. O custo anterior à preparação é 1,261 s e inclui o harness.
5. **Processo do APK até Application** ocupa 2,087 s. Em 60f04c0b foram 1831 ms de CPU em 2003 ms de parede, 63 pageins, 20 transações Java observadas e 26438 chamadas Unix. [Detalhes](detail.tsv) distinguem preload, ponte e primeira chamada. A diferença de CPU agregada e parede não identifica o tempo bloqueado de cada thread. Medir stacks e escalonamento antes de reter ART ou compartilhar dados entre identidades.

## Falha que impede a promoção

Em 232bd020 os sete eventos ocorreram. A recompilação impediu a comparação de latência. A reprovação funcional independente foi a chamada 8 de IVold com erro -7. O reset chegou 283 ms depois de unlocking. Nos cinco outros casos chegou 124 a 178 ms antes. A descoberta de codecs esperou de 5006 a 5044 ms em paralelo. StorageManagerService consulta HEVC em configureTranscoding, passa por MediaCodecList e pela espera de media.player e chega à reposição de usuários desbloqueados. O perfil de diretório ainda não implementa o volume emulado, listener e contabilização de storaged para essa restauração. Eliminar a consulta exige provar que nenhum consumidor depende da decisão de transcodificação. Mesmo sem ela, a ordem inversa precisa funcionar. [Análise de armazenamento](../../130-consolidacao-qgk.md#política-de-áudio-e-reposição-de-armazenamento).

Persistem por rodada dez recusas gráficas, oito por chamador, uma por proprietário e uma operação sem suporte. Preservar as negativas de autorização. Separar o sink ainda sem suporte das negativas esperadas. Os dois avisos de KeyStoreAuthorization por sessão não comprovam autorização. Verificar entrega e revogação efetivas. Conservar as 47 recusas de áudio e 56 erros JNI por execução nos JSONL. Exigir o diferencial do ciclo, prontidão legítima, integridade de armazenamento, autorização e saída supervisionada separadamente.

## Validação local

Em 15/12, evidence-run 173525.TfRNNFVQ passou 305 testes da biblioteca com keystore, 173534.J7XNQ72n passou Clippy de todos os alvos com avisos como erros, 173536.1Rqp2qEV compilou o diferencial release e 173536.x3S14wcF passou tests/verify.sh (M00). Os três testes offline do laboratório passaram em 173808.6gOgW9jJ. Extração dos seis perfis em 173814.LQFcekor. O extrator requer os logs locais. Os relatórios de mediana podem ser regenerados diretamente dos JSONL.

## Android de referência

AVD dedicado Aether_API35_16K, sem snapshot. macOS 27.0 26A428, Python 3.11.6 e Rust 1.100.1. O tempo de boot observado inclui descoberta e a sondagem de reference.sh. A instalação vem em seguida. Depois, cada par começa por force-stop e lançamento explícito, com sete eventos, seguido da recriação da Activity no mesmo PID com seis eventos e sem segundo Application. Os intervalos de logcat usam o relógio do convidado. Os comandos usam o relógio monotônico do Mac. am start -W inclui ADB e o retorno do sistema. Não subtrair esses relógios nem comparar esse retorno com o marcador Application do Aether.

| Série | Boot observado | Instalação | Resultado |
|---|---:|---:|---|
| [avd1](avd1.jsonl) 172645.Wcxxs5Nk | 37,02 s | 5,09 s | A coleta por sondagem capturou cinco eventos no terceiro processo novo. Falhou após dois pares. |
| [avd2](avd2.jsonl) 172915.NV4ZVj2r | 33,20 s | 3,92 s | Cinco pares completos com leitura contínua do logcat. [Distribuição](avd.tsv) |
| [avd3](avd3.jsonl) 173824.SNRhieJ5 | 30,35 s | 18,97 s | Um par completo. No segundo processo novo, am retornou timeout com WaitTime de 14304 ms. [Distribuição](avd3.tsv) |

Na série completa, a mediana de am_proc_start até Application foi 385,282 ms e o desvio absoluto mediano foi 182,430 ms. De Activity.onCreate a onResume foram 72,377 ms em processo novo e 7,295 ms em PID preservado. O tempo de instalação e a latência variaram fortemente na repetição. Não atribuir a falha a um serviço ou ao coletor sem trace. Não agregar os três protocolos. O retorno de stop mede o comando e não a liberação física da VM. O serial dedicado estava ausente após avd3. A versão seguinte do coletor exige confirmação explícita de stop, verificada offline nos quatro testes de 174104.Gt09AsfF. Ainda não foi repetida no AVD.

Faltam Quick Boot em AVD separado, apksim instalado, custos de CPU, memória e wakeups do emulador, tempos externos de criação do processo Android e Aether com capacidades compartilhadas vivas. A série hospedada não substitui uma campanha de dez pares por configuração nem o perfil hierárquico de CPU e esperas com e sem instrumentação.
