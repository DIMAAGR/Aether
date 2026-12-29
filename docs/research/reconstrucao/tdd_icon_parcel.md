# AET-247 · ícones e respostas do pacote

Plano AND-692 e AND-701 em 3d393b00. [Grafo de variantes](migracao_package.md), [custo de ícones](tdd_icon_cost.md), [revisão dos codecs](revisao_parcel_info.md), [controles anteriores](tdd_parcel_info.md). Sem alterar o contrato Android 15 r1, os seletores, a política de acesso ou os oito arquivos locais. Os nomes Rust externos e os módulos de testes permanecem na fachada de cada origem. As referências abaixo usam linhas anteriores ao corte.

## AND-692

* O módulo condicionado a keystore expõe launcher_metadata ao instalador. Em inspection/inventory.rs:93–103 inspect_permissions já possui o arquivo e o Manifest. Chama launcher_fields com a escolha de ícones e pode conservar label se o desenho falha. Usar metadata.rs para launcher_metadata:33 e launcher_fields:47. Conservar o alcance original a package. Em consulta sem imagem e texto literal há zero leituras da tabela. Referência ou pedido de imagem usa uma leitura compartilhada de resources.arsc. Uma camada adaptativa resolve a referência uma vez e limita XML a 128 KiB e raster a 1 MiB por camada, 4 MiB para imagem principal.
* Source e Layer são o contrato privado comum. Em mod.rs ficam também resolve:159 e attr:207, pois tanto a seleção de recurso quanto a emissão de cor podem precisar deles. resolve mantém até oito saltos, desempate anydpi, densidade e versão compatível, e usa apenas resource_table::lookup, compartilhado por ambas as variantes. Não chamar a função local adicional de strings. check_png:195 e reference:211 pertencem à admissão de metadados. Conferir assinatura e largura/altura de 1 a 2048 não equivale a decodificar o PNG. Não duplicar a consulta de atributo ou do ZIP.
* vector.rs concentra color:218, number:229, path_data:243, viewport:252, vector:267, draw:295 e base64:328. Manter viewport quadrado, números finitos, profundidade oito, fundo opaco, filtro de sintaxe dos caminhos e geração local de marcação. paint:346 emite texto intermediário e distingue cor transparente, literal e recurso. gradient:378 valida forma e paradas. paths:449 contabiliza as duas referências antes de pintar, limite 32 e orçamento de 256 KiB por vetor. Trocar a ordem alteraria recusas. A clone de um Value em paint e strings de estilo temporárias são hipóteses de custo para outra unidade, fora da extração mecânica.
* Manter o sufixo de testes desde 536 na fachada. Os privados que os testes chamam devem vir de imports locais sob cfg(test), sem abrir o módulo ao restante de package. Atualizar somente os recortes de icon_cost.py (ICO1–2) e permission_query.py (QRY2). O diretório não pode coexistir com icon.rs após a troca.

## AND-701

