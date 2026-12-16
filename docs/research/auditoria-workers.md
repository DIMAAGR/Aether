# Counter instalado · processos, memória e ART

## Matriz de replay preparada antes da bateria

| Caso | Condição | Critério |
|---|---|---|
| Identidade e vida | PID repetido, estranho ou sem coleta, encarnação ou relógio trocados, regressão de contadores | Recusar |
| Medição | Uma ou duas amostras e base Mach 125/3 | Ausência explícita ou delta convertido e máximo observado |
| Binder | Oferta isolada, despacho malformado ou sem oferta correspondente | Não inventar uso nem associar por proximidade |
| Manifesto e runtime | Conteúdo privado, hash inválido, PID alheio e carga recusada | Excluir das confirmações |
| Duas capturas públicas independentes | Counter instalado, v6-public de 08fe22a14a e ddb154de53 | Verificar proprietário, encerramento, 17 workers, 3 projeções ART e lacunas de cobertura |

## Recorte verificado

Em 16 dez. 2026 o replay local em Python 3 usou as sessões macOS ARM64 do Android 15 com `target/release/aether run dev.aether.probes.counter -l --hold 3` em `v6-public`. São aberturas com logging e encerramento automático. A campanha de cliques, a variante silenciosa e o Android de referência exigem evidências próprias.

| Captura | session.prepare → primeira apresentação | CPU parcial até a última amostra por PID | Wakeups ociosos parciais | Maior footprint observado em um PID |
|---|---:|---:|---:|---:|
| [ddb154de53](../../tasks/evidencias/125/workers-ddb154de53.json) | 10.655,43 ms | 9.102,77 ms | 146 | 183,52 MiB |
| [08fe22a14a](../../tasks/evidencias/125/workers-08fe22a14a.json) | 10.776,87 ms | 10.100,34 ms | 93 | 152,86 MiB |

Ambas têm 17 filhos supervisionados, 17 recolhidos, zero `kill_requested`, 10 com amostras pareadas, 181 ofertas e 113 primeiros despachos Binder. O total exclui CLI, supervisor e processos do host fora do conjunto instrumentado. O replay exige origem APK, PID de término compatível, destruição do Counter, apresentador revogado com saída 0 e retirada final de prontidão. A contagem e a presença de três ART foram verificadas no resultado, sem fixar esses totais como contrato do produto.

Reprodução enquanto as suítes brutas estiverem na retenção local de dez lotes, a partir da raiz

```sh
python3 tests/differential/worker_inventory_test.py -v
python3 tests/differential/worker_inventory.py target/differential/suites/m06/*08fe22a14a/v6-public/activity-*
python3 tests/differential/worker_inventory.py target/differential/suites/m06/*ddb154de53/v6-public/activity-*
```

Quatro testes isolados e os dois replays saíram com 0. Os JSON são derivados portáveis para consulta. Para repetir o processamento são necessários `activation.jsonl`, stdout/stderr por filho e os três manifestos da mesma geração. Não houve execução adicional do APK ou mudança no caminho de abertura.

## Inventário por autoridade

Linhas de [session.py](../../src/core/app/activity/session.py) na revisão de leitura `a64bf45`. O supervisor usa `process` (84) com FDs explícitos, `__hosted` e `--no-trace` no linux-launch público. A tabela resume argumentos por função, sem distribuir segredos ou números efêmeros de FD. S é a composição de sessão em `exercise_readiness` (2496), U é o caminho gráfico de `supervise_ui` (269), D é a delegação por descritor Binder, J é `linux-launch dex-high-heap framework <projeção>`. Colchetes indicam entradas condicionais. A coluna final registra hipóteses de evolução sujeitas a diferencial.

