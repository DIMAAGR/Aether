# AET-247 · Ambientes, pacotes externos e recuperação de código

Leitura por responsabilidade na revisão 93520ed5, antes de VIN1–4. Números de linha relativos a `src/core/app/activity/visual/`, salvo indicação de outro dono. Dos 44 métodos dos seis arquivos, cinco já tinham decisões nas revisões de [volumes](tdd_volumes.md) e [custo de imagem](tdd_custo_imagem.md). Para os outros 39 o inventário local indicava 415 chamadas sintáticas, 13 grupos com 30 ocorrências e 56 sítios em laços. Esses números orientam a leitura. Não indicam contagens dinâmicas de chamadas nem economia de tempo.

## environment.rs

| Métodos e linhas | Decisão |
| --- | --- |
| Environment::implied 28, mode 37, valid 46 | Manter a sondagem has_selection distinta de autorizar abertura. Automation precede a distinção entre ambiente instalado e desenvolvimento. Validar um componente de 1–64 bytes, inicial alfanumérica e alfabeto restrito. |
| root 62, declaration 74 | A primeira chamada a container::root prepara ou valida a árvore da conta. Abrir o pai de Environments separadamente. Declarações de automação e ferramentas usam a raiz administrativa, sem decisão persistente entre chamadas. Apenas ausência leva ao padrão. |
| child 82, in_use 97 | Mesmo ao encontrar diretório existente, conferir nome, titular e ausência de escrita de grupo e outros. Não apagar erro distinto de contenção. |
| Area::open 115, Area::check 144 | Reabrir após a trava compartilhada e comparar identidade para detectar reset concorrente. Manter a leitura de digest com limite e estabilidade de versão. Outra validação sob a reserva da sala em visual.rs protege uma etapa posterior. |
| hold_app 171 | Cada caminho começa na raiz, descendentes usam FDs já travados. Guardas independentes dos layouts volume, runtime/volume e data/volume sobrevivem até o fim da operação. Preservar a falta local de um componente e a liberação do prefixo em erro. |
| environments 191, open 207 | Catálogo filtrado e ordenado é uma observação. Reabrir o local na consulta de uso em administration.rs 61–71 para suportar desaparecimento ou troca. |
| reset_environment 213 | Conservar recuperação, exclusividade, travas de todas as áreas, nome aleatório e sincronizações depois de ocultar e depois de remover. Risco distinto para estudo futuro de troca entre abertura da área e rename. remove_tree compara a identidade da árvore a excluir. |
| recover 241, leftovers 248 | Limpeza de esforço limitado à política de nomes e idade. Aguardar no mínimo cinco segundos de idade, respeitar as travas e ignorar apenas desaparecimento e ocupação em cada tentativa. O chamador decide a sessão independentemente do resultado de limpeza. |

## external.rs e window_size.rs

| Métodos e linhas | Decisão |
| --- | --- |
| authenticate_with_digest 10, from_profile 31 | Manter preflight por digest do vetor lido e install_profile antes do vínculo. A abertura externa por arquivo e a instalação com splits chegam por rotas diferentes de visual.rs 145 e container.rs 1104. |
| authenticate_opening 19, bind_signed 40, bind 53 | container.rs 1295 entrega mapas. admission_check.rs 89–113 revalida assinatura e perfil estático, usando cache apenas para conteúdo já examinado. Autenticar cada split, comparar certificado instalado com esquema e único signatário, reconstruir manifesto, processos e identidade e aplicar catálogo. Não inferir principal do recibo. |
| check_regime 75, bind_installed_worker 89 | Impedir execução externa via SystemServer ou Hybrid. O worker usa FD do supervisor, confere tipo, links, limite, leitura posicional sem alterar offset, versão após leitura, digest, manifesto e certificado. As três chamadas a before.len usam os mesmos metadados em memória. Não eliminar a segunda consulta ao FD nem atribuir ao worker a autorização dos demais APKs. |
| parse 14, encode 21, load 25 | Janela exige representação canônica em UTF-8 e lados 240–4096. A recodificação rejeita zeros à esquerda, sinais e separadores extras. Leitura de até 16 bytes. Ausência e corrupção têm tratamentos diferentes. |
| kept 36, keep 47 | regime.rs 544 consulta apenas no contêiner. Se a dica estiver danificada, preservar a abertura inicial. presenter.rs 603 entrega dois u32 little endian. Zero duplo não escreve. Validar ambos antes de obter diretório conferido e substituir a dica. |
| window_size 61, reset_window_size 66 | CLI mod.rs 782–787 usa a localização administrativa atual. Remoção sem registro é idempotente. A ausência do próprio contêiner não pode ser convertida em sucesso. |

## binding_check.rs

