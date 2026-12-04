# DEX Probe

A classe própria `DexProbe` inicializa um campo estático, percorre um array, calcula 42 e produz uma exceção capturada de conversão. O argumento `throw` usa o mesmo DEX e dispara `IllegalStateException` sem tratamento. O caso normal espera as duas linhas abaixo e status 0. O segundo caso espera a exceção `java.lang.IllegalStateException: aether-dex-probe` na saída de erro e status 1.

```text
dex: 42
exception: NumberFormatException
```

O build usa `javac --release 11` e D8 36.1.0 com API mínima 35. A prova confere o SHA-256 de `classes.dex` no host e no Android. O processo de referência chama `/apex/com.android.art/bin/dalvikvm64` com `-Xint` e `-Xusejit:false`, sem solicitar salvamento de perfis. O caminho de imagem deliberadamente ausente e `-Xnoimage-dex2oat` selecionam o fallback do próprio ART a partir dos JARs originais. Os logs confirmam esse caminho e o coletor CMC. [AET-018](../../../tasks/018-dependencias-de-syscall.md) · [AET-022](../../../tasks/022-artefatos-art.md)

`ANDROID_ROOT` aponta para uma árvore privada da prova com a lista curta de bibliotecas públicas em [public.libraries.txt](public.libraries.txt). Isso limita o pré-carregamento de bibliotecas do sistema fora da fixture. O Bionic usa sua configuração original de namespaces da APEX.

```sh
tests/fixtures/dex-probe/build.sh
tests/fixtures/dex-probe/verify.sh
tests/differential/art-reference.sh
```

A reprodução grava saídas, status e traces em `target/differential/art/reference/`.

A prova isolada `tests/differential/art-low4g.sh` compara o mapeamento abaixo de 4 GiB no Android com a mesma capacidade no macOS ARM64. [Evidência](../../../tasks/evidencias/024-low4g.txt)
