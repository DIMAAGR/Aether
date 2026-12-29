# AET-247 · divisões autônomas de Package

Base 3d393b00. [Análise e dependências](migracao_package.md). Somente diagnósticos de leitura, limites de inspeção e distribuição de arquivos. Os oito arquivos de variantes locais permanecem externos a estas mudanças. Não há mudança de formatos, assinatura, autoridade ou capacidade configurável Android.

* AND-700, R247-PKD1–3 em tests.reconstrucao.package_split.PackageSplit. test_diagnostics separa o módulo e impede import de Core. test_errors extrai os cinco rótulos, sete causas de ZIP, formato e igualdade. test_limits usa ZIP sintético e a leitura real do manifesto, preserva a diferença entre estrutura inválida e ausência, máximos e alinhamento. Preservar a API pela fachada, o orçamento em MiB e as provas R241-NA1–2 de extração nativa. Reversão conjunta da fachada, diagnostics e montagens.
* AND-688, R247-PGA1–3. test_distribution exige declaração e papéis separados. test_changed compara alteração pelo descritor com substituição da entrada de diretório. test_sink exige rejeição de saída parcial e conflito sem segunda escrita. Repetir as montagens TAR3–4 de tests/reconstrucao/tar_reader.py. Manter Distribution, File e Stamp únicos e conservar o selo inicial e a revalidação depois da leitura. Não abrir novamente pelo nome nem remover a conferência de identidade no retorno de walk e sha256. Reversão conjunta dos dois filhos, fachada e montagens.
* Primeiro obter Red de distribuição, medir o original funcional, extrair e repetir os mesmos controles isolados. Sem executar testes congelados nem baterias.

## Execução de 29/12/2026

macOS 27.0, Python 3.11.6, rustc 1.100.1 e edição 2024. Uma invocação por método, diretório de trabalho temporário privado, série nice 15, memória livre observada a partir de 35% e espaço superior a 2 GiB antes dos pilotos. Exemplo de reprodução, substituindo o seletor completo na última posição.

```sh
~/.local/share/aether-context-tools/bin/evidence-run /bin/sh -c 'umask "$1"; shift; exec "$@"' sh "$(umask)" nice -n 15 python3 -B -m unittest tests.reconstrucao.package_split.PackageSplit.test_diagnostics
```

Recibos run-20261229. Status zero na tabela salvo Red, que retornou 1.

| ID | Método | Origem | Green | Refactor |
|---|---|---|---|---|
| R247-PKD1 | test_diagnostics | 032744.NgV6gpCx Red | 032832.eWeFyAp7 | 032841.zVj8XLUE |
| R247-PKD2 | test_errors | 032819.BChDDFWj | 032832.MWv3hDM8 | 032841.52InbtEF |
| R247-PKD3 | test_limits | 032820.ZDo1CZMt | 032833.c6nw0GrY | 032841.IArAzOBF |
| R247-PGA1 | test_distribution | 032921.MWhSfAAF Red | 032945.HNrskyFw | 032959.Dcl6Mzfn |
| R247-PGA2 | test_changed | 032921.Pu1OiAHN | 032945.k2AZBfL7 | 032959.SDa7dRfM |
| R247-PGA3 | test_sink | 032922.Dn4uDdCc | 032946.ev7s1yuR | 033001.DHC4YPHD |

PKD1 e PGA1 falharam na ausência das declarações diagnostics e archive. PKD2 e PKD3 tiveram erros de montagem prévios, 032745.kKgvuxOG e 032745.24vKk0FT, status 1. O rustc avulso não possuía miniz_oxide. Corrigi a montagem em cópia privada de ZIP, com panic explícito nos dois ramos Deflated e sem alterar o repositório do codec. A leitura Stored, diretório, limites e CRC continuam no código real. As duas caracterizações passaram antes de editar produção. Após Green, retirei a seleção transitória do monólito e o Core da fixture dos diagnósticos.

### Diagnósticos e limites

Em diagnostics.rs, label:16, new:34, fmt:43 e from:51 mantêm os corpos originais, incluindo detalhes de erro e visibilidade. A comparação desde a declaração de ErrorKind até o fim de From conferiu com a origem. Em mod.rs os tipos permanecem acessíveis por reexportação, sem dependência do Core. MIB vale 1.048.576. O piloto conferiu 268.435.456, 4.194.304, 67.108.864 e 268.435.456 bytes nos quatro limites e 16.384 bytes no alinhamento. Manifesto presente retorna o conteúdo, ausência retorna Manifest com mensagem específica e ZIP truncado retorna Archive. Não há afirmação sobre parse do conteúdo do manifesto, assinatura ou descompressão Deflated nesses três controles. Formatação da fachada ordenou declarações de módulos e imports. Os corpos de inspection_for_tests e do bloco final de testes conferem com a origem.

### Distribuição

O arquivo gapps/mod.rs mantém tipos, erro, posse de File, Stamp e API pública. archive.rs reúne Stamp::of:23, Distribution::open:34, properties:72, components:76, outside:82, walk:89, unchanged:147 e unproven:159. Os limites de dicionário, razão, tamanho de componente e entrada e contagem de registros permanecem junto da travessia. snapshot.rs expõe inspect:12, copy:26, inventory:56 e conserva sha256 privado:86, além do orçamento acumulado. walk e unchanged receberam apenas visibilidade de gapps para colaboração entre os dois impl. Nenhuma nova cópia, reabertura por nome ou supressão de revalidação.

A prova com arquivo privado confirmou que substituir a entrada de diretório não redireciona o File e que alterar o tamanho do objeto aberto rejeita a operação. O controle de gravação parcial confirmou erro com dois bytes no destino, conflito após a primeira ocorrência de três bytes sem segunda escrita e invalidação por mudança de origem mesmo com conteúdo já copiado. A montagem usa visita sintética para distinguir efeitos no destino. Não executa o descompressor Lzip, o leitor TAR completo ou o cálculo de resumo. A garantia de descarte da saída provisória pertence ao consumidor.

Em tests.reconstrucao.tar_reader.DistributionTests passaram R241-TAR3 test_copy em 033001.rh5SNMuP e R241-TAR4 test_stamp em 033002.hf6sNkmr. Somente os recortes de montagem acompanharam os novos módulos. R241-NA1 e NA2 de native_admission.py usam Cargo offline, por isso a execução cabe ao coordenador. Sem resultados inferidos desses dois controles.

gapps/tests.rs e as declarações de teste permanecem intactas. Conferência por Context Mode sobre as oito variantes locais de [Package](migracao_package.md) confirmou os mesmos prefixos SHA-256. daily/RTK para revisão e estado, Context Mode para consultas, diferenças e diagnóstico das provas, conferência direta de marcadores para edição e evidência bruta por seletor. A sincronização e auditoria ficam no lote central. Nenhuma bateria, implantação ou alteração de política de admissão.