* launcher 16 valida Intent, nome, pacote e UID. note 114 e failures 120 acumulam erros de provider, propriedades, launcher, permissões e compatibilidade sem publicar serviço. Não interromper diagnósticos independentes nem usar esse cálculo como concessão. pending.rs 207–224 ainda verifica o estado atual depois da projeção.
* permission_differences 36 mantém a união ordenada de nomes e as duas consultas por definição e UID mesmo diante de negativas iguais. permission_equivalence 66 recebe a mesma fatia imutável quando o perfil normal vale nos dois lados. system_profile.rs 181–195 usa coletores fixos distintos por perfil. permission_decl.rs 286–359 projeta apenas manifesto, target, features e regras do callback. **VIN1** compartilha o resultado puro no caso normal, com duas expansões se low_ram for verdadeiro. Mantém ambas as autoridades, a saída vazia, a liberação da imagem e os erros. O piloto anterior de permissions_cost.py não é alterado.

## splits.rs

| Métodos e linhas | Decisão |
| --- | --- |
| refused 11, authenticate 24, member 61 | Recusar conjunto excessivo, isolatedSplits, nomes inválidos, pacote ou versão diferente, componente, assinatura incompatível e duplicata inclusive por caixa. Manter a classificação de PermissionDenied para assinatura e o controle de ABI após ordenar. Busca linear por duplicata é limitada a 64 partes. admission_check.rs 118–138 ainda confere a assinatura por parte. |
| complete 96 | Somar tipos pedidos e presentes apenas na instalação. container.rs 839–846 volta a obter os manifestos após autenticar. Uma projeção futura dos tipos durante autenticação precisa preservar a compatibilidade de aberturas antigas, o momento dos erros e a memória retida. |
| read 121 | **VIN2**. container.rs 814 recebe base e demais arquivos. O limite MAX_SPLITS vem de subsystems/environment/manifest.rs 15. Preservar filtro de extensão sem distinguir caixa, ordenação de conjuntos válidos, precedência de erro do iterador, leitura avulsa e recusa de base ausente ou múltipla. Com 66 APKs já é possível rejeitar. Não construir caminhos além da sentinela. A enumeração continua para observar erros. Não há novo limite de bytes agregados. |
| of 162 | Sem splits não abrir contêiner. Com splits, container.rs 461–470 valida a lista e entrega os mapas em ordem. A inspeção extrai as bibliotecas para visual::with_code. A cardinalidade do zip depende da validação do produtor, que deve continuar cobrindo ordem e quantidade. |

## update.rs

* settle 12 lê o registro atual sob dono verificado e abre data/app por descritores. settings.rs 94–136 vincula o caminho a pacote e componentes codificados. Chamadas antes e depois de atualização observam versões diferentes.
* leave_only 20 define quais árvores podem ser removidas. **VIN3** separa uma vez o caminho de destino e formata uma vez o prefixo de pacote. A comparação continua em bytes. Pastas mistas, folhas estrangeiras e nomes fora do domínio permanecem. Pastas vazias de uma publicação interrompida continuam elegíveis quando há destino confirmado.
* **VIN4**. Antes, qualquer entrada com o nome registrado bastava para considerar o código presente, inclusive arquivo ou link. A recuperação podia remover o último diretório real. package_cache.rs 644–658 publica base.apk no diretório de pacote e visual_request.rs 113/248 exige esse nome. Havendo candidatos e destino, abrir folha e bucket sem seguir links, consultar base regular sem abrir arquivo especial e conferir de novo o caminho a partir de apps. private_files.rs 220–228, 286–300, 412–449 e 9–31 dão grafia exata, lstat e comparação de diretórios e versão. Só então remover candidatos com remove_tree, preservando suas verificações contra substituição. Falhas de consulta ou troca interrompem antes da primeira remoção. Não há validação adicional se não houver o que remover ou se a entrada registrada não for encontrada.
* Limites de VIN4. O lease coordena os participantes que o respeitam. A conferência não é uma transação com as remoções posteriores. Outra mudança depois da última observação, substituição anterior à primeira amostra ou falha parcial de limpeza continuam possíveis. Uma base regular estável ainda pode ter conteúdo inválido. Não inferir assinatura, compilação ou integridade dos splits. A autoridade continua na verificação posterior de código e estado. A alteração pode recusar recuperação de uma árvore danificada que antes perdia as alternativas.
* installed 47 lê o código existente, calcula digest, volta a verificar o arquivo nomeado e autentica o perfil. Não reutilizar cegamente o primeiro FD após essa etapa. replace_code 63 verifica registro, versão, linhagem e proibição de downgrade antes de preparar e publicar. Conservar a mesma imagem de plataforma em with_code e with_product, registro anterior em commit_update e limpeza de cache só após settle.

[Provas focais e limites](tdd_visual_inputs.md). As mudanças não introduzem novo controle configurável de CLI ou Settings. Permanecem congeladas as provas do legado.
