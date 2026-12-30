# Organização do código Aether

O Aether usa um pacote Cargo com biblioteca e CLI. Escolha o destino de cada implementação pela responsabilidade e pelo contrato que o código cumpre. Materialize os diretórios quando houver código com responsabilidade própria.

## Pontos de entrada

`src/main.rs` entra na CLI. Os módulos em `src/interfaces/cli` interpretam argumentos, acionam a biblioteca e convertem resultados em saída e status. O modo interno do executável entra no fluxo do runner. Daemon, launcher ou outro binário ganham entrada própria quando houver uma necessidade de execução ou distribuição.

## Core

Na AET-241, a [árvore ilustrativa e seus destinos](docs/research/reconstrucao/requisitos.md) orientam responsabilidades sob as seis divisões existentes. Verificar as fronteiras com [governance.py](tools/architecture/README.md#incremental-requirements). Alterações de critérios exigem decisão rastreável com histórico. Uma decisão semântica não substitui a prova determinística disponível.

O core tem seis grupos conceituais. A árvore física aprovada e as decisões internas seguem o [ADR 017](docs/decisions/decisoes.md#adr-017--cinco-pilares-físicos-e-composição-estática-do-quickcore).

| Grupo | Responsabilidade |
| --- | --- |
| `app` | Bootstrap, configuração da aplicação, composição explícita, contexto e ciclo de vida. O supervisor controla o processo filho, sua saída e seu timeout. |
| `constants` | Unidades e invariantes globais do Aether. KiB e MiB pertencem aqui. Valores de formatos, limites da prova ELF e capacidades consultadas em runtime ficam com seus donos. |
| `domain` | Valores e invariantes do produto, como estado e evidência de uma fase de diagnóstico. Independente de formato, host e I/O. |
| `foundation` | Fundamentos específicos do Aether sem I/O externo, como endereços, identidades, estados, diagnósticos fundamentais e invariantes de propriedade. Operações em um tipo da foundation ficam junto dele. |
| `services` | Infraestrutura transversal do Aether, como logging, relógio e leitura de configuração, quando houver consumidores. O logging interno e o `liblog` Android atendem a contratos distintos. |
| `contracts` | Contratos fundamentais que separam quem produz e quem consome uma garantia, como o resultado da supervisão. Cada subsistema define localmente as interfaces específicas de sua capacidade. |

`core/app` pode coordenar subsistemas e plataforma. Passe dependências por parâmetros ou construtores e mantenha as camadas consumidas independentes da orquestração. Introduza um contrato de ciclo de vida, registro dinâmico ou outro mecanismo de composição quando fluxos reais o exigirem.

## Shared

`shared` reúne ferramentas independentes do domínio. Os grupos conceituais são `collections`, `extensions`, `algorithms`, `codecs`, `validation` e `formatting`. Este código deve funcionar sem depender de `core`, `subsystems` ou `platforms`. Prefira a biblioteca padrão e mova funções para `shared` quando houver reúso com a mesma semântica.

A decodificação de inteiros little-endian serve aos leitores de ELF sem conhecer seus offsets, erros ou regras de validação. Uma operação genérica sobre inteiros cabe em `shared` quando houver reúso. Uma operação sobre endereços do Aether fica com o tipo que preserva suas invariantes.

## Subsistemas e plataforma

`subsystems` agrupa capacidades como `execution`, `linux`, `android`, `graphics`, `devices` e `environment`. Cada subsistema é dono de suas regras, seus tipos, seus erros e suas constantes. O formato ELF, a admissão de segmentos, a granularidade de 16 KiB adotada pela prova e a resolução por GNU hash pertencem a `execution/elf`.

Em `execution`, o loader mapeia a imagem admitida, o módulo `abi` invoca código com a convenção de chamada suportada e o runner coordena esse fluxo no processo filho. A supervisão pertence à aplicação e a tradução de resultados para o terminal pertence à CLI.

`platforms` oferece operações do hospedeiro. O backend macOS consulta a granularidade real das páginas, reserva e protege memória e interpreta o status nativo de processos. A semântica de memória visível ao convidado permanece com o subsistema que a oferece. Use uma interface de plataforma independente de um sistema operacional quando houver uma fronteira concreta de teste ou de implementação.

## Interfaces administrativas

`interfaces/admin` lê diários, evidências, quadro e uso de processos e monta os comandos da CLI. `interfaces/studio` e `tests/support/dashboard` desenham esse modelo. Um formato lido por duas interfaces pertence a `interfaces/admin`. Nenhuma delas importa a implementação do runtime, decide admissão ou sinaliza processos do runtime. Cada crate tem Cargo.lock próprio. [Arquitetura](docs/architecture/interfaces.md)

## Direção das dependências

| Área | Pode depender de |
| --- | --- |
| `shared` | Biblioteca padrão e dependências genéricas. |
| `core/constants` | `shared`. |
| `core/foundation` | `constants` e `shared`. |
| `core/domain` | `foundation`, `constants` e `shared`. |
| `core/contracts` | `foundation`, `constants` e `shared`. |
| `core/services` | `contracts`, `foundation` e `shared`. |
| `core/app` | Componentes que precisa compor e supervisionar. |
| `subsystems` | Fundamentos do core, `shared`, APIs públicas de outros subsistemas e fronteiras de plataforma por capacidade. |
| `platforms` | Contratos e fundamentos do core, `shared` e APIs do host dentro do backend. |
| CLI | API pública da biblioteca e sua composição. |

O loader usa `platforms::memory`. A plataforma seleciona o backend concreto em tempo de compilação. O supervisor interpreta resultados nativos por meio do backend, e os demais grupos do core ficam independentes da aplicação. Extraia contratos ou tipos de memória compartilhados quando unidade, invariantes, posse e direção das dependências justificarem a mesma semântica.

## Rust e revisão de mudanças

- Use composição explícita e dependências acíclicas. Prefira funções e tipos concretos primeiro. Introduza traits quando expressarem um contrato comportamental exigido por consumidores reais.
- Modele estados fechados com `enum` e use tipos distintos para invariantes relevantes. Use `Result` e `Option` para falhas e ausências e RAII e `Drop` para limpeza de recursos. Declare encerramento explícito quando o chamador precisar observar seu resultado.
- Restrinja a visibilidade ao menor conjunto de consumidores. Preserve entradas públicas existentes ao mover arquivos. Use extensões, generics e tipos associados quando simplificarem código concreto.
- Prefira Rust seguro. Documente precondições, ABI, propriedade, concorrência e limpeza em blocos `unsafe` e FFI. Preserve W^X e valide os dados do convidado na fronteira que os interpreta.
- Aplique SOLID, KISS, DRY, Clean e YAGNI mantendo responsabilidades coesas, propriedade explícita, dependências claras e abstrações pequenas. Extraia regras duplicadas quando tiverem a mesma semântica e o mesmo motivo para mudar.
- Ao reorganizar código, preserve o contrato observável e o escopo do marco. Verifique com `cargo fmt --check`, `cargo clippy --all-targets` e `cargo test --all-targets` no host suportado. Registre os resultados e atualize o README conforme o [AGENTS.md](AGENTS.md).

## Convenções verificáveis

- Organize por responsabilidade e use `mod.rs` como fachada privada por padrão. Restrinja helpers ao módulo, a `pub(super)` ou a `pub(crate)` conforme o ponto de uso. Preserve caminhos públicos com `pub use`, inclusive os consumidos por drivers separados. Um item oculto do rustdoc continua sendo API se outro crate o chama.
- Use `snake_case` para módulos e funções, `PascalCase` para tipos e `SCREAMING_SNAKE_CASE` para constantes. Constantes acompanham o contrato que define sua unidade, revisão e significado. Os valores de KiB/MiB pertencem ao core. Bits Mach, tamanhos de campos ELF, alinhamento ZIP e números da ABI Linux têm donos distintos.
- Prefira métodos inerentes para operações que dependam das invariantes do tipo. Uma extension trait privada com sufixo `Ext` pode dar nome a operações coesas sobre um tipo externo, como leitura de uma fatia de bytes. Verifique em todos os consumidores limites, falha e capacidade equivalente na biblioteca padrão. Uma função livre basta para uma transformação isolada.
- Considere um newtype quando confundir VAddr, offset, fd ou TID puder invalidar uma operação. Valide conversão e limites junto ao dono. Em FFI, documente layout, ABI, vigência, concorrência e encerramento. `repr(transparent)` permite conferir layout. Posse de uma reserva, permissão de acesso e pinagem têm provas próprias.
- Use `Option` para ausência, `Result` para falha e preserve causa, contexto e classificação. Na syscall, `Ok(-errno)` retorna ao convidado e `Err(Pending)` interrompe o caminho fora do perfil. RAII protege retornos parciais e `release(self)` comunica falha quando o contrato exige confirmação do host.
- Coloque unitários com o dono e teste integração pela API/CLI real. Separe diferenciais, oráculos de segurança e benchmarks. Ao mudar um nome de módulo, compare inventários libtest, execute o processo filho selecionado por `--exact` e confira a contagem. Código crítico exige build release, inspeção de link e comparação nas mesmas condições. AET-094 e M00 continuam vinculantes.

### Conformidade das dependências

Use a matriz acima nos imports Rust e reexports. Na biblioteca, `platforms` não importa a implementação de Linux. A exceção binária no Mach-O do worker é estrita. A ponte SVC chama `aether_linux_svc` e `aether_linux_exit_thread_frame`, a ponte de clone chama `aether_linux_clone`, a de teardown chama `aether_linux_teardown_frame` e a entrada de thread chama `aether_linux_set_thread_frame`. Cada chamada é um `bl` para uma definição C ligada uma única vez. Os acessores TLV/x18 pertencem ao backend. Novas arestas exigem revisão do contrato.

Uma busca por imports pode assinalar caminhos proibidos e dependências circulares para revisão. Ela perde aliases, macros, reexports, código sob features e Assembly. `cargo metadata` enxerga o pacote como uma unidade. Adotar compilação dos consumidores e de todas as features, inspeção do driver Mach-O nos dois perfis e comparação de inventários para os lotes iniciais. Reservar uma regra baseada em resolução de nomes Rust para quando a análise estática conseguir distinguir módulos e configurações sem falsos bloqueios. Uma exceção de símbolo não dispensa os testes de execução ARM64.

### Constantes da ABI Linux

O módulo privado `subsystems/linux/errno.rs` define EFAULT, EBADF e EACCES como valores positivos da ABI. Cada handler aplica o sinal no retorno ao convidado e preserva a precedência das validações. Números de syscall usados por um único handler ficam com seu dono. O dispatcher e a integração de encerramento compartilham MUNMAP, pois os dois interpretam a mesma operação. Os oráculos diferenciais mantêm valores independentes. [Decisão e verificação da AET-110](tasks/110-responsabilidades-linux.md)

## Dono único e laboratório

Seguir as 13 regras do [ADR 081](docs/decisions/decisoes.md#adr-081--regras-permanentes-de-consolidação-e-de-dono-único).

- Um contrato tem uma única implementação canônica por processo.
- O código de produção não depende de `tests/`.
- O laboratório continua como controle independente da produção.
- Código nativo da ABI Android fica com o subsistema dono do contrato, separado dos módulos Rust do host.

## Precedência do QGK

O QGK é a arquitetura fundamental e tem precedência sobre padrões genéricos ([ADR 083](docs/decisions/decisoes.md#adr-083--precedência-e-integração-operacional-do-qgk)).

- Uma refatoração não remove garantias operacionais do QGK.
- Gate IN, Await, Couple, Execute, Gate OUT e Free mantêm suas distinções.
- Gate OUT não é Free.
- Disponibilidade, prontidão, inicialização, autorização e residência são conceitos distintos.
- Nenhuma autoridade local é centralizada só para satisfazer DRY.
- Nenhum intermediário entra no caminho frequente.
- Uma capacidade relevante nova só está concluída depois de demonstrar sua integração operacional ao QGK pelos mecanismos que já existem.
- Mudanças na semântica do QGK exigem aprovação explícita do mantenedor.

## Qualidade idiomática

Seguir o [ADR 082](docs/decisions/decisoes.md#adr-082--qualidade-idiomática-de-custo-zero-sobre-o-qgk).

- Tipos que tornam estados inválidos irrepresentáveis: newtypes, `enum` e typestate.
- Abstrações resolvidas em compilação.
- Traits só para contratos comportamentais reais.
- Uma regra de validação, conversão, identidade ou autorização tem um único lugar.
- Heap, `dyn`, locks, wrappers e cópias só entram com necessidade medida. Os padrões de projeto servem ao QGK e não o substituem.

## Versão e build

Seguir o [ADR 078](docs/decisions/decisoes.md#adr-078--versão-e-número-de-build-do-aether). Antes de entregar, avaliar se houve nova capacidade pública ou marco (MINOR), correção compatível (PATCH) ou nova candidata da mesma versão. Incrementar o número global depois de `+` uma vez por entrega executável distinta. Não reiniciar a contagem nem incrementá-la por compilação local, documentação ou testes isolados. Registrar o motivo no histórico da tarefa.

Usar `package.version` do Cargo.toml da raiz como referência. Sincronizar o manifesto de tests/support/dashboard e os dois Cargo.lock. O Studio lê a versão da raiz ao compilar e não precisa de ajuste. Os crates `aether-admin` e `aether-studio` ficam fixos em `0.1.0+1`, no formato do ADR 078, porque não identificam entrega. Verificar a CLI com `aether --version`, o dashboard direto e `aether dashboard`, inclusive em terminal compacto. Conservar revisão Git e identificação do lote separadas da versão.

## Organização de target/differential

Seguir a [regra de retenção das suítes](tests/differential/README.md). Usar o executor de lotes para as campanhas, inclusive diagnósticos avulsos com logs completos. Gravar em `suites/<grupo>/AAAAMMDD-HHMMSS-id/<caso>/` com data UTC. Arquivar as sessões referenciadas pelo stdout do caso somente após a retirada confirmada dos processos. Não acumular pastas `activity-<id>` nem `aet-030-window-manager-verified-<id>` na raiz.

Manter **dez lotes concluídos no total**, somando todos os grupos. Manter também só as **dez sessões avulsas** `activity-<id>` mais novas, pela última escrita, inclusive incompletas e citadas nas tarefas (determinação do mantenedor, 22/12/2026). O encerramento de cada lote faz as duas rotações, e cada sessão com logs completos faz a segunda ao terminar (25/12/2026). Uma sessão com arquivos abertos fica, e a rotação espera o lote em curso. Sem o runtime, rodar `python3 tests/support/suite_store.py --sessions`. Copiar para `tasks/evidencias/` o que precisar durar. O limite global já garante no máximo dez lotes por tarefa. Nenhuma marca foge dele. Um lote sem fim registrado sai depois de um dia parado. Insumos, instalações do laboratório e referências ficam em [essentials](essentials/README.md), nunca em `target/differential`.
