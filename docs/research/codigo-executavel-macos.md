# Publicação de código executável no macOS ARM64

**Estado.** Os fatos observados vêm da [AET-092](../../tasks/092-publicacao-codigo-hardened-runtime.md), no macOS 27.0 (26A428), Apple M3, SIP ativo e assinatura ad hoc. A comparação com outros projetos cita fontes pinadas e a inspeção local de apps instalados. A estratégia ao final é **proposta**: nenhuma ADR foi alterada e o Aether não recebeu entitlements novos.

## Pergunta

Na [AET-037](../../tasks/037-perfil-runner-macos.md), o Hardened Runtime encerrou o worker no primeiro fetch do ELF, com `CODESIGNING 2 / Invalid Page`. O runner copia o código para páginas anônimas, aplica as adaptações auditadas de TLS, x18 e `svc` e publica as páginas como RX. A Apple exige Hardened Runtime para notarizar. A questão é quais mecanismos públicos ainda publicam código nessa configuração e o que cada um custa ao Aether. [Hardened Runtime](https://developer.apple.com/documentation/security/hardened-runtime) · [Notarização](https://developer.apple.com/documentation/security/notarizing-macos-software-before-distribution)

## O que o host permite

**Fato observado.** O Hardened Runtime não recusa a proteção RX de uma página anônima. Ele recusa executar uma página sem assinatura válida. Três rotas executaram código sob Hardened Runtime:

| Rota | Requisito observado | Proteção visível no kernel | Custo e restrições observados |
| --- | --- | --- | --- |
| `MAP_JIT` | `com.apple.security.cs.allow-jit`. Sem ele, `mmap` devolve `EINVAL`. | `rwx`, imutável por `mprotect` (`EACCES`). W^X por thread: acesso no modo errado termina com `SIGBUS`. | Sem `MAP_FIXED` e sem alias. Por dica num furo da reserva e com dados sobrepostos por `MAP_FIXED`, a região ficou no endereço pedido. Páginas sujas e privadas por processo. |
| Mach-O assinado, registrado por `F_ADDFILESIGS_RETURN` e mapeado com `mmap` | Validação de bibliotecas satisfeita. Com assinatura ad hoc, só com `com.apple.security.cs.disable-library-validation`. Sem o registro, `EPERM`. | `r-x` | Aceita `MAP_FIXED` dentro da reserva. Páginas limpas, associadas ao arquivo, fora do footprint. Primeiro fetch valida os hashes. |
| Página anônima comum | `com.apple.security.cs.allow-unsigned-executable-memory` | `r-x` | O caminho atual funciona sem mudança, inclusive o bootstrap Bionic. A exceção desliga a exigência de assinatura para toda a memória anônima do processo. |

Sem nenhuma dessas exceções, o alias RX de `mach_vm_remap` também morre por assinatura. A memória POSIX compartilhada descarta `PROT_EXEC` (`r--`), e o App Sandbox nega `shm_open`. Um arquivo comum sem assinatura recebe `EPERM` em `mmap` RX mesmo sem Hardened Runtime. O App Sandbox não muda a decisão de execução de nenhum mecanismo testado. [Resultados e medições](../../tasks/092-publicacao-codigo-hardened-runtime.md#resultado)

## Como outros projetos publicam código

| Projeto | Mecanismo | Assinatura e entitlements |
| --- | --- | --- |
| Wine 11.23, ARM64 upstream | Representa a proteção do convidado à parte. Em hosts que recusam W+X, detecta W^X por `mprotect` e alterna escrita e execução da página na falta (`mprotect_exec`, `is_write_exec_fault`). [virtual.c](https://github.com/wine-mirror/wine/blob/wine-11.23/dlls/ntdll/unix/virtual.c#L1731-L1745) · [Detecção de W^X](https://github.com/wine-mirror/wine/blob/wine-11.23/dlls/ntdll/unix/virtual.c#L2622-L2634) | O loader é assinado com `com.apple.developer.cross-architecture-support` e sem `--options runtime`. [Makefile](https://github.com/wine-mirror/wine/blob/wine-11.23/loader/Makefile.in#L20-L23) · [Entitlements](https://github.com/wine-mirror/wine/blob/wine-11.23/loader/wine_arm64_entitlements.plist) |
| Whisky, Wine derivado do CrossOver | Os binários do Wine instalados são x86_64 sem assinatura ou ad hoc, executados pelo Rosetta. | **Inspeção local.** `Whisky.app` usa Hardened Runtime com `allow-unsigned-executable-memory`. O CrossOver não estava instalado e não foi inspecionado. |
| QEMU 10.1, TCG | No Darwin, o buffer de código usa `MAP_JIT` por padrão e alterna com `pthread_jit_write_protect_np`. O split-wx opcional usa `mach_vm_remap`. [region.c](https://github.com/qemu/qemu/blob/v10.1.0/tcg/region.c#L627-L720) · [osdep.h](https://github.com/qemu/qemu/blob/v10.1.0/include/qemu/osdep.h#L815-L830) | **Inspeção local.** O `QEMUHelper.xpc` do UTM usa App Sandbox, Hardened Runtime, `allow-jit` e `hypervisor`, sem memória sem assinatura. |
| OpenJDK 25, HotSpot | `os::current_thread_enable_wx` chama `pthread_jit_write_protect_np`. [os_bsd_aarch64.cpp](https://github.com/openjdk/jdk/blob/jdk-25-ga/src/hotspot/os_cpu/bsd_aarch64/os_bsd_aarch64.cpp#L500-L502) | O modo `hardened` assina com `--options runtime`. As exceções incluem `allow-jit`, `allow-unsigned-executable-memory` e `disable-library-validation`. [Link.gmk](https://github.com/openjdk/jdk/blob/jdk-25-ga/make/common/native/Link.gmk#L137-L140) · [java.plist](https://github.com/openjdk/jdk/blob/jdk-25-ga/make/data/macosxsigning/java.plist). **Inspeção local.** O JBR do Android Studio usa o mesmo conjunto. |
| .NET 10, CoreCLR | Desativa o mapeamento duplo em plataformas Apple e acrescenta `MAP_JIT` quando o host recusa RWX anônimo. [doublemapping.cpp](https://github.com/dotnet/runtime/blob/v10.0.0/src/coreclr/minipal/Unix/doublemapping.cpp#L49-L60) · [IsMapJitFlagNeeded](https://github.com/dotnet/runtime/blob/v10.0.0/src/coreclr/minipal/Unix/doublemapping.cpp#L150-L175) | Não inspecionado. |
| Chromium, Firefox e VS Code | JIT de JavaScript. | **Inspeção local.** O helper de renderer do Chrome tem só `allow-jit`, e o app principal não tem exceção de código. Firefox e Tor Browser usam `allow-jit` e `disable-library-validation`. O VS Code usa `allow-jit`. |
| Android Emulator, `qemu-system-aarch64` | Virtualização e tradução. | **Inspeção local.** `allow-jit`, `allow-unsigned-executable-memory`, `disable-executable-page-protection`, `disable-library-validation`, `hypervisor` e `get-task-allow`. |
| ART, revisão pinada | O cache JIT usa duas visões do mesmo `memfd`, RW e RX. Sem `memfd`, só continua se RWX for permitido, alternando RX → RWX → RX. Após publicar, invalida caches e chama `membarrier` sync-core. [jit_memory_region.cc](https://android.googlesource.com/platform/art/+/bebbc3cc49f2d9d5420197df0a336fbc3fcbea40/runtime/jit/jit_memory_region.cc#84) · [Visão única](https://android.googlesource.com/platform/art/+/bebbc3cc49f2d9d5420197df0a336fbc3fcbea40/runtime/jit/jit_memory_region.cc#204) | Não se aplica. |

**Leitura.** Quem só publica código gerado por si costuma bastar com `allow-jit` e `MAP_JIT`, como o renderer do Chrome, o VS Code e o QEMU no UTM. Quem precisa reproduzir a semântica de páginas de outro sistema carrega `allow-unsigned-executable-memory`, às vezes com `disable-library-validation`, como o Whisky, o JBR e o Android Emulator. O Wine upstream evita o Hardened Runtime. Nenhum dos projetos inspecionados publica código convidado por Mach-O assinado.

## Impacto no Aether

**Carga ELF.** O Android rejeita relocações de texto, e o loader recusa `DT_TEXTREL` e `DF_TEXTREL`. As páginas RX não dependem da base. Elas dependem do ELF, cujo hash o perfil confere, e das adaptações auditadas.
- **`MAP_JIT`.** A imagem precisa nascer como região `MAP_JIT`, com dados e RELRO sobrepostos por `MAP_FIXED` anônimo, como na prova. A alternativa é uma dica num furo da reserva, sujeita a corrida com outras threads.
- **`mmap` RX do linker.** O `mmap` RX com `MAP_FIXED` pedido pelo linker é hoje atendido por `mach_vm_remap` de um objeto RX ([ADR 012](../decisions/decisoes.md#adr-012--proteções-de-dados-e-relro-no-espaço-convidado)). Esse remap não se aplica a `MAP_JIT` (`KERN_PROTECTION_FAILURE`).
- **Mach-O assinado.** Ele preserva `MAP_FIXED` e a proteção `r-x`. O mapeamento de arquivo atende ao contrato do linker sem alias.

**Relocações e RELRO.** Os dados continuam em páginas anônimas RW que passam a R. O Hardened Runtime não restringe esse caminho, e o controle Bionic conservou o selamento sob `allow-unsigned-executable-memory`.

**TLS, x18 e syscall gates.** As adaptações viram desvios relativos ao PC para stubs na mesma imagem. Os stubs da estratégia TLV, porém, guardam no pool de literais o endereço do descritor e do thunk do Aether, que mudam com o ASLR de cada sessão.
- Com `MAP_JIT`, o pool continua sendo escrito na janela de publicação.
- Num Mach-O pré-assinado, os literais da sessão precisam sair das páginas assinadas para uma página de dados adjacente.

O controle mediu o bootstrap Bionic com 664 acessos TLS adaptados: passou com `allow-unsigned-executable-memory` e foi encerrado com `allow-jit`, porque o runner ainda não usa `MAP_JIT`.

**Sinais e supervisão.** Sem um mecanismo admitido, um `brk` do convidado chega como `SIGKILL` de assinatura, e o diagnóstico perde o sinal original. Com `MAP_JIT`, uma escrita do convidado no próprio código termina com `SIGBUS`, que o subsistema Linux precisa atribuir como falta de proteção. Essa é a mesma família das diferenças `SIGBUS`/`SIGSEGV` já registradas em R01.

**W^X.** O invariante atual é verificável pelo kernel: nenhuma região `w` e `x`. Uma região `MAP_JIT` aparece `rwx`. O invariante passaria a ser “escrita só na thread publicadora, com a janela fechada antes de qualquer execução convidada”. A verificação passaria das proteções do kernel a testes de falta por thread, como os da AET-092. A pilha NX e a recusa de segmentos W+X do ELF não mudam.

**Desempenho.** Depois de publicado, o código executa diretamente, entre 0.82 e 0.91 ns por chamada em todos os mecanismos. As diferenças aparecem na publicação.
- `MAP_JIT` custa cerca de 4.2 µs por página publicada, contra 2.6 a 2.8 µs da cópia atual. Não há custo visível na primeira execução.
- O Mach-O mapeia em 0.1 µs por página. A primeira página validada custa de 80 a 105 µs, e as páginas já validadas, 0.6 µs.
- Para código que muda, alternar `pthread_jit_write_protect_np` custa 27 ns por par, contra 2.3 a 2.8 µs de um par de `mprotect`.

**Memória.** A cópia anônima e o `MAP_JIT` somam ao footprint um byte por byte de código, em cada processo. As páginas de um Mach-O assinado não entram no footprint e podem ser compartilhadas entre sessões e recuperadas pelo sistema. Para `libart.so`, Bionic e o boot image, multiplicados por sessão, a diferença é relevante. A medição desse ganho no ART segue aberta.

**ART e JIT.**
- **Visão dupla.** A visão dupla do ART não é representável: memória compartilhada não executa, o App Sandbox nega `shm_open` e `MAP_JIT` não aceita alias.
- **Visão única.** A visão única pede RX → RWX → RX por `mprotect`, que `MAP_JIT` recusa. Uma mediação plausível é a seguinte: o pedido RWX do convidado vira uma região `MAP_JIT`, e a transição para RWX vira a janela de escrita da thread que pediu. O ART escreve no cache dentro de `ScopedCodeCacheWrite`, na mesma thread. Essa compatibilidade é **hipótese** da [AET-026](../../tasks/026-jit-memoria-executavel.md).
- **Coerência.** Ela depende de `sys_icache_invalidate` e de o `membarrier` sync-core ter um equivalente provado.
- **Código AOT.** O código AOT (`.oat`) é ELF RX e segue a mesma escolha da carga ELF. O interpretador da AET-023 não depende dessa rota.

## Notarização

**Fatos com fonte.** A notarização exige Hardened Runtime. `allow-jit`, `allow-unsigned-executable-memory`, `disable-library-validation` e `disable-executable-page-protection` são exceções declaradas do Hardened Runtime. Apps notarizados as usam, como mostra a inspeção local acima. [Hardened Runtime](https://developer.apple.com/documentation/security/hardened-runtime) · [allow-jit](https://developer.apple.com/documentation/bundleresources/entitlements/com.apple.security.cs.allow-jit) · [allow-unsigned-executable-memory](https://developer.apple.com/documentation/bundleresources/entitlements/com.apple.security.cs.allow-unsigned-executable-memory) · [disable-library-validation](https://developer.apple.com/documentation/bundleresources/entitlements/com.apple.security.cs.disable-library-validation) · [JIT no Apple Silicon](https://developer.apple.com/documentation/apple-silicon/porting-just-in-time-compilers-to-apple-silicon)

**Consequências para o Aether.**
- O código de um APK de terceiros só existe na instalação. Um Mach-O gerado na máquina do usuário não tem o Team ID do Aether, e sua carga exigiria `disable-library-validation`, que vale para o processo inteiro.
- Componentes conhecidos no build, como Bionic e ART pinados com as adaptações determinísticas, podem ser assinados pela mesma equipe e notarizados com o app. Nesse caso, a validação de bibliotecas não exigiria exceção. Essa é uma **hipótese** sem teste local, porque não havia identidade Developer ID.

**Em aberto.** Developer ID, notarização efetiva, Gatekeeper com quarentena, Mac App Store e a política para Mach-O gerados após a instalação.

## Estratégia recomendada

**Proposta**, sem decisão aprovada:

1. **Sem mudança de produção agora.** A AET-023 e as provas do M03 seguem no perfil ad hoc sem Hardened Runtime, que é o perfil de desenvolvimento das provas existentes.
2. **Primeira candidata distribuída: `MAP_JIT` com `allow-jit`.** Serve ao código ELF adaptado, aos stubs e ao futuro JIT do ART. É API pública, convive com o App Sandbox e é a mesma exceção usada pelo renderer do Chrome e pelo QEMU do UTM. A janela de escrita fica restrita à thread do loader ou publicador e é fechada antes de qualquer execução convidada. O endurecimento visado é o `jit-write-allowlist`, com escrita só por callbacks autorizados.
3. **Otimização: Mach-O assinado pela mesma equipe para componentes pinados.** Vale para Bionic, ART e o boot image. Conserva `r-x`, `MAP_FIXED` e memória compartilhável. Depende de mover os literais da sessão para dados e de uma prova com Developer ID.
4. **Somente controle: `allow-unsigned-executable-memory`.** Destrava o runner atual sem mudança e serve de controle experimental. Não é a recomendação para distribuição, porque remove a exigência de assinatura de toda a memória anônima.
5. **Fora do perfil.** Visão dupla de memória, `mach_vm_remap` RX e `disable-executable-page-protection`.

**Antes de uma ADR.** Integrar `MAP_JIT` ao backend de memória numa variante experimental e repetir o bootstrap Bionic e a baseline. Medir carga, footprint e regressão de diagnóstico. Na AET-026, provar a mediação do cache JIT do ART, inclusive a coerência entre threads. Com uma identidade Developer ID, provar o Mach-O de mesma equipe e a notarização. Revisar esta proposta se o macOS mudar o contrato de `MAP_JIT`, se `F_CHECK_LV` aceitar uma rota sem `disable-library-validation` para código gerado na instalação ou se o custo de footprint de `MAP_JIT` se mostrar relevante numa sessão real.

## Implementação experimental (AET-093)

A [AET-093](../../tasks/093-publicacao-jit-experimental.md) integrou a candidata 2 ao backend de memória atrás do recurso `jit-publication`, desligado por padrão, com o carregador por cópia como baseline e controle. A representação de memória passou a distinguir a proteção crua do kernel (`rwx`), o mecanismo de publicação (a marca `MAP_JIT`) e a proteção efetiva por thread (`r-x`); a marca, sozinha, não é prova de W^X. Os contratos funcionais — segmentos, `MAP_FIXED`, relocações, RELRO, TLS, x18, syscall gates e o bootstrap Bionic completo — passaram nas duas variantes, inclusive sob Hardened Runtime + App Sandbox + `allow-jit`, com falha fechada e diagnóstica sem o entitlement. A suíte diferencial repetiu as 72 classificações esperadas.

A validação de segurança ficou **incompleta e inconclusiva**: experimentos com código nativo que tenta abrir a própria janela de escrita conseguiram alterar código publicado em alguns perfis, pelo menos um de forma não determinística. A conclusão registrada é que o W^X por thread do `MAP_JIT` não contém código nativo hostil; a contenção de código convidado não confiável depende da separação de processo e do App Sandbox ([AET-038](../../tasks/038-isolamento-arquivos-e-rede.md)). Por isso o recurso fica desligado por padrão e não é promovido para produção. A estratégia de Mach-O assinado (candidata 3) continua hipótese de otimização futura.
