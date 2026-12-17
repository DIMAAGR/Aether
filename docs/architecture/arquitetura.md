# Arquitetura do Aether

**Decisão aprovada.** O Aether implementa a plataforma de compatibilidade Android por contrato. A CLI, a supervisão e os adaptadores do hospedeiro são infraestrutura própria em Rust. Componentes do AOSP entram por necessidade demonstrada de cada app. [ADR 001](../decisions/decisoes.md#adr-001--implementar-a-compatibilidade-da-plataforma-android) · [Catálogo de contratos](../compatibility/contratos.md)

## Fronteiras de compatibilidade

| Fronteira | Responsabilidade | Exemplos |
| --- | --- | --- |
| Execution Layer | Fazer o binário convidado carregar e cruzar fronteiras de ABI com o host. | ELF, resolução de símbolos, relocações, permissões de memória, chamadas de função e TLS de ELF. |
| Linux Personality | Oferecer em espaço de usuário os contratos do Linux exigidos pelo código convidado. | Semântica de syscalls, descritores, arquivos, sincronização e operações do driver Binder quando necessárias. |
| Hardware Bridge | Ligar recursos utilizados pelos serviços Android aos recursos do sistema hospedeiro. | Buffers de imagem, apresentação em janela, entrada e áudio. |

O subsistema Android reúne as partes de nível mais alto, como ART, bibliotecas de classes, recursos de APK e serviços do framework. O protocolo e o driver Binder são problemas distintos: um serviço Android produz mensagens Binder, enquanto a Linux Personality fornece as operações de transporte esperadas pelo cliente se o caminho escolhido exigir compatibilidade nesse nível. A ponte gráfica liga superfícies e buffers do Android à apresentação nativa. [Visão da pilha Android](../foundation/android.md)

CLI, TUI e Aether Studio são [interfaces administrativas](interfaces.md) sobre o mesmo runtime e não ocupam nenhuma dessas fronteiras.

## Escolha de implementação por contrato

**Direção estratégica.** Instruções compatíveis podem executar diretamente na CPU. Para cada contrato Android, Host Native First orienta investigar a capacidade nativa do hospedeiro e escolhê-la quando a prova demonstrar equivalência, segurança e custo de integração aceitável. Upstream First orienta a seleção de componentes Android quando eles preservam melhor o comportamento exigido. As duas escolhas podem coexistir na mesma sessão. Implementações próprias atendem a partes do contrato sem alternativa adequada. [ADR 018](../decisions/decisoes.md#adr-018--host-native-first--native-capability-reuse) · [Matriz de reaproveitamento](../compatibility/host-native-first.md)

Uma função ARM64 pode executar diretamente enquanto cruza uma bridge de ABI para usar um serviço do host. Uma classe DEX pode ser interpretada pelo ART nesse mesmo processo. Kotlin, Java, Flutter, Unity e código C/C++ são perfis de carga a investigar. Suporte a cada perfil depende dos contratos de que seus apps realmente precisam.

## Módulos e dependências

**Decisão aprovada.** O Aether usa um pacote Cargo com cinco pilares físicos e composição estática. Cada novo módulo recebe uma responsabilidade identificada na árvore de destino. Um monólito modular de código é compatível com vários processos em execução. A inspiração no QuickGate Kernel está no núcleo pequeno e nas responsabilidades explícitas. O Aether opera em espaço de usuário, com composição estática e chamadas tipadas. [QGK no Aether](qgk.md) · [ADR 002](../decisions/decisoes.md#adr-002--módulos-rust-e-núcleo-mínimo)

Recorte da estrutura implementada nos lotes iniciais do [ADR 017](../decisions/decisoes.md#adr-017--cinco-pilares-físicos-e-composição-estática-do-quickcore). A [árvore completa de destino](../research/architecture-proposal.md#árvore-proposta-e-destinos) orienta as próximas tarefas.

```text
Cargo.toml
src/
  main.rs                   # entrada do executável
  interfaces/cli/           # argumentos, comandos, códigos de saída, apresentação e modo interno
  lib.rs                    # superfície da biblioteca
  core/
    app/                    # supervisão do filho e composição do Native Probe (ELF ou APK)
    constants/              # unidades binárias
    contracts/supervision.rs # término do filho e saída capturada
    domain/diagnosis.rs     # estado, fase e evidência de um diagnóstico
    foundation/             # classe de falha: entrada rejeitada ou host
  shared/
    algorithms/             # CRC-32, Adler-32 e SHA-256
    codecs/binary/          # leitura little-endian
    codecs/zip/             # leitura estrita de ZIP em memória
  subsystems/
    android/
      package/              # inventário de APK: XML binário, manifesto e DEX
    linux/                  # syscalls, threads, sinais, descritores e autorização de memória
    execution/
      elf/                  # cabeçalhos, seção dinâmica, símbolos e erros
      loader/
        mod.rs              # imagem, dependência, init/fini, chamada e liberação
        segments.rs         # geometria de PT_LOAD e permissões de carga
        binding.rs          # offsets, resolução, RELA e selamento RELRO
      abi.rs                # invocação ARM64 no recorte atual
      runner/
        mod.rs              # política, ordem de execução e classificação de erros
        input.rs            # abertura do provedor e limite de leitura
        report.rs           # escrita incremental de layout, regiões e relocações
      process/
        mod.rs              # preparo, reservas e coordenação do worker
        initial_stack.rs    # argv, envp, auxv, entropia e alinhamento
        entry.rs            # entrada cooperativa e salto Bionic sem retorno
      tls.rs                # medição da adaptação e do carregamento
  platforms/
    macos/
      memory/
        mod.rs              # reserva, proteção, cache e liberação
        regions.rs          # consulta de proteções reais via Mach VM
      thread_pointer/       # célula TLV e integração ARM64 atual
      signals.rs            # operações nativas de sinal
      process.rs            # estado nativo de processos e threads
tests/
  fixtures/                 # fontes e instruções de build dos binários de teste
```

| Área conforme a necessidade | Limite |
| --- | --- |
| Núcleo | `app` compõe a execução, `constants` abriga unidades, `contracts` define o resultado da supervisão, `domain` contém os valores de diagnóstico e `foundation` classifica falhas. O grupo conceitual `services` ainda não tem implementação. |
| Subsistemas | `execution`, `linux`, `android`, `graphics`, `devices` e `environment` aparecem conforme o roadmap demanda comportamento. Cada subsistema é dono de suas regras, tipos, contratos, erros e constantes. |
| Plataforma | Operações do hospedeiro por capacidade. Detalhes Darwin e, no futuro, Windows ficam em seus backends. Criar uma interface onde houver uma fronteira real de teste ou de implementação. |
| Código compartilhado | Ferramentas genéricas reutilizáveis, independentes de núcleo, subsistemas e plataforma. |
| Pontos de entrada | CLI e runner compõem módulos. O Aether.app, o endpoint para ferramentas (ADB) e os launchers `.app` são interfaces planejadas sobre a mesma composição ([Aplicativos](aplicativos.md)). Daemon e launcher Flutter são possibilidades futuras. Uma divisão em `apps/` ou crates precisa justificar build, distribuição ou independência de consumidores. |

O executável chama a biblioteca. O supervisor em `core/app` gerencia o processo filho e o runner em `execution` coordena a carga e a chamada nesse processo. Quando o ELF vem de um APK, `core/app/probe` compõe a extração em `android::package` com o runner, e `execution` continua sem depender de `android`. O loader usa `platforms::memory`, que seleciona o backend macOS em tempo de compilação. Quando houver importações, sua resolução usará uma fronteira fornecida na composição. Os subsistemas Android e Linux usarão as interfaces de execução, gráficos ou plataforma conforme os contratos exigirem. Dependências devem ser explícitas e acíclicas. Um contrato comum fica com seu consumidor ou com uma fronteira de responsabilidade definida. [Regras de organização](../../RULES.md) · [Revisão da execução nativa](../engineering/revisao-execucao.md)

## Fronteira de memória

| Dono | Responsabilidade |
| --- | --- |
| Execution | Interpretar os segmentos ELF, validar intervalos e alinhamento, decidir o conteúdo e as permissões finais do carregamento. No primeiro marco, admitir apenas layouts ARM64 compatíveis com 16 KiB. Validar as relocações antes do mapeamento, calcular os valores relocados e decidir as páginas do RELRO ([AET-007](../../tasks/007-relocacao-e-relro.md)). |
| Linux Personality | Quando houver chamadas convidadas, implementar a semântica observável de tamanho de página, `mmap`, `mprotect` e `munmap`, incluindo flags, proteção, backing, propriedade de regiões e erros Linux. O perfil inicial apresenta 16 KiB ao ambiente Android. |
| Plataforma | Consultar tamanho de página e capacidades reais. Criar, proteger e liberar os mapeamentos autorizados pelo host, preservar W^X e comunicar limitações. Depois da carga, escrever apenas em páginas `RW` e só reduzir proteções de `RW` para somente leitura. Detalhes Darwin, assinaturas e publicação de código ficam nesta fronteira. |

O loader e a Linux Personality podem chamar as mesmas primitivas de plataforma quando cumprem o mesmo contrato. Cada camada continua dona de regras diferentes, como o layout do ELF, as flags do convidado e a proteção efetivamente aplicada. Isso mantém responsabilidades coesas e dependências voltadas para contratos pequenos (SOLID e Clean), evita duplicar mapeamento e liberação (DRY) e permite começar com operações concretas de mapear, proteger e liberar (KISS e YAGNI). Adiar um gerenciador genérico de memória, tradução de subpáginas e abstração de JIT até uma prova exigir cada um. [ADR 006](../decisions/decisoes.md#adr-006--contrato-de-16-kib-e-fronteira-de-memória)

Para o código gerenciado, a rota inicial hospeda ART e bibliotecas originais da variante Android ARM64. O porte Mach-O tem requisitos próprios e fica como alternativa de investigação. [Análise do ART](../research/art.md)

## Processos e integração com o hospedeiro

**Proposta.** A CLI valida a solicitação, inicia e supervisiona um processo filho e relata o resultado. Para o primeiro teste, o mesmo executável pode assumir o papel de runner por um modo interno. No filho ficam as validações do ELF necessárias à execução, o carregamento e a chamada de código convidado. O pai coleta status de saída e falhas, e encerra e recolhe o processo no timeout. Um runner separado ou daemon só passa a fazer sentido com demandas concretas, como perfis de distribuição distintos ou sessões Android compartilhadas.

Ao crescer para apps e serviços, a sessão compõe apenas os componentes requeridos. O caminho começa com ambiente explícito, inicialização do runtime e inicialização de serviços por dependência. Distinguir identidade Android observável, credenciais verificadas no IPC e direitos efetivos do processo no host. Obter a identidade do chamador a partir do canal supervisionado ou do mecanismo de credenciais validado. Testar ordem, negação e limpeza em encerramentos normais e falhas parciais. [Grafo de dependências](../compatibility/componentes.md)

### Inicialização sob demanda

O [ADR 031](../decisions/decisoes.md#adr-031--ciclo-de-vida-por-ambiente-e-por-consumidor) define uma sessão compartilhável por ambiente e uma execução privada por app. O [ciclo do ambiente](qgk.md#vida-útil-do-ambiente) distingue a saída de um consumidor do encerramento da infraestrutura. A prova multiapp permanece planejada.

**Proposta.** Começar com composição explícita por sessão. Uma Activity de calculadora é candidata a exigir execução, memória, runtime, framework e gráficos. Câmera, Bluetooth, telefonia e sensores só entram se o grafo observado do app exigir. Esses exemplos são hipóteses de dependência, sem contagem de subsistemas presumida.

Depois de medir a primeira sessão, avaliar inicialização no primeiro uso, mapeamentos compartilhados somente leitura, cache de artefatos e encerramento de serviços ociosos. Antes de adotar cada técnica, medir o custo de primeiro uso, a memória retida e o efeito de duas sessões. Validar inicialização concorrente, limpeza após falha e isolamento de dados. Vincular caches à revisão dos artefatos, à ABI e ao perfil quando afetarem seu conteúdo. A composição inicial usa chamadas diretas e extensões motivadas por testes. [Metas e metodologia](../engineering/validacao.md#metas-experimentais)

### Integração com outras ferramentas

**Proposta.** Manter a CLI como primeiro ponto de composição e automação. Extrair uma interface estável de ciclo de vida e eventos quando ferramentas externas tiverem um fluxo real a integrar. Uma API ou um transporte ADB futuro deve usar o mesmo caminho de autorização, execução e limpeza da CLI. [Ferramentas Android](../research/ferramentas-android.md)

**Decisão aprovada.** Os modos Consumer, Developer e Automation são interfaces sobre um único runtime. O container `.aet`, o instalador, a integração com o Finder e o ADB não são dependências da sessão. A integração com o host fica em `platforms`, e a instalação e a execução ficam em `subsystems` e `core/app`. [Aplicativos e modos de uso](aplicativos.md) · [ADR 009](../decisions/decisoes.md#adr-009--container-de-aplicativo-aet-e-integração-com-o-host) · [ADR 010](../decisions/decisoes.md#adr-010--modos-de-uso-sobre-um-único-runtime)

Ao ganhar janela, o app continua sendo aberto pela CLI. Um backend no host apresenta a saída gráfica e envia eventos de entrada de volta à sessão. A execução headless continua sendo necessária para testes e para cargas sem exibição. O isolamento obtido com processo filho é de falhas. A restrição de acesso a arquivos e outros recursos depende de um mecanismo imposto pelo host e validado separadamente. [ADR 003](../decisions/decisoes.md#adr-003--cli-supervisora-e-runner-em-processo-filho) · [Modelo de segurança](../engineering/engenharia.md#segurança-e-recursos)

Para Windows, manter no código comum as operações com semântica independente do host. Memória executável, janelas, handles e processos exigem validação em um backend próprio. O par arquitetura do host e ABI do app será escolhido quando o porte entrar no roadmap.
