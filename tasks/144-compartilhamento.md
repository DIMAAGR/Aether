# AET-144 — Separar infraestrutura comum de estado privado

**Em investigação** · Pós-M06 · QuickCore, Binder e memória · referência AET-133, aceite após AET-136.

## O que já se sabe

[368 vidas de workers](evidencias/144/workers.jsonl) nos registros activation.jsonl. Lote público 2d86c3908b com Counter e quatro pares de laboratório fee3d7114d, incluindo perda do segundo produtor. São 16 processos públicos e 44 por ambiente do laboratório, incluindo controles. Cada par inicia dois managed distintos. Os máximos observados abaixo não são simultâneos nem constituem soma de memória privada.

| Sessão | PID managed | Footprint máximo observado em MiB | Threads observadas no máximo | PID APK | MiB do APK | Threads do APK |
|---|---:|---:|---:|---:|---:|---:|
| Público Counter | 96577 | 129,0 | 132 | 96597 | 76,1 | 10 |
| Counter A | 94543 | 144,7 | 134 | 94561 | 77,5 | 11 |
| Counter B | 94637 | 218,1 | 133 | 94657 | 77,3 | 10 |
| Counter com Layout | 94739 | 155,9 | 135 | 94776 | 77,4 | 10 |
| Layout | 94833 | 144,2 | 133 | 94860 | 76,0 | 10 |

Reprodução com tests/differential/worker_inventory.py. Aplicar group a cada activation.jsonl de v6-public e v6-{same,distinct,loss,loss-distinct} nos lotes acima. Para cada PID chamar measurements com o primeiro monotonic_ns da sessão. Conservar origin_ns, ciclo, observações, delta e max_observed. A ausência de delta indica amostragem insuficiente. Não deduzir que os filhos do laboratório existam na rota pública.

## Trabalho e aceite

1. Cruzar src/core/app/activity/session.py (exercise_readiness, stage_role_apex, prepare_installer) com src/core/app/activity/{catalog,visual_request}.rs e src/subsystems/android/binder/domain.rs. Medir a composição efetiva e identificar quais páginas do ART, boot classpath, framework, ELF, DEX, APEX e caches o macOS já compartilha por objeto mapeado, proteção e geração. Registrar ausência de boot image no perfil imageless.
2. Comparar reabertura da mesma projeção imutável por descritor somente leitura com clones individuais. Chavear por versão, digest, ABI e política. Validar assinatura e identidade na aquisição. Mutações, updates, links, rollback e troca de geração devem invalidar a aquisição sem invalidar o leitor anterior autorizado além da sua concessão.
3. Avaliar serviço comum apenas no mesmo domínio com concessões por consumidor. Separar autoridade de credenciais, heaps, UID, permissões, Binder, dados CE/DE, foco, gráficos, Activities e revogação. Entre ambientes independentes começar somente com páginas públicas verificadas. Avaliar áudio, Metal, ANGLE e falha do provedor. Exigir ADR para nova autoridade de processo. Sem daemon antecipado.
4. Exercitar duas aquisições, cancelamento durante preparação, falha na inicialização, saída em ambas as ordens, morte, pressão, expiração e reativação. Exigir zero acesso entre ambientes, independência do sobrevivente, zero órfãos após último OUT e redução de trabalho e footprint incremental contra controle sob mesma pressão. Reverter à composição privada por geração. Matriz de custo na AET-146.

## Subtarefas

Checklist derivado em 19/12/2026 dos critérios desta tarefa e dos resultados já registrados abaixo. Marcado só o que tem evidência no próprio arquivo. O texto original foi preservado. 2/6 concluídas.

- [x] S1. Inventário de 368 vidas de workers e consumo por processo na composição pública.
- [x] S2. Limite de confiança do alocador gráfico.
- [ ] S3. Item 1: cruzar session.py com catalog, visual_request e domain e medir a composição efetiva.
- [ ] S4. Item 2: reabertura de projeção imutável por descritor somente leitura contra clones individuais.
- [ ] S5. Item 3: serviço comum só no mesmo domínio, com concessões por consumidor.
- [ ] S6. Item 4: duas aquisições, cancelamento, falha, saída nas duas ordens, morte, pressão, expiração e reativação.

