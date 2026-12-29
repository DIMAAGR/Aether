# AET-241 · Controles focais das bordas do Core

Plano inicial em [revisão por método](revisao_core_edges.md), revisão fce20bf4. Provas sintéticas em `tests.reconstrucao.core_edges.CoreEdges`, cada método em processo independente, rustc edição 2024 serial com diretório privado. Sem arquivos de usuário, cliente, processo convidado ou acesso à rede. Primeiro provocar falha da propriedade de custo em cada seletor, depois editar apenas o método indicado e repetir os mesmos seletores em Green e Refactor.

| Caso | Método de teste | Critério |
|---|---|---|
| R241-CEX1 | test_components | A área do vetor UTF-8 aceito é reutilizada. Erros de leitura, prefixo divergente e UTF-8 inválido inclusive de terceiros têm tratamento anterior. Ordem vínculo, dono, publicação. |
| R241-CEX2 | test_documents | Sem alocação fresca na recusa por excesso de um byte após validar vínculo e dono. Limite exato, vazio e erro de publicação preservados. |
| R241-CEX3 | test_release | Validação sem alocação fresca em quatro posições, u64 máximo, overflow, formas não canônicas, Unicode e quantidade de campos. Label e pânico preservados. |
| R241-CEX4 | test_base_path | Mesmo booleano da gramática prévia inclusive 64/65 bytes, Unicode, níveis, sufixo e separadores extremos. Sem vetor transitório. |
| R241-CEX5 | test_dispatch | Quatro combinações de features. Zero ou uma aquisição de argumentos pelo despachante. Ordem de eventos, modo ausente, inválido, prefixo parcial, argumentos não UTF-8 e cauda da janela preservados. |

O contador de novas alocações não conta realocações. O endereço observado no primeiro caso identifica a área do próprio objeto em memória, sem desreferenciar ponteiro antigo. Os dublês registram efeitos, sem provar integração. A reversão é local a cada método.

## Resultados de 29/12/2026

macOS 27.0 (26A428), rustc 1.100.1, Python 3.11.6. Uma chamada por seletor e estágio, em shell efêmero com umask 077. Evidência integral privada em `run-20261229-<ID>`. Substituir o último componente pelo nome de cada linha.

```sh
PYTHONDONTWRITEBYTECODE=1 ~/.local/share/aether-context-tools/bin/evidence-run nice -n 15 python3 -m unittest tests.reconstrucao.core_edges.CoreEdges.test_components
```

| Caso | Red, saída 1 | Green, saída 0 | Refactor, saída 0 |
|---|---|---|---|
| CEX1 | 021914.OhrSWoqc | 022022.o8BpdOyc | 022055.DwMIlMvm |
| CEX2 | 021918.9tCW3wWM | 022023.EUAELoHo | 022056.ywH9c9ho |
| CEX3 | 021938.awSBWFF5 | 022024.1mZxRMEi | 022057.TNyxbme9 |
| CEX4 | 021919.Cb2A1qX2 | 022024.zefbSSsH | 022057.dZ2nsCrj |
| CEX5 | 021919.y1oLOONl | 022025.DIQEVpUr | 022058.a8ODkuSP |

CEX3 teve dois registros instrumentais antes do Red aceito. O primeiro (021919.Ui6I0iBk) incluiu indevidamente o comentário de módulo no meio do piloto. O segundo (021929.JumFghF7) silenciou o diagnóstico da asserção posterior ao pânico esperado. Ajustei a extração das funções e a restauração do hook, sem mudar a expectativa.

Nos cinco Red aceitos a falha veio da propriedade de custo. CEX1 observou área diferente para o retorno. CEX2 contou uma alocação ao recusar o excesso. CEX3 acumulou 149 novas alocações e CEX4 acumulou 1.241 nas respectivas amostras. CEX5 parou na combinação de janela sem keystore com duas leituras extras na amostra. Em Green e Refactor cada seletor confirmou um teste, sem avisos. O primeiro retornou a mesma área, os outros quatro registraram zero excedente. O trabalho de mover bytes dentro da string e a montagem da saída final de label permanecem. O contador de argumentos mede somente o despachante, com modo e cauda sintéticos. A versão final usa split_once no caminho e rejeita separadores adicionais pelo alfabeto do componente. Em main a identificação da janela preserva a cauda original e o reconhecimento do cliente hospedado não antecipa a chamada a hosted::run.

Conferência de resultados via ctx_execute nos arquivos stderr.log e de escopo via daily git diff --stat. Sem execução de legado, Cargo, benchmark ou regressão integrada. Não extrapolar as amostras para latência de inicialização ou incidência de erro de quota no uso real.
