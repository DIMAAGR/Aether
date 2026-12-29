# Apresentação · Fila e resposta de conclusão

Plano sobre f2c73323 e a árvore local. [Diferenças e fronteiras](revisao_presentation_snapshots.md). As operações de fila e stats são idênticas nas duas versões antes de qualquer intervenção. A prova extrai só os trechos comuns. Não alterar as edições anteriores de entrada nem as expectativas congeladas.

| ID | Seletor de tests.reconstrucao.presentation_queue.PresentationQueue | Resultado exigido |
|---|---|---|
| PQ1 | test_rejected_miss | Erro de clone ou geração impede resolução. Recusa de resolução com quarta geometria não retém o novo crédito ou descritor, nem desloca a entrada antiga. Sem FD não se admite o novo buffer. Com FD é possível repetir e só então expulsar o menos recente. |
| PQ2 | test_rejected_hit | Erro ao revalidar um buffer existente não o promove. Conservar ordem e identidade, recusar formato diferente, segundo FD e reuso pendente. Sucesso usa o mesmo descritor e crédito sem novo clone. |
| PQ3 | test_stats | Uma travessia de callbacks. Nenhuma alocação para resposta ausente. Até duas alocações novas para bytes e offsets quando há resposta. Mesmos bytes, offsets e ordem sob commit, apresentação, liberação e ausência de anterior. |

Em PQ1–2, o descritor é um contador de objetos locais sem recurso do kernel e o resolvedor é uma função inerte. Cenário inicial com três tamanhos, sem quadros ativos. Conferir queda de todas as referências na destruição. Não interpretar o contador como amostra de FDs reais do sistema. Limitar a mudança ao momento da publicação da entrada e recência após resolver o slot. Não adiar as verificações nem a leitura do produtor para outro turno. Em PQ3, usar Writer e push_binder extraídos, período, estabilidade e máximo de buffers sintéticos, IDs misturados e repetidos, conjunto vazio e 32 callbacks. O oráculo emite o formato anterior separadamente. Contar novas alocações sem realocações. Ao preencher a contagem, conservar um índice de bytes válido após crescimento. Desfazer por unidade se o controle de custo passar e houver divergência de posse, erro ou saída.

## Red

macOS 27.0 Apple Silicon, Python 3.11.6, rustc 1.100.1 edição 2024 em diretórios temporários privados. Execução sequencial por seletor, sem Cargo ou legado. Substituir o último nome pelo da linha. Logs em `~/.local/share/aether-context-tools/logs/run-20261229-` com o ID.

```sh
~/.local/share/aether-context-tools/bin/evidence-run /bin/sh -ec 'umask 022; exec nice -n 15 python3 -B -m unittest -v tests.reconstrucao.presentation_queue.PresentationQueue.test_rejected_miss'
```

| ID | Log | Falha comportamental, saída 1 |
|---|---|---|
| PQ1 | 015139.4W5qB4jc | Após a recusa, a ordem das alturas foi 602, 603, 604 em vez de 601, 602, 603 |
| PQ2 | 015141.h6WcC8hL | A entrada recusada foi promovida, produzindo 602, 603, 601 |
| PQ3 | 015141.NYqbZx6l | As 48 combinações preservaram bytes e offsets. Houve 28 alocações extras acima do orçamento |

Em PQ1–2 a primeira divergência de recência interrompeu a execução antes das verificações seguintes de posse. Não contar essas verificações como concluídas no Red. Os pilotos não consultam serviços, recursos do produtor ou dados de usuário.
## Green e Refactor

Mesmo host e seletores acima sem `-v`. Green PQ1–3 em 015907.AFfWxE1t, 015907.IfxHeGLJ, 015908.6b7L9p1G. Refactor em 015929.tawBVsQY, 015931.TSmRb4Ls e 015931.L6nEPguB. Todos com saída zero. A resolução precede a publicação do crédito e a promoção em ambos os caminhos. Nenhuma referência adicional sobrevive à recusa no modelo. As 48 combinações preservaram bytes e offsets dentro do orçamento. O período agora é consultado uma vez. O número anterior fora do par de liberação permanece inclusive em commit. Próxima extração comum com [listas](tdd_installed_lists.md) requer repetir PQ3.
PQ3 após extração de Writer::counted em 020345.0WbTu92T, saída 0, mesmos 48 controles. A fila mantém a decisão sobre elegibilidade dos callbacks. A contagem é responsabilidade do formato Binder.
