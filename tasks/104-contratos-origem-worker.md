# AET-104 — Fixar a ABI e o ciclo de vida do worker

**Estado** — Concluída.

**Dependências** — Inventário da árvore de origem e ADR 017.

## Entrega do lote 1

Antes de mover código, fixar API, nomes do libtest, identidades dos insumos, layout de frames e destinos `bl` do driver release. Registrar separadamente o ciclo do worker (reserva, autorização, inscrição de sinais, stubs) e as falhas que terminam o filho.

## Critérios de conclusão e validação

A–D, mais o bootstrap Bionic do conjunto C. Capturar ABI e comportamento em ambos os perfis antes de comparar candidatos. Incluir nomes de símbolos e a estratégia TLV de produção. Se um alvo omitir o caminho pelo linker, usar o driver que realmente o alcança. Os dois contratos são verificáveis independentemente.

Executar e registrar os conjuntos aplicáveis do [plano A–F](../docs/research/architecture-migration.md#validações-reproduzíveis) e a [baseline M00](../docs/engineering/baseline-m00.md). O [mapa de responsabilidades](../docs/research/architecture-proposal.md#árvore-proposta-e-destinos) fixa as fronteiras.

## Unidade de rollback

Reverter a verificação de ligação e o registro de ciclo de vida de forma independente.

## Contrato de ligação de origem

O driver diferencial **release** mantém vivos os cinco destinos. Cada ponte tem uma lista exata de chamadas diretas, incluindo a saída de thread no caminho SVC. A continuação comum devolve o controle à pilha Darwin. O [oráculo versionado](evidencias/104-quadros-arm64.tsv) fixa, em ordem, nome do quadro, contagem de instruções, SHA-256 da desmontagem normalizada e destinos de `bl`. O digest conserva operandos e converte endereços de ramos locais em deslocamentos relativos ao início do quadro. A inspeção é específica à toolchain certificada. Conferir uma mudança de ferramenta antes de renovar a referência.

Para reproduzir em macOS ARM64, compilar nos dois perfis, identificar o executável emitido para o alvo e executar a verificação abaixo em cada um. O relatório de símbolos complementa os testes de argumentos, retorno, registradores, x18 e TLS. [Verificador](../tests/differential/host/worker_abi.py) · [Assinaturas e quadros](../docs/research/architecture-audit.md#a-ponte-estática-arm64--linux)

```sh
cargo test --locked --release --test differential --no-run --message-format=json
cargo test --locked --release --test differential --features jit-publication --no-run --message-format=json
python3 tests/differential/host/worker_abi.py "$driver" --expect tasks/evidencias/104-quadros-arm64.tsv
```

A origem convencional e a experimental reproduziram os cinco quadros (75, 73, 69, 22 e 16 instruções). Logs privados do coletor `run-20261206-220955.qhGvDk03` e `run-20261206-221000.mSZ5pbV2`. Os endereços absolutos pertencem a cada link.

## Vida dos recursos e resultados

| Ponto de saída do worker | Dono e efeito | Evidência |
| --- | --- | --- |
| Até a autorização inicial | `LoadedImage` retém a imagem e o provedor, `Reservation` possui a VM e o chamador mantém a pilha. A falha de preparo usa a limpeza dos donos. | Testes de carga parcial, importação, RELRO, proteção, liberação e ciclo init/fini nos dois perfis. |
| Entrada cooperativa da fixture | O chamador conserva as três reservas durante a chamada e verifica a liberação após o retorno. | Casos diferenciais de entrada de processo e oráculo de regiões. |
| Publicação no perfil Linux | O mapa importa páginas emprestadas, registra as faixas de sinais e instala SP. A instalação RX de arquivos e a reserva dos stubs têm donos distintos. A sequência pode falhar após uma inscrição. O chamador dedicado encerra o filho ao propagar o erro, sem reutilizar a sessão. | Ordem conferida nos pontos de [publicação](../src/subsystems/linux/mod.rs) e [composição](../src/subsystems/execution/process/mod.rs). Recuperação após falha parcial permanece fora do perfil e não foi simulada. |
| Fim da thread, do processo ou timeout | O caminho de thread restaura o frame Darwin antes da retirada da pilha. `Attachment` encerra o vínculo e a pinagem. `exit_group` encerra o worker; em timeout o pai encerra e recolhe o filho. O fim do processo recolhe a VM residual. | Bionic retornou 40 em ambas as estratégias durante 11 rodadas. Testes de clone/futex, sinais e timeout e 11 controles de segurança no diferencial. |

A superfície pública de origem está em `src/lib.rs` na revisão `577c10c`. Os consumidores incluem o binário, integrações, `comparator` e o alvo Cargo explícito `differential`. As duas listagens de libtest e os três fluxos da CLI ficam em `target/quickcore/origem`. A opção `--list` enumerou 133 casos convencionais e 139 na variante JIT. Séries brutas de comandos e fluxos ficam em `~/.local/share/aether-context-tools/logs/<execução>/`. A máscara do chamador foi restaurada apenas no subprocesso observado.

| Prova executada no código de origem | Resultado | Execução local |
| --- | --- | --- |
| fmt, Clippy nos dois perfis, check de todos os alvos/features, testes convencionais e com JIT | 133/133 e 139/139. M00 e receita ART 30/30. APK de referência `f919a1b7e6ec7fbe6dbcf73ba92749a355613a14263fae2433eac27bf14b6154`. | `run-20261206-220901.XsvR8nWF`, `run-20261206-220859.BUljWYib` |
| Diferencial macOS arm64 / Android API 35, 16 KiB, ambos os perfis | 72 classificações esperadas por perfil, 61 equivalentes, dez diferenças conhecidas e uma divergência. Controles de segurança 11/11. | `run-20261206-220901.XsvR8nWF`, `run-20261206-221138.MMwncf5F` |
| TLS, bootstrap e benchmark ARM64 release | As cinco estratégias TLS concordaram com o Android. Controle nativo AET-042 em 40 rodadas, mediana da vazão ELF/Mach-O de 100,02%, p05–p95 de 98,70–101,25%. | `run-20261206-221007.pia97T39`, `run-20261206-221014.UAz4pyEQ`, `run-20261206-221014.nKOFygB1` |
| APEX high heap e publicação opt-in AET-103 | Export 0004 original, retorno/exceção, roots, barreiras, GC e recuperação dos 64 MiB conferidos. A primeira tentativa encontrou a fixture DEX de referência ausente. Regenerar os controles no AVD dedicado permitiu completar a comparação. AET-103 executou os dois perfis de publicação. | `run-20261206-221018.8q5uEFJq` (insumo ausente), `run-20261206-221103.agekrKEM` (referência), `run-20261206-221113.yNxWYFFz`, `run-20261206-221139.mjwtaAxz` |

Para os movimentos físicos, conservar o oráculo histórico de 95% da AET-042, a identidade do payload, os cinco quadros e os resultados funcionais. Comparar a distribuição pareada ELF/Mach-O e as amostras de TLS/Bionic. Tempos com dispersão incompatível exigem repetição intercalada antes de atribuir uma mudança ao rename. Os tempos da publicação são auxiliares, com trilhas independentes de correção e segurança.
