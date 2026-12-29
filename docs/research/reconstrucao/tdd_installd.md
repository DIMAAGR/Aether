# AET-241 • Matriz de installd

[Revisão e grafo](revisao_installd.md), base 9d74936e. Antes de qualquer implementação, preparar `tests.reconstrucao.installd.Installd.test_NOME`. Comando focal autorizado por janela `~/.local/share/aether-context-tools/bin/evidence-run /bin/sh -c 'umask "$1"; shift; exec "$@"' sh "$(umask)" nice -n 15 python3 -B -m unittest tests.reconstrucao.installd.Installd.test_NOME`. Processo e diretório privado efêmero por caso, sem Cargo, dispositivo, volume de aplicação ou chamada a serviço físico. Suspender com menos de 20% de memória ou menos de 2 GiB livres.

| Caso | NOME | Oráculo |
|---|---|---|
| R241-ILD1 | walk | Nenhum clone da raiz em caminho não vazio, todos os componentes pelo pai imediato, recusar vazio, travessia, componente intermediário vazio e caixa incorreta no dublê estrito |
| R241-ILD2 | prepare | Contar aberturas de pacote e dois caches novos ou existentes e perfil de referência ausente. Preservar recusa ao dono errado, política antes de criação, ordem e relabel |
| R241-ILD3 | label | Uma alocação de resultado nas quatro formas de categoria, nível literal, limites de usuário e app, fallback e recusas |
| R241-ILD4 | reply | Buffer final de resultado parcelable é o mesmo entregue por answer. Comparar bytes e ordem para lote misto, preservar PING, INTERFACE, erro de autorização e lote com usuário inválido sem mutação |
| R241-ILD5 | receipt | Reserva exata e um único buffer na escrita dos recibos APP1 e OPN1, bytes, EOF, falha, consumo único e espera sem abrir antecipadamente |
| R241-ILD6 | initial | Nenhuma reconstrução de DataRequest durante decode de ICD1. Rejeitar alteração de cada campo restrito, nome repetido, truncamento, volume e sobra. Conferir resposta, ordem e inodes |
| R241-ILD7 | occupied | Diagnóstico da ordem de inspeção e atribuição de identidade no layout privado ocupado. Dublê de xattr com sentinela real, zero mudança de produção |
| R241-ILD8 | tail | Diagnóstico de cauda e objetos pela entrada Binder, cinco métodos com contador em vez de efeito real e distinção de extensão interna. Não alterar dispatch por esta hipótese |

A matriz isola trabalho interno no emissor e no leitor. Os diagnósticos registram fatos sem certificar como correto o comportamento observado. As provas de identidade de sistema, política SELinux, corrida de troca de nomes, host ou paridade Android continuam separadas.

## Medidas de implementação

macOS 27.0, rustc 1.100.1 com edição 2024. IDs de evidence-run após `run-20261229-`. Cada Red abaixo terminou em saída 1 no critério de custo após os controles do respectivo piloto. Todos os Green e Refactor terminaram com saída 0, em série, um piloto novo por comando.

| Caso | Red | Green | Refactor | Observação |
|---|---|---|---|---|
| ILD1 | 005707.ssunXoCB | 005820.vHAEaGUS | 005846.G85mSPnw | 8 → 0 duplicações da raiz no conjunto de caminhos. Três aberturas no caminho válido de três componentes |
| ILD2 | 005710.gQkhzoYN | 005822.Ioo0Los4 | 005847.l5GbghnM | aberturas de filho 6/4/2/1/3 → 3/3/1/1/2 em novo, existente, dono errado, acesso negado, perfis |
| ILD3 | 005710.a2Y4n22f | 005823.FAe9SLYu | 005848.6QvDXp0o | 4 → 1 alocações de resultado nas cinco formas observadas |
| ILD4 | 005726.Vc4i484w | 005824.FW0g935w | 005848.L1NuOGzQ | a alocação do último parcelable passou a ser entregue diretamente ao chamador |
| ILD5 | 005728.msiUhlwj | 005824.UzUbp7Nn | 005849.Yc3x7cXG | 1 alocação e 4 → 0 crescimentos por recibo |
| ILD6 | 005729.G4HwNBhx | 005825.6OsVzY2N | 005850.YtzYcucN | 2 → 0 reconstruções de DataRequest durante o decode de dois itens |

