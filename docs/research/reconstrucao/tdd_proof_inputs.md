# Provas focais de entrada do Core

Plano antes de produção, base de leitura 82643d44. Escopo limitado à construção de entradas e a diagnóstico secundário de fuso. Não alterar os emissores, os formatos em disco e IPC, os testes anteriores ou a ordem das decisões de admissão.

| Caso | Foco em tests.reconstrucao.proof_inputs.ProofInputs | Critério |
|---|---|---|
| PI1 | test_engine | GraphicsEngine::parse sem alocar no caminho válido ou inválido. Comparar trim Unicode e folding ASCII com a semântica anterior, incluindo K e caracteres que expandem em lowercase Unicode. |
| PI2 | test_receipts | ICE1 de 20 bytes sem heap e APP1/OPN1 em uma reserva exata de 28 + bytes do pacote. Preservar uid u32, target SDK i32 e inodes u64 LE, canal privado de uso único, O na reabertura e prazos. Testar EOF, excesso, tag e pacote incorretos, trocas de volume antes e depois e ausência de consumo de frame posterior pelo primeiro leitor. |
| PI3 | test_manifest | Uma passagem pelo texto original sem alocação por linha. Sem publicar ou calcular hash para linha ausente ou duplicada. Preservar espaços, CRLF, LF final, alias, hash, ordem de publicação e interrupção por falha em cada publicação. |
| PI4 | test_timezone_diagnostic | Ausência de fuso mantém GMT e texto do aviso, inclusive com stderr quebrado. Sem leitura de snapshot neste ramo. |

Instrumentação privada em rustc isolado com o corpo real de cada recorte, sem APK ou dados do usuário. Contagem de alocações inclui realocações no processo do piloto durante a chamada, sem threads auxiliares. O caso de manifesto compara o custo de adicionar linhas de tamanho conhecido com a mesma lógica de publicação. O crescimento normal dos bytes finais continua necessário. O dublê de diretório sinaliza troca de identidade sem alterar diretório real. Não atribuir o custo dos dublês ao produto. Reverter o método isolado diante de divergência do protocolo, do texto gerado ou das recusas.

Janela concedida na revisão 7beafa17, sem diferença nos cinco arquivos entre a base de leitura e a execução. Revisão e consumidores em [entradas de prova](revisao_proof_inputs.md).

## Resultado de 29/12/2026

macOS 27 arm64, rustc 1.100.1 com edição 2024, Python 3.11.6. Execuções individuais em série. Usar o nome da segunda coluna do plano em `~/.local/share/aether-context-tools/bin/evidence-run /bin/sh -ec 'umask 022; exec nice -n 15 python3 -B -m unittest -v tests.reconstrucao.proof_inputs.ProofInputs.NOME'`. Os IDs abaixo completam o prefixo local `run-20261229-`. Conferência de stderr e exit.txt via Context Mode. Cada Red comportamental saiu com 1, cada Green e Refactor com 0 e uma prova executada.

| Caso | Red | Green | Refactor |
|---|---|---|---|
| PI1 | 000650.RrkoQwOs | 000927.9xdjUZ5z | 001032.mseUcXUp |
| PI2 | 000724.56QcR5i5 e 001012.48LHSyRP | 000955.saHeygLG | 001034.cu5iRIwN |
| PI3 | 000859.HKol6Lb6 | 000930.3N4j7rGX | 001035.8HwBwoOU |
| PI4 | 000905.h3YhOTNb | 000931.Xgrcm8zo | 001035.xr7JOr67 |

- PI1 caiu de 14 alocações no conjunto fixo para zero. O refactor usa os nomes publicados por as_str. A gramática anterior era to_ascii_lowercase, não havia conversão Unicode de caixa. Trim ainda aceita os mesmos espaços Unicode.
- PI2 registrou quatro alocações na etapa inicial completa e cinco na final, tanto para criação quanto reabertura. A primeira tentativa após a mudança (000929.9N5wLtH6) encontrou uma em cada etapa. O contador incluía o primeiro lock de um Mutex contendo o leitor, comum às duas versões. Uma medição independente desse mesmo lock, sem recepção, confirmou uma alocação. O piloto subtrai somente esse controle da primeira etapa e conserva a exigência de zero para a montagem inicial e uma para a final. Repetição com esse piloto e a fonte de 7beafa17 confirmou três e cinco contra zero e uma na versão nova. Para essa repetição isolada, o processo Python criou TemporaryDirectory, atribuiu seu Path a tests.reconstrucao.proof_inputs.ACTIVITY e gravou ali install_receipt.rs com a saída de `/usr/bin/git show 7beafa17:src/core/app/activity/install_receipt.rs` antes de unittest.main(module=None) com o mesmo seletor. Nenhum checkout. O dublê de poll_one simula o prazo na ausência de EOF e os bytes usam sockets reais. Não mede a duração real de espera nem a escalabilidade do Mutex. Refactor nomeou a largura do cabeçalho e registrou a origem do tamanho.
- PI3 mediu 18 e 1050 alocações com zero e 512 linhas adicionais e duas passagens em ambas as amostras originais. Green e Refactor têm uma passagem e no máximo uma alocação adicional entre as duas amostras. A posição é um deslocamento UTF-8 no texto já normalizado. Inserir a linha validada ainda pode mover o sufixo. O refactor reserva espaço para o alias fixo e o LF. Provas de ausência e duplicata exigem zero hashes e zero publicações. Em falha de publicação não há promessa de rollback conjunto.
- PI4 reproduziu BrokenPipe no diagnóstico original. O sink de teste simula o pânico de eprintln e a escrita falível no substituto. Em sucesso confere o texto com LF e em falha conserva Ok sem tocar as áreas. O refactor documentou essa garantia. Os primeiros ensaios de PI3 e PI4, 000845.4tG8nO5P e 000847.M8JXiuI5, falharam por visibilidade pub(super) na raiz do piloto. A extração local remove essa visibilidade sem mudar a assinatura do produto.

O contador usa o alocador System instrumentado somente nos executáveis isolados. Não medir tempo de aplicação com estas execuções. A carga externa variou muito durante os primeiros Red. Não houve Cargo, execução de legado, bateria ou baseline.
