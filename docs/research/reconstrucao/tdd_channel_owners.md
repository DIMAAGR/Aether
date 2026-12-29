# AET-249 · Trabalho repetido nos donos dos canais

Segunda passagem sobre be2f97b1, 29/12/2026. Recibos run-20261229-. Só contagens e estrutura, sem alegação de latência ou memória.

| Operação | Antes | Depois |
|---|---|---|
| Abrir uma biblioteca nova de um vizinho | 2 decisões de visibilidade, cada uma lendo o estado selado do outro app | 1 |
| Recusar um provider com 5 entradas de permissão | 5 decodificações das permissões declaradas | 1, e nenhuma se a plataforma responde |
| Copiar ambiente entre comandos em binder_domain | 4 laços iguais | `copy_env` |
| Achar uma opção do perfil fixado em binder_domain | 4 buscas iguais | `profile_path` |
| Perguntar vários acessos à política | 2 laços e 2 pares iguais | `query_all` |
| Filho iniciado por Command ou posix_spawn | `AngleProc` e `ViewProc` | `Spawned`, em `direct/mod.rs` |

**Biblioteca.** A cópia já aberta é lida antes da decisão de visibilidade, que assim continua depois da espera pela trava. O digest do APK continua conferido para cada biblioteca nova. O caso cobre troca de instalação, perda de visibilidade com a biblioteca aberta e bytes diferentes.

**Provider.** As declarações valem só para aquela chamada e são do mesmo manifesto. São lidas só quando uma entrada pede permissão que não é da plataforma, o que mantém a posição do erro.

**Dono.** Os auxiliares ficaram no menor módulo que contém todos os consumidores editáveis. `binder_policy.rs` e `processes/profile.rs` repetem os mesmos textos e pertencem a outra frente.

**Mantido.** `in_rust` é consultado ao abrir o canal das páginas e ao montar a janela. Uma consulta só mudaria quando a escolha congela, como já registrado em [revisao_presenter.md](revisao_presenter.md). `admits` monta o registro de permissões por pergunta, porque as decisões do usuário podem mudar entre elas. `Session::settings` reabre o volume já aberto em `configure`, e isso é revalidação.

| Caso | Red | Green |
|---|---|---|
| R249-CDN1 test_library | 101532.dHfxNk1S, (2, 1) | 101602.AQoUSBYH |
| R249-CDN2 test_accesses | 101533.GzioMunW, estrutural | 101604.PhmRD6WU |
| R249-CDN3 test_environment | 101533.IouRnaJs, estrutural | 101604.Vav9DF5M, repetido em 101732.SAnREGEb |
| R249-CDN4 test_provider | 101831.rSfQyj3m, 5 | 101844.IoSmEfw2 |

`Spawned` é mudança de lugar, conferida por Posix.test_one_event e test_registration_race com a montagem apontando para o novo arquivo. A reversão é por linha da tabela, sem dependência entre elas.
