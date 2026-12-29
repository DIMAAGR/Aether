# AET-241 · Janela de linhas do Traces

Plano anterior ao Red, sobre 0289235d e a edição do cache concluída em [tdd_session_cache](tdd_session_cache.md). O recorte implementa [WIN1 a WIN4](revisao_ingestao.md) exclusivamente em `interfaces/admin/src/sessions.rs`, tail e window. Sem mudança de API pública, de contrato Android ou de configuração do runtime.

## Decisão por chamada

- logs:1049–1087 filtra nomes e tipos antes de resolver horário e chamar tail. O filtro não fixa a entrada até a abertura. A busca local das chamadas Rust em interfaces encontrou logs e provas da numeração. Conservar ordenação, horário, limite por fonte, nomes e provas originais. Um link no último componente não é um arquivo de log elegível.
- tail:1093–1104 monta todos os pares e descarta quase todos para limites curtos. Propor retorno imediato para zero. Para os demais, contar LF do sufixo inteiro aceito, percorrer de trás para frente enumerando inclusive segmentos vazios, converter apenas até o limite e inverter a saída. Usar espaço proporcional às linhas retornadas sem reservar pelo limite arbitrário. line, clean e redact permanecem donos de interpretação, conversão com perda e mascaramento. Manter número físico mesmo quando a linha se torna vazia depois de limpa.
- window:1108–1132. Fixar extensão L no descritor aberto com NOFOLLOW e NONBLOCK, rejeitar tipo não regular. Contar LF em P = L.saturating_sub(1 MiB) por blocos de até 64 KiB, preservando o último byte efetivamente lido. Exigir leitura exata do prefixo e dos L − P bytes seguintes. Falha retorna zero linhas sem tentar remontar uma janela parcial. Confrontar a identidade e versão com o nome sem seguir link após ler. Sem nova tentativa neste turno. Há custo linear em L para manter os números físicos. A janela limita memória e impede acompanhar um escritor além de L.
- Se P for zero ou terminar em LF, manter todo o sufixo. Do contrário, avançar por índice até depois do primeiro LF. Sem LF restante, não há linha integral. O último trecho sem terminador permanece válido se o início for conhecido. O protocolo de confirmação do journal não se aplica aqui.
- Controle de privacidade na abertura e ao final. Uma fotografia em mutação pode ser omitida temporariamente. A política não pretende detectar alteração do diretório pai anterior à abertura nem garantir imutabilidade após a conferência final. Preservar as regras vigentes sobre titularidade. Uma troca por arquivo regular antes de abrir não pode ser distinguida da próxima leitura legítima sem identidade fornecida pelo chamador.

## Piloto proposto

Em `tests/reconstrucao/session_window.py`, extrair os métodos reais, Line, Level, line, redação e clean. Privado por execução, stdout sintético no temporário. Instrumentar aberturas, bytes, conversões, alocação máxima e mutação no primeiro read posterior à medição. Sem instalar aplicativo, iniciar Studio ou consultar logs pessoais. Rustc isolado em série sob evidence-run. Os seletores têm prefixo `tests.reconstrucao.session_window.SessionWindow.`.

| ID | Seletor | Critério |
| --- | --- | --- |
| R241-WIN1 | test_exact_boundary | W−1, W, W+1 e blocos de 64 KiB. LF antes e na posição de corte, sem perda da primeira linha inteira. |
| R241-WIN2 | test_fragment_and_last_line | Continuação sem LF nunca vira linha. Preservar vazias na contagem, linha final inteira, última sem LF e mascaramento. |
| R241-WIN3 | test_snapshot_and_replacement | EOF no prefixo ou sufixo, crescimento, troca por rename, link e FIFO. Nenhuma mistura, travamento ou pânico. Bytes lidos limitados ao L observado. |
| R241-WIN4 | test_physical_budget | Zero abertura com limite zero. Limites 1, 400 e usize::MAX, números altos, conversão com perda e máscara. Para muitas linhas curtas nenhum vetor auxiliar proporcional ao total. |

Reversão localizada aos dois métodos privados ou públicos indicados. O piloto não mede latência do Studio, RSS nem garantia de progresso de escritor sem pausa.

## Registro de execução

macOS 27.0 arm64, Python 3.11.6, rustc 1.100.1 (20ddd0171). Na preparação a árvore avançou para 8e9f9066 com o mesmo arquivo de entrada, SHA-256 97a6ffa2be6d85469fc1a86e156cf0980189b290498323bef67a624d6d0ac94f. Para cada etapa, cada linha foi executada separadamente. O piloto compila somente a extração temporária com rustc --edition=2024 e executa o caso escolhido. O adaptador de File delega ao sistema real, contabiliza os bytes do Read e pode alterar o arquivo antes da primeira leitura. As flags equivalem às constantes Darwin no ambiente utilizado.

