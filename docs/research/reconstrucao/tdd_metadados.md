# AET-247 · custo das observações e conversões

28/12/2026 · macOS 27.0 arm64, rustc 1.100.1. IDs em [cases.tsv](../../../tests/reconstrucao/cases.tsv). Os nomes de evidência recebem o prefixo `run-20261228-`. Para repetir um controle Rust, usar `python3 -B tools/architecture/focused.py ID` via evidence-run. Para Python, usar `python3 -B -m unittest NOME_EXATO` pelo mesmo coletor. Nenhum APK, sessão de Android ou suíte antiga executado.

## Descritores

R247-STAT usa as condições reais anteriores ao efeito, com um descritor de teste que conta chamadas a metadata. Os cinco cenários por método combinam tipo regular ou inválido, tamanho abaixo, no limite ou acima e link adicional. Red 171128.GIMslJKb, duas consultas por decisão positiva em cada um dos quatro pontos. Green 171148.ZwhklUZP. Refactor 171149.698eCOgv, uma consulta em cada um dos 20 cenários, com aceitação conforme o contrato específico.

| Método | Trabalho antes e depois em sucesso | Limite da reutilização |
|---|---|---|
| role_apex::replace | 2 para 1 | Tipo e número de links antes de truncar |
| snapshot::create | 4 para 2 | Uma leitura para READY e outra para SERIAL, com tamanho exato por objeto |
| visual::read_bounded | 2 para 1 | Tipo e teto antes da leitura, ainda limitada |
| signature::verifier | 2 para 1 | Tipo e teto do JAR antes da leitura e verificação |

Preservadas consultas ao nome, abertura sem seguir links e verificações após efeitos. No percurso de diretórios, os dois usos de entry.path em ramos exclusivos não representam duas chamadas por entrada. Ver também [recibo e APK](tdd_custo_container.md), [cache e canais](tdd_custo_pacote.md), [reserva](tdd_custo_staging.md) e [controles negativos do Binder](tdd_custo_binder.md).

## Nome temporário e hexadecimal

R247-TMP mantém dois resultados vivos para comprovar compartilhamento do diretório absoluto. O resolvedor continua aceitando apenas o caminho Darwin válido antes do confinamento e não guarda erro. O OnceLock já evitava nova consulta após sucesso. A mudança elimina as cópias de PathBuf nas leituras, inclusive para os chamadores de join e TMPDIR. Red 171823.58vB7iDM por identidade distinta, Green 171944.LeQuANTW e Refactor 172241.DabJNsiW. A prova não inicia um worker confinado.

R247-HEX observa o alocador Rust de um processo isolado sem otimizações. Com 0, 12, 32 e 256 bytes, Red 172011.xEtWEUNf observou 0, 14, 35 e 262 alocações. Green 172027.9NOqDnoD e Refactor 172129.BPDQn4BC observaram 0, 1, 1 e 1, com a mesma grafia em todos os 256 valores de byte. Em empty_backing o nome reserva prefixo, diretório em bytes Unix, 24 dígitos e NUL. O controle reaproveita o buffer por três sufixos com um prefixo não UTF-8, sem nova alocação na escrita. A cada tentativa real continuam obrigatórios entropia nova, criação exclusiva e tratamento de colisão.

## Comparação de APK

R247-STREAM verifica o resultado binário e o texto com 0, 1, 65.535, 65.536 e 65.537 bytes. Red 172053.OIgfK2zN por falta da função binária. Green 172111.urMLFSwA e Refactor 172128.LaD3yniy com rustc isolado. Cargo 172130.x9LPMP5Y em keystore,telemetry, um teste aprovado, 1.522 filtrados e 11 avisos. Um único laço limitado em bounded_digest atende aos contratos de texto e comparação por intervalo. Consome no máximo um byte acima do limite. A ausência de correspondência por tamanho continua diferente de um erro InvalidData produzido pelo leitor. Interrupted permite nova tentativa.

open_visible_neighbor_code já possui os 32 bytes de referência e agora compara o digest diretamente. Saem duas codificações hexadecimais. Continuam a autorização de visibilidade, a leitura integral do APK aberto, o reposicionamento e a conferência de versão. Nenhum cache de conteúdo ou permissão entre operações. Sem alteração de configuração ou de interface do Settings. Os números aqui medem alocações ou chamadas isoladas. Não medem latência de abertura.
