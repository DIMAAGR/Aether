# Recomendações para a arquitetura

**Proposta.** Adotar arquitetura híbrida por contrato. Priorizar execução direta de ELF ARM64 compatível e experimentar ART Android original como uma rota para preservar DEX, JNI e classes. O conjunto de componentes de runtime, transporte IPC, serviços do framework e integração macOS pode conter AOSP direto, adaptações, componentes existentes e implementações equivalentes, conforme evidência de cada caso.

A comparação não encontrou prova de um ART ELF Android ARM64 original funcionando no macOS. Mac.apk é a evidência mais próxima para código nativo no mesmo host, usando HotSpot e conversão DEX. Stone e WinAnd dão precedentes úteis para ART ELF em outro host e outra ABI, com níveis diferentes de maturidade. Gesher e Reveny dão precedentes de compilar ART para o host. apklayer mostra uma composição híbrida mais ampla em Linux e explicita o trabalho de JNI, identidade, Binder e gráficos. Isso sustenta experimentar ART original, mantendo alternativas com critérios próprios. [Evidências por projeto](projetos.md)

## Escolhas por fronteira

| Solução | Classificação | Condição para o Aether |
| --- | --- | --- |
| ABI e loader ELF mínimo em Rust, com testes diferenciais | **Adaptável** a partir de padrões e testes vistos em WinAnd, Reveny e RustyDroid | Implementar o próprio recorte Darwin. Quem resolve símbolos e quem executa código deve ficar explícito na prova. Avaliar cada fixture, licença e dependência antes de incorporar. |
| ART ELF e classes AOSP de uma build coerente | **Dependente de experimentação** | Driver headless, DEX interpretado e resultados equivalentes na referência. Medir entrada dinâmica, TLS Bionic, sinais e o subconjunto de UAPI efetivamente chamado. |
| ART recompilado em Mach-O | **Dependente de experimentação**, alternativa de runtime | Se o ELF original parar numa fronteira concreta, testar a mesma fixture e comparar manutenção, JNI com ELF e disponibilidade de plataforma. Gesher e Reveny são referências de outros hosts. |
| DEX → JVM e sombras/reimplementações | **Referência conceitual** e possível controle comparativo | Útil para testar bootstrap de API com outra estratégia. Avaliar reflexão, exceções/monitores, class loaders, comportamentos de ART e JNI antes de escolher como alternativa de produto. |
| VM DEX própria como caminho principal ou tradução de CPU como requisito inicial | **Incompatível com a prioridade inicial de pesquisa**, com técnicas reaproveitáveis | Interpretar DEX é compatível com execução direta das bibliotecas ARM64. Descartar a obrigação de construir uma VM própria ou traduzir CPU antes de validar ELF direto. |
| Binder Mach e usuários de Binder em espaço de usuário | **Referência conceitual** e **adaptável** por interface | Definir primeiro o consumidor. Comparar chamadas, credenciais, descritores, referências e morte remota. Mach IPC é candidato a transporte, sem assumir que transporte reproduz Binder. |
| ANGLE, MoltenVK e Robolectric como ferramenta de teste | **Reutilizáveis diretamente** dentro de seus contratos estreitos | Integrar como dependências separadas, após prova de extensão, formato e ciclo de vida quando gráfico. Usar Robolectric em teste gerenciado, com referência Android para alegação de equivalência. |
| Stack Linux de Waydroid e mediação Linux de apklayer/Reveny | **Incompatíveis como backend macOS direto** | Usar como referência de contratos e testes. O requisito de kernel Linux como parte do ambiente impediria o caminho de produto. |
| Fontes de Mac.apk, apklayer, Stone, winedroid, Gesher e dependências upstream | **Sujeitas a restrições de licenciamento** | O reúso depende de arquivo, revisão e modo de integração. AGPL/GPL, licenças proprietárias, exceções, avisos e licenças dos componentes repacotados precisam de análise. |

## Provas que decidem a rota

1. **ELF direto e isolamento básico.** Manter a fixture ARM64 de 16 KiB, sem dependências. Verificar dois valores corretos, rejeição de 4 KiB e mapeamento W^X sob assinatura identificada. Provar contenção de falha separadamente de acesso a filesystem, IPC e rede.
2. **Dependência real e ABI.** Exercitar uma importação, RELRO/TLS quando necessários, sinais e uma operação Linux observável. Anotar se o caminho observado chamou biblioteca, entrou em syscall diretamente ou exigiu adaptação binária. Distinguir TLS, `x18` e tamanho de página em medições independentes, com restrições reais do host.
3. **Escolha de runtime.** Comparar saída, exceção e JNI de uma fixture no Android de referência e na rota de ART ELF. Se bloquear, registrar o primeiro contrato faltante, a manutenção prevista e uma reprodução mínima. Usar a mesma fixture para o porte Mach-O ou para uma rota gerenciada alternativa quando a comparação for viável. JIT continua sendo uma prova separada.
4. **Primeiro app e Flutter posterior.** Começar com Activity e janela 2D e medir ordem de callbacks, pixels, entrada e conclusão. Para Flutter, escolher um APK próprio de release, identificar ABI nativa e exigir carga da engine/Dart AOT, frame, interação, retorno de background e um caso JNI ou plugin/FFI. Registrar cada verificação para evitar generalização a partir de detecção ou captura de tela.
5. **Comparação de recursos.** Quando houver duas rotas equivalentes, medir tempo frio até inicialização e primeiro frame, tempo quente, falhas e memória do conjunto de processos. Registrar mediana, dispersão, número de amostras, configuração do host, build e separação de memória privada, compartilhada e GPU conforme observável.

## Revisão dos ADRs existentes

| ADR | Recomendação | Por quê e condição de revisão |
| --- | --- | --- |
| 001 · Compatibilidade da plataforma | **Manter** e explicitar seleção híbrida | As rotas com maior cobertura combinam contratos originais e adaptados. Adotar componentes por capacidade e manter o APK original como entrada. |
| 002 · Monólito modular e núcleo mínimo | **Manter como proposta** | Os ecossistemas mostram a utilidade de fronteiras ELF, runtime e host. Extrair crates ou processo só quando houver necessidade de build, teste, distribuição ou isolamento. |
| 003 · CLI supervisora e runner filho | **Manter**, com revisão na política do runner | Mac.apk, Stone e Gesher demonstram composição por processos. Validar credenciais e negações no Mac antes de declarar sandbox. Introduzir broker persistente quando um consumidor realmente exigir. |
| 004 · Primeira função ELF ARM64 | **Manter** | É a prova limpa de execução direta e da política executável no host. Loader geral, syscall intercept e dynamic linker completo ficam fora desse marco. |
| 005 · Prioridade para ART ELF original | **Revisar após a prova**, preservar a preferência inicial | Tornar explícitas as rotas ELF Android, Mach-O e tradução gerenciada. Descartar exclusividade de um runtime por arquitetura. Escolher após observar a primeira dependência que bloqueie a fixture ou sua execução equivalente. |
| 006 · 16 KiB e fronteiras de memória | **Manter** | A granularidade reduz escopo e preserva W^X. Um modo moderno de 4 KiB é hipótese de host futura, condicionada à demanda, assinatura, suporte e teste. |

Antes de copiar código ou distribuir um componente, identificar origem, licença do arquivo e da revisão, avisos, dependências, patches e obrigações do modo de distribuição. Commits históricos e recentes do mesmo projeto podem ter termos distintos. Esta revisão identifica candidatos, com aprovação técnica e de licenciamento ainda dependente do componente selecionado.
