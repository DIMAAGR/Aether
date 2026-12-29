# AET-241 · Origem do preview e cache de Frames

Plano anterior ao Red, a partir da [revisão](revisao_frames.md). Conservar Frames::read, parse, intervals e os campos públicos usados pelo painel. O filtro Sessions::owned continua decidindo quais sessões entram no coletor. Não ampliar a autorização por meio de seletores. Não inferir ausência de janela de uma falha de leitura.

- **R241-FS1** · test_private_version. Sondar diretório canônico sob journal::ROOT, recusar link e arquivo não regular antes de consumir bytes. Abrir por FileVersion incluindo inode, tempos e tamanho com O_NOFOLLOW e O_NONBLOCK. Confirmar a versão após leitura. Provar recusa de link final e ancestral, caminho fora da raiz e rename do mesmo tamanho entre probe e read. Não tratar a defesa como travamento da árvore inteira.
- **R241-FS2** · test_bounded_preview. Limitar Frames a um objeto de até 32 MiB e às primeiras 65.536 linhas físicas. Recusar objeto maior antes de alocar. Preservar último registro completo sem LF, admitir o tamanho exato e manter UTF-8 estrito. Para Presentation manter a leitura do prefixo mesmo de arquivos maiores, com perda permitida de UTF-8 e sem teto de linhas de Frames. Não usar o teto de 8 MiB de activation.jsonl.
- **R241-FS3** · test_valid_timing. Exigir nomes inteiros dos campos, número do quadro de aplicação, tempos ordenados, finitos e não negativos, sem estouro na diferença. Invalidar a série quando um recibo inválido puder fabricar uma continuidade. Preservar durações independentes, descartes e a diferença de 500 ms do controle sintético. Recusar também deltas não representáveis na conversão do gráfico.
- **R241-FS4** · test_collector_refresh. Comparar duas versões de mesmo comprimento e mtime com mesmo diário em uma sessão encerrada. Testar alteração sem evento, ausência, recusa e nova aquisição. Conferir atualização do plano de observação, seleção da aba e falta de I/O no desenho. Usar o coletor em segundo plano, manter somente uma versão por leitor e compartilhar a leitura de Focus quando o consumidor for Graphics. Evitar trabalho de Frames em Qgk. Conservar literais de Want e seletores de outras páginas.

Usar os casos novos em tests/reconstrucao/frame_source.py com Cargo Admin offline pela fixture temporária de broker_reader. Sem executar provas antigas. Cobertura estrutural da ligação GPUI e execução das funções de Admin e Collector, sem benchmark. A extensão compartilhada com Focus depende de coordenação das edições em services.rs.

## Execução e evidências

macOS 27 arm64, Python 3.11.6, rustc 1.100.1. Cada comando invoca o piloto de Admin por nome exato com cargo test --offline --locked -j1 --test broker_reader, reaproveitando target. O único diretório de sessão é criado em uma raiz de trabalho temporária privada. FS4 desliga a enumeração dos processos do hospedeiro na fixture.

```sh
~/.local/share/aether-context-tools/bin/evidence-run /bin/sh -ec 'umask 022; exec nice -n 12 python3 -B -m unittest -v tests.reconstrucao.frame_source.FrameSource.test_private_version'
~/.local/share/aether-context-tools/bin/evidence-run /bin/sh -ec 'umask 022; exec nice -n 12 python3 -B -m unittest -v tests.reconstrucao.frame_source.FrameSource.test_bounded_preview'
~/.local/share/aether-context-tools/bin/evidence-run /bin/sh -ec 'umask 022; exec nice -n 12 python3 -B -m unittest -v tests.reconstrucao.frame_source.FrameSource.test_valid_timing'
~/.local/share/aether-context-tools/bin/evidence-run /bin/sh -ec 'umask 022; exec nice -n 12 python3 -B -m unittest -v tests.reconstrucao.frame_source.FrameSource.test_collector_refresh'
```

IDs de run-20261228-. Uma execução por seletor e etapa. Conferidos códigos, stderr e causas.

