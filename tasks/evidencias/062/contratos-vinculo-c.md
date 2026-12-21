# AET-062 · Pré-requisitos de vínculo QuickCore, recorte 3C

Implementação local após build 92. [Plano e investigação](contratos-vinculo-plano.md). Nenhuma alteração na concessão de sessão, Binder, zygote, worker, display, confinamento ou dono efetivo de permissões.

## Implementação em validação local

- Depois da reautenticação do recibo 3A/3B e seleção vinculada da origem imutável de Settings, o diagnóstico `install --verify` avalia as projeções puras de launcher, provider de vínculo, propriedades do produto (low-RAM e densidade), mudanças de compatibilidade SDK e escala suportada (`visual/binding_check.rs`). Reutiliza `app_info::launcher_info`, `app_info::binding_provider`, `configuration::low_ram`, `CompatibilityInfo::for_device` e `system_profile::compat_changes`. Preserva a comparação de pacote, UID e launcher da identidade selecionada. Agrega lacunas independentes de produtor, sem construir Activity, Intent de lançamento, DisplayConfiguration ou credencial de worker. Ao terminar, reconfere receipt, estado, código, owner/inodes e origem de Settings sob a reserva. Retorno positivo continua declarando admissão de execução pendente.
- A comparação de permissões extrai a mesma composição de `settings::initial::scan` para `image_permissions`, usada tanto pelo instalador existente (sem mudança de ordem ou semântica) quanto pelo diagnóstico frio. Reconstrói, a partir da imagem fixada, a projeção integral de definições da instalação, incluindo demais pacotes em ordem de scan. Produz separadamente a mesma projeção que `regime::quickcore` hoje usa (framework + manifesto, com regras low-RAM do produto). Compara nomes/flags/filtros/split, definição com dono/proteção e resposta de `Permissions::check` para o UID próprio em ambas as projeções. Se nenhuma permissão for solicitada nos dois lados, dispensa a leitura da imagem integral. Divergência ou falta de suporte gera diagnóstico explícito, sem alterar concessões ou fornecer registro de permissões ao worker. Não inventa equivalência quando o nome é desconhecido por apenas um dos donos.
- `--verify` continua sendo verificação da instalação parada. Um launcher/provider/compatibilidade/permissão não modelada pode reprovar os pré-requisitos de vínculo QuickCore sem invalidar a instalação persistente ou torná-la executável. `--preflight`, `--check`, `list`, `run`, `resolve` mantêm seus papéis. O diagnóstico não determina os serviços que um APK efetivamente requisitará, nem substitui as provas dos consumidores e dos regimes.

## Controles preparados

| Controle | Resultado esperado |
|---|---|
| `permission_comparison_preserves_denials_and_detects_missing_image_owner` | Definição normal de um pacote da imagem ausente do registro runtime produz divergência nomeada; registro idêntico passa; nome desconhecido continua negado. Nenhuma alteração em `Permissions`. |
| `launcher_and_provider_checks_use_the_existing_manifest_contract` | Manifesto próprio Counter com launcher esperado e provider de vínculo modelados passa; launcher diferente e provider múltiplo são recusados pelos produtores. |
| [binding_cases.py](binding_cases.py), identidade AETP2 retida | Reautenticação e pré-requisitos do APK próprio anterior passam, instalação intacta e pendente. |
| Fixture própria positiva, permissão VIBRATE | Instalação persistente e diagnóstico passam; compara projeções de permissão da imagem e runtime com solicitação real, sem lançar worker. |
| Fixture deliberadamente incompatível | APK próprio instalado e parado, declaração de orientação fora do perfil de launcher e dois providers explícitos. Verificação 3 com ambas as recusas independentes; VIBRATE não gera divergência. Snapshot preservado, resolve recusado, lista permanece pendente. |

A geração dessas fixtures reutiliza o builder do APK próprio de AET-062. Os providers da negativa são declarações de controle sem execução; não ajustar manifestação inválida para obter aprovação. A sequência não tenta lançar o app. Lote agrupado local e próximo build ainda pendentes.

## Dependências subsequentes

A comparação de permissões solicitadas é uma avaliação estática seletiva do mesmo perfil, não uma mudança do registro real de execução. Se houver divergência, o consumidor e o dono que a produz exigem correção/prova em AET-169 antes da concessão. Operações de permissões runtime, serviços, recursos, Activity lifecycle, isolamento host e igualdade por geração/identidade continuam na matriz de sessão e nos três regimes. A próxima etapa precisa concretizar o transporte de identidade sob autorização do Core, coordenando os consumidores `FixturePrincipal`, `Domain`, Zygote, driver e adaptador, mantendo admissão fechada até as provas. [Investigação](identidade-sessao-investigacao.md).
