# AET-236 — Bibliotecas de 4 KiB no linker convidado, 27/12/2026

Laboratório, `counter-audit` sobre a `0.23.53+211`, macOS ARM64 com páginas de 16 KiB. Nada disto está no app do usuário ainda.

## Como carrega

O APK e a cópia instalada ficam com os bytes originais. Só a projeção da sessão recebe uma cópia realinhada: cada segmento vai para o offset igual ao seu endereço, e nenhum endereço muda.

Quando o fim do código divide a página com o começo do `RELRO`, o `linker64` original reloca a página como dado (RW). Ao pedir `mprotect(PROT_READ)`, o host confere o código com o arquivo verificado, recusa chamada de sistema no resto da página e publica a página como RX. O sentido é único: ela não volta a ser gravável.

## Bibliotecas reais

| Origem | Aceitas | Recusadas por código e dado mutável na mesma página |
| --- | --- | --- |
| microG | `libcronet`, `libconscrypt_gmscore_jni`, `libmapbox-gl`, `libc++_shared`, `libimage_processing_util_jni` | nenhuma |
| Drive | `libbitmap_parcel`, `libcello_native`, `libfoxit`, `libnative_crash_handler`, `librectifier` | `libdocscanner_image`, `libframesequence` |
| Gmail | as três | nenhuma |
| Play Store | as demais | `libnnapi_device_enumeration_minimal` |

As relocações são as mesmas antes e depois (Cronet 13.670 linhas, Conscrypt 8.288, em `llvm-readelf`).

## Drive original com a conta de teste

Só abrir e olhar. Nada foi criado, alterado ou apagado na conta.

| Ordem | O que parava | Causa | Correção |
| ---: | --- | --- | --- |
| 1 | `libcronet` do microG não encontrada | A sessão não oferecia a pasta nativa de outro app | O supervisor entrega a biblioteca do APK verificado, só de app visível |
| 2 | Processo encerrado em `gettimeofday` | O argumento de fuso era recusado | Como no Linux sem fuso definido: UTC, zeros |
| 3 | “No items” | O tipo do token, com todos os escopos, passa de 512 bytes | O limite do tipo passa a ser o do valor, 8192 |

Sessão `activity-35326eb7f64aba458b803d64c4981b32`, repetida com o código final em `activity-e05125c610f3517670ab1257710da216`: lista e miniaturas da conta na tela, encerramento normal (`rc=0`), sem falha fatal nem erro de token. Foram duas execuções. As fotos foram apagadas, por mostrarem arquivos pessoais.

Sem resposta ainda, sem impedir o uso: `MobStoreFile.API`, que o microG não tem, e `/proc/<pid>/cmdline`.

## Testes

`cargo test --release --features keystore --lib`: 1393 passaram, 22 ignorados.

- Página tardia: código do arquivo, dado relocado preservado, RX no fim. Código trocado e chamada de sistema no resto são recusados com `EACCES`, e a página continua sem execução.
- Página sem lugar publicado pelo host continua dado.
- Caminhos fora de `base.apk`, `lib`, `lib/arm64` e `lib/arm64/*.so` não são pedidos ao vizinho.
- Tipo de token longo é guardado e relido. Vazio ou acima do limite é recusado.

## Não verificado

- Fixture própria carregada pelo linker convidado e comparada ao Android.
- Biblioteca de app **oculto**, em execução. A consulta é a mesma do `base.apk`.
- Biblioteca sem compressão, em 16 KiB no ZIP e 4 KiB por dentro: não é extraída e não carrega.
- Um app que lê o próprio `.so` do disco vê a cópia realinhada.
- `uri-relative-filter-group` em filtros de visibilidade não é lido.
