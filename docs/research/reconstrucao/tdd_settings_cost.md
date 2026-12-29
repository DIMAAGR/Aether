# AET-241 · Custos de contas e permissões do Settings

Plano antes do Red em 6c97e75c, com [PS1–4](settings_perfil.md) na árvore. A [revisão nominal](revisao_settings.md) identificou dois percursos multiplicativos no desenho. Nesta etapa não mudar o produtor, a leitura das concessões, as regras de escolha, as confirmações ou a ordem de entrega pela fila serial.

SET1. accounts_page prepara alvos para remoção e para K revogações, cada qual com uma cópia de K pacotes. Compartilhar uma única identidade de tipo e nome por conta entre os botões. Repassar a identidade ao trabalho de revogação sem depender da vida da página. O pedido de remoção já carrega apenas tipo e nome. Testar o método com vistas inertes, contas homônimas, pacote conhecido e ausente, conta vazia, lista longa, custo de Clone instrumentado e argv da CLI extraído. Exigir zero cópias de listas e mesmo alvo mesmo quando o catálogo original não existe mais.

SET2. privacy_page calcula 21 contagens invocando choice sobre cada aplicativo. Esse predicado só distingue a presença de pelo menos uma permissão na categoria, incluindo fundo isolado. Contar cada categoria uma vez por aplicativo em uma passagem das chaves, com memória limitada pela quantidade de categorias. Confrontar o vetor com o predicado anterior para todas as categorias. Contar as chamadas a Category::of entre início e fim da projeção, uma por permissão legível e nenhuma quando ausente. Preservar a lista de erro e a ocultação de Other sem resultados.

Casos exatos em tests/reconstrucao/settings_cost.py com rustc avulso. Sem AppKit, conta real, CLI de produto ou escrita de decisão. Repetir os quatro seletores de perfil após ajustar os três arquivos. O ensaio nativo de diálogo e a compilação integrada pertencem à validação coordenada. Reverter as mudanças de tipo e todos os seus consumidores juntos.

## Resultado focal de 29/12/2026

[SettingsCost](../../../tests/reconstrucao/settings_cost.py). macOS 27.0 arm64, rustc 1.100.1 edição 2024. Cli e trecho do controlador reais extraídos sobre model.rs de produção, sem cfg(test). O dublê de vistas registra alvos, títulos e categorias. Cada execução foi isolada em diretório temporário, com 42 a 45% de memória livre e mais de 2 GiB disponíveis em disco antes de iniciar cada processo. Invocação para cada sufixo abaixo, prefixo de recibos run-20261229-.

```sh
(umask 077 && ~/.local/share/aether-context-tools/bin/evidence-run nice -n 15 python3 -m unittest tests.reconstrucao.settings_cost.SettingsCost.test_account_targets)
```

| Caso | Seletor | Red 1 | Green 0 | Refactor 0 |
| --- | --- | --- | --- | --- |
| R241-SET1 | test_account_targets | 030348.L5RqYgks | 030425.IHglePWU | 030446.KxgNd6kj |
| R241-SET2 | test_permission_totals | 030350.D4aL2RHc | 030414.VLVciAbZ | 030447.L1wFgDBd |

SET1 mediu 4.162 entradas de allowed copiadas no Red contra zero previsto. Com 64, 1 e 0 concessões, eram 64 × 65 + 1 × 2 entradas para 68 alvos. A primeira tentativa de Green 030412.jJjIfIbb recusou Account onde se esperava a identidade compartilhada. Corrigidos o ponto de construção do alvo e o ponto de captura do pedido confirmado. A versão final cria um Arc<AccountIdentity> com tipo e nome por cartão e só replica referências e os pacotes individuais. A fila de remoção preserva as duas strings próprias. O Refactor tornou os clones de Arc explícitos e conferiu identidade comum dentro do cartão, distinta após retorno, descarte das vistas e argv após liberar os alvos. A seleção A→B→A mantém o pedido original, incluindo tipo e pacote, sem consultar o catálogo substituto. A CLI ainda decide se pode efetivar a operação. A prova de identidade tem alcance de tipo e nome, sem geração de conta no protocolo.

SET2 mediu 399 chamadas a Category::of em 19 ocorrências de permissões legíveis somadas sobre seis prefixos do mesmo catálogo. A contagem passou a 19. O oráculo antigo de choice roda fora da janela de medição e confere a ordem e os títulos de todas as categorias visíveis. Category::app_counts usa dois vetores de tamanho fixo na pilha e discrimina cada permissão uma vez. As variantes de Category são contíguas e ALL cobre o conjunto. Alterações no enum devem manter essa propriedade ou substituir a indexação. Não houve mudança no controle de concessão ou nas regras em páginas de detalhe.

Repetidos individualmente os quatro [casos de perfil](settings_perfil.md). PS1 030450.8gCPBuem, PS2 030450.JREHsOoK, PS3 030451.nHZluw18 e PS4 030452.edOSfEYR. Um caso aprovado por recibo, sem avisos nos Refactors e repetições. Testes de produção congelados de cli.rs e model.rs iguais ao índice desde o primeiro cfg(test). Atualizado [inventário](indices/settings.tsv) para 146 posições, 17 alteradas e 129 preservadas, conferidos os cinco hashes. Revisão de fontes e recibos por Context Mode, estado pelo RTK. As contagens não medem tempo de desenho, tamanho do heap ou custo de comandos reais.
