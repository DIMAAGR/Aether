# Entradas privadas e contabilidade do Core

Plano antes da edição sobre 24b45efe, escopo em [revisão](revisao_core_inputs.md). Casos independentes de tests.reconstrucao.core_inputs.CoreInputs, sem iniciar app, convidado, SDK ou perfis reais. Cada piloto usa um executável rustc temporário privado e, quando necessário, arquivos sintéticos e um FIFO local. Manter identidade de versão, texto de diagnóstico e recusa antes de publicação. Reversão por função se houver divergência.

- CI1 test_package_rows. Contar novas alocações ao adicionar 256 linhas do sistema. Aceitar extensões não vazias apenas para linhas de sistema. Preservar os dez campos da linha-alvo e a ordem de erros de forma, duplicação, debug e identidade. Testar UTF-8, LF final, limite, debug autorizado e sufixos arbitrários.
- CI2 test_memory. Contar iterações de Snapshot::new e cópias de Process durante Observer::finish. Manter primeira amostra no empate, máximos simultâneos e individuais, FDs zero versus faltantes, amostras e recusas por identidade e tempo. Não duplicar snapshot que não virou pico. Quando o repouso é o pico, ambos continuam disponíveis.
- CI3 test_idle_errors. Verificar escrita de erro em stderr íntegro e quebrado, diagnóstico opcional de páginas sem interromper encerramento, falha de árvore retida mesmo sem diagnóstico e cache de OnceLock.
- CI4 test_asset. Exigir comparação completa por blocos com EOF, sem alocar uma cópia do tamanho do arquivo substituível. Testar abertura por link válido, troca, reparo, último byte, excesso, falta, diretório e FIFO sem escritor. Revalidar em cada chamada e limitar o custo à imagem esperada mais o reconhecimento de excesso.
- CI5 test_fonts. Recusar FIFO sem bloqueio e arquivos não regulares antes de gerar memória compartilhada, preservar O_NOFOLLOW, tamanho exato, hash e recusa antes de exportar gravável. Conferir arredondamento, alinhamento e padding por dublê. A prova não mede mmap nem a proteção Mach real.

## Registro de 29/12/2026

Base 24b45efe e revisão 630ab7bb com os mesmos nove arquivos antes da edição. macOS 27 arm64, Python 3.11.6 e rustc 1.100.1 edição 2024. Rodar um seletor por vez em diretório temporário privado via selecao.pilot. Comando `~/.local/share/aether-context-tools/bin/evidence-run /bin/sh -ec 'umask 022; exec nice -n 15 python3 -B -m unittest -v tests.reconstrucao.core_inputs.CoreInputs.NOME'`. Prefixo local `run-20261229-`. stderr e status conferidos com Context Mode. Cada Red de comportamento saiu com 1, cada Green e Refactor com 0 e uma prova.

| Caso | Red | Green | Refactor |
|---|---|---|---|
| CI1 | 003909.a8YCdIHJ | 004119.pYbC034t | 004142.02NaN1RS |
| CI2 | 003912.MlMdQP2d | 004122.OP0DoTxS | 004144.cJTuWukH |
| CI3 | 003913.BKXIScjT | 004124.tI7lGeTu | 004144.2JR3lzhf |
| CI4 | 004023.Q8eZjt9P | 004125.vqyv7ZrD | 004145.FXwwnYhd |
| CI5 | 004030.pDRKmF1C | 004126.npPL0cql | 004146.I24sKd2l |

O primeiro ensaio de CI4, 003914.HU9zCgxf, esperou mesmo depois de o escritor de guarda abrir e fechar o FIFO imediatamente. Para liberá-lo foi enviado um único byte ao FIFO temporário depois de confirmar tipo e inode. O ensaio inicial de fontes foi 004006.BVAQAJRi. O novo watchdog envia um byte, conserva a abertura por 100 ms e limita também a espera subsequente do próprio piloto. Ambos os Red da tabela foram obtidos de novo antes das alterações. Não contar o ensaio assistido como prova independente.

CI1 contou 268 alocações novas contra menos de 32 exigidas para o conjunto de 257 linhas, incluindo tabela de nomes. O limite é instrumental, sem redução de campos aceitos nas linhas do sistema. CI2 registrou três passagens de agregação e [1,1,2] clones individuais no repouso abaixo, igual ou acima do pico anterior. O resultado final foi uma passagem e [0,0,2]. No último caso são necessários o novo pico individual e a cópia do pico conjunto. CI3 reproduziu pânico em BrokenPipe. O texto permanece idêntico e a amostra de repouso, completa ou falha, continua inicializada uma única vez. Refactor ajustou também a visibilidade do Process sintético para a do contrato, removendo dois avisos do piloto, sem alterar expectativas.

CI4 esperou por escritor e alocou um bloco de 262145 bytes para arquivo válido. O controle final aceita no máximo 65536 bytes de alocação unitária no trecho medido e exige ausência de espera pelo escritor. O buffer do produto fica em pilha. CI5 também esperou por escritor. Na via corrigida nenhum compartilhamento ocorre para entradas recusadas. O dublê de digest apenas reconhece os cinco bytes sintéticos e o de canvas observa a geometria e o preenchimento. A proteção real de memória, o lançamento completo, os testes de legado e a baseline não foram executados.
