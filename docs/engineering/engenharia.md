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
| Upstream First | Preferir correções e adaptações upstream quando couber. Para código externo, registrar origem, revisão, licença, avisos e patches locais. Comparar manutenção do porte com o custo de uma adaptação pequena. |
| Menor privilégio e compatibilidade por testes | Dar ao runner acesso apenas ao necessário. Publicar suporte a um comportamento com caso reproduzível, referência e limites conhecidos. |

## Segurança e recursos

Tratar APKs, ELF, código executado e mensagens do runner como entradas potencialmente hostis. Na primeira prova, a execução fica restrita a artefatos próprios e controlados. O processo filho contém falhas como sinais e encerramentos anormais. Restrições de arquivos, rede, descritores e dispositivos exigem mecanismos do hospedeiro. O candidato a investigar no macOS é a configuração do runner com App Sandbox e entitlements mínimos, considerando o modo de assinatura e memória executável. [App Sandbox e arquivos](https://developer.apple.com/documentation/security/accessing-files-from-the-macos-app-sandbox) · [JIT no Apple Silicon](https://developer.apple.com/documentation/apple-silicon/porting-just-in-time-compilers-to-apple-silicon)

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

1. **Unidade.** Testar parsers, aritmética de limites e regras puras com entradas válidas e inválidas. Aplicar fuzzing aos parsers quando sua superfície crescer, sem executar os dados gerados.
2. **Integração no Mac.** Testar o caminho da CLI até o runner com fixtures próprias e reproduzíveis. Verificar retornos, proteção de páginas, invalidação de entradas, isolamento de falhas e ausência de recursos pendentes após o término.
3. **Comparação com Android de referência.** Rodar a mesma fixture para validar valores, erros, efeitos de arquivos, TLS, IPC e ciclo de vida conforme cada capacidade é adicionada. Um build de referência do Android pode ser utilizado fora do caminho de execução do Aether.
4. **Regressão e desempenho.** Guardar a menor fixture que reproduza uma falha. Quando houver comportamento estável, medir startup, memória e caminhos de chamadas relevantes com hardware, versão, configuração e método registrados.

Salvar para cada prova o código-fonte da fixture, revisão do Aether, versões de compilador e NDK, referência Android por contrato, níveis de API quando relevantes, revisões upstream, arquitetura, tamanho de página e assinatura quando relevante e resultados esperados e observados. A [matriz](../compatibility/matriz.md) aponta para a evidência e mantém as limitações explícitas.

Os critérios por etapa para diagnóstico, conformance diferencial e metas experimentais ficam no [plano de validação](validacao.md).
