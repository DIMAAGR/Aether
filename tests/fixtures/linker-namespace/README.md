# Linker Namespace Probe

Esta prova executa um PIE Android ARM64 com o `linker64` da referência Android 15 de 16 KiB e cria dois namespaces isolados por meio da ABI interna do próprio Bionic. Cada namespace carrega sua cópia de `libcollision.so` pelo mesmo SONAME. O PIE recebe dois handles distintos e chama diretamente a função encontrada em cada um.

| Verificação | Resultado exigido |
| --- | --- |
| Busca em `aether_left` | `aether_namespace_value()` retorna 7 |
| Busca em `aether_right` | O mesmo símbolo retorna 35 |
| Símbolo de visibilidade ELF interna | `dlsym` no handle devolve `NULL` e `dlerror` identifica o símbolo |
| Símbolo no escopo do PIE | `dlsym(RTLD_DEFAULT, …)` devolve `NULL` e `dlerror` identifica o símbolo |
| Abertura absoluta do provedor direito pelo namespace esquerdo | `android_dlopen_ext` devolve `NULL` e `dlerror` atribui a recusa a `aether_left` |

A fixture só encerra com 42 após todas as verificações. Os códigos 101 a 111 identificam a primeira divergência em `namespace.c`. O provedor direito existe e é legível durante a tentativa negada. Os dois namespaces compartilham o mesmo processo e o mesmo espaço de endereços.

O build usa o NDK r28c no perfil API 35. A [lista de SHA-256](sha256.lock) vincula o PIE e os dois provedores aos arquivos executados. `resources.txt` lista os diretórios e arquivos fornecidos ao worker fora dos recursos comuns do Bionic.

```sh
tests/fixtures/linker-namespace/differential.sh
```

O comando reaproveita a referência AET-004, confere o controle Bionic e valida o status real dos dois processos. Os traces ficam em `target/differential/namespace/`. O comando abaixo observa o caminho de diagnóstico em separado, injetando uma falha de socket no Android. A execução diferencial normal usa o socket de log nativo da referência.

```sh
tests/fixtures/linker-namespace/reference.sh --fallback-trace
```

[Fechamento da AET-013](../../../tasks/013-namespaces-linker.md)
