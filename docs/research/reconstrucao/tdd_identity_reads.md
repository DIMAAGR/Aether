# AET-247 · Consulta de identidade sem cópia do certificado

## Escopo e plano de IDP5

Na revisão `33b766c6`, `src/subsystems/android/package/authority/others.rs` tem blobs distintos no índice (`c53dd341216f116ee91595f4a115c6cf9eae839c`) e no checkout (`22bdfba772bea8f46b9fcb6d6e1c862debd1acbb`). O delta local restringe-se aos testes. A transformação proposta atua somente na importação e nos corpos anteriores a cfg(test), em cópias privadas dos dois blobs identificados. Exigir igualdade integral do sufixo congelado de cada um, da implementação entre ambos, e preservação da diferença local. A aplicação no checkout e no índice pertence ao coordenador.

Em `authority/state.rs:151`, identity recebe a requisição já despachada. A seleção anterior por named permite admitir os pacotes visíveis. A leitura posterior dos argumentos em identity valida o comando. Conservar ambas. `others/admission.rs` decide named_app, app_of, other e seen. `projection.rs:117` pode consultar o inventário externo em absent. Mesmo nome repetido mantém as duas consultas e seus resultados independentes. GET_NAME_FOR_UID não consulta assinatura. HAS testa evidência real mesmo no tipo desconhecido, depois de validar o final do pedido. Manter o ramo de compatibilidade sujeito aos predicados existentes e avaliar o histórico em ordem até o primeiro acerto. CHECK conserva a distinção entre pacote ausente, plataforma, outro usuário e certificado indisponível, sem usar a projeção de compatibilidade. `parcel_info/permission.rs:199` expõe certificate e past, com oldest retornando uma fatia emprestada.

A proposta substitui cópias de DER por empréstimo de SigningInfo de cada posição, uma consulta por posição, conserva a prioridade da primeira ausência e reutiliza `shared/algorithms/digest.rs::digest_hex` para o argumento já fornecido em bytes. Sem alteração de SHA-256, aceitação por digest de APK, cache de identidade, atalho de comprimento ou mudança em microg. Preservar a ordem de leitura, erro, comparação de certificado real e fallback de rotação. Reverter apenas a faixa de produção de cada versão se qualquer erro, resposta, recusa ou identidade variar.

O piloto `tests.reconstrucao.identity_reads.IdentityReads.test_identity_reads` deve extrair o código real com leitor e escritor de Parcel em uma unidade inerte, medir cópias, leituras e formatações e injetar decisões determinísticas de digest, compatibilidade e inventário. Comparar respostas e exceções, UID e nome, truncamento, bytes adicionais, assinatura ausente, tipo desconhecido, plataforma e pares rotacionados. Red por custo redundante na versão atual. Green e Refactor em cópias privadas. Nenhum pacote instalado, processo Android ou Binder real.

## Observação e recibos

Em macOS 27.0 ARM64, Python 3.11.6, rustc 1.100.1, executar da raiz `~/.local/share/aether-context-tools/bin/evidence-run nice -n 15 python3 -B -m unittest tests.reconstrucao.identity_reads.IdentityReads.test_identity_reads`. Um processo de compilação por vez. Os recibos privados têm prefixo `run-20261229-`.

| Etapa | Recibo | Resultado |
|---|---|---|
| Red | 060612.54SS6DKU e 060624.Afv67OYo | Ambos falharam na contagem final, depois dos controles funcionais. O segundo removeu dois avisos de visibilidade da montagem inerte. |
| Transformação coordenada | 060637.s5Ww6HnN, 060637.t9jsFinP e 060638.r2SLMdKN | As duas entradas originais foram aceitas, o delta local e a separação do índice foram preservados. |
| Prova privada concorrente | 060642.rMS7cFF1 | O seletor isolado na cópia transformada do índice passou. O comando completo retornou 1 porque a segunda entrada já era a versão transformada do checkout. A guarda de origem recusou reaplicação antes de escrever. Não contar o comando inteiro como sucesso. |
| Green no checkout | 060647.RqfKN964 | Retorno 0, uma prova. |
| Refactor no checkout | 060654.pfEuZA7V | Retorno 0 depois de documentar fronteiras da montagem e exigir também o uso de digest_hex no consumidor. |

Novos blobs do índice `485efd4db7a5413e06c08e27a3e5d3af258e845c` e do checkout `842f2d1b57b747faf4f1289a4ddb465d2b0e0beb`. A conferência adicional comparou byte a byte as duas faixas de produção e verificou o sufixo de teste do índice contra o original. O segundo recibo da transformação confirma a preservação do delta local. Nenhuma gravação de produto pelo piloto ou alteração dos testes existentes.

Em 27 chamadas HAS/CHECK mais GET_NAME_FOR_UID, o contador de cópias explícitas de certificado em identity caiu de 19 para 0, os acessos a signing.as_ref de 44 para 22 e as formatações por byte de 128 para 0, mantendo três consultas ao provedor e três chamadas do predicado de compatibilidade. O bloco isolado de HAS por UID com correspondência direta de 4 KiB e resposta já reservada caiu de uma alocação fresca para zero. O custo de construir a representação hexadecimal em String continua na consulta por digest. Nenhum resultado de tempo inferido.

O piloto extrai identity, consultas de visibilidade e propriedade, finish, métodos do Reader e Writer, oldest e o codificador hexadecimal reais. Ele fornece conteúdo inerte em vez de digests reais e usa um predicado de compatibilidade substituto para distinguir rotas. Reproduz o enquadramento de sucesso e exceção em torno do método e compara os bytes completos. A montagem não valida criptografia, credenciais, execução de microg, interface Binder, filtragem prévia de objetos ou instalação. Os testes de autorização dessas fronteiras permanecem separados. O novo helper real_signing só devolve o empréstimo da evidência presente ou o erro anterior. A consulta por nome continua sujeita às duas buscas independentes mesmo com nomes repetidos. Nenhuma alteração de autoridade, de identidade externa ou dos métodos de projeção.
