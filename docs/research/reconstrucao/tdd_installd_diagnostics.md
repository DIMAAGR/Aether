# AET-245 · Diagnóstico recuperável em installd

Plano em `4dcc1f15`, após a [triagem de saídas](triagem_logs_ea1c.md). Ver também [revisão do serviço](revisao_installd.md). Referências abaixo a `src/subsystems/android/installd/`. O contrato local deriva de Android 15 r1. O corte altera somente o diagnóstico de dois erros tolerados no host. Não há alteração proposta à ABI, política Android, instalação no dispositivo ou configuração do Settings.

## Caminho e decisões

- `protocol.rs:89–110,154–201` valida descriptor, método e UID sistema/root antes do despacho. O lote de criação valida usuários antes de criar e emite uma resposta por item. Falhas propagadas de cleanup passam por `Failure::write` no escritor de exceção (:75–76). O recibo APP1 de `mod.rs:232–264` continua separado. A impressão integral de CreateArgs e Created em :263 tem consumidores em `tools/android_session/session.py:2046,2062,2214,2264`. **Permanece um risco de exposição na rota completa**, fora desta unidade. O mesmo vale para o Debug de Failure no protocolo.
- `app_data/creation.rs`. `remove_stage` verifica nome canônico e caminho, `remove_stage_locked` verifica pai, identidades, rótulos, direitos e inode do APK. A tolerância a ausência inicial não permite ignorar erro posterior. `installed_inodes` somente consulta CE e DE e exige dois inodes distintos não nulos. Não usar esses caminhos como sondas de um erro do sandbox.
- `create_app_data` inicializa os dois inodes em −1 e recebe o status de `create_locked`. Valida usuário, volume, pacote e appId. Preservar falhas duras de CE, notas de inode de cache, DE e perfis. `create_data_directory` usa `prepare` (ausência e proprietário), `create_directory` (ADD_NAME e CREATE), `repair_cache` e `force_cache_group` (permissão SETATTR e descendentes antes do topo), `relabel_tree` e `relabel` (só rótulos efetivamente alterados). `prepare_profiles` conserva grupos e reparo condicionado. Esses métodos não emitem as duas mensagens.
- Último laço de `create_locked`, :150–167. `paths::sandbox_paths` produz CE antes de DE quando ambos estão selecionados. Sem STORAGE_SDK, `destroy` aceita pai ou filho ausente e encaminha o restante a `delete` com REMOVE_NAME e RMDIR. Com SDK, somente app na faixa elegível chama walk e prepare. A falha individual é recuperável por reconciliação posterior. Não perder o segundo caminho ou modificar inodes quando stderr falhar.
- `app_data/migration.rs`. `migrate_app_data` e `migrate` verificam volume, pacote, marcas e autorização antes da substituição e transferência. Reconsultar o destino após marcação tem efeito semântico. O aviso em :90 pertence a `cleanup_invalid_package_dirs`, não à transferência. A limpeza visita sandboxes antes das raízes CE e DE. Pai inacessível é ignorado, erro de listagem é propagado, falha em abrir ou apagar uma entrada elegível é tolerada. Preservar arquivos comuns, diretórios válidos e a ordem das tentativas. `fixup_app_data`, `fixup_user` e `fixup_group` permanecem no reparo separado por proprietário, grupo, inode e força.
- Decisão proposta. Em cada ramo trocar somente a reprodução de caminho, nome e Display por linha literal, operação fixa `sdk-sandbox` ou `cleanup-invalid`, e espécie do erro. `binder::refusal::report_io` aceita operações Binder e Activity. Evitar introduzir essa dependência num dono de dados. A saída segue a mesma gramática sem cadastro adicional e sem reconsultar diretórios.

## Controles planejados

`tests.reconstrucao.installd_diagnostics.InstalldDiagnostics`, com métodos reais de criação e limpeza, caminhos e nomes sintéticos, dublê de diretório sem volume. R245-ILDG1 `test_sandbox` cobre preparar e destruir, CE e DE, erro fatal anterior, pacote inválido, UID inelegível e sucesso silencioso. R245-ILDG2 `test_cleanup` cobre entradas válidas e inválidas, arquivo, erro ao abrir e remover, continuação, raiz ausente e erro de enumeração. R245-ILDG3 `test_broken_pipe` exige que os dois fluxos concluam com stderr sem leitor. Comparar linhas inteiras, sem registrar nomes reais, e conferir as chamadas e o resultado recebido pelo chamador. Os seletores não simulam Binder, SELinux ou corrida no filesystem.

## Execução de 29/12/2026

macOS 27.0, rustc 1.100.1 edição 2024. Cada piloto isolado em diretório temporário privado. Substituir MÉTODO pelo nome indicado acima e executar individualmente.

```sh
~/.local/share/aether-context-tools/bin/evidence-run /bin/sh -c 'umask "$1"; shift; exec "$@"' sh "$(umask)" nice -n 15 python3 -B -m unittest tests.reconstrucao.installd_diagnostics.InstalldDiagnostics.MÉTODO
```

A verificação de montagem Python `065616.otY7Tz5U` encontrou sete pontos de entrada únicos. O primeiro rustc `065635.vsngQtrj` encontrou E0584 em comentário órfão da função seguinte. O recorte passou a encerrar no último corpo completo. `065644.lGPU5qgU` falhou na saída esperada e alertou para visibilidade do dublê. Após ajustar a visibilidade de Directory, sem alterar as asserções, os pilotos foram executados em série.

| Caso | Red, saída 1 | Green, saída 0 | Refactor, saída 0 |
|---|---|---|---|
| R245-ILDG1 | `065652.1Sw3RAWx` | `065702.tKMnlkTc` | `065710.PWDkLsAY` |
| R245-ILDG2 | `065653.BvfUV6Aa` | `065703.An8odi1P` | `065711.W2aB2MG5` |
| R245-ILDG3 | `065654.0uFNSOtn` | `065704.Z1um7p0S` | `065711.dhchoinu` |

Os dois primeiros Reds mostraram caminho e nome sintéticos em stderr. Com o pipe sem leitor, as duas rotas interromperam o filho. Após a substituição nos dois ramos, ILDG1 registrou quatro PermissionDenied (dois armazenamentos, preparação e destruição), manteve os inodes esperados e não registrou sucesso ou recusa anterior. ILDG2 registrou InvalidData e PermissionDenied na ordem e visitou a entrada seguinte sem apagar as válidas. Em ILDG3 ambos completaram o mesmo roteiro. O Refactor documentou as invariantes nos dois locais e priorizou a verificação do código de saída no piloto antes de comparar stderr.

Não há construção de nova String no diagnóstico, enumeração extra ou nova consulta de política. As mensagens não percorrem Display do erro nem o conteúdo fornecido. Nenhuma comparação de tempo. Os dois literais locais evitam uma dependência de Binder ou uma API que aceite texto livre. Reverter somente as duas escritas restaura o comportamento anterior, inclusive o risco de interrupção, sem migração de estado. Os pilotos não cobrem `mod.rs:263`, `protocol.rs:75`, integração e regressão em lote.
