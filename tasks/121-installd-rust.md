# AET-121 — Oferecer o `installd` da sessão em Rust

**Estado** — Concluída em 10 dez. 2026.

**Dependências** — [AET-029](029-binder-transacao.md). Desbloqueia a [AET-030](030-inicializacao-sessao.md).

**Origem** — Decisão do mantenedor em 10 dez. 2026. [ADR 027](../docs/decisions/decisoes.md#adr-027--installd-da-sessão-em-rust)

## Entrega

Um serviço `installd` nativo do Mac, escrito em Rust, que porta a lógica do `installd` do Android 15 r1 e atende ao PackageManager original pelo Binder da sessão. O PackageManager e os APKs não mudam.

## Ponto de partida

O SystemServer com o [perfil AOSP](030-inicializacao-sessao.md#packagemanager-com-o-perfil-aosp) varre 12 pacotes e entra em `reconcileAppsData`. Nesse ponto faltam duas coisas:

- **Diretório de estado do módulo de permissões.** `/data/misc/apexdata/com.android.permission` existe no Android antes do SystemServer. Não é responsabilidade do `installd`. É o que para o boot hoje.
- **`installd`.** O `Installer` procura o serviço, não encontra e tenta de novo.

## O que o fonte mostra

O `installd` r1 está completo em [`frameworks/native/cmds/installd`](https://android.googlesource.com/platform/frameworks/native/+/refs/tags/android-15.0.0_r1/cmds/installd), sob Apache 2.0. O `IInstalld` tem 52 métodos. A leitura dos chamadores no PackageManager aponta os candidatos abaixo. A lista efetiva sai da execução.

| Método | Chamador | O que faz |
| --- | --- | --- |
| `invalidateMounts` | `Installer.connect` | Relê os volumes montados |
| `setFirstBoot` | `PackageManagerService` | Ativa cotas por projeto, se o sistema de arquivos oferecer |
| `createUserData` | `UserDataPreparer` | Cria os diretórios de configuração do usuário |
| `createAppData`, `createAppDataBatched` | `AppDataHelper` | Cria os diretórios de dados de cada app e devolve os inodes |
| `cleanupInvalidPackageDirs` | `AppDataHelper` | Remove diretórios com nome de pacote inválido |
| `fixupAppData` | `AppDataHelper` | Corrige dono e modo dos caches |
| `destroyAppData` | `AppDataHelper` | Apaga os dados de um app |
| `reconcileSdkData` | `PackageManagerService` | Cria os diretórios do SdkSandbox |
| `migrateLegacyObbData` | `PackageManagerService` | Migra dados OBB antigos |

## Desenho

- **Processo próprio.** O `installd` roda separado dos processos convidados, com o papel Android `installd` (UID 0, `u:r:installd:s0`). O papel vem do compositor. O Service Manager original confere o registro pela política SELinux da imagem.
- **Autorização.** Cada método repete as verificações do original. O chamador precisa ser o UID 1000, e usuário, UUID, nome de pacote e caminho são validados antes de qualquer operação.
- **Armazenamento.** O serviço recebe um diretório privado da sessão e só opera abaixo dele, por descritores. Nada é resolvido por caminho do Mac, e links simbólicos não são seguidos.
- **Dono, modo e rótulo.** O macOS não deixa um processo comum trocar o dono de um arquivo. Esses valores ficam num registro da sessão, e o convidado os observa por ele.
- **Sem sucesso falso.** Um método não portado devolve erro e deixa o nome no log. Cotas e montagens informam o que a sessão realmente oferece.

## Critérios de conclusão

- [x] Conceder ao módulo de permissões o diretório de estado privado da sessão, sob a política original, com casos negados.
- [x] Registrar `installd` pelo Service Manager original, com o papel próprio, e provar a negação a um papel não autorizado.
- [x] Medir no boot quais métodos são chamados e com quais argumentos.
- [x] Portar os métodos chamados, com testes unitários das regras e dos casos inválidos.
- [x] Provar que nomes, caminhos e links maliciosos não saem do diretório da sessão.
- [x] Comparar com o Android de referência os diretórios criados, com dono, modo e rótulo.
- [x] Provar o encerramento: morte do `installd`, aviso ao PackageManager e limpeza.
- [x] Levar o PackageManager além de `reconcileAppsData` e registrar o próximo limite.
- [x] Verificar a [baseline do M00](../docs/engineering/baseline-m00.md).

## Resultado

O `installd` em Rust atende ao PackageManager original no boot com o perfil AOSP. O PackageManager passa por `reconcileAppsData`, e cada um dos cinco pacotes que pedem dados recebe seus diretórios. O boot agora para quando o PackageManager grava as próprias configurações em `/data/system`.

### Métodos que o boot chama

A primeira execução recusou tudo e registrou os nomes. Dos 52 métodos, o boot chama seis:

| Método | Comportamento portado |
| --- | --- |
| `invalidateMounts`, `setFirstBoot` | Conferem o chamador e concluem. A sessão não monta armazenamento externo e não tem cota por projeto, então não há o que reler nem ativar |
| `cleanupInvalidPackageDirs` | Apaga restos de remoção e nomes que nenhum pacote pode ter |
| `createAppDataBatched` | Cria os dados de CE e DE, os caches e os perfis, com dono, modo e rótulo. Devolve os inodes |
| `migrateAppData` | Move os dados para o armazenamento padrão do app |
| `fixupAppData` | Corrige o grupo dos caches |

`createAppData` usa o mesmo código e também responde. Os demais devolvem `ENOSYS` com o nome do método.

### Autorização

- **Papel.** Outro processo, com o mesmo programa e o papel `shell`, teve o registro recusado pelo Service Manager original. `shell` não encontra o serviço, e `system_server` encontra.
- **Chamador.** Todos os métodos exigem UID 1000 ou 0. O original deixa alguns abertos a quem encontrar o serviço.
- **Política.** Antes de criar, apagar ou trocar o rótulo de um diretório, o serviço consulta a política da imagem como `u:r:installd:s0`. O teste nega cada consulta de uma instalação, uma por vez, e a operação falha em todas.

### Contenção

Cada operação abre um componente por vez, sem seguir links. Os testes cobrem `..`, barra, NUL, nome vazio, links para fora e nomes de pacote malformados.

O volume padrão do macOS não diferencia maiúsculas, e o Android diferencia. Sem cuidado, `COM.EXAMPLE` abriria os dados de `com.example`. O serviço recusa uma entrada alcançada por outra grafia.

### Comparação com o Android de referência

O `ls -ldZn` do AVD fixado deu dono, modo e rótulo dos dados de `android`, `com.android.shell`, do PermissionController e do PackageInstaller. Os testes unitários criam os quatro com os mesmos UIDs e obtêm os mesmos valores, e o harness confere os 40 diretórios que cada boot cria. É uma comparação de listagens. A mesma chamada AIDL não foi executada nos dois ambientes.

### Encerramento

Com `--installd-death`, o harness mata o serviço durante a varredura. O `Installer` original registra `installd died; reconnecting`, procura o serviço de novo e segue sem preparar dados. A prova expôs duas falhas do Aether, agora corrigidas:
- **Alvo morto.** Uma transação para um processo encerrado devolvia `EIO` ao `ioctl`. O kernel entrega `BR_DEAD_REPLY` à thread, e o Java vê `DeadObjectException`.
- **Threads Binder.** O SystemServer da sessão não tinha nenhuma, então não recebia avisos nem chamadas. No Android, o Zygote as inicia antes do `SystemServer.main`. O perfil AOSP passou a iniciá-las com as funções do `AndroidRuntime` r1.

### Limites

- Os diretórios ainda não aparecem para os processos convidados. Dono, modo e rótulo ficam num atributo do inode no Mac, e a concessão aos apps entra com a AET-030.
- Só existe o usuário 0.
- Sem arquivos de app, `fixupAppData` e a troca de rótulo só conhecem diretórios. Um arquivo comum provoca erro.
- Trocar o `appId` de dados existentes devolve `ENOSYS`.
- O kernel pode criar threads Binder adicionais sob demanda (`BR_SPAWN_LOOPER`). O Aether ainda não, e o SystemServer tem uma.

[Código](../src/subsystems/android/installd/mod.rs) · [Reprodução](../tests/differential/README.md#installd-da-sessão) · [Evidências](evidencias/121-installd-rust.tsv)

## Fora do recorte

`dexopt`, perfis de compilação, snapshots, mover apps entre volumes e fs-verity entram só quando um caminho autorizado os chamar.