| Filho | Solicitante, método e linha | Entradas e uso observado | Limite de compartilhamento |
|---|---|---|---|
| authority | S, domain 497 | binder-domain, papéis, política, canais e display. Oferece SurfaceFlinger e SurfaceFlingerAIDL | Fronteira confiável por domínio. Revogar handles antes de liberar |
| manager | S, exercise_readiness 2918 | linux-launch binder-service-manager remote, D, poll e propriedades. Context manager pronto | Resolução upstream por domínio, sem reunir domínios |
| installd | S, start_installd 1311 | D, storage, seapp, [reopen]. Recebe chamadas installd mesmo em reabertura | Preservar separação dos dados privados e investigar operações invariantes |
| vold | S, start_vold 1270 | D, inventário, admissão, [mídia]. Recebe vold | Manter a autoridade CE/DE por ambiente, sem cache de desbloqueio |
| netd | S, start_netd 1148 | D e parâmetros DNS. netd e dnsresolver recebem chamadas do framework | Ativar por operação autorizada. Sem inferir tráfego externo |
| lmkd | S, start_lmkd 1393 | canal, áreas, [propriedades, script, orçamento]. Registra processos fora do Binder | Avaliar pressão nativa preservando política por consumidor |
| health | S, start_health 1359 | D, IHealth/default e callback | Investigar adaptador sob demanda por observador |
| provider | S, exercise_readiness 3082 | linux-launch binder-provider, D. Consultas apexservice | Compartilhar inventário somente por versão validada |
| managed | S, exercise_readiness 3089–3160 | J server-bootstrap. UID 1000, package, activity e demais serviços | Separar autoridades antes de dispensar o processo privilegiado |
| installer | S, prepare_installer 2396–2416 | J launch-activity, componente, identidade shell UID 2000. Cliente de package e activity | Encerrar após entrega. Candidato a cliente nativo com autorização equivalente |
| audio | S, start_audio_policy 1046 | audioserver, D e parâmetros. media.audio_policy e media.audio_flinger | Separar política por consumidor da aquisição física |
| gatekeeper | S, start_gatekeeper 880 | gatekeeperd, D e diretório. Oferta IGateKeeperService sem primeiro despacho observado | Investigar demanda, proteger credenciais em domínio próprio |
| keystore | S, start_keystore 827 | D, diretório, identidade, [reopen]. IKeystoreService/default e maintenance | Conservar isolamento das chaves e revogação |
| graphics-allocator | U, 387 | D. IAllocator/default, três alocações de layout | Pool por geração e formato só após fence e revogação |
| angle-display | U, 425 | angle_display, socket GPU e dependências EGL/GLES. Saída 0, uso efetivo indeterminado | Instrumentar antes de adiar ou retirar contenção de falhas |
| activity-probe | U, 444 | J activity-thread, projeção do APK e identidade própria. Desenho e término do Counter | Processo por aplicativo. Sem compartilhar heap ou identidade |
| preview | U, present_visual 2127 | binário AppKit/Metal, FD, PID, título e hold. Sete apresentações em 08fe22a14a | Composição por janela, isolar credenciais do produtor |

Todos aparecem na entrada pública. Nenhum foi demonstrado exclusivo de testes. Despachos a serviços pelo framework podem ocorrer mesmo sem demanda explícita do APK. O nome `installer` também cobre o cliente de lançamento do aplicativo já instalado.

## Custos observados em 08fe22a14a

Início após Popen e coleta pelo supervisor em ms relativos a session.prepare. CPU de usuário + sistema em ms entre amostras com mesmo PID, start_ticks e base Mach. Máximos amostrais de footprint em MiB e threads. O traço indica falta de par. As três últimas colunas contam ofertas, primeiros despachos emitidos e recebidos.

| Filho | PID | Início | Coleta | CPU | MiB | Threads | Ofertas | Emite | Recebe |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| authority | 53311 | 436 | 15805 | 281,33 | 4,11 | 28 | 2 | 1 | 14 |
| manager | 53312 | 468 | 15805 | 266,63 | 12,24 | 1 | 0 | 0 | 0 |
| installd | 53313 | 727 | 15804 | — | 0,16 | 1 | 1 | 0 | 7 |
| vold | 53314 | 742 | 15803 | — | 0,27 | 1 | 1 | 0 | 9 |
| netd | 53315 | 748 | 15803 | 4,10 | 1,72 | 1 | 2 | 0 | 5 |
| lmkd | 53316 | 754 | 15802 | 4,90 | 2,02 | 2 | 0 | 0 | 0 |
| health | 53317 | 760 | 15802 | 7,15 | 2,11 | 1 | 1 | 0 | 2 |
| provider | 53318 | 766 | 15801 | — | 0,17 | 1 | 1 | 0 | 5 |
| managed | 53319 | 980 | 15800 | 8038,79 | 152,86 | 133 | 167 | 69 | 36 |
| installer | 53332 | 5383 | 8442 | 0,28 | 0,17 | 1 | 0 | 6 | 0 |
| audio | 53333 | 5386 | 15800 | 22,98 | 1,91 | 1 | 2 | 0 | 30 |
| gatekeeper | 53334 | 5397 | 15800 | — | 0,08 | 1 | 1 | 0 | 0 |
| keystore | 53335 | 5405 | 15799 | — | 0,17 | 1 | 2 | 0 | 1 |
| graphics-allocator | 53336 | 8388 | 15698 | 5,71 | 1,73 | 1 | 1 | 0 | 4 |
| angle-display | 53337 | 8418 | 15698 | — | 0,11 | 1 | 0 | 0 | 0 |
| activity-probe | 53338 | 8421 | 15697 | 1468,47 | 108,17 | 10 | 0 | 37 | 0 |
| preview | 53339 | 8446 | 15624 | — | 0,17 | 1 | 0 | 0 | 0 |

