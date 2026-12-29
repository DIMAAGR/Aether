# TP1 e TP2 • custo da seleção de imagem

Plano anterior à edição do produto em 24b45efe. [Revisão dos chamadores e decisões](revisao_thread_pointer.md). O piloto `tests.reconstrucao.thread_pointer.ThreadPointer` extrai a seção de inspeção de library.rs antes da publicação. Mantém File, FileExt, validação das faixas e registros reais. Substitui em cópia a fonte ART por dados próprios, o digest por um classificador determinístico que verifica o tamanho lido e page_size por um contador de páginas de 16 KiB. Instrumenta a entrada de art_image. A tabela de teste contém repetição, ausência e entrada incompleta. Cada método tem processo novo, diretório temporário privado e fixture local. Nenhum mapeamento executável, nenhuma montagem ou execução de guest.

- R241-TP1 `test_catalog_once`. Contar uma pesquisa ART por inspeção e uma chamada ao classificador por arquivo, mantendo primeira entrada, faixa, zeros finais, rejeição de imagem desconhecida, precedência de segmento fixo e independência da consulta RELRO. Verificar a distinção entre digest do inventário ART também admitido e digest fixo também admitido quanto à regra de pacote. Repetir após reescrever a entrada para excluir cache entre arquivos.
- R241-TP2 `test_segment_pages`. Contar page_size num percurso com várias imagens alheias, primeira correspondente de página distinta e resposta em vizinho. Exigir uma consulta por imagem correspondente e a consulta separada de fixed_code. Negativas de imagem sem segmentos, offset errado, arquivo ausente do inventário e operação recusada no texto. A decisão deve continuar exigindo o digest após verificar comprimento.

Ajustar apenas a aquisição do resultado imutável de art_image durante inspect_fixed_code e antecipar a comparação de digest em package_segment. Manter ordem do match estático antes de considerar ART, checagem de presença em registro mutável e classificação de recusa. Reversão por ponto de consulta, sem migração. As contagens não demonstram custo temporal, segurança da função de hash, validade de ELF, isolamento do kernel, compatibilidade Android nem emissão de bytes de TLS.

## Registro local em 29/12/2026

macOS 27.0 arm64, rustc 1.100.1, Python 3.11.6. Substituir SELETOR pelo nome qualificado de cada prova e executar separadamente na raiz da árvore.

```sh
~/.local/share/aether-context-tools/bin/evidence-run /bin/sh -c 'umask "$1"; shift; exec "$@"' sh "$(umask)" env CARGO_BUILD_JOBS=1 CARGO_NET_OFFLINE=true nice -n 15 python3 -B -m unittest "$SELETOR"
```

- TP1 Red em run-20261229-003747.4YWoc5ai, saída 1. Duas consultas de catálogo na mesma inspeção com resultado ART, exigida uma.
- TP2 Red em run-20261229-003751.JNKitVy9, saída 1. Foram 45 consultas de page_size em uma busca que depende só de duas imagens com mesmo identificador, mais uma consulta separada para validar o intervalo resultante.

No catálogo real, os pares das linhas 35/67 e 36/70 identificam respectivamente libbase.so e libc++.so em caminhos distintos. Os cinco primeiros campos coincidem por par. Mantêm-se as duas entradas de cada um e a semântica original do primeiro resultado.

## Resultado focal

| Prova | Green, saída 0 | Refactor, saída 0 |
|---|---|---|
| TP1 | run-20261229-003854.BJDjJg27 | run-20261229-003909.SISx0MnX |
| TP2 | run-20261229-003857.tbYBqx0c | run-20261229-003913.EJop2SV0 |

No Green, inspect_fixed_code passou a guardar localmente a consulta ART e a excluir ART das duas verificações de pacote. executable_segment mantém a escolha dos fixos antes de consultar o resultado fornecido. package_image e package_non_executable_image examinam a admissão dinâmica. package_segment compara o digest antes de chamar page_size. O Refactor passa o layout por empréstimo e explicita a diferença entre catálogo e admissão dinâmica. Nenhum resultado sobrevive a uma inspeção.

Em TP1 cada operação fez uma única consulta ART. Em TP2 foram três consultas de página ao selecionar o vizinho e zero na busca ausente. Os controles de precedência e recusa passaram. Nenhuma dedução sobre custo de I/O ou quantidade de syscalls efetivas decorre desses contadores. A revisão usou daily e Context Mode para busca e leitura focal de registros. O SHA-256 do trecho congelado desde cfg(test) em library.rs permaneceu 3dbe288966e202c33718869f6ea0c28f90e4393ac77ddaa1594951b5f100651b. Nenhuma execução de Cargo, código convidado ou bateria.
