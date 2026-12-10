# Fixture `probe-apk` (AET-020, AET-066)

APK próprio e inerte usado no inventário estático da [AET-020](../../../tasks/020-inventario-apk.md) e na extração do Native Probe da [AET-066](../../../tasks/066-native-probe-apk.md). Ele contém o mesmo `libprobe.so` da [fixture `native-probe`](../native-probe/README.md), sem compressão e alinhado a 16 KiB.

## Conteúdo

| Entrada | Método | Tamanho | Origem |
| --- | --- | --- | --- |
| `AndroidManifest.xml` | deflate | 1.924 bytes | [AndroidManifest.xml](AndroidManifest.xml) compilado pelo `aapt2` |
| `resources.arsc` | sem compressão | 40 bytes | Tabela de recursos vazia gerada pelo `aapt2` |
| `classes.dex` | deflate | 632 bytes | [MainActivity.java](src/dev/aether/probe/MainActivity.java) por `javac` e `d8`, DEX versão 039 |
| `lib/arm64-v8a/libprobe.so` | sem compressão, dados em `0x4000` | 1.960 bytes | `native-probe/build/libprobe.so`, SHA-256 `b3e0f52e…df20` |

| Manifesto | Valor |
| --- | --- |
| Pacote | `dev.aether.probe` |
| Versão | código `1`, nome `1.0` |
| SDK | mínimo e alvo `35` |
| Activity inicial | `.MainActivity` (`MAIN` e `LAUNCHER`), resolvida como `dev.aether.probe.MainActivity` |
| `extractNativeLibs` | `false` |

A Activity está vazia. O DEX existe para o inventário e para provas futuras; esta fixture não exercita ciclo de vida.

## Build e verificação

O build carrega [java-toolchain.sh](../java-toolchain.sh) com `EXPECTED_JAVAC_MAJORS="21 25 27"`. O digest foi reproduzido com o javac 21.0.7 do JBR, 25 da Oracle e 25.0.5 e 27.0.1 do Homebrew. Ele dependia da umask, porque o ZIP grava o modo Unix de cada entrada. O build agora fixa `0644` no DEX e `0755` na biblioteca, e o digest saiu igual com umask 022, 077 e 002.

```sh
ANDROID_HOME=~/Library/Android/sdk ./build.sh
./verify.sh
cargo run -- inspect tests/fixtures/probe-apk/build/probe.apk
```

`build.sh` usa build-tools 36.1.0 e a plataforma `android-35`. O `d8` do build-tools 35.0.0 avisa que não suporta API 35. O script gera o Native Probe se ele não existir, monta o APK com `aapt2`, acrescenta `classes.dex` e a biblioteca com datas fixas e aplica `zipalign -P 16`. Builds repetidas produzem o mesmo SHA-256: `f919a1b7e6ec7fbe6dbcf73ba92749a355613a14263fae2433eac27bf14b6154` (18.619 bytes). `verify.sh` confere esse hash e compara a biblioteca empacotada com o artefato da AET-065.

O APK não é assinado. Ele serve à inspeção e à execução pelo Aether. Instalá-lo no Android de referência exigirá assinatura, a ser definida com a [AET-005](../../../tasks/005-suite-diferencial.md).