```sh
~/.local/share/aether-context-tools/bin/evidence-run /bin/sh -ec 'umask 022; exec nice -n 12 python3 -B -m unittest -v tests.reconstrucao.session_window.SessionWindow.test_exact_boundary'
~/.local/share/aether-context-tools/bin/evidence-run /bin/sh -ec 'umask 022; exec nice -n 12 python3 -B -m unittest -v tests.reconstrucao.session_window.SessionWindow.test_fragment_and_last_line'
~/.local/share/aether-context-tools/bin/evidence-run /bin/sh -ec 'umask 022; exec nice -n 12 python3 -B -m unittest -v tests.reconstrucao.session_window.SessionWindow.test_snapshot_and_replacement'
~/.local/share/aether-context-tools/bin/evidence-run /bin/sh -ec 'umask 022; exec nice -n 12 python3 -B -m unittest -v tests.reconstrucao.session_window.SessionWindow.test_physical_budget'
```

IDs locais com prefixo `run-20261228-`. Cada stderr registra exatamente um unittest. Saídas originais íntegras nos diretórios privados.

| ID | Red, saída 1 | Primeira divergência real | Green, saída 0 | Refactor, saída 0 |
| --- | --- | --- | --- | --- |
| WIN1 | 211001.7rscRyHn | W+1 preservou uma linha em vez das duas completas | 211028.U9ugBTQu | 211047.wGytFgwJ |
| WIN2 | 211003.9cSO42Mz | Continuação sem LF retornou como linha | 211030.6HFvDu0J | 211049.lfd8y2MO |
| WIN3 | 211003.L4fKMbyg | Pânico de drain em vetor vazio após truncamento | 211031.k9aR2LZj | 211050.XZWOgid8 |
| WIN4 | 211004.XXkAfUPf | Uma abertura com limite zero | 211031.WRxWIKWc | 211050.cEOK7HSQ |

Green corrigiu as fronteiras, leitura exata, abertura, conferência da versão e seleção reversa. Refactor concentrou as comparações de metadados e reutilizou o próprio vetor do sufixo para a contagem em blocos do prefixo. tail:1093 e window:1117 são os únicos métodos alterados. WIN4 em arquivo de 2 MiB e 1.048.576 linhas curtas verificou uma abertura, 2 MiB de leitura e exatamente K conversões para K=1 e 400. Nenhuma alocação individual maior que 1 MiB nesse trecho. A ausência de um vetor auxiliar de pares é verificável no código. O contador não representa soma de alocações nem pico residente.

Mantida a opção de descartar qualquer fotografia em mudança. O acréscimo no mesmo inode não prova preservação do prefixo. Repetir apenas o fim aceitaria números físicos errados depois de truncamento e reescrita. Repetir desde o início poderia dobrar o custo linear e ultrapassar o orçamento do turno. Com escritor contínuo a coleta pode permanecer vazia até nova consulta estável. A identidade de versão depende da resolução dos metadados do sistema de arquivos.

Fonte final SHA-256 dda9e374987146d426a9c0c8272241926c23eb94a622737711004c3c756e6b18. Sufixo original após cfg(test) idêntico antes e depois, SHA-256 6bd8229c8250ee87ab2fa8ac81377943bedb81fc19add7784bd68c05a5da1f93. Sem Cargo, suíte legada ou bateria. RTK via daily para resumos Git. Context Mode local com busca por fonte e processamento de fontes, logs e hashes. Consulta abrangente de interfaces indicou lacuna em Settings, conferida diretamente por chamadas em interfaces. Sem indexação paralela. Sincronização e métricas gerais sob coordenação da campanha.

### Integração com o cache

A revisão central encontrou os mesmos cinco campos de identidade no cache e na janela. FileVersion::of concentra dispositivo, inode, comprimento, modificação e mudança. FileVersion::journal aplica elegibilidade e o teto particular de 8 MiB ao journal. O log preserva seu próprio teto de memória de 1 MiB para o sufixo e o custo linear de contar linhas físicas. O adaptador do piloto recebeu a extração do tipo privado. Sem mudança no oráculo. Após consolidar, WIN1–4 211224.DLRu38ZY, 211225.n4JnpkBD, 211226.z0SYGuB2 e 211226.BFiDKLS3, SC1–4 211227.FkfVmdjA, 211230.B32hmTcl, 211231.7J3Kqh5O e 211232.DD5fLqky. Todos passaram.
