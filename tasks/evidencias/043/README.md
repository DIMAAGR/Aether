# Pós-M06 · custos da sessão gráfica e controles de posse

**Em andamento em 16/12/2026.** Mac Apple Silicon M3, 8 GB, macOS 27.0, Python 3.11. Controle funcional da revisão 8366388, [43 casos](../118/lote-m06.md). A frente experimental mantém a instalação assinada, o controle do PackageManager, os volumes privados e a política de credenciais. Ainda não há série de abertura fria ou quente aprovada.

## Operações isoladas

[20 pares intercalados](host-gates.jsonl) por operação. Rodar `python3 tests/differential/hosted_gate_lab.py` no checkout provisionado. Mediana, desvio absoluto mediano e p95 do tempo de parede em ms. CPU soma usuário e kernel do chamador e de filhos já recolhidos. O escritor de sinais é comum aos braços e fica fora dessa contagem. O JSONL guarda carga do host e amostras individuais.

| Operação | Mediana | MAD | p95 | CPU mediana | Falhas |
|---|---:|---:|---:|---:|---:|
| Três leituras de inode com xattr | 11,201 | 1,532 | 23,416 | 10,277 | 0/20 |
| Três leituras Darwin sem subprocessos | 0,135 | 0,022 | 0,344 | 0,138 | 0/20 |
| Sinal após 2 ms com polling de 25 ms | 32,872 | 2,281 | 35,284 | 0,244 | 0/20 |
| Mesmo sinal com kqueue | 3,195 | 0,039 | 3,386 | 0,219 | 0/20 |

Os três acessos precedem a entrega do APK. Consultar os bytes exatos sem seguir o último link, em cada aquisição. O supervisor já possuía uma implementação Darwin no ensaio de sandbox. A mesma primitiva atende agora a ambos. A fila da espera nasce somente após EOF sem o marcador e observa escrita e saída. Reabrir o teste com `aether test local --only host_readiness_test`. O erro de protocolo de contexto em Python 3.11 no primeiro ensaio exigiu fechamento explícito da fila. Preservar um marcador inteiro antes de avançar. A linha de exceção da thread principal também interrompe a espera pela conexão do WMS.

## Controle gráfico

[Extrato da baseline](f5779874ca.jsonl) gerado com `python3 tests/differential/graphics_profile.py target/differential/suites/m06/20261216-153853-f5779874ca` ou com a cópia preservada das mesmas trilhas. A análise exige uma geração por caso, confirmação de dono e retirada. Não reutilizar o resultado de uma geração para validar outra.

- `host_ms` começa em session.prepare, **depois** da entrada da CLI. O primeiro recibo de apresentação Metal precisa pertencer ao intervalo do apresentador. O instante de observação do conteúdo no ensaio visual tem outra origem. Instalação, cache de página, tempo anterior da CLI e reabertura com ambiente ativo precisam de controles distintos.
- `main_thread_ms` guarda nome, duração inclusiva, tempo residual sem filhos diretos e profundidade. Empilhar aberturas e fechamentos pelo PID e TID principal mesmo entre tags. Não ordenar por hora civil nem somar threads paralelas. O residual inclui espera e trabalho sem instrumentação. Marcadores sem par ficam em `unmatched` e o residual afetado fica nulo. A versão preliminar usava intervalos arredondados e contou filhos em duplicidade no Counter e no Keyboard.
- `resources` são amostras dos workers observados. O maior footprint individual não mede a memória total do grupo. Um worker iniciado não equivale a um processo residente. A CLI pública instrumentada inicia e recolhe 17 workers no controle. A bateria visual com verificações adicionais inicia e recolhe 44 em cada cenário individual.

| Cenário | Preparação até primeiro recibo Metal (ms) | Criação do PackageManager inclusiva (ms) | Residual (ms) |
|---|---:|---:|---:|
| CLI com Counter instalado e -l | 13.279,938 | 1.541 | 1.306 |
| Hello | 13.282,428 | 1.169 | 929 |
| Counter | 11.384,317 | 1.069 | 856 |
| Input | 14.335,277 | 1.127 | 906 |
| Teclado no Input | 10.677,997 | 1.099 | 884 |
| Layout | 11.552,111 | 1.161 | 917 |

Na CLI, StartServices durou 4.881 ms incluindo 1.770 ms de StartPackageManagerService. A varredura de sistema usou 684 ms com 11/18 entradas em cache. A thread de parsing relatou 367 ms para Shell e 139 ms para framework-res. Esses custos se sobrepõem à sequência principal. Não há prova de que o residual inteiro seja removível.

## Elegibilidade do cache de pacotes

