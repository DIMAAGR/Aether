# AET-241 · amostras de memória, objetos CF e consulta de mídia

Base 82643d44. [Plano e controles focais](tdd_host_queries.md). Os três adaptadores compartilham a fronteira com serviços do host. Diferem em propriedade, duração e autorização, portanto não se propõe uma camada genérica de cache.

## [memory_pressure.rs](../../../src/platforms/macos/memory_pressure.rs)

| Método e linha | Decisão |
|---|---|
| PressureLevel::current 47 | Manter amostra de sysctl::bytes com tamanho exato, ordem nativa e somente três códigos. A decisão de tratar erro como ausência, erro ou Normal pertence ao consumidor. |
| HostMemory::current 82 | Manter aquisição do direito Mach, status e liberação inclusive em falha, verificação do resultado de ambos e separação entre amostra, tamanho de página, total físico e swap. São leituras em momentos próximos, sem atomicidade entre fontes. |
| HostMemory::from_statistics 118 | Manter largura de REV1, limite superior, aritmética verificada e distinção entre páginas cumulativas e bytes. Páginas especulativas já pertencem ao total livre. |
| physical_memory 167, swap_usage 172 | Manter MB por deslocamento e conversão verificada. O total já passa por OnceLock em sysctl.rs 46–49. A leitura de swap requer o layout inteiro do host e nova consulta a cada amostra. |
| pressure_changed 186, release_writer 194 | Manter callback que só escreve um marcador e finalizador que recolhe o Box uma vez. A posse do escritor vai para dispatch. Fechar o escritor diretamente no Drop do monitor criaria disputa com callbacks em voo. |
| PressureMonitor::new 200, drain 228, as_fd 234, Drop 240 | Manter pipe não bloqueante, contexto antes de resume, leitura por empréstimo, cancelamento e release da fonte. Em falha de criação, os dois fds locais caem. A drenagem atual lê um byte por syscall até erro, inclusive WouldBlock. |

Grafo em src. android/lmkd/mod.rs 153,287–296,541–579 sob subsystems mantém a fonte, drena o sinal, aplica prazos, coleta HostMemory e seleciona a reação da política. O nível não está codificado no marcador. Uma rajada com N marcadores disponíveis custa N leituras bem sucedidas e outra tentativa em fd_events.rs 256. Agrupar exigiria controlar chegada simultânea, EOF e interrupções. Não há evidência de rajadas suficientes para alterar a fronteira nesta unidade. O custo de gravação do handler é uma tentativa por invocação. Erros de escrita são ignorados e uma falha não distingue congestionamento de interrupção.

Em android/lmkd/policy.rs 24, Budget::of_host extrai só total, embora HostMemory::current também consulte estado de VM e swap. A troca por consulta do total isolado mudaria a condição de falha do orçamento, exigindo decisão própria. Não propagar essa simplificação a activity/authority/processes.rs 117–120, core/app/activity/startup.rs 267–290, linux/procfs.rs 122 ou linux/runtime/mod.rs 30, que recebem amostras. app_worker.rs 571 já usa physical_memory. A conversão para pressão da apresentação é separada em subsystems/zephyr/runtime.rs 33–44.

## [core_foundation.rs](../../../src/platforms/macos/core_foundation.rs)

| Método e linha | Decisão |
|---|---|
| Owned::drop 44 | Uma referência não nula, uma chamada CFRelease. Nenhum compartilhamento entre operações. |
| Text::new 53, as_ptr 63 | Manter cópia dos bytes terminados via CF e empréstimo do ponteiro. A API recebe CStr e não cria referência Rust para memória de CF. |
| preference 70 | Manter identificação dinâmica da aplicação, sincronização e leitura tipada com liberação do valor copiado. O retorno de synchronize é descartado e não prova atualização bem sucedida. app_launcher.rs 171 transforma None em false para o bloqueio de avisos. Alterar esse tratamento exige decisão explícita da preferência. |
| List::of 90, as_ptr 108 | Manter array de um elemento na pilha e callbacks de retenção. tree_changes.rs 150–151 cria texto e lista do caminho para o observador. |
| Dictionary::from_owned 118, get 124 | Manter transferência por criação/cópia e chave temporária para leitura. Resultado de Get é emprestado e verificado por tipo. |
| integer 133, boolean 142, dictionary 147 | Manter conversão exata por i64 antes da faixa i32, tipo de booleano e retenção própria do dicionário aninhado para uso após o pai. |

