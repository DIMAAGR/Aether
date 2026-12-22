# Interfaces administrativas

O Aether tem três interfaces administrativas sobre o mesmo runtime. A CLI abre sessões e executa. A TUI `aether dashboard` e o Aether Studio.app observam e pedem operações à CLI. Fechar uma interface não encerra sessão alguma. [ADR 090](../decisions/decisoes.md#adr-090--modelo-administrativo-compartilhado) · [ADR 091](../decisions/decisoes.md#adr-091--aether-studio-em-rust-com-gpui)

## Camadas

```mermaid
flowchart LR
    subgraph arquivos[Fontes no checkout]
        S[activation.jsonl, regime.json e logs da sessão]
        B[resultados do --bench guardados pela interface]
        E[events.jsonl e results.jsonl do executor]
        T[tarefas, marcos, ADRs, evidências e Git]
    end
    subgraph admin[interfaces/admin]
        M[leitores, estados e medidas]
        W[watch por kqueue]
        A[actions]
    end
    TUI[tests/support/dashboard · Ratatui]
    STU[interfaces/studio · GPUI]
    CLI[aether]
    S --> M
    B --> M
    H[árvore de processos do host] --> M
    CLI -->|list apps --json| M
    E --> M
    T --> M
    W --> TUI
    W --> STU
    M --> TUI
    M --> STU
    TUI --> A
    STU --> A
    A -->|processo filho independente| CLI
    CLI --> S
```

| Parte | Dono de | Não faz |
| --- | --- | --- |
| [interfaces/admin](../../interfaces/admin) | Leitura dos diários, dos três regimes, do `--bench`, dos serviços Binder, das janelas e das falhas. Estados derivados, séries, aplicativos, quadro, builds, documentos, uso dos processos e montagem dos comandos. | Não desenha, não decide admissão e não abre sessão sozinho. |
| [interfaces/studio](../../interfaces/studio) | Janela, páginas, componentes visuais, preferências e coletores por página. | Não lê formato do runtime por conta própria. |
| [tests/support/dashboard](../../tests/support/dashboard) | Terminal, abas, paleta de comandos e saída textual. | Idem. |

As dependências apontam das interfaces para `interfaces/admin`. O runtime não depende de nenhuma delas. O crate administrativo reutiliza `src/release.rs` para formatar a versão e nada mais da biblioteca.

## Aquisição sob demanda

As regras do [QGK](qgk.md) valem para a própria interface. Cada página ou aba declara suas fontes. Abrir a página adquire, sair libera os registros grandes, os timers e as filas do kernel.

- Arquivos acordam a interface por kqueue. Em repouso não há timer, exceto na página Settings do Studio, que mede o próprio processo a cada 2 s, e na Overview da TUI, que lê o host a cada 15 s.
- O timer relê apenas o que nenhum arquivo anuncia: fim de processo, uso e logs de sessão viva. Procurar sessões novas, consultar a CLI e reler o quadro dependem de aviso de arquivo.
- O uso de CPU e memória dos workers é amostrado a cada 1 s, somente com sessão viva e página que o mostra. Nas demais, uma verificação a cada 5 s percebe workers que morreram sem escrever no diário. Janela escondida pausa a coleta.
- Threads são listadas apenas para o processo expandido.
- Logs leem o último 1 MiB de cada arquivo e mantêm o número correto da linha.
- A primeira leitura aparece como leitura em curso. Lista vazia significa ausência verificada.

## Origem de cada valor

| Tela | Fonte |
| --- | --- |
| Overview | Sessões, última medição de abertura por regime, falhas por causa, lote, quadro com subtarefas, builds, Git e versão instalada. |
| Applications e Compatibility | Registro do Core por `aether list apps --json`, fixtures, ambientes instalados, relatórios estáticos e casos aprovados por aplicativo. Abrir ou mostrar o primeiro quadro não basta para "funcional". |
| Runtime e Environments | `activation.jsonl`, árvore de processos de `aether run`, libproc dos PIDs com a mesma hora de início, linhas `heap.cc` do ART nos logs, diretórios `installed-*`, `m06-*` e `temporary-*`. |
| QGK Inspector | Etapas IN, Await, Couple, Execute, OUT, Retain e Free derivadas dos eventos da sessão. Gate sem evento aparece como não observado. Serviços vêm do broker (`binder-offer`, interesse e primeiro uso) e separam publicado, consultado, usado e procurado sem oferta. |
| Tests | Plano, diário e resultados do [executor](../../tests/differential/README.md). A repetição passa pelo mesmo `request.py` da TUI. |
| Performance | Diários de laboratório em `tasks/evidencias` e marcas da sessão. Só compara medidas do mesmo escopo. |
| Benchmarks | Saída original de `aether run --bench` em `target/dashboard/bench`, separada por aplicativo, regime, build, energia e pressão de memória. Amostra inválida fica com o motivo e fora da estatística. P99 só com 100 amostras. |
| Graphics | Logs do SurfaceFlinger e do apresentador: camadas, buffers, quadros, foco, navegação e transações recusadas. O QuickCore não publica camadas do SurfaceFlinger. |
| Diagnostics | Falhas dos logs guardados, agrupadas por causa sem os números voláteis. A primeira falha fatal da sessão é apontada quando a ordem dos registros a demonstra. |
| Logs | Logs por worker, executor e tarefas, com valores sensíveis ocultos antes de exibir. |
| Roadmap, Tasks, Releases e Documentation | `MARCOS.md`, `tasks/`, `docs/`, Git e, se ligado em Settings, `gh` somente para leitura. |

### Ausência, falha e zero

- **Ausência** é escrita: `not recorded`, `not sampled`, `not measured` no Studio e o equivalente em português na TUI.
- **Zero** só aparece quando foi observado.
- **Sessão recolhida sem retirada** significa falha. O registro `session.core.collected` prova que o Core soltou tudo, então nenhum gate fica como retido.
- **Negação de política** exige bit pedido e não concedido. O registro de uma concessão não é falha.
- **`--no-evidence`** aparece apenas como processo, sem aplicativo e sem leitura de arquivo.

## Operações

O Studio e a TUI pedem operações que a CLI já oferece: inspecionar, instalar, abrir um instalado, abrir em ambiente temporário e executar grupos ou casos de teste e medir uma abertura com `--bench`. A medição só começa depois da confirmação, um regime de cada vez, e a saída original fica guardada. Cada pedido vira um processo próprio, com argumentos separados e sem shell. A CLI continua responsável por assinatura, admissão e isolamento. APK de terceiros recebe a recusa da [AET-062](../../tasks/062-admissao-apks-terceiros.md).

Controles desenhados sem contrato correspondente ficam visíveis, inativos e com o motivo.

| Controle | Contrato necessário |
| --- | --- |
| Uninstall, Reset e Delete | [AET-163](../../tasks/163-contrato-instalacoes.md) |
| Stop e Request stop | [AET-164](../../tasks/164-contrato-sessoes.md) |
| Trim e estados publicados pelo próprio gate | [AET-165](../../tasks/165-contrato-gates.md) |
| Run selected nas séries dos laboratórios | [AET-166](../../tasks/166-contrato-benchmarks.md) |
| Instalador, Developer ID e notarização | [AET-167](../../tasks/167-distribuicao-studio.md) |

## Aether Settings

O [Aether Settings.app](../../interfaces/settings) é para quem usa os apps Android, não para administrar o runtime. Ele não depende de `interfaces/admin` nem do checkout. Lê por `aether list permissions --json --icons` e grava por `aether permission <allow|deny|reset>`. O registro é do runtime, que aplica as escolhas ao abrir o app no QuickCore. Com o app aberto, vale o que for permitido, e a negativa espera a próxima abertura. O pedido do próprio app aparece como uma folha sobre a janela dele. [AET-182](../../tasks/182-configuracoes-android.md) · [ADR 095](../decisions/decisoes.md#adr-095--configurações-dos-apps-android-e-registro-de-escolhas)

## Uso

```sh
# Studio, em target/studio/Aether Studio.app
interfaces/studio/bundle.sh
open "target/studio/Aether Studio.app"

# TUI
cargo build --release --locked --manifest-path tests/support/dashboard/Cargo.toml --target-dir target
./target/release/aether dashboard
```

No Studio, ⌘K abre a paleta, ⌘1 a ⌘9 trocam de página, ⌘F busca, ⌘O instala um APK e ⌘\ recolhe a barra lateral. Arrastar um APK para a janela inicia a inspeção. Na primeira abertura, sem checkout conhecido, o Studio pede a pasta.

Na TUI, 1 a 7 trocam de aba, Ctrl+P abre a paleta, g muda o agrupamento e, em Logs, mostra as falhas por causa. x pede a abertura do aplicativo e ? mostra todas as teclas.

User Mode mostra Overview, Applications, Environments, Compatibility e Settings. Developer Mode acrescenta as páginas de engenharia.

## Medir e testar

```sh
cargo test --manifest-path interfaces/admin/Cargo.toml --target-dir target
cargo test --manifest-path interfaces/studio/Cargo.toml --target-dir target
cargo test --manifest-path tests/support/dashboard/Cargo.toml --target-dir target

# Consumo em repouso, uma página por processo
cargo build --release --examples --manifest-path interfaces/admin/Cargo.toml --target-dir target
python3 interfaces/measure.py studio "$PWD"
python3 interfaces/measure.py tui "$PWD"
```

Os testes do Studio rodam sem tela, com cliques e teclas reais sobre a árvore de elementos e um `aether` falso que registra os pedidos. [Resultados e capturas](../../tasks/161-aether-studio.md#resultado)
