# Consolidação antes da AET-008

A meta é 100% de equivalência comportamental nas capacidades válidas declaradas. Uma diferença explicada continua contando contra equivalência estrita. A política de segurança tem seu próprio indicador. As medições abaixo se referem ao macOS 27.0 (26A428) ARM64 e ao Android 15 API 35 ARM64 de 16 KiB identificado pelo lock. [Referência](../../tests/differential/reference.lock) · [Contagem convencional](../../tests/differential/resultados/pre-aet-008-correctness.json) · [Execução anterior](../../tests/differential/resultados/aet-007-android15-16k.json) · [Execução da consolidação](../../tests/differential/resultados/pre-aet-008.json)

## Indicadores

| Medida | AET-007 | Consolidação |
| --- | --- | --- |
| Implementation Correctness | 71 testes passaram | 85 passaram de 85 executados e 85 descobertos pelo Cargo |
| Supported Compatibility | Sem escopo formal versionado | 23/27 (85,2%) |
| Overall Differential Compatibility | 27/37 (73,0%) pelo comparador anterior | 29/38 (76,3%). Nos mesmos 37 casos, 28/37 |
| Execution Coverage | 36/37 | 38/38 |
| Security Conformance | Sem indicador separado | 9/9 |
| Baseline Conformance diferencial | 37/37 classificações esperadas | 38/38 classificações esperadas |

O manifesto define previamente o oráculo, o escopo suportado e os casos de segurança. O escopo inclui chamadas válidas, dados, BSS, ponteiros relativos, extração nativa do APK e a semântica observável de proteção nas fixtures admitidas. Inclui os quatro sinais ainda diferentes. O novo caso é a tentativa de executar na pilha. O modo estrito exige equivalência de todos os casos selecionados. A mudança em `elf_4k` corrige uma equivalência anterior atribuída somente pelo código de saída. [Manifesto](../../tests/differential/cases.tsv) · [Comandos](../../tests/differential/README.md)

## Casos revisados

| Caso | Aether / Android | Diagnóstico, impacto e decisão |
| --- | --- | --- |
| rodata_write | SIGBUS / SIGSEGV | Escrita em dados somente leitura bloqueada nos dois hosts. Tradução do sinal entregue ao convidado exige contexto e handler na AET-017. |
| text_write | SIGBUS / SIGSEGV | Escrita no texto RX bloqueada. Preservar as proteções e traduzir a semântica de falta no M02, AET-017. |
| data_execute | SIGBUS / SIGSEGV | Execução de dados RW bloqueada. Mesmo requisito de entrega de sinais na AET-017. |
| relro_write | SIGBUS / SIGSEGV | Escrita explícita no início do RELRO após selagem. AET-017 cobre o sinal. O verificador confere o destino da instrução na fixture. |
| segment_no_read | Rejeição antes do mmap / retorno 50, região de texto observada como `--x` no Android de referência | Limitação medida no backend macOS para PROT_EXEC. Manter admissão conservadora. Rever em AET-015 se houver primitiva do host que preserve o contrato de leitura e a execução direta. |
| stack_exec | 50 / 50 | Pedido de pilha executável ignorado. As duas consultas ao kernel mostram `rw-`. A fixture adicional com o mesmo pedido obteve SIGSEGV tentando executar na pilha. Q10 resolvida para esta capacidade na AET-006. |
| probe_apk | 42 / 42 | O comparador envia o mesmo APK ao Android, extrai a mesma entrada e chama o símbolo no ELF. Confere os hashes do contêiner e dos bytes internos. Escopo da AET-066. Instalação e ciclo de vida de Activity pertencem a provas posteriores. |
| reloc_target_text | Rejeição / SIGSEGV no linker | Destino da escrita de relocação em texto. AET-007 mantém a verificação de destino gravável antes da carga. Diferença intencional de segurança. |
| relro_in_text | Rejeição / SIGSEGV | RELRO malformado sobre texto. No Android a proteção final remove execução e a chamada falha. AET-007 exige RELRO contido em segmento gravável. Diferença intencional de segurança. |
| reloc_abs | Rejeição / 7 | Limitação temporária de resolução simbólica. AET-008 deve obter o retorno real, preservando o caso e o oráculo. |
| elf_4k | Rejeição por alinhamento / rejeição em dlopen com diagnóstico de tabela de hash ausente | Divergência aceita para esta fixture. A decisão é rejeitar antes do mapeamento e manter os dois diagnósticos na baseline. AET-061 é condicional à necessidade de um app real. |

Os quatro casos de sinal mantêm as falhas nativas reais e a validação de permissões. Seu custo futuro de tradução depende da fronteira de sinais. A admissão de entradas malformadas tem custo na carga. A extração do APK e a verificação de hash têm custo de I/O e CPU durante preparação. Esta revisão mediu comportamento e permissões. Benchmarks ficam na AET-042.

