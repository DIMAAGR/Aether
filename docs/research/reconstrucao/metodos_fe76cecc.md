# AET-241 · Revisão sobre fe76cecc

29/12/2026, fase 3. macOS 27 ARM64, rustc 1.100.1, Python 3.11.6. Recibos `run-20261229-`. A [revisão anterior](metodos_33b766c6.md) levantou duas novas repetições entre implementações e o recorte de inspeção passiva revelou perda de representação de um Gate no histórico.

## O que mudou

* [Dois mecanismos compartilhados](tdd_residual_groups.md). Dez consumidores internos do delimitador JSON em dois métodos. Um registro para as duas formas de alocação inicial. Mantidos o validador de entrada e a transação de realocação.
* [Histórico com dois donos](inspecao_33b7.md). Em `records::session`, N=0 retorna vazio e N=1 preserva a linha mais recente. A partir de N=2, dentro da cota do diário, preferir na última vaga o dono ausente. Um percurso reverso com custo máximo proporcional ao diário se existir só um dono. Continuam valendo o corte global e o ordenamento da interface. A árvore continua derivando o estado atual. O painel do Studio mostra política e recurso do relato validado sem adquirir o Gate. Nenhum parâmetro novo no Settings. BR1–4 e BVIEW1–3 de 061705.Vz3BkfPq a 061715.iUq8I7mA passaram. Sem sessão Android ou prova visual.
* [Scanner por variante](tdd_catalogo_sites.md), [vínculo de decisões](tdd_site_catalog.md) e [triagem de operação](triagem_cat11.md). Os recibos de desenvolvimento anteriores à troca dos escritores abrangem lib e bin com keystore e telemetry. Dos 6.315 corpos, 23 têm chamadas reconhecidas, 21 com intervalos candidatos e dois apenas com marca. Há 203 lacunas de resolução, 50 posições e 48 nomes. O recorte permanece sem aceite de instrumentação. O índice de métodos também inclui códigos fora dessas duas variantes e responde a outra pergunta.
* [Verificação de réplicas](plano_custo_gate_33b7.md) e [emissão de recibos](tdd_bench_capture.md). Oito controles sintéticos, sem execução de carga. Emissão posterior à janela, entrada do dono e três réplicas, decisão de custo pendente. Vincular as operações e artefatos reais antes de coletar. O teto do Gate observado não foi presumido.

## Conferência dos índices

| Escopo | Métodos | Alterados na campanha | Scanner | Revisão |
|---|---:|---:|---|---|
| src preparado | 6.837 | 1.295 | 061856.pQF2X1of | 061944.7av7fUUs |
| Admin | 415 | 122 | 061755.GFeKtCQh | 061943.xVtSUt6r |
| Studio | 382 | 68 | 061756.Y58UhGiT | 061943.CuzmNnig |
| Settings sem mudanças | 146 | 17 | [índice preservado](indices/settings.tsv) | preservada |
| Total | 7.780 | 1.502 | | |

Em src preparado há 76.271 chamadas, 4.636 grupos e 12.823 ocorrências nesses grupos. A árvore ativa 061846.L6JMTRvD, expansão de argumentos 061851.YrB0BtJ7 e revisão 061943.b255gsEQ mantêm 11 métodos de variantes locais fora do índice publicado. Seis corpos novos ou alterados de src e quatro nas interfaces. Saíram somente os dois escritores locais. Em 061900.v9L0TSGK, 18 arquivos e 52 trechos originais preservados.

A [recontagem](tdd_copy_audit.md) 062109.GHnFKld7 sobre 2.327 arquivos registrou 17.890 corpos e excluiu 55 erros de análise. A abertura tinha 15.198 corpos e 53 erros. Conferidos nas duas direções 7.381 corpos de 1.232 arquivos intactos. Grupos textuais 22 → 19, estruturais 40 → 30. Nenhuma das 17 chaves a unificar ainda forma grupo pela chave original. Seis têm linhagem dependente da revisão manual. Restam cinco grupos estruturais novos, quatro pares de oráculos independentes e o par de nomes de catálogo e estado no Admin. A mudança do universo impede atribuir cada diferença à economia em execução.

## Verificação local e limites

`cargo check --offline --locked -j1` em série. Core `--lib --tests --features keystore,counter-audit,telemetry,rust-window,alloc-profile` 061717.G8jMtTMc com avisos, Admin 061747.VkY6gs8U, Studio com GPUI 061805.ccvOmCvx em 103 s. Studio usou `CARGO_PROFILE_DEV_DEBUG=0 CARGO_INCREMENTAL=0` e `--target-dir target/reconstrucao-studio-check`. Limpeza desse diretório temporário 062022.LD8vQPs4, 429,8 MiB. O formatador havia alterado o layout de testes antigos do manifesto, detectado em 061832.3E5H79DF. Restabelecidos os trechos originais, integridade 061845.HmsU2lRG e pilotos MAN repetidos. Sem executar o legado. Consumidores 061859.u84VoMki, migração 061822.mXONOAzD com 130 destinos de redistribuição e 60 suplementares, sem lacunas físicas. Registro 062108.aHM0dH9j com 1.305 seletores únicos, 1.186 métodos Python em 299 módulos.

RTK via daily e listagens. Na consulta global, 4.484 comandos e economia estimada de 45,6%. Context Mode MCP direto registrou 613 chamadas e 0 B economizados na sessão. As consultas locais por escopo e o processamento de recibos via stdio têm contabilização separada. Refeita a sincronização e a busca após duas notas mudarem durante a leitura. Conferência direta de fontes, critérios, diffs e trechos de recibos para exatidão, sem denominador confiável para percentual de leituras. Cobertura do índice não equivale a uso ou economia.
