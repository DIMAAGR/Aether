# AET-161 — Criar o Aether Studio.app

**Em andamento** · Interfaces administrativas · Depende de AET-160 · [ADR 091](../docs/decisions/decisoes.md#adr-091--aether-studio-em-rust-com-gpui) · [Arquitetura](../docs/architecture/interfaces.md)

## Critérios de aceite

- Quinze páginas do design implementadas sobre dados do checkout, sem valores fictícios nem botão inoperante sem motivo visível.
- User Mode e Developer Mode. Navegação por mouse, teclado, paleta e histórico. Tema claro, escuro e automático. Janela redimensionável.
- Instalar, abrir e testar somente pela CLI. Terceiros recusados pela AET-062.
- Fechar o Studio não encerra a sessão aberta por ele.
- Consumo em repouso medido por página.
- Capturas reais comparadas com o design.

## Desvios do design

| Design | Studio | Motivo |
| --- | --- | --- |
| "Demonstration data" no topo | "live", "local data", "reading" ou "paused" com a hora da leitura | Não há dado demonstrativo. |
| Colunas Inclusive e Exclusive em Benchmarks | Best e Spread | Os diários não separam tempo inclusivo de exclusivo por série. |
| Coluna Env em Applications | Ambiente no painel lateral | Cada aplicativo instalado tem um único ambiente próprio. |
| Resident e Uptime em Environments | Size e Used | Ambiente parado não tem processo. Os valores vivos ficam em Runtime. |
| Publish to site | Copy report | Não existe destino público. |
| Retained no QGK Inspector | Estado derivado dos eventos | Nenhum provedor publica retenção hoje. |
| Espaçamento de letras nos rótulos | Padrão da fonte | GPUI 0.3 não expõe esse ajuste. |
| Posição da busca varia por página | Fixa no centro | Evita que o campo salte ao navegar. |
| Seções do Settings | Acrescenta About | Versão, fontes e licenças. |

## Resultado

17/12/2026 · macOS 27 ARM64, Apple M3, 8 GB. O `.app` abre pelo Finder sobre o checkout principal, com o ícone fornecido pelo mantenedor. Capturas das quinze páginas em [evidencias/161](evidencias/161), comparadas lado a lado com o design.

### Consumo

[44 medições](evidencias/161/consumo.jsonl) de 15 s, uma página por processo, duas rodadas, com outras tarefas no Mac. Sem sessão viva, a maioria das medições do Studio ficou entre 0,01% e 0,24% de CPU, em geral com menos de 1 despertar por segundo, com 31 a 49 MB. Na TUI, até 0,3% de CPU e 7 a 10 MB. Cinco medições do Studio sem sessão passaram de 0,24% (0,54% a 3,96%) e não se repetiram na outra rodada da mesma página. Redesenho por passagem do ponteiro é hipótese, ainda sem confirmação. `measure.py` agora registra a entrada da pessoa para verificá-la. A página Logs filtrava e copiava até 6000 registros a cada redesenho. Agora reaproveita a lista até que os registros ou os filtros mudem. O efeito sobre os picos ainda não foi medido.

### Pendente

- Abrir o Counter pelo Studio e pela TUI num caso real e confirmar que fechar a interface mantém a sessão. Até aqui só o teste sem tela, com um `aether` falso, cobre isso.
  - Tentativa em 17/12/2026, às 20:10, com o Studio instalado em `/Applications`, sobre o checkout principal. O Studio iniciou `aether run dev.aether.probes.counter` em grupo de processos próprio. O runtime terminou em segundos com `RuntimeError invalid Core package cache decision`, e o Studio mostrou a falha numa notificação com o log `target/dashboard/studio-run-*.log`. O binário fora compilado a partir de alterações ainda sem commit no checkout. A suíte `m06 --only v6-public --only v6-temporary` de outra frente começou no mesmo minuto e mede o consumo do Studio. As duas execuções se sobrepuseram, então a causa da falha não está isolada. O critério continua sem verificação. Repetir com o checkout parado e um `aether` de revisão conhecida.
- Repetir um caso leve do executor pelo Studio.
- Repetir a medição de consumo com o registro de entrada.
- Rodar o teste PTY e a M00. Em 17/12/2026, depois do rebase sobre a 0.6.4+30, passaram os testes do Studio (19), do admin (35) e do dashboard (13 + 22), além do Clippy sem avisos e da formatação. Os testes de tela exigem `debug_assertions`, porque os nomes que procuram só existem com elas no GPUI 0.3. Em release, falham sem defeito do Studio.
- Novo rebase sobre a `main` e incremento de versão no merge, que depende de autorização.

## Segunda etapa · plano de 20/12/2026

Pedido do mantenedor: ferramenta de engenharia para uso diário. Escopo por página, sobre o modelo da [AET-160](160-modelo-administrativo.md).

- [x] S1. Captura e regressão visual fora da tela, com o renderizador Metal real (`src/capture.rs`). Não abre janela nem pede permissão.
- [x] S2. Contraste, hierarquia e densidade. Texto secundário com contraste mínimo de 4,5:1 nos dois temas.
- [x] S3. Gráficos com leitura do ponto sob o cursor.
- [x] S4. Overview com estado atual, progresso por subtarefa, testes por build e última falha.
- [x] S5. Runtime com árvore de processos dos três regimes.
- [x] S6. Launch Bench: comparação entre regimes, fases, histórico e amostras inválidas.
- [x] S7. Graphics: janelas, camadas, quadros e recusas.
- [x] S8. QGK Inspector com serviços publicados e usados.
- [x] S9. Diagnostics: falhas por causa, app e build, comparação entre sessões e relatório.
- [x] S10. Builds: evolução por build.
- [x] S11. Consumo em repouso medido de novo e comparado com a [primeira medição](#consumo).

### Resultado de 21/12/2026

Quando o `aether` do checkout não conhece `list apps`, Applications, Overview e a aba Apps da TUI avisam que o estado de instalação vem só dos arquivos. Isso ocorreu na prática com uma CLI compilada sem a feature `keystore`.

Dezessete páginas: Graphics e Diagnostics são novas, e Benchmarks passou a medir aberturas. [Capturas](evidencias/161/etapa2) feitas com o renderizador Metal, fora da tela, sobre o checkout principal. A de Benchmarks usa amostras sintéticas de um diretório temporário, porque nenhuma abertura foi medida neste checkout.

| Verificação | Resultado |
| --- | --- |
| Testes do Studio sem tela | 24 de 24 |
| Testes do modelo e da TUI | 69 e 28 + 27, com 3 ignorados na TUI |
| Clippy e formatação dos três crates | sem avisos |
| Contraste | texto com 4,5:1 e marcas de regime com 3:1 nos dois temas, em teste |
| Terminal real (PTY) | normal, compacto, inline, encerramento e atualização ao vivo |

#### Consumo em repouso

[Medições](evidencias/161/consumo-etapa2.jsonl) por página, uma por processo, janela de 10 a 12 s no Studio e de 60 s na TUI. Havia compilação e testes de outro agente no Mac, com carga de 5 a 10.

- **Studio.** Quinze das dezessete páginas ficaram entre 0,007% e 0,044% de CPU, com 28 a 36 MB. Tasks marcou 0,28% com entrada da pessoa no Mac e 0,03% nas duas repetições sem entrada.
- **Settings.** Havia uma regressão desta etapa: 0,9% a 1,5%, contra 0,16% a 0,24% na [primeira medição](#consumo). O timer de 2 s refazia a busca de sessões em todos os lotes, com 9,1 ms por leitura. Agora o timer relê só o que ele pode descobrir, em 0,43 ms, e quatro repetições ficaram entre 0,14% e 0,44%, duas delas gravadas no arquivo de medições. O mesmo corte vale para o ciclo de 1 s com sessão viva.
- **Applications.** A consulta à CLI, com cerca de 60 ms, deixou de se repetir a cada escrita do diário.
- **TUI.** 0,003% a 0,31% de CPU, com 6 a 13 MB. O despertar por segundo vem da vigia do terminal, incluída de propósito no build 62 para não deixar o painel órfão.

Consumo com sessão viva não foi medido nesta etapa.

#### M00 de 21/12/2026

**Não aprovada.** `tests/verify.sh` sobre `8ce0b035`, que reúne esta branch e a `quickcore/aet-169` em `2525cea2` com a formatação de `155bc7c6`. O `src` é idêntico ao do QuickCore com essa formatação.

| Etapa | Resultado | Evidência |
| --- | --- | --- |
| Formatação | falhou em dois arquivos do runtime, corrigida em `155bc7c6` | `run-20261221-081040.iCTTxZwa` |
| Fixtures e seis hashes de referência | conferem | `run-20261221-081100.dKnohWCM` |
| Clippy | sem avisos | `run-20261221-081108.T7ab8GkT` |
| Testes convencionais | 776 de 776 executados passaram, mas há 796 planejados | `run-20261221-081225.r4HJ38gc` |
| Receita Colab, 30 testes | passou, em execução separada | `run-20261221-081140.mXW1NshX` |
| Armazém de artefatos | passou, em execução separada | `run-20261221-081141.AK8h8gfh` |

`correctness.py` reprova quando há teste ignorado. São 20: 18 pedem capturas ou APKs locais, um pede bibliotecas do AppSearch e um é medição de custo. Mudar essa regra ou esses testes cabe ao dono do Core e, se enfraquecer a baseline, exige ADR.

#### M06 de 21/12/2026

**Não aprovado.** `aether test m06` sobre `0a7db960` (build 96), do início ao fim na mesma revisão. 41 casos aprovados, 3 reprovados e 2 bloqueados, em 429 s. Evidência `run-20261221-091026.LWvhI3M1`, lote fixado `m06/20261221-121026-7c524a3a82`. As falhas estão no runtime, que esta frente não altera, e foram entregues ao dono do Core.

| Caso | O que aconteceu | Causa |
| --- | --- | --- |
| `unit` | 872 passaram e um falhou, `changed_package_set_cannot_claim_reviewed_properties` | Confirmada. `1e6d8645` trocou os hashes do Tethering em `role_apex.lock` sem atualizar o hash revisado em `system_profile.rs`. Com isso `packages()` devolve `None` também em produção. A M00 usa as features padrão e não roda esse teste |
| `v6-input` | exceção não capturada em `AsyncTask #2` | A `AsyncTask` pede nice 10 para a própria thread e o runtime recusa com `SecurityException`. O 11 da mensagem é o TID. [Proposta ao mantenedor](evidencias/169/prioridade-thread.md#proposta-de-ampliação-nice-10-na-própria-thread-21122026). A mesma exceção aparece no lote de 19/12, que constava como aprovado |
| `v6-pixels-input`, `v6-metrics-input` | bloqueados | dependem de `v6-input` |
| `v6-temporary` | a instalação passou de 60 s e foi encerrada | Intermitente, causa aberta. Repetido duas vezes, passou em 81,5 s (`094555.uQd70Nd5`, com repouso do Mac no meio) e em 39,6 s (`095634.LQgaW97d`, com o repouso bloqueado) |

Os hashes só podem ser atualizados depois de rever os APKs com o teste da imagem fixada, como pede o comentário em `system_profile.rs`. As repetições não mudam o resultado do lote.

A regressão M06 não foi iniciada. Ela roda no checkout principal, que recebia commits de outro agente, e restavam 3,2 GB em disco. O último lote M06 ocupou 2,2 GB.