* Em authority.rs e authority/others.rs o dono decide visibilidade, usuário e campos antes de serializar. activity/authority/grants.rs valida a consulta direta e projeta PermissionInfo. app_components.rs compõe a lista do pacote. A diferença dos certificados conhecidos (nulo na direta, vazio na lista) e de campos escolhidos por origem não pode ser uniformizada. A opção de assinar ou admitir um pacote não pertence ao codec. Sem decisão de autorização duplicada.
* primitives.rs recebe bad, unsupported, In e Out (23–182). Conservar int, long, flag, s8, s8_array, int_array, s16, absent, contagem limitada de leitura, typed_array, byte_array e typed. O prefixo negativo e o tamanho zero têm sentidos distintos. A escrita usa o Writer original e alinha no buffer final. MetaValue::from, ItemInfo::{read,write} e write_metadata (183–314) preservam o mesmo cabeçalho e o ordenamento Java, uma arena de strings UTF-16, tipos e bits de floats. Leitores de teste continuam sob cfg(test).
* application.rs cuida de SharedLibraryInfo::{builtin,read,write}, ApplicationInfo::{read_from,write_to,read,write}, ComponentInfo::{read,read_squashed,write_squashed}, ActivityInfo e ServiceInfo. Conservar shape do framework, primeira aplicação a partir de posição absoluta, distância relativa das seguintes e validação na leitura. Cada lista de providers tem estado próprio. A redução no Parcel não elimina cópias anteriores feitas por quem projetou os dados.
* permission.rs concentra o registro de pacote (754–1134), ConfigurationInfo, FeatureInfo, FeatureGroupInfo, PermissionInfo::{of,write_to,write_fields}, SigningInfo::oldest e PackageInfo::{read,write_to,write}. Preservar seis vetores de componentes e permissões na ordem, itens com presença explícita, projeção antiga/atual de assinatura, forma ausente e limites do leitor. Reutilizar os campos de PermissionInfo uma vez por item, com marcador decidido no envelope correto.
* resolution.rs recebe Matched::new, os resolve_info de ActivityInfo e ServiceInfo, write_filter e list, resolve_info comum (1393–1482), PathPattern::{accepts,read,write}, glob, PathPermission e ProviderInfo (1498–1680). O filtro preserva ordem e primeira categoria, com busca linear por categoria e custo potencialmente quadrático. Não trocar o algoritmo sem medição de cardinalidade e custo. Match explícito e filtro completo são escolhas separadas. ProviderInfo::{read,read_tail,write,write_squashed,write_list,read_list,read_from,write_to} mantém ordem e o deslocamento da aplicação. Não eliminar o controle de referência divergente.
* replies.rs é a camada de saída de service_reply, application_reply e package_reply, reply_with e leitores de teste read_service_reply, read_application_reply, read_package_reply e reply_of. Preservar status, presença, distinção de exceção, truncamento e sobra. mod.rs reexporta a superfície atual, com Matched e resolve_info limitados a package, e conserva o sufixo de testes a partir de 1737. A montagem parcel_info.py (PIF1–5) deverá instrumentar os filhos reais sem relaxar privacidade no produto. Não mover o arquivo externo de capturas.

## Provas propostas

R247-IPS1 a IPS5 em tests.reconstrucao.icon_parcel.IconParcel. test_icon_structure e test_parcel_structure verificam donos e hashes de sufixos congelados. test_render observa o percurso público com fonte sintética, label independente, referência em ciclo, raster inválido e orçamento de consultas. test_replies compara cabeçalhos nulos e presentes com a saída direta e o vetor de permissões. test_resolution observa tags de atividade e serviço, filtro, caminhos e prioridade. Confirmar Red estrutural e caracterizar o original antes da troca. Repetir os controles afetados individualmente. Reversão por módulo junto com a respectiva montagem. Sem APK de terceiros, alteração de Settings ou liberação de bateria.

## Execução

macOS 27.0, Python 3.11.6, rustc 1.100.1, edição 2024. Um seletor por invocação em diretório temporário privado, série nice 15. Espaço livre acima de 2 GiB e memória acima de 25% nas leituras anteriores a cada compilação. Exemplo com o seletor completo a substituir.

```sh
~/.local/share/aether-context-tools/bin/evidence-run /bin/sh -c 'umask "$1"; shift; exec "$@"' sh "$(umask)" nice -n 15 python3 -B -m unittest tests.reconstrucao.icon_parcel.IconParcel.test_icon_structure
```

Recibos run-20261229. Status zero salvo Red (1). O primeiro e terceiro casos foram em Python puro.