| Caso | Red · saída 1 | Causa | Green · saída 0 | Refactor · saída 0 |
| --- | --- | --- | --- | --- |
| FS1 | 215935.H4xA8H3h | link final seguido | 220052.6ZGLedVg | 220333.jaIjA7Z9 |
| FS2 | 215952.oKcKJEJe | objeto de 32 MiB + 1 aceito | 220058.DNpPkVdr | 220341.PLL2Z35Z |
| FS3 | 215954.SeweRZvA | uptime usado como time | 220059.BSuNDO99 | 220342.Vt9AIwWs |
| FS4 | 215955.tNOyyJf2 | permaneceu 3 após substituição por 4 | 220152.6uSAbsnf | 220342.CaflHb3n |
| FS4 origem visual | 220242.3LWblAyt | comparação por ID omitia diretório | 220253.glfeknBr | 220342.CaflHb3n |
| FS4 história da janela | 220423.N9Glz9vd | acesso multilinha ao antigo View.frames | 220435.opEDXNBM | 220445.1uQp1smC |

A prova de compilação do Studio 220357.UbA06nsK detectou E0609 em graphics.rs:372, fora do trecho compilado pelo piloto inicial. A investigação anterior localizou os dois usuários de frames_of e deixou passar esse acesso direto. A varredura de todos os usos de .frames motivou o último controle. Os dois últimos Reds falharam nas asserções estruturais do unittest depois de o trecho Rust passar. FS3 emite aviso de helper fixture não usado na prova de valores puros.

## Decisões aplicadas

1. **Admin**. Em sessions.rs:993–1090, PreviewVersion::probe usa session_dir e optional_version, comuns com FocusVersion. A abertura de um arquivo elegível usa FileVersion::open antes de ler. O tamanho observado limita os bytes, exige leitura completa e a versão é conferida no fim. Ausência e excesso de bytes produzem série vazia sem abrir arquivo. Recusa e instabilidade invalidam a observação no coletor. A fachada Frames::read mantém Default para falhas do painel. Frames::parse distingue campos inteiros, limita números ao espaço de quadros da aplicação, recusa série inválida e verifica conversão dos intervalos para o gráfico. intervals permanece público e pressupõe tempos válidos quando o próprio cliente constrói Frames manualmente.
2. **Uma abertura em Graphics**. services.rs FocusVersion::read e read_with_frames delegam a read_inputs. A versão de todas as dependências é verificada novamente depois da leitura. A página Graphics obtém fatos de janela e série do mesmo buffer. Presentation::from_bytes conserva interpretação com substituição e prefixo de até 32 MiB. Frames exige objeto inteiro e UTF-8 válido. read preserva a API e o fluxo do Inspector, sem calcular intervalos adicionais. Os métodos de registro de Binder e seu índice permanecem intactos.
3. **Aquisição**. SessionChoice::FrameChart só é solicitado pela aba de gráficos em Performance. O coletor lê após a filtragem da lista em Feed::Sessions. preview_change compara época, versão do arquivo, ID e caminho antes de reusar a série. Uma mudança exclusiva do preview publica a série sem copiar a lista de sessões. watched inclui o arquivo e o diretório mesmo após encerramento. Nenhum novo relógio de atualização. Acordar depende dos eventos observados e da cobertura da fila. Para escrita concorrente recusada sem novo evento em sessão encerrada, pode ser necessário atualizar manualmente. A troca de aba ou sessão requisita nova aquisição. O início da aquisição limpa a publicação e pump recusa resultados de turno ultrapassado. O coletor de Focus inclui a série apenas quando solicitada e limpa ambos em recusa.
4. **Desenho**. Studio::frames_of valida ID e diretório e compartilha Arc. resource e a página Graphics não sondam nem abrem preview durante desenho. Graphics encaminha o mesmo conjunto a frame_chart e o primeiro tempo a window_story. FS4 verifica também que um hit de Focus compartilha o mesmo Arc, que Qgk não publica série e que volta a Graphics, alteração, retirada e link invalidam a publicação. O piloto compila o coletor e frames_of, com controles estruturais na ligação das páginas. Não equivale à verificação completa do aplicativo.

Não houve alteração de API existente do Admin, do painel, das políticas de titularidade, das provas congeladas ou da CLI. O painel ainda controla o próprio cache por ID e decide quando chamar Frames::read. A duração de um desenho, a reordenação estatística de intervalos, o limite de marcadores do painel e a fila real do GPUI não foram medidos. A revalidação de caminho não fixa todos os ancestrais por descritor e uma diferença entre duas leituras de metadados não é uma transação.
