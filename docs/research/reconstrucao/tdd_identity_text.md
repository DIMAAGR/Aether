# AET-247 · Identidade do container

A projeção também identificou a remoção de signature/verifier.rs::hex_digest. signature/mod.rs preserva o nome como alias de admission::hex para cache, contents e verifier. O predicado continua exigindo 64 dígitos hexadecimais minúsculos. Esta retirada está fora das seis chaves originais.

Onda 2 sobre cb439cd7. A fila de Pacotes registra seis nomes para este recorte. A revisão encontra sete corpos alterados e a retirada de um predicado local. Linhas da árvore de trabalho.

| Corpo | Operação e limite |
|---|---|
| android/admission/digest.rs 50, hex_text | Verifica comprimento antes da passagem pelos bytes. Só dígitos e a–f. Sem alocação. |
| 58, hex | Fixa 64 bytes. bind_session verifica o APK, o assinante e os splits. Cada digest é uma entrada distinta. |
| environment/manifest.rs 75, container_package | Verifica até 230 bytes antes de package_name. O limite pertence ao container. |
| 116, Manifest::parse | Verifica o pacote principal e o digest. O identificador de 32 usa hex_text. |
| 297, Details::take | Valida os itens de signers e lineage. Preservar a verificação por valor. |
| 386, splits | Verifica nomes, ordem, repetição e digest. O getter Manifest::splits em 199 continua intacto. |
| 416, ManifestInstallSource::parse | opt_pkg valida cada origem opcional com a mesma regra. Segundo parse ausente da chave original. |

As duas fachadas mod.rs expõem os predicados. A substituição reduz duplicação de política. Não há evidência de ganho de T0→T8 nem justificativa para agendar tarefas por string. Outros limites espalhados pelo Core continuam no encaminhamento 3.

R247-IDT1 e IDT2 exercitam caixa, comprimento e os dois caminhos de pacote nos limites 230 e 231 e com nomes inválidos. O controle de corpos de admissão foi de 37 para 38. Comparação individual contra HEAD mostrou apenas hex e hex_text. [Recibos e limites](concorrencia_abertura.md#pacotes).
