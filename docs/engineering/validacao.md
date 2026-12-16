# Diagnóstico, conformidade e benchmarks

## Diagnóstico de compatibilidade

`aether doctor app.apk` verifica a página do host, a estrutura do APK e do manifesto, o cabeçalho DEX e a ABI e os segmentos `PT_LOAD` da biblioteca ARM64. A saída identifica a fase e a evidência que sustenta cada resultado. Assinatura, resolução de símbolos e execução permanecem indeterminadas na análise estática. [AET-021](../../tasks/021-diagnostico-doctor.md)

| Estado | Significado |
| --- | --- |
| Verificado estaticamente | Uma condição verificável no artefato foi satisfeita, como arquitetura e alinhamento. |
| Observado em execução | O caminho identificado produziu um resultado concreto no perfil e na revisão registrados. |
| Incompatível ou ausente | Uma condição falhou ou um contrato identificado está fora do perfil. Informar o artefato, a etapa e a causa. |
| Indeterminado | O requisito ou o resultado depende de caminho dinâmico ainda não observado. |

O diagnóstico de execução deve localizar ELF, ABI, Bionic/Linux, DEX/ART, JNI, framework, Binder, permissões ou gráficos. A evidência mínima é revisão, perfil, fase, erro, contrato ou símbolo relevante e reprodução. Registrar o contexto necessário sem expor caminhos do usuário, tokens ou conteúdo privado. Começar com saída legível e status de saída da CLI. Introduzir saída estruturada e versão do formato quando um consumidor externo ou a suíte precisar dela.

**Critério inicial.** Distinguir em fixtures próprias ELF inválido, ABI incorreta, alinhamento fora do recorte e falha controlada no filho. Quando houver linking dinâmico, indicar o símbolo ausente. Quando houver DEX e serviços, distinguir falha de inicialização gerenciada de contrato ainda indisponível. Cada teste cobre também a condição positiva correspondente.

A fixture Native Probe, que também tem uma execução nativa própria, reporta o seguinte recorte no `doctor`.

```text
$ aether doctor tests/fixtures/probe-apk/build/probe.apk
verificado [host] página Darwin de 16384 bytes; perfil de 16384 bytes
verificado [elf] lib/arm64-v8a/libprobe.so: AArch64, 3 PT_LOAD compatíveis com páginas de 16 KiB
indeterminado [assinatura] a assinatura criptográfica fica fora da inspeção
modo: inspeção estática
resultado: indeterminado
```

O código 7 indica diagnóstico inconclusivo, 3 informa uma incompatibilidade estática e 4 identifica erro de leitura no host.

## Aether Conformance Suite

