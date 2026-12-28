# AET-251 · Empréstimo das raízes de volume e diretórios APK

Investigação em e0801c84, confirmação do recorte em 19d73da1 via índice da árvore d96463b6f8f59c6b. Inventário de chamadas via ctx_execute, resumos de estado via RTK. Fase 3, execução sequencial liberada pela coordenação após a preparação. Dois focos isolados em macOS 27.0 arm64 com rustc 1.100.1, Python 3 e umask 022. Nenhum Cargo, caso legado ou bateria.

## Hipótese e fronteira

Em `src/subsystems/linux/descriptors/volume.rs`, `Volume::parent_below` (337–377) duplica uma raiz já possuída em toda resolução, incluindo quando o pai é a própria raiz. O descritor intermediário não escapa da operação. Foi adotado empréstimo preso à vida de Volume, mantendo posse própria para cada diretório que `descend` (378–381) abre. Separar a vida da raiz da vida do nome retornado. O caminho compartilhado de `parent` (311–322) resolve um vetor temporário e copia apenas o nome. A raiz deve continuar pertencendo ao Volume.

Manter `enter` (303–308) em cada visita, inclusive à raiz. Cada identidade precisa de DAC e SEARCH. Preservar as regras do escopo privado, o bind de /data/user/0 para data no volume completo e o descritor de DE distinto. Não alterar neste piloto a admissão, grants, escopos persistentes, bloqueios, vetores de política, recuperação WAL ou aberturas de folhas. `private_files::entries` abre ponto com descrição própria para não mover o offset do chamador. Conservar a independência de listagem e posição das aberturas finais.

## Controles focais

```sh
~/.local/share/aether-context-tools/bin/evidence-run /bin/sh -ec 'umask 022; exec python3 tests/reconstrucao/volume_roots.py borrowed_volume_roots_preserve_search_and_directory_offsets'
~/.local/share/aether-context-tools/bin/evidence-run /bin/sh -ec 'umask 022; exec python3 tests/reconstrucao/volume_roots.py apk_child_borrows_pinned_directory_and_rechecks_authority'
```

A fixture compila apenas o recorte de `Directory`, `enter`, `parent_below`, `descend`, `scoped` e constantes do arquivo real com rustc isolado. Um diretório temporário privado fornece CE, DE e um filho data. Contar com fcntl F_GETFD as posições de 0 a 255 em processo de teste isolado, com a linha de base abaixo de 128 e 16 pais imediatos vivos simultaneamente. Red esperado de 16 descritores adicionais na implementação da abertura. Green esperado de zero, com o mesmo número de consultas de identidade, DAC e política. Na descida via openat exigir um novo descritor e o retorno à linha de base após descarte. Verificar restrição de prefixo, raiz privada, recusa DAC e recusa SEARCH separadas.

Os contadores de política e a identidade são instrumentados e a abertura relativa usa apenas o nome fixo de fixture. O controle de offset usa duas aberturas reais de folha distintas no host. Não comprova por si só os caminhos completos de openat convidado, SELinux, APFS, offsets de getdents, limites do processo ou desempenho. O valor medido é o número de FDs simultâneos do piloto. Reverter localmente o empréstimo se ele impedir o descarte de descendentes, suprimir autorização ou introduzir compartilhamento de uma folha.

## Alteração e evidência

Na revisão de trabalho, `DirectoryFile` (196) distingue empréstimo e posse sem alocar metadados de compartilhamento por nível. `enter` (324) consulta sempre identidade, DAC e SEARCH, inclusive em caso de empréstimo. `parent` (332) e `parent_below` (358) devolvem um diretório preso à vida do volume, com o nome preso separadamente ao caminho. `descend` (399) transfere o novo descritor ao próximo diretório. As duplicações persistentes de CE em `attach_app_volume` permanecem para outro recorte.