Na preparação dos pilotos 4 a 8 houve colisão dos nomes TYPE_FD e SYSTEM no código Rust gerado, respectivamente em 005711.auBvcQwk, 005715.mdfVyrD0, 005715.gzMNKZpS, 005715.Cpq4Um52 e 005716.DuLuqxoW. Esses erros de compilação não contam como Red. Removida a constante duplicada e isolado o nome do alocador no caso de layout. A contagem de reconstruções foi lida antes de montar o vetor esperado. No Refactor, o dublê público de AdmittedApp acompanhou a visibilidade da variante pública do recibo e cessou o aviso da montagem anterior.

### Corte e limites

Directory::walk abre o primeiro nome pela referência do pai, sem passar por uma cópia do descritor nem aceitar vazio como raiz. AppData::prepare devolve o próprio diretório e se já existia. create_data_directory e prepare_profiles usam create_directory após ausência verificada, mantendo autorização, gravação de identidade, rename exclusivo e os passos de reparo. A decisão não deve ser estendida a uma etapa com efeito entre consulta e uso. Apenas o escritor exclusivo pode preparar os pais. Se outro gravador surgir no intervalo, o rename exclusivo deve falhar sem adotar o recém-chegado. Os dublês de diretório contam chamadas de abertura e não exercitam concorrência APFS real.

Level::label imprime a forma final sem strings de categorias intermediárias. Mantidos prioridade, octetos, rótulo literal e fallback. dispatch produz o Parcel de sucesso completo incluindo o status inicial e o descarta em erro. O resultado de PING, INTERFACE e a exceção continuam a cargo de answer. O piloto mede a identidade da alocação ao fim de Writer::parcelable e confere o lote misto byte a byte. Não extrapolar para o número de cópias do transporte Binder inteiro.

receipt reúne a emissão física de APP1 e OPN1. O Refactor explicitou o tamanho do cabeçalho e compartilhou o perfil de armazenamento em DataRequest::STORAGE. A elegibilidade e o fechamento permanecem em create e Installed::event_source. Os sockets do piloto são locais e reais, os inodes simulados. initial::decode confere os campos diretamente, incluindo o sufixo obrigatório e os mesmos limites de identidade de DataRequest::new. A cópia necessária ao conjunto de nomes permanece. O vínculo final do volume e a confirmação após encerramento dos trabalhadores continuam no Core. Não houve mudança dos modos de configuração.

### Diagnósticos isolados

- **ILD7** em 005729.vVA2JJFm, saída 0. O diretório privado 0700 ocupado manteve a sentinela e a função retornou DirectoryNotEmpty. Foi observada uma tentativa de atribuição de identidade antes da recusa. O dublê conta a chamada sem escrever xattr. Não comprova alteração de volume real. A correção dependeria de confirmar se layout::prepare deve impor a mesma barreira que prepare_empty a todos os chamadores. Não alterar apenas o caminho por nome e não introduzir variante que passe a aceitar uma raiz não privada.
- **ILD8** em 005730.be5Ei8pL, saída 0. A chamada sintética chega diretamente a answer, sem classificação de objetos pelo broker. Para createAppData, createAppDataBatched, migrateAppData, fixupAppData e cleanupInvalidPackageDirs, as três formas entregaram status 0 e uma chamada ao dublê de operação cada. As formas foram uma entrada ordinária (com extensão interna no caso individual), uma palavra além do último argumento e uma tabela artificial de offsets [0]. Um caller de aplicativo foi recusado sem nova ação. A tabela artificial não representa objeto comprovadamente aceito pelo transporte. Falta verificar o stub efetivo e o filtro de objetos antes de decidir sobre validação adicional. Não classificar o resultado diagnóstico como aprovação de compatibilidade.

### Preservação

Diff --check sem erro. Conferência contra 9d74936e dos módulos de teste finais em app_data, initial, layout, mod, seapp e storage, correspondentes aos prefixos SHA-256 41f347b3060c, ae2252e5a0dd, e95a10456876, 3b758717cfa2, 249ebef623a5 e 7b0d4da38c7e. Sem edição do teste auxiliar de criação, de layout ou de consumidores externos. Context Mode para pesquisas, mapeamento de consumidores e comparação de legado. RTK para resumos Git. Fontes consultadas diretamente para análise completa e edição e evidências de tamanho limitado para conferência, sem índice de segredos ou de saída RTK. Sem Cargo, teste legado, boot, diferencial ou validação integrada. Sincronização central pelo coordenador.
