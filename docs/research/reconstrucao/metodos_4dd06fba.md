# AET-241 · Retirada de canais, artd e concessão de propriedades sobre 4dd06fba

29/12/2026, fase 3. macOS 27.0, ARM64, 8 GiB, rustc 1.100.1 e Python 3.11.6. Recibos run-20261229-. Lote iniciado em uma sessão anterior e conferido, registrado e encerrado nesta.

## Contratos e decisões

1. [RTR1–3](tdd_unix_retire.md). `unix_stream::retire` passa a ser o único mecanismo de retirada definitiva de um canal Unix privado. Binder e Zygote tinham cópias próprias, e Connection::drop ainda usava Both.
2. [ACH1–3](tdd_artd_channel.md). Depois de enviado o endpoint, uma resposta ausente, recusada ou desconhecida consome o controle de artd. Respostas 1 e 2 o preservam.
3. [PCH1–7](tdd_property_channel.md). A falha de concessão retira o canal reutilizável, a falha de um endpoint de dados não. A leitura recupera um status já entregue quando o Darwin recusa o prazo após o fechamento do par. A perda de stderr não encerra o participante.

## Reconciliação

- 13 seletores novos, cada um com recibo de saída zero, e 22 seletores consumidores repetidos sem falha. 1.440 seletores cadastrados, 1.313 Python em 334 módulos e 127 Rust, sem execução de bateria.
- Na árvore ativa 6.857 decisões em src e os 11 métodos locais do mantenedor em separado (095615.igxcqfrf). Na cópia do índice 6.857 decisões, zero pendência (095619.kbTJAnfT). Com os 943 corpos de interfaces, 7.800.
- Provas congeladas íntegras (095608.mJX8N3Q3), migração (095610.umhrcqvf) e consumidores (095610.ZcbZlSGH) sem diferença.
- Cargo check completo e do binário sem features, na árvore ativa e na cópia do índice. Avisos preexistentes, nenhum erro de produto. A primeira extração da cópia omitiu tasks/evidencias e falhou em dois include_str! (095620.WHAwFWYa). Corrigida no roteiro de fechamento.
- Os 18 arquivos locais do mantenedor ficam fora do commit.

## Próxima onda

Revisão por método em oito frentes de arquivos exclusivos, com a pergunta adicional pedida pelo mantenedor: quem chama, quantas vezes na mesma operação, se o trabalho se repete sem necessidade, se o código está duplicado e se pertence ao Core. Inclui os cancelamentos P1 e P2 da [triagem](triagem_shutdown_d914.md), o Close por identidade ([OCL1–5](triagem_close_d914.md)) e a causalidade do perfil entre threads e processos.
