# Identidade e versionamento

**Decisão aprovada.** O Aether implementa compatibilidade com a plataforma Android sobre sistemas hospedeiros. Cada app encontra o subconjunto de contratos de que precisa. A CLI e a infraestrutura de compatibilidade são escritas principalmente em Rust. C, C++, Java e Assembly podem entrar por componente quando o reaproveitamento reduzir o custo total de reproduzir o comportamento. [ADR 001](../decisions/decisoes.md#adr-001--implementar-a-compatibilidade-da-plataforma-android)

**Execução por aplicativo.** Em cada revisão, separar o contrato Android, a implementação upstream, a autoridade do Aether, o recurso do host e os acoplamentos transitórios ao dispositivo. O Aether decide admissão, identidade, autorização, aquisição por consumidor, execução e encerramento. A prontidão deriva das capacidades legitimamente disponíveis para a operação. [ADR 073](../decisions/decisoes.md#adr-073--execução-por-aplicativo)

O Aether inicia capacidades por sessão e por dependência. Imagens de Android, boot tradicional, distribuições/ROMs Android para desktop e emulação de aparelho ficam fora do produto. Um dispositivo, uma build AOSP ou um ambiente de teste pode fornecer a referência externa de um contrato. O suporte a páginas de 16 KiB no Android 15, por exemplo, serve para definir e validar a granularidade inicial dos ELF ARM64. [Páginas de 16 KiB no AOSP](https://source.android.com/docs/core/architecture/16kb-page-size/16kb)

| Dimensão | O que registrar |
| --- | --- |
| Versão do Aether | Versão ou revisão do próprio projeto que produziu a evidência. A fase documental antecede uma versão executável. |
| Nível de API Android | Para cada API ou grupo testado, registrar assinatura, faixas realmente exercitadas e níveis de API usados como referência. Registrar também `minSdkVersion` e `targetSdkVersion` da fixture quando aplicável, além do comportamento dependente de target SDK. |
| Revisões upstream | Origem, tag/commit, variante de build, dependências e hashes dos artefatos reaproveitados. Uma revisão de auditoria de fonte pode diferir da revisão de um componente efetivamente integrado. |
| Capacidade implementada | Contrato, subconjunto, backend, configuração e estado de implementação. Uma API presente ou um símbolo resolvido são evidências limitadas. |
| Compatibilidade binária | Formato, ABI, arquitetura, alinhamento, símbolos, relocações e cargas aceitos sem alterar o artefato do app. |
| Compatibilidade comportamental | Resultados, erros, efeitos observáveis, ciclo de vida, concorrência e restrições comparados com a referência. |

Uma afirmação pública de suporte exige evidência para o recorte nomeado. Uma classe DEX que roda ou um APK que abre pelo terminal sustenta o caso testado. Uma alegação para um nível de API inteiro exigiria cobertura da superfície e do comportamento desse nível. `SDK_INT` e feature flags, quando necessários, têm efeito na escolha de caminhos executados pelos apps e precisam de uma política testada por perfil. A política ainda está aberta. [Manifesto e níveis de SDK](https://developer.android.com/guide/topics/manifest/uses-sdk-element) · [Mudanças de comportamento por target SDK](https://source.android.com/docs/setup/contribute/api-guidelines) · [Matriz de compatibilidade](../compatibility/matriz.md)
