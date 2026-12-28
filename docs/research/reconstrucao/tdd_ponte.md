# AET-244 e AET-245 · Da reserva à medição

28/12/2026 · d2e6c1cf, macOS 27.0 Apple Silicon, rustc 1.100.1. Os casos são próprios e independentes, sem emulador nem abertura de aplicativo. Conferir também [produtor](tdd_produtor.md), [relógio](tdd_relogio.md), [expiração](tdd_boot.md) e [captura](tdd_sessao_perfil.md). Ordem no Core:

1. A composição recebe o diretório administrativo privado e a função que verifica os fatos atuais sob o lock. A reserva usa o boot e os dois relógios reais. Ausência não cria o coletor. Uma tentativa sem autorização não consome a reserva.
2. Após consumo bem-sucedido, criar Capture com limites explícitos. O identificador do boot não entra no Context. O identificador da sessão no relatório é de correlação, sem poder de autorização.
3. Observar um trecho na thread da abertura. Os pontos existentes timed, timed_bytes e mark usam o produtor do trecho. O escopo ativo tem precedência sobre o gravador v1. Dentro dele não ligar o gravador em paralelo. A origem inclui arquivo e linha do chamador. Sem escopo, o gravador v1 e seus consumidores mantêm o contrato.
4. Retirar o produtor local ao sair, inclusive em unwind. Somente depois fechar a coleta. Se houver produtor retido, a revogação impede emissões posteriores e o relatório sinaliza fragmentação.

## Testes pontuais

Cada sufixo corresponde a `run-20261228-*`. Em Cargo, rodar com o coletor `python3 -B tools/architecture/focused.py ID`, um ID por vez. Para as conferências finais usamos o binário da biblioteca `9dc9e1095c7c44fd` de 165642.pcBHZ4Dd, com `--exact NOME --nocapture`. Os nomes e features estão em [cases.tsv](../../../tests/reconstrucao/cases.tsv). Cada seleção teve um teste, zero falhas e 1.514 filtrados. Red saiu com 101. Green e Refactor com zero.

| ID | Red observado | Green | Refactor ou conferência final |
|---|---|---|---|
| P244-ROUTE | 165235.wvfzPUWF, zero de três chamadas entregues ao pai | 165249.8mjfMqDW | 165642.qvTaqgEo, 165707.DccVemMK |
| P244-14 | 165336.bzwKPHN2, zero de dois eventos no relatório | 165434.ISDYFHCp | 165707.qTk9CZw0 |
| P245-CLAIM | 165530.XwCjskRl, ausência indistinta de uma negativa | 165600.idzepE2N | 165642.pcBHZ4Dd |
| P244-12 e P244-13 | [Produtor retido e revogação](tdd_produtor.md) | Mesmo relato | 165707.ZhhJbSKz, 165707.9dvyY1xs |
| R244-T1 | [Conversão fora da faixa](tdd_relogio.md) | Mesmo relato | 165707.h5F6JGr7 |

P244-ROUTE usa um módulo stages importado por path via rustc --test com feature telemetry, relógios v1 que entram em pânico se consultados e um observador em memória. O pânico explícito `stop test scope` é o controle negativo capturado com catch_unwind. A asserção posterior exige restauração e isolamento entre threads. P244-14 observa o próprio módulo do produto e verifica a preservação do retorno Err, da contagem de chamadas, dos bytes, do pai e da retirada do observador. P245-CLAIM cria uma raiz temporária privada e injeta o resultado da autorização. O teste inclui o host real, mas não autentica um aplicativo real. O último build emitiu 11 avisos.

**Limites.** O armazenamento, seleção de alvo e a autoridade das interfaces permanecem em integração. Não publicar dados brutos de autenticação ou aceitar nome de arquivo do convidado. A coleta não é ativada automaticamente, e ainda não há evidência de overhead. Um build com a feature consulta o estado local da thread nos pontos instrumentados. Confirmar custo com o lote aprovado. Para reverter, desacoplar a composição e manter o escritor v1, retirar a reserva antes de voltar de versão.
