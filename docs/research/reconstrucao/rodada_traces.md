# AET-241 · Aether Traces · abertura e filtros

## Investigação e plano antes da edição

Base 1f1dd986. GitNexus 2f965ade sem delta em interfaces/traces. Consultas context e impact pelos UIDs Swift, complementadas pela fonte via Context Mode. O grafo indica 5 e 7 impactos para open e filter (baixo), zero para matches, embora o predicado seja chamado na closure Swift. Os números são limites do grafo. As frequências abaixo são estruturais.

- `Browser.open` (Capture.swift 195–220). Lista, escolha de arquivo e onOpenURL iniciam uma leitura por URL de arquivo. A fila serial executa o leitor, MainActor controla seleção e UUID impede publicação tardia. Limpar errorsOnly e query dispara dois filtros sem captura, com publicação vazia duplicada. Preservar reabertura da mesma URL, fila, erro e descarte tardio. Limpar a lista uma vez. Medir leitura incluindo processo, pipe e decodificação dentro da fila, sem tempo de espera por despacho.
- `Browser.filter` (222–234). Cada edição, alteração de ordem ou toggle e cada leitura bem-sucedida percorre n linhas, ordena k resultados em O(k log k) quando solicitado e verifica seleção em O(k). Capturar valores publicados uma vez, evitar a passagem pelo predicado na consulta vazia, dispensar recálculo para entradas iguais e verificar a seleção pelas mesmas condições em custo independente de k. Preservar índices originais, empates, seleção e ordem. Medir filtro completo no MainActor.
- `Span.matches` (19–22). Até n chamadas por filtro. Array opcional, compactMap e conversões de PID e thread antecipadas por linha em busca textual. Preservar busca localizada nos seis campos em curto-circuito e ausência de campos opcionais. Sem log ou relógio por linha.

Os tempos pertencem à UI macOS. Usar intervalos de Instruments sem metadados de arquivo, consulta ou captura, condicionados a observador habilitado. Sem escrita no fluxo observado. A ordenação de apresentação por índices e a publicação SwiftUI não possuem consumidor Rust comum. Reavaliar o custo do filtro síncrono com capturas grandes antes de introduzir nova fila, atraso ou cancelamento. Sem expansão de Core, QGK ou Settings.

TDD focal com JSON sintético em memória e contagem de publicações Combine. Cobrir campos opcionais, IDs, empates, erros, seleção e abertura sem carregar dados pessoais. Compilar o app Swift em separado. Reversão limitada a este recorte. Não instalar ou iniciar bateria.

## Resultado focal

| Indicador | Evidência local |
| --- | --- |
| Revisão individual | 2 métodos contíguos e 1 predicado relacionado examinados. Sem antecipar cobertura da fila Rust. |
| Custo computacional | Busca por campo em curto-circuito. Lista sem filtro construída diretamente a partir dos índices. Para seleção válida, no máximo uma nova avaliação do predicado, dispensando busca linear adicional por índice. Sem estimativa de ganho temporal. |
| Duplicação | Três atribuições idênticas passam de 3 a 0 publicações de visible. Abertura com dois filtros ativos e resultado visível passa de 2 a 1. Não mede todas as notificações SwiftUI. |
| Core | 0 transferências. Projeção de apresentação e coordenação da janela ficam com o app. |
| QGK | 0 alterações de protocolo ou registro. |
| Consumidores | 0 migrações entre subsistemas. A lista e os controles conservam o mesmo Browser. |
| Observabilidade | 2 intervalos em dev.aether.traces, categoria Viewer. Read capture e Filter capture usam o mesmo medidor privado. Desabilitado, há uma consulta isEnabled por operação, sem criar ID ou formatar dados. Habilitado, um ID e um par de eventos, inclusive na saída por erro. Sem emissão por linha. A duração do filtro inclui publicação, exclui renderização posterior. |
| Validação | Teste focal vermelho e verde, compilação Swift otimizada e git diff --check. Sem benchmark, coleta no Instruments, execução do leitor externo no teste, validação visual, regressão integral ou M00. |

Evidências do evidence-run de 30/12/2026 em macOS 27.0, Apple Swift 6.4, arm64, alvo macOS 14. `140747.gpZRdkuZ` falhou conforme esperado (3, 2). `140841.pKeZMOcA` passou (0, 1), com busca localizada, campos ausentes, quatro ordens, seleção, lista vazia e erros. O teste verifica a limpeza síncrona na abertura de /dev/null, sem depender do resultado assíncrono. `140851.iQf8fhaU` compilou todas as fontes do visualizador, sem instalar. GitNexus detect_changes apontou risco baixo em um arquivo rastreado e nenhum impacto resolvido. O teste novo e esta nota ainda não integravam o índice. Revisão independente e reindexação pendentes.

Reprodução a partir da raiz, com diretório de saída privado e coleta por evidence-run.

```sh
mkdir -p target/traces-build
out=$(mktemp -d target/traces-build/filter.XXXXXXXX)
run="$HOME/.local/share/aether-context-tools/bin/evidence-run"
"$run" xcrun swiftc -swift-version 5 -target arm64-apple-macos14.0 -parse-as-library -O interfaces/traces/Sources/Capture.swift interfaces/traces/Tests/filter.swift -o "$out/check" && "$run" "$out/check"
"$run" xcrun swiftc -swift-version 5 -target arm64-apple-macos14.0 -parse-as-library -O interfaces/traces/Sources/*.swift -o "$out/aether-traces"
```
