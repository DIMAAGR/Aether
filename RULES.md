# Organização do código Aether

O Aether usa um pacote Cargo com biblioteca e CLI. Escolha o destino de cada implementação pela responsabilidade e pelo contrato que o código cumpre. Materialize os diretórios quando houver código com responsabilidade própria.

## Pontos de entrada

`src/main.rs` entra na CLI. Os módulos em `src/cli` interpretam argumentos, acionam a biblioteca e convertem resultados em saída e status. O modo interno do executável entra no fluxo do runner. Daemon, launcher ou outro binário ganham entrada própria quando houver uma necessidade de execução ou distribuição.

## Core

O core tem cinco grupos conceituais.

| Grupo | Responsabilidade |
| --- | --- |
| `app` | Bootstrap, configuração da aplicação, composição explícita, contexto e ciclo de vida. O supervisor controla o processo filho, sua saída e seu timeout. |
| `constants` | Unidades e invariantes globais do Aether. KiB e MiB pertencem aqui. Valores de formatos, limites da prova ELF e capacidades consultadas em runtime ficam com seus donos. |
| `foundation` | Fundamentos específicos do Aether sem I/O externo, como endereços, identidades, estados, diagnósticos fundamentais e invariantes de propriedade. Operações em um tipo da foundation ficam junto dele. |
| `services` | Infraestrutura transversal do Aether, como logging, relógio e leitura de configuração, quando houver consumidores. O logging interno e o `liblog` Android atendem a contratos distintos. |
| `contracts` | Contratos fundamentais compartilhados por múltiplos componentes. Cada subsistema define localmente as interfaces específicas de sua capacidade. |

`core/app` pode coordenar subsistemas e plataforma. Passe dependências por parâmetros ou construtores e mantenha as camadas consumidas independentes da orquestração. Introduza um contrato de ciclo de vida, registro dinâmico ou outro mecanismo de composição quando fluxos reais o exigirem.

## Shared

`shared` reúne ferramentas independentes do domínio. Os grupos conceituais são `collections`, `extensions`, `algorithms`, `codecs`, `validation` e `formatting`. Este código deve funcionar sem depender de `core`, `subsystems` ou `platform`. Prefira a biblioteca padrão e mova funções para `shared` quando houver reúso com a mesma semântica.

A decodificação de inteiros little-endian serve aos leitores de ELF sem conhecer seus offsets, erros ou regras de validação. Uma operação genérica sobre inteiros cabe em `shared` quando houver reúso. Uma operação sobre endereços do Aether fica com o tipo que preserva suas invariantes.

## Subsistemas e plataforma

`subsystems` agrupa capacidades como `execution`, `linux`, `android`, `graphics`, `devices` e `environment`. Cada subsistema é dono de suas regras, seus tipos, seus erros e suas constantes. O formato ELF, a admissão de segmentos, a granularidade de 16 KiB adotada pela prova e a resolução por GNU hash pertencem a `execution/elf`.

Em `execution`, o loader mapeia a imagem admitida, o módulo `abi` invoca código com a convenção de chamada suportada e o runner coordena esse fluxo no processo filho. A supervisão pertence à aplicação e a tradução de resultados para o terminal pertence à CLI.

`platform` oferece operações do hospedeiro. O backend macOS consulta a granularidade real das páginas, reserva e protege memória e interpreta o status nativo de processos. A semântica de memória visível ao convidado permanece com o subsistema que a oferece. Use uma interface de plataforma independente de um sistema operacional quando houver uma fronteira concreta de teste ou de implementação.

## Direção das dependências

| Área | Pode depender de |
| --- | --- |
| `shared` | Biblioteca padrão e dependências genéricas. |
| `core/constants` | `shared`. |
| `core/foundation` | `constants` e `shared`. |
| `core/contracts` | `foundation`, `constants` e `shared`. |
| `core/services` | `contracts`, `foundation` e `shared`. |
| `core/app` | Componentes que precisa compor e supervisionar. |
| `subsystems` | Fundamentos do core, `shared`, APIs públicas de outros subsistemas e fronteiras de plataforma por capacidade. |
| `platform` | Contratos e fundamentos do core, `shared` e APIs do host dentro do backend. |
| CLI | API pública da biblioteca e sua composição. |

O loader usa `platform::memory`. A plataforma seleciona o backend concreto em tempo de compilação. O supervisor interpreta resultados nativos por meio do backend, e os demais grupos do core ficam independentes da aplicação. Extraia contratos ou tipos de memória compartilhados quando houver outro backend ou consumidor com a mesma semântica.

## Rust e revisão de mudanças

- Use composição explícita e dependências acíclicas. Prefira funções e tipos concretos primeiro. Introduza traits quando expressarem um contrato comportamental exigido por consumidores reais.
- Modele estados fechados com `enum` e use tipos distintos para invariantes relevantes. Use `Result` e `Option` para falhas e ausências e RAII e `Drop` para limpeza de recursos. Declare encerramento explícito quando o chamador precisar observar seu resultado.
- Restrinja a visibilidade ao menor conjunto de consumidores. Preserve entradas públicas existentes ao mover arquivos. Use extensões, generics e tipos associados quando simplificarem código concreto.
- Prefira Rust seguro. Documente precondições, ABI, propriedade, concorrência e limpeza em blocos `unsafe` e FFI. Preserve W^X e valide os dados do convidado na fronteira que os interpreta.
- Aplique SOLID, KISS, DRY, Clean e YAGNI mantendo responsabilidades coesas, propriedade explícita, dependências claras e abstrações pequenas. Extraia regras duplicadas quando tiverem a mesma semântica e o mesmo motivo para mudar.
- Ao reorganizar código, preserve o contrato observável e o escopo do marco. Verifique com `cargo fmt --check`, `cargo clippy --all-targets` e `cargo test --all-targets` no host suportado. Registre os resultados e atualize o README conforme o [AGENTS.md](AGENTS.md).
