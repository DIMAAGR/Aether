# AET-247 · Emissão GApps, configuração da imagem e autoridade de pacote

Plano em d2043649, [contratos e riscos por chamada](parcelas_package_d204.md). Extração física, sem mudança de semântica Android ou autoridade. Nenhuma dependência nova. Primeira frente fecha a interface gapps de inspect. A segunda separa XML de resolução Java. A terceira trata projeção, componentes e despacho Binder sem mover authority/others. Manter em cada fachada a API anterior e os testes no mesmo módulo lógico.

R247-FRT1–6 são seletores exatos de tests.reconstrucao.package_fronts.PackageFronts. Antes de tocar os donos, exigir a separação em cada piloto, com falha intencional por coesão ausente. Comparar os 19 e 32 corpos integrais da origem ordenados a partir de fn, além do sufixo congelado, sem mascarar diferenças em expressões ou chamadas. Os controles em Rust devem exercitar escrita curta e erro, partição, duplicata e arquivo Java não montado, recusa de UID, usuário transversal e ausência sem consultar o sistema prematuramente. Rodar sob evidence-run em processos isolados, um rustc por vez. Montagens de campanha CX3, CATX1–2 e PV5–6 permitidas sem alterar oráculos. Rollback por conjunto de origem, destinos e montagem correspondente.

## Realização em 400d877a

Conferência contra d2043649 sem diferenças nos donos ou montagens antes do corte. A CLI mantém run e inspect em src/interfaces/cli/gapps/mod.rs. O novo gapps/render.rs na CLI recebe Inventory já obtido, formato e escritor. Não toca caminhos, terminal de progresso ou autorização. O subsistema preserva todos os métodos em package/gapps/render.rs. O controle CX3 passou a montar o filho real. O gravador de FRT2 limita cada escrita a dois bytes, exige LF único de JSON, texto intacto, uma seleção por saída e WriteZero sem segunda projeção.

Em package/system_config, mod.rs concentra Collector::read e regras de partição, xml.rs fornece sintaxe para Collector e o mesmo compat_changes.rs por caminho relativo, libraries.rs expõe check ao mesmo ancestral de pacote e mantém resolução restrita aos cfg anteriores. FRT4 compila o módulo real com cfg keystore e um Manifest sintético. Prova split de Platform e de Device, atributo duplicado, mudança de compatibilidade com ID, entrada ausente, SDK inválido, opcionais e obrigatórias, vínculo à declaração, JAR disponível ou não. A montagem de CATX1–2 injeta os mesmos contadores nas novas posições. A primeira tentativa de compilação expôs BTreeSet sem import em xml.rs em 035044.c5AQYHAi, 035045.KrMkwLZC e 035045.pUNe1tVR. Corrigido o import, 035053.VWZLAeon revelou expectativa incorreta do piloto novo sobre config vazio. CompatChanges::for_target exige ao menos uma mudança. FRT4 passou a exigir recusa do catálogo vazio e resultado exato para uma mudança válida. Nenhum ajuste em compat_changes ou nos oráculos anteriores.

Em package/authority, mod.rs mantém registros vivos, constantes, validação de usuário, erros, Service e testes. projection.rs reúne projeção de Installed e consultas diretas e por nome. components.rs cuida de buscas e resolução de componentes. state.rs conserva despacho e mudança de estado. Os métodos privados chamados por irmãos receberam pub(super) restrito à autoridade. A montagem PV5–6 reúne o texto de três arquivos e retira apenas essa visibilidade de reported_signing no dublê. FRT6 usa os corpos de own, absent e own_user_only com sistema e vizinho sintéticos. Só a ausência elegível chegou ao sistema uma vez. UID errado, próprio, vizinho visível, nome inválido, plataforma e mais de uma instalação não passaram por esse caminho. MATCH_ANY_USER recusado sem privilégio e retirado dos flags com store. Não há nova consulta, cache ou revalidação a menos.

## Provas focais

macOS 27.0, rustc 1.100.1 (20ddd0171), edição 2024, Python 3.11.6. Um seletor por processo. Recibos locais run-20261229- seguidos dos IDs abaixo. Executar com S igual a tests.reconstrucao.package_fronts.PackageFronts. seguido do nome completo do método. A mesma invocação vale para os seletores de montagem em cases.tsv.

```sh
~/.local/share/aether-context-tools/bin/evidence-run /bin/sh -c 'umask "$1";shift;exec "$@"' sh "$(umask)" nice -n 15 python3 -B -m unittest "$S"
```

|ID R247|Método|Red 1|Green 0|Refactor 0|
|---|---|---|---|---|
|FRT1|test_cli|034929.Qa8eZyeg|035042.W7TxjRJE|035217.mBVCvCE3|
|FRT2|test_output|034929.5jF3kKCM|035042.9ElKu3mL|035217.E5FoXL4g|
|FRT3|test_config|034929.96Csd9Yy|035044.BsCW9lZS|035218.rfPGCAst|
|FRT4|test_image|034929.Q9PMwMJU|035110.esjdfxaN|035218.Clsnbc7v|
|FRT5|test_authority|034929.liGDsMvH|035129.4djivNBS|035220.QuapxxC6|
|FRT6|test_user|034929.oFUXma3g|035129.oFBb0ZPV|035220.pj4pf9ha|

Red acusa origem monolítica ou ausência do dono previsto, antes de invocar rustc. No Refactor agrupei declarações de módulo e mantive orçamento do documento junto do XML e lista de exceções junto da resolução Java. Montagens anteriores, todas com saída 0, antes e depois do Refactor.

|Caso|Green|Refactor|
|---|---|---|
|R241-CX3|035044.H3aHF9yN|035219.3ujHDCvm|
|R247-CATX1|035054.r9mPOgRi|035219.ZpccqfBs|
|R247-CATX2|035054.o2VfMEtu|035220.ETrCyzf1|
|R249-PV5|035132.eozSOcwH|035220.Rnq4YyBv|
|R249-PV6|035132.2ioF7otn|035221.K3GfP5gI|

rustfmt --edition 2024 --config skip_children=true --check sobre os nove destinos em 035142.GdADaXCH e 035208.ZdpnYSh7 saiu 1. Diferenças na autoridade em nove trechos do legado, três corpos preexistentes e quebra de linhas em duas assinaturas após pub(super). Preservados os bytes dos testes e o conteúdo integral a partir de fn dos 51 métodos. A conferência de impressões das oito origens locais repetiu os prefixos do levantamento sem divergência. Nenhuma prova de desempenho, Cargo, boot ou diferencial realizada aqui. A compilação conjunta cabe à coordenação. Consultas exatas no Context Mode, comparação por ctx_execute, recibos brutos por evidence-run e estado por daily/RTK. O volume pesquisado não estima o tempo poupado.
