# Importação de função ARM64

O NDK r28c gera duas bibliotecas ELF de 16 KiB. A consumidora tem um único `DT_NEEDED`, `RUNPATH=$ORIGIN` e uma entrada `R_AARCH64_ABS64` no endereço virtual `0x8318` para a função indefinida `aether_scale`. A provedora exporta essa função e multiplica o argumento por três. A consumidora acrescenta dois ao resultado. O slot de função fica em RELRO.

```sh
tests/fixtures/elf-import/build.sh
tests/fixtures/elf-import/verify.sh
cargo run -- call tests/fixtures/elf-import/build/libaether_import.so aether_import 5
tests/differential/run.sh import
```

Os argumentos `5` e `-4` produzem `17` e `-10`. O verificador fixa o SHA-256 das duas bibliotecas e inspeciona a dependência e a relocação. A suíte diferencial prepara os dois lados com cópias próprias, confere os hashes e compara separadamente as proteções e a liberação das duas imagens. Os casos negativos retiram o arquivo provedor ou alteram o nome indefinido para `xether_scale`. [Manifesto](../../differential/cases.tsv)
