# AET-245 · Validade das coletas do laboratório

Plano anterior ao corte sobre d83f6cd5. Origem em [revisão das operações](revisao_perfil_operacao.md). O recorte corrige a validade dos dados consumidos por build_report e pelo caminho Lab de profile/report.rs. Não ativa coleta, opções ou serviços no runtime. CLI e Settings continuam com o mesmo controle de acesso. Sem execução de aplicativo ou benchmark. Os pilotos Python interceptam a criação de processos e injetam respostas sintéticas. Nenhum HOME de uso pessoal, subprocesso real, relógio de desempenho ou consulta de host.

- R245-LAB1 · profile_app 605 e parse_bench 114. Injetar status diferente de zero com números nas duas rotas, marcadores de falha mesmo com rc zero, fragmento de stderr, assinatura inválida e linha posterior. Aceitar apenas tempo positivo em registro final de stdout conforme bench.rs::result 215. O resultado inclui o código do filho, mas rejeita comparação e distingue a razão sem copiar mensagens ou parâmetros para o relatório.
- R245-LAB2 · bench.rs 178–193 emite na quando não existe quantidade compartilhada. Preservar os demais números e distinguir ausência de zero. Registro truncado não deve abortar o lote nem originar um valor válido. Manter parse_bench disponível ao consumidor zephyr_z00.
- R245-LAB3 · arquivos por tentativa. Preencher com dados antigos os nomes cli.sample, art.sample e alloc usados pelo laboratório. Sem geração nova, nenhuma leitura dos arquivos anteriores. Manter a evidência anterior intacta, um diretório privado por tentativa e uma amostragem por papel, inclusive com PIDs diferentes para a mesma função. A recusa do amostrador não equivale a sucesso do arquivo parcial. Garantir reuso apenas de resultados da própria tentativa.
- R245-LAB4 · preservar dados válidos e a direção da diferença inclusive se o resultado for negativo. Na falha de uma aplicação, continuar aplicações independentes e salvar o bundle parcial com o status de cada uma. O coletor termina sem sucesso para impedir que run_lab publique a comparação como aprovada. O resultado do laboratório inclui logs, coleta externa e efeito da ordem. Não isola o overhead da instrumentação do Core ou de um Gate.
- Não corrigir por estimativa a cobertura de focos ou recursos indisponíveis. A coleta simultânea dos pipes, encerramento por timeout, isolamento de instalações e saneamento completo dos arquivos de origem ficam em recortes independentes. Não apagar capturas de tentativas anteriores. Reverter com a validação do bundle e o consumidor do estado de falha.

### Complemento antes da segunda mudança

A leitura integral localizou mais dois pontos do mesmo contrato. setup_lab 802 e main 820 apagam uma pasta de nome fixo antes da instalação e ao terminar, embora só main chame setup_lab. R245-LAB5 reproduz a coexistência de duas tentativas independentes com uma sentinela sintética no endereço antigo. Exigir área privada exclusiva por chamada e limpeza somente da própria tentativa, também se setup falhar. Nenhuma instalação é chamada. Em profile_app 719 e snap_one 734, label_process é invocado duas vezes por PID e existe a possibilidade de dois workers da mesma classe tentarem a mesma amostragem. R245-LAB6 mede as duas passagens, exige um cálculo por PID, uma captura por papel e quatro snapshots individuais no cenário com quatro processos. Os snapshots por PID continuam necessários.

### Consumidor indireto Z00

A inspeção posterior de tools/profile/zephyr_z00.py 235 e 261 revelou um segundo cálculo de validade sobre texto concatenado, que permitia fatal com retorno zero. Em 287, a presença da chave bastava para misturar None com valores numéricos. R245-LAB7 alimenta run_one_app com quatro respostas sintéticas incluindo duas válidas, uma com zero medido e outra com memória compartilhada indisponível. Exigir um valor válido de memória compartilhada, duas durações válidas e quatro resultados preservados com motivos. O piloto intercepta todos os subprocessos, substitui HOME, host, caches e relógio de espera. Não executar o benchmark de origem.

## Evidências sintéticas

macOS 27.0 26A428 arm64, Python 3.11.6. Uma execução por seletor em tests/reconstrucao/cases.tsv com evidence-run nice -n 12 python3 -B -m unittest e nome de método. Prefixo local run-20261228-. Nenhum resultado de tempo real foi coletado.

| ID | Red · 1 | Green · 0 | Refactor · 0 |
| --- | --- | --- | --- |
| LAB1 | 213146.n0iAI5CJ | 213238.tAZvF5SR | 213401.vRxzTwAB |
| LAB2 | 213146.MpxFF28B | 213238.vKVbRua9 | 213401.1yYqC6R6 |
| LAB3 | 213146.9gTGFepO | 213238.7f07W5LZ | 213401.J3c3Wxy3 |
| LAB4 | 213146.mxWEAfUN | 213238.Ikf3YQyO | 213401.fSKTEJC9 |
| LAB5 | 213321.KwO5Hyk7 | 213339.yak5fKDz | 213401.ivszoelP |
| LAB6 | 213321.N9nDh37S | 213339.HY4HKMsq | 213402.GrnxQIM5 |
| LAB7 | 213450.9NfiYOio | 213506.Y8nzG51k | 213532.kvHpRp10 |

O Red aceitou 18 pares com falha ou registro inadequado, tentou converter na em inteiro, usou três arquivos antigos, aceitou fragmento de sample com rc 1 e saiu sem erro num lote parcial. Também apagou a sentinela anterior no temporário e classificou quatro processos oito vezes. O caso Z00 tentou ordenar um número com None. Os controles finais preservam a diferença de −1 ms **simulada**, registram a razão do descarte sem mensagem da aplicação, mantêm quatro respostas com duas válidas e só um ponto numérico de memória compartilhada. Zero continua valor. Verificação do diretório anterior também após falha de setup. Quatro classificações para quatro snapshots, com três pedidos de amostragem em papéis distintos.

O módulo collect.py separa a extração de campos do aceite da comparação em bench_record. As duas ferramentas usam a mesma regra para o status, diagnósticos fatais disponíveis nas saídas e último registro de stdout. A validação só vê essas saídas. Não atesta conteúdo ausente dos logs, estabilidade ou integridade de uma sessão Android. O modo de comparação não exige que todos os amostradores auxiliares produzam arquivo. A ausência de uma captura é ausência de evidência para aquele instrumento. O campo raw_dir aponta para uma pasta nova por tentativa em vez de sobrescrever o conteúdo de outra sessão. bundle.json continua na raiz do destino. Coletores simultâneos com destino idêntico ainda disputam o último bundle. Erro de um filho gera saída 1 só após persistir o lote. O diretório de código vem da localização real do módulo. A escolha de aplicativos e do SDK ainda depende do ambiente configurado. Não executar estes caminhos como parte da validação focal.
