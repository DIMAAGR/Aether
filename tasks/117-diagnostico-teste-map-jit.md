# AET-117 — Esclarecer o status do filho no teste de proteção MAP_JIT

**Estado** — Concluída quanto ao defeito metodológico do teste. A causa das saídas normais históricas permanece indeterminada.

Na repetição 87 da primeira série JIT da AET-105, o teste `published_code_is_not_writable_outside_the_window` esperava SIGBUS (10). O helper devolveu zero. A função traduz para zero os estados em que `WIFSIGNALED` é falso. A evidência disponível não contém o status bruto do filho. A origem e a etapa CLI compartilharam o mesmo executável da biblioteca. A repetição JIT da CLI e as duas séries finais do backend completaram 100/100 cada. [Ocorrência e identidade do executável](105-pilares-fisicos.md#movimento-da-cli)

O diagnóstico futuro deve distinguir os resultados de espera e saída do filho, preservar o log da primeira ocorrência (`run-20261206-221328.0N8UcNLq`) e registrar o limite de qualquer conclusão sobre a causa. A feature continua experimental e o critério de proteção continua exigindo SIGBUS. Esta pendência tem aceite próprio. [Escopo do MAP_JIT](093-publicacao-jit-experimental.md)

Na AET-106, a décima repetição JIT da segunda série observou o mesmo par 0/10. Log integral `run-20261206-223711.McljzWm8`. A revisão alterava a localização dos tipos de diagnóstico e supervisão. [Séries da AET-106](106-contratos-supervisao-diagnostico.md#ocorrências-de-estabilidade)

## Status bruto na baseline aprovada

O código parte de `f5d4a0d` e a documentação parte de `de07a1c`. A instrumentação fica em `#[cfg(test)]` e registra o status de `waitpid` e sua interpretação na falha. O filho, a operação sob teste e a exigência de SIGBUS permanecem os mesmos. Uma falha da espera recebe diagnóstico próprio.

No macOS 27.0 (26A428), com Rust 1.100.1, a sequência convencional de execução dos testes com a feature `jit-publication` obteve 43 sucessos e falhou na rodada 44. O pai recolheu o PID esperado. O status bruto `0x0000` decodificou como saída normal com código 0 e nenhum sinal. No código do filho, a única saída normal explícita é a chamada a `_exit(0)` após o retorno da operação sob teste. A ocorrência registrada reproduz o sintoma histórico e elimina a perda do status na tradução do helper como explicação para esta rodada.

A evidência estabelece a causa imediata da asserção. O status sozinho não identifica o mecanismo que permitiu a saída normal nem mede o estado efetivo de proteção no instante da operação. Os logs anteriores tinham apenas o valor traduzido e permanecem preservados. A verificação continua exigindo SIGBUS e a publicação com MAP_JIT segue experimental. Formatação, Clippy experimental e M00 passaram. [Manifesto dos logs](evidencias/117-validacoes.tsv)

## Ciclo de vida do teste

Em `6d793df`, o helper `isolated` do Aether iniciava uma nova cópia do executável com `--exact --test-threads=1`. Nesse processo, o teste publicava `RETURN_42` e chamava `fork()`. O filho tentava escrever no endereço recebido do pai. O pai esperava o PID específico, conferia o sinal e só então verificava `mprotect` e executava sua própria cópia. A premissa de processo com uma única thread no comentário de `fork()` era incorreta. Na versão 1.100.1 do libtest, o limite de um teste simultâneo permite que a thread coordenadora espere enquanto outra executa o caso. [Coordenação no libtest](https://doc.rust-lang.org/src/test/lib.rs.html#407-415) · [Criação da thread de teste](https://doc.rust-lang.org/src/test/lib.rs.html#665-685)

O contrato Darwin de `pthread_jit_write_with_callback_np` restaura o modo executável da thread chamadora ao terminar o callback. O Aether consome o pedido de escrita no armazenamento local dessa thread. O argumento `VM_INHERIT_COPY` em `mach_vm_remap` descreve herança de memória, conforme `mach/vm_inherit.h` do SDK macOS 27.0. Ele não especifica o modo JIT efetivo de uma thread em outro processo. A marca da região e a proteção crua observadas durante a publicação também não medem esse modo no filho. O defeito demonstrável era usar o resultado de um acesso após `fork()` para julgar a pós-condição do callback no publicador. [Contrato da Apple](https://developer.apple.com/documentation/apple-silicon/porting-just-in-time-compilers-to-apple-silicon) · [Remapeamento do Aether](../src/platforms/macos/memory/anonymous.rs)

O PID esperado e o status bruto `0x0000` confirmam a saída normal na rodada 44. A falha de espera teria diagnóstico próprio. O log não registrou a identidade da página nem o estado da thread no instante da escrita. Atribuir o episódio a uma corrida entre testes, a uma permissão específica no filho ou a uma falha do macOS excederia a evidência. [Semântica de waitpid no Darwin](https://developer.apple.com/library/archive/documentation/System/Conceptual/ManPages_iPhoneOS/man2/waitpid.2.html)

## Verificação no processo publicador

O teste usa o mesmo executável e a mesma fixture ARM64. Na reexecução por nome exato, a thread reserva a página, publica o código, confirma o retorno 42 e envia um marcador por stderr imediatamente antes da escrita volátil. O pai exige o marcador e o término por SIGBUS (10). Um SIGBUS durante a preparação, um filtro vazio, outro sinal e qualquer saída normal reprovam. Se a escrita retornar, o filho chama `_exit(1)`. O pai inclui o status bruto, sua interpretação e as saídas do filho no diagnóstico de falha. O teste de execução na página publicada confere também a recusa de `mprotect` com `EACCES` e o retorno 42 após a recusa. [Testes do backend](../src/platforms/macos/memory/jit.rs) · [Reexecução pelo libtest](../src/shared/testing.rs)

**Resultado em 7 dez. 2026.** Árvore de trabalho sobre `6d793df`, macOS 27.0 (26A428), ARM64, páginas de 16 KiB e Rust 1.100.1. Blobs Git verificados de `jit.rs` e `shared/testing.rs`, respectivamente `24669d4` e `1315011`.

| Verificação | Resultado observado |
| --- | --- |
| Caso por nome exato em debug e release | Um teste selecionado e aprovado em cada perfil. |
| Observação direta do mesmo filho em debug | O marcador chegou por stderr. O PID recolhido coincidiu com o iniciado. Status bruto `0x000a`, SIGBUS (10). |
| `cargo test --all-targets --features jit-publication`, mesmo comando da série histórica | 500/500 rodadas com paralelismo padrão, 100 na série inicial e 400 adicionais. Cada log contém os dois testes de proteção e 140 aprovações, sem falhas nem casos ignorados. |
| `cargo fmt --check` e Clippy experimental com `-D warnings` | Ambos passaram. |
| `tests/verify.sh`, configuração padrão | M00 passou após as duas séries, com 134/134 testes Rust e 30 testes da receita ART. |

A série mede a estabilidade desta fixture no host registrado. O contrato exercitado é o retorno ao modo de execução na thread publicadora. O mecanismo da saída histórica continua indeterminado. A feature `jit-publication` segue experimental e desativada por padrão. O manifesto identifica cada execução e conserva as referências anteriores. O coletor restaurou a umask original `0022` no comando observado. [Manifesto dos logs brutos](evidencias/117-validacoes.tsv) · [Escopo de segurança da AET-093](093-publicacao-jit-experimental.md#fronteira-da-prova)

A conferência cruzou o comando, o status de saída, a presença dos dois casos e a contagem de testes de cada rodada. Os 500 logs apontam para o mesmo caminho do executável libtest. A cópia local ao final tinha SHA-256 `ca136728d28bb58d7f9e1bbca5b0665d346849ee33063ad765832e485bb5ec29`. Os registros de stdout e stderr permanecem no coletor local. [Script de agregação](evidencias/117-agregar.py)
