# AET-107 — Separar responsabilidades do loader e do runner

**Estado** — Concluída.

**Dependências** — [AET-104](104-contratos-origem-worker.md)

## Entrega do lote 4

4a. `loader.rs` → fachada do dono + `segments` e `binding`. 4b. `runner.rs` → fachada de execução + `input` e `report`. Podem seguir independentemente após 1.

## Critérios de conclusão e validação

A–D. Testar importação, RELA, RELRO, init/fini e liberação nas mesmas ordens. Conferir relatório parcial antes de falha do convidado, tamanho máximo de entrada/provedor e limite de 16 relocações listadas. Reverter o submódulo com suas chamadas. Medir preparo e chamada quando o release do caminho mudar.

Executar e registrar os conjuntos aplicáveis do [plano A–F](../docs/research/architecture-migration.md#validações-reproduzíveis) e a [baseline M00](../docs/engineering/baseline-m00.md). O [mapa de responsabilidades](../docs/research/architecture-proposal.md#árvore-proposta-e-destinos) fixa as fronteiras.

## Unidade de rollback

Um commit por extração de segmentos, binding, entrada e relatório.

## Resultado estrutural

`LoadedImage` continua dona da reserva, da dependência e dos vetores de init/fini. A implementação inerente em `segments.rs` prepara os PT_LOAD e os stubs, e a de `binding.rs` resolve símbolos, escreve RELA e sela RELRO. A fachada mantém a ordem de carga e rollback, a chamada e a liberação observável. O runner conserva as decisões de admissão, consulta das proteções efetivas, recusa de W+X, chamada e flush. O relatório escreve no mesmo `Write` durante a execução. A leitura conserva o limite de 64 MiB, a validação de arquivo regular e as flags de abertura do provedor. Cada uma das quatro extrações tem seu próprio commit.

### Casos de fronteira da CLI

Seis chamadas do binário release foram comparadas com a AET-106. Para a biblioteca de prova adicional, o NDK r28c compilou sob `target` um ELF de 16 KiB com uma tabela de dezoito ponteiros relativos e uma função que retorna 42. O runner listou 16 entradas, informou as duas restantes, retornou 42 e confirmou a liberação. A mesma imagem serviu aos dois lados (SHA-256 `f12fe1ae127feb5d9f7cf567a87634046708eebb6e3374c6cb72a5169cab1149`). A fixture histórica de trap registrou a chamada, seguida de SIGTRAP e status 5. Os quatro casos de tamanho usaram arquivos locais esparsos. Com 64 MiB, a imagem e o provedor chegaram à validação do formato ELF. Com 64 MiB + 1, ambos foram rejeitados pelo limite de leitura. Os quatro retornaram status 3. Em cada caso os dois fluxos e o código de saída coincidiram após normalizar o PID e a base ASLR, preservando offsets e valores relativos. [Execuções e status observados](evidencias/107-validacoes.tsv)

## Comparações executadas

O Android API 35 de 16 KiB reproduziu, nos dois perfis, 72/72 classificações previstas (61 equivalências, dez diferenças conhecidas e uma divergência) e 11/11 controles de segurança. Os registros individuais coincidiram com os da AET-105 excluindo as durações e o digest bruto que contém endereços ASLR. O hash normalizado dos stubs e as identidades RX permaneceram iguais. Bionic retornou 40. A receita ART passou os 30 testes.

Seis pares de drivers release alternaram a ordem de execução com a AET-106 como controle. A tabela mostra a mediana das seis medianas por driver. Para entrada e corpo, cada mediana reúne 40 comparações com o Mach-O com o mesmo checksum, após quatro rodadas de aquecimento. Para TLS, cada mediana reúne sete rodadas após uma de aquecimento. O preparo mede adaptação e carga do linker. As amostras são locais a este M3.

| Operação | AET-106 → candidato |
| --- | --- |
| Vazão ELF/Mach-O, entrada curta | 100,04 → 100,00% |
| Vazão ELF/Mach-O, corpo ARM64 | 99,99 → 99,96% |
| TLV de produção, janela completa com callback | 13,55 → 13,90 ns/janela |
| TLV de produção, acessos dependentes | 1,883 → 1,940 ns/acesso |
| Preparo e carga do linker adaptado | 1,273 → 1,336 ms |

O harness AET-042 do candidato registrou p50/p95 de 100,20/102,01% para o corpo. A meta é 95%. Os testes e benchmarks usam os mesmos insumos de código e as cinco chamadas Assembly continuam diretas nos dois perfis.

O único nome de teste deslocado foi o de primeira página não nula e addends assinados, de `loader::tests` para `loader::binding::tests`. Os outros 132 nomes convencionais e 138 experimentais coincidiram. Em release, `LoadedImage::call` conservou as 11 instruções no caminho validado até a ABI e a entrada cooperativa manteve suas nove instruções. Na primeira inspeção adicional do perfil JIT, o leitor local contou como código uma palavra zero depois do `ret`, antes do próximo símbolo, presente nas duas revisões. A comparação até o retorno confirmou a igualdade dos operandos e das instruções. O verificador versionado da ABI passou nos dois perfis em cada extração.

O controle para a AET-108 inclui as 90 execuções gerenciadas (três casos × três ambientes × dez rodadas), o export APEX 0004, a prova da arena e as referências DEX. Os tempos do coletor SemiSpace são comparáveis entre Aether e Android com a mesma variante. O Android original com CMC é um controle à parte. O p95 de liberação da AET-103 (3,875 → 6,417 µs na AET-105) continua registrado em sua série original. [Publicação de 16 KiB](105-pilares-fisicos.md#repetição-isolada-da-publicação-e-fechamento)

O protocolo AET-094 completou 100/100 execuções consecutivas em cada perfil. A última verificação M00 aprovou 133/133 testes Rust e 30/30 da receita ART. A tabela de execuções inclui também os status esperados dos controles de CLI.
