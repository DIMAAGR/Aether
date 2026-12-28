# Governança e provas fora da enumeração convencional

Leitura estática sobre 977a6640 e alterações locais de 28/12/2026. [Nove arquivos integrais](governanca.tsv). Sem execução. A comparação usa a coluna origem de [legado.tsv](legado.tsv). Um arquivo auxiliar, uma suíte, uma execução e um caso individual são unidades diferentes.

## Três caminhos de validação

1. `tests/verify.sh` L10–40 exige Darwin arm64, Rust e Cargo 1.100.1. Executa formatação, fixtures, Clippy, `correctness.py`, receita DEX e verificação de artefatos. A opção Android acrescenta hashes, thread pointer e relógio ART. O script usa saída imediata em falha. Não serve sozinho para continuar todos os casos independentes de um lote.
2. `.github/workflows/roadmap.yml` L3–33 verifica catálogo e testes Python em PRs filtrados ou despacho manual. A atualização de Issues tem fluxo separado em main com hash revisado. Nenhuma escrita é necessária para conferir fronteiras de módulos.
3. `.github/workflows/release.yml` L8–46 e L150–171 cobre alterações de Cargo.toml na main, tags de versão e acionamento manual. Usa unittest de release e empacota sob condições. O despacho manual também permite verificação sem abrir rascunho. Esses dois workflows não estabelecem verificação automática das camadas Rust em todo PR de código.

`tests/differential/correctness.py` L13–26 enumera com Cargo e agrega por regex. Repete os ignorados por nome com `--lib --exact --ignored` exceto a tabela externa de locale. Isso inclui medições ignoradas da biblioteca quando registradas na configuração usada, por exemplo `stages::tests::overhead_of_one_stage`. Um ignorado de integração não é selecionável por esse segundo comando. A comparação final L45 cobra o total. Verificar por alvo e feature ao consolidar. Não usar esse executor para guiar Red–Green–Refactor.

## Suplemento ao legado por entrada executável

| Origem e linhas | Contratos e controles |
|---|---|
| `tools/release/verify_install.sh` 4–35 | Exclusivo de runner GitHub descartável arm64. Confere hash do Counter, igualdade do PKG, inspeção, instalação, primeiro frame nas duas aberturas e falhas fatais em logs. Invoca a CLI com ambiente de launcher. Não comprova interação com Finder. |
| `tests/differential/audio-none-test.py` 10–56 | Captura existente de áudio e servidor. Caminho normal rejeita perfil cruzado e nove mutações. Transição de volume rejeita três combinações de opções e três mutações. Preservar os perfis e o oráculo de Binder. |
| `interfaces/settings/tests/gui.py` 73–167 | HOME privado, Gallery, permissões, persistência em novo processo, corrupção, navegação e CLI indisponível. O instalador de fixture escreve o recibo diretamente. |
| `interfaces/settings/tests/accounts.py` 30–96 | Contas sintéticas, cancelamento, revogação de todos os tipos de acesso do par escolhido, leitura falha versus lista vazia, cancelamento do aviso microG. |
| `interfaces/settings/tests/manage.py` 13–105 | Requer HOME descartável com app instalado e ambiente bench. Recusa desinstalação em uso, cancela, encerra, limpa dados, elimina ambiente e desinstala. O marcador depende de assert, desativável sob Python otimizado. Exigir HOME isolado por construção na prova e recusar otimização. Não usar instalação pessoal. |

Os três roteiros Settings compartilham `gui.Window`, que compila `drive.m` e conversa por pipes. O driver Swift de Studio aparece em `interfaces/studio/tests/gui.py` L156. Esses drivers não contam como casos adicionais. As capturas de tela sozinhas não validam comportamento. Conferir a expectativa de indisponibilidade da página Accounts em gui.py L139–141 frente à navegação de accounts.py L39–43 com insumos distintos, sem alterar expectativas.

A comparação de caminhos também encontrou 43 scripts Shell diretamente em tests/differential ausentes da enumeração. Incluem preparação de artefatos e coordenação. À época desta leitura, a classificação estava pendente. A [matriz posterior](matriz.md) vincula os inventários individuais dos 43 scripts. Para a futura governança, separar piloto sem boot com violações deliberadas de fronteira, ciclo e duplicação, testes de integração nativa e provas exclusivas de distribuição. Nenhuma aprovação inferida da presença dos arquivos.
