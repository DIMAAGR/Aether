# AET-247 · Janela entre inscrição e coleta

Plano sobre 8e9f9066. [Chamadores, grafo, classificação e limites](revisao_vizinhos.md). O contrato é do catálogo local da CLI e da autoridade de pacotes. Não há nova capacidade configurável ou alteração em Settings. Pilotos com raiz privada temporária, arquivos e descritores reais, simulação de diretórios movidos, digest, visibilidade e sinais. Um evento de teste só é enfileirado se o diretório correspondente já foi seguido.

1. R247-PW1 · observar pai antes de entries e filho antes de receipt. Inserir um diretório e alterar somente o split de outro nessas duas fronteiras. Primeira leitura silenciosa, reavaliação uma vez, sem anúncio em dobro. Ordem preservada, nenhum scan em silêncio.
2. R247-PW2 · uma raiz, um entries e um receipt por candidato. Agrupar sufixos por nome emprestado com preferência canônica. Conferir nota com canônico, movido, órfão, inválido, incompleto e ausência da raiz. Exigir que o tratamento de erros de container_states permaneça distinto do tratamento de observação.
3. R247-PW3 · seguir inclusive pasta incompleta válida e reter FD para publicação tardia. Falha em follow e PermissionDenied ao ler recibo não podem anunciar remoção. Sobrepor conjuntos até sucesso, tentar de novo no próximo atendimento. Nenhum recurso depois de None. Um diretório aberto a mais por incompleto é custo deliberado, falha em adquirir recurso interrompe a substituição.
4. R247-PW4 · falha de inscrição de estágio antes de consumir a alteração. Preservar o mapa e sinal até sucesso, não reacumular estágio duplicado e manter os filtros do próprio pacote, invisíveis e removidos conhecidos. Retirar alocação do nome próprio no caminho quieto. Não alterar autorização, revalidação para uso real ou instalador. O agendamento depois de erro e a confirmação de retirada de estágio exigem provas próprias.

O contrato de observação não assume que os sinais são contagem de operações. Ao refazer o mapa, o número de sinais antigos a retirar pode ser limitado pela quantidade de descritores inscritos. Um evento novo nunca é drenado após começar a observar os novos diretórios. Reter inscrições antigas durante a leitura e trocar somente após sucesso. A entrega é por mudança líquida. Uma falha de visibilidade posterior à troca, inscrição sem nova chamada de atendimento e substituição de inode em caminho de estágio não são garantidas aqui. Reversão conjunta do coletor e de seu único consumidor.

## Resultados

macOS 27.0 26A428 arm64, rustc 1.100.1. Executar cada nome de tests/reconstrucao/cases.tsv com evidence-run nice -n 12 python3 -B -m unittest, prefixo dos recibos run-20261228-. Os pilotos extraem os métodos das duas unidades. Os sinais, digest, localização após movimento e decisões de visibilidade são controlados. O contrato observado termina em ChangedPackage.

| ID | Red, saída 1 | Green, saída 0 | Refactor, saída 0 |
| --- | --- | --- | --- |
| PW1 | 211216.Q31OYzXN | 211313.2K0qHGCk | 211338.AVrIHmy2 |
| PW2 | 211217.1xjl3o33 | 211314.OrMJpp4G | 211340.blYVhXCU |
| PW3 | 211218.dffaj8Oi | 211315.PWtHZm4D | 211341.uvXx7jK4 |
| PW4 | 211218.hHnOLWsl | 211315.Yo1xwTf3 | 211341.bBZiAIXS |

- PW1 não recebeu nenhum dos dois eventos. Agora recebe Updated para a troca do split e Added para o novo pacote. Nenhuma abertura ou inscrição no próximo ciclo quieto. PW4 perdia duas notificações após falhar em follow. Agora o delta ainda está pendente e tem as duas entregas na ordem esperada. A visibilidade observada na remoção usa o UID anterior. Próprio e invisível ficam fora.
- PW2 encontrou 2 aberturas da raiz, 1 enumeração, 6 leituras de recibo e 3 inscrições. Agora 1, 1, 4 e 5. Os dois FDs adicionais cobrem os incompletos. candidate_name identifica a mesma sintaxe no catálogo público e no observador. container_states conserva a classificação, ordenação e caminhos de erro. installed_now usa o nome emprestado sem remontar o nome de diretório na segunda passagem. A precedência canônica independe da ordem. Não há leitura de APK para esta decisão.
- PW3 não percebia a publicação tardia. Agora uma falha no registrador mantém o mapa anterior e as inscrições antigas. O próximo atendimento reavalia sem novo sinal e anuncia a instalação uma vez. O erro de permissão chega ao chamador sem anúncio de remoção. follow_stages acontece antes da retirada de sinais. changed_packages limita a drenagem, mantém o pedido de nova tentativa até sucesso e toma o nome próprio por empréstimo. packages_signal e has_apk permanecem consultas sem I/O ao estado já confirmado. O desligamento libera a posse dos descritores.
- Controles SET3 211341.h8G8lot4, C1 211342.z13H0Mus e AR1 211343.uplBUcLd passaram. Ainda não testados Finder, inscrições do catálogo no kernel, entrega de broadcast, visibilidade real, limite de descritores do processo e fechamento de sessão de instalação. A prova de kqueue do Admin observa outro consumidor. Não inferir equivalência.
