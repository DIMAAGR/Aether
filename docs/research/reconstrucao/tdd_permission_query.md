# AET-247 · Filtrar antes de abrir o APK

Base 596fe964, macOS 27 arm64, Rust 1.100.1 e Python 3.11.6. Evidências locais com prefixo `run-20261228-`. Fase 3, testes novos isolados. Sem inicialização de Android, execução de aplicativo, diferencial ou estimativa de latência.

## Caminho e limites

- `permissions::list` envia o filtro a `list_permissions_for`. `list_permissions` mantém o contrato de listar tudo. `container_states` ainda verifica os recibos da listagem. A seleção anterior à chamada de `describe` conserva a ordem, o nome sem distinção de caixa, a resolução do apelido admitido e as duas correspondências em caso de colisão. Texto digitado nunca vira caminho. Danos no pacote selecionado continuam visíveis e a CLI mantém a ausência de resultado.
- `describe` e `decide_permissions` recebem de `stored_with_digest` os mesmos bytes conferidos contra o recibo e o SHA-256 correspondente. Evitam uma segunda passagem de hash, sem compartilhar autorização entre operações. `stored_checked` e `base_with_digest` continuam responsáveis pela abertura e verificação. `session_choices` precisa observar a decisão vigente. O atalho privado `stored` que descartava o hash perdeu seu último consumidor e saiu após a compilação 182743.NWuInpKH.
- `inspect_internal` devolve o inventário e o arquivo ZIP emprestado. `inspect` e `inspect_with_arm64_native_compat_and_digest` descartam o segundo resultado. Ambos já solicitavam a passagem pelas demais ABIs. Permanecem os orçamentos, o DEX e a validação de bibliotecas. `outline` serve para outra finalidade. `inspect_permissions` passa o mesmo ZIP e o manifesto validado a `launcher_fields`. A resolução de componentes em `whole_manifest` preserva rótulo e ícone do aplicativo. Evitam-se a segunda análise do diretório central e a nova extração e leitura do XML. `launcher_metadata` conserva o contrato anterior para os outros consumidores.
- O rótulo literal dispensa a tabela na etapa de apresentação sem ícones. Referências de componentes ainda podem exigir a tabela em `whole_manifest` sob seu próprio orçamento. Erros opcionais de ícone não invalidam a inspeção obrigatória. Sem configuração nova no Settings.

## Red, Green e controles

| Caso | Antes | Depois | Evidência observada |
| --- | --- | --- | --- |
| R247-QRY1 | 182643.4Oz3Ct1R | 182740.j46VSK7h e 183024.Scz0a9OL | Dublê de quatro instalações. Chamadas de `describe` de 4 em cada uma de cinco consultas para 1, 2, 1, 1 e 0. Listagem integral e erros preservados. |
| R247-QRY2 | 182645.tAPyJlVL e 182659.fD4bwR83 | 182815.CObhvD7J e 183025.oMsfTNSK | Contadores na apresentação. Sem ícones, leituras da tabela e desenhos de 0 e 0 para literal, 1 e 0 para referência. Com ícones, 1 e 1 nos dois casos. A tentativa 182742.QLNoISoC dependia de o dublê de desenho forçar uma tabela preguiçosa. A versão final usa retorno direto. |
| R247-QRY3 | 182646.z6xbRsbN | 182743.dj1iQqWY e 183026.mveMb4cB | Controle estrutural da propagação do hash e do uso do mesmo arquivo e manifesto. |
| R247-QRY4 | Complementa os três controles | 182924.EaQL88Dn e 183028.yqhGmj3w | Um teste de produto aprovado, 1.528 filtrados, 11 avisos. ZIP e AXML próprios, DEX inválido recusado. Inventário igual à inspeção completa, rótulo Aether Activity Probe nos dois modos, 3.781 bytes, SHA-256 conferido com `sha256.lock` em 182843.9rSWjbO3 e no próprio caso. |

Reproduzir QRY1 a QRY3 pelos seletores em [cases.tsv](../../../tests/reconstrucao/cases.tsv). Para a fixture compilada usar `AETHER_RECONSTRUCTION_ACTIVITY_PROBE=1 python3 -B tools/architecture/focused.py R247-QRY4`. Integridade do legado em 183026.9x9E18O1 sem executá-lo. `cargo check --offline --locked --bin aether --features keystore,telemetry,rust-window` em 183059.OU5TuKzo com 39 avisos e `cargo check --offline --locked --lib --no-default-features` em 183108.oub9UN89 com 110 avisos. Ambos saíram com zero.