**Proposta.** Nome provisório para uma coleção de fixtures e comparações. Usar as fixtures da família [Aether Probe](aether-probe.md) e iniciar com uma prova headless por contrato. Automatizar a comparação quando a repetição justificar. A primeira parte está automatizada na [suíte diferencial](../../tests/differential/README.md) da [AET-005](../../tasks/005-suite-diferencial.md), que compara bibliotecas ELF no Android 15 de 16 KiB do emulador ([AET-004](../../tasks/004-referencia-android-16k.md)). As categorias de teste estão em [Engenharia](engenharia.md#estratégia-de-testes). Usar o mesmo APK ou programa em um Android real de referência sempre que o caso puder ser reproduzido com a ABI, nível de API e condições necessários. Registrar diferenças permitidas, como PID e timestamps, e comparar invariantes como ordem, identidade relativa, erros e efeitos no armazenamento.

| Área | Evidência comparada |
| --- | --- |
| ELF, ABI, syscalls e memória | Retorno e erro, invariantes de layout e proteção, TLS por thread, concorrência e efeitos observáveis. |
| ART, JNI e APIs Java | Resultado ou exceção, carregamento de classes, travessia de referências e callbacks. |
| Binder, framework e ciclo de vida | Ordem de eventos, identidade do chamador, morte de serviço, abertura, background e fechamento. |
| Gráficos e entrada | Conteúdo de referência com tolerância explícita, coordenadas, frame e sincronização quando fizerem parte do fluxo. |
| Permissões e segurança | Comparar permissões Android e medir no próprio Mac acessos permitidos e negados, isolamento entre sessões, limpeza após falha e limites de recursos. |

Selecionar casos do CTS de acordo com os contratos implementados. Priorizar run-tests do ART que exercitem DEX/JNI isolados e testes da Bionic que meçam o comportamento da operação fornecida pelo Aether. Verificar revisão, licença, dependências do harness e o que o teste assume sobre boot, permissões e dispositivo. Publicar aprovação por caso e versão. Certificação Android exige um processo e uma cobertura distintos da suíte do Aether. [CTS](https://source.android.com/docs/compatibility/cts) · [Testes do ART](https://android.googlesource.com/platform/art/+/1be0dba41d334d3f5c0355922ca1bc60ecdb39d5/test/README.md) · [Testes da Bionic](https://android.googlesource.com/platform/bionic/+/dcbeb9470/README.md)

Para cada execução, preservar hash da fixture, revisão do Aether e upstream, backend, modo e referência, condições iniciais, resultado esperado e observado e diferenças toleradas. Testar reset de estado entre execuções. Registrar separadamente comportamento equivalente, falha observada, contrato não coberto e teste não executado. Alimentar a [matriz](../compatibility/matriz.md) com o recorte e a evidência correspondentes.

Antes de ampliar o recorte de execução, testar ELF e APK malformados, limites e overflow, caminhos inválidos, permissões de páginas, falhas de FFI e liberação após erro ou encerramento inesperado. Usar casos de código controlado para provar negação de acesso ao host e isolamento entre sessões. [Modelo de segurança](engenharia.md#segurança-e-recursos)

## Metas experimentais

Os números são pontos de partida, a revisar após a primeira linha de base. Root obrigatório e VM Android no caminho de execução do produto ficam fora do escopo.

| Métrica | Meta experimental | Como medir |
| --- | --- | --- |
| Memória ociosa do runtime | **PSS ≤ 100 MB** onde houver medição proporcional | Após estabilização, identificar runner e serviços atribuíveis à sessão. No Android de referência, usar PSS com `dumpsys meminfo`. No Mac, registrar footprint, memória residente e privada conforme disponíveis, com compartilhamento documentado. Fixar um orçamento macOS após definir métrica e coleta. |
| Cold start de APK simples | **p50 ≤ 2 s** | Medir do pedido de abertura ao primeiro frame utilizável da mesma fixture em processo novo. Anotar estado do cache e do pacote e publicar p95 e falhas. |
| CPU ociosa | **≤ 1% de um núcleo** em média | Somar tempo de CPU atribuível ao runner e seus auxiliares numa janela estável. Distinguir sessão vazia de um app com janela ociosa. |
| ARM64 puro | **≥ 95% da vazão nativa equivalente** | Comparar o mesmo corpo de instruções em ELF Android e Mach-O no mesmo Apple Silicon, com entradas e otimização equivalentes e sem chamadas a serviços no trecho medido. Medir transições em separado. |
| IPC e renderização | **Linha de base antes de fixar orçamento** | Medir latência e vazão IPC por tamanho e concorrência. Medir primeiro frame, p95 de frame time e quadros perdidos na mesma janela e resolução, com entrada e aceleração registradas. |

PSS reparte páginas compartilhadas. RSS, footprint do processo no Mac e memória privada medem propriedades diferentes. Evitar somar RSS como se fosse memória exclusiva ou comparar diretamente PSS com footprint. Para cache compartilhado ou GPU, registrar a parcela observável e o método de atribuição. [PSS no Android](https://developer.android.com/tools/dumpsys) · [Medição de desempenho na Apple](https://developer.apple.com/documentation/xcode/performance-and-metrics)

A [AET-042](../../tasks/042-bench-arm64.md) mediu a meta de ARM64 puro no Apple M3 e registrou separadamente o custo de chamada e a dispersão da vazão. A AET-024 mantém a [baseline permanente de CPU e memória da arena de heap](baseline-heap-art.md). Ela protege as verificações de memória por demanda, W^X, faltas, liberação, fragmentação e custos das formas ARM64. O histórico da AET-024 e a baseline M00 continuam aplicáveis separadamente.

Para comparações no mesmo Mac, usar o mesmo APK, ABI, modo de build, workload e sequência de ações. Incluir processos auxiliares, distinguir cold/warm e condições térmicas, repetir e publicar quantidade de amostras, p50, p95 e falhas. Se outro projeto exigir Linux ou Windows para aquele cenário, registrar teste e configuração como referência separada. [Limites dos benchmarks upstream](../research/ecosystem/matriz.md#como-interpretar-as-medições)

Antes do M06, AET-030 e AET-031 preservam o [ciclo do APK e os controles](../../tasks/evidencias/030-qgk.md) e corrigem acoplamentos com prova diferencial. Entre M06 e M07, AET-043 mede provisionamento, frio, reabertura e saída do último consumidor. AET-125 usa essa referência para estruturar ativação e liberação. AET-044 e AET-129 são experimentos condicionais posteriores. O M06 exige posse, foco, autorização e revogação conforme o ADR 072. A transferência integral do recorte da AET-119 entra na [consolidação após M06](../research/consolidacao-pos-m06.md). AET-116 retoma a coordenação do runner e ART no mesmo intervalo conforme o custo atribuído pela AET-043.

## Trilha de desempenho do runner e do ART

As tarefas [AET-095](../../tasks/095-trace-configuravel.md) a [AET-102](../../tasks/102-sincronizacao-e-codec.md) partem das medições da AET-023. Com a mesma `libart` no emulador, o Aether teve as mesmas coletas e o mesmo heap Java. As pausas de GC foram 1,7 a 1,9 vez maiores, e o tempo de processo cerca de quatro vezes maior. [Medições](../../tasks/023-dex-interpretado.md#apex-com-o-0004)

Regras comuns às tarefas da trilha:

- **Evidência antes da mudança.** Cada otimização começa pela atribuição medida do custo e só substitui o caminho atual se o ganho superar a dispersão observada entre repetições da própria baseline, sem piora fora dela nos demais cenários.
- **Mesma carga.** O ganho vale para a carga observada. Não conta remover trabalho exigido pelo contrato, reduzir verificações, usar cache que mude a semântica observável ou ajustar o harness só para o benchmark. Desligar instrumentação de diagnóstico é uma medição separada e registrada como tal.
- **Contratos e segurança.** São preservados os oráculos diferenciais, W^X, a publicação única em RX, o isolamento por thread e por sessão, as políticas da [AET-037](../../tasks/037-perfil-runner-macos.md) e a baseline do M00. Uma mudança de mecanismo atualiza a ADR correspondente.
- **Método.** As variantes rodam intercaladas na mesma sessão da máquina, com `art-high-heap-bench.py` como harness do ART e o Android de referência ao lado. Registrar amostras brutas, mediana, dispersão, build, máquina, memória livre e versão do sistema.
- **Não bloqueiam a evolução funcional.** Nenhuma tarefa funcional depende delas. Uma dependência nova exige um motivo técnico concreto registrado nas duas tarefas.


O scanner de sistema usa a procedência da partição no caminho de coleta de certificados. No M05, a concessão fixa os bytes do APK de plataforma e confere o contexto Android antes de expor o diretório. O pacote que atende a um intent privilegiado deve conservar manifesto, autorização, identidade de assinatura e localização coerentes com essa plataforma. A comparação dos titulares no AVD é uma prova de referência independente da admissão no host. [AET-030](../../tasks/030-inicializacao-sessao.md#varredura-do-pacote-da-plataforma)
