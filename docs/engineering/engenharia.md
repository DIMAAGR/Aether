# Diretrizes de engenharia

## Rust e organização do código

| Princípio | Aplicação no Aether |
| --- | --- |
| SOLID e separação de responsabilidades | Dar um dono a cada invariante e uma responsabilidade observável a cada módulo. Usar interfaces pequenas e substituíveis quando existirem consumidores reais, com o mesmo contrato exercitado em testes. |
| KISS e YAGNI | Começar com módulos, tipos concretos e chamadas diretas. Introduzir traits, crates, IPC persistente e novos backends quando testes, consumidores ou distribuição justificarem o custo. |
| DRY | Extrair a regra compartilhada quando dois usos tiverem a mesma semântica. Preservar diferenças de ABI e de plataforma onde elas importam. |
| Clean Architecture | Manter políticas de execução independentes do backend por meio de uma fronteira explícita. Evitar camadas de repositórios, DTOs, use cases e registries sem responsabilidade própria. |
| Composição e ownership explícito | Compor backend, loader e supervisor no ponto de entrada. Definir quem possui mapeamentos, arquivos, buffers e processos, com limpeza em erro parcial e encerramento. |
| Safe Rust First | Analisar entradas e compor operações em Rust seguro. Confinar `unsafe` a operações de baixo nível, com invariantes e chamadores auditáveis. |
| Abstrações de custo zero | Usar tipos e RAII para invariantes locais. Medir cópias, alocações, custo de FFI e despacho antes de otimizar caminhos críticos. |
| Falhar explicitamente | Retornar erros tipados para formatos, ABIs ou operações ainda indisponíveis. Relatar à CLI a etapa e a causa, com status de saída verificável. |
| Host Native First | Investigar capacidades públicas do host por contrato Android e preferir o reaproveitamento quando equivalência, autorização e custo de integração forem demonstrados. [ADR 018](../decisions/decisoes.md#adr-018--host-native-first--native-capability-reuse) |
| Upstream First | Preferir correções e adaptações upstream quando couber. Para código externo, registrar origem, revisão, licença, avisos e patches locais. Comparar manutenção do porte com o custo de uma adaptação pequena. |
| Menor privilégio e compatibilidade por testes | Dar ao runner acesso apenas ao necessário. Publicar suporte a um comportamento com caso reproduzível, referência e limites conhecidos. |

## Investigação orientada pelo contrato

Cada bloqueador começa com o comportamento original, a fronteira de autorização e os consumidores transitivos próximos. Consulte o inventário da tarefa e o Aether Local Context antes de pesquisar arquivos, símbolos ou revisões já examinados. Recupere os resultados locais por tema, mantendo o log bruto como evidência. Credenciais e URLs ficam fora do índice local.

Investigue de forma direcionada o upstream, o recurso público do host e uma implementação externa pertinente. Registre revisão, símbolo, arquitetura, maturidade, licença, partes aproveitadas, limites e motivo da escolha na tarefa ou na proveniência. As decisões de reaproveitamento usam DIRECT_REUSE, SELECTIVE_REUSE, HOST_NATIVE_REPLACEMENT, HYBRID_ADAPTATION, ARCHITECTURAL_REFERENCE, BEHAVIORAL_REFERENCE ou REJECT. Ao reaproveitar código, preserve os avisos aplicáveis e documente as dependências e a manutenção assumida.

Agrupe operações do mesmo caminho, reutilize capturas e binários identificados por digest e avance para uma prova direcionada assim que uma alternativa atender ao contrato. A entrega consolidada requer a regressão completa. O diferencial continua usando o Android autorizado como oráculo. Registre otimizações com benefício ainda incerto no planejamento do respectivo marco. [Primeira aplicação ao PackageManager](../../tasks/030-inicializacao-sessao.md#varredura-do-pacote-da-plataforma)

## Segurança e recursos

Tratar APKs, ELF, código executado e mensagens do runner como entradas potencialmente hostis. Na primeira prova, a execução fica restrita a artefatos próprios e controlados. O processo filho contém falhas como sinais e encerramentos anormais. Restrições de arquivos, rede, descritores e dispositivos exigem mecanismos do hospedeiro. No macOS, um bundle ad hoc com App Sandbox permitiu executar o Native Probe de seus recursos e negou a abertura de uma cópia externa pelo worker. O teste de acesso a recursos pelo código convidado segue na AET-038. [Perfil do runner e memória executável](../../tasks/037-perfil-runner-macos.md) · [App Sandbox e arquivos](https://developer.apple.com/documentation/security/accessing-files-from-the-macos-app-sandbox)

| Fronteira | Invariante e verificação |
| --- | --- |
| ELF e APK | Validar offsets, tamanhos, somas, intervalos e limites antes de alocar ou executar. Rejeitar segmentos e formatos fora do recorte. Para APK, limitar descompressão e validar caminhos, links e entradas duplicadas antes de eventual extração. Testar arquivos truncados e entradas que excedam os limites. |
| Memória executável | Aplicar W^X por página, sem página gravável e executável ao mesmo tempo. Validar alinhamento, mapeamentos, proteção final, ponto de entrada, coerência de cache conforme a API do host e limpeza em falha. Registrar o modo de assinatura e as permissões usadas. |
| FFI e ABI | Documentar validade, alinhamento, tempo de vida, propriedade, concorrência e convenção de chamada em cada operação `unsafe`. Garantir que unwind incompatível não atravesse a fronteira. Encapsular chamadas estrangeiras e usar tipos compatíveis com a ABI verificada. [Rustonomicon sobre FFI](https://doc.rust-lang.org/nomicon/ffi.html) |
| Processo e IPC | Encerrar e recolher o filho no timeout. Limitar mensagens e validar a origem e as operações autorizadas. Repassar somente os descritores, arquivos e acessos necessários. Dar destino explícito a logs, temporários e recursos após crash. |
| Acesso ao host | Declarar por padrão quais recursos de filesystem, rede, dispositivos e outros processos o runner pode usar. Validar permissões com tentativas permitidas e negadas, inclusive caminhos indiretos e descritores herdados. A política precisa valer para código nativo dentro do filho. |

Antes de declarar aptidão para APKs de terceiros, validar em configuração representativa de distribuição a negação de acessos externos ao conjunto autorizado, a limpeza após crash e timeout e o isolamento entre duas sessões. Uma assinatura de APK ou um teste de funcionalidade não demonstra essas propriedades.

A unidade de isolamento proposta é o app com identidade própria e uma sessão supervisionada. O armazenamento por app, permissões Android e capabilities da sessão definem a política. O backend do host aplica e verifica as restrições reais de acesso. Testar caminhos permitidos e negados com código nativo de fixture, limites de recursos conforme o perfil, descritores herdados, IPC, acesso a serviços de dispositivos e ausência de privilégios adicionais. A fronteira de depuração usa autorização separada da execução comum. [Ferramentas Android](../research/ferramentas-android.md#evidência-e-hipóteses)

## Estratégia de testes

Mudanças gráficas seguem também o [método de engenharia gráfica](metodo-grafico.md).

**Decisão aprovada.** O Android de referência ([AET-004](../../tasks/004-referencia-android-16k.md)) é a referência comportamental do Aether. Os testes ficam em cinco categorias separadas, cada uma com seu lugar e seu modo de execução:

| Categoria | Onde fica | Como roda | O que verifica |
| --- | --- | --- | --- |
| Unitários | `#[cfg(test)]` junto ao código | `cargo test` | Parsers, aritmética de limites e regras puras, com entradas válidas e inválidas. Fuzzing dos parsers quando a superfície crescer, sem executar os dados gerados. Verificações sobre intervalos de endereço já liberados rodam em processo de teste próprio. |
| Integração | `tests/*.rs` | `cargo test` | Caminho da CLI até o runner com fixtures próprias e reproduzíveis: retornos, proteção de páginas, rejeições, isolamento de falhas e ausência de recursos pendentes. |
| Regressão | [Baseline do M00](baseline-m00.md) e a menor fixture que reproduz cada falha corrigida, dentro das duas categorias acima | `cargo test`, ao fim de toda tarefa | Que comportamentos demonstrados continuam iguais. |
| Diferenciais | [`tests/differential`](../../tests/differential/README.md) | `tests/differential/run.sh`, sob pedido ou quando os critérios da tarefa exigem | O mesmo artefato no Aether e no Android de referência, com SHA-256 conferido: resultado, memória, falhas e encerramento. |
| Benchmarks | Tarefas de medição ([AET-042](../../tasks/042-bench-arm64.md), [AET-043](../../tasks/043-bench-sessao.md), [AET-064](../../tasks/064-bench-comparativo.md), [AET-088](../../tasks/088-bench-ciclo-dev.md)) | Scripts próprios, fora de `cargo test` | Desempenho com hardware, versões, configuração, amostras e dispersão registrados. |

A suíte convencional (`cargo test --all-targets`) não exige emulador. A suíte diferencial roda explicitamente, e toda tarefa que introduz ou modifica um comportamento de compatibilidade Android acrescenta casos a ela quando for tecnicamente aplicável. Cada caso diferencial é classificado como equivalência observada, divergência, incompatibilidade conhecida ou não executado. Um caso não executado nunca conta como aprovado, e uma divergência não se resolve alterando a fixture.

A leitura do código-fonte do AOSP explica um comportamento, mas não equivale a um teste diferencial. Registre as duas evidências separadamente, como a [AET-006](../../tasks/006-segmentos-e-protecoes.md) faz.

Salvar para cada prova o código-fonte da fixture, revisão do Aether, versões de compilador e NDK, referência Android por contrato, níveis de API quando relevantes, revisões upstream, arquitetura, tamanho de página e assinatura quando relevante e resultados esperados e observados. A [matriz](../compatibility/matriz.md) aponta para a evidência e mantém as limitações explícitas.

Os critérios por etapa para diagnóstico, conformance diferencial e metas experimentais ficam no [plano de validação](validacao.md).

## Validação em lote

[ADR 075](../decisions/decisoes.md#adr-075--implementação-integral-e-validação-por-lote) · Para uma entrega de marco, concluir a implementação e a matriz de **todas** as tarefas aplicáveis antes da primeira bateria. Aguardar o fim do lote antes de corrigir. A regressão integral, a preservação dos marcos anteriores e a M00 entram somente no encerramento após aprovação específica. Commits intermediários não iniciam baterias.

Aplique esta sequência a cada tarefa do roadmap.

1. Relacione critérios, responsáveis, entradas, controles negativos, resultado esperado, dependências e necessidade de isolamento. Prepare a implementação e a matriz inteira antes das provas demoradas. Admita compilação e análise estática rápidas durante o desenvolvimento.
2. Use [Case e run](../../tests/support/batch.py) quando houver uma bateria. Cada grupo contém casos independentes. As dependências apontam apenas para grupos anteriores. Declare em grupos exclusivos as medições, os builds que escrevem nos mesmos diretórios e as provas com estado compartilhado. Reutilize artefatos verificados. Prefira contratos locais, mutações de traços e testes unitários quando dispensarem o Android.
3. Registre stdout, stderr, código de saída, duração, contrato e resultado. Um controle negativo só passa ao demonstrar a recusa esperada. Um caso positivo com falha fatal nos logs de qualquer sessão (SIGABRT, JNI fatal, log F, syscall pendente, operação fora do perfil) é reprovado mesmo com o código de saída esperado. Um controle negativo declara em `Case.expects` a condição que provoca ([ADR 084](../decisions/decisoes.md#adr-084--falha-fatal-nos-logs-reprova-o-caso-positivo)). Uma falha mantém a execução dos casos independentes. Dependências sem aprovação bloqueiam o consumidor. Ignore e ausência de execução nunca contam como aprovação. Agrupe falhas por componente, contrato e causa provável. Confirme a causa no log original.
4. Corrija as falhas em conjunto, repita o recorte afetado e os casos desbloqueados. Reserve a validação integrada e a [M00](baseline-m00.md) para o encerramento, após a aprovação dos casos afetados. Não encadeie a M00 em cada repetição seletiva. Feche a tarefa apenas ao cobrir os critérios com evidência. Um lote verde atesta os casos executados, sem inferir cobertura de todo o código.

Na investigação do M06, conferir `aether test m06 --failed --list`, repetir com `--failed` ou limitar a um produtor com `--only v6-counter`. O executor reaproveita os volumes e faz as comparações offline sobre a execução selecionada. O encerramento válido exige rodar o conjunto integral depois de corrigir as falhas. A faixa amarela nas janelas automatizadas sinaliza a necessidade de foco. [Rotação global dos últimos dez lotes](../../tests/differential/README.md).

### Terminal do VS Code

Em **Tasks → Run Test Task**, escolha **Aether · Contratos locais** ou **Aether · M05 completo**. Também é possível executar `python3 -u tests/differential/m05_suite.py`. Sem argumentos o [plano M05](../../tests/differential/m05_suite.py) inclui a M00 ao final. Para uma rodada seletiva, passe um ou mais grupos entre `local`, `reset`, `sandbox`, `pair`, `custody`, `host` (reset, sandbox e par), `graphics` (controles independentes de AppKit e buffers com a referência local) e `baseline`. O laboratório completo exige macOS ARM64, artefatos locais da AET-030, APK próprio fixado e ambientes descartáveis independentes `b` e `public3` provisionados pela [CLI](../../tasks/evidencias/030-cli.md). A recuperação usa um volume novo a cada rodada.

O número identifica o caso mesmo quando a ordem de término muda. Em um terminal com hyperlinks OSC 8, clique em **SHOW LOG** ou **APPROVED** com o modificador do terminal. Sem TTY o caminho é impresso. O histórico fica em `target/differential/suites/<marco-ou-tarefa>/<data-UTC>-<id>/results.jsonl`. Cada log de caso aponta para os arquivos brutos. Guarde os artefatos privados localmente e publique somente resultados saneados.

#### Observação e reexecução

No checkout compilado, `target/release/aether test` inicia o plano completo. `target/release/aether test --watch` acompanha o grupo local por padrão. Com `--watch sandbox`, o primeiro lote verifica APK e build. Ao salvar um fonte monitorado, o executor repete os consumidores com os números originais. Se houve falhas, começa pelos casos falhos e bloqueados e confirma a seleção completa após a recuperação. Uma seleção sandbox não substitui a regressão integrada.

O [observador de fontes](../../tests/support/source_watch.py) conserva em memória apenas indicações de preparo. Em cada rodada confere dispositivo, inode, tamanho e tempos de alteração do APK, fontes Rust e manifesto, lock e executável. Mudança ou ausência invalida a preparação correspondente. `REUSED` e `reused.json` não contam como nova aprovação. Cargo continua responsável pela validade do artefato no lançamento. Cada sessão volta a validar a identidade, o pacote e as permissões, recebe processos novos e deve terminar sob supervisão. Nada persiste entre execuções do comando. O observador acompanha arquivos existentes no início da rodada. Reinicie ao mudar o próprio executor, a configuração de build, o toolchain ou adicionar fontes sem modificar nenhum arquivo observado.

Abra **Tasks → Run Task → Aether · Testes ao vivo** no VS Code. O painel segue o lote mais recente. Use setas e Enter, a/z para abrir ou fechar todos os grupos, / para procurar, f para falhas e s para resumo. Em um teste, Enter abre detalhes, j/k rolam, p exibe o caminho, c copia com pbcopy e o usa o editor code quando disponível. Esc volta e q sai do painel sem enviar sinais ao executor. O mouse depende do terminal. Para SHOW LOG, verifique os [links do VS Code](https://code.visualstudio.com/docs/terminal/basics) e o [suporte do terminal](https://iterm2.com/documentation-escape-codes.html).

O painel lê events.jsonl e unit/tests.jsonl. results.jsonl continua sendo o resultado por caso. As unidades Rust são detalhes do caso e não têm tempo individual no formato padrão de libtest. Para medir desempenho, mantenha a coleta original sem interação. O painel não modifica os comandos nem as dependências. Não foi quantificado o custo do observador sobre a máquina.

[Ratatui](https://ratatui.rs/concepts/backends/) e [Crossterm](https://docs.rs/crossterm/latest/crossterm/) oferecem uma alternativa Rust para uma futura distribuição. Para o laboratório Python atual, [kqueue](https://docs.python.org/3/library/select.html), termios e atualização das linhas alteradas permitem manter a interface em processo separado sem dependências adicionais no runtime.