O [PackageCacher do AOSP r1](https://android.googlesource.com/platform/frameworks/base/+/android-15.0.0_r1/services/core/java/com/android/server/pm/parsing/PackageCacher.java) compara [st_mtime](https://developer.android.com/reference/android/system/StructStat) em segundos e confere o caminho desserializado. A projeção criava diretórios novos. Isso invalidava até pacotes imutáveis. Após obter o bloqueio exclusivo do volume, conferir a versão do perfil, o digest do APK projetado e a entrada privada do parser. O mtime do diretório projetado passa a representar a última modificação da árvore de origem, incluindo o próprio APK. Manter intactos o pacote, o cache e o arquivo de origem. O Android ainda decide o aproveitamento.

O [lock](../../../src/core/app/activity/package_cache.lock) registra caminho, hash do pacote de plataforma já admitido, nome da entrada e hash do resultado do parser. A extração conferiu igualdade em quatro volumes independentes (Hello, Counter, Input e Layout). Não admitir APKs por esse mecanismo. Regerar somente após nova varredura original em volumes independentes e revisão do produto e parser. Escopo de quatro pacotes sem splits. Não estender a dados de terceiros. Sem prova compatível, conservar a projeção nova. Recusar troca de conteúdo da projeção e caminhos indiretos de cache. A primeira reprodução em cópias reconheceu dois de quatro diretórios. A gravação dos outros dois atravessou a fronteira do segundo. Considerar a data mais recente do diretório e arquivo reconheceu quatro em cada volume. Os sete controles locais cobrem expiração, alteração, links, permissões, ausência e perfil diferente.

## Tentativas e limites

- Lote 8e3e63b51f e repetição com a detecção antecipada de falha principal em 134045.IQuGOagR. Seis casos locais ao final. CLI fdcfac0884 passou 2/2. Rust 46/46 testes de display, incluindo recorte quadrado, restauração e retirada do produtor. Sem alegação de substituição completa do WMS.
- Lote gráfico e2a5e9170d anterior à otimização de cache. 38/43 aprovados. Layout, Counter com Layout e perda de processo com Layout registraram interrupção do arrasto por falta de foco nos passos 1, 6 e 9. Duas verificações de Layout ficaram bloqueadas. Preservar FAILED até repetir. A classificação LayoutFocusInterrupted exige também CANCEL e a sequência inicial esperada.
- Lote M05 4f5066ae35. O caso reset-restored parou antes do exercício do IVold. O [Bionic](https://android.googlesource.com/platform/bionic/+/android-15.0.0_r1/libc/bionic/system_property_set.cpp) informa -1 interno para uma leitura curta. A reprodução de transporte registrou EOF após 135 operações no controle 134522.ZGcYt6Ku. Trocar recvmsg, antecipar poll ou encerrar apenas a escrita não resolveu. Manter o direito enviado por SCM_RIGHTS até a resposta passar pelo serviço preservou 10 × 4.096 resultados alternados no ensaio 134623.UBh4UchA. Três testes em 134711.fx9NzWQJ incluíram EOF parcial, negação e independência da próxima resposta. Um participante que abandone o canal sem shutdown pode ocupar sua espera até o prazo original de 2 s. Nenhuma repetição automática de escrita.
- Coleta via evidence-run com restauração da umask original no subprocesso. Preservar o controle 8366388 e reverter cada mudança isoladamente em uma sessão nova. Não somar ganhos isolados nem concluir a campanha a partir da soma dos testes.

## Counter instalado e cache do framework

Reabrir o mesmo pacote com `target/release/aether test m06 --only v6-public`. Para extrair os tempos antes da rotação do lote, usar `python3 tests/differential/graphics_profile.py --public target/differential/suites/m06/<lote>`. O controle exige recibo Metal, conferência do produtor e encerramento supervisionado. A coluna de apresentação parte de session.prepare, excluindo o custo anterior da CLI. Os intervalos estão em ms e se sobrepõem. As sessões ocorreram em ordem temporal com carga variável e diagnóstico habilitado.

| Lote | Cache de sistema | Varredura | StartPackageManagerService | Até Metal |
|---|---:|---:|---:|---:|
| [fdcfac0884](public-before-cache.jsonl) | 11/18 | 650 | 1847 | 15870 |
| [e2a5e9170d](public-before-cache.jsonl) | 11/18 | 650 | 1900 | 14994 |
| [45d3787281](public-directory-cache.jsonl) | 15/18 | 463 | 1763 | 17750 |
| [23e3e8277e](public-apfs.jsonl) | 16/18 | 238 | 1595 | 21285 |
| [0059f6924e](public-renderer.jsonl) | 16/18 | 296 | 1516 | 25222 |

A projeção privada de framework-res.apk usa um clone APFS sem nome e somente leitura, verificado pelo worker sobre o descritor publicado. A elegibilidade exige o produto headless e o hash fixo da entrada do parser. Sem essa prova, manter o snapshot novo. O caso 23e3e8277e ainda coletou certificados. No seguinte, 2de69467cc, o Android reconheceu a data persistida e dispensou essa coleta. O supervisor exigiu incorretamente a mensagem de alteração. Apesar de oito recibos, a sessão falhou e exigiu limpeza forçada. O controle eec2a41f7a falhou antes do APK ao comparar o SHA-256 simples com a medida fs-verity.

A correção prevê a coleta antes da inicialização a partir do registro android de packages.xml. Exige cópias seladas consistentes, inode e medida fs-verity, caminho e mtime em milissegundos. Conservar a igualdade exata do conjunto observado e as verificações do PackageManager e do armazenamento protegido. Dez testes de cache, incluindo oito vetores Android de fs-verity, dez de identidade e quatro do perfil passaram. Na repetição 0059f6924e passaram a CLI e o Counter instalado. Os 17 processos foram recolhidos sem força. M00 passou em 1bcfd64ddc.

No lote 23e3e8277e, o intervalo entre o início do apresentador e o recebimento do primeiro quadro foi de 7859 ms. Um intervalo de 3266 ms entre registros JavaBinder da thread principal não permite inferir tempo de bloqueio. No lote 0059f6924e o pipeline Metal levou 88 ms, em paralelo com a produção do APK após autorização gráfica. A janela permaneceu condicionada à chegada do quadro. Dos 1148 ms entre recebimento e primeira apresentação, 699 ms foram gastos na preparação da janela. Houve sete apresentações e seis descartes. StartServices passou de 5647 para 10299 ms, antes da criação do apresentador. O custo total piorou nas amostras. Falta repetir com carga controlada antes de atribuir causalidade ou aceitar a mudança como ganho.

No M05, a repetição c036944d68 do reset e reativação passou 5/5. No M06, 45d3787281 passou 9/11, incluindo Layout individual, pixels e métricas. Continuam pendentes v6-distinct e v6-loss-distinct após interrupções de foco. Repetir com foco exclusivo antes do M06 completo.

Na revisão 2443541, o lote 58006c0762 de `target/release/aether test local host custody` passou 35/35. Inclui os dois controles locais adicionais de perfil e cache, restauração do IVold, worker confinado, recuperação e reabertura do Keystore e execução do mesmo APK em duas sessões. A regressão M00 f882ac08a0 passou em seguida. Logs integrais locais 140819.mHyUgjRC e 141305.zO3THY9x. A rotação preservou dez lotes concluídos. O resultado do M06 da revisão de controle permanece separado.

## Dependências da abertura gráfica

Counter instalado, mesmo Mac, volume persistente, CLI com diagnóstico. Cada linha incorpora a alteração anterior. Valores em ms a partir de session.prepare. As colunas são instantes, não parcelas somáveis.

| Mudança | Pedido direto | Autorização | Processo do APK | Primeira apresentação | Apresentações / descartes |
|---|---:|---:|---:|---:|---:|
| [Consulta antes do WMS](public-preflight.jsonl) | 11020 | 11993 | 12045 | 17015 | 8 / 1 |
| [Pedido após callback de armazenamento](public-storage-dispatch.jsonl) | 9734 | 10981 | 11030 | 14120 | 7 / 1 |
| [InputFlinger por envio de foco](public-focus.jsonl) | 9486 | 10595 | 10652 | 13927 | 9 / 1 |

Cada sessão recolheu 17/17 processos, sem força. Em c04d30c352, 9,49 s antecederam o pedido direto. Entre o início do processo do APK e a apresentação decorreram 3,27 s, dos quais 697 ms após o recebimento do primeiro buffer. O cliente permaneceu esperando o usuário durante 2,84 s em paralelo com parte da inicialização. O log do [compositor](focus-c04d30c352.log) registra um pedido confirmado e uma submissão. O ACK da cena oculta não declara conteúdo visível. CPU somada dos dez processos amostrados em toda a sessão de diagnóstico foi de 14,20 s. Houve 42 wakeups ociosos amostrados. O maior processo amostrado ocupou 127,02 MiB. Nenhum desses valores cobre todos os processos ou mede exclusivamente a abertura.

Os pontos anteriores da série com carga variável incluíram 14,99–15,87 s e 21,28–25,22 s. O controle M06 f5779874ca registrou 13,28 s. Não há evidência de aceleração sustentada frente a esse controle. Uma única observação por mudança não permite atribuir o ganho a ela. Antes de comparar percentis, intercalar versões com mesma carga, medindo também a execução sem coleta, retenção e recursos após saída. O lote completo fica para a consolidação. Não misturar o tempo do cliente anterior com o de agora, pois o intervalo inclui preparação concorrente. O momento de observação de StartServices passou a ser posterior à resposta e não corresponde mais ao fim da inicialização.

## Sessão por etapa e por processo · 23/12/2026

[session_cost.py](session_cost.py) lê `proc_pid_rusage` de cada processo da sessão a cada 0,2 s. Fossify Calculator (sem armazenamento) e Fossify Gallery (com fotos), três aberturas cada: a primeira depois da instalação e duas reaberturas. macOS 27.0 ARM64, build de auditoria. Registros `run-20261223-072652.zDc98j9t` e `run-20261223-072206.st21IcyC`. Todas com saída 0 e sem processo restante.

**O que persiste.** A instalação deixa o APK, o volume e o cache de compilação do ART. Na reabertura nenhum processo sobrevive da anterior. O cache de disco do macOS não foi esvaziado, então "primeira" quer dizer app recém-instalado, e não disco frio.

| Mediana das três | Calculator | Gallery |
| --- | ---: | ---: |
| Instalação | 0,79 s | 1,92 s |
| CLI até o primeiro quadro | 2,5 s | 4,6 s |
| CPU na abertura, soma dos processos | 2,12 s | 4,62 s |
| — só o app | 1,45 s | 1,82 s |
| — verificação da assinatura (`java`) | não roda | 1,53 s |
| Leitura de disco na abertura | 528 MiB | 744 MiB |
| CPU em três cliques e duas rolagens | 85 ms | 50 ms |
| CPU em 63 s de repouso | 8,4 ms | 52 ms |
| Despertares em repouso, por segundo | 1,1 | 6,7 |
| Memória física em repouso, soma | 250 MiB | 287 MiB |
| — app / janela / GPU | 98 / 66 / 54 | 96 / 70 / 58 |
| Encerramento | abaixo de 0,3 s | 0,2 s |

- **Pico somado.** 456 MiB no Calculator e 743 MiB no Gallery durante a abertura. Soma os picos de cada processo, que não acontecem no mesmo instante.
- **Repouso.** Calculator gasta 0,013% de um núcleo. No Gallery, 0,07 a 0,19%.
- **Achado.** Um app fora do catálogo refaz a assinatura com o `apksigner` em Java em cada abertura. São 1,2 a 1,5 s de CPU e 160 MiB. O catálogo já fixa o hash da Calculator e pula essa etapa. A verificação em Rust fica na [AET-196](../../196-assinatura-em-rust.md).
- **Limites.** Processo que termina entre duas leituras perde até 0,2 s. O contador não separa páginas compartilhadas. Bateria não medida.

### Chamadas ao sistema, quadros e toque

[Latency Probe](../../../tests/fixtures/latency-probe) com o mesmo APK no Aether e no Android 15 de referência, três sessões em cada, 1000 chamadas por operação. As faixas são a menor e a maior das três medianas. O emulador roda no mesmo Mac, por software na GPU, e serve de escala, não de placar.

| Medida | Aether, p50 | Aether, p95 | Android, p50 | Android, p95 |
| --- | ---: | ---: | ---: | ---: |
| `getMemoryInfo` | 134 a 158 µs | 191 a 260 µs | 30 a 219 µs | 332 a 375 µs |
| `canScheduleExactAlarms` | 104 a 141 µs | 155 a 259 µs | 9 a 87 µs | 92 a 125 µs |
| `isKeyguardLocked` | 141 a 171 µs | 187 a 289 µs | 7 a 84 µs | 19 a 129 µs |
| `hasPrimaryClip` | 111 a 146 µs | 159 a 254 µs | 101 a 171 µs | 142 a 891 µs |
| Desenho de 24 linhas de texto | 200 a 207 µs | 225 a 227 µs | 72 a 95 µs | 143 a 847 µs |
| Toque até o app, sem o primeiro | 0,4 a 1,3 ms | | 0,9 a 4,0 ms | |
| Clique pronto até o desenho | 1,4 a 18,7 ms | | 0,9 a 17,6 ms | |

- **Quadros.** Nas três sessões os 300 quadros da animação tiveram 16,67 ms entre vsyncs, sem salto. O Android de referência saltou quadros no p95. É o relógio do Choreographer. O tempo na tela está na [AET-137](../../137-gestos.md) e na [AET-142](../../142-janelas.md).
- **Primeiro toque.** 13 a 15 ms até o app e mais 14 a 15 ms até o clique, contra 8 a 36 ms e 1 a 2 ms no Android.
- **Memória nos dois sistemas.** O Aether publica `phys_footprint` do macOS. O Android publica PSS, que divide as páginas compartilhadas. Os dois números não se comparam.
