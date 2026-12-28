# AET-251 · R251-SCOPE · Propriedade das raízes por montagem

Abertura 96e3a26f, continuação de [escopos e recuperação](revisao_volume_scope.md) e [empréstimo na travessia](tdd_volume_roots.md). Uma aplicação com armazenamento compartilhado passou de **sete a quatro descritores persistentes** no piloto isolado, contando os diretórios das duas montagens e o diretório privado para locks. Os contadores comparam janelas independentes no mesmo desenho de fixture. Não incluem a tabela completa, Binder, descritores de folhas ou VMAs. A prova de 16 pais do recorte anterior mede outra coisa. Não se somam as contagens.

## Revisão por caminho

- Em `src/subsystems/linux/descriptors/volume.rs`, `grant_app_data` (1025) ainda verifica domínio, UID, grupo, modos e MLS dos dois diretórios antes da política inicial. `attach_app_volume` (1080) tinha duas duplicações de CE dentro de vec!, invisíveis à contagem sintática de chamadas. `attach_volume` (1122) já recebe CE por valor e examina a raiz antes de publicar. Agora os prefixos /data/user/0 e /data/data do mesmo pacote apontam para essa raiz. O prefixo /data/user_de/0 conserva o File separado. Nenhuma referência depende da posição do Volume em memória.
- `volume_at` (1170) mantém os filtros de concessão, NUL, vizinhança e recuo. `parent_below` (374) resolve o prefixo estrito com `scoped` (876). Somente um prefixo aceito seleciona o File por `ScopeRoot::directory` (85). A vida do empréstimo termina até a retirada da tabela. `enter` (340) continua revalidando identidade, DAC e SEARCH. Não se compartilha o estado da listagem nem o cursor de folhas. A normalização de caminhos ficou fora do corte.
- `volume/shared.rs::grant_shared_storage` (137) mantém o token posterior e a decisão de acesso. `attach_shared_storage` (166) reutiliza sua própria raiz para MOUNT. Continua exigindo volume privado, modo 0700 e ausência de outra montagem. A cópia de private.root em 182 é necessária, pois `volume/recovery.rs::resize_guard` (469) e `app_writer` (429) usam esse local para os locks. Tirar o volume privado da fixture não invalida esse descritor.
- A seleção de `descriptors/mod.rs::mapping_source` e `volume/recovery.rs::recovery_mapping` (585) continua usando o volume privado para WAL. `app_index` (478) rejeita nomes externos antes de adquirir o escritor. Depois compara nome e FD, mede a extensão em regiões de 32 KiB e consulta a política. `volume.rs::data_mapping` (1849) mantém o veto a -shm mesmo após recusa da recuperação. Nada alterado no dispatcher de mapeamento ou na ordem de retirada dos locks.

## Fixture e recibos

macOS 27.0 arm64, rustc 1.100.1 e Python 3. Um processo de libtest por comando sequencial em diretório temporário. O adaptador `tests/reconstrucao/volume_scope.py` reutiliza extração de fonte, contador F_GETFD e execução exata de `volume_roots.py`. Em cada Red, todas as contraprovas precedem a asserção de quantidade. O teste Rust executado falhou com 101 e unittest respondeu 1. Green e Refactor tiveram saída 0, um teste Python, um Rust, zero filtrados e recibo validado por `tools.architecture.focused.passed`.

```sh
~/.local/share/aether-context-tools/bin/evidence-run /bin/sh -ec 'umask 022; exec python3 -B -m unittest -v tests.reconstrucao.volume_scope.VolumeScope.test_private_pins'
~/.local/share/aether-context-tools/bin/evidence-run /bin/sh -ec 'umask 022; exec python3 -B -m unittest -v tests.reconstrucao.volume_scope.VolumeScope.test_shared_pin'
```

