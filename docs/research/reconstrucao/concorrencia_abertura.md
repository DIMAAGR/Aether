# AET-241 · Concorrência na abertura

29/12/2026, fase 3 sobre cb439cd7, build local 0.23.71+229 com mudanças das demais frentes. macOS arm64, oito CPUs lógicas. Notas instaladas org.fossify.notes, QuickCore, pressão inicial Warning, lowpowermode 0. Recibos em ~/.local/share/aether-context-tools/logs/run-20261229-*. A amostra é diagnóstica. Faltam repetições alternadas, carga controlada, comparação de builds e medição do custo residual das flags.

## O que foi observado

30/12 · Segunda versão do observador. O recibo ZTX50Rr1, sessão f7c7beb32c32122df86bcd1653e6be4b, saiu 0 com 16 fluxos sem os mesmos marcadores fatais. Abertura de 2.517,728 ms e encerramento de 291,065 ms. Pressão Warning. A observação é do executável anterior à mudança de STOP e PEEK. Oito processos e 64 threads no máximo das 104 varreduras completas na janela. Nove PIDs e 73 pares PID e posição. Duas leituras incompletas até a saída. O máximo geral do bench foi de 65 threads.

PROC_PID_RUSAGE por processo via proc_pid_rusage e RUSAGE_INFO_V2. O observador converte tempo de usuário e sistema com mach_timebase_info. Para cada PID com o mesmo início nas duas varreduras, subtrair contadores cumulativos. Rejeitar queda, ausência ou troca de geração. Dividir a soma pelo tempo do começo da primeira varredura ao fim da segunda. Os intervalos se sobrepõem nas bordas. Não somar suas durações. Perde-se trabalho antes da primeira observação de um processo e depois da última. Os ticks por núcleo continuam sendo do host.

Em 55 de 103 intervalos houve mais CPU contabilizada que tempo de parede, 51 acima de 1,1×. Máximo de 1,949× de 2.183,565 a 2.208,813 ms. O worker usou 36,807 ms e ANGLE 12,158 ms dentro desses 25,247 ms. Na janela completa foram observados 1.492,21 ms de CPU no worker, 510,22 ms na janela e 278,97 ms no CLI. A soma da árvore equivaleu a 0,963 núcleo médio. A simultaneidade medida é intermitente. Falta observar qual thread executou em qual núcleo.

| Fase | Intervalos inteiros | Acima de 1× |
|---|---:|---:|
| Preparação | 11 | 0 |
| Serviços | 15 | 0 |
| Spawn concluído até attach | 42 | 26 |
| Bind até bound | 13 | 13 |
| Schedule até recebimento | 12 | 10 |
| Recebimento até Metal | 5 | 3 |

Cinco intervalos cruzam fronteiras. Sem amostra inteira nas três fases mais breves. A próxima medição deve discriminar espera por registro de serviço, pressão do host e preparação de APEX. A ausência de sobreposição observada não prova que as operações possam ser reordenadas.

R241-CON6 e CON7. Vermelhos NUPFA2At e xzIIFN4e, verde 5zSjTAwd para o coletor. Corrigido escape no teste RZV6ITLL antes do vermelho válido jLnzMrkp. Compilação XFFDWpKn, conversão KBXXXCvz, 12 controles verdes kzzwqJEy na projeção. Relatório U83VVFQg em target/profile/aet241_concurrency/notes_cpu.html. A página abre na timeline. A medição não requer nova opção de runtime ou Settings.

| Intervalo em ms | --bench -l · B5u8obWA | Mesmo comando sob observe · T7KNDb8C |
|---|---:|---:|
| início até serviços | 295,314 | 296,567 |
| serviços até início do spawn | 442,088 | 574,756 |
| spawn | 0,905 | 1,600 |
| fim do spawn até attach | 1.066,867 | 1.159,797 |
| attach até bind | 0,277 | 1,512 |
| bind até bound | 357,498 | 465,657 |
| bound até schedule | 0,085 | 0,095 |
| schedule até recebimento | 315,763 | 364,949 |
| recebimento até apresentação | 133,816 | 168,402 |
| T0→T8 | 2.612,614 | 3.033,334 |
| encerramento depois do repouso | 190,999 | 306,944 |

