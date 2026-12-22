# AET-082 — Compor ambientes descartáveis, reutilizáveis e persistentes

**Estado** — Concluída em 22/12/2026.  
**Dependências** — [AET-030](030-inicializacao-sessao.md).  
**Marco** — [M07 · Instalação e navegação local](../docs/roadmap/roadmap.md#provas-incrementais)

## Objetivo

Separar a sessão da raiz de dados do app. A mesma composição precisa funcionar com ambiente descartável, reutilizável ou persistente, para o app rodar sem instalação quando o contexto permitir.

## Contexto

O [ADR 010](../docs/decisions/decisoes.md#adr-010--modos-de-uso-sobre-um-único-runtime) exige que o runtime não dependa do container. A automação precisa de ambientes descartáveis, e o desenvolvimento, de reutilizáveis.

## Escopo

- **Tipo de ambiente** passado explicitamente à sessão da [AET-030](030-inicializacao-sessao.md).
- **Descartável:** apagado ao fim e em qualquer encerramento, por limpeza no supervisor ou na próxima inicialização.
- **Reutilizável:** nomeado e reaproveitado entre sessões.
- **Persistente:** apenas a interface que a [AET-076](076-execucao-instalada.md) usará.
- **Comando:** `aether run app.apk [--env <nome> | --ephemeral]`.

## Fora de escopo

Container AET, reaproveitamento de sessões quentes ([AET-044](044-ativacao-e-cache.md)) e ADB.

## Critérios de aceitação

- [x] A fixture roda em ambiente descartável, e nada resta no disco depois da saída normal, de um crash e de um timeout.
- [x] Em ambiente reutilizável, o dado gravado persiste entre duas sessões. Um reset por ambiente o remove ([AET-046](046-logs-reset-e-estados.md)).
- [x] Dois ambientes simultâneos do mesmo app não compartilham dados.

## Estratégia de testes

Integração headless. Verificação do disco antes e depois. Encerramentos forçados.

## Riscos

Limpeza após `SIGKILL` depende da recuperação na próxima inicialização ([QGK §15](../docs/architecture/qgk.md#15-evidências-encontradas-no-código)).

## Limitações

Isolamento real entre ambientes depende da [AET-039](039-identidade-e-isolamento-ipc.md).

## Referências

[Aplicativos e modos de uso](../docs/architecture/aplicativos.md)

## Entrega · 22/12/2026

**Decisões**

- **Ambiente explícito.** A sessão recebe `Environment` (instalado, nomeado ou descartável). Sem opção, um arquivo APK é descartável e um app instalado usa os próprios dados. `--ephemeral` também aceita um app instalado.
- **Nomeado.** `~/Library/Application Support/Aether/Environments/<nome>/<pacote>`. Nome com 1 a 64 letras minúsculas, números, `-` ou `_`. Guarda os dados de um APK exato. Outro APK do mesmo pacote é recusado com indicação de `aether env reset`.
- **Comandos.** `aether env list`, `aether env reset [--yes] <nome>` e `aether stop <app> [--env <nome>]`. O reset exige as travas de todos os apps do ambiente.
- **Encerramento em ordem.** A sessão abre um FIFO privado na pasta que ela já trava. O `stop`, SIGINT, SIGHUP e SIGTERM chegam por ele e pedem à janela o fechamento normal, com limite de 10 segundos. Um segundo sinal encerra na hora. O launcher do Dock usa o mesmo caminho.
- **Restos.** As pastas de trabalho têm trava do dono. Toda sessão apaga as que não têm dono e têm mais de 5 segundos, inclusive as que uma sessão morta deixou.

**Defeito corrigido.** Com a CLI morta, o `servicemanager` ficava em laço, com 100% de CPU, porque repete a leitura quando o driver falha. O worker agora sai quando o canal cai e o supervisor já não existe.

**Limite conhecido.** Uma CLI anterior a esta entrega não trava o `.scratch` dela. Não abrir sessões das duas versões na mesma árvore.

**Provas.** `python3 tests/differential/environment_campaign.py [caso...]`, com a [State Probe](../tests/fixtures/state-probe), que conta as próprias aberturas em dados privados. macOS ARM64, CLI release com auditoria, lotes 20261222-082957-d8976ae6f9 e 20261222-083218-b23ee51d42.

| Caso | Observado |
|---|---|
| Saída normal, SIGTERM e SIGINT | Saída 0, nenhum arquivo e nenhum processo |
| Crash, com SIGKILL no processo do app | Saída 3, nenhum arquivo e nenhum processo |
| Timeout, com o app parado por SIGSTOP | Saída 3 em 6,4 s, nenhum arquivo e nenhum processo |
| SIGKILL na CLI | Nenhum processo. A sessão seguinte apagou as pastas |
| Nomeado | Aberturas 1 e 2. Reset e segunda sessão recusados com o app aberto. Após o reset, volta a 1 |
| Dois ambientes ao mesmo tempo | 1 e 1, depois 3 e 2. Fechar um não fechou o outro |

Suíte unitária 1004/1004, Clippy sem avisos. M00 não executada. Desempenho não medido.

### Repetição com o build da AET-135 · 22/12/2026

`environment_campaign.py` 11/11 (fixtures e dez casos), lote `suites/aet082/20261222-152913-864e126bab`, evidência `run-20261222-122912.TaoHGtpW`. O caso `debug-run` abre com a linha de `runtime.cpp` trazida da `main` em `618ef85a` e a biblioteca visual reconstruída com o mesmo resumo.