### Evidência da proteção somente executável

1. **Pedido ELF**. O segmento de texto do caso `segment_no_read` tem PF_X e carece de PF_R e PF_W. O loader do Aether rejeita esse perfil antes do mapeamento.
2. **Proteção aplicada no experimento independente do loader**. O processo pediu `mprotect(..., PROT_EXEC)` para a página do teste. A consulta `mach_vm_region` devolveu proteção 5, ou `r-x`.
3. **Acesso observado**. Uma leitura volátil no filho devolveu o byte 42, com saída normal. A página continuou sem escrita, respeitando W^X. O contrato de bloqueio da leitura ficou sem suporte neste host. O caso Android mede as permissões em maps e a chamada da função. O experimento de leitura descrito aqui foi executado no Mac.

Fonte do experimento reproduzível em [execute-only.c](../../tests/differential/host/execute-only.c). Compilar com `clang tests/differential/host/execute-only.c -o /tmp/aether-xom` e executar o binário. Saída observada: `protection=5 read_exit=42 signal=0`. A decisão preserva a execução direta, sem instrumentação de instruções.

## Fundação e ferramentas

- **Ownership corrigido e verificado.** A reserva mantém o vetor sob RAII. A reserva só cede a propriedade após sucesso de munmap. Um erro preserva a propriedade para o Drop. Uma falha persistente no destrutor encerra o runner após destruir os metadados. Um erro de inspeção posterior ao sucesso nunca libera de novo o intervalo. Um teste com endereço desalinhado verifica a rejeição pelo kernel, o intervalo ainda ocupado e a liberação pelo Drop. Drop libera os metadados nos dois caminhos. O teste isolado repete carga e liberação, conta blocos vivos e verifica a reutilização do intervalo. [Implementação e testes](../../src/platforms/macos/memory/mod.rs)
- **Relocações e limites.** O addend original é assinado. O destino da escrita precisa caber alinhado em um segmento gravável. O valor gravado é `(base_host − primeira_página_ELF + addend) mod 2⁶⁴`. O loader pode produzir um valor negativo relativo à base, one-past ou situado numa lacuna sem desreferenciá-lo. O relatório discrimina segmentos, fim exclusivo, reserva e exterior. Os três tetos de arquivo, vão e endereço virtual estão definidos separadamente em 64 MiB. [ABI ARM64](https://github.com/ARM-software/abi-aa/blob/main/aaelf64/aaelf64.rst) · [Bionic, Android 15](https://github.com/aosp-mirror/platform_bionic/blob/android-15.0.0_r1/linker/linker_relocate.cpp) · [Testes](../../tests/relocations.rs)
- **Invariantes.** Campos de segmentos, símbolos e relocações têm visibilidade restrita. A iteração une o segmento aos bytes da imagem que o validou. O cálculo do endereço do símbolo confere subtração e limites. Na chamada unsafe, a proveniência do símbolo da mesma imagem continua sendo precondição do chamador.
- **Fixtures.** A implementação recebida usa STR explícito no RELRO e leituras pelo tipo declarado, com verificação por disassembly. O novo hash da biblioteca relativa começa com `145ef35a`, contra `59652242` no resultado anterior. Os testes e a mutação de DT_RELAENT acompanham o novo layout. Um lock entre processos protege a geração automática nas suítes convencionais, inclusive o diretório de trabalho do empacotador. [Layout e hashes](../../tests/fixtures/elf-reloc/README.md)
- **Comparador.** Para chamadas válidas, exige valor de referência, regiões contíguas, permissões válidas, extensão completa, hash e liberação positiva pelo kernel. Para falhas por sinal, registra limpeza por término. Rejeições comparáveis exigem a etapa e a causa previstas. O JSON identifica evidência insuficiente, liberação ausente ou falha, casos não executados e diferenças conhecidas. A instalação do runner exige sucesso das operações ADB e conferência de SHA-256. A execução remota tem timeout de 15 s e cada comando de transporte do driver tem limite local de 30 s.
- **Contrato estruturado.** O consumidor de automação existe. O driver converte linhas observáveis em tipos e persiste JSON versionado, inclusive quando o filho termina por sinal. A CLI já faz flush antes de invocar a função. AET-021 deve avaliar um protocolo incremental produzido diretamente pelo runner se novas observações tornarem ambígua a análise textual. A fronteira atual atende ao comparador com testes, sem um serviço global de eventos. [Critérios QGK](../architecture/qgk.md#18-critérios-para-introduzir-abstrações)

## Caminho crítico

AET-007 e a baseline M00 foram revalidadas. A direção da consolidação foi aprovada. O fechamento da [AET-008](../../tasks/008-importacao-elf.md) registra os resultados posteriores e a correção de ownership. A prova de ABI segue na AET-009. A decisão sobre tradução de sinais segue na AET-017.
