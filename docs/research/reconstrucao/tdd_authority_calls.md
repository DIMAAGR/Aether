# AET-249 · custos da autoridade de Activity

Plano em 6a5059db antes da edição. Métodos de [autoridade](revisao_authority_calls.md) extraídos no piloto privado `tests.reconstrucao.authority_calls.AuthorityCalls`. Somente dados sintéticos locais, dublês de parcelas de entrada, sem Binder, diretórios ou convidado reais. Medir alocações novas, chamadas de cálculo e visitas, sem inferência de tempo.

1. R249-ACX1 test_window. CursorWindow sobre Writer real pré-reservado. Conferir bytes e alinhamento contra oráculo independente, inclusive texto Unicode, inteiro, real, nulo, tamanho exato, excesso tardio e próxima janela. Até uma medição por linha na abertura e nenhum buffer fresco para a janela.
2. R249-ACX2 test_last_intent. Parsing de 64 entradas obrigatórias e nulas, última posição, prefixo implícito, pacote e ordem de erros antes de usar a chave. Nenhum vetor de Intents para NO_CREATE.
3. R249-ACX3 test_thresholds. Oráculo de flags e limites não ordenados. Nenhuma comparação de limites em densidade isolada e nenhum eixo inalterado em mudança de altura.
4. R249-ACX4 test_components. Validar todos os componentes antes da primeira operação, rejeitar vizinhos e componentes ambíguos. Conferir ordem dos passos e falhas com dublê. Sem materialização de vetor de componentes.

Reverter individualmente se divergir esquema, ordem das recusas ou ciclo de vida. Não alterar autorizações, seleção de usuário ou suporte Android.

## Execução focal

macOS 27.0 arm64, Python 3.11.6, rustc 1.100.1 edição 2024. Cada execução individual por nome substituindo NOME na raiz, um compilador por vez. Prefixo dos logs locais `run-20261229-`. Red com saída 1 pela asserção de custo após controles funcionais. Green e Refactor com saída 0 em cada caso.

```sh
~/.local/share/aether-context-tools/bin/evidence-run /bin/sh -c 'umask "$1"; shift; exec "$@"' sh "$(umask)" env CARGO_BUILD_JOBS=1 CARGO_NET_OFFLINE=true nice -n 15 python3 -B -m unittest tests.reconstrucao.authority_calls.AuthorityCalls.test_NOME
```

ID | NOME | Red | Green | Refactor
---|---|---|---|---
R249-ACX1 | window | 020119.9gN6wYWH | 020154.8wxiHGAI | 020222.oyseUc5h
R249-ACX2 | last_intent | 020121.eq25xxTc | 020156.y7POMW9x | 020223.Ntp7Vsib
R249-ACX3 | thresholds | 020122.sG5KwME8 | 020157.dOJH31Sf | 020224.TnnyfgcI
R249-ACX4 | components | 020123.SYQQpWq4 | 020157.fEPDa0vQ | 020225.1J3xmZrE

* ACX1. Para linha heterogênea e saída pré-reservada, duas alocações frescas e três cálculos de room passaram a zero e um. O cabeçalho de Binder é um dublê. Writer e serialização da janela são reais. O controle adicional em Refactor exige prefixo sem pular uma linha grande para acomodar a próxima menor.
* ACX2. Uma alocação fresca passou a zero no NO_CREATE com 64 posições. Reader e Intent sintéticos isolam o contêiner. O custo real de interpretar cada Intent e copiar o último para envio permanece.
* ACX3. Dezesseis comparações de limites em cada cenário passaram a zero para densidade e quatro para mudança só na altura além da densidade. Inclui 144 pares de tamanhos, cortes repetidos e não ordenados, sem bucket, direção, redução e mudança de proporção.
* ACX4. Uma alocação fresca passou a zero na validação do caminho aceito. A prova de ordem usa dublês de abertura e criação fora do intervalo de contagem. Valida Unicode, barras finais, ausência de efeitos em rejeições e interrupção após erro.

FRESH_COUNTER conta novas alocações e exclui realocações. As contagens não medem latência, custo do alocador do produto ou integração. Sem Cargo, teste legado, Binder real ou execução Android. Não há nova opção de Settings. Na revisão final foram explicitadas as invariantes no código. O resumo de Git usou daily e a pesquisa e o processamento de fontes, diferenças e 12 logs usaram Context Mode. Leituras diretas de trechos para edição exata. Git diff --check sem erros. A conferência de estilo de sizes.rs acusa as mesmas 13 linhas adicionadas pelo formatador antes e depois, sem mudança nova no resultado de formatação. Os outros três arquivos não apresentaram divergência de estilo. Sincronização e diário a cargo da coordenação.
