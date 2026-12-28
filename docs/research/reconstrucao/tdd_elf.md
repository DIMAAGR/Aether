# AET-243 · Tabela e admissão ELF

Recorte aberto em 859660e8, implementado entre da703304 e 90578167 em 28/12/2026, macOS 27 arm64 e rustc 1.100.1. A fixture `tests/reconstrucao/elf_headers.rs` importa o módulo ELF real, constantes e leitores little endian. O ELF sintético contém 176 bytes com uma entrada nula seguida de PT_LOAD. Nenhum ELF convidado é executado. O binário de teste inclui casos legados filtrados por nome exato. Para cada passagem, substituir NOME por um único caso da tabela.

```sh
~/.local/share/aether-context-tools/bin/evidence-run /bin/sh -ec 'umask 022; export CARGO_MANIFEST_DIR="$PWD"; d=$(mktemp -d); trap "rm -f \"$d/elf_headers\"; rmdir \"$d\"" EXIT; rustc --edition 2024 --test tests/reconstrucao/elf_headers.rs -o "$d/elf_headers"; "$d/elf_headers" --exact NOME --nocapture'
```

Logs locais com prefixo `run-20261228-`. Cada Red saiu com 101, Green e Refactor com zero. Um caso efetivamente selecionado em cada execução, 0,00 s de corpo reportado por libtest. A duração externa inclui compilação e coleta e não mede desempenho do parser.

| Caso | Red | Green | Refactor |
|---|---|---|---|
| prefix_and_admission_have_distinct_contracts | 163540.VR2bfike · 1,86 s | 163610.BiFpg81L · 1,34 s | 163640.TNS2y1YN · 1,96 s |
| package_cache_covers_header_sources | 163654.Ia0an2Nj · 1,13 s | 163700.38C9BKvQ · 0,38 s | 163718.NlALyUA6 · 2,65 s |

- O primeiro Red comprovou os resultados esperados antes de reprovar a estrutura monolítica. Com 63 bytes falta o cabeçalho, com 64 já se conhece o término em 176. A ABI x86-64 ainda permite calcular o tamanho e reprova a admissão antes da leitura de segmentos. Foram conferidos truncamento por um byte, contagens zero, 64 e 65, overflow, admissão nativa, compatibilidade de 4 KiB e recusa de RWX. A contraprova estrutural exige uma origem de phoff e uma divisão em linhas.
- `headers/layout.rs` separa TableShape, que dimensiona o prefixo de LibraryCompatStream, de Header, que administra uma fatia já limitada. Header::rows serve exec_scanners e parse_with_granularity sem vetor intermediário. A via compat_4k centraliza o controle adicional W^X nas duas entradas. `headers/admission.rs` verifica PT_LOAD e separação em páginas do host. A fachada `headers/mod.rs` conserva assinaturas e nomes libtest. O bloco integral cfg(test) mod tests tem o mesmo SHA-256 antes e depois, `a6486b1668bfacf86dce6e81716a4854d1aaaee8d150a1caba7dc5eef3bacd37`.
- O foco Cargo coordenado em paralelo expôs o include_bytes obsoleto em `src/subsystems/android/package/contents.rs`. O piloto ELF isolado não compilava esse consumidor. O segundo Red encontrou zero contribuições da fachada para RULES. A cadeia digest agora inclui os três arquivos novos e invalida os veredictos da versão antiga, exigindo reexame. O controle final percorre os arquivos Rust do diretório de cabeçalhos e confere uma contribuição por fonte. Trata-se de inspeção da cadeia, sem exercício do cache real, assinatura ou instalação. Reverter a chave junto com os módulos se necessário.

RTK resumiu Git e o índice orientou a localização de consumidores. O auxiliar de busca sinalizou a remoção de headers.rs entre sincronizações. A conferência exata usou o original Git e os arquivos novos. ctx_execute verificou as inclusões literais Rust da base existente e não encontrou outro caminho ausente após a correção. A sincronização e a compilação de integração ficam com a coordenação. Não houve mudança de perfil, de Settings ou de CLI. A regressão completa segue pendente.
