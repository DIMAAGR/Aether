# AET-241 · Identidade da raiz de dados

Em edec7810, [ILD7](tdd_installd.md) contou uma chamada a set_identity antes de DirectoryNotEmpty. O novo controle IR1 verifica se a identidade muda realmente. Não consultar dados de pessoas.

- `core/app/activity/package_cache.rs::stage_application` usa Lease::data, valida o vínculo e clona o descritor para `prepare_empty`. Manter a titularidade da aplicação para `write_code`. `prepare_empty` duplica novamente o FD, verifica o modo e lista o conteúdo antes de invocar `layout::prepare` pelo descritor inicial.
- `installd::serve_with_receipt` só permite recibo se reopen. Na via sem recibo e sem reabertura chega diretamente a `layout::prepare`. `Directory::root` confere pasta 0700 e chama `set_identity` que passa por `Identity::record` e `private_files::set_attribute` até fsetxattr. `layout::prepare` só então enumera via entries e cria os 36 diretórios. `layout::reopen` consulta e compara identidade sem atribuí-la.
- Centralizar a verificação de pasta privada e vazia em `Directory::root` antes da primeira gravação. Manter a conferência de `layout::prepare` após a mudança de estado e antes de criar descendentes, para detectar ocupação tardia. O descritor fixa a raiz, sem garantir exclusão contra alteração simultânea sob o mesmo usuário do host. Remover a duplicação e a validação preliminar de `prepare_empty`. Não alterar roteamento, perfil Android, reabertura ou Settings. A recusa de conteúdo já presente ou erro de enumeração passa a preceder qualquer falha da gravação. Em caso de divergência manter a barreira de escrita e revisar a composição da entrada específica.

IR1 deve preservar o atributo anterior e a sentinela da pasta já ocupada, detectar nome não UTF-8 com InvalidData, rejeitar modo compartilhado e arquivo normal, e gravar a identidade esperada no caso vazio. IR2 mede descritores duplicados e verificações na inicialização, exige verificação de CE, preserva a recusa se conteúdo aparece durante a gravação e exige que os dois caminhos recusem sem mutação na primeira enumeração defeituosa. Sem simular sucesso de sessão ou executar o legado. Repetir ILD7 como diagnóstico.
## Evidências de 29/12/2026

macOS 27 arm64, rustc 1.100.1. Executar `python3 -B -m unittest tests.reconstrucao.installd_root.InstalldRoot.test_real_attribute` com um método por vez. Recibos run-20261229-. Red 1, Green e Refactor 0.

| Caso | Método | Red | Green | Refactor |
| --- | --- | --- | --- | --- |
| IR1 | test_real_attribute | 010949.dFbgha70 e 011018.xVmlUFjY | 011023.g4Ihj8sR | 011041.L5Zl6ySM |
| IR2 | test_admission_order | 010951.Quhgqlxy | 011004.HqnsY5vZ e 011024.ed9QArY4 | 011043.FxrWJPqA |

Em pasta própria 0700 com sentinela, o xattr aether.android.inode mudou de UID 2000 para 1000 no Red, mesmo com erro. As duas entradas agora preservam bytes e conteúdo preexistentes. Pasta vazia recebe UID e GID 1000, modo Android 0771 e rótulo de raiz. O primeiro Green de IR1 (011002.0JFHQqCu) parou na criação da segunda fixture porque o sistema recusou o nome de byte 255 com EILSEQ. Essa condição agora é injetada no enumerador, com nome real válido. Red repetido contra mod e storage de edec7810. O método de gravação é o do projeto, o getter lê o atributo pelo descritor. A enumeração usa read_dir após conferir inode. As 36 criações e a verificação de CE são simuladas. IR2 registrou uma duplicação interna antes, zero depois. Ambas as observações permanecem separadas pela mutação, o erro da primeira impede a gravação, o erro da segunda impede iniciar os descendentes. Não há promessa de rollback após gravação bem-sucedida se outro escritor intervier.

Diagnóstico ILD7 repetido em 011044.f6TjxwWk, uma tentativa de gravação caiu a zero. Controles ILD1 011044.PgtRVntY, ILD4 011045.0yTyOFOy, ILD5 011046.i9scTV5z e ILD6 011046.4m5YeF0A passaram. ILD8 011047.8kRe7N6r continua reproduzindo a aceitação de sobras diretamente no serviço simulado. Não aprovar o despacho com base nesse resultado.
