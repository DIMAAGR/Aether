# Projeção de diretórios, descritores e FFI

Leitura estática em 977a6640 com a árvore local da abertura, inclusive modificações em dispatch.rs e descriptors/mod.rs. Caminhos abaixo relativos a src/subsystems/linux salvo indicação. [Três leituras integrais](linux.tsv). Sem execução ou alteração de testes.

## O que ocupa private_directory.rs

Em descriptors/private_directory.rs foram lidas as linhas 1–734, 3650–3654 e trechos dos testes. O arquivo permanece pendente de leitura integral. Contagem via Context Mode por intervalo e ocorrência de #[test] isolado em uma linha.

| Região | Linhas inclusivas | Extensão | Casos declarados |
|---|---|---:|---:|
| Produção antes dos testes | 1–734 | 734 | 0 |
| module_state_tests | 735–3469 | 2.735 | 40 |
| recovery_tests | 3471–3648 | 178 | 2 |
| owned_cache_dir | 3650–3654 | 5 | 0 |

Somados os dois módulos de testes ocupam 2.913 das 3.654 linhas (79,7%). Duas linhas separam blocos. A produção mistura concessão inicial, acesso a arquivos, notificações, persistência e energia do EventHub. A separação candidata mantém Descriptors como autoridade e private_directory/mod.rs como fachada. Avaliar implantação da projeção (6–319), operações de nomes e arquivos (321–733 e 3650–3654) e o dono da concessão de energia (84–98) pelos consumidores antes de decidir extrações.

**Dependência de nome P0.** O teste de recuperação em 3550–3605 relança o próprio executável com --exact e nome completo literal em 3580. Espera SIGKILL e depois verifica gerações excluídas mutuamente conforme a interrupção antes ou após o selo. Preservar a identidade do módulo e dos testes na migração. Mudança de caminho físico não exige mudar o nome lógico. A suíte legada segue intacta e pendente.

## Autoridades e transições

1. linux/mod.rs 720–759 fornece concessões de sistema, diretórios de servidor, raiz de dispositivos e energia. Em private_directory.rs 84–121, observar /dev não confere BLOCK_SUSPEND. Em 155–232, grant_system_state restaura arquivos opcionais antes da publicação, e aplica o selo após publicar. A autorização de diretório exige thread inicial, papel SystemServer, UID 1000 e vetores de acesso da sessão. place_directory (235–318) valida diretório, nomes, descritores de leitura, dono, modo, inode e links antes de inserir os recursos. Não remover o caminho SystemServer sem substituir e provar esses contratos.
2. descriptors/mod.rs 978–996 vincula o descritor fscreate ao TID. dispatch.rs 488 chega a creation_label.rs 32–81, que solta FILES antes de consultar a autoridade. SETFSCREATE exige resposta positiva. A sondagem de CREATE distingue erro de consulta de permissão negativa. A etiqueta solicitada só vale na thread. Para packages.list e staging, descriptors/package_state.rs 37–58 exige a concessão da classe e recusa arquivo prévio. private_directory.rs 444–449 exige correspondência na criação. chown_private (package_state.rs 63–106) verifica o inode atual e propaga a mudança de dono a descritores desse inode. Não confundir rótulo consultável com autorização de escrita.
3. file_syscalls.rs 457–472 trata procfs, null, volume e mudança sem posse antes da projeção privada. private_directory.rs 377–525 confere flags, selo, umask, rótulo e capacidade. src/platforms/macos/private_files.rs 128–166 usa openat com componente validado, O_NOFOLLOW, O_CLOEXEC e O_NONBLOCK. Criação é exclusiva e File assume o descritor obtido. O truncamento ocorre apenas após conferir metadados e inode. A sequência CREATE, OPEN e eventual MODIFY distingue criação de truncamento existente.
4. file_syscalls.rs 981–995 retém FILES durante rename. private_directory.rs 586–674 impede atravessar projeções restritas ou classes de persistência. Após renameatx_np no host (private_files.rs 178–202), atualiza a integridade, a projeção e os nomes dos descritores do inode correspondente. Publica MOVED_FROM seguido de MOVED_TO com cookie comum não nulo. Em 527–584, unlinkat antecede a persistência e a remoção do índice. A cópia selada pode sobreviver à retirada do nome até a substituição ser selada. Falha ao persistir devolve Pending depois da mutação física. Rastrear a reação do supervisor e a reabertura antes de alegar recuperação completa.

## Candidatos e provas

- **Repetição de execução.** private_open e open_private_file chamam private_child em 383 e 398 para a mesma abertura aceita, sem mutação intermediária. Duas buscas de separador, mapa e eventual conjunto de nomes. Passar parent e name emprestados do caminho à rotina interna pode preservar o retorno None para fora da projeção e dispensar expect. Medir uma resolução antes do acesso físico e contar separadamente a notificação posterior à mutação.
- **Constantes.** 1.024 entradas em 247, 450 e 622 representam um limite local de capacidade na publicação, criação e movimentação. Exercitar 1.023, 1.024 e 1.025, substituição sem crescimento e movimento interno. Os valores de 1 MiB em file_syscalls.rs 1006 e private_directory.rs 716 têm dimensões distintas, transferência por solicitação e extensão final do arquivo. Compartilhar a unidade preservando as duas políticas.
- **Erros.** private_directory.rs 321–329 mapeia ErrorKind para retorno negativo. errno.rs 11–41 consome código bruto e retorna positivo. Um PermissionDenied sintético vira -13 pelo primeiro e -5 pela negação do segundo. Testar falhas sintéticas e nativas antes de compartilhar conversores. Manter Pending distinto de uma recusa normal do convidado.
- **Custo ainda desconhecido.** file_syscalls.rs 1006–1047 toma SPACE e FILES, aloca e copia antes da escrita. Medir espera e posse separadas do custo de I/O. Em rename e chown a propagação varre os descritores abertos. Medir população, aliases por inode e frequência antes de propor índice adicional. Nenhuma dessas hipóteses justifica soltar uma guarda sem assegurar a estabilidade do recurso.