A segunda prova cobre `apk_child_status` (1503) e `volume_file` (1778). A consulta síncrona toma a tabela por referência imutável e empresta o File de Arc já fixado até o fim do acesso. O arquivo de fixture foi renomeado com o diretório e substituído no nome original. A abertura relativa do piloto continua vendo o inode sob o descritor anterior. As seis consultas incluem proprietário incorreto, rótulo inválido, GETATTR ausente e SEARCH ausente entre duas leituras permitidas. Recusam-se também o nome fora do contrato e o descritor inexistente. Posição do host por lseek SEEK_CUR e cursor do descritor simulado mantidos. O piloto extrai o corpo de produção e a seleção de nomes, substituindo a visibilidade externa, a tabela, a busca relativa de folha, os dados de identidade e a política por componentes controlados.

IDs privados com prefixo `run-20261228-`. Cada Red compilou, executou um teste e falhou na asserção de duplicação com código 101. Cada Green e Refactor passou com código 0, um executado e zero filtrados.

| Controle | Red | Green | Refactor | Observação |
|---|---|---|---|---|
| Raízes, linha 92 do piloto | 185007.WwasVzqO | 185043.ZpsIfKku | 185153.CJn7gPbG | 16 pais vivos, de 16 FDs adicionais a zero. Um FD próprio no descendente. |
| Diretório APK, linha 215 | 185132.mTZLcUZX | 185139.g0y8Nu78 | 185155.4yDAFPxj | FD 4 observado contra 3 esperado no Red. Seis verificações e referência emprestada no Green e Refactor. |

O primeiro Green preservou a duplicação no consumidor APK até o segundo Red. O segundo Green eliminou essa duplicação. Refactor centralizou a extração das constantes da fonte e registrou o motivo do empréstimo. Sem alegação de tempo poupado ou de cobertura de build completo. A mudança é interna e não cria configuração para CLI ou Settings. A compilação do produto e a matriz integrada seguem com a coordenação.

| Arquivo | SHA-256 |
|---|---|
| volume.rs na abertura | 59adce7817c45d6c147096d25c5aa4a4783456740c67698b51fa054a00fee9ad |
| volume.rs após Refactor | 914781cba89230c82e3b00bf413141fd3b11f7ea583a166f4e06d70b405dc0fc |
| tests/reconstrucao/volume_roots.py | 60606119d73e06dc11b81cc32591fc5cf71c172f9662903981c1a9d691b7a8f5 |

### Registro de reprodução focal

Após as passagens acima, a mesma fixture foi exposta também por unittest. Cada função escolhe um só teste interno e `tools.architecture.focused.passed` confere recibo individual e ausência de falha fatal. A CLI por nome Rust permanece disponível. SHA-256 do piloto com o adaptador Python `80e40b04462d0c2cfee68cb2cecf301f4f4d84681606d2b002f378d00f8f1775`.

- `tests.reconstrucao.volume_roots.VolumeRoots.test_borrowed_roots` (linha 322, Rust 93).
- `tests.reconstrucao.volume_roots.VolumeRoots.test_apk_child` (linha 325, Rust 216).

Após liberação, os dois adaptadores passaram em série na revisão 19d73da1. Um teste Python e exatamente um recibo Rust aprovado por comando, zero filtrados, código 0. Os registros anteriores são do piloto direto.

```sh
~/.local/share/aether-context-tools/bin/evidence-run /bin/sh -ec 'umask 022; exec python3 -B -m unittest -v tests.reconstrucao.volume_roots.VolumeRoots.test_borrowed_roots'
~/.local/share/aether-context-tools/bin/evidence-run /bin/sh -ec 'umask 022; exec python3 -B -m unittest -v tests.reconstrucao.volume_roots.VolumeRoots.test_apk_child'
```

- `run-20261228-185336.mllsVHhh` confirmou `held_parents=16 additional_fds=0`.
- `run-20261228-185338.9gM1vzr8` confirmou `checks=6 borrowed=true`.