[FirstUse](../../src/subsystems/android/binder/first_use.rs#L31) observa o primeiro despacho de cada combinação emissor, dono, objeto e código, inclusive consultas de interface. Os JSON contêm `offers` [nome, µs], `first_dispatches` [µs, papel, nome, código, PID dono] e `received_first_dispatches` [µs, nome, código, PID emissor]. A associação usa nome e instante exato da oferta recuperado por diferença no relógio do broker. Despacho pode falhar. O último desses eventos ainda é um primeiro despacho de alguma operação. O último acesso, repetições, respostas, Binder sem nome e IPC em outros canais permanecem abertos.

Entre criação e marca de prontidão decorreram cerca de 238 ms no manager, 9 ms até registro de áudio e 5 ms no alocador. O managed nasceu em 980 ms, ofertas de pacote foram observadas em 5.369 ms, o despacho de storage em 7.377 ms, o desbloqueio em 8.066 ms e a autorização em 8.385 ms. A janela até o primeiro recibo após criar o APK foi de aproximadamente 2.356 ms. Esses intervalos se sobrepõem à execução dos filhos. CPU concorrente, tempo bloqueado, tempo fora da CPU e latência crítica exigem medidas distintas.

O pedido de parada em 15.656,82 ms precedeu a retirada de prontidão em 148,51 ms. `already_exited` significa que o supervisor encontrou o processo terminado. Há saídas -15 registradas. Coleta tardia não mede a duração do encerramento de cada filho. O installer teve só 0,61 ms entre amostras apesar da janela de 3.059 ms até a coleta. A [AET-095](../../tasks/095-trace-configuravel.md) precisa recuperar o fim por PID.

## ART, Bionic e memória

A evidência por PID junta `runtime.cc`, fallback imageless e referência a framework.jar em DexFile ou no chamador JNI. Em ambas as sessões o resultado é três ART. O managed inicializa o servidor, o installer executa o cliente Java e o activity-probe executa o aplicativo. A prioridade de substituição é o cliente transitório após provar resolução, autorização e erros equivalentes. Seu custo evitável ainda não foi medido. O managed lidera a CPU observada, mas esse agregado inclui serviços, Binder, Java, JNI e runtime.

| PID lógico | Mapa do intérprete em 08fe22a14a, ms | Entradas .so / .jar da projeção | Nomes carregados com sucesso pelo nativeloader |
|---|---:|---:|---:|
| manager | 2,510 | — | — |
| provider | 2,555 | — | — |
| managed | 2,822 | 55 / 19 | 17 |
| installer | 3,244 | 52 / 6 | 6 |
| activity-probe | 2,872 | 52 / 13 | 10 |

Cada um dos cinco relatou 664 acessos TLS adaptados. [PreparedProcess::load](../../src/subsystems/execution/process/mod.rs#L61) separa o mapeamento do intérprete da carga principal. O número de sítios adaptados não informa a frequência dinâmica. [Perfil ART](../../tests/differential/m03.rs#L1961) e [imagem](../../tests/differential/m03.rs#L1964) precisam ser analisados sob a restrição do heap alto. Conservar o ART upstream interpretado e o comportamento imageless. O stderr do managed registra falha de libsoundpool.so, excluída das cargas confirmadas. O JSON registra nomes de cargas bem-sucedidas por PID. O loader dinâmico pode carregar outras dependências.

Os três manifestos têm 58 pares caminho/SHA-256 comuns em /system e /apex. Trata-se de interseção declarada. Verificar identidade do objeto, assinatura e imutabilidade antes de reutilizar. [AET-101](../../tasks/101-segmentos-compartilhados.md) exige evidência de páginas físicas. Há três layouts de 12.801.600 bytes cada (1200 × 2667 × 4). Faltam a simultaneidade, o alias entre CPU e GPU e o custo do drawable. O JSON separa RSS, footprint, wired e threads por amostra. Máximos de PIDs diferentes não formam um total de sessão.

## Próxima medição condicionada

1. Marcar primeira e última operação, resposta ou erro por capacidade e geração em cada transporte. Correlacionar solicitação, execução, espera, callback e término com PID, TID e relógio calibrado. Capturar uso final do filho ao recolher. Separar custos do observador com a mesma fixture e ordem alternada.
2. Perfilar o managed entre criação, oferta, autorização e primeiro quadro, e o cliente efêmero até a entrega. Atribuir tempo exclusivo por pilha e intervalos concorrentes por união. Distinguir leitura/validação ELF, mmap, relocação, símbolos, Bionic, TLS, JNI, Runtime::Init, heap, classes, verificação, interpretação, GC, faltas, I/O e travessias Darwin. Sem essas pilhas, não há atribuição válida de custo por método.
3. Correlacionar regiões VM, descritores e proprietários ao nascer, na oferta, na autorização, no primeiro quadro, em repouso após estabilização e antes de sair. Após coleta conferir resíduos no supervisor, host gráfico e caches. Separar regiões reservadas, privadas, compartilhadas e sujas, heaps Rust/ART, ELF e dylibs, DEX/JAR e recursos, Binder, stacks/TLS, buffers, texturas e Metal por ID. Reportar desconhecidos, inclusive recusas legítimas de inspeção do sandbox.
4. Só isolar uma operação apontada no caminho crítico pelas pilhas. Na [AET-096](../../tasks/096-clock-gettime.md) e [AET-097](../../tasks/097-throughput-art.md), preservar entradas representativas, comparar controle e candidato alternados no mesmo host, registrar valores individuais, mediana e dispersão, e invalidar mudança de carga, perfil, entrada, identidade ou resultado. Repetir a [AET-043](../../tasks/043-bench-sessao.md) integrada antes de atribuir ganho ao usuário. Nenhum microbenchmark novo foi justificado pelo replay.

## Amostra independente af42

O [mapa de memória](../../tasks/evidencias/043/133/memory-af42.json) corresponde a um único Counter instalado em 16/12/2026. A captura 190945.vySH7YSU seguiu 17/17 identidades por PID e start_ticks. Mediu os valores do rusage V2 em intervalos de cerca de 250 ms e guardou os deslocamentos reais. A CLI usou keystore, -l e hold 10. O comando `python3 tests/differential/counter_memory.py` executa a coleta local, incluindo os arquivos memory.jsonl e managed.sample no diretório da sessão. O tempo até Metal foi 16.067,414 ms sob o profiler. Não comparar com a abertura normal como se a diferença fosse apenas CPU do observador.

| Marco do host | Amostra relativa | SystemServer | Cliente shell | APK | AppKit |
|---|---:|---:|---:|---:|---:|
| managed.spawn | +45,010 ms | 47,8 | — | — | — |
| launch.prepare | −118,308 ms | 263,9 | — | — | — |
| activity.spawn | −62,221 ms | 149,7 | 100,8 | — | — |
| metal.presented | +41,610 ms | 153,0 | — | 141,1 | 76,1 |

Footprint em MiB por processo. Travessão indica ausência de amostra nessa fronteira. Os registros de vmmap são posteriores ao primeiro quadro, em instantes diferentes. O servidor tinha 404,9 G de espaço virtual sem reservas, 296,9 M residentes, 103,9 M residentes em arquivos mapeados e 832 K em pilhas. O APK registrou 284,2 M residentes, incluindo 94,2 M de arquivos mapeados. AppKit registrou IOSurface com 24,8 M residentes. Não atribuir automaticamente toda IOSurface ao framebuffer do APK. Falta separar heaps ART/Rust, TLS, DEX, Metal e páginas físicas compartilhadas por objeto.

**Repouso observado.** A partir de quatro segundos depois do primeiro recibo até antes do pedido de fechamento, 6,236 s entre amostras utilizáveis. O APK não acumulou ticks de CPU, o apresentador acumulou 1,204 ms, o servidor 183,692 ms, a autoridade 76,668 ms, o provider 35,181 ms e o manager 30,079 ms. Respectivamente 0, 0, 13, 14, 0 e 1 idle wakeups. Os contadores não identificam o evento que causou cada despertar. Todos os filhos foram recolhidos. Não restou nenhum dos pares PID e início. Não medimos a memória residual global do macOS.

**Limite causal.** sample PID 2 10 em 190947.x6ESK8UD. A primeira thread tem 131 amostras e endereços do convidado sem símbolos. No agregado de threads aparecem kevent em 4.085 topos e __psynch_cvwait em 1.791. Essas contagens incluem bloqueio simultâneo. Não equivalem a tempo de CPU nem sustentam um microbenchmark de ART. AET-097 ainda precisa associar PC, mapeamento ELF e método antes de atribuir o custo. Para repouso, priorizar a origem de eventos de managed e authority sobre o loop gráfico.
