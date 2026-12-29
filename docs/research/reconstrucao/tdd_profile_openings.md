# Ordenação e comparação de aberturas

[AET-244](../../../tasks/244-perfil-hierarquico.md) · [AET-245](../../../tasks/245-perfil-controles.md) · 29/12/2026 · sobre `be2f97b1`, sem commit.

## Contrato

`tools/profile/openings.py` lê o JSON v2 agregado ou detalhado. Ordena por total, próprio, caminho crítico, maior latência ou chamadas, com desconhecidos no fim e desempate pelo nome. Com dois relatórios lista regressões, melhorias, métodos novos, ausentes e desconhecidos.

- A chave da comparação é nome e arquivo. A linha muda entre builds. Pontos de mesmo nome no mesmo arquivo são somados.
- Valor ausente é `?` ou `null`. Se faltar em um lado, o método é desconhecido, sem regressão.
- Um relatório com perda, expiração, descarte ou fragmentação não permite chamar nada de regressão.
- A tabela usa microssegundos. O JSON conserva os inteiros recebidos.
- Versão diferente, campo inválido ou nome fora do alfabeto do exportador é recusado sem repetir caminho ou conteúdo.

Um par de aberturas não é benchmark. A lista mostra diferença observada, sem significância.

`opening.rs` recusa cada opção com um motivo próprio que a nomeia, antes de abrir o app e sem repetir valores. `--trace`, `--profile-scope` e `--profile-min-duration` passaram a ser atendidas em [seleção do perfil](tdd_profile_selection.md).

## Alternativas rejeitadas

- Um verbo na CLI exige `cli/mod.rs`, de outra frente, e expor o leitor JSON da biblioteca ao binário. Deixar o módulo sem chamador criaria código morto.
- Estender `stages.py` misturaria dois formatos. Ele lê sessões v1 e conta etapa ausente como zero.

## Provas

| Caso | Red | Green | Após refatoração |
|---|---|---|---|
| RFSL1 recusas nomeadas | XSoP4MFu | fcouovBL | h28Th11F |
| OPEN1 ordem | 58XEXdUv | DzDkEjIe | 0XsgDV0l |
| OPEN2 eventos | oRXWuxew | QitKveTC | xzUiEIft |
| OPEN3 comparação | jfouG78o | UNw1XKon | BME8Str7 |
| OPEN4 captura parcial | TAZcRVqs | uVJVvB5X | JYR8rT56 |
| OPEN5 entradas recusadas | bW069Mt4 | VdzEUy7z | wA5L44xf |
| OPEN6 exportador real | – | 4l8rkqio | 5T29htCq |

O Red de OPEN1–5 é a ferramenta ausente. OPEN1 falhou uma vez (Vqow3nlQ) por um seletor de linha errado no próprio caso novo, corrigido antes do Green. OPEN6 foi acrescentado depois da ferramenta, como controle de integração, e não teve Red.

Limite: a ferramenta depende do checkout. Reversão: remover o arquivo e a seção do README de `tools/profile`.
