# AET-252 · Conferências do ZIP escritas uma vez

`ZipArchive::read` e `read_stream` repetiam limite, progresso do inflater, tamanho declarado e CRC-32. Agora as duas usam `admitted`, `within`, `ended`, `whole` e `intact`, no mesmo arquivo. Tipos, mensagens e ordem das recusas são iguais, e o chunk ainda sai só depois de `within`.

**Descartada.** Fazer `read` chamar `read_stream`: perderia o empréstimo sem cópia de Stored e a escrita direta no destino. A leitura por arquivo em `zip/file.rs` tem outra mensagem de limite e ficou como está.

| Controle | Red | Green |
|---|---|---|
| R252-HPR7 test_zip_refusals | 101718.QmvGMKVc | 101721.SfQXDSNX |

Repetidos e verdes: package_split 101736.GIrPFYGg e 101737.jwxg2Jz9, zip_reader 101737.26F1Weo4 e 101740.VMZ7ADsi, native_admission 102319.SYLAdvcM e 102327.mbt9rPTb. O caso de prévia em selecao.py monta só `directory.rs` e `mod.rs`, não a extração. Em package_split mudou só a montagem.

**Limite.** Nenhuma redução de trabalho é alegada, só de duplicação. **Reversão.** Restaurar `extraction.rs` e a montagem de package_split.
