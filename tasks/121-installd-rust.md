# AET-121 — Oferecer o `installd` da sessão em Rust

**Estado** — Em andamento.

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

- [ ] Conceder ao módulo de permissões o diretório de estado privado da sessão, sob a política original, com casos negados.
- [ ] Registrar `installd` pelo Service Manager original, com o papel próprio, e provar a negação a um papel não autorizado.
- [ ] Medir no boot quais métodos são chamados e com quais argumentos.
- [ ] Portar os métodos chamados, com testes unitários das regras e dos casos inválidos.
- [ ] Provar que nomes, caminhos e links maliciosos não saem do diretório da sessão.
- [ ] Comparar com o Android de referência os diretórios criados, com dono, modo e rótulo.
- [ ] Provar o encerramento: morte do `installd`, aviso ao PackageManager e limpeza.
- [ ] Levar o PackageManager além de `reconcileAppsData` e registrar o próximo limite.
- [ ] Verificar a [baseline do M00](../docs/engineering/baseline-m00.md).

## Fora do recorte

`dexopt`, perfis de compilação, snapshots, mover apps entre volumes e fs-verity entram só quando um caminho autorizado os chamar.
