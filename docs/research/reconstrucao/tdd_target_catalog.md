# AET-242 e AET-253 · Isolamento da entrada manual

## Plano em 2da69784

`tools/architecture/focused.py:54–135` valida nomes e conjuntos de features, escolhe uma identidade e executa um teste exato. O alvo `test:reconstrucao` é aceito mas o Cargo ainda não possui tal declaração. A [matriz](matriz.md) prevê execução explícita. Adicionar `tests/reconstrucao/main.rs` sem misturar os pilotos Python, a ferramenta independente e as provas internas. Declarar `test = false` e `bench = false` com harness padrão. O [Cargo](https://doc.rust-lang.org/cargo/commands/cargo-test.html) permite selecionar o alvo com `--test`. [CARGO_BIN_EXE_aether](https://doc.rust-lang.org/cargo/reference/environment-variables.html) identifica o binário irmão sem depender do PATH. Evitar importar testes legados. Custo adicional de link sob demanda.

1. R242-CAT1. Conferir via TOML a inscrição manual, origem, harness e exclusão por padrão. O Red esperado é a ausência da declaração. Não contar uma falha genérica do compilador.
2. R242-CAT2 e CAT3. Comparar o catálogo terse do alvo e o registro com multiplicidade. Exigir uma declaração por nome, zero ignorados, nenhum benchmark, rejeitar catálogo vazio, nome estranho, ausente, duplicado, saída truncada ou formato desconhecido. Catalogar sem executar provas. Reaproveitar a validação de IDs e identidades de focused. Impedir a aceitação de uma lista de outro alvo ou de variantes condicionais sem uma associação explícita.
3. R242–253 com sufixo PUB. Controles de caracterização externos, independentes das montagens com dublês. Conferir inventário próprio, página e aridade, exposição de perfil na ajuda, recusa de previsão sem eco, causa de diagnóstico, identidade do registro, supervisão do binário irmão, recusa do Binder desconectado, limites de display, sinais, formatos de preferência e recusa de link. Conservar como caracterização o que já passar. Nenhuma concessão de autoridade, ativação de Gate ou escrita em configurações pessoais.
4. Manter a separação entre comparador diferencial, benchmark e contratos de integração. Um piloto sintético não substitui uma execução de referência ou medição. Os dois destinos reservados a esses executores exigem planejamento específico. Reverter alvo e registro em conjunto caso o catálogo não seja exclusivo. Sem mudança em Settings.
## Resultados · 29/12/2026

macOS 27.0 ARM64, Python 3.11.6, rustc 1.100.1. Recibos locais com prefixo run-20261229-. Em testes do controlador, `python3 -B -m unittest tests.reconstrucao.target_catalog.TargetCatalog.test_<método>`.

| Caso | Red | Green |
|---|---|---|
| R242-CAT1 manual | 042516.znbhbQbe, zero inscrições explícitas | 042543.keNtDJqf |
| R242-CAT2 inventory | 042516.D9DId0Ty, interface ausente | 042544.0pu5fsj5 |
| R242-CAT3 drift | 042516.dt2zAR4Z, interface ausente | 042544.KsZhlV1X |

A leitura de casos agora é única. A seleção individual permanece em select e a comparação pura em integration_catalog. Passaram também FOCAL 042544.8hyGiRWw, TOOL 042544.fB7achD0, NESTED 042544.VhIEWuy7 e CALL5 042544.2DIKQwYx. Em `cargo metadata --offline --locked --format-version=1 --no-deps` (042824.tYjf2GqH) o alvo consta com test desabilitado por padrão. Compilação explícita sem execução em 043430.mIkGKaFQ. SHA-256 82129aa269f54989f0e1cbcd02894f7776e2669d69bf9dede741a02bc639a74d em 043534.iHGjHvKu. Listas integrais e ignoradas em 043534.wKVURWOf e 043535.AVnyZHxb com `--list --format terse` e `--ignored --list --format terse`. A chamada `focused.integration_catalog(focused.CASES, total, ignored)` em 043542.p8gaQudR retornou 12, sem divergência.

Cada controle abaixo rodou sozinho com `CARGO_INCREMENTAL=0 CARGO_PROFILE_TEST_DEBUG=0 CARGO_BUILD_JOBS=1 CARGO_NET_OFFLINE=true nice -n 15 python3 -B tools/architecture/focused.py <ID>`. O recibo exige um único teste aprovado e nenhum diagnóstico fatal. São caracterizações positivas na primeira execução com o perfil padrão, sem alegar correção de comportamento prévio, tempo de execução, perfil detalhado ou referência Android.

| ID | Observação | Recibo |
|---|---|---|
| R242-PUB | binário irmão identificado fora do executável de teste | 043542.oJcZUpsE |
| R243-PUB | 16 KiB pelas duas fachadas e diagnóstico com aridade recusada | 043542.22iRDXAh |
| R244-PUB | ajuda sem armação de perfil no build padrão | 043542.hsZjeFdq |
| R245-PUB | duas grafias de profile-next recusadas sem eco de package | 043543.yecZA5Zs |
| R246-PUB | arquivo truncado e arquivo vazio válido, causas distintas | 043543.gUFuugyH |
| R247-PUB | identidade exata do registro, recusa de digest parcial | 043543.K8GKvCj3 |
| R248-PUB | supervisão de ajuda e erro de uso com separação de canais | 043543.qCxlTyK8 |
| R249-PUB | queda do broker não retorna visibilidade válida | 043544.BcD8Ls3Y |
| R250-PUB | limites em ambas as dimensões e densidade, sem janela | 043544.kUehOAAu |
| R251-PUB | nomes de sinais e falha de criação antes de obter um filho | 043544.sgbKkIKb |
| R252-PUB | normalização distinta de motor e proporção | 043544.DSfAu1lQ |
| R253-PUB | raiz direta sem manifesto e link com barra final, causas distintas | 043544.XztvoROW |
Depois da inclusão dos doze módulos, CAT1–3 passaram novamente em 043737.cTt3K8t0, 043737.wA8xUlYW e 043737.wh7jsb8D.
