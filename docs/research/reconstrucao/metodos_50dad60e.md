# AET-241 · Decisões de chamada sobre 50dad60e

29/12/2026, alterações desta onda incluídas. Mac Apple Silicon, macOS 27.0, rustc 1.100.1, Python 3.11.6, build local offline, uma compilação Cargo por vez. Escopo dos inventários .rs físicos em src, interfaces/admin/src e interfaces/studio/src. Fonte e argumentos de macro são visões complementares. A coleta de chamadas não faz expansão completa nem mede frequência, espera ou tempo em execução. A auditoria inicial de outros diretórios e linguagens consta no [diagnóstico](diagnostico.md).

| Raiz do índice Git | Métodos com decisão | Alterados na campanha | Preservados | Sítios de chamada | --calls e review.py |
|---|---:|---:|---:|---:|---|
| [src](indices/revisoes.tsv) | 6770 | 1129 | 5641 | 76057 | 023220.DWJv0kJb e 023737.5LneyGp7 |
| [Admin](indices/revisoes_admin.tsv) | 411 | 117 | 294 | 4367 | 023145.dpVxTBGq e 023319.gj5vLT8D |
| [Studio](indices/revisoes_studio.tsv) | 381 | 63 | 318 | 15166 | 023121.5VmaDEub e 023319.583idUVZ |
| Total | 7562 | 1309 | 6253 | 95590 | zero pending ou recheck por coluna de estado |

Árvore de trabalho local. Recibos src 023108.zqi8tFM1, argumentos 023114.ELnAcY7P e revisão 023737.N6dWGdxI. Os 11 métodos exclusivos do checkout aparecem como pending no inventário publicável. Suas 128 chamadas estão separadas no [complemento identificado por SHA-256](indices/variantes_locais.tsv), apenas para rastrear a revisão. Não incorporamos as mudanças locais nem validamos suas políticas. As divergências nos demais métodos têm posições e hashes conferidos para as duas versões. [Instalação](revisao_install_variants.md), [pacotes](revisao_package_variants.md) e [entrada e Linux](revisao_linux_variants.md). Métodos com nome pending não são pendências por esse motivo.

## O que mudou

- [IOV1–3](tdd_iovec.md). guest_abi define o leiaute comum a seis consumidores, preservando a política em cada rota. Sem novos serviços. Consulta de afinidade sem heap até 64 CPUs no piloto.
- [AEX1–6](tdd_android_edges.md). Cinco reduções de trabalho em cadeia de identidade, processos, serviços, transação e camadas. Preservadas as duas publicações de CLOSE no FileBridge até explicar o timeout no meio fechamento.
- [ADX1–8](tdd_admin_calls.md). Amostras recusadas não entram na comparação. Taxas não herdam o histórico de um PID reutilizado. Agrupamento por assinatura emprestada, estatísticas de pausas e veredito por passagem única.
- [STX1–6](tdd_studio_calls.md). Respostas assíncronas conferem a identidade do pedido e do coletor. Redução de cópias na tela de sessões e no anúncio, de busca na aba de resumo e de trabalho da paleta após sessenta resultados.
- Preservados os contratos de [bibliotecas Android](revisao_android_libraries.md), [armazenamento](revisao_verity_final.md) e [integrações locais](revisao_host_final.md). As estimativas por leitura não contam como benchmark.

## Reprodução e limites

Recibos com prefixo local `run-20261229-`. [Instruções da ferramenta](../../../tools/architecture/README.md). Coletar na raiz de cada crate e usar `--scope admin` ou `--scope studio` para as interfaces. O recorte src publicado foi materializado com checkout-index isolado. Qualquer edição posterior exige nova coleta e reavaliação das linhas deslocadas. Checagens Cargo com keystore,telemetry,rust-window,alloc-profile 023145.GIZFGCrK, sem features padrão 023155.v3FsaMwh e lib e alvos de teste 023159.k5uBvlMA passaram com avisos. Studio incluindo Admin 023205.dI19ipyj em 109 segundos, limpeza do diretório temporário 023410.yxXPPlTp. Hashes legados 023118.7hNb1l95, sem execução. Nenhum novo ajuste configurável.

A cobertura estática não fecha a migração estrutural. Ao comparar o plano com os arquivos no índice, 118 das 3642 origens ainda não tinham todos os caminhos de destino propostos. Conferir cada discrepância contra a posse efetiva, registrar alternativas comprovadas e continuar os controles de instrumentação e isolamento antes da suíte nova. Sem aceite integrado, diferencial ou de desempenho.
