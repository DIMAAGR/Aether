# Pesquisa comparativa do ecossistema

A comparação investiga alternativas para executar APKs originais no macOS ARM64, de forma integrada ao host. O escopo preserva execução direta de instruções compatíveis como prioridade, Rust como base da infraestrutura e arquitetura modular com isolamento verificável. Kernel Linux convidado e virtualização de dispositivo Android ficam fora das opções.

| Documento | Conteúdo |
| --- | --- |
| [Matriz](matriz.md) | Comparação dos dez projetos prioritários e leitura de desempenho, memória e Flutter. |
| [Projetos prioritários](projetos.md) | Caminhos de código, revisão, resultados upstream, limites e licenças. |
| [Referências complementares](referencias.md) | Wine, Darling, Starnix, libhybris, Waydroid, Robolectric, ANGLE e MoltenVK. |
| [Recomendações](recomendacoes.md) | Classificação de reúso, critérios de prova e revisão dos ADRs. |

A inspeção leu entrypoints, loaders, runtimes, bridges de host, testes, métricas e licenças disponíveis de revisões fixadas. Consulta a documentação upstream complementou a inspeção. O estudo registra separadamente comportamento visível em fonte, relatos de execução dos mantenedores e conclusões propostas para o Aether. Não houve build, execução de APK ou benchmark independente. Não entrou código de terceiros no workspace.

## Técnicas e limites

| Técnica | O que ocorre | Exemplos da pesquisa |
| --- | --- | --- |
| Execução direta | A CPU host executa instruções nativas compatíveis que vieram do ELF. Loader, memória e ABI ainda exigem adaptação. | Mac.apk em trechos ARM64, apklayer em Linux ARM64, loaders x86-64 para Windows nos próprios recortes. |
| Interpretação de bytecode gerenciado | O runtime interpreta instruções DEX. A CPU executa o interpretador. | Droidless, Setu, winedroid, RustyDroid. ART também oferece modo interpretado. |
| Recompilação ou tradução gerenciada | DEX é convertido em outra representação ou um runtime é recompilado para a ABI do host. | DEX → classes JVM em Mac.apk/apklayer. ART recompilado para Windows em Gesher. |
| Tradução de código de máquina | Instruções de uma ABI/ISA são convertidas ou emuladas. Pode ser AOT, JIT ou interpretação de instruções. | ARM32 → ARM64 em Mac.apk. ARM64 → x64 em Gesher, Stone e Reveny. Unicorn em RustyDroid. |
| Reimplementação de API | O host ou componente novo satisfaz parte do contrato Android. Pode coexistir com ART, JVM ou interpretação própria. | Libc/Bionic adaptadas, Binder em espaço de usuário, serviços e controles de UI. |
| Contêiner ou virtualização de dispositivo | Contêiner usa o kernel do host. Uma VM executa um sistema sobre um kernel convidado. | Waydroid usa contêiner Linux. Alguns testes upstream em VM Linux são ambientes de medição e devem ser registrados como tais. |
