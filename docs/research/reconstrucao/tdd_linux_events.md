# LE1–4 • contagem de marcas e comparação de diretórios

Plano prévio na revisão de 9d74936e, [grafo de chamadas](revisao_linux_events.md). Pilotos de `tests.reconstrucao.linux_events.LinuxEvents` em processos independentes por selecao.pilot com rustc em pasta privada. Nenhuma conexão, operação de kernel do convidado, observação do diretório pessoal ou inscrição de energia.

- LE1 `test_edge_drain`. Substituir apenas a interface do pipe, conservar Counter, Mutex, Condvar e funções de contagem. Simular 192 contribuições positivas com bordas, verificar retenção de 64 marcas, reposição sob saturação, uma leitura quando todas estão disponíveis, nenhum byte na segunda retirada e conservação da soma. Sem bordas exigir uma única marca. Conferir zero, limite de u64 e leitura curta.
- LE2 `test_interrupted_drain`. Interromper antes do primeiro byte e após progresso parcial, injetar WouldBlock e falha de I/O. Exigir classificação original, valor ainda não entregue, saldo igual à prontidão física, nova contribuição, retirada posterior integral e canal vazio. Nenhum retry que oculte EINTR.
- LE3 `test_outside_burst`. Dublês de DirectoryChanges e da captura de nomes, método real de comparação, duas imagens próprias de diretório com substituição em massa. Comparar bytes de nomes, inode, máscara, ordem, cookie de origem e multiplicidade contra referência linear. Contar visitas aos valores dos mapas de entrada. Após poucas buscas lineares, criar sob demanda lista de inodes por visão para pesquisa binária, descartada ao final do delta. Não reter por diretório nem indexar antecipadamente.
- LE4 `test_outside_small`. Controle de preservação. Exigir zero pesquisas de valores sem alteração, preservar a quantidade da referência em rajadas curtas e diretórios pequenos. Incluir hardlinks, repetição de identificador de movimento, destino sobrescrito e flags de pasta. Conferir que falha de leitura ou aviso não associado não altera snapshot.

Reversão independente. Se o custo auxiliar for alto, restaurar a busca linear em collect. Se o backend admitir apenas marcas unitárias, limitar a leitura a uma marca preservando a atualização do saldo por progresso. O custo medido não cobre o kernel, ordenação interna de vetores, bytes residentes ou tempo de parede.

## Resultados em 29/12/2026

macOS 27.0 arm64, Python 3.11.6, rustc 1.100.1. Usar como SELETOR o nome completo do método em LinuxEvents, um por vez.

```sh
~/.local/share/aether-context-tools/bin/evidence-run /bin/sh -c 'umask "$1"; shift; exec "$@"' sh "$(umask)" env CARGO_BUILD_JOBS=1 CARGO_NET_OFFLINE=true nice -n 15 python3 -B -m unittest "$SELETOR"
```

| Caso | Antes | Green | Refactor |
|---|---|---|---|
| LE1 | run-20261229-005447.kNtAIEGm | run-20261229-005505.p7BXv37H | run-20261229-005525.C80y6MKq |
| LE2 | run-20261229-005449.A3cocrgO | run-20261229-005508.KZsnfO0o | run-20261229-005527.IOkLs6t1 |
| LE3 | run-20261229-005450.eRotwOyW | run-20261229-005509.OUgbvkR9 | run-20261229-005528.dkavlY8e |
| LE4 | run-20261229-005451.YAuzZxwA | run-20261229-005509.rFh7hnaU | run-20261229-005529.kVUDpy31 |

Os três primeiros Reds retornaram 1. LE4 já passava como controle de preservação. Todos os Green e Refactor retornaram 0.

LE1 observou 64 leituras na retirada de 64 marcas presentes, depois uma leitura no dublê que oferece o lote inteiro. A reposição por escrita ao atingir o teto não foi removida. LE2 encontrou saldo lógico zero com oito bytes ainda disponíveis após interrupção. Counter::take mantém o valor até a drenagem completa e atualiza o saldo após cada progresso sob o mesmo mutex. O Refactor incluiu EOF inesperado com EIO. Foram doze combinações entre quatro falhas e interrupção após zero, um ou sete bytes consumidos. Cada uma tem escrita adicional, entrega do valor total uma vez e canal vazio ao final. A legibilidade é representada pela presença de bytes no dublê, sem medição do kqueue.

LE3 registrou 131.072 visitas aos valores da fonte para trocar dois conjuntos disjuntos de 256 nomes. O limite posterior é 2.560 para ambos os mapas, incluindo a coleta dos inodes. A contagem exclui comparação de chaves, ordenação e busca binária no vetor. Outside::collect conserva a emissão na ordem dos nomes e testa presença de inode com contains_file. O Refactor restringe a vida do vetor auxiliar à direção atual da comparação. No máximo uma lista adicional de u64, sem retenção além da coleta. Os limiares de quatro pesquisas lineares por visão e oito nomes por diretório são heurísticas de custo. LE4 preservou as visitas da referência nesses lotes e zero em ausência de alteração. O oráculo inclui hardlinks, repetição da identificação de movimento e substituição sobre nome existente. O mascaramento do cookie em Observer::collect_outside é posterior e não é executado pelo piloto.

Verificação de fonte por Context Mode e resumo de revisão com daily. A seção de testes de eventfd.rs permaneceu no SHA-256 8a80758f942cb45bb2490ca38ba36d6a538cd62c33447d55efc78a708d72f673. Sem execução de legado, Cargo ou integração do worker.