**21/12:** [vista RO de backing anônimo](evidencias/144/projecao-vm.md#terceiro-recorte-de-2112--vista-ro-de-backing-anônimo), 2/2 em Darwin. Writer retirado, mudança de tamanho e mapa RW negados, sobrevivência e reaquisição RO comprovadas. Avaliação S4/S6 de projeções efetivas e custo segue aberta.

## Limite de confiança do alocador

Em 0828d3f, graphics_allocator.rs:11–14,83–108,149–198 distingue o produtor visual por UID 10009 e contexto SELinux. Mantém saldo e sockets pendentes na instância e recupera créditos por EOF na próxima aquisição visual. display/window_authority.rs:104–129 também verifica 10009, pacote do canal, PID autorizado, camada e fila. O mesmo UID local pode ocorrer nos dois ambientes. Preservar a fronteira de domínio atual até que cada operação seja ligada à identidade admitida, geração do domínio e proprietário da concessão. Não ampliar a lista de UIDs para compartilhar o worker.

Para AET-119/145, comparar dois ambientes com o mesmo UID convidado e gerações diferentes. Trocar entre eles handle, camada, canal, recibo e descritor. Exigir recusa sem alteração de saldo ou foco do vizinho. Esgotar a cota de um, fechar com quadros em voo, confirmar retirada depois da última referência e reabrir com geração nova. Controlar EOF tardio e PID reciclado. O segundo consumidor precisa continuar a apresentar e receber entrada autorizada durante a revogação do primeiro.

### Consumo por processo na composição pública

17/12, 39f2702. O inventário de 368 vidas inclui oito sessões de pares de laboratório com 44 filhos por ambiente. Os diretórios dos pares saíram da rotação. Não estimar custo incremental a partir da subtração de picos nem atribuir memória comum por igualdade de digest. Comparar separadamente os papéis de managed, installer, activity-probe, autoridade e apresentador nas rotas da CLI. [Matriz](146-escala.md#atribuição-por-processo). A migração do orquestrador moveu exercise_readiness para tools/android_session/session.py.

[Build 19 · 96 processos](146-escala.md#resultado-do-build-19) em seis sessões. Dez dos 16 filhos por sessão com pares observados. Próximo passo é ampliar a cobertura dos processos vivos antes da retirada.

### Recorte independente de 21/12 · Identidade das projeções e dupla vista Darwin

[Plano e investigação](evidencias/144/projecao-vm.md). S3/S4 permanecem abertos. Inventário Q: 67 arquivos públicos de digest declarado comum com inodes distintos (73.301.314 bytes). Fixture própria 4/4: duas vistas do mesmo inode compartilharam identidade VM e 512 páginas por vista; clones APFS apresentaram objetos distintos nas duas ordens. Sem executar APK nem alterar o produto. [Aquisição Artifact](evidencias/144/projecao-vm.md#segundo-recorte-de-2112--aquisição-da-mesma-versão-pelo-dono) 4/4, duas FDs RO do inode e troca de versão/links. Falta custódia imutável durante concessão e sua revogação, medição real de processos ART.

**21/12:** [COW de artefato regular RO](evidencias/144/projecao-vm.md#quarto-recorte-de-2112--cow-de-artefato-regular-somente-leitura-planejamento), quatro casos anteriores preservados e quinto controle: MAP_SHARED/mprotect RW negados, duas páginas privadas, bytes/metadata e vizinho íntegros.

**21/12:** [backing anônimo RO entre três processos próprios](evidencias/144/projecao-vm.md#quinto-recorte-de-2112--objeto-ro-anônimo-de-8-mib-entre-processos-planejamento), 8 MiB, identidade VM e 512 páginas por vista preservadas após retirada/reacquisição, ambos FDs RO recusaram escrita compartilhada e resize, três filhos recolhidos. Primeira medida de cópia 1,158 ms e duas aquisições 0,892 ms; uma amostra isolada, custo de ART e integração pendentes.