| ID e linha | Red | Green | Refactor | Resultado |
|---|---|---|---|---|
| R251-SCOPE1 · test_private_pins L293 | 190630.i66vbSlT | 190653.IUkc5C16 | 190726.Ns3cLI9k | 4 → 2 FDs para CE e DE |
| R251-SCOPE2 · test_shared_pin L296 | 190636.1xLsnaak | 190658.A3CQNwnr | 190728.ZK909FhJ | 3 → 2 FDs adicionais para montagem e locks |

IDs privados com prefixo `run-20261228-`. Green introduziu o alvo da raiz e Refactor isolou a obtenção do empréstimo no próprio tipo. O contador consulta as 256 posições inferiores com linha de base inferior a 128 em processo isolado. Ambos os casos verificam retorno à linha de base e recusa da segunda montagem. O privado compara dev/ino pelos aliases após troca de nome, distingue DE, recusa modo inadequado, SEARCH negado, raiz sem filho, pacote vizinho, NUL e recuo. O compartilhado recusa falta de volume privado e modo inadequado, confirma o diretório do usuário 0 e separa o descritor para trava da raiz de montagem.

`wal` (L129) executa o corpo de app_index. Pacote vizinho, DE alheio, caminho compartilhado e nome sem base não tentam adquirir o escritor. Uma região menos um byte e 64 regiões mais um byte falham. O máximo exato passa e uma região mais um byte fixa só a região completa. Negar LOCK ou trocar o inode pelo nome bloqueia nova admissão. O fallback de dados rejeita o sufixo reservado e aceita o controle de nome comum. Os arquivos, metadados do host e aberturas relativas são reais. Identidade Android, política, busca de status, seleção de recurso, trava e pin são instrumentados. Não há prova de disputa OFD, VMA viva após close, grant pelo Binder, custo temporal ou revogação no sistema integrado.

A conferência de `volume_roots.py` contra 96e3a26f manteve 42 asserções. A única diferença textual em uma asserção usa o número real do File de DE capturado antes da transferência ao escopo, em lugar de reler o campo interno. Preservados o valor exigido, a CLI e os nomes de teste. Nenhum caso legado alterado.

| Arquivo | SHA-256 após Refactor |
|---|---|
| volume.rs | 33631994f94e7d0019342701ca84f377b370dbf3fe6d46036fde0812f507e8a2 |
| volume/shared.rs | c96c21e2fa7b2802e7c198bbc4640475e678697cb241c1d54d579c788a8adcab |
| volume_roots.py | dc17afdd2dfe74acc0ed368cb5893281623445a3ea429d8a8f245e9dba6632ef |
| volume_scope.py | d184b726a29594ea853b65fd649c4778e35bde848b0866b1c72491f5a47b0d56 |

RTK para estado e estatísticas Git, índice por fonte da árvore d96463b6f8f59c6b e ctx_execute para confirmar caminhos, hashes e comparação das asserções com a revisão. Fontes diretas usadas para precisão da edição e logs curtos originais para os resultados. Sem Cargo ou bateria. A reversão requer restaurar os alvos de ambos os volumes e o tipo extraído pela fixture juntos. Não há configuração nova de CLI ou Settings.

### Reexecução dos dois focos anteriores após a troca do tipo

Com liberação separada, rodaram em série com o mesmo prefixo de comando até `unittest -v`. Ambos retornaram 0 com um caso Python, um caso Rust e zero filtrados.

- `tests.reconstrucao.volume_roots.VolumeRoots.test_borrowed_roots` · `run-20261228-190829.3IfN3oix` · 16 pais simultâneos, nenhum FD adicional. A igualdade do FD de DE, o único FD próprio no descendente, as negativas de DAC e SEARCH e os offsets independentes permaneceram exigidos.
- `tests.reconstrucao.volume_roots.VolumeRoots.test_apk_child` · `run-20261228-190832.CXk94kmt` · seis verificações e FD emprestado. Permaneceram a exigência de mesmo inode após troca de nome e os controles de cursor, rótulo, proprietário e direitos.