Em power_source.rs 74–121 as várias chaves são distintas e algumas só são lidas se há bateria ou adaptador. Em user_display.rs 21–22 o estado de bloqueio usa um novo dicionário de sessão. idle_sleep.rs 28–29 prepara tipo e nome distintos por asserção. Não reter objetos ou resultados globais com tempos de vida maiores. Uma eventual otimização de chaves estáticas exigiria separar criação de strings de leitura de valores e provar custo e segurança de retenção entre threads.

## [table_query.rs](../../../src/platforms/macos/table_query.rs)

Único chamador de select localizado em subsystems/android/activity/authority/media.rs 577–609. items 553–566 filtra root, coleção, acesso e ID antes de converter cada linha. Selection::sql 472–488 compõe cláusulas. declared 493 aceita coluna declarada ou agregado conhecido, delegando a compilação ao SQLite. Nenhuma validação substitui o autorizador na conexão. cursor.rs 21–65 empacota uma janela com slots de 16 bytes e terminador de texto, separada do orçamento de resposta. As duas passagens em componentes distintos têm objetivos próprios.

| Método e linha | Decisão |
|---|---|
| authorize 127 | Manter tabela fixa, seleção e restrição de função, recusando ações alheias ao contrato. O callback não substitui a política de visibilidade de itens. Nenhuma nova função ou extensão. |
| spend 148 | Manter saturação, frequência e interrupção. O contador tem duração local à execução. Segundo a [referência de progresso](https://www.sqlite.org/c3ref/progress_handler.html), a preparação também pode disparar verificações. A quantidade de instruções entre callbacks é aproximada. |
| Connection::open 165, Drop 158, failure 179 | Manter isolamento por conexão local em memória, sem compartilhamento, e fechamento depois das instruções. Separar erro de infraestrutura de motivo de instrução. |
| Connection::prepare 185 | Manter texto terminado, recusa de NUL, status e rejeição de sufixo não vazio após trim ASCII. Uma instrução preparada ainda pode precisar de finalização no retorno de erro. |
| Statement::drop 208, bind 215, step 238 | Manter ordem de finalização, índices iniciados em um, cópia transitória de texto com comprimento explícito e classificação ROW/DONE/erro. |
| Statement::column 247 | Manter conversão de tipo e obtenção de texto antes de bytes, cópia durante a validade da linha e substituição de UTF-8 inválido. Ver [ciclo de vida das colunas](https://www.sqlite.org/c3ref/column_blob.html). Não descontar apenas o tamanho bruto, pois o texto convertido pode ser maior. |
| plain 269 | Manter identificadores internos restritos antes do preparo do esquema. |
| select 278 | HQ1 e HQ2. Manter esquema, inserções parametrizadas, uma transação, limites e nomes das colunas. Verificar a instalação do autorizador antes do SQL solicitado e computar saldo durante materialização. |

A construção de DDL aloca fragmentos por coluna e vetor de placeholders uma vez por consulta. A segunda passagem em cada linha pesa proporcionalmente a todas as células e é eliminável sem tocar na representação do esquema. O [autorizador SQLite](https://www.sqlite.org/c3ref/set_authorizer.html) age durante a preparação e precisa continuar ativo ao longo do processamento. A aprovação da criação do banco interno não é autorização para o SQL fornecido. Verificar o status do registro é uma defesa de contrato. Não se afirma que falhou no sistema instalado.

Limites residuais. O orçamento da resposta é contabilidade lógica de valores, não memória residente máxima. Não engloba o conjunto de entrada, a VM, metadados de coluna, alocações temporárias ou custo de consulta. A janela Binder pode ser menor que uma linha. O parecer não confere propriedades adicionais de isolamento ao SQLite do sistema.
