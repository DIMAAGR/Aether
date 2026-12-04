# Matriz de compatibilidade

A matriz registra capacidades por revisão do Aether, backend e fixture. Os estados abaixo distinguem artefatos verificados de capacidades executadas. A evidência local cobre o build e a inspeção da primeira fixture. Nenhum nível integral de API é declarado como suportado. [Identidade e versionamento](../foundation/identidade.md) · [Critérios das provas](../roadmap/roadmap.md)

| Contrato e capacidade | Backend e recorte | Compatibilidade binária a medir | Compatibilidade comportamental a medir | Estado |
| --- | --- | --- | --- | --- |
| BIN · Fixture ELF para o primeiro marco | macOS ARM64, NDK r28c e páginas de 16 KiB | Build reproduzível, ELF AArch64 e símbolo exportado verificados | Retornos esperados documentados | Inspeção verificada. [AET-001](../../tasks/001-fixture-elf-arm64.md) |
| BIN · Native Probe com e sem APK | macOS ARM64, ELF de 16 KiB | Hash do ELF isolado e da biblioteca do APK | Retorno 42 pelo runner e teste com valor de controle | ELF isolado: execução observada, `42` e controle `7`, com o SHA-256 do binário carregado no relatório. APK: biblioteca extraída de `lib/arm64-v8a/libprobe.so` com o mesmo hash do artefato isolado e retorno `42` pelo mesmo runner. Mapeamento direto do APK não exercitado. [AET-065](../../tasks/065-native-probe-42.md) · [AET-066](../../tasks/066-native-probe-apk.md) |
| BIN · ELF mínimo | macOS ARM64, ELF Android `arm64-v8a` compatível com 16 KiB | Carga da biblioteca própria e chamada do símbolo | Retorno esperado e rejeição controlada de arquivos inválidos | Execução observada para `int64_t f(int64_t, int64_t)` na fixture, com proteções efetivas `r--`, `r-x` e `rw-`. Assinatura ad-hoc local. [AET-002](../../tasks/002-execucao-elf-minima.md) |
| BIN · Dados, BSS e proteção de segmentos | macOS ARM64, ELF de 16 KiB sem relocações nem RELRO | Três `PT_LOAD` (R, R E, RW) com BSS além das páginas do arquivo | Valores de `.data`, BSS zerado e gravável, proteções efetivas e faltas em acessos proibidos | Execução observada: `.data` 50, BSS zerado em 64 KiB, `r--`, `r-x` e `rw-` pelo kernel e `SIGBUS` em escrita em `r--` e `r-x` e em execução em `rw-`. W+X, segmento sem leitura e pilha executável rejeitados antes do mapeamento. Comparação com o linker do Android 15 pelo código-fonte: mesmo conteúdo visível, bytes de preenchimento de página diferentes. Execução no Android pendente da AET-005. [AET-006](../../tasks/006-segmentos-e-protecoes.md) |
| BIN, LNX · ELF exclusivo de 4 KiB | macOS ARM64 de 16 KiB | Admissão fora do recorte | Diagnóstico antes da execução | Fora do recorte inicial |
| BIN, LNX · Linking, ABI, Bionic e TLS | macOS ARM64, bibliotecas Android selecionadas | Símbolos, relocações, namespaces e entrada dinâmica | Isolamento de TLS, sinais, sincronização e erros | Planejado |
| RUN · DEX interpretado | macOS ARM64, ART ELF original e bibliotecas coerentes | Carga de ART e artefatos de classes da prova | Saída, exceções e status comparados à referência | Dependente de prova |
| RUN · JNI e JIT | macOS ARM64, perfis próprios por capacidade | ABI JNI e mapeamentos executáveis | Resultado JNI e publicação segura de código | Dependente de provas separadas |
| FWK, SVC, HW · APK próprio | macOS ARM64, fixture de Activity | APK, DEX, recursos e bibliotecas exigidas | Serviço mínimo, ordem dos callbacks, janela e entrada | Planejado |
| ENV · Inventário de APK | macOS ARM64, APK próprio, inspeção estática | ZIP, manifesto binário, DEX e bibliotecas por ABI | Pacote, Activity inicial, DEX, ABIs e rejeição de ZIP truncado, duplicado, com caminho inválido ou acima dos limites | Inspeção verificada na fixture. Assinatura do APK não verificada. [AET-020](../../tasks/020-inventario-apk.md) |
| BIN, RUN, ENV · Diagnóstico | macOS ARM64, inspeção e execução controlada | Formato, ABI, alinhamento e dependências declaradas | Falha localizada por etapa, símbolo ou contrato | Verificados truncamento, ABI errada e alinhamento de 4 KiB antes do mapeamento. `SIGTRAP` no filho foi reportado pela CLI com saída 5. [AET-003](../../tasks/003-validacao-cli.md) |
| ENV, SEC · Fluxo de desenvolvimento | macOS ARM64, sessão ADB autorizada e APK Flutter de debug | ABI do app e conjunto de comandos da versão testada do SDK | Descoberta, instalação, logs, hot reload, reset e revogação | Dependente de provas futuras |
| SEC · APKs de terceiros | macOS ARM64, runner distribuído a validar | Admissão de artefatos sujeita ao perfil | Identidade e negação efetiva de acesso a recursos | Fora do recorte inicial |
| BIN, LNX, HW · Porte Windows | Arquitetura e ABI por definir | A definir | A definir | Adiado |

Para cada resultado novo, registrar separadamente:

- Revisão do Aether, backend, versão do host e configuração de assinatura quando relevante.
- Contrato, fixture e suas características, como ABI, alinhamento, APIs chamadas, nível de API de referência e `minSdkVersion`/`targetSdkVersion` quando aplicáveis.
- Revisões upstream, variante de build, hashes dos componentes e dependências relevantes.
- Capacidade efetivamente implementada e seu recorte, evidências binárias, evidências comportamentais, limitações, passos de reprodução e resultado observado.

A aprovação de uma dimensão não implica aprovação das demais. Um símbolo visível é evidência binária. A equivalência de retorno, erro e efeitos exige outra evidência.
