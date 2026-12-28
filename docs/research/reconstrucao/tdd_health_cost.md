# AET-165 · R165-09 · Contagem local do observador

Plano em f843702d, antes do corte. [Desenho de custo](revisao_gate_overhead.md). Usar o piloto rustc de selecao em diretório temporário, sem Cargo, sem libtest, sem editar produto. Extrair Health e Observed, a codificação do parcel e a emissão no journal. Dublês para peers, energia e destino em memória. Reproduzir os sete passos de exercise_notifications. Conferir trabalho do dono incluindo bytes e ordem dos callbacks e descarte das notificações.

- R165-COST1 compara entrega direta e observada. Esperar 0/8 amostras, 0/7 escritas e os bytes exatos da fixture para valores fixos.
- R165-COST2 introduz uma amostra redundante apenas na cópia. O mesmo verificador precisa apontar exatamente uma amostra extra mesmo que a entrega permaneça idêntica. Primeiro provar a insuficiência de observar apenas o sink.

Sem relógio, números de desempenho ou reconfiguração do runtime. A prova de processo, descritores reais, consumo de CPU, alocações, latência e intervalos de confiança continua na matriz de fase 4.


## Resultado e limites

O [piloto](../../../tests/reconstrucao/health_cost.py) usa `selecao.pilot` para compilar um programa Rust 2024 em diretório temporário privado. `instrument` copia os métodos de `health/mod.rs`, `inspection.rs`, o codec `binder/wire.rs`, `health/info.rs`, os tipos de energia, a construção da chamada de `reconstrucao_health.rs::call` e `gate_trace.rs::emit`. `insert_after` exige âncora única, evitando um verde por sonda ausente. Os testes antigos não são executados. Nenhuma mudança no produto, flags, CLI ou Settings.

`exercise` recebe o próprio Health ou Observed. Registra 7 e 8, entrega mortes de 7, 7 e 8, registra 9 e remove 9 explicitamente. As respostas de registro e remoção têm status zero. O dublê de energia constante conta três leituras, duas aquisições e duas liberações antes do descarte do serviço. Drenar energia durante a inspeção reprovaria o piloto. Os peers recebem três registros, três desligamentos com a causa esperada e três entregas ordenadas 7, 8 e 9. A igualdade de Work exige também os mesmos bytes por destinatário. Não existe sink na rota direta. Antes de instalar Observed, o contador de amostras e o journal estão zerados.

Na rota observada a sonda passa por `Observation::sample` na criação e uma vez por operação, inclusive na segunda morte de 7. O sink só roda sete vezes. Cada `emit` chama o Writer de destino uma vez. O PID 42 e a sequência sintética 7 a 13 permitem comparar todos os bytes com [health.jsonl](../../../tests/reconstrucao/fixtures/health.jsonl). A contagem de 1.705 bytes vale para essa fixture. Não há syscall medida, arquivo do usuário, autorização de processo real, libnotify, transporte Binder ou clock de produção. A prova local começa na entrega ao serviço. Por isso não detectaria um desvio anterior na seleção do worker.

## Ciclo focal

macOS 27.0 arm64, Python 3.11.6, rustc 1.100.1 (20ddd0171). Registros locais com prefixo `run-20261228-`. Reproduzir cada caso separadamente na raiz.

```sh
~/.local/share/aether-context-tools/bin/evidence-run python3 -B -m unittest tests.reconstrucao.health_cost.HealthCost.test_owner_parity
~/.local/share/aether-context-tools/bin/evidence-run python3 -B -m unittest tests.reconstrucao.health_cost.HealthCost.test_extra_sample_rejected
```

| ID | Red (1) | Green (0) | Refactor (0) |
|---|---|---|---|
| R165-COST1 | 200603.nWShm7Xw | 200615.7rbQHRki | 200629.RRkjaCCj |
| R165-COST2 | 200605.LxDDarUW | 200616.LMg3sIeo | 200631.XuZSSB4f |

Red contou apenas callbacks e atribuiu sete amostras a ambos. Falhou por diferença −1 contra 0 e +1 esperados. Green moveu a sonda para a entrada real da amostragem. A cópia comum apresentou oito, a cópia alterada apresentou nove, com os mesmos sete writes e bytes e trabalho do dono. Refactor centralizou a inserção e explicitou `check_samples`, cujo resultado precisa ser Ok(()) no primeiro caso e Err(9) no segundo. Um erro genérico de compilação ou execução não satisfaz o controle. Cada execução final registrou um único teste aprovado. Nenhum tempo da ferramenta entra na estimativa de custo.
