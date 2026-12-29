# AET-241 · Segunda passada por método sobre be2f97b1, onda 1

29/12/2026, fase 3. macOS 27.0, ARM64, 8 GiB, rustc 1.100.1 e Python 3.11.6. Recibos run-20261229-. Nove frentes com arquivos exclusivos. As frentes não compilaram com Cargo. A coordenação leu os diffs, integrou os índices e serializou os builds.

A pergunta por método foi a pedida pelo mantenedor. Quem chama, quantas vezes na mesma operação, se o trabalho se repete sem necessidade, se o código está duplicado e se pertence ao Core.

## Resultado por frente

| Frente | Corpos lidos | Alterados | Evidência principal |
|---|---:|---:|---|
| activity | 1.111 | 21 | [transação da Activity](tdd_activity_transaction.md) |
| canais | 227 | 31 | [canais privados](tdd_private_channels.md), [donos](tdd_channel_owners.md), [confiança do provedor web](tdd_web_trust.md) |
| core | 238 | 36 | [abertura](tdd_opening_reuse.md), [parada por identidade](tdd_stop_identity.md), [registros](tdd_private_records.md) |
| display | 233 | 20 | [ciclos](tdd_presentation_cycles.md), [vez](tdd_presentation_turn.md), [pressão](tdd_zephyr_pressure.md), [posse dos Gates](tdd_gate_ownership.md) |
| host | 110 | 44 | [primitivas](tdd_host_primitives.md), [donos](tdd_host_ownership.md), [ZIP](tdd_zip_checks.md) |
| linux | 121 | 45 | [escritas no convidado](tdd_guest_writes.md), [consultas por syscall](tdd_syscall_lookups.md) |
| pacotes | 301 | 53 | [AXML](tdd_axml_cost.md), [projeções](tdd_component_projection.md), [Binder](tdd_binder_costs.md) |
| perfil | 239 | 39 | [árvore](tdd_profile_tree.md), [aberturas](tdd_profile_openings.md), [seleção](tdd_profile_selection.md) |

A contagem de corpos lidos soma as duas frentes de perfil e inclui métodos vistos por mais de uma. O índice conta cada corpo uma vez.

## Defeitos encontrados na revisão

- A publicação local da tela parava quando não havia movimento ativo.
- A tecla ficava marcada como pressionada quando o envio do fim era recusado no despachante local. O remoto conserva o comportamento e está nos encaminhamentos.
- A confiança no provedor web valia para a primeira versão vista. Uma troca do pacote agora obriga nova conferência.
- A abertura autenticava duas vezes o mesmo APK externo.

## Reconciliação

- 130 seletores novos. 128 em Python passaram na árvore integrada e os dois em Rust também (151924.4scO2ryI e 151947.wIxmn95j).
- 475 seletores existentes que extraem funções alteradas foram repetidos. 465 passaram. Os dez restantes falhavam na montagem e não no comportamento, porque os dublês desconheciam donos novos ou uma contagem congelada incluía corpos revistos. Corrigida a montagem, os dez passam, e os seis de `binder_release`, quebrados desde e8b1e115, também.
- `package_admission` e `package_fronts` congelam o texto movido na separação de arquivos. O controle agora nomeia cada corpo revisto depois e congela os demais. O digest dos demais é igual ao dos mesmos corpos antes da revisão.
- 37 testes Rust da campanha na biblioteca (151924.KxZ8Bi9y), 4 no binário e 17 na ferramenta de arquitetura, sem falha.
- Um caso novo desta mesma onda, R245-RFSL1, perdeu três recusas que contradiziam o contrato da campanha. Nenhum caso do manifesto legado foi alterado.
- Na árvore ativa, 6.929 decisões em src e os 11 métodos locais do mantenedor em separado (152108.k47czAHI). Na cópia do índice, zero pendência (152112.s5VXzm6Y). Com os 943 corpos de interfaces, 7.872. Cadastro com 1.570 seletores, 1.441 em Python.
- Manifesto legado, migração e consumidores íntegros. Cargo check completo e do binário sem features na árvore ativa e na cópia do índice, com avisos anteriores à onda.

## Limites

- Contagens de chamadas, travas, alocações e syscalls em pilotos. Nenhuma medição de tempo, memória ou energia.
- Os testes legados de `munmap`, `mremap`, `madvise`, `mprotect`, pacotes de display e manifesto não rodaram. Aguardam a ordem de validação da campanha.
- Sem suíte integral, diferencial, sessão Android, benchmark ou M00.

## Próxima onda

[Encaminhamentos abertos](indices/encaminhamentos.tsv), 55 itens por arquivo e método, com a prova pedida. Parte deles depende de arquivos com alteração local do mantenedor. Seguem também os corpos de activity mantidos sem motivo individual e os arquivos do core ainda sem segunda passada.