| ID | Seletor | Origem | Green | Refactor |
|---|---|---|---|---|
| R247-IPS1 | test_icon_structure | 033726.fAaj6Api Red | 033801.IYU5BilZ | 033942.Ohd5EZgD |
| R247-IPS2 | test_render | 033731.Hjyduuxs | 033801.gN4njdXx | 033942.XzvmLoqF |
| R247-IPS3 | test_parcel_structure | 033726.3Sa6TTkZ Red | 033928.Eq4E6ejE | 033944.KjZuY1lf |
| R247-IPS4 | test_replies | 033732.y1tk1CkQ | 033907.woGTTB2J | 033944.KBF8Bp01 |
| R247-IPS5 | test_resolution | 033733.TLyqXfEF | 033910.XXOo1v2J | 033945.sPNk2ken |

Ambos os Red detectaram o arquivo único onde se esperava a fachada e os filhos. IPS3 reprovou ainda em 033907.4KQfw60R ao detectar quebra de linha introduzida pelo formatador em uma asserção antiga. Restaurei integralmente o sufixo de testes da origem, com verificação do SHA-256, e repeti sem alterar a expectativa. Os dois sufixos conferem byte por byte. Durante a extração o formatador também recusou uma visibilidade inválida no receptor de typed, corrigida antes dos pilotos funcionais. No Refactor removi a seleção temporária do caminho anterior de icon.

* IPS2 compila o módulo de produção contra ZIP, manifesto e recursos sintéticos. Label literal isolado dispensa leitura e desenho. Nos casos de PNG válido, ciclo e PNG de 23 bytes, as contagens (leituras, consultas) foram respectivamente (3,1), (2,8), (3,1), com rótulo preservado. A prova não usa decodificador de imagem nem garante a validade integral de um PNG. Os testes ICO cobrem a seleção de camadas e emissão de caminhos.
* IPS4 verificou presença e ausência dos três tipos de resposta e a diferença dos quatro bytes finais de PermissionInfo. IPS5 verificou tags 1 e 2, filtro parcial e completo, prioridade, correspondência explícita e três classes de caminho. A montagem usa filhos com a visibilidade efetiva e os mesmos marcadores instrumentados de PIF. O acesso ao helper write_filter é ampliado somente na montagem do piloto.
* metadata e vector usam os mesmos tipos de camada e a mesma seleção de recurso em icon/mod.rs. parcel_info/mod.rs conserva a superfície anterior. Os métodos resolve_info de ActivityInfo e ServiceInfo pertencem a resolution, que consome application. A direção inversa seria desnecessária. As respostas usam os codecs de pacote, serviço e aplicação, com primitives como único dono dos escritores básicos. Não há alocação adicional introduzida pela divisão.
* A comparação textual de corpos até o sufixo congelado identificou 16 funções de ícone e 84 funções de Parcel no nível externo ou de impl em ambas as revisões. Ignorando espaços, a única diferença nos corpos foi a delimitação por chaves da closure de escrita das bibliotecas compartilhadas em ApplicationInfo::write, conferida diretamente. Os oito hashes das variantes de Package seguem iguais ao levantamento de [migração](migracao_package.md).

Repetições dos pilotos de campanha com apenas a montagem adequada aos novos endereços. Todos terminaram em 0.

| Seletores em tests.reconstrucao | Recibos |
|---|---|
| icon_cost.IconCost test_adaptive_layer e test_path_paints | 033950.CtnDGhMF e 033951.vAELwyb9 |
| permission_query.Query test_label_only | 033951.q3tk22BQ |
| parcel_info.ParcelInfo test_string8, test_arrays, test_filter, test_metadata e test_permissions | 033952.hEn2pr8k, 033952.JceeUGop, 033953.zqdiE5zK, 033953.GSHztW9e e 033954.fbgPSqU8 |

Os resultados não incluem execução de testes legados, validação de capturas AOSP, Cargo ou diferencial. O coordenador controla a compilação integrada, a matriz e a sincronização. Context Mode para consulta de origens e pilotos, processamento de chamadas, diferenças, hashes e diagnósticos. daily/RTK para revisão e alterações locais. Conferências diretas de trechos delimitados e recibos originais. Não se mede economia de tempo por uma simples mudança de endereço.
