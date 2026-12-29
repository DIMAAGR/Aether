# AET-248 · Provas de código da sessão visual

## Plano anterior ao Red

Em 6ffb8fe2 a [primeira divisão](migracao_sessao.md) já isolou dispatch.rs. O [mapa de migração](indices/migracao.tsv) ainda exige visual_request/mod.rs e visual_request/code.rs no lugar da origem src/core/app/activity/visual_request.rs. Estado confirmado por RTK e fonte conferida no Context Mode. SHA-256 da origem 061c376e6487f7f1fbec5dd953bd78286624fa265b9c265375faa0fa93c7a530. Congelar integralmente desde a linha 441, inclusive a exportação de with_installed_code, digest 636ce309580af6eba8833e81fea979e3963a4b2f616254a257a4a0aa305384aa.

Manter na fachada Decisions e a transição única de pending para cache (19–52), Hosted, VisualOutcome, VisualRequest, acquire 425 e os dois tipos de posse InstalledCode 79 e VerifiedPackage 215. Campos continuam privados e acessíveis aos filhos. A prova de pacote parado não ganha autoridade de lançamento. Os irmãos em activity devem continuar alcançando as mesmas operações. Só o teste interno de setup chama diretamente revalidate_code. O filho dispatch chama o método privado ao escopo visual_request InstalledCode::data_inodes. Preservar o arquivo dispatch.rs e seus controles de prazo e revogação.

Transferir para code.rs as operações físicas e os métodos dos dois tipos. installed_directory 87 rejeita localização ambígua e installed_file 113 só abre a base relativa ao diretório aceito. installed_libraries 120 valida origem, dono, vínculo e rótulo. verify_apk 152 cerca a leitura do digest por observações da versão. verified_code 174, verified_splits 183, verified_package 203 e InstalledCode::acquire 320 mantêm [VR1–2](tdd_visual_request.md). Resolver a base depois dos splits observa possível mudança, sem compartilhar a enumeração anterior. App_languages, visual e package_cache usam a prova transitória. Update recupera o descritor instalado por pacote.

VerifiedPackage::acquire, check_path, data_inodes e check_current (221–240) atendem package_cache. checked_package_path 244 e package_data_inodes 255 só servem às duas implementações de prova. Conservar as conferências sobre ambos os descritores, dispositivo e raízes CE/DE, inclusive a recusa de igualdade ou zero. revalidate_setup 284 e revalidate_code 293 abrem leitor independente, comparam nome e pin, verificam conteúdo, grupo, tamanho e horário e conferem o nome novamente. Não alterar o cursor do descritor já autenticado.

InstalledCode::check_path 332, inherit_external_code 336, app 344, verify_dispatch_target 348, installed 373, splits 378, direct_roots 382, data_inodes 386 e admit_direct 392 atendem regime, app_worker, recuperação e dispatch. Manter a transferência de FD só para código externo e os três pontos de verificação da via direta, antes da testemunha, depois dela e após a preparação. No último erro, descartar o resultado preparado junto dos seus descritores. Não antecipar uma autorização.

## Provas planejadas

R248-VC1 em VisualCode.test_facade verificará posição das definições, digest integral da prova inline e paridade de dispatch. VC2 test_revalidation compara duas aquisições de pacote parado, cursor, digest incorreto, troca no nome durante a leitura e versão atual em diretório privado. VC3 test_direct_ownership mede revalidações e descarte durante a testemunha e a preparação, incluindo alteração de split. O Red deve preservar as decisões originais e falhar pela ausência do destino. Ajustar somente a montagem de visual_request.py e visual_dispatch.py e repetir os cinco controles novos. Não executar casos congelados. Sem mudança de autorização, produto configurável ou protocolo externo. A reversão deve reunir o arquivo original e os dois extratores no mesmo passo.

## Resultados de 29/12/2026

[VisualCode](../../../tests/reconstrucao/visual_code.py) em macOS 27.0 arm64, rustc 1.100.1 edição 2024 para os casos executáveis, temporários privados. Cada comando em série com 31–37% de memória livre e mais de 2 GiB em disco antes do início. Recibos com prefixo run-20261229-. Substituir o sufixo pelo caso abaixo.

```sh
(umask 077 && ~/.local/share/aether-context-tools/bin/evidence-run nice -n 15 python3 -m unittest tests.reconstrucao.visual_code.VisualCode.test_facade)
```

| R248 | Sufixo | Red 1 | Green 0 | Refactor 0 |
| --- | --- | --- | --- | --- |
| VC1 | test_facade | 031602.rNDamKGs | 031639.kkxPfAMq | 031657.08ylvUoo |
| VC2 | test_revalidation | 031602.rWsF4eCv | 031626.LZgIp1pE | 031657.W8Cdkq0Q |
| VC3 | test_direct_ownership | 031604.g29PEW12 | 031629.bNDxtYe2 | 031659.Kl8uYYvF |

VC1 falhou pela presença da origem antiga. VC2 e VC3 passaram a semântica original antes de falhar pelo destino ausente. A primeira tentativa verde de VC1, 031626.TFXQe26c, incluiu no digest uma nova importação condicional anterior ao bloco congelado. Ancorei o mesmo digest na exportação original de with_installed_code, incluindo seu atributo. O sufixo integral é idêntico byte por byte ao da revisão inicial. O arquivo dispatch.rs também manteve o digest 90e79c18039843761e6615a1b6e838a6af7034bd2432b35c424c01bc433853b6.

O Green completou os três destinos. A fachada declara os dois tipos com campos privados e os 25 métodos e funções físicos ficam em code.rs. A exposição de checked_package_path e package_data_inodes foi reduzida ao único módulo consumidor. A fachada importa revalidate_code só para os testes. O Refactor documentou a duração das provas e ajustou as assinaturas longas. VC1 passou a conferir o parâmetro da versão pinada no bloco de InstalledCode tolerando quebras de linha, sem alterar o escopo exigido.

VC2 usou arquivos sintéticos com leitura real e comparador de conteúdo substituto, mantendo o cursor em 2, recusando outro conteúdo e a substituição do nome por arquivo independente de mesmos bytes durante a leitura. A comparação de versão e o fechamento de FDs usaram a implementação extraída e os descritores privados. VC3 fez 1, 2, 3 e 3 verificações de dono e 1, 1, 2 e 3 consultas de raízes nos cenários de selo divergente, split trocado durante a testemunha, base trocada após preparar e sucesso. O resultado preparado é descartado no erro final, só passa ao chamador no sucesso e não sobram descritores de splits rastreados. Dono, rótulo, raízes e testemunha são dublês. Não há prova de uma montagem real ou do processo Android.

Mudaram somente caminhos e extração em visual_request.py e visual_dispatch.py. Linhas de asserção comparadas com a origem, idênticas. VR1–2 passaram em 031711.huDm7mIW e 031713.mIfEi7zH. VD1–3 passaram em 031714.uvnbSawQ, 031714.gN0K0s3C e 031715.RMkgg8xp. Os 11 recibos de sucesso contêm um único caso cada e nenhum aviso. Compilação integrada e inventário central sob coordenação separada. Sem Cargo nem execução de legado neste recorte.
