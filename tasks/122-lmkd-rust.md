# AET-122 — Oferecer o `lmkd` da sessão em Rust

**Estado** — Concluída em 11 dez. 2026. O escopo definitivo segue na [AET-123](123-lmkd-apps-reais.md).

**Dependências** — [AET-029](029-binder-transacao.md), [AET-121](121-installd-rust.md). Desbloqueia a [AET-030](030-inicializacao-sessao.md).

**Origem** — Decisão do mantenedor em 10 dez. 2026. [ADR 028](../docs/decisions/decisoes.md#adr-028--lmkd-da-sessão-em-rust-e-serviços-ligados-ao-kernel-linux)

## Entrega

Um `lmkd` nativo do Mac, escrito em Rust e permanente, que atende ao ActivityManager original pelo socket `/dev/socket/lmkd`. Ele mantém as prioridades dos processos Android da sessão e encerra um deles quando falta memória. O ActivityManager e os APKs não mudam.

## Ponto de partida

Com o [installd](121-installd-rust.md#resultado), o SystemServer para em `socket(AF_UNIX, SOCK_SEQPACKET)`, chamado por `LmkdConnection` para conectar ao `lmkd`.

## O que o fonte mostra

O `lmkd` do Android 15 r1 está em [`system/memory/lmkd`](https://android.googlesource.com/platform/system/memory/lmkd/+/refs/tags/android-15.0.0_r1), sob Apache 2.0. Ele faz três trabalhos:

- **Registro.** O ActivityManager informa, por pacotes de inteiros big-endian, o PID, o UID e a prioridade (`oom_score_adj`) de cada processo.
- **Decisão.** A pressão vem de PSI, memcg, `zoneinfo`, `vmstat` e `meminfo`.
- **Encerramento.** A vítima é o processo de menor prioridade. O cliente recebe um aviso e as estatísticas.

O binário original não roda no Mac: sem `/proc/pressure` nem memcg, `init_monitors` falha e o processo encerra. Não foi achada outra implementação reutilizável. O registro e a seleção da vítima não dependem do kernel e são portados. A decisão usa as medidas do macOS.

## Desenho

- **Processo próprio.** Papel Android `lmkd` (UID 1069, `u:r:lmkd:s0`), dado pelo compositor.
- **Alcance.** O `lmkd` só enxerga processos que a autoridade da sessão admitiu. Pede cada um pelo PID, e a política da imagem decide. Um PID de fora é recusado.
- **Identidade.** O encerramento usa o audit token do Darwin, que nomeia uma execução. Um PID reutilizado não recebe o sinal.
- **Pressão.** O aviso vem de `DISPATCH_SOURCE_TYPE_MEMORYPRESSURE`. A decisão também pesa o footprint dos processos da sessão.
- **Sem medida inventada.** Um valor que o macOS não fornece sai como ausente, no formato que o original usa para isso.

## Critérios de conclusão

- [x] Registrar o ADR 028 e a revisão da AET-119.
- [x] Portar o protocolo, o registro e a seleção da vítima, com testes unitários.
- [x] Admitir processos pela autoridade da sessão, com identidade contra reutilização de PID e casos negados.
- [x] Aplicar a política de pressão com o estado do macOS e o consumo da sessão. Testar com entradas controladas.
- [x] Oferecer ao convidado o socket de pacotes e a conexão a `/dev/socket/lmkd`.
- [x] Comparar com o Android de referência protocolo, prioridades, registro, remoção, seleção, notificações, concorrência e recuperação.
- [x] Levar o SystemServer além de `LmkdConnection` e registrar o próximo limite.
- [x] Registrar as diferenças entre Linux e Darwin e o trabalho restante.
- [x] Verificar a [baseline do M00](../docs/engineering/baseline-m00.md), preservando os 188 testes e os 16 modos Binder.

## Resultado

Em 11 dez. 2026, o ActivityManager original conectou ao `lmkd` em Rust e registrou o processo do sistema com prioridade −900. Quando o teste mata o `lmkd` e inicia outro, o ActivityManager percebe a queda e reconecta em um segundo. O boot agora para adiante, em [`setThreadGroupAndCpuset`](030-inicializacao-sessao.md#lmkd).

A implementação atende aos doze comandos e avisos do protocolo, não só aos que o boot usa.

### Comparação com o original

O mesmo programa Android falou com o `lmkd` da imagem de referência e com o da sessão. As 103 linhas coincidem. [Reprodução](../tests/differential/README.md#lmkd-da-sessão)

| Caso | O que coincide |
| --- | --- |
| Protocolo | Respostas de contagem e de propriedades. 21 pacotes inválidos ou sem efeito são ignorados sem derrubar a conexão |
| Seleção | Maior prioridade primeiro. Entre iguais, o mais antigo. Em 200 ou menos, o mais pesado. Prioridade negativa e processo removido sobrevivem |
| Notificações | Estatísticas antes do aviso, só para quem se inscreveu, com o UID do primeiro registro |
| Concorrência | Um cliente não altera nem remove o processo registrado por outro. Quando o dono sai, o próximo assume. A quarta conexão derruba as três anteriores |
| Recuperação | Um processo já morto não é vítima. Um `lmkd` novo começa vazio |
| Acesso | `shell` recebe `EACCES` |

Na referência, o teste roda uma cópia do `lmkd` original com socket próprio e aperta só um grupo de memória de 16 MB. Para ele reagir a essa pressão pequena, o limite de PSI é reduzido na cópia. Por isso a comparação vale para o que é encerrado e em que ordem. Ela não diz nada sobre quando.

### Isolamento e pressão

Casos próprios da sessão, sem equivalente no Linux:

- **Alcance.** O `launchd`, o próprio teste, um processo comum do Mac, um de outra sessão, o `lmkd` e a autoridade da sessão foram informados como processos a encerrar. Todos foram recusados e continuaram vivos.
- **Papel.** Um segundo `lmkd` e um processo com o papel `shell` não conseguem assumir o serviço. O `lmkd` termina com a sessão.
- **Consumo individual.** Sob o mesmo aviso do Mac, a sessão grande perdeu o processo de fundo e a pequena não perdeu nada.
- **Sem roteiro.** Com os monitores reais do macOS, uma sessão acima do próprio limite devolveu os processos de fundo, com um segundo entre um e outro, e preservou o visível.

Os níveis de atenção e crítico do macOS só foram exercitados por roteiro. O teste não provoca falta de memória real.

### Política de pressão

| Nível do macOS | Sessão até o piso | Entre o piso e o limite | Acima do limite |
| --- | --- | --- | --- |
| Normal | nada | nada | prioridade 800 ou mais |
| Atenção | nada | 800 ou mais | 800 ou mais |
| Crítico | 800 ou mais | 0 ou mais | 0 ou mais |

O consumo é a soma do footprint dos processos registrados. Piso e limite são provisórios: 1/8 e 1/2 da memória do Mac. No nível 800, nada é encerrado se o ganho ficar abaixo de 1/256.

### Diferenças entre Linux e Darwin

A ordem de prioridades coincide, mas a política de encerramento não é equivalente.

| Assunto | Android no Linux | Aether no macOS |
| --- | --- | --- |
| Quando encerrar | Tempo parado por falta de memória (PSI), marcas das zonas, swap e recargas de páginas | Nível de pressão do macOS e consumo da sessão |
| Prioridade mínima | Depende do motivo: 0, 201 ou a configurada | 800 ou 0, pela tabela acima |
| Tamanho do processo | RSS | Footprint, que inclui a memória comprimida. O mais pesado pode ser outro |
| Estatísticas | Motivo, recargas, swap e cache | Motivo −1, recargas 0, swap e cache −1. O macOS não informa esses valores por processo |
| `oom_score_adj` | Gravado em `/proc`, e o kernel também o usa | Fica só no registro. O macOS não conhece a prioridade e ainda pode encerrar processos por conta própria |
| Depois de encerrar | Libera a memória na hora (`process_mrelease`) | Espera até um segundo para a contabilidade refletir a morte |
| Identidade | `pidfd` | Audit token |
| Alcance | Qualquer PID informado | Só processos da sessão |
| Cliente que não lê | Trava o serviço | É desconectado |
| Serviço travado | Encerra um processo | Encerra só se houver pressão |
| Socket | `SOCK_SEQPACKET` do kernel | Pacotes emoldurados sobre um socket de fluxo, porque o macOS não tem esse tipo |

Das propriedades `ro.lmk.*`, valem `medium`, `critical`, `kill_heaviest_task`, `kill_timeout_ms`, `use_minfree_levels`, `delay_monitors_until_boot` e `log_stats`. As outras ajustam as medidas do Linux.

### Trabalho restante

Nenhum app real foi encerrado ainda, porque a sessão só tem o processo do sistema. Isso e o que depende de apps ficam na [AET-123](123-lmkd-apps-reais.md).

[Evidências](evidencias/122-lmkd-rust.tsv)