As duas saídas foram 0. Em cada diretório, 16 fluxos stdout/stderr sem os marcadores pesquisados de abort, erro fatal JNI, panic, EOF inesperado ou morte inesperada. O intervalo após spawn até attach representa 40,8% da primeira abertura. O desvio total de 420,720 ms entre aberturas não mede o custo causal do coletor. Por exemplo, session.apex já variou de 208,02 para 360,15 ms, com CPU da thread de 113,42 para 123,32 ms. Não somar etapas internas com fases que já as incluem. Sem prova de que operações eliminadas em instalação estejam no percurso de uma abertura instalada.

A sessão 3154157f1c733dd2f892414f381732dd tem 124 varreduras iniciadas na janela semiaberta de uptime de 428787498906833 a 428790532240833 ns. Nove PIDs distintos, máximo de oito na mesma varredura, 70 pares PID e posição de thread ao longo da janela, máximo observado de 63 threads e três no estado executável. O processo principal chegou a 25 threads, o worker a 18 e a janela a dez. A leitura da árvore é sequencial e pode perder threads curtas ou reutilizar posições. Uma leitura incompleta no conjunto até a saída, sem localização temporal. O máximo de 64 do --bench inclui o repouso. Oito núcleos do **host inteiro** com 58, 46, 40, 31, 52, 51, 44 e 45% de ticks ocupados, respectivamente. Não atribuir esses valores ao aplicativo.

## Dependências verificadas e lacunas

### O custo da projeção APEX

Em e554, 3154 e f7c7, reuse-apex.json mediu exatamente 72 objetos, 2.762 chamadas e 172.842.755 bytes. A conferência de comprimentos do inventário e do laço de 65.536 bytes em shared/algorithms/digest.rs reproduziu as três contagens incluindo leituras de EOF. Há quatro containers (77.626.397 bytes), 56 arquivos extraídos (95.203.510), oito verificações de record.json (5.478) e quatro de identidades e classpaths (7.370). Os 10.515 bytes dos quatro entries.tsv passam por sha256_hex fora do contador de streams. Não confundir o contador com o total de I/O físico.

role_apex.rs 251–346 verifica as identidades, abre os módulos em ordem, confere registro, container e inventário, clona, valida os arquivos projetados e rejeita entradas adicionais. Depois confere os registros novamente e repete a verificação externa. Os dois grupos de dados grandes têm representações diferentes. Não eliminar a validação da cópia nem as revalidações finais. As verificações repetidas somam 12.848 bytes, 0,0074% do volume contado. Remover chamadas baratas não atacaria o maior volume.

30/12, experiência local apex_probe na pasta codex-aet241.3Ig35Vbd. Cópias privadas temporárias dos 60 arquivos grandes, validadas pelos digests fixados, e o leitor Rust real com sha2 0.11.0. 7cyABZiy vermelho, 5scKouEX verde para sobreposição com barreira e precedência de erro, xwToWLtu compilação release offline, 6Xrf86h4 execução. Digest inválido em cada metade recusado nos dois modos. Duas rodadas de aquecimento e 12 pares alternados. Mediana sequencial 75,435 ms, com um auxiliar por lote de quatro módulos 42,754 ms. Todos os 12 pares favoreceram a divisão 2+2, mediana das diferenças 32,769 ms.

Isto mede a passagem sobre cópias quentes em laboratório. Não mede clone, enumeração, revogação simultânea, custo de projeção real ou ganho de startup. Antes de transferir ao runtime, provar o efeito de ler módulos ainda não admitidos após falha anterior, ordem de publicação, cancelamento, custo adicional de pilha, descritores e pressão. O contador ACTIVE de reuse.rs é local à thread. Um auxiliar sem propagação sumiria do relatório. Não foi criada thread no runtime.

```mermaid
flowchart LR
  A[Seleção e identidade] --> B[Plano QuickCore]
  B --> C[Reserva e projeção do sistema]
  C --> D[Broker e servicemanager]
  D -->|prontidão e filho vivo| E[DirectLaunch.open]
  E --> F[installd]
  E --> G[vold]
  F -->|recibo e EOF| H[Revalidar volume e APK]
  H --> I[Projeção do app e revalidação]
  I --> J[Retirar installd]
  J --> K[Registro do allocator]
  K --> L[Spawn do worker]
  L --> M[Attach e bind]
  M --> N[Bound e schedule]
  N --> O[Recebimento do frame]
  O --> P[Metal presentedTime]
  E -.-> Q[Áudio silencioso]
  K -.-> R[Provedor ANGLE sob demanda]
```

