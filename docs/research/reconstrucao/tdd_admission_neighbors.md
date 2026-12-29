# AET-247 · Admissão e candidatos a vizinhos

Plano em 6a5059db, antes de editar ou executar. [Análise e fronteiras](revisao_admission_neighbors.md). Usar somente dados inertes e extratos em diretórios privados. Em admission_check.rs tratar separadamente Git e cópia local. Nenhum teste anterior, verificação de assinatura real, nome pessoal, instalação, credencial ou ação de política.

| ID | Seletor em tests.reconstrucao.admission_neighbors.AdmissionNeighbors | Critério |
|---|---|---|
| R247-ANX1 | test_sdk | Manter conversão decimal canônica em todo u16 e recusa dos inválidos sem alocar reformatação |
| R247-ANX2 | test_reserved | Manter ordem de exceções simuladas, correspondência ASCII sem alocação de nome, fronteira exata por ponto e Unicode |
| R247-ANX3 | test_identity | Em duas configurações de keystore uma comparação de identidade por perfil válido, nenhuma lembrança após falha ou bloqueio, relatório e medidas intactos. Evitar buscar bloqueio apenas para marca ausente |
| R247-ANX4 | test_opening | Eliminar clone do resultado tipado no caminho sem cache, sem mover assinatura, outline, consulta de conteúdo, perfil integral e regras finais de posição. Conferir precedência por falha simulada em cada etapa |
| R247-ANX5 | test_visibility | Não consultar a dica leve inutilizada dos dois nomes especiais. Manter confirmação final obrigatória e a ordem de resultados e diagnósticos. Conferir candidatos de consultas explícitas e catálogo, chamadores, cache, opção de provedor, ausência e erro |

Métricas de contagem e ordem, sem alegação de ganho de tempo. Reverter por método se perder consumidor, diagnóstico, efeito obrigatório ou correspondência com o oráculo. ANX5 só pode avançar após confirmar que não se elimina nenhuma decisão de autorização, escrita persistente ou mensagem de erro.

## Evidências das cópias privadas

macOS 27.0 Apple Silicon, Python 3.11.6 e rustc 1.100.1 edição 2024. Cada cópia reproduz as posições dos dois arquivos e de tests/reconstrucao/{admission_neighbors,selecao,allocations}.py. SNAPSHOT indica a raiz temporária de cada versão e deve ser exportado para o processo filho. Execução de um seletor por vez, substituindo o sufixo pelo da tabela de planejamento.

```sh
~/.local/share/aether-context-tools/bin/evidence-run /bin/sh -ec 'umask 022; cd "$SNAPSHOT"; exec nice -n 15 python3 -B -m unittest -v tests.reconstrucao.admission_neighbors.AdmissionNeighbors.test_sdk'
```

Logs sob `~/.local/share/aether-context-tools/logs/run-20261229-` com os IDs abaixo. Cada Red teve saída 1 na divergência esperada. Cada Green e Refactor teve saída 0 com exatamente um teste. A coluna local inclui ANX5 sobre o arquivo de vizinhos comum. ANX3 compila e executa dois extratos sintéticos sequenciais, com e sem a configuração keystore, no mesmo caso.

| Caso | Git Red | Git Green | Git Refactor | Local Red | Local Green | Local Refactor |
|---|---|---|---|---|---|---|
| ANX1 | 020729.Sdw4Pf6w | 020807.8PXZSIWM | 020942.Gg6z95zB | 020733.VzHusFxk | 020812.Qzbvpbwo | 020946.IZ00JEnx |
| ANX2 | 020731.99vtCFRO | 020809.TznyHYI6 | 020944.rFleoPKp | 020734.NgmrU4br | 020812.tKUfqc9f | 020947.MDzIXGPc |
| ANX3 | 020731.7r4QEm50 | 020810.B9DR0wna | 020945.zqI1CdX1 | 020734.SEwpc6WX | 020812.sNiDCuiB | 020947.BXToPXpo |
| ANX4 | 020732.ktEHLdpu | 020811.LQilcWcJ | 020945.TH2JWt0G | 020735.saZ5b9UK | 020813.jtakRjnK | 020948.sb04TjUN |
| ANX5 | comum | comum | comum | 020735.lLYSisw8 | 020814.ly4hWMcV | 020948.JitkARcW |

- ANX1 eliminou 65.535 reformatações alocadas entre 0 e 65.535. Foram recusados sinais, zeros à esquerda, espaços, Unicode não ASCII, NUL e excesso. O número de valores testados não representa frequência na produção.
- ANX2 eliminou 70 alocações da normalização. O oráculo manteve as fronteiras por ponto, prefixos parecidos, maiúsculas, nomes não ASCII e ordem das exceções simuladas. Green usou uma fatia da string. Refactor dividiu bytes sem exigir índice textual válido.
- ANX3 reduziu de cinco a três comparações em quatro entradas, uma das quais falha antes de comparar. Com a configuração desativada, as duas buscas de bloqueio da marca caíram a zero. Na outra configuração persistem duas consultas e uma marca. A falha de inspeção permanece Rejected e a divergência Host.
- ANX4 eliminou cinco clones observados em 14 combinações de cache e falha, mantendo sequência e classe de erro. Entrada acima do limite não inicia a primeira etapa.
- ANX5 eliminou 12 operações de abertura ou interpretação da dica em oito cenários com cache, enumeração e opção de provedor. O piloto confronta o histórico ordenado de autorização, erros e logs, inclusive provedor indisponível, falha do parser leve, regra de visibilidade incerta e candidato oculto. Nenhuma concessão substituída por nome.

Green sinalizou dublês de ANX3 sem uso no modo sem marca e uma operação atômica obsoleta no contador de ANX4. Refactor delimitou o aviso nos dois dublês condicionais e simplificou o contador sequencial sem alterar asserções. Os nove focais finais não emitiram avisos. Sem Cargo, suíte, acesso a instalação, material real de assinatura ou diagnóstico de segurança do sistema.

| Fonte | SHA-256 anterior | SHA-256 privado Refactor |
|---|---|---|
| Admissão Git | 610d0942fa6188c1be88b4d1d6b52254b35689c8816ead07ab5a3ec204e34950 | 2b8a3d51c1153079acc5d1f27525acb8a10bbe2bd818c198e9ab4b53e7941ecb |
| Admissão local | b0eab5957232f418d9b85637b5c0dca10c9ba2717f1afa7c178ac686a9ac7eda | dc43449210ee679135f56b7e269be0db07eefaf6743753d1a6f81c76140dbe2d |
| Vizinhos | cc5511ea97c0cdd09ae4561cefa360938cb515a29919af01f4ae11bc0b1485a0 | 34a37255c86998861efa03f0f4a47e3e1afb7ace68b7260f7c704b59439cec01 |

A seção desde #[cfg(test)] foi comparada byte a byte em cada par original/final. As duas partes de produção de admission_check.rs permaneceram idênticas entre si. Estes registros valem para os extratos privados e não atestam integração em outro HEAD.
