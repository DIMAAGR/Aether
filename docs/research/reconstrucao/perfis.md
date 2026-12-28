# Perfis históricos de execução e evidências textuais

Fase 1, árvore 725c09e3. Valores históricos das fontes em tasks/evidencias. Recálculos sobre registros existentes, sem execução do produto ou renovação de aceite.

## Do relógio à recuperação da memória

019-clock-cpu identifica EFAULT e avanço do relógio de processo em duas rotas diferentes. O sinal ocorreu entre chamadas. Em 023-apex-0004, 17.163 de 20.729 syscalls de references são clock_gettime (82,8%). O denominador é número de chamadas instrumentadas. A espécie do relógio e o custo exclusivo continuam indeterminados.

A sequência 023 separa o ELF isolado com resultado 42 da abertura da APEX b86ebeae, bloqueada em stat, depois do retorno e exceção DEX com threads e finalmente do aborto no bitmap. Com origem relativa à arena, o índice esperado no limite de SweepWalk cai de 2.018.560 para 3.328 dentro de 16.384 palavras. A prova dos consumidores exercita o bitmap real, com SweepWalk reconstruído só no limite. A APEX d07ebc31 grava referências e recupera 64 MiB no perfil SemiSpace. Não demonstra uso das cartas por outros coletores.

Reagrupei as 90 linhas de `023-apex-0004-amostras.jsonl` por caso e ambiente. Dez por célula, status zero em todas. Medianas da pausa total em ms.

| Caso | Aether | Android SS | Android CMC | Razão Aether/SS |
|---|---:|---:|---:|---:|
| references | 0,6295 | 0,368 | 0,023 | 1,71 |
| barriers | 2,612 | 1,4255 | 0,102 | 1,83 |
| memory | 2,065 | 1,049 | 0,1305 | 1,97 |

A faixa textual de 1,7 a 1,9 cobre os dois primeiros casos. A comparação de pausas requer o mesmo coletor. A mediana de parede de memory, 0,72 s no host, inclui espera programada de 400 ms, além de bootstrap e trace. Os scripts recuperados do primeiro export divergiam da receita local e a reconciliação dos checkpoints conferiu metadados, com árvore ART separada. Preservar a identidade de cada geração.

Em 024-android-art-memory o RSS cai de 102.064 para 36.928 KiB após GC, 656 KiB acima do início, enquanto PSS termina 206 KiB abaixo. O pico de 1.294.744 bytes de footprint do probe nativo debug é outro processo e população. Os dois layouts ad hoc deram errno 12 no mapeamento fixo pretendido. A prova provisionada seguia ausente nesse registro.

## Publicação e execução nativa

037 mostra que o mesmo status 5 do supervisor abrange SIGTRAP da fixture e SIGKILL por assinatura, com leitura externa recusada separadamente. Nos 167 cabeçalhos detalhados de 092 contei 44 saídas zero, 87 com 10, 22 com −9 e 14 com −10. Incluem cinco medições bench e controles negativos. Em 093, 11 rodadas intercaladas dão medianas de 125,34 e 130,29 ms de worker nas duas variantes ad hoc, com intervalos sobrepostos. A investigação de contenção não entra no EXIT funcional. Preservar perfil de assinatura, W^X e isolamento como critérios independentes.

094 relata 5 falhas em 30 execuções antes do isolamento e duas séries de 100 sem falha após separar processos. A reutilização do intervalo entre liberação e consulta é um risco do observador. Brutos declarados fora da versão. As evidências de 111 e 112 registram variações de inlining e acesso TLS após callback por binário ligado. O diff de temporização exclui 32 aquecimentos e soma 1.024 passagens. Não há distribuição por passagem no diff.

## Do despacho ao recibo

135 associa 169 e 11 ao PackageManager e 114 e 140 ao ActivityManager no framework fixado. Sete omissões de testemunho foram recusadas, incluindo retirada e revogação. No CSV de 141, framework 0/1/2 corresponde respectivamente a 4/2/4 saídas zero e 2/1/3 saídas 3. O campo isolado não separa sucesso e interrupção.

Recálculo dos 32 cliques de 137, oito por build em quatro sessões, medianas em ms sobre valores já arredondados.

| Build | UP até chegada | Submit até apresentação | DOWN até apresentação |
|---|---:|---:|---:|
| 45 | 155,5 | 32,1 | 187,05 |
| 46 | 155,7 | 32,2 | 188,10 |
| 47 | 59,2 | 32,6 | 91,90 |
| 49 | 54,5 | 7,1 | 61,65 |

Em cada linha DOWN→UP + UP→chegada + chegada→submit + submit→apresentação reproduz o total com até 0,1 ms de arredondamento. Relay já cai dentro do segundo intervalo. A queda entre 46 e 47 concentra-se até a chegada e a seguinte inclui submit até apresentação. As sessões não estabelecem causalidade isolada.

Em 146 os 16 intervalos de CPU somam 9.598,810 ms e managed responde por 7.007,010 ms (73,0%). O primeiro recibo veio 1.983,754 ms após a conexão. Em 147 só dez processos dos 16 têm pares. Um lote falhou no temporário, nos outros dois a instalação e preparação responderam por 45.746,698 de 59.078,915 ms e 123.342,705 de 142.374,605 ms. A sequência M05 guarded repetida nos quatro arquivos é referência reapresentada, sem quatro observações novas.

## Perfis de tarefas e perda na mudança de thread

