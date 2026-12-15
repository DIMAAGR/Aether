# AET-124 — Oferecer o HAL de bateria da sessão em Rust

**Estado** — Concluída em 11 dez. 2026.

**Dependências** — [AET-029](029-binder-transacao.md), [AET-121](121-installd-rust.md). Desbloqueia a [AET-030](030-inicializacao-sessao.md).

**Origem** — Bloqueio da AET-030 no `BatteryService`. [ADR 029](../docs/decisions/decisoes.md#adr-029--hal-de-bateria-da-sessão-em-rust)

## Entrega

Um HAL de bateria nativo do Mac, escrito em Rust, que atende ao `BatteryService` original pela interface `android.hardware.health.IHealth/default`. O Android passa a conhecer a bateria e o carregador reais do Mac. O `BatteryService` e os APKs não mudam.

## Ponto de partida

Com o [`lmkd`](122-lmkd-rust.md#resultado) e o [grupo de outras threads](030-inicializacao-sessao.md#grupo-e-cpuset-de-outras-threads), o SystemServer para no `BatteryService`. Ele procura o HAL, não encontra e tenta o caminho HIDL antigo.

## O que o fonte mostra

- O HAL original está em [`hardware/interfaces/health/aidl/default`](https://android.googlesource.com/platform/hardware/interfaces/+/refs/tags/android-15.0.0_r1/health/aidl/default) e [`system/core/healthd`](https://android.googlesource.com/platform/system/core/+/refs/tags/android-15.0.0_r1/healthd), sob Apache 2.0. Ele lê `/sys/class/power_supply`, recebe `uevents` por netlink e agenda leituras por `timerfd` de alarme. O macOS não tem nenhum dos três.
- A interface pública, os valores iniciais e o tratamento de valores ausentes não dependem do kernel e são portados.
- O `BatteryService` só aceita um HAL declarado no manifesto VINTF do aparelho, e espera o primeiro aviso antes de continuar.

## Desenho

Em 15 dez., a [AET-130](130-consolidacao-qgk.md#checkpoint-3--observador-de-energia-sob-demanda) passou a observar as mudanças via descritor de libnotify compartilhado só entre assinantes vivos. A consulta de estado continua disponível antes da primeira assinatura.

- **Processo próprio.** Papel Android `hal_health_default` (UID 1000, `u:r:hal_health_default:s0`), dado pelo compositor. O Service Manager original decide o registro.
- **Fonte.** As chaves públicas de `IOPM.h` no IOKit. O aviso de mudança vem de `com.apple.system.powersources`.
- **Sem medida inventada.** O que o macOS não informa fica com o valor inicial do original ou responde "não suportado".
- **Privacidade.** O número de série da bateria nunca é entregue ao convidado.
- **Clientes.** O serviço guarda a referência de cada callback e a devolve quando o cliente sai ou morre.

## Critérios de conclusão

- [x] Registrar o ADR 029.
- [x] Ler bateria e carregador do Mac e perceber mudanças, com testes unitários.
- [x] Atender à interface `IHealth` versão 3 e avisar os callbacks registrados.
- [x] Comparar as respostas com o HAL original da referência e listar as diferenças.
- [x] Provar os casos negados e a retirada do serviço.
- [x] Levar o SystemServer além do `BatteryService` e registrar o próximo limite.
- [x] Verificar a [baseline do M00](../docs/engineering/baseline-m00.md).

## Resultado

Em 11 dez. 2026, o `BatteryService` original registrou seu callback e recebeu o estado da bateria do Mac. O SystemServer concluiu todos os serviços centrais (`startCoreServices`). O boot agora para adiante, no [provedor de configurações](030-inicializacao-sessao.md#hal-de-bateria).

### Comparação com o original

O teste compara 14 respostas com o HAL do Android de referência. Sete são idênticas. Três são leituras da bateria, em que só o formato é comparado. A de `getHealthInfo` é conferida quanto à coerência dos campos. As outras três diferem. [Reprodução](../tests/differential/README.md#hal-de-bateria-da-sessão)

| Chamada | Referência | Aether | Motivo |
| --- | --- | --- | --- |
| `getChargeCounterUah` | valor | não suportado | O macOS não publica essa medida |
| `getCurrentAverageMicroamps` | valor | não suportado | O macOS não publica essa medida |
| Código desconhecido | erro de transporte | não suportado | O serviço do hospedeiro ainda não devolve erro de transporte |

### Acesso

- Um processo com o papel `installd` não consegue registrar o HAL nem enxergá-lo.
- O `system_server` o alcança. Depois da morte do HAL, deixa de encontrá-lo.
- A morte do SystemServer solta o callback registrado.

### Diferenças entre Linux e macOS

| Assunto | Android no Linux | Aether no macOS |
| --- | --- | --- |
| Carregador | AC, USB, sem fio ou dock | Sempre AC |
| Temperatura, tecnologia e saúde | Lidas do aparelho | Ausentes: 0, vazio e desconhecida |
| Capacidade em µAh | Lida do aparelho | Ausente |
| Política de carga | Pode mudar | Só leitura, valor padrão |
| Mac sem bateria | Não se aplica | Bateria ausente, ligado na tomada |

### Trabalho restante

- A troca de estado com o Android em execução só tem teste unitário. Falta tirar e pôr o carregador durante uma sessão.
- As estatísticas de disco e armazenamento respondem "não suportado", como na referência.

[Evidências](evidencias/124-hal-bateria-rust.tsv)
