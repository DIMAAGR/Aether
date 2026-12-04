# Arquitetura do Aether

**Decisão aprovada.** O Aether implementa a plataforma de compatibilidade Android por contrato. A CLI, a supervisão e os adaptadores do hospedeiro são infraestrutura própria em Rust. Componentes do AOSP entram por necessidade demonstrada de cada app. [ADR 001](../decisions/decisoes.md#adr-001--implementar-a-compatibilidade-da-plataforma-android) · [Catálogo de contratos](../compatibility/contratos.md)

## Fronteiras de compatibilidade

| Fronteira | Responsabilidade | Exemplos |
| --- | --- | --- |
| Execution Layer | Fazer o binário convidado carregar e cruzar fronteiras de ABI com o host. | ELF, resolução de símbolos, relocações, permissões de memória, chamadas de função e TLS de ELF. |
| Linux Personality | Oferecer em espaço de usuário os contratos do Linux exigidos pelo código convidado. | Semântica de syscalls, descritores, arquivos, sincronização e operações do driver Binder quando necessárias. |
| Hardware Bridge | Ligar recursos utilizados pelos serviços Android aos recursos do sistema hospedeiro. | Buffers de imagem, apresentação em janela, entrada e áudio. |

O subsistema Android reúne as partes de nível mais alto, como ART, bibliotecas de classes, recursos de APK e serviços do framework. O protocolo e o driver Binder são problemas distintos: um serviço Android produz mensagens Binder, enquanto a Linux Personality fornece as operações de transporte esperadas pelo cliente se o caminho escolhido exigir compatibilidade nesse nível. A ponte gráfica liga superfícies e buffers do Android à apresentação nativa. [Visão da pilha Android](../foundation/android.md)

## Escolha de implementação por contrato

**Direção estratégica.** O motor combina execução nativa, integração do runtime, compatibilidade de APIs e adaptação de ABI. A ordem inicial de preferência é executar diretamente as instruções compatíveis, reaproveitar a implementação existente, adaptar um componente upstream, mapear o contrato a uma capacidade do host, implementar o contrato localmente e, quando indispensável, traduzir código de máquina. Essas opções podem coexistir na mesma sessão. A evidência de semântica, isolamento, custo e licença orienta a escolha em cada fronteira. [Pesquisa comparativa](../research/ecosystem/recomendacoes.md)

Uma função ARM64 pode executar diretamente enquanto cruza uma bridge de ABI para usar um serviço do host. Uma classe DEX pode ser interpretada pelo ART nesse mesmo processo. Kotlin, Java, Flutter, Unity e código C/C++ são perfis de carga a investigar. Suporte a cada perfil depende dos contratos de que seus apps realmente precisam.

## Módulos e dependências

**Proposta.** Começar com um pacote Cargo, usando módulos para cada responsabilidade à medida que o código existir. Um monólito modular de código é compatível com vários processos em execução. A inspiração no QuickGate Kernel está no núcleo pequeno e nas responsabilidades explícitas. O Aether opera em espaço de usuário, com composição estática e chamadas tipadas. [ADR 002](../decisions/decisoes.md#adr-002--módulos-rust-e-núcleo-mínimo)

Estrutura para a primeira prova, quando houver implementação autorizada:

```text
Cargo.toml
src/
  main.rs              # argumentação, composição e modo interno de execução
  lib.rs               # fronteira local entre executável e lógica de compatibilidade
  execution/           # leitura de ELF, carregamento e chamada
  platform/
    macos/             # memória e outras primitivas do host que a prova exigir
tests/
  fixtures/           # fonte e instruções de build dos binários de teste
```

| Área conforme a necessidade | Limite |
| --- | --- |
| Núcleo | Contratos de ciclo de vida, coordenação e recursos compartilhados cuja propriedade precise ser centralizada. APK, ART, Bionic e APIs gráficas pertencem aos responsáveis por essas capacidades. |
| Subsistemas | `execution`, `linux`, `android`, `graphics` e `devices` surgem conforme o roadmap demanda comportamento. Configuração de ambiente e diretórios fica inicialmente com o dono da sessão. Uma fronteira `environment` passa a fazer sentido quando houver contratos independentes de propriedades, caminhos e configuração. |
| Plataforma | Operações do hospedeiro por capacidade. Detalhes Darwin e, no futuro, Windows ficam em seus backends. Criar uma interface onde houver uma fronteira real de teste ou de implementação. |
| Código compartilhado | Mover para um módulo comum somente quando houver reúso e nenhum proprietário natural. |
| Pontos de entrada | CLI e runner compõem módulos. Daemon e launcher são possibilidades futuras. Uma divisão em `apps/` ou crates precisa justificar build, distribuição ou independência de consumidores. |

O executável depende da biblioteca e compõe o backend. A camada Android usa as interfaces públicas de execução, Linux e gráficos conforme o caso. A camada Linux usa primitivas de plataforma para cumprir os contratos do convidado. Execution usa memória da plataforma e resolve importações pela fronteira fornecida na composição, preservando a independência em relação à Android e às implementações de Bionic. O backend conhece os contratos de que participa, sem depender de APKs ou framework. Dependências entre módulos devem ser explícitas e acíclicas. Caso haja dois módulos que precisem de um contrato comum, atribuir o contrato ao lado que o consome ou a um módulo de fronteira com responsabilidade definida.

## Fronteira de memória

| Dono | Responsabilidade |
| --- | --- |
| Execution | Interpretar os segmentos ELF, validar intervalos e alinhamento, decidir o conteúdo e as permissões finais do carregamento. No primeiro marco, admitir apenas layouts ARM64 compatíveis com 16 KiB. |
| Linux Personality | Quando houver chamadas convidadas, implementar a semântica observável de tamanho de página, `mmap`, `mprotect` e `munmap`, incluindo flags, proteção, backing, propriedade de regiões e erros Linux. O perfil inicial apresenta 16 KiB ao ambiente Android. |
| Plataforma | Consultar tamanho de página e capacidades reais. Criar, proteger e liberar os mapeamentos autorizados pelo host, preservar W^X e comunicar limitações. Detalhes Darwin, assinaturas e publicação de código ficam nesta fronteira. |

O loader e a Linux Personality podem chamar as mesmas primitivas de plataforma quando cumprem o mesmo contrato. Cada camada continua dona de regras diferentes, como o layout do ELF, as flags do convidado e a proteção efetivamente aplicada. Isso mantém responsabilidades coesas e dependências voltadas para contratos pequenos (SOLID e Clean), evita duplicar mapeamento e liberação (DRY) e permite começar com operações concretas de mapear, proteger e liberar (KISS e YAGNI). Adiar um gerenciador genérico de memória, tradução de subpáginas e abstração de JIT até uma prova exigir cada um. [ADR 006](../decisions/decisoes.md#adr-006--contrato-de-16-kib-e-fronteira-de-memória)

Para o código gerenciado, a rota inicial hospeda ART e bibliotecas originais da variante Android ARM64. O porte Mach-O tem requisitos próprios e fica como alternativa de investigação. [Análise do ART](../research/art.md)

## Processos e integração com o hospedeiro

**Proposta.** A CLI valida a solicitação, inicia e supervisiona um processo filho e relata o resultado. Para o primeiro teste, o mesmo executável pode assumir o papel de runner por um modo interno. No filho ficam as validações do ELF necessárias à execução, o carregamento e a chamada de código convidado. O pai coleta status de saída e falhas, e encerra e recolhe o processo no timeout. Um runner separado ou daemon só passa a fazer sentido com demandas concretas, como perfis de distribuição distintos ou sessões Android compartilhadas.

Ao crescer para apps e serviços, a sessão compõe apenas os componentes requeridos. O caminho começa com ambiente explícito, inicialização do runtime e inicialização de serviços por dependência. Distinguir identidade Android observável, credenciais verificadas no IPC e direitos efetivos do processo no host. Obter a identidade do chamador a partir do canal supervisionado ou do mecanismo de credenciais validado. Testar ordem, negação e limpeza em encerramentos normais e falhas parciais. [Grafo de dependências](../compatibility/componentes.md)

### Inicialização sob demanda

**Proposta.** Começar com composição explícita por sessão. Uma Activity de calculadora é candidata a exigir execução, memória, runtime, framework e gráficos. Câmera, Bluetooth, telefonia e sensores só entram se o grafo observado do app exigir. Esses exemplos são hipóteses de dependência, sem contagem de subsistemas presumida.

Depois de medir a primeira sessão, avaliar inicialização no primeiro uso, mapeamentos compartilhados somente leitura, cache de artefatos e encerramento de serviços ociosos. Antes de adotar cada técnica, medir o custo de primeiro uso, a memória retida e o efeito de duas sessões. Validar inicialização concorrente, limpeza após falha e isolamento de dados. Vincular caches à revisão dos artefatos, à ABI e ao perfil quando afetarem seu conteúdo. A composição inicial usa chamadas diretas e extensões motivadas por testes. [Metas e metodologia](../engineering/validacao.md#metas-experimentais)

### Integração com outras ferramentas

**Proposta.** Manter a CLI como primeiro ponto de composição e automação. Extrair uma interface estável de ciclo de vida e eventos quando ferramentas externas tiverem um fluxo real a integrar. Uma API ou um transporte ADB futuro deve usar o mesmo caminho de autorização, execução e limpeza da CLI. [Ferramentas Android](../research/ferramentas-android.md)

Ao ganhar janela, o app continua sendo aberto pela CLI. Um backend no host apresenta a saída gráfica e envia eventos de entrada de volta à sessão. A execução headless continua sendo necessária para testes e para cargas sem exibição. O isolamento obtido com processo filho é de falhas. A restrição de acesso a arquivos e outros recursos depende de um mecanismo imposto pelo host e validado separadamente. [ADR 003](../decisions/decisoes.md#adr-003--cli-supervisora-e-runner-em-processo-filho) · [Modelo de segurança](../engineering/engenharia.md#segurança-e-recursos)

Para Windows, manter no código comum as operações com semântica independente do host. Memória executável, janelas, handles e processos exigem validação em um backend próprio. O par arquitetura do host e ABI do app será escolhido quando o porte entrar no roadmap.