Em `151/faults-b45-counter.txt`, as 132 observações de 0 a 13.636 ms trazem deltas de 45.446 faults, 4.342 pageins, 643 COW, 10.355 ms de CPU, 251.436 chamadas Unix e 1.111.038 Mach. Os acumuladores são monotônicos. RSS varia de 7 a 109 MiB entre extremos temporais, com 40 quedas e máximo observado de 217 MiB. O pico real entre coletas e a parcela de cada operação no custo continuam abertos.

**P0 de integridade da evidência.** Em `134/guest_profile.py:155–188`, a troca de `Thread_` entrega os acumulados de tempo próprio antes de esvaziar a pilha. A última cadeia de cada thread anterior fica de fora. No grafo de `152/b48/i3/app-sample.txt.gz`, a soma das dez raízes é 54.170. Recalculando cada nó como contagem inclusiva menos a dos filhos diretos, sem perder o último caminho, a soma permanece 54.170, sem valores negativos nem linhas de grafo sem correspondência. Na mudança de thread ficam pendentes 18.550 observações de `__psynch_cvwait`, 5.417 de `__sigwait`, 5.417 de `read` e três sem símbolo. Subtrair as 29.387 pendentes reproduz exatamente as 24.783 de `app.txt`. Com o mesmo filtro e três desconhecidas fora de espera, a fração ocupada seria 1.320/54.170 (2,44%) frente a 1.317/24.783 (5,31%). Conservar totais por thread é controle necessário antes de inferir ganhos. Nenhuma extrapolação da magnitude para outros lotes.

Em `134/guest_profile.py:232–265`, o filtro de espera inclui kevent, cvwait, semwait_signal, sigwait, poll, read, mach_msg2_trap e recvfrom com as grafias do instrumento. A base dos percentuais inclui as amostras restantes, até para a linha de espera. Isso explica 24.590,2% em `system_server.txt`. As 219 de `__psynch_mutexwait` entram como ocupadas nesse perfil. A tabela recalcula as frações publicadas antes de qualquer correção. Contagens de pilha por thread não medem CPU consumida.

| Arquivo ou variante | Total publicado | Ocupadas | Fração | Maior biblioteca entre ocupadas | Soma dos símbolos mostrados |
|---|---:|---:|---:|---|---:|
| 150 mem43 | 146654 | 6234 | 4,25% | libart 2518 | 6221 |
| 150 mem44 | 142604 | 5790 | 4,06% | libart 2721 | 5771 |
| 152 app | 24783 | 1317 | 5,31% | libc 706 | 1187 |
| 152 system_server | 138018 | 559 | 0,41% | libsystem_kernel 361 | 486 |
| 156 B50 | 198727 | 6347 | 3,19% | libart 3043 | 4388 |
| 156 B52 | 187278 | 5736 | 3,06% | libart 2919 | 3952 |

Em 156 as bibliotecas listadas com espera ficam 31 e 24 abaixo dos totais. As categorias somam 6.303 e 5.696. A participação de libart sobe de 47,9% a 50,9% enquanto o contador cai. A interseção de 274 nomes distintos em `servers-audio-policy-dup-runtime.txt` exige ainda vincular DSO, visibilidade e consumidor para provar qual implementação atende cada chamada.

Em 152, `main_thread.txt` soma 1.160 + 83 + 73 + 1 = 1.317 para 60 cliques em oito segundos. O rótulo agregado `__libc_init` com 701 ocorrências é insuficiente para atribuir o custo. A análise da pilha localiza 683 no ramo de cópia via nativeLockCanvas. Faltam bytes por frame e correlação temporal individual com os recibos. Preservar os identificadores do processo e da coleta ao ligar o lote declarado ao grafo.

Em `154/auditoria/rotas.txt` há 100 objetivos numerados ligados ao relatório por posição. Exemplos incluem preservar 15 na calculadora, distinguir contagem de suspensão e recusar câmera por origem. A descrição do caminho não comprova execução. Uma mudança de ordem do corpus exige conferir o vínculo entre aplicação, objetivo e recibo.

## Permissões, efeitos e limites da automação

Em `182/cli.txt`, Gallery recebe imagens e vídeo. As recusas abrangem conjunto misto com INTERNET, pacote ausente, caminho impróprio, registro danificado preservado, APK alterado e CAMERA sem solicitação. Após reset apenas de imagens, vídeo continua autorizado. Em `link.txt` os quatro cenários passam no critério local. Sem decisão, com negação ou registro danificado, há zero aplicações e zero de três concessões. Só o registro danificado recebe o diagnóstico específico. Com autorização há quatro aplicações, mas três chamadas ao provedor media do usuário 0 ficam sem resposta (código 30, exceção −7). Separar persistência, consulta, aplicação e efeito sobre dados.

Em `clock-allow.txt` a sessão termina com código zero, uma concessão e hashes distintos nos frames 60 e 75 do cronômetro. A mediana de 1.108,2 ms inclui interação com diálogo em apenas quatro entradas. Em `flows.txt` as sete sessões terminam com zero. Há concessão com retomada sem novo pedido, recusas com zero concedido e duas revogações com frame em trânsito. A resolução das telas de alarme exato e notificações convive com recusa explícita da automação. Em `clock-you-alarme-permitido` o frame 1 mantém o digest após o toque e a latência está ausente. Para alegar agendamento ainda faltam confirmação da operação e observação da entrega.

A [orientação do Android sobre pedidos em execução](https://developer.android.com/training/permissions/requesting) distingue checagem, pedido e tratamento da recusa. Em [Activity.java no Android 15 r1](https://android.googlesource.com/platform/frameworks/base/+/refs/tags/android-15.0.0_r1/core/java/android/app/Activity.java#5635), a entrada de dois parâmetros repassa o identificador do dispositivo. Essas referências ajudam a delimitar o que os registros podem sustentar. Não houve execução diferencial aqui.
