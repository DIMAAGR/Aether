# Variante experimental de heap alto do ART

A série usa o AOSP ART `bebbc3cc49f2d9d5420197df0a336fbc3fcbea40`, do Android 15 r1. Os patches separam a representação tipada, a propriedade do espaço virtual, o perfil interpretado e o bitmap de objetos grandes. A geração da APEX inteira depende do build Soong da revisão. Os binários originais da AET-022 continuam sendo referência comportamental e de ABI, com identidades próprias. [AET-022](../../../../tasks/022-artefatos-art.md) · [AET-023](../../../../tasks/023-dex-interpretado.md)

| Patch | Escopo |
| --- | --- |
| `0001-reference-layout.patch` | Mantém slots de quatro bytes, preserva nulo e aplica o codec de offset nas referências gerenciadas, forwarding e ObjPtr com cookie. |
| `0002-owned-arena.patch` | Reserva com POSIX real e realinha a janela de 4 GiB, com guardas nas extremidades. O `MemMap` recebe alocação e recuperação de subintervalos da reserva. A recuperação recoloca proteção nula e libera o backing. Os metadados e o mutex ficam no caminho de `mmap` e `munmap`. |
| `0003-interpreted-profile.patch` | Opt-in no build ARM64 Android, restrição a inicialização interpretada sem JIT e imagem, configuração do coletor SemiSpace, card table do heap alto e conversões tipadas selecionadas em classes e argumentos de referência. |
| `0004-large-object-bitmap-base.patch` | Inicializa live e mark do LOS na base nativa da arena. A representação, o tamanho e os limites de varredura permanecem os do ART. |

## Prova do componente

```sh
tests/differential/art-reference-component.sh
tests/differential/art-reference.sh references
```

A primeira prova compila os headers e o alocador do ART pinado com o NDK r28c. Verifica com `-fsyntax-only` as unidades `mem_map.cc`, `heap.cc`, `class_table.cc`, `interpreter_common.cc`, `unstarted_runtime.cc` e `space.cc`. Confere alinhamento e SHA-256 do ELF e ausência de chamadas no trecho de descompressão. Executa o mesmo ELF no Android de referência e no Aether com o Bionic original. O ELF do bitmap compila `SpaceBitmap`, `MemMap` e libbase do pin e cria os bitmaps do LOS na base da arena, como o construtor do 0004. Exercita `Set`, `Test`, `Walk`, `CopyFrom`, `Clear` e o limite de `SweepWalk` e usa a origem herdada como controle negativo. Roda com o mesmo SHA-256 no Android e no Aether. O roteiro confere na desmontagem que o construtor passa a base e 4 GiB às duas criações. A segunda prova estabelece o oráculo de DEX com nulo, campos, arrays, primitivas, CAS e raízes após o GC do ART original. [Evidência](../../../../tasks/evidencias/023-art-high-heap-component.txt)

## Build da APEX

Para compilação isolada, o ART documenta `master-art` e `banchan`. A [receita para Colab](COLAB.md) gera a seleção reduzida com pins r1, compila no SSD local e salva checkpoints verificáveis no Drive. O [levantamento do recorte Mainline](../../../../docs/research/art-mainline-build.md) registra o cruzamento inicial dos manifestos e o limite de armazenamento no Arch. A invocação abaixo usa a receita de plataforma e requer a árvore integral.

Use um checkout Linux x86-64 dedicado, sincronizado com o manifesto `android-15.0.0_r1`. O script verifica as revisões dos insumos, aplica os patches no subprojeto `art` e usa o alvo `aosp_arm64-ap3a-userdebug` com os flags de 16 KiB conferidos pelo build. A configuração usa os módulos da própria árvore, com compilação da APEX `com.android.art`. `AETHER_JOBS`, `AETHER_HIGHMEM_JOBS` e `AETHER_GO_PROCS` ajustam o paralelismo, com padrões 2, 1 e 2. Este caminho ainda aguarda a execução no ambiente de build exigido. [Requisitos do AOSP](https://source.android.com/docs/setup/start/requirements) · [Configuração de páginas de 16 KiB](https://source.android.com/docs/core/architecture/16kb-page-size/16kb)

```sh
tests/fixtures/dex-probe/art_high_heap/colab/build-apex.sh /caminho/aosp-r1
```

Depois da build, auditar o conjunto antes de admiti-lo. Registrar `repo manifest -r`, a APEX, `libart.so`, os consumidores recompilados, `PT_LOAD`, relocações, SONAME, versões de símbolos, TLS e referências a x18. Preservar os namespaces e Bionic da referência. A aceitação do novo conjunto no runner depende desses dados e de teste das dependências. O build experimental usa `-Xint -Xusejit:false -Xnoimage-dex2oat -Xgc:SS` e precisa confirmar em execução que caiu no caminho sem imagem. [ADR 015](../../../../docs/decisions/decisoes.md#adr-015--endereços-baixos-do-heap-art)

A APEX exportada pelo Colab com os três primeiros patches foi auditada no Mac e executou o primeiro DEX com retorno 42 e exceções equivalentes. O patch 0004 passou na prova isolada nos dois ambientes e exige recompilação de `libart-runtime`, religação de `libart.so` e novo empacotamento da APEX. A receita `colab_delta/` faz isso a partir dos checkpoints do export. [Recompilação incremental](COLAB.md#recompilação-incremental-com-a-correção-do-bitmap) A receita configurável em `colab/` unifica os perfis `export` e `mainline`. Ela recebe ou detecta CPU, RAM e compressão, sem mudar a identidade dos insumos, e adota os checkpoints anteriores por aliases verificados. [Receita configurável](COLAB.md#receita-configurável) A recompilação incremental gerou a APEX `d07ebc31…`, em que só as duas `libart.so` mudaram. Ela executou DEX, raízes, barreiras e GC móvel com heap verificado de forma equivalente ao Android. `HighHeapBarrierProbe.java` grava referências após cada coleta, em estáticos, objetos movidos, arrays, `arraycopy` e CAS. [Admissão e resultados](../../../../tasks/023-dex-interpretado.md#apex-com-o-0004)
