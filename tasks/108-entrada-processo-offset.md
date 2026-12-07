# AET-108 — Separar entrada de processo e tipar o offset da imagem

**Estado** — Concluída.

**Dependências** — [AET-104](104-contratos-origem-worker.md), [AET-107](107-estrutura-loader-runner.md)

## Entrega do lote 5

5a. Isolar `initial_stack` e primitiva de entrada ARM64 em `execution/process`. 5b. Tipar uma conversão `ElfVaddr → ImageOffset` em `loader` com o teste de base não zero e addends negativos. Dependem de 1, e 5b de 4a.

## Critérios de conclusão e validação

A–E. Preservar argv/envp/auxv, entropia segundo o contrato, alinhamento, guardas, SP e retorno cooperativo. Para 5b, conservar limites, valores módulo 2⁶⁴, ABI e instruções no uso crítico. Reversão independente para cada extração e para a conversão.

Executar e registrar os conjuntos aplicáveis do [plano A–F](../docs/research/architecture-migration.md#validações-reproduzíveis) e a [baseline M00](../docs/engineering/baseline-m00.md). O [mapa de responsabilidades](../docs/research/architecture-proposal.md#árvore-proposta-e-destinos) fixa as fronteiras.

## Unidade de rollback

Reverter pilha/entrada e conversão de endereço separadamente.

## Posse, entrada e conversão

`process/initial_stack.rs` constrói argv/envp/auxv, acrescenta entropia no perfil Bionic, alinha o SP em 16 bytes e devolve a própria `Reservation`. O chamador mantém app, intérprete e pilha vivos. A fixture cooperativa usa seu marcador privado, retorna via LR e o chamador libera as três reservas. O linker recebe `AT_RANDOM` e `AT_SECURE`, com os dois guardas e a pilha não executável. A publicação Linux e a saída pelo supervisor continuam no mesmo ponto.

`process/entry.rs` contém as duas transferências. A fixture conserva o símbolo Assembly e o frame Darwin. A primitiva Bionic tem retorno `!` e `inline(always)` para emitir o mesmo par de instruções de troca de SP e salto no chamador. Os pontos de observação `bionic_boundary` e `bionic_worker_boundary` continuam na fachada. A rotina de entrada recebe os recursos que a composição já preparou.

No binding, `ElfVaddr::offset_in` subtrai a primeira página com `checked_sub`, exige um offset estritamente menor que a extensão da reserva e entrega um `ImageOffset` local. O chamador só soma a base host depois dessa validação. A conversão vale para a imagem que verificou o símbolo. A aritmética modular de addends RELA permanece separada. O teste novo cobre o endereço antes da primeira página, o primeiro e o último byte válidos e o fim exclusivo. O teste original continua cobrindo base não zero, addend negativo e wrap em 2⁶⁴.

Os conjuntos A e D foram executados a cada extração. O relatório de geração de código compara o caminho admitido de `LoadedImage::call` até `execution::abi::call`, convertendo apenas os alvos locais de ramo para deslocamentos relativos. A comparação da fixture termina no `ret`. Para Bionic, os dois operandos são conferidos no `mov sp` e no `br` subsequentes ao início da medição de bootstrap. SHA-256 de executável completo não é usado como prova de equivalência de código após relink. [Manifesto dos subpassos](evidencias/108-validacoes.tsv)

Na comparação com a AET-106, a alocação de registradores para a entrada Bionic passou de `mov sp, x8; br x9` para `mov sp, x9; br x8` nos dois perfis release. O primeiro operando recebe o SP construído e o segundo o entry do linker. A restrição de Assembly continua `in(reg)` para ambos. Os registradores temporários são escolhidos pelo compilador. A quantidade de instruções e a transferência sem retorno se mantiveram. O subpasso do offset, comparado diretamente ao pai `806bd8e`, conservou também os registradores do salto. A fixture cooperativa conservou integralmente suas nove instruções e operandos.

## Árvore ao final da AET-108

Arquivos irmãos aparecem na mesma linha. Todos os caminhos abaixo existem no checkout desta entrega.

```text
src/
  lib.rs, main.rs
  core/
    mod.rs
    app/
      mod.rs, doctor.rs, probe.rs, supervisor.rs
    constants/
      mod.rs, units.rs
    contracts/
      mod.rs, supervision.rs
    domain/
      mod.rs, diagnosis.rs
    foundation/
      mod.rs, failure.rs
  interfaces/
    mod.rs
    cli/
      mod.rs, args.rs, call.rs, doctor.rs, exit.rs, inspect.rs
  platforms/
    mod.rs
    macos/
      mod.rs, process.rs, signals.rs
      memory/
        mod.rs, anonymous.rs, copy.rs, file.rs, jit.rs, publication_benchmark.rs, regions.rs, residency.rs
      thread_pointer/
        mod.rs, art-images.tsv, cell.S, check.S, encoding.rs, library.rs, probe.S, slot.S, strategy.rs, tests.rs, variants.S, variants.rs, x18.rs
  shared/
    mod.rs, testing.rs
    algorithms/
      mod.rs, checksum.rs, digest.rs
    codecs/
      mod.rs
      binary/
        mod.rs, little_endian.rs
      zip/
        mod.rs
  subsystems/
    mod.rs
    android/
      mod.rs
      package/
        mod.rs, axml.rs, dex.rs, manifest.rs
    execution/
      mod.rs, abi.rs, abi_mixed.S, tls.rs
      elf/
        mod.rs, dynamic.rs, error.rs, headers.rs, relocations.rs, symbols.rs
      loader/
        mod.rs, binding.rs, segments.rs
      process/
        mod.rs, entry.rs, initial_stack.rs
      runner/
        mod.rs, input.rs, report.rs
    linux/
      mod.rs, descriptors.rs, memory.rs, procfs.rs, runtime.rs, signals.rs, sockets.rs, streams.rs, threads.rs
```

## Comparações executadas

O Android API 35 de 16 KiB reproduziu, nos dois perfis, 72/72 classificações previstas (61 equivalências, dez diferenças conhecidas e uma divergência) e 11/11 controles de segurança. Os registros individuais coincidiram com os da AET-105 excluindo as durações e o digest bruto que contém endereços ASLR. O hash normalizado dos stubs e as identidades RX permaneceram iguais. Bionic retornou 40. A receita ART passou os 30 testes.

Seis pares de drivers release alternaram a ordem de execução com a AET-106 como controle. A tabela mostra a mediana das seis medianas por driver. Para entrada e corpo, cada mediana reúne 40 comparações com o Mach-O com o mesmo checksum, após quatro rodadas de aquecimento. Para TLS, cada mediana reúne sete rodadas após uma de aquecimento. O preparo mede adaptação e carga do linker. As amostras são locais a este M3.

| Operação | AET-106 → candidato |
| --- | --- |
| Vazão ELF/Mach-O, entrada curta | 100,01 → 99,99% |
| Vazão ELF/Mach-O, corpo ARM64 | 100,04 → 99,98% |
| TLV de produção, janela completa com callback | 17,05 → 17,55 ns/janela |
| TLV de produção, acessos dependentes | 2,452 → 2,421 ns/acesso |
| Preparo e carga do linker adaptado | 1,566 → 1,582 ms |

O harness AET-042 do candidato registrou p50/p95 de 100,08/101,35% para o corpo. A meta é 95%. Os testes e benchmarks usam os mesmos insumos de código e as cinco chamadas Assembly continuam diretas nos dois perfis.

O mesmo controle AET-106 variou entre as duas séries de coleta do turno. Na comparação com AET-108, as seis medianas da janela com callback ficaram entre 15,4 e 21,5 ns na origem e entre 15,4 e 27,5 ns no candidato. A carga adaptada ficou entre 1,434 e 2,028 ms e entre 1,384 e 2,714 ms. Os 13,8 ns históricos da AET-105 mediram uma janela completa com callback. A AET-090 registrou 13,95 ns por janela e 1,92 ns por acesso dependente. [Definição dos cenários](090-otimizacao-tls.md#resultados)

### Comparação do ART e da arena

Nos dez ensaios por caso e ambiente, as duas revisões usaram o mesmo ART, DEX, opções e fingerprint. Cada revisão completou 90 execuções gerenciadas. O export 0004 produziu a mesma auditoria e os oito status esperados, incluindo a exceção de controle. A arena passou nos controles de reserva, guardas, fragmentação, coleta e liberação. O objeto grande de 64 MiB foi recuperado. Na série sequencial do caso de memória, o RSS mediano reportado com o objeto vivo foi de 136.864 KiB no Aether nas duas revisões. Após GC foi de 63.200 → 71.336 KiB. Os intervalos observados foram 57.152–71.376 e 59.168–71.360 KiB. No Android com SemiSpace, as medianas após GC foram 34.144 → 34.096 KiB. O controle Android original com CMC registrou 37.416 → 37.400 KiB.

A medição complementar alternou os drivers da AET-107 e da AET-108 em oito pares por caso, com o mesmo snapshot, o mesmo oráculo e o AVD desligado após as comparações Android. Cada amostra usa um novo worker. O tempo convidado é o intervalo de execução reportado pelo runner. RSS é a observação feita pela própria fixture em cada fase.

| Mediana de oito execuções por revisão | AET-107 → AET-108 |
| --- | --- |
| Referências, tempo convidado | 352,05 → 350,15 ms |
| Barreiras, tempo convidado | 401,67 → 414,45 ms |
| Objeto grande, tempo convidado | 924,97 → 961,62 ms |
| Objeto vivo, RSS | 136872 → 136864 KiB |
| Após GC, RSS | 71336 → 71328 KiB |

As séries registram a dispersão de tempo e memória sem estabelecer causalidade para os movimentos de código. A janela com callback e a leitura dependente de TLS são cenários distintos. O p95 de liberação da publicação convencional de 16 KiB permanece a observação da AET-105, 3,875 → 6,417 µs. [Pares do ART](evidencias/108-art-pareado.tsv) · [Pares ARM64 e TLS](evidencias/108-medicoes-pareadas.tsv) · [Publicação AET-103](105-pilares-fisicos.md#repetição-isolada-da-publicação-e-fechamento)

## Fechamento

Os inventários finais contêm 134 testes convencionais e 140 com JIT. A única adição é o caso de limites do offset. O protocolo AET-094 passou 100/100 consecutivas em cada perfil. O M00 final, após as medições pareadas do ART, aprovou os 134 testes previstos e 30/30 da receita, e reproduziu o SHA-256 do APK `f919a1b7e6ec7fbe6dbcf73ba92749a355613a14263fae2433eac27bf14b6154`. O coletor criou logs privados. Cada comando observado recebeu a máscara de criação original do chamador.

Dos 80 arquivos de origem da AET-105, 74 mantêm o conteúdo byte a byte. Os cinco pilares agora contêm 90 arquivos. Os seis arquivos `.S`, o bloco Assembly da fixture, os 20 símbolos `_aether_*` conferidos em cada driver e os cinco destinos C das pontes foram preservados. As ocorrências da AET-106 continuam documentadas na [pendência JIT](117-diagnostico-teste-map-jit.md) e no registro da [recusa intermitente de munmap](106-contratos-supervisao-diagnostico.md#ocorrências-de-estabilidade). O próximo ponto de decisão é a AET-109.