O grafo é parcial. Linhas pontilhadas indicam atividades com duração independente. A relação com vold ainda requer rastrear o consumidor do sinal. A sequência de marcos vem de startup/mod.rs 119–145. Só tempos ordenados não provam uma aresta. A cadeia causal completa até o frame e a folga de cada ramo continuam em investigação.

- binder_domain/direct/mod.rs 87–184, 187–249. stage executa snapshot, apex e boot_files em série. Verificar conjuntos de leitura e escrita antes de experimentar sobreposição. O supervisor exige recv_timeout e try_wait antes de abrir. A espera pelo manager consumiu 73,94 ms e 0,01 ms de CPU da thread observada. A leitura do marcador G e EOF do allocator consumiu 6,91 ms e 0,01 ms. Saída precoce, marcador extra e timeout continuam erros. O áudio e o provedor têm escopo com join e retirada de canais. Não antecipar o provedor sem demanda.
- processes/direct.rs 165–186, visual_request/code.rs 318–354 e processes/initial.rs 178. A testemunha de installd é uma barreira de autorização. Revalidar após espera e preparação, retirar autoridade antes de iniciar o convidado. Não confundir verificações consecutivas com redundância. Investigar se trabalho puramente local sem autoridade pode preencher a espera do manager. A etapa de recibo custou apenas 0,48 ms nesta observação.
- quickcore/binding.rs 120–150. Construir permissões depende de permission_source, registros e regras. Investigar leitura de propriedades independentes mantendo precedência de falhas e geração. Provar benefício contra o sequencial antes de admitir paralelismo limitado ou reutilizar workers. Incluir custo de pilha, cancelamento, pressão de memória e repetibilidade.
- Em cada frente registrar chamadores, operação, frequência real, limites da janela, espera e posse de mutex, filas, IPC, I/O, alocação, tempo inclusivo e exclusivo, perdas, erro, revisão e comparação. Manter indisponível o motivo de espera sem sinal do dono. Não deduzir contenção pela diferença entre duração e CPU. Ainda faltam vínculos emissão→recepção e aquisições, inclusive no ART. A visualização do Studio identifica a inferência temporal e o JSON preserva critical com critical_basis. CSV legado permanece inalterado.

## Instrumentação e reprodução

30/12 · O construtor HTML aceita diretamente o JSON v2 de --trace do Core. O vínculo vem de parent e span, inclusive após handoff. Preserva tempos inclusivos e exclusivos, contagens de eventos retidos e métricas opcionais. A estimativa temporal vem de critical_ns. O relatório não transforma a transferência em prova de espera. Filtragem, descarte, expiração, fragmentação ou pai ausente sinalizam captura parcial. Timestamps inteiros têm a origem subtraída antes do JavaScript. O relatório não exporta a identidade de sessão. Não combinar com uma captura externa de outra execução.

R241-TRC1 a TRC4. Vermelhos SToN0PZh e N3InpRIc, verdes Q8fuHTH6, oPcORhKa, FkxL5kC1 e x7xoPMvV (17 controles na projeção). Exportador real, relógio manual e duas threads. Cargo check keystore,telemetry na projeção RSikq8xP com 22 avisos antes da correção de cache. measure_report.py, BIf4V5Bx, 2.048 eventos sintéticos, três pares de aquecimento, vinte medidos. Mediana e p95 em ms de leitura JSON em memória 2,291 e 2,401. Com validação e projeção 12,860 e 13,536. Custo offline, sem renderização. Instruções em [tools/profile](../../../tools/profile/README.md#aether-traces).

O relatório offline de tools/profile é uma primeira visualização. Não altera o binário do runtime. O SDK local oferece proc_listchildpids, PROC_PIDLISTTHREADS, PROC_PIDTHREADINFO e host_processor_info. O observador externo amostra apenas a árvore criada e os ticks globais, não publica nomes nem endereços. Intervalo mínimo pedido de 20 ms, até 1.500 leituras, 64 processos e 256 posições por PID. Zero na posição é ausência. O relógio de stages.jsonl é diferente do uptime de apresentação. Não sobrepor os dois sem calibração.

O xcrun não encontrou xctrace no CommandLineTools. sample pode revelar pilhas por amostragem. spindump, powermetrics, ktrace e DTrace estão instalados, sem prova de acesso ou cobertura nesta configuração. Não houve elevação. [Instrumentos de escalonamento da Apple](https://developer.apple.com/documentation/Xcode/Analyzing-the-performance-of-your-Metal-app) são uma referência para decisões do escalonador. Permanecem indisponíveis a execução por núcleo atribuída ao Aether e a causalidade de cada bloqueio.

Na raiz, compilar com cc -Wall -Werror -O2 tools/profile/observe.c -o target/profile/aet241_concurrency/observe. Sob target/release usar o coletor de evidência com a máscara restaurada e executar:

```sh
../profile/aet241_concurrency/observe ../profile/aet241_concurrency/fresh.jsonl ./aether run org.fossify.notes --regime quickcore --bench -l
```

Na raiz, fornecer o stdout original e preview.stdout da mesma sessão. Usar um destino novo para o JSON. O leitor verifica os PIDs do CLI e do worker. O HTML é local, contém dados do benchmark e exige o mesmo cuidado que o recibo.

```sh
python3 -B tools/profile/concurrency.py SAMPLES STDOUT PREVIEW BUNDLE
python3 -B tools/profile/build_report.py BUNDLE --out REPORT.html
```

R241-CON1 a CON5. Vermelhos m327TtyJ, zYwq0Yk0 e P3XHOo9b. Verdes OXFMfSNE, E1OUEt1r e OkrrBH9q com dez seletores incluindo controles vizinhos. Compilação PjNgyNLF, conversão AYCh7l9R, relatório 7SkkJt7M. O teste Node executa o desenho real com dados sintéticos. Faltam validação visual nativa e correlação com eventos hierárquicos do Core.

## Pacotes

A projeção isolada 241-projection.YdgqN99W reprovou IDT1 em mIdqOdYf. A regra antiga também existia no verificador de assinaturas, fora da fila de 16. Incorporada a remoção da cópia e a reexportação em signature/mod.rs. Os 21 controles passaram em uDsLKquh e os dez primeiros de timeline em zr7ynIJF. Cargo check --locked --offline --features keystore -j 2 passou com 12 avisos em JoWaK8th. Não confundir a compilação do runtime com a do Studio.

### Encaminhamento 2 · STOP e PEEK

Em activity/authority/services/dispatch.rs, service_call chamava service_info e descartava o ServiceInfo em ambos os casos. O GitNexus encontrou service_call. A fonte mostrou ainda services/registry.rs, jobs/protocol.rs e neighbors/links.rs. Estes preservam o contrato de service_info. A resolução comum verifica pacote e componente antes de own_service. service_class move o nome do resultado em STOP e PEEK. A busca e a composição ainda existem. Em package/app_service.rs, conferir apenas a declaração perderia recusas de inventário, atributos, processo e flags. Não se aprovou esse atalho. Investigar a projeção validada e a clonagem de ApplicationInfo junto ao responsável pelo arquivo local.

R249-SCL1 vermelho FYpUPrGU com duas cópias. Em 1rrDMAO3 a nova prova passou e cinco vizinhas não compilaram por dependência local de intent/codec.rs em binder/refusal.rs. Projeção BI6mrBVM verde. Incluído o módulo real no piloto. Seis verdes em yK29eF3N e wk5Yg5vv. Sem mudança de contrato Android.

Microbenchmark tvkzE4LS, script local measure_service.py na pasta de reversão, rustc -O, 200 mil operações por variante, ordem alternada, três pares de aquecimento e vinte medidos. A variante de referência extrai o nome por service_info e descarta o resto. A nova alterna STOP e PEEK com o mesmo resolvedor sintético. Mediana e p95 de 36,81 e 39,88 ns contra 19,92 e 20,19 ns. Apenas transferência do nome. Não mede Binder real, criação de ServiceInfo nem frequência no lançamento.

[Identidade](tdd_identity_text.md), [installd](tdd_installd_paths.md) e [inventário](tdd_container_digest.md). Dezesseis apontamentos em sete arquivos, dezessete corpos novos ou modificados após distinguir os dois parse. Cinco pilotos recuperados verdes em 9IS8MkUG. Não há recibo vermelho original confirmado para os cinco. Vizinhos 1udjqCio e m3hXNbBS detectaram dois seletores com ponto de contagem ambíguo em Writer e dois conjuntos congelados desatualizados. Comparação com cb439cd7 por nome e corpo antes de renovar os hashes. Contador restrito a Writer::parcelable. Dezesseis seletores verdes em xigLuOIr. Não se declara compatibilidade diferencial, redução de latência ou segurança concorrente somente com estes controles.
